package com.sciark.android.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** M5.1 更新检查契约测试：JSON 形状、参数构造、仓库方法名与失败映射。 */
class UpdateContractsTest {

    @Test
    fun `update settings default to unconfigured`() {
        assertEquals("", UpdateSettings().manifestUrl)
        assertEquals("", UpdateSettingsResult().settings.manifestUrl)

        val encoded = CoreContract.json.encodeToString(
            UpdateSettingsResult.serializer(),
            UpdateSettingsResult(),
        )
        assertEquals("""{"settings":{"manifestUrl":""}}""", encoded)

        val decoded = CoreContract.json.decodeFromString(
            UpdateSettingsResult.serializer(),
            """{"settings":{}}""",
        )
        assertEquals("", decoded.settings.manifestUrl)
    }

    @Test
    fun `update settings round trip keeps manifest url`() {
        val settings = UpdateSettings(manifestUrl = "https://example.com/sciark-release.json")
        val encoded = CoreContract.json.encodeToString(UpdateSettings.serializer(), settings)
        assertEquals("""{"manifestUrl":"https://example.com/sciark-release.json"}""", encoded)

        val decoded = CoreContract.json.decodeFromString(UpdateSettings.serializer(), encoded)
        assertEquals(settings, decoded)
    }

    @Test
    fun `check result decodes full payload and asset`() {
        val payload = """
            {
              "current": "0.14.0",
              "latest": "0.15.0",
              "available": true,
              "channel": "stable",
              "notes": "更新检查与签名说明",
              "asset": {
                "file": "SciArk-android-0.15.0.apk",
                "bytes": 1048576,
                "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
              },
              "checkedAt": "2026-12-01T12:00:00Z"
            }
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(UpdateCheckResult.serializer(), payload)

        assertEquals("0.14.0", result.current)
        assertEquals("0.15.0", result.latest)
        assertTrue(result.available)
        assertEquals("stable", result.channel)
        assertEquals("更新检查与签名说明", result.notes)
        assertEquals("SciArk-android-0.15.0.apk", result.asset?.file)
        assertEquals(1048576L, result.asset?.bytes)
        assertEquals(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            result.asset?.sha256,
        )
        assertEquals("2026-12-01T12:00:00Z", result.checkedAt)
    }

    @Test
    fun `check result tolerates missing asset and unknown fields`() {
        val payload = """
            {
              "current": "0.14.0",
              "latest": "0.15.0",
              "available": false,
              "channel": "stable",
              "notes": "",
              "checkedAt": "2026-12-01T12:00:00Z",
              "futureField": {"ignored": true}
            }
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(UpdateCheckResult.serializer(), payload)

        assertFalse(result.available)
        assertNull(result.asset)
        assertEquals("", result.notes)
    }

    @Test
    fun `check update params omit blank fields but keep android platform`() {
        val blank = CoreContract.checkUpdateParams("", UpdateRules.PLATFORM_ANDROID)
        assertEquals("""{"platform":"android"}""", blank.toString())

        val both = CoreContract.checkUpdateParams(
            "  https://example.com/release.json  ",
            " ANDROID ",
        )
        assertEquals(
            """{"manifestUrl":"https://example.com/release.json","platform":"android"}""",
            both.toString(),
        )

        val noPlatform = CoreContract.checkUpdateParams("", "")
        assertEquals("{}", noPlatform.toString())
    }

    @Test
    fun `save update settings params trim url and allow empty`() {
        val saved = CoreContract.saveUpdateSettingsParams("  https://example.com/r.json ")
        assertEquals("""{"manifestUrl":"https://example.com/r.json"}""", saved.toString())

        val cleared = CoreContract.saveUpdateSettingsParams("")
        assertEquals("""{"manifestUrl":""}""", cleared.toString())

        assertEquals("{}", CoreContract.updateSettingsParams().toString())
    }

    @Test
    fun `repository uses m5_1 method names and returns parsed results`() {
        val core = RecordingCore()
        val repository = ProjectRepository(core = core, newRequestId = { "test-request" })

        assertEquals("", repository.updateSettings().manifestUrl)
        val saved = repository.saveUpdateSettings("  https://example.com/release.json  ")
        assertEquals("https://example.com/release.json", saved.manifestUrl)
        val checked = repository.checkUpdate("https://example.com/release.json")

        assertEquals(
            listOf("app.updateSettings", "app.saveUpdateSettings", "app.checkUpdate"),
            core.methods,
        )
        val saveParams = core.params[1] as JsonObject
        assertEquals(
            "https://example.com/release.json",
            saveParams["manifestUrl"]?.jsonPrimitive?.content,
        )
        val checkParams = core.params[2] as JsonObject
        assertEquals(
            "https://example.com/release.json",
            checkParams["manifestUrl"]?.jsonPrimitive?.content,
        )
        assertEquals("android", checkParams["platform"]?.jsonPrimitive?.content)

        assertEquals("0.15.0", checked.latest)
        assertTrue(checked.available)
        assertEquals("SciArk-android-0.15.0.apk", checked.asset?.file)
        assertEquals(1048576L, checked.asset?.bytes)
    }

