package com.sciark.android.data

import com.sciark.android.ui.commitMeta
import com.sciark.android.ui.statusBranchHead
import com.sciark.android.ui.statusHeadline
import com.sciark.android.ui.vcsEventKind
import com.sciark.android.ui.vcsTime
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class VcsContractsTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun `版本状态解码：可空字段缺失时为 null`() {
        val raw = """
            {
              "schema": "sciark-vcs@1",
              "projectId": "proj-1",
              "repoPath": "/data/vcs/proj-1",
              "gitAvailable": true,
              "initialized": false,
              "dirty": false,
              "commits": 0
            }
        """.trimIndent()
        val status = json.decodeFromString(VcsStatus.serializer(), raw)
        assertEquals("sciark-vcs@1", status.schema)
        assertEquals("proj-1", status.projectId)
        assertEquals("/data/vcs/proj-1", status.repoPath)
        assertTrue(status.gitAvailable)
        assertFalse(status.initialized)
        assertNull(status.branch)
        assertNull(status.head)
        assertNull(status.headShort)
        assertNull(status.headMessage)
        assertNull(status.headAt)
        assertEquals(0, status.commits)
        assertEquals("未初始化", statusHeadline(status))
    }

    @Test
    fun `版本状态解码：脏工作区与提交数`() {
        val raw = """
            {
              "schema": "sciark-vcs@1",
              "projectId": "proj-2",
              "repoPath": "/tmp/vcs/proj-2",
              "gitAvailable": true,
              "initialized": true,
              "branch": "main",
              "head": "3f2a1b9c8d7e6f5a4b3c2d1e0f9a8b7c6d5e4f3a",
              "headShort": "3f2a1b9c",
              "headMessage": "checkpoint: state.json",
              "headAt": "2026-03-04T05:06:07Z",
              "dirty": true,
              "commits": 7
            }
        """.trimIndent()
        val status = json.decodeFromString(VcsStatus.serializer(), raw)
        assertTrue(status.initialized)
        assertTrue(status.dirty)
        assertEquals("main", status.branch)
        assertEquals("3f2a1b9c", status.headShort)
        assertEquals(7, status.commits)
        assertEquals("有未提交改动", statusHeadline(status))
        assertEquals("main · 3f2a1b9c", statusBranchHead(status))
    }

    @Test
    fun `提交记录与事件解码`() {
        val logRaw = """
            {
              "commits": [
                {
                  "hash": "3f2a1b9c8d7e6f5a4b3c2d1e0f9a8b7c6d5e4f3a",
                  "shortHash": "3f2a1b9c",
                  "message": "checkpoint: state.json",
                  "author": "SciArk",
                  "at": "2026-03-04T05:06:07Z"
                }
              ]
            }
        """.trimIndent()
        val log = json.decodeFromString(VcsLog.serializer(), logRaw)
        assertEquals(1, log.commits.size)
        val entry = log.commits.single()
        assertEquals("3f2a1b9c", entry.shortHash)
        assertEquals("checkpoint: state.json", entry.message)
        assertEquals("SciArk", entry.author)
        val meta = commitMeta(entry)
        assertTrue(meta.startsWith("SciArk · "))
        assertTrue(meta.endsWith(" · 3f2a1b9c"))

        val eventsRaw = """
            {
              "events": [
                {
                  "eventId": "evt-1",
                  "kind": "commit",
                  "hash": "3f2a1b9c8d7e6f5a4b3c2d1e0f9a8b7c6d5e4f3a",
                  "message": "checkpoint: state.json",
                  "createdAt": "2026-03-04T05:06:07Z"
                },
                {
                  "eventId": "evt-2",
                  "kind": "init",
                  "message": "初始化版本库",
                  "createdAt": "2026-03-04T05:00:00Z"
                }
              ]
            }
        """.trimIndent()
        val events = json.decodeFromString(VcsEvents.serializer(), eventsRaw)
        assertEquals(2, events.events.size)
        assertEquals("evt-2", events.events[1].eventId)
        assertNull(events.events[1].hash)
        assertEquals("初始化", vcsEventKind(events.events[1].kind))
    }

    @Test
    fun `版本时间格式化为 月日 时分`() {
        val iso = "2026-03-04T05:06:07Z"
        val expected = Instant.parse(iso)
            .atZone(ZoneId.systemDefault())
            .format(DateTimeFormatter.ofPattern("MM-dd HH:mm"))
        assertEquals(expected, vcsTime(iso))
        assertTrue(vcsTime(iso).matches(Regex("""\d{2}-\d{2} \d{2}:\d{2}""")))

        assertEquals("2026-12-01 02:03", vcsTime("2026-12-01T02:03:45"))
        assertEquals("时间未知", vcsTime("  "))
    }

    @Test
    fun `版本事件类型标签`() {
        assertEquals("初始化", vcsEventKind("init"))
        assertEquals("提交", vcsEventKind("commit"))
        assertEquals("恢复", vcsEventKind("restore"))
        assertEquals("rebase", vcsEventKind("rebase"))
        assertEquals("事件", vcsEventKind(""))
    }

    @Test
    fun `空提交与空事件解码`() {
        val log = json.decodeFromString(VcsLog.serializer(), """{"commits":[]}""")
        assertTrue(log.commits.isEmpty())
        val events = json.decodeFromString(VcsEvents.serializer(), """{"events":[]}""")
        assertTrue(events.events.isEmpty())
        val empty = json.decodeFromString(VcsLog.serializer(), """{}""")
        assertTrue(empty.commits.isEmpty())
    }

    @Test
    fun `版本参数构造：trim 与上限 200`() {
        val params = CoreContract.vcsLogParams("  proj-1  ", limit = 500)
        assertEquals("proj-1", params["projectId"]!!.jsonPrimitive.content)
        assertEquals(200, params["limit"]!!.jsonPrimitive.int)

        val defaulted = CoreContract.vcsEventsParams("proj-1")
        assertEquals(50, defaulted["limit"]!!.jsonPrimitive.int)

        val statusParams = CoreContract.vcsStatusParams(" proj-9 ")
        assertEquals("proj-9", statusParams["projectId"]!!.jsonPrimitive.content)
        assertEquals(1, statusParams.size)
    }
}
