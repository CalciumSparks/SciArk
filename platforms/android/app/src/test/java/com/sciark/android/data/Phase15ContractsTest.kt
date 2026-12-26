package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase15ContractsTest {
    @Test
    fun `share scope validation`() {
        assertTrue(Phase15Rules.isValidShareScope("draft"))
        assertTrue(Phase15Rules.isValidShareScope("evidence"))
        assertTrue(Phase15Rules.isValidShareScope("notes"))
        assertTrue(Phase15Rules.isValidShareScope("review"))
        assertFalse(Phase15Rules.isValidShareScope("secrets"))
    }
}
