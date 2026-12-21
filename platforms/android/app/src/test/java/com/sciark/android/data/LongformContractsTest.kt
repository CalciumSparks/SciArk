package com.sciark.android.data

import com.sciark.android.ui.longformClock
import com.sciark.android.ui.longformContractSummary
import com.sciark.android.ui.longformDigestMeta
import com.sciark.android.ui.longformPercent
import com.sciark.android.ui.longformPercentFraction
import com.sciark.android.ui.longformPercentText
import com.sciark.android.ui.longformProgressSummary
import com.sciark.android.ui.longformStatusLabel
import com.sciark.android.ui.longformWordProgress
import com.sciark.android.ui.longformWords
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

class LongformContractsTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun `蓝图解码：卷、章节、合同与草稿绑定`() {
        val raw = """
            {
              "schema": "sciark-longform@1",
              "projectId": "proj-1",
              "title": "博士论文规划",
              "draftId": "draft-9",
              "volumes": [
                { "id": "vol-1", "title": "绪论", "targetWords": 12000 }
              ],
              "chapters": [
                {
                  "id": "ch-1",
                  "order": 1,
                  "volumeId": "vol-1",
                  "title": "研究背景",
                  "sectionKey": "intro",
                  "targetWords": 4000,
                  "status": "drafting",
                  "contract": { "papers": 12, "citations": 30, "figures": 2 },
                  "purpose": "交代问题来源",
                  "note": "先写证据缺口",
                  "words": 1200
                }
              ],
              "generatedAt": "2026-03-04T05:00:00Z",
              "updatedAt": "2026-03-04T06:00:00Z"
            }
        """.trimIndent()

        val blueprint = json.decodeFromString(LongformBlueprint.serializer(), raw)
        assertEquals("sciark-longform@1", blueprint.schema)
        assertEquals("proj-1", blueprint.projectId)
        assertEquals("draft-9", blueprint.draftId)
        assertEquals(1, blueprint.volumes.size)
        assertEquals("vol-1", blueprint.volumes.single().id)
        assertEquals(12000, blueprint.volumes.single().targetWords)

