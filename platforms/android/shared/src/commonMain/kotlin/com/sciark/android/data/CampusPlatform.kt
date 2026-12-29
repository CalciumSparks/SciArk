package com.sciark.android.data

/** Platform-specific current UTC timestamp in ISO-8601 format. */
expect fun currentUtcIso(): String

/** Pure Kotlin RFC 3986 UTF-8 URL query encoder (avoids `java.net.URLEncoder`). */
internal fun encodeUriComponentUtf8(value: String): String {
    val bytes = value.encodeToByteArray()
    val hex = "0123456789ABCDEF"
    val sb = StringBuilder(bytes.size * 2)
    for (b in bytes) {
        val v = b.toInt() and 0xFF
        val c = v.toChar()
        val unreserved = (c in 'A'..'Z') || (c in 'a'..'z') || (c in '0'..'9') ||
            c == '-' || c == '_' || c == '.' || c == '~'
        if (unreserved) {
            sb.append(c)
        } else {
            sb.append('%')
            sb.append(hex[v ushr 4])
            sb.append(hex[v and 0x0F])
        }
    }
    return sb.toString()
}
