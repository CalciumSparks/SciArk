package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase18ContractsTest {
    @Test
    fun `extraction cell status validation`() {
        assertTrue(Phase18Rules.isValidCellStatus("extracted"))
        assertTrue(Phase18Rules.isValidCellStatus("not_reported"))
        assertTrue(Phase18Rules.isValidCellStatus("ambiguous"))
        assertFalse(Phase18Rules.isValidCellStatus("guessed"))
    }
}
