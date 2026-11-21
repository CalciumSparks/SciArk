package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** M3.1 桌面端排版状态模型：只反映 latex.status，不伪造 PDF 能力。 */
class TypesettingTest {

    @Test
    fun `loading state keeps preview disabled`() {
        val state = Typesetting.loading()
        assertTrue(Typesetting.isPending(state))
        assertEquals("检查中…", Typesetting.badge(state))
        assertEquals("正在检查排版引擎…", Typesetting.headline(state))
        assertTrue(Typesetting.detail(state).contains("latex.status"))
        assertFalse(Typesetting.canCompile(state))
        assertFalse(Typesetting.canRetry(state))
    }

    @Test
    fun `android desktop only status exposes reason and disables pdf`() {
        val state = Typesetting.fromStatus(
            LatexStatus(
                available = false,
                engine = "tectonic",
                reason = "typesetting is desktop-only in M3.1",
            ),
        )
        assertTrue(state.loaded)
        assertFalse(state.available)
        assertEquals("桌面端专属", Typesetting.badge(state))
        assertEquals("Android 端不提供排版", Typesetting.headline(state))
        assertTrue(Typesetting.detail(state).contains("typesetting is desktop-only in M3.1"))
        assertTrue(Typesetting.detail(state).contains("不提供 PDF"))
        assertFalse(Typesetting.canCompile(state))
        assertEquals("编译并预览 PDF（桌面端可用）", Typesetting.actionLabel(state))
        assertTrue(Typesetting.canRetry(state))
    }

    @Test
    fun `available kernel status still cannot preview on android`() {
        val state = Typesetting.fromStatus(
            LatexStatus(
                available = true,
                engine = "tectonic",
                binary = "/usr/bin/tectonic",
                cacheDir = "/home/user/.cache/tectonic",
            ),
        )
        assertTrue(state.available)
        assertEquals("内核报告可用", Typesetting.badge(state))
        assertEquals("内核报告排版引擎可用", Typesetting.headline(state))
        assertTrue(Typesetting.detail(state).contains("/usr/bin/tectonic"))
        assertTrue(Typesetting.detail(state).contains("仍不提供 PDF 预览"))
        // 产品约束：即使内核报告可用，Android 客户端 M3.1 也没有 PDF 编译/预览实现。
        assertFalse(Typesetting.canCompile(state))
    }

    @Test
    fun `status failure is honest about unknown capability`() {
        val state = Typesetting.failure("DemoCore 预览内核不提供 LaTeX 排版（unsupported）")
        assertTrue(state.loaded)
        assertEquals("状态未知", Typesetting.badge(state))
        assertEquals("无法读取排版状态", Typesetting.headline(state))
        assertTrue(Typesetting.detail(state).contains("DemoCore"))
        assertTrue(Typesetting.detail(state).contains("不提供 PDF"))
        assertFalse(Typesetting.canCompile(state))
        assertTrue(Typesetting.canRetry(state))
    }

    @Test
    fun `blank state asks for status check instead of claiming availability`() {
        val state = TypesetUiState()
        assertFalse(state.loaded)
        assertEquals("尚未检查", Typesetting.badge(state))
        assertEquals("尚未检查排版引擎", Typesetting.headline(state))
        assertTrue(Typesetting.detail(state).contains("检查排版状态"))
        assertFalse(Typesetting.canCompile(state))
        assertTrue(Typesetting.canRetry(state))
    }

    @Test
    fun `missing core reason falls back to documented desktop only text`() {
        val state = Typesetting.fromStatus(LatexStatus(available = false, engine = "tectonic"))
        assertTrue(Typesetting.detail(state).contains(Typesetting.DEFAULT_DESKTOP_REASON))
    }

    @Test
    fun `blank failure message gets a readable fallback`() {
        val state = Typesetting.failure("   ")
        assertEquals("无法读取排版状态", state.error)
        assertTrue(Typesetting.detail(state).contains("无法读取排版状态"))
    }
}
