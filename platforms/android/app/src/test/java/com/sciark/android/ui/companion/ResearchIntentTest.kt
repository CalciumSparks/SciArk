package com.sciark.android.ui.companion

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ResearchIntentTest {
    @Test
    fun routes_research_phrases_to_matching_spaces() {
        assertEquals(CompanionSpace.DISCOVER, ResearchIntent.route("帮我检索文献"))
        assertEquals(CompanionSpace.READING, ResearchIntent.route("摘录段落证据"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("裁决断言连接"))
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("继续成稿"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("提交前复核"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("连接模型和密钥"))
    }

    @Test
    fun review_beats_other_keywords_so_compliance_phrases_land_on_the_review_gate() {
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("检查文稿里的证据引用"))
        assertEquals(CompanionSpace.READING, ResearchIntent.route("找原文里的证据段落"))
        assertEquals(CompanionSpace.DISCOVER, ResearchIntent.route("搜索相关文献"))
    }

    @Test
    fun synthesis_keywords_cover_recompute_conflicts_and_research_maps() {
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("重算数字与引用"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("生成研究地图"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("重算段落里的数字"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("研究地图中的争议"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("查看证据矩阵"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("对比矩阵快照"))
        assertEquals(CompanionSpace.SYNTHESIS, ResearchIntent.route("找出证据矛盾"))
        assertTrue(ResearchIntent.suggestions.any { it.first == "重算数字与引用" && it.second == CompanionSpace.SYNTHESIS })
        assertTrue(ResearchIntent.suggestions.any { it.first == "生成研究地图" && it.second == CompanionSpace.SYNTHESIS })
    }

    @Test
    fun writing_extras_keywords_and_chips_route_to_draft() {
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("看看写作诊断"))
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("生成长文蓝图"))
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("查看译文"))
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("打开双语对照"))
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("整理术语表"))
        assertEquals(CompanionSpace.DRAFT, ResearchIntent.route("长文审计"))
        assertTrue(ResearchIntent.suggestions.any { it.first == "写作诊断" && it.second == CompanionSpace.DRAFT })
        assertTrue(ResearchIntent.suggestions.any { it.first == "双语对照" && it.second == CompanionSpace.DRAFT })
        assertTrue(ResearchIntent.UNRECOGNIZED_MESSAGE.contains("写作诊断"))
        assertTrue(ResearchIntent.UNRECOGNIZED_MESSAGE.contains("双语对照"))
    }

    @Test
    fun audit_phase_5_keywords_and_chips_route_to_review() {
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("PDF 预检"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("完整性报告"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("做一下 GRIM 检查"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("grimmer 近似"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("统计一致性重算"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("统计一致性核查"))
        assertEquals(CompanionSpace.REVIEW, ResearchIntent.route("检查配色对比度"))
        assertTrue(ResearchIntent.suggestions.any { it.first == "统计一致性核查" && it.second == CompanionSpace.REVIEW })
        assertTrue(ResearchIntent.suggestions.any { it.first == "PDF 预检" && it.second == CompanionSpace.REVIEW })
        assertTrue(ResearchIntent.UNRECOGNIZED_MESSAGE.contains("统计一致性核查"))
        assertTrue(ResearchIntent.UNRECOGNIZED_MESSAGE.contains("PDF 预检"))
    }

    @Test
    fun byok_and_local_cli_keywords_route_to_models() {
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("配置 BYOK"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("byok"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("使用本地 CLI 运行"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("本地 cli"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("Claude Code 连接"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("codex 模型"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("自带密钥"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("填写 API Key"))
        assertEquals(CompanionSpace.MODELS, ResearchIntent.route("api key"))
    }

    @Test
    fun every_suggestion_chip_routes_to_its_advertised_space() {
        assertTrue(ResearchIntent.suggestions.isNotEmpty())
        ResearchIntent.suggestions.forEach { (label, expected) ->
            assertEquals("suggestion '$label'", expected, ResearchIntent.route(label))
        }
    }

    @Test
    fun blank_and_unrecognised_input_returns_null() {
        assertNull(ResearchIntent.route(""))
        assertNull(ResearchIntent.route("   "))
        assertNull(ResearchIntent.route("随便聊聊今天的天气"))
    }

    @Test
    fun bottom_navigation_has_five_daily_destinations_and_models_is_a_utility() {
        assertEquals(
            listOf(
                CompanionSpace.DESK,
                CompanionSpace.DISCOVER,
                CompanionSpace.READING,
                CompanionSpace.SYNTHESIS,
                CompanionSpace.DRAFT,
            ),
            CompanionSpace.workflow,
        )
        assertFalse(CompanionSpace.workflow.contains(CompanionSpace.MODELS))
        assertFalse(CompanionSpace.workflow.contains(CompanionSpace.REVIEW))
        assertEquals("06", CompanionSpace.REVIEW.code)
    }

    @Test
    fun project_stage_maps_onto_the_route_stepper() {
        assertEquals(CompanionSpace.DESK, routeStepForStage("question"))
        assertEquals(CompanionSpace.DISCOVER, routeStepForStage("literature"))
        assertEquals(CompanionSpace.READING, routeStepForStage("design"))
        assertEquals(CompanionSpace.READING, routeStepForStage("data"))
        assertEquals(CompanionSpace.DRAFT, routeStepForStage("writing"))
        assertEquals(CompanionSpace.REVIEW, routeStepForStage("done"))
        assertEquals(CompanionSpace.DESK, routeStepForStage("unknown"))
    }

    @Test
    fun disposition_labels_cover_all_review_states() {
        assertEquals("待处理", reviewDispositionLabel("pending"))
        assertEquals("已处理", reviewDispositionLabel("resolved"))
        assertEquals("需补材料", reviewDispositionLabel("needs_material"))
        assertEquals("误报", reviewDispositionLabel("false_positive"))
        assertEquals("无法核验", reviewDispositionLabel("cannot_verify"))
    }
}
