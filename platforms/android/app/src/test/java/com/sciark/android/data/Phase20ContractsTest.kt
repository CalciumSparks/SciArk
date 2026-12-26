package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase20ContractsTest {
    @Test
    fun `sync conflict resolution choices`() {
        assertTrue(Phase20Rules.isValidConflictChoice("keep_local"))
        assertTrue(Phase20Rules.isValidConflictChoice("accept_remote"))
        assertTrue(Phase20Rules.isValidConflictChoice("keep_both"))
        assertFalse(Phase20Rules.isValidConflictChoice("silent_overwrite"))
    }
}
