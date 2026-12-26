package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase11ContractsTest {
    @Test
    fun `practice rating validation`() {
        assertTrue(Phase11Rules.isValidRating("again"))
        assertTrue(Phase11Rules.isValidRating("good"))
        assertTrue(Phase11Rules.isValidRating("4"))
        assertFalse(Phase11Rules.isValidRating("skip"))
    }
}
