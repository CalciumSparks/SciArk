package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase16ContractsTest {
    @Test
    fun `sandbox demo title detection and hub modules`() {
        assertTrue(Phase16Rules.isDemoTitle("【示例数据】城市微塑料沉降"))
        assertFalse(Phase16Rules.isDemoTitle("正式毕业论文"))
        assertTrue(Phase16Rules.hubModules.containsAll(listOf("plan", "practice", "screening", "privacy")))
    }
}
