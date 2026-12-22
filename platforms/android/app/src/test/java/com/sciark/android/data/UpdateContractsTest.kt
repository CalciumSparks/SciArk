package com.sciark.android.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** M5.1 / 0.24 更新契约测试：JSON 形状、参数构造、仓库方法名与失败映射。 */
class UpdateContractsTest {

    @Test
    fun `update settings default to unconfigured with auto toggles on`() {
        assertEquals("", UpdateSettings().manifestUrl)
        assertEquals("", UpdateSettings().githubRepo)
        assertTrue(UpdateSettings().autoCheck)
        assertTrue(UpdateSettings().autoUpdate)
        assertEquals("", UpdateSettingsResult().settings.manifestUrl)

        val encoded = CoreContract.json.encodeToString(
            UpdateSettingsResult.serializer(),
            UpdateSettingsResult(),
        )
        assertEquals(
            """{"settings":{"manifestUrl":"","githubRepo":"","autoCheck":true,"autoUpdate":true}}""",
            encoded,
        )

        val decoded = CoreContract.json.decodeFromString(
            UpdateSettingsResult.serializer(),
            """{"settings":{}}""",
        )
        assertEquals("", decoded.settings.manifestUrl)
        assertEquals("", decoded.settings.githubRepo)
        assertTrue(decoded.settings.autoCheck)
        assertTrue(decoded.settings.autoUpdate)
    }

    @Test
    fun `update settings round trip keeps manifest url repo and toggles`() {
        val settings = UpdateSettings(
            manifestUrl = "https://example.com/sciark-release.json",
            githubRepo = "CalciumSparks/SciArk",
            autoCheck = false,
            autoUpdate = false,
        )
        val encoded = CoreContract.json.encodeToString(UpdateSettings.serializer(), settings)
        assertEquals(
            """{"manifestUrl":"https://example.com/sciark-release.json","githubRepo":"CalciumSparks/SciArk","autoCheck":false,"autoUpdate":false}""",
            encoded,
        )

        val decoded = CoreContract.json.decodeFromString(UpdateSettings.serializer(), encoded)
        assertEquals(settings, decoded)
    }

    @Test
    fun `check result decodes full payload asset and github source fields`() {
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
              "checkedAt": "2026-12-01T12:00:00Z",
              "source": "github",
              "downloadUrl": "https://github.com/CalciumSparks/SciArk/releases/download/v0.15.0/SciArk-android-0.15.0.apk",
              "releaseUrl": "https://github.com/CalciumSparks/SciArk/releases/tag/v0.15.0",
              "sourceNote": "未配置发布清单地址，已改用 GitHub Release 最新版本清单。"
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
        assertEquals("github", result.source)
        assertEquals(
            "https://github.com/CalciumSparks/SciArk/releases/download/v0.15.0/SciArk-android-0.15.0.apk",
            result.downloadUrl,
        )
        assertEquals("https://github.com/CalciumSparks/SciArk/releases/tag/v0.15.0", result.releaseUrl)
        assertEquals("未配置发布清单地址，已改用 GitHub Release 最新版本清单。", result.sourceNote)
    }

