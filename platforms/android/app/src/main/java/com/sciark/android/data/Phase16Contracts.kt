package com.sciark.android.data

/** Phase 16 (0.40.0): offline sandbox demo project and V2 hub feature descriptors. */
object Phase16Rules {
    val hubModules: List<String> = listOf(
        "plan",
        "practice",
        "screening",
        "deliverables",
        "privacy",
        "backup",
        "share",
    )

    fun isDemoTitle(title: String): Boolean =
        title.contains("示例数据") || title.contains("Demo", ignoreCase = true)
}
