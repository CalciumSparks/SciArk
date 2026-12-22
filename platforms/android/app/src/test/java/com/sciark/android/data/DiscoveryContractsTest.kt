package com.sciark.android.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 0.23 发现契约：campus.calibration、discover.report.save、discover.reports.list 与 ai.verify 建议。 */
class DiscoveryContractsTest {

    @Test
    fun `campus calibration parses schema platforms and summary counts`() {
        val raw = """
            {
              "schema": "sciark-campus-calibration@1",
              "platforms": [
                {
                  "adapter": "cnki",
                  "database": "CNKI",
                  "fixture": "cnki-advanced.html",
                  "rowsSelector": "tr.result-table-list",
                  "entryMode": "advanced",
                  "calibrated": false,
                  "calibrationNotes": "夹具已通过，真实站点待人工校准"
                },
                {
                  "adapter": "wanfang",
                  "database": "万方",
                  "fixture": "wanfang-search.html",
                  "rowsSelector": ".ResultList",
                  "entryMode": "search",
                  "calibrated": true,
                  "calibrationNotes": ""
                },
                {
                  "adapter": "wos",
                  "database": "Web of Science",
                  "fixture": "",
                  "rowsSelector": "",
                  "entryMode": "",
                  "calibrated": false,
                  "calibrationNotes": ""
                }
              ]
            }
        """.trimIndent()

        val result = CoreContract.json.decodeFromString(CampusCalibrationResult.serializer(), raw)

        assertEquals("sciark-campus-calibration@1", result.schema)
        assertEquals(3, result.platforms.size)
        assertEquals(3, result.adapterCount)
        assertEquals(2, result.fixtureCount)
        assertEquals(2, result.pendingCalibrationCount)
        val cnki = result.platforms[0]
        assertEquals("cnki", cnki.adapter)
        assertEquals("CNKI", cnki.database)
        assertEquals("cnki-advanced.html", cnki.fixture)
        assertEquals("tr.result-table-list", cnki.rowsSelector)
        assertEquals("advanced", cnki.entryMode)
        assertFalse(cnki.calibrated)
        assertEquals("夹具已通过，真实站点待人工校准", cnki.calibrationNotes)
        assertTrue(result.platforms[1].calibrated)
    }

    @Test
    fun `campus calibration defaults when fields missing`() {
        val result = CoreContract.json.decodeFromString(
            CampusCalibrationResult.serializer(),
            """{"schema":"sciark-campus-calibration@1"}""",
        )
        assertTrue(result.platforms.isEmpty())
        assertEquals(0, result.adapterCount)
        val empty = CoreContract.json.decodeFromString(CampusCalibrationResult.serializer(), "{}")
        assertEquals("", empty.schema)
    }