    @Test
    fun `check result tolerates missing asset source fields and unknown fields`() {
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
        assertEquals("", result.source)
        assertNull(result.downloadUrl)
        assertNull(result.releaseUrl)
        assertNull(result.sourceNote)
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
    fun `check update params emit source refresh and github repo when supplied`() {
        val params = CoreContract.checkUpdateParams(
            manifestUrl = "",
            platform = "android",
            source = "auto",
            refresh = false,
            githubRepo = "  CalciumSparks/SciArk  ",
        )
        assertEquals(
            """{"platform":"android","source":"auto","refresh":false,"githubRepo":"CalciumSparks/SciArk"}""",
            params.toString(),
        )

        val githubOnly = CoreContract.checkUpdateParams(
            manifestUrl = "",
            platform = "android",
            source = "github",
            refresh = true,
            githubRepo = "   ",
        )
        assertEquals(
            """{"platform":"android","source":"github","refresh":true}""",
            githubOnly.toString(),
        )

        val blankSource = CoreContract.checkUpdateParams("http://127.0.0.1:9/m.json", "", " ", null, "")
        assertEquals("""{"manifestUrl":"http://127.0.0.1:9/m.json"}""", blankSource.toString())
    }

    @Test
    fun `save update settings params trim url and allow empty`() {
        val saved = CoreContract.saveUpdateSettingsParams("  https://example.com/r.json ")
        assertEquals("""{"manifestUrl":"https://example.com/r.json"}""", saved.toString())

        val cleared = CoreContract.saveUpdateSettingsParams("")
        assertEquals("""{"manifestUrl":""}""", cleared.toString())

        assertEquals("{}", CoreContract.saveUpdateSettingsParams().toString())
        assertEquals("{}", CoreContract.updateSettingsParams().toString())
    }

    @Test
    fun `save update settings params emit all supplied fields and omit nulls`() {
        val all = CoreContract.saveUpdateSettingsParams(
            manifestUrl = "  ",
            githubRepo = "  CalciumSparks/SciArk  ",
            autoCheck = false,
            autoUpdate = true,
        )
        assertEquals(
            """{"manifestUrl":"","githubRepo":"CalciumSparks/SciArk","autoCheck":false,"autoUpdate":true}""",
            all.toString(),
        )

        val repoOnly = CoreContract.saveUpdateSettingsParams(githubRepo = "Other/Repo")
        assertEquals("""{"githubRepo":"Other/Repo"}""", repoOnly.toString())

        val clearedRep = CoreContract.saveUpdateSettingsParams(githubRepo = "   ")
        assertEquals("""{"githubRepo":""}""", clearedRep.toString())

        val toggles = CoreContract.saveUpdateSettingsParams(autoCheck = true, autoUpdate = false)
        assertEquals("""{"autoCheck":true,"autoUpdate":false}""", toggles.toString())
    }

    @Test
    fun `update params encode nulls away when omitted explicitly`() {
        val params = SaveUpdateSettingsParams(manifestUrl = null, githubRepo = "a/b")
        assertEquals(
            """{"githubRepo":"a/b"}""",
            CoreContract.json.encodeToString(SaveUpdateSettingsParams.serializer(), params),
        )
        val check = CheckUpdateParams(manifestUrl = null, platform = null, source = "github")
        assertEquals(
            """{"source":"github"}""",
            CoreContract.json.encodeToString(CheckUpdateParams.serializer(), check),
        )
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
        assertNull(saveParams["githubRepo"])
        assertNull(saveParams["autoCheck"])
        assertNull(saveParams["autoUpdate"])
        val checkParams = core.params[2] as JsonObject
        assertEquals(
            "https://example.com/release.json",
            checkParams["manifestUrl"]?.jsonPrimitive?.content,
        )
        assertEquals("android", checkParams["platform"]?.jsonPrimitive?.content)
        assertNull(checkParams["source"])
        assertNull(checkParams["refresh"])
        assertNull(checkParams["githubRepo"])

        assertEquals("0.15.0", checked.latest)
        assertTrue(checked.available)
        assertEquals("SciArk-android-0.15.0.apk", checked.asset?.file)
        assertEquals(1048576L, checked.asset?.bytes)
        assertEquals("github", checked.source)
        assertEquals(
            "https://github.com/CalciumSparks/SciArk/releases/download/v0.15.0/SciArk-android-0.15.0.apk",
            checked.downloadUrl,
        )
    }

    @Test
    fun `repository sends all update settings and check source fields`() {
        val core = RecordingCore()
        val repository = ProjectRepository(core = core, newRequestId = { "test-request" })

        val saved = repository.saveUpdateSettings(
            manifestUrl = "",
            githubRepo = "  CalciumSparks/SciArk  ",
            autoCheck = false,
            autoUpdate = true,
        )
        assertEquals("CalciumSparks/SciArk", saved.githubRepo)
        assertFalse(saved.autoCheck)
        assertTrue(saved.autoUpdate)

        repository.checkUpdate(
            manifestUrl = "",
            platform = "android",
            source = "auto",
            refresh = true,
            githubRepo = "Other/Repo",
        )

        val saveParams = core.params[0] as JsonObject
        assertEquals("", saveParams["manifestUrl"]?.jsonPrimitive?.content)
        assertEquals("CalciumSparks/SciArk", saveParams["githubRepo"]?.jsonPrimitive?.content)
        assertEquals("false", saveParams["autoCheck"]?.jsonPrimitive?.content)
        assertEquals("true", saveParams["autoUpdate"]?.jsonPrimitive?.content)

        val checkParams = core.params[1] as JsonObject
        assertNull(checkParams["manifestUrl"])
        assertEquals("android", checkParams["platform"]?.jsonPrimitive?.content)
        assertEquals("auto", checkParams["source"]?.jsonPrimitive?.content)
        assertEquals("true", checkParams["refresh"]?.jsonPrimitive?.content)
        assertEquals("Other/Repo", checkParams["githubRepo"]?.jsonPrimitive?.content)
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
    fun `github repo validation covers empty default and invalid slugs`() {
        assertNull(UpdateRules.validateGithubRepo(""))
        assertNull(UpdateRules.validateGithubRepo("   "))
        assertNull(UpdateRules.validateGithubRepo("CalciumSparks/SciArk"))
        assertNull(UpdateRules.validateGithubRepo("  my-org/sciark.app  "))
        assertNull(UpdateRules.validateGithubRepo("a_b/c-d.e"))

        for (bad in listOf(
            "onlyowner",
            "a/b/c",
            "bad owner/repo",
            "owner/repo!",
            "../repo",
            "owner/",
            "/repo",
            "owner/..",
            "owner/.repo",
            "owner/repo.",
            "a".repeat(60) + "/" + "b".repeat(60),
        )) {
            assertTrue("应当拒绝 $bad", UpdateRules.validateGithubRepo(bad) != null)
        }
        assertEquals("CalciumSparks/SciArk", UpdateRules.normalizeGithubRepo("  CalciumSparks/SciArk "))
        assertEquals("（未配置）", UpdateRules.githubRepoLabel(" "))
        assertEquals("CalciumSparks/SciArk", UpdateRules.githubRepoLabel("CalciumSparks/SciArk"))
    }

    @Test
    fun `describe update source labels manifest github and downloads`() {
        assertEquals("GitHub Release", UpdateRules.describeSource("github"))
        assertEquals("发布清单", UpdateRules.describeSource("manifest"))
        assertEquals("—", UpdateRules.describeSource(""))
        assertEquals("尚未检查", UpdateRules.describeUpdateSource(null))
        assertEquals(
            "GitHub Release · 可直接下载更新包",
            UpdateRules.describeUpdateSource(
                UpdateCheckResult(
                    source = "github",
                    downloadUrl = "https://github.com/a/b/releases/download/v1.0.0/x.apk",
                ),
            ),
        )
        assertEquals(
            "发布清单 · 仅比较版本，不提供直接下载地址",
            UpdateRules.describeUpdateSource(UpdateCheckResult(source = "manifest")),
        )
        assertTrue(UpdateRules.DOWNLOAD_BOUNDARY_NOTE.contains("SHA-256"))
        assertTrue(UpdateRules.DEFAULT_GITHUB_REPO == "CalciumSparks/SciArk")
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
                    """{"id":"test-request","ok":true,"result":{"settings":{"manifestUrl":"","githubRepo":"","autoCheck":true,"autoUpdate":true}}}"""

                "app.saveUpdateSettings" -> {
                    val obj = parsed.params as JsonObject
                    val url = obj["manifestUrl"]?.jsonPrimitive?.content.orEmpty()
                    val repo = obj["githubRepo"]?.jsonPrimitive?.content.orEmpty().trim()
                    val autoCheck = obj["autoCheck"]?.jsonPrimitive?.content?.toBoolean() ?: true
                    val autoUpdate = obj["autoUpdate"]?.jsonPrimitive?.content?.toBoolean() ?: true
                    """{"id":"test-request","ok":true,"result":{"settings":{"manifestUrl":"$url","githubRepo":"$repo","autoCheck":$autoCheck,"autoUpdate":$autoUpdate}}}"""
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
                      "checkedAt":"2026-12-01T12:00:00Z",
                      "source":"github",
                      "downloadUrl":"https://github.com/CalciumSparks/SciArk/releases/download/v0.15.0/SciArk-android-0.15.0.apk",
                      "releaseUrl":"https://github.com/CalciumSparks/SciArk/releases/tag/v0.15.0"
                    }}
                """.trimIndent()

                else -> """{"id":"test-request","ok":false,"error":{"code":"unsupported_method","message":"unexpected"}}"""
            }
        }
    }
}
