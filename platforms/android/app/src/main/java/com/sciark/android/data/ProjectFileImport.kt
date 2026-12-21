package com.sciark.android.data

import java.io.ByteArrayOutputStream
import java.io.InputStream
import kotlinx.serialization.SerializationException

class ProjectFileException(message: String, cause: Throwable? = null) : Exception(message, cause)

/** Bounded, background-friendly import of a SciArk project JSON file. */
object ProjectFileImport {
    const val MAX_PROJECT_FILE_BYTES: Int = 512 * 1024

    /** Reads at most [maxBytes]; an oversized stream is rejected instead of being buffered whole. */
    fun readUtf8(input: InputStream, maxBytes: Int = MAX_PROJECT_FILE_BYTES): String {
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(8 * 1024)
        var total = 0
        input.use { stream ->
            while (true) {
                val read = stream.read(buffer)
                if (read < 0) break
                total += read
                if (total > maxBytes) {
                    throw ProjectFileException("项目文件过大：上限 ${maxBytes / 1024} KiB")
                }
                output.write(buffer, 0, read)
            }
        }
        return output.toString(Charsets.UTF_8.name()).removePrefix("\uFEFF")
    }

    /** Validates byte size again and decodes the ProjectSummary shape; call off the main thread. */
    fun decode(content: String, maxBytes: Int = MAX_PROJECT_FILE_BYTES): ProjectSummary {
        val bytes = content.toByteArray(Charsets.UTF_8)
        if (bytes.size > maxBytes) {
            throw ProjectFileException("项目文件过大：上限 ${maxBytes / 1024} KiB")
        }
        return try {
            CoreContract.json.decodeFromString(ProjectSummary.serializer(), content)
        } catch (e: SerializationException) {
            throw ProjectFileException("无法读取项目文件：不是有效的 SciArk 项目 JSON", e)
        } catch (e: IllegalArgumentException) {
            throw ProjectFileException("无法读取项目文件：不是有效的 SciArk 项目 JSON", e)
        }
    }
}
