package com.sciark.android.data

/**
 * Phase 21 (1.0.0 GA) rules: publisher AI disclosure templates and
 * loopback-only MCP client registry validation.
 */
object Phase21Rules {
    val complianceTemplateIds: List<String> = listOf(
        "nature",
        "elsevier",
        "ieee",
        "acm",
        "nsfc",
        "cn-thesis",
    )

    fun isValidComplianceTemplate(templateId: String?): Boolean =
        !templateId.isNullOrBlank() &&
            complianceTemplateIds.any { it.equals(templateId.trim(), ignoreCase = true) }

    fun isAllowedMcpEndpoint(endpoint: String?): Boolean {
        if (endpoint.isNullOrBlank()) return false
        val trimmed = endpoint.trim()
        return trimmed.startsWith("http://127.0.0.1", ignoreCase = true) ||
            trimmed.startsWith("http://localhost", ignoreCase = true) ||
            trimmed.startsWith("stdio://", ignoreCase = true)
    }
}