        val chapter = blueprint.chapters.single()
        assertEquals("ch-1", chapter.id)
        assertEquals(1, chapter.order)
        assertEquals("intro", chapter.sectionKey)
        assertEquals(4000, chapter.targetWords)
        assertEquals("drafting", chapter.status)
        assertEquals(12, chapter.contract.papers)
        assertEquals(30, chapter.contract.citations)
        assertEquals(2, chapter.contract.figures)
        assertEquals(1200, chapter.words)
        assertEquals("交代问题来源", chapter.purpose)
        assertEquals("先写证据缺口", chapter.note)
    }

    @Test
    fun `蓝图结果：内核返回 null 与字段缺失都解码为 null`() {
        val nullResult = json.decodeFromString(
            LongformBlueprintResult.serializer(),
            """{"blueprint": null}""",
        )
        assertNull(nullResult.blueprint)

        val missing = json.decodeFromString(LongformBlueprintResult.serializer(), """{}""")
        assertNull(missing.blueprint)

        val emptyArray = json.decodeFromString(
            LongformBlueprintResult.serializer(),
            """{"blueprint": {"chapters": [], "volumes": []}}""",
        )
        assertTrue(emptyArray.blueprint!!.chapters.isEmpty())
        assertTrue(emptyArray.blueprint!!.volumes.isEmpty())
        assertNull(emptyArray.blueprint!!.draftId)
    }

    @Test
    fun `进度解码：计数、百分比、证据与下一章`() {
        val raw = """
            {
              "schema": "sciark-longform@1",
              "built": true,
              "chapters": 12,
              "planned": 4,
              "drafting": 2,
              "done": 6,
              "words": 3200,
              "targetWords": 30000,
              "percent": 42,
              "evidence": { "papers": 5, "citations": 18, "figures": 3 },
              "nextChapter": {
                "id": "ch-7",
                "title": "方法设计",
                "volumeId": "vol-2",
                "status": "planned",
                "targetWords": 5000
              },
              "updatedAt": "2026-03-04T06:00:00Z"
            }
        """.trimIndent()

        val progress = json.decodeFromString(LongformProgress.serializer(), raw)
        assertTrue(progress.built)
        assertEquals(12, progress.chapters)
        assertEquals(6, progress.done)
        assertEquals(42, progress.percent)
        assertEquals(18, progress.evidence.citations)
        assertEquals("ch-7", progress.nextChapter?.id)
        assertEquals("方法设计", progress.nextChapter?.title)
        assertEquals("12 章 · 已完成 6", longformProgressSummary(progress))
        assertEquals("已写 3,200 / 目标 30,000 字", longformWordProgress(progress))

        val unbuilt = json.decodeFromString(
            LongformProgress.serializer(),
            """{"schema":"sciark-longform@1","built":false}""",
        )
        assertFalse(unbuilt.built)
        assertEquals(0, unbuilt.chapters)
        assertNull(unbuilt.nextChapter)
        assertEquals(0, unbuilt.percent)
        assertEquals("0 章 · 已完成 0", longformProgressSummary(unbuilt))
        assertEquals("已写 0 字", longformWordProgress(unbuilt))
    }

    @Test
    fun `摘要解码：引用、字数与时间`() {
        val raw = """
            {
              "digests": [
                {
                  "id": "dg-1",
                  "projectId": "proj-1",
                  "chapterId": "ch-1",
                  "summary": "完成研究背景综述，锁定三个证据缺口。",
                  "citations": 9,
                  "words": 1200,
                  "createdAt": "2026-03-04T05:06:07Z"
                },
                {
                  "id": "dg-2",
                  "projectId": "proj-1",
                  "chapterId": "ch-2",
                  "summary": "方法章节初稿。",
                  "citations": 3,
                  "words": 800,
                  "createdAt": "2026-03-04T06:00:00Z"
                }
              ]
            }
        """.trimIndent()

        val result = json.decodeFromString(LongformDigestsResult.serializer(), raw)
        assertEquals(2, result.digests.size)
        assertEquals("dg-1", result.digests[0].id)
        assertEquals(9, result.digests[0].citations)
        assertEquals("完成研究背景综述，锁定三个证据缺口。", result.digests[0].summary)

        val meta = longformDigestMeta(result.digests[0])
        assertTrue(meta.startsWith("引用 9 · 1,200 字 · "))
        assertTrue(meta.matches(Regex("""引用 \d+ · [\d,]+ 字 · \d{2}:\d{2}""")))

        val empty = json.decodeFromString(LongformDigestsResult.serializer(), """{}""")
        assertTrue(empty.digests.isEmpty())
    }

    @Test
    fun `章节状态标签`() {
        assertEquals("计划中", longformStatusLabel("planned"))
        assertEquals("撰写中", longformStatusLabel("drafting"))
        assertEquals("已完成", longformStatusLabel("done"))
        assertEquals("计划中", longformStatusLabel(" Planned "))
        assertEquals("archived", longformStatusLabel("archived"))
        assertEquals("未知", longformStatusLabel("  "))
    }

    @Test
    fun `合同摘要与字数格式`() {
        val evidence = LongformEvidence(papers = 5, citations = 18, figures = 3)
        assertEquals("文献 5 · 引用 18 · 图表 3", longformContractSummary(evidence))
        assertEquals(
            "文献 0 · 引用 0 · 图表 0",
            longformContractSummary(LongformEvidence(papers = -2, citations = -1)),
        )
        assertEquals("1,200", longformWords(1200))
        assertEquals("0", longformWords(-5))
        assertEquals("0", longformWords(0))
    }

    @Test
    fun `百分比格式化与夹取`() {
        assertEquals("42%", longformPercentText(42))
        assertEquals("100%", longformPercentText(180))
        assertEquals("0%", longformPercentText(-7))
        assertEquals(100, longformPercent(101))
        assertEquals(0, longformPercent(-1))
        assertEquals(0.42f, longformPercentFraction(42), 0.0001f)
        assertEquals(1f, longformPercentFraction(250), 0.0001f)
        assertEquals(0f, longformPercentFraction(-250), 0.0001f)
    }

    @Test
    fun `摘要时间格式化`() {
        val iso = "2026-03-04T05:06:07Z"
        val expected = Instant.parse(iso)
            .atZone(ZoneId.systemDefault())
            .format(DateTimeFormatter.ofPattern("HH:mm"))
        assertEquals(expected, longformClock(iso))
        assertTrue(longformClock(iso).matches(Regex("""\d{2}:\d{2}""")))
        assertEquals("02:03", longformClock("2026-12-01T02:03:45"))
        assertEquals("14:05", longformClock("2026-12-01 14:05"))
        assertEquals("时间未知", longformClock("  "))
    }

    @Test
    fun `长文参数构造：trim 与摘要上限 100`() {
        val get = CoreContract.longformGetParams("  proj-1  ")
        assertEquals("proj-1", get["projectId"]!!.jsonPrimitive.content)
        assertEquals(1, get.size)

        val progress = CoreContract.longformProgressParams("proj-2")
        assertEquals("proj-2", progress["projectId"]!!.jsonPrimitive.content)
        assertEquals(1, progress.size)

        val digests = CoreContract.longformDigestsParams("proj-3", limit = 500)
        assertEquals("proj-3", digests["projectId"]!!.jsonPrimitive.content)
        assertEquals(100, digests["limit"]!!.jsonPrimitive.int)

        val defaulted = CoreContract.longformDigestsParams("proj-4")
        assertEquals(20, defaulted["limit"]!!.jsonPrimitive.int)
    }
}
