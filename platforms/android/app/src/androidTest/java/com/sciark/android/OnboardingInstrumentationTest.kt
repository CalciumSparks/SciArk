package com.sciark.android

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.sciark.android.data.Settings
import com.sciark.android.ui.LaunchUiState
import com.sciark.android.ui.companion.OnboardingChecklistCard
import com.sciark.android.ui.companion.OnboardingFacts
import com.sciark.android.ui.companion.OnboardingRules
import com.sciark.android.ui.launch.LaunchScreen
import com.sciark.android.ui.theme.SciArkTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Phase 6 instrumentation acceptance: pure Compose tests (no native core needed) for the
 * onboarding checklist dialog on the launch screen and the Windows-only completion notes.
 */
@RunWith(AndroidJUnit4::class)
class OnboardingInstrumentationTest {

    @get:Rule
    val composeRule = createComposeRule()

    @Test
    fun launch_screen_opens_onboarding_checklist_dialog_with_windows_notes() {
        composeRule.setContent {
            SciArkTheme {
                LaunchScreen(
                    launch = LaunchUiState(loading = false, projects = emptyList()),
                    coreLabel = "DemoCore",
                    settings = Settings(),
                    onRefresh = {},
                    onOpen = {},
                    onOpenFile = {},
                    onNew = {},
                )
            }
        }
        composeRule.waitForIdle()
        composeRule.onNodeWithText("查看入门步骤")
            .performScrollTo()
            .assertIsDisplayed()
            .performClick()
        composeRule.waitForIdle()
        composeRule.onNodeWithText("研究入门 · 6 步路线").assertIsDisplayed()
        composeRule.onNodeWithText("1. 连接模型").assertIsDisplayed()
        composeRule.onNodeWithText("知道了").assertIsDisplayed()
    }

    @Test
    fun desk_onboarding_card_shows_progress_rows_and_windows_completion_note() {
        composeRule.setContent {
            SciArkTheme {
                OnboardingChecklistCard(
                    facts = OnboardingFacts(profilesConfigured = true, papers = 2, evidence = 1),
                    dismissed = false,
                    onDismiss = {},
                    onReopen = {},
                )
            }
        }
        composeRule.waitForIdle()
        composeRule.onNodeWithText("已完成 4/6").assertIsDisplayed()
        composeRule.onNodeWithText("1. 连接模型").assertIsDisplayed()
        composeRule.onNodeWithText(OnboardingRules.stepById("review")!!.detail).assertIsDisplayed()
        composeRule.onNodeWithText("下一步：生成/确认断言建议（前往「综合」）").assertIsDisplayed()
    }

    @Test
    fun onboarding_steps_keep_the_windows_completion_phrase() {
        assertTrue(OnboardingRules.stepById("models")!!.detail.contains("在 Windows 完成"))
        assertTrue(OnboardingRules.stepById("review")!!.detail.contains("在 Windows 完成"))
    }
}
