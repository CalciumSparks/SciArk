package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase8ContractsTest {

    @Test
    fun `adversarial review requires distinct model and forbids local-cli reviewer`() {
        assertFalse(
            Phase8Rules.areModelsIndependent(
                "byok", "https://api.example.com/v1", "gpt-a",
                "byok", "https://api.example.com/v1", "gpt-a",
            )
        )
        assertTrue(
            Phase8Rules.areModelsIndependent(
                "byok", "https://api.example.com/v1", "gpt-a",
                "byok", "https://api.example.com/v1", "gpt-b",
            )
        )
        assertFalse(
            Phase8Rules.areModelsIndependent(
                "openai", "https://api.tokendance.ai/v1", "gpt-a",
                "local-cli", "", "claude",
            )
        )
        assertTrue(Phase8Rules.isValidRole("executor"))
        assertTrue(Phase8Rules.isValidRole("reviewer"))
        assertFalse(Phase8Rules.isValidRole("admin"))
    }
}
