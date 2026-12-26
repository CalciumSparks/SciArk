package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase14ContractsTest {
    @Test
    fun `citation style export format and letter kind validation`() {
        assertTrue(Phase14Rules.isValidCitationStyle("gb-t-7714"))
        assertTrue(Phase14Rules.isValidCitationStyle("author-date-apa"))
        assertFalse(Phase14Rules.isValidCitationStyle("custom-fake"))
        assertTrue(Phase14Rules.isValidExportFormat("docx"))
        assertFalse(Phase14Rules.isValidExportFormat("exe"))
        assertTrue(Phase14Rules.isValidLetterKind("rebuttal"))
        assertFalse(Phase14Rules.isValidLetterKind("spam"))
    }
}