    @Test
    fun `discovery report save response preserves payload object`() {
        val raw = """
            {
              "id": "req-save",
              "ok": true,
              "result": {
                "report": {
                  "id": "rep-42",
                  "projectId": "p-1",
                  "kind": "search",
                  "query": "urban heat",
                  "payload": {
                    "schema": "sciark-discovery-search-report@1",
                    "query": "urban heat",
                    "totalUnique": 2,
                    "nested": { "reports": [1, 2] }
                  },
                  "createdAt": "2026-03-01T08:00:00Z"
                }
              }
            }
        """.trimIndent()

        val saved = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            DiscoveryReportSaveResult.serializer(),
        )
        val report = saved.report
        assertEquals("rep-42", report.id)
        assertEquals("p-1", report.projectId)
        assertEquals("search", report.kind)
        assertEquals("urban heat", report.query)
        assertEquals("2026-03-01T08:00:00Z", report.createdAt)
        val payload = report.payload as JsonObject
        assertEquals("sciark-discovery-search-report@1", (payload["schema"] as JsonPrimitive).content)
        assertEquals(2, (payload["totalUnique"] as JsonPrimitive).content.toInt())
        val nested = payload["nested"]!!.jsonObject
        assertEquals(2, (nested["reports"] as kotlinx.serialization.json.JsonArray).size)
    }

    @Test
    fun `discovery report tolerates null payload and missing defaults`() {
        val raw = """{"id":"req-list","ok":true,"result":{"reports":[{"id":"rep-1","kind":"campus"}]}}"""
        val listed = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            DiscoveryReportListResult.serializer(),
        )
        val report = listed.reports.single()
        assertEquals("rep-1", report.id)
        assertEquals("campus", report.kind)
        assertNull(report.projectId)
        assertNull(report.payload)
        assertEquals("", report.query)
        assertEquals("", report.createdAt)

        val empty = CoreContract.requireResult(
            CoreContract.parseResponse("""{"id":"req-list-2","ok":true,"result":{}}"""),
            DiscoveryReportListResult.serializer(),
        )
        assertTrue(empty.reports.isEmpty())
    }

    @Test
    fun `save params omit blank projectId and keep payload`() {
        val payload = buildJsonObject {
            put("schema", "sciark-discovery-search-report@1")
            put("totalUnique", 3)
        }
        val global = DiscoveryParams.saveParams(projectId = "   ", kind = "search", query = "  urban heat ", payload = payload)
        assertFalse(global.containsKey("projectId"))
        assertEquals("search", (global["kind"] as JsonPrimitive).content)
        assertEquals("urban heat", (global["query"] as JsonPrimitive).content)
        val encoded = global["payload"] as JsonObject
        assertEquals(3, (encoded["totalUnique"] as JsonPrimitive).content.toInt())

        val scoped = DiscoveryParams.saveParams(" p-1 ", "ai_rank", "vaccine", payload)
        assertEquals("p-1", (scoped["projectId"] as JsonPrimitive).content)
        assertEquals("ai_rank", (scoped["kind"] as JsonPrimitive).content)
        assertEquals("vaccine", (scoped["query"] as JsonPrimitive).content)

        val nullProject = DiscoveryParams.saveParams(null, "campus", "q", JsonObject(emptyMap()))
        assertFalse(nullProject.containsKey("projectId"))
        assertTrue(nullProject.containsKey("payload"))
    }

    @Test
    fun `list params include projectId and valid limit only`() {
        val both = DiscoveryParams.listParams(" p-1 ", 20)
        assertEquals("p-1", (both["projectId"] as JsonPrimitive).content)
        assertEquals(20, (both["limit"] as JsonPrimitive).content.toInt())

        val none = DiscoveryParams.listParams(projectId = null, limit = 0)
        assertFalse(none.containsKey("projectId"))
        assertFalse(none.containsKey("limit"))

        val negative = DiscoveryParams.listParams(projectId = "  ", limit = -5)
        assertFalse(negative.containsKey("projectId"))
        assertFalse(negative.containsKey("limit"))

        val tooBig = DiscoveryParams.listParams("p-2", limit = 9999)
        assertEquals("p-2", (tooBig["projectId"] as JsonPrimitive).content)
        assertFalse(tooBig.containsKey("limit"))
    }

    @Test
    fun `ai verify result parses suggestions and defaults empty`() {
        val raw = """
            {
              "id": "req-verify",
              "ok": true,
              "result": {
                "taskId": "literature.rank",
                "ok": false,
                "violations": [{ "code": "duplicate_index", "detail": "index 2 repeated" }],
                "suggestions": ["每个候选只给出一个 index", "分数范围 0..1"]
              }
            }
        """.trimIndent()
        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            AiVerifyResult.serializer(),
        )
        assertFalse(result.ok)
        assertEquals("literature.rank", result.taskId)
        assertEquals(listOf("每个候选只给出一个 index", "分数范围 0..1"), result.suggestions)

        val legacy = CoreContract.json.decodeFromString(
            AiVerifyResult.serializer(),
            """{"taskId":"literature.expand","ok":false}""",
        )
        assertTrue(legacy.suggestions.isEmpty())
    }
}
