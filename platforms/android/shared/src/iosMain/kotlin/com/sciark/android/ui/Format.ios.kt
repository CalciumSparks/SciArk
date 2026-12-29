package com.sciark.android.ui

actual fun formatUpdatedAt(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    return iso.take(10).replace('-', '.')
}