    @Test
    fun `missing core method maps to chinese hint instead of fake result`() {
        val core = object : SciArkCoreClient {
            override fun invoke(request: String): String =
                """{"id":"test-request","ok":false,"error":{"code":"unsupported_method","message":"unknown method"}}"""
        }
        val repository = ProjectRepository(core = core, newRequestId = { "test-request" })

        try {
            repository.updateSettings()
            fail("应当抛出 CoreException")
        } catch (e: CoreException) {
            assertEquals("unsupported_method", e.code)
            assertEquals(
                "当前原生内核尚未包含更新检查（需要 0.15.0）",
                UpdateRules.describeFailure("读取更新设置", e),
            )
        }
    }

    @Test
    fun `describe failure keeps code for other errors`() {
        assertEquals(
            "检查更新失败：无法连接发布清单（network_error）",
            UpdateRules.describeFailure(
                "检查更新",
                CoreException("network_error", "无法连接发布清单"),
            ),
        )
        assertEquals(
            "检查更新失败：超时",
            UpdateRules.describeFailure("检查更新", IllegalStateException("超时")),
        )
    }

    @Test
    fun `manifest url validation covers empty url http and absolute path`() {
        assertNull(UpdateRules.validateManifestUrl(""))
        assertNull(UpdateRules.validateManifestUrl("https://example.com/sciark-release.json"))
        assertNull(UpdateRules.validateManifestUrl("http://127.0.0.1:8080/release.json"))
        assertNull(UpdateRules.validateManifestUrl("/home/user/release.json"))
        assertNull(UpdateRules.validateManifestUrl("D:\\releases\\release.json"))
        assertEquals(
            "发布清单地址必须是 http(s) URL 或本机绝对路径",
            UpdateRules.validateManifestUrl("ftp://example.com/release.json"),
        )
        assertTrue(UpdateRules.validateManifestUrl("not a url") != null)
        assertTrue(UpdateRules.validateManifestUrl("https://example.com/${"a".repeat(500)}") != null)
    }

    @Test
    fun `status label asset summary and byte formatting`() {
        assertEquals("有新版本", UpdateRules.statusLabel(true))
        assertEquals("已是最新", UpdateRules.statusLabel(false))
        assertEquals("清单未附带 Android 资产", UpdateRules.assetSummary(null))
        assertEquals(
            "SciArk-android.apk · 2.0 KB",
            UpdateRules.assetSummary(ReleaseAsset(file = "SciArk-android.apk", bytes = 2048L)),
        )
        assertEquals("512 B", UpdateRules.formatBytes(512L))
        assertEquals("2.0 KB", UpdateRules.formatBytes(2048L))
        assertEquals("64.0 KB", UpdateRules.formatBytes(65536L))
        assertEquals("1.0 MB", UpdateRules.formatBytes(1024L * 1024L))
    }

    /** 只读内核替身：记录方法名与参数，返回协议形状的固定响应。 */
    private class RecordingCore : SciArkCoreClient {
        val methods = mutableListOf<String>()
        val params = mutableListOf<kotlinx.serialization.json.JsonElement>()

        override fun invoke(request: String): String {
            val parsed = CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
            methods += parsed.method
            params += parsed.params
            return when (parsed.method) {
                "app.updateSettings" ->
                    """{"id":"test-request","ok":true,"result":{"settings":{"manifestUrl":""}}}"""

                "app.saveUpdateSettings" -> {
                    val url = (parsed.params as JsonObject)["manifestUrl"]
                        ?.jsonPrimitive
                        ?.content
                        .orEmpty()
                    """{"id":"test-request","ok":true,"result":{"settings":{"manifestUrl":"$url"}}}"""
                }

                "app.checkUpdate" -> """
                    {"id":"test-request","ok":true,"result":{
                      "current":"0.14.0",
                      "latest":"0.15.0",
                      "available":true,
                      "channel":"stable",
                      "notes":"更新检查与签名说明",
                      "asset":{
                        "file":"SciArk-android-0.15.0.apk",
                        "bytes":1048576,
                        "sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                      },
                      "checkedAt":"2026-12-01T12:00:00Z"
                    }}
                """.trimIndent()

                else -> """{"id":"test-request","ok":false,"error":{"code":"unsupported_method","message":"unexpected"}}"""
            }
        }
    }
}
