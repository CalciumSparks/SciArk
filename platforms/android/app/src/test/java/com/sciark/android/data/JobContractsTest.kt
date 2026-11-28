package com.sciark.android.data

import java.time.ZoneId
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * M4.2 计算任务契约测试：只使用协议文档里的 JSON 形状，不依赖 Android 运行时。
 * 覆盖 DTO 解析（null / 时间）、中文状态映射与日志尾部展示规则。
 */
class JobContractsTest {

    private val runningJobJson = """
        {
          "id": "job-running",
          "projectId": "proj-1",
          "kind": "python",
          "title": "拟合主曲线",
          "scriptPath": "analysis/fit.py",
          "args": ["--seed", "7"],
          "timeoutSeconds": 900,
          "artifactsDir": null,
          "status": "running",
          "exitCode": null,
          "message": "",
          "logTail": "loading data\nfitting...\n",
          "logBytes": 4213,
          "artifacts": [],
          "createdAt": "2026-01-02T03:04:05Z",
          "startedAt": "2026-01-02T03:04:06Z",
          "finishedAt": null,
          "updatedAt": "2026-01-02T03:05:00Z"
        }
    """.trimIndent()

    private val finishedJobJson = """
        {
          "id": "job-done",
          "projectId": "proj-1",
          "kind": "r",
          "title": "统计检验",
          "scriptPath": "analysis/test.R",
          "args": [],
          "timeoutSeconds": 1800,
          "artifactsDir": "out",
          "status": "succeeded",
          "exitCode": 0,
          "message": "",
          "logTail": "[日志已截断，仅保留最后 200000 字符]\nDone in 12.4s",
          "logBytes": 3145728,
          "artifacts": [
            { "name": "fit.png", "bytes": 20480 },
            { "name": "table.csv", "bytes": 1024 }
          ],
          "createdAt": "2026-01-02T03:04:05Z",
          "startedAt": "2026-01-02T03:04:06Z",
          "finishedAt": "2026-01-02T03:05:00Z",
          "updatedAt": "2026-01-02T03:05:00Z"
        }
    """.trimIndent()

    @Test
    fun `parses running job with null exit code and null times`() {
        val job = CoreContract.json.decodeFromString(ComputeJob.serializer(), runningJobJson)

        assertEquals("job-running", job.id)
        assertEquals("python", job.kind)
        assertEquals("analysis/fit.py", job.scriptPath)
        assertEquals(listOf("--seed", "7"), job.args)
        assertEquals(900, job.timeoutSeconds)
        assertNull(job.artifactsDir)
        assertEquals("running", job.status)
        assertNull(job.exitCode)
        assertEquals(4213L, job.logBytes)
        assertTrue(job.artifacts.isEmpty())
        assertEquals("2026-01-02T03:04:05Z", job.createdAt)
        assertEquals("2026-01-02T03:04:06Z", job.startedAt)
        assertNull(job.finishedAt)
    }

    @Test
    fun `parses finished job with exit code, timestamps and artifacts`() {
        val job = CoreContract.json.decodeFromString(ComputeJob.serializer(), finishedJobJson)

        assertEquals("succeeded", job.status)
        assertEquals(0, job.exitCode)
        assertEquals("out", job.artifactsDir)
        assertEquals(2, job.artifacts.size)
        assertEquals("fit.png", job.artifacts[0].name)
        assertEquals(20480L, job.artifacts[0].bytes)
        assertEquals("2026-01-02T03:05:00Z", job.finishedAt)
    }

    @Test
    fun `job record without optional fields falls back to safe defaults`() {
        val minimal = """
            {
              "id": "job-min",
              "projectId": "proj-1",
              "kind": "shell",
              "title": "echo",
              "scriptPath": "run.sh",
              "status": "queued",
              "createdAt": "2026-01-02T03:04:05Z",
              "updatedAt": "2026-01-02T03:04:05Z"
            }
        """.trimIndent()

        val job = CoreContract.json.decodeFromString(ComputeJob.serializer(), minimal)

        assertEquals(0, job.args.size)
        assertEquals(CoreContract.DEFAULT_JOB_TIMEOUT_SECONDS, job.timeoutSeconds)
        assertNull(job.exitCode)
        assertNull(job.startedAt)
        assertNull(job.finishedAt)
        assertEquals("", job.logTail)
        assertEquals(0L, job.logBytes)
        assertTrue(job.artifacts.isEmpty())
    }

    @Test
    fun `jobs list result keeps newest-first order and tolerates unknown fields`() {
        val envelope = """
            {
              "id": "req-1",
              "ok": true,
              "result": {
                "jobs": [ $finishedJobJson, $runningJobJson ],
                "nextCursor": "ignored-by-android"
              },
              "serverVersion": "0.12.0"
            }
        """.trimIndent()

        val response = CoreContract.parseResponse(envelope)
        val result = CoreContract.requireResult(response, JobsListResult.serializer())

        assertEquals(2, result.jobs.size)
        assertEquals("job-done", result.jobs[0].id)
        assertEquals("job-running", result.jobs[1].id)
    }

