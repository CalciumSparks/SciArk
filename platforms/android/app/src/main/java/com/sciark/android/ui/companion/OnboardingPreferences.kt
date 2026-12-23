package com.sciark.android.ui.companion

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext

/**
 * Local-only persistence for the onboarding checklist dismissal (a single boolean, no user
 * data). Shared by the launch screen and the companion desk so dismissing in one place hides
 * the card in both, and both expose a small "研究入门" reopen action.
 */
object OnboardingPreferences {
    const val PREFS_NAME: String = "sciark_onboarding"
    const val KEY_DISMISSED: String = "sciark.onboarding.dismissed"

    fun isDismissed(context: Context): Boolean =
        prefs(context).getBoolean(KEY_DISMISSED, false)

    fun setDismissed(context: Context, dismissed: Boolean) {
        prefs(context).edit().putBoolean(KEY_DISMISSED, dismissed).apply()
    }

    private fun prefs(context: Context) =
        context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
}

/** Compose-local remembered dismissal state backed by [OnboardingPreferences]. */
@Stable
class OnboardingDismissedState internal constructor(
    private val context: Context,
    initialDismissed: Boolean,
) {
    var dismissed: Boolean by mutableStateOf(initialDismissed)
        private set

    fun dismiss() {
        dismissed = true
        OnboardingPreferences.setDismissed(context, true)
    }

    fun reopen() {
        dismissed = false
        OnboardingPreferences.setDismissed(context, false)
    }
}

@Composable
fun rememberOnboardingDismissedState(): OnboardingDismissedState {
    val context = LocalContext.current.applicationContext
    return remember(context) {
        OnboardingDismissedState(context, OnboardingPreferences.isDismissed(context))
    }
}
