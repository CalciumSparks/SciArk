package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * Phase 8 (0.32.0) contracts: cross-model adversarial review independence check and local
 * workflow checkpoint models.
 */
@Serializable
data class WorkflowOptionDto(
    val id: String = "",
    val label: String = "",
    val reason: String = "",
    val recommended: Boolean = false,
)

@Serializable
data class WorkflowStepDto(
    val id: String = "",
    val title: String = "",
    val kind: String = "",
    val group: String = "",
    val summary: String = "",
    val status: String = "pending",
    val attempt: Int = 1,
    val note: String = "",
    val profileId: String? = null,
    val selectedOption: String? = null,
    val options: List<WorkflowOptionDto> = emptyList(),
)

@Serializable
data class WorkflowRunDto(
    val id: String = "",
    val projectId: String = "",
    val templateId: String = "",
    val status: String = "",
    val currentStep: Int = 0,
    val steps: List<WorkflowStepDto> = emptyList(),
)

object Phase8Rules {
    fun areModelsIndependent(
        executorTransport: String,
        executorBaseUrl: String,
        executorModel: String,
        reviewerTransport: String,
        reviewerBaseUrl: String,
        reviewerModel: String,
    ): Boolean {
        if (reviewerTransport.trim().equals("local-cli", ignoreCase = true)) {
            return false
        }
        val sameTransport = executorTransport.trim().equals(reviewerTransport.trim(), ignoreCase = true)
        val sameUrl = executorBaseUrl.trim().trimEnd('/').equals(reviewerBaseUrl.trim().trimEnd('/'), ignoreCase = true)
        val sameModel = executorModel.trim().equals(reviewerModel.trim(), ignoreCase = true)
        return !(sameTransport && sameUrl && sameModel)
    }

    fun isValidRole(role: String): Boolean =
        role.trim().lowercase() in setOf("executor", "reviewer")
}