    @Test
    fun `job record envelope decodes through requireResult`() {
        val envelope = """
            {"id":"req-2","ok":true,"result":{"job":$finishedJobJson}}
        """.trimIndent()

        val job = CoreContract.requireResult(
            CoreContract.parseResponse(envelope),
            JobRecordResult.serializer(),
        ).job

        assertEquals("job-done", job.id)
        assertEquals(0, job.exitCode)
    }

    @Test
    fun `status labels map every contract value to Chinese`() {
        assertEquals("排队中", JobDisplay.statusLabel("queued"))
        assertEquals("运行中", JobDisplay.statusLabel("running"))
        assertEquals("已成功", JobDisplay.statusLabel("succeeded"))
        assertEquals("已失败", JobDisplay.statusLabel("failed"))
        assertEquals("已取消", JobDisplay.statusLabel("cancelled"))
        assertEquals("已中断", JobDisplay.statusLabel("interrupted"))
        // 内核新增状态时原样展示，界面不吞值。
        assertEquals("paused", JobDisplay.statusLabel("paused"))
        assertEquals("状态未知", JobDisplay.statusLabel("   "))
        assertEquals("运行中", JobDisplay.statusLabel("RUNNING"))
    }

    @Test
    fun `terminal statuses are recognised`() {
        assertFalse(JobDisplay.isTerminal("queued"))
        assertFalse(JobDisplay.isTerminal("running"))
        assertTrue(JobDisplay.isTerminal("succeeded"))
        assertTrue(JobDisplay.isTerminal("failed"))
        assertTrue(JobDisplay.isTerminal("cancelled"))
        assertTrue(JobDisplay.isTerminal("interrupted"))
    }

    @Test
    fun `kind labels map python r shell and unknown kinds`() {
        assertEquals("Python", JobDisplay.kindLabel("python"))
        assertEquals("R", JobDisplay.kindLabel("r"))
        assertEquals("Shell", JobDisplay.kindLabel("shell"))
        assertEquals("julia", JobDisplay.kindLabel("julia"))
        assertEquals("脚本", JobDisplay.kindLabel(""))
    }

    @Test
    fun `blank log tail means no log`() {
        val running = CoreContract.json.decodeFromString(ComputeJob.serializer(), runningJobJson)
        assertNull(JobDisplay.logBody(running.copy(logTail = "")))
        assertNull(JobDisplay.logBody(running.copy(logTail = "  \n\t")))
        assertEquals("暂无日志", JobDisplay.EMPTY_LOG)
        assertEquals("loading data\nfitting...\n", JobDisplay.logBody(running))
    }

    @Test
    fun `truncated log keeps marker and notice matches contract`() {
        val job = CoreContract.json.decodeFromString(ComputeJob.serializer(), finishedJobJson)

        assertTrue(JobDisplay.logIsTruncated(job))
        assertTrue(job.logTail.startsWith(JobDisplay.TRUNCATED_MARKER))
        assertEquals("仅保留最后 200000 字符", JobDisplay.LOG_TAIL_NOTICE)
        assertEquals(200000, JobDisplay.LOG_TAIL_LIMIT)
        assertFalse(JobDisplay.logIsTruncated(job.copy(logTail = "plain output")))
    }

    @Test
    fun `log and artifact stats summarize bytes`() {
        val job = CoreContract.json.decodeFromString(ComputeJob.serializer(), finishedJobJson)

        assertEquals("累计 3.0 MB · 尾部 ${job.logTail.length} 字符", JobDisplay.logStats(job))
        assertEquals("2 个 · 21.0 KB", JobDisplay.artifactStats(job))
        assertEquals("无产物", JobDisplay.artifactStats(job.copy(artifacts = emptyList())))

        assertEquals("0 B", JobDisplay.formatBytes(0))
        assertEquals("1023 B", JobDisplay.formatBytes(1023))
        assertEquals("1.0 KB", JobDisplay.formatBytes(1024))
        assertEquals("4.1 KB", JobDisplay.formatBytes(4213))
        assertEquals("20.0 KB", JobDisplay.formatBytes(20480))
        assertEquals("1.5 MB", JobDisplay.formatBytes(1572864))
    }

    @Test
    fun `job times render in the requested timezone`() {
        val zone = ZoneId.of("Asia/Shanghai")

        // UTC 20:30 跨到本地次日 04:30。
        assertEquals("2024.03.10 04:30", JobDisplay.formatJobTime("2024-03-09T20:30:00Z", zone))
        assertEquals("2024.03.10 04:30", JobDisplay.formatJobTime("2024-03-09T20:30:00.123Z", zone))
        assertEquals("—", JobDisplay.formatJobTime(null, zone))
        assertEquals("—", JobDisplay.formatJobTime("  ", zone))
        // 非 ISO 的旧数据保留前 19 个字符，不抛异常。
        assertEquals("2024-03-09 20:30:00", JobDisplay.formatJobTime("2024-03-09 20:30:00", zone))
    }

