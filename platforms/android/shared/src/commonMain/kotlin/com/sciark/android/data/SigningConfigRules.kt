package com.sciark.android.data

/**
 * Phase 6 (0.29): pure rules for the Android release signing status, shared by the Gradle
 * verification task and unit tests. Secrets are never included in any status output — only
 * the env key names and a boolean "present" flag.
 */
data class SigningConfigStatus(
    val configured: Boolean,
    val missingKeys: List<String>,
    val statusLine: String,
    val detail: String,
)

object SigningConfigRules {
    const val STATUS_CONFIGURED: String = "signed-release-configured"
    const val STATUS_UNSIGNED: String = "unsigned-release-default"

    /** The four environment variables required for a signed release; order is fixed in messages. */
    val requiredKeys: List<String> = listOf(
        "SCIARK_KEYSTORE_PATH",
        "SCIARK_KEYSTORE_PASSWORD",
        "SCIARK_KEY_ALIAS",
        "SCIARK_KEY_PASSWORD",
    )

    fun status(env: Map<String, String>): SigningConfigStatus {
        val missing = requiredKeys.filter { key -> env[key]?.trim().isNullOrEmpty() }
        val configured = missing.isEmpty()
        val statusLine = if (configured) STATUS_CONFIGURED else STATUS_UNSIGNED
        val detail = if (configured) {
            "release signing is configured from environment variables; secret values are not printed"
        } else {
            "release stays unsigned by default; missing: ${missing.joinToString(", ")}"
        }
        return SigningConfigStatus(
            configured = configured,
            missingKeys = missing,
            statusLine = statusLine,
            detail = detail,
        )
    }

    /**
     * Mask a secret for any diagnostic line: returns only a presence marker, never the value
     * or even its length. [isPresent] exists so callers can log per-key presence safely.
     */
    fun isPresent(env: Map<String, String>, key: String): Boolean =
        !env[key]?.trim().isNullOrEmpty()

    /** One-line report written to build/reports/signing-config.txt by Gradle. */
    fun report(env: Map<String, String>): String {
        val result = status(env)
        return buildString {
            appendLine("status=${result.statusLine}")
            appendLine("configured=${result.configured}")
            append("missing=${result.missingKeys.joinToString(",")}")
        }
    }
}
