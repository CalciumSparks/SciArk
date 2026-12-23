package com.sciark.android

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Phase 6 instrumentation acceptance smoke test: launches the real [MainActivity] (native
 * core when JNI libs are present, otherwise the labelled DemoCore fallback) and asserts the
 * research library launch screen is reachable without assuming seeded user data.
 *
 * Run with a connected device/emulator: ./gradlew connectedDebugAndroidTest
 */
@RunWith(AndroidJUnit4::class)
class CoreFlowSmokeTest {

    @get:Rule
    val composeRule = createAndroidComposeRule<MainActivity>()

    @Test
    fun main_activity_shows_launch_screen_with_research_library_and_new_project_entry() {
        composeRule.waitUntil(timeoutMillis = 10_000) {
            composeRule.onAllNodesWithText("研究项目").fetchSemanticsNodes().isNotEmpty()
        }
        composeRule.onNodeWithText("研究项目").assertIsDisplayed()
        assertTrue(
            "新建研究项目 entry should be present on launch",
            composeRule.onAllNodesWithText("新建研究项目").fetchSemanticsNodes().isNotEmpty(),
        )
        assertTrue(
            "研究入门 entry should be present on launch",
            composeRule.onAllNodesWithText("研究入门").fetchSemanticsNodes().isNotEmpty(),
        )
    }
}
