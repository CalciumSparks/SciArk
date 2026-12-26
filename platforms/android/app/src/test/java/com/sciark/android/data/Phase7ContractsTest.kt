package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase7ContractsTest {

    @Test
    fun `skill name validation matches core allow-list`() {
        assertTrue(Phase7Rules.isValidSkillName("systematic-review-outline"))
        assertTrue(Phase7Rules.isValidSkillName("lab1-check"))
        assertFalse(Phase7Rules.isValidSkillName("../evil"))
        assertFalse(Phase7Rules.isValidSkillName("Bad_Name"))
        assertFalse(Phase7Rules.isValidSkillName("-leading-dash"))
        assertFalse(Phase7Rules.isValidSkillName(""))
    }

    @Test
    fun `context estimate computes deterministic buckets and threshold statuses`() {
        val ok = Phase7Rules.estimateContext(
            queryText = "microplastics",
            systemChars = 200,
            evidenceChars = 400,
            outputBudget = 1024,
            contextWindow = 8192,
        )
        assertEquals("sciark-context@1", ok.schema)
        assertTrue(ok.isEstimate)
        assertEquals("ok", ok.status)
        assertEquals(100, ok.breakdown.system)
        assertEquals(200, ok.breakdown.evidence)

        val near = Phase7Rules.estimateContext(
            queryText = "",
            systemChars = 0,
            evidenceChars = 1400,
            outputBudget = 200,
            contextWindow = 1000,
        )
        assertEquals("near_limit", near.status)

        val over = Phase7Rules.estimateContext(
            queryText = "",
            systemChars = 0,
            evidenceChars = 2000,
            outputBudget = 200,
            contextWindow = 1000,
        )
        assertEquals("over_limit", over.status)

        val cjk = Phase7Rules.estimateContext(queryText = "微塑料沉降通量与降雨的关系", systemChars = 0, outputBudget = 0)
        val ascii = Phase7Rules.estimateContext(queryText = "microplastics", systemChars = 0, outputBudget = 0)
        assertTrue(cjk.estimatedTokens > ascii.estimatedTokens)
    }
}