    @Test
    fun `duration labels cover running and finished jobs`() {
        assertEquals("进行中", JobDisplay.formatDuration("2026-01-02T03:04:06Z", null))
        assertEquals("1 分 5 秒", JobDisplay.formatDuration("2026-01-02T03:04:06Z", "2026-01-02T03:05:11Z"))
        assertEquals("42 秒", JobDisplay.formatDuration("2026-01-02T03:04:06Z", "2026-01-02T03:04:48Z"))
        assertEquals("2 小时 3 分", JobDisplay.formatDuration("2026-01-02T03:04:06Z", "2026-01-02T05:07:06Z"))
        assertEquals("—", JobDisplay.formatDuration(null, "2026-01-02T05:07:06Z"))
        assertEquals("—", JobDisplay.formatDuration("not-a-time", "2026-01-02T05:07:06Z"))
    }

    @Test
    fun `jobs list params clamp limit and trim ids`() {
        val caseMax = CoreContract.json.decodeFromJsonElement(
            JobsListParams.serializer(),
            CoreContract.jobsListParams("  proj-1  ", 999),
        )
        assertEquals(JobsListParams(projectId = "proj-1", limit = 200), caseMax)

        val caseMin = CoreContract.json.decodeFromJsonElement(
            JobsListParams.serializer(),
            CoreContract.jobsListParams("proj-1", 0),
        )
        assertEquals(1, caseMin.limit)

        val caseDefault = CoreContract.json.decodeFromJsonElement(
            JobsListParams.serializer(),
            CoreContract.jobsListParams("proj-1"),
        )
        assertEquals(CoreContract.DEFAULT_JOBS_LIMIT, caseDefault.limit)

        val getParams = CoreContract.jobGetParams(" proj-1 ", " job-1 ")
        assertEquals("proj-1", getParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("job-1", getParams["jobId"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository lists jobs and reads one job through the core`() {
        val core = RecordingCore()
        val repository = ProjectRepository(core = core, newRequestId = { "test-request" })

        val list = repository.jobs("proj-1")
        val one = repository.job("proj-1", "job-done")

        assertEquals(listOf("jobs.list", "jobs.get"), core.methods)
        assertEquals(2, list.jobs.size)
        assertEquals("job-done", one.id)
        assertEquals("succeeded", one.status)
        assertEquals("proj-1", (core.params[0] as JsonObject)["projectId"]!!.jsonPrimitive.content)
        assertEquals(50, (core.params[0] as JsonObject)["limit"]!!.jsonPrimitive.int)
        assertEquals("job-done", (core.params[1] as JsonObject)["jobId"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository surfaces core error codes for jobs`() {
        val core = RecordingCore(failJobsGet = true)
        val repository = ProjectRepository(core = core, newRequestId = { "test-request" })

        try {
            repository.job("proj-1", "missing")
            fail("应当抛出 CoreException")
        } catch (e: CoreException) {
            assertEquals("CORE_NOT_FOUND", e.code)
            assertEquals("任务不存在", e.message)
        }
    }

    /** 只读内核替身：记录方法名与参数，返回协议形状的固定响应。 */
    private class RecordingCore(private val failJobsGet: Boolean = false) : SciArkCoreClient {
        val methods = mutableListOf<String>()
        val params = mutableListOf<kotlinx.serialization.json.JsonElement>()

        override fun invoke(request: String): String {
            val parsed = CoreContract.json.decodeFromString(
                CoreRequest.serializer(),
                request,
            )
            methods += parsed.method
            params += parsed.params
            return when (parsed.method) {
                "jobs.list" -> """
                    {"id":"test-request","ok":true,"result":{"jobs":[$finishedJob, $runningJob]}}
                """.trimIndent()

                "jobs.get" -> if (failJobsGet) {
                    """{"id":"test-request","ok":false,"error":{"code":"CORE_NOT_FOUND","message":"任务不存在"}}"""
                } else {
                    """{"id":"test-request","ok":true,"result":{"job":$finishedJob}}"""
                }

                else -> """{"id":"test-request","ok":false,"error":{"code":"unsupported_method","message":"unexpected"}}"""
            }
        }

        private companion object {
            val finishedJob = """
                {
                  "id": "job-done",
                  "projectId": "proj-1",
                  "kind": "r",
                  "title": "统计检验",
                  "scriptPath": "analysis/test.R",
                  "args": [],
                  "timeoutSeconds": 1800,
                  "artifactsDir": "out",
                  "status": "succeeded",
                  "exitCode": 0,
                  "message": "",
                  "logTail": "Done",
                  "logBytes": 1024,
                  "artifacts": [],
                  "createdAt": "2026-01-02T03:04:05Z",
                  "startedAt": "2026-01-02T03:04:06Z",
                  "finishedAt": "2026-01-02T03:05:00Z",
                  "updatedAt": "2026-01-02T03:05:00Z"
                }
            """.trimIndent()

            val runningJob = """
                {
                  "id": "job-running",
                  "projectId": "proj-1",
                  "kind": "python",
                  "title": "拟合主曲线",
                  "scriptPath": "analysis/fit.py",
                  "args": [],
                  "timeoutSeconds": 900,
                  "status": "running",
                  "createdAt": "2026-01-02T03:00:00Z",
                  "updatedAt": "2026-01-02T03:00:00Z"
                }
            """.trimIndent()
        }
    }
}
