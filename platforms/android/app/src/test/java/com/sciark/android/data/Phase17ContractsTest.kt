package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase17ContractsTest {
    @Test
    fun `pdf parser ids and normalized bbox validation`() {
        assertTrue(Phase17Rules.isValidParserId("docling-local"))
        assertTrue(Phase17Rules.isValidParserId("mineru-local"))
        assertFalse(Phase17Rules.isValidParserId("cloud-ocr"))
        assertTrue(Phase17Rules.isValidNormalizedBbox(0.1, 0.2, 0.9, 0.5))
        assertFalse(Phase17Rules.isValidNormalizedBbox(0.5, 0.2, 0.1, 0.5))
    }
}
