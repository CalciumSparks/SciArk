package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase13ContractsTest {
    @Test
    fun `chat session mode and redaction cap`() {
        assertTrue(Phase13Rules.isValidSessionMode("answer"))
        assertTrue(Phase13Rules.isValidSessionMode("explain"))
        assertFalse(Phase13Rules.isValidSessionMode("auto"))
        assertEquals(200, Phase13Rules.MAX_REDACTION_TERMS)
    }
}
