package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase19ContractsTest {
    @Test
    fun `csl style id validation`() {
        assertTrue(Phase19Rules.isValidCslStyle("gb-t-7714-2015-numeric"))
        assertTrue(Phase19Rules.isValidCslStyle("nature"))
        assertFalse(Phase19Rules.isValidCslStyle("script-style"))
    }
}
