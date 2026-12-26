package com.sciark.android.ui.companion

import com.sciark.android.data.AiSettings
import com.sciark.android.data.ClaimLinkDto
import com.sciark.android.data.EditorSuggestion
import com.sciark.android.data.EvidenceCardDto
import com.sciark.android.data.ModelProfile
import com.sciark.android.data.ProjectSummary
import com.sciark.android.data.ReviewReportMeta
import com.sciark.android.ui.AiUiState
import com.sciark.android.ui.AppUiState
import com.sciark.android.ui.PapersLibraryUiState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OnboardingRulesTest {

    @Test
    fun `six unique steps mirror the windows route in order`() {
        assertEquals(6, OnboardingRules.steps.size)
        assertEquals(
            listOf("models", "discover", "import", "evidence", "synthesize", "review"),
            OnboardingRules.steps.map { it.id },
        )
        assertEquals(6, OnboardingRules.steps.map { it.id }.distinct().size)
        assertEquals(6, OnboardingRules.steps.map { it.title }.distinct().size)
        assertEquals(
            listOf("模型与隐私", "发现", "发现", "研读", "综合", "复核"),
            OnboardingRules.steps.map { it.targetLabel },
        )
        OnboardingRules.steps.forEach { step ->
            assertTrue(step.title.isNotBlank())
            assertTrue(step.detail.isNotBlank())
            assertTrue(step.targetLabel.isNotBlank())
        }
        assertEquals("连接模型", OnboardingRules.steps.first().title)
        assertEquals("复核", OnboardingRules.steps.last().title)
    }

    @Test
    fun `step details stay honest about heavy work completed in windows`() {
        val phrase = "在 Windows 完成"
        val models = OnboardingRules.stepById("models")!!
        val evidence = OnboardingRules.stepById("evidence")!!
        val synthesize = OnboardingRules.stepById("synthesize")!!
        val review = OnboardingRules.stepById("review")!!
        assertTrue(models.detail.contains("在 Windows 完成"))
        assertTrue(models.detail.contains("本地 ONNX"))
        assertTrue(models.detail.contains("密钥只存本机"))
        assertTrue(models.detail.contains("BYOK"))
        assertTrue(models.detail.contains("本地 CLI"))
        assertTrue(models.detail.contains("Claude Code / Codex"))
        assertTrue(models.detail.contains("费用由服务商收取"))
        assertTrue(models.detail.contains("无需强制 TokenDance 账号"))
        assertTrue(evidence.detail.contains("在 Windows 完整可用"))
        assertTrue(evidence.detail.contains("Android 可查看与同步"))
        assertTrue(synthesize.detail.contains(phrase))
        assertTrue(synthesize.detail.contains("在 Windows 完成重内容"))
        assertTrue(synthesize.detail.contains("Android 可查看研究地图与综合结果"))
        assertTrue(review.detail.contains("在 Windows 完成深度复核"))
        assertTrue(review.detail.contains("Android 可查看复核结果并记录处置"))
        assertTrue(OnboardingRules.requiresWindows(models))
        assertTrue(OnboardingRules.requiresWindows(evidence))
        assertTrue(OnboardingRules.requiresWindows(synthesize))
        assertTrue(OnboardingRules.requiresWindows(review))
        assertFalse(OnboardingRules.requiresWindows(OnboardingRules.stepById("discover")!!))
        assertTrue(OnboardingRules.WINDOWS_COMPLETION_PHRASE == phrase)
    }

    @Test
    fun `empty facts start at zero and point to connecting a model`() {
        val progress = OnboardingRules.progress(OnboardingFacts())
        assertEquals(0, progress.completed)
        assertEquals(6, progress.total)
        assertFalse(progress.allComplete)
        assertEquals("models", progress.nextStep?.id)
        assertEquals(CompanionSpace.MODELS, progress.targetSpace)
        assertTrue(progress.completedStepIds.isEmpty())
        assertTrue(OnboardingRules.nextStepHint(progress).startsWith("下一步：连接模型"))
    }

    @Test
    fun `papers mark discover and import complete and advance to evidence`() {
        val facts = OnboardingFacts(profilesConfigured = true, papers = 3)
        val progress = OnboardingRules.progress(facts)
        assertEquals(3, progress.completed)
        assertEquals(setOf("models", "discover", "import"), progress.completedStepIds)
        assertEquals("evidence", progress.nextStep?.id)
        assertEquals(CompanionSpace.READING, progress.targetSpace)
        assertEquals(OnboardingRules.steps[3], progress.nextStep)
        assertTrue(OnboardingRules.isComplete("import", facts))
        assertFalse(OnboardingRules.isComplete("evidence", facts))
    }

    @Test
    fun `evidence claims and review complete the route`() {
        val facts = OnboardingFacts(
            profilesConfigured = true,
            papers = 1,
            evidence = 2,
            claimsOrSuggestions = 1,
            reviewOrDecisions = true,
        )
        val progress = OnboardingRules.progress(facts)
        assertEquals(6, progress.completed)
        assertEquals(6, progress.total)
        assertTrue(progress.allComplete)
        assertNull(progress.nextStep)
        assertNull(progress.targetSpace)
        assertTrue(OnboardingRules.nextStepHint(progress).contains("6 步已全部完成"))
    }

    @Test
    fun `partial middle facts leave the first missing step as next`() {
        val facts = OnboardingFacts(profilesConfigured = true, papers = 2, evidence = 0, claimsOrSuggestions = 4)
        val progress = OnboardingRules.progress(facts)
        assertEquals(4, progress.completed)
        assertEquals("evidence", progress.nextStep?.id)
        assertEquals(CompanionSpace.READING, progress.targetSpace)
    }

    @Test
    fun `review alone is not enough for earlier steps`() {
        val progress = OnboardingRules.progress(OnboardingFacts(reviewOrDecisions = true))
        assertEquals(1, progress.completed)
        assertEquals("models", progress.nextStep?.id)
        assertTrue("review" in progress.completedStepIds)
    }

    @Test
    fun `facts builder clamps negative counts and combines claims with suggestions`() {
        val clamped = OnboardingRules.facts(papers = -2, evidence = -1, claims = -3)
        assertEquals(0, clamped.papers)
        assertEquals(0, clamped.evidence)
        assertEquals(0, clamped.claimsOrSuggestions)
        assertFalse(clamped.reviewOrDecisions)

        val combined = OnboardingRules.facts(claims = 2, suggestions = 1)
        assertEquals(3, combined.claimsOrSuggestions)
        assertTrue(OnboardingRules.isComplete("synthesize", combined))
        assertFalse(OnboardingRules.isComplete("synthesize", OnboardingRules.facts(claims = 0, suggestions = 0)))
        assertTrue(OnboardingRules.facts(savedReports = 1).reviewOrDecisions)
        assertTrue(OnboardingRules.facts(reviewRun = true).reviewOrDecisions)
    }

    @Test
    fun `every step maps to a route space and label matching the companion`() {
        assertEquals(CompanionSpace.MODELS, OnboardingRules.targetSpace(OnboardingRules.steps[0]))
        assertEquals(CompanionSpace.DISCOVER, OnboardingRules.targetSpace(OnboardingRules.steps[1]))
        assertEquals(CompanionSpace.DISCOVER, OnboardingRules.targetSpace(OnboardingRules.steps[2]))
        assertEquals(CompanionSpace.READING, OnboardingRules.targetSpace(OnboardingRules.steps[3]))
        assertEquals(CompanionSpace.SYNTHESIS, OnboardingRules.targetSpace(OnboardingRules.steps[4]))
        assertEquals(CompanionSpace.REVIEW, OnboardingRules.targetSpace(OnboardingRules.steps[5]))
        OnboardingRules.steps.forEach { step ->
            assertTrue(OnboardingRules.targetSpace(step).label in step.targetLabel)
        }
        assertNotNull(OnboardingRules.stepById("review"))
        assertNull(OnboardingRules.stepById("unknown"))
    }

    @Test
    fun `onboarding facts come from real app and companion state only`() {
        val project = ProjectSummary(id = "p1", title = "课题")
        val empty = onboardingFactsFor(AppUiState(), CompanionUiState(), project)
        assertEquals(OnboardingFacts(), empty)

        val app = AppUiState(
            library = PapersLibraryUiState(projectId = "p1", total = 7),
            ai = AiUiState(settings = AiSettings(enabled = true), hasKey = true),
        )
        val companion = CompanionUiState(
            projectId = "p1",
            profiles = listOf(ModelProfile(id = "m1", kind = "chat", enabled = true)),
            evidence = listOf(
                EvidenceCardDto(id = "e1", status = "active"),
                EvidenceCardDto(id = "e2", status = "stale"),
            ),
            claims = listOf(ClaimLinkDto(id = "c1", status = "accepted")),
            suggestions = listOf(EditorSuggestion(id = "s1", status = "pending")),
            audit = ReviewAuditUiState(savedReports = listOf(ReviewReportMeta(id = "r1"))),
        )
        val facts = onboardingFactsFor(app, companion, project)
        assertTrue(facts.profilesConfigured)
        assertEquals(7, facts.papers)
        assertEquals(2, facts.evidence)
        assertEquals(2, facts.claimsOrSuggestions)
        assertTrue(facts.reviewOrDecisions)
        assertEquals(6, OnboardingRules.progress(facts).completed)

        // Companion state from another project must not leak facts into this project.
        val stale = onboardingFactsFor(
            AppUiState(
                library = PapersLibraryUiState(projectId = "p2", total = 4),
                ai = AiUiState(settings = AiSettings(enabled = true), hasKey = false),
            ),
            companion.copy(projectId = "p2"),
            project,
        )
        assertEquals(0, stale.papers)
        // Profile list is global (models.profiles.get), not project-scoped; the legacy AI key is global too.
        assertTrue(stale.profilesConfigured)
        assertEquals(0, stale.evidence)
        assertFalse(stale.reviewOrDecisions)
    }

    @Test
    fun `concept slides and coach tips support interactive onboarding`() {
        assertEquals(4, OnboardingRules.conceptSlides.size)
        assertEquals(4, OnboardingRules.conceptSlides.map { it.id }.distinct().size)
        OnboardingRules.conceptSlides.forEach { slide ->
            assertTrue(slide.number.length == 2)
            assertTrue(slide.badge.isNotBlank())
            assertTrue(slide.title.isNotBlank())
            assertTrue(slide.summary.isNotBlank())
            assertTrue(slide.highlights.size >= 3)
            assertTrue(slide.actionLabel.isNotBlank())
            assertNotNull(slide.targetSpace)
        }
        OnboardingRules.steps.forEach { step ->
            assertTrue(step.conceptTitle.isNotBlank())
            assertTrue(step.coachTip.isNotBlank())
        }
    }
}
