package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase10ContractsTest {
    @Test
    fun `screening stage decision and deliverable kind validation`() {
        assertTrue(Phase10Rules.isValidStage("title_abstract"))
        assertTrue(Phase10Rules.isValidStage("fulltext"))
        assertFalse(Phase10Rules.isValidStage("invalid"))

        assertTrue(Phase10Rules.isValidDecision("include"))
        assertTrue(Phase10Rules.isValidDecision("exclude"))
        assertTrue(Phase10Rules.isValidDecision("maybe"))
        assertFalse(Phase10Rules.isValidDecision("auto_accept"))

        assertTrue(Phase10Rules.isValidDeliverableKind("submission-pack"))
        assertTrue(Phase10Rules.isValidDeliverableKind("evidence-table"))
        assertFalse(Phase10Rules.isValidDeliverableKind("unknown-pack"))
    }
}
