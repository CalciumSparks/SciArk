package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase9ContractsTest {
    @Test
    fun `plan kind and figure revision status validation`() {
        assertTrue(Phase9Rules.isValidPlanKind("milestone"))
        assertTrue(Phase9Rules.isValidPlanKind("review_due"))
        assertFalse(Phase9Rules.isValidPlanKind("invalid"))
        assertTrue(Phase9Rules.isValidRevisionStatus("open"))
        assertTrue(Phase9Rules.isValidRevisionStatus("done"))
        assertFalse(Phase9Rules.isValidRevisionStatus("running"))
    }
}
