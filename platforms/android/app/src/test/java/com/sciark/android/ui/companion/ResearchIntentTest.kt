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
