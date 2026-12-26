package com.sciark.android.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class Phase21ContractsTest {
    @Test
    fun validatesComplianceTemplates() {
        assertTrue(Phase21Rules.isValidComplianceTemplate("nature"))
        assertTrue(Phase21Rules.isValidComplianceTemplate("nsfc"))
        assertTrue(Phase21Rules.isValidComplianceTemplate("cn-thesis"))
        assertFalse(Phase21Rules.isValidComplianceTemplate("invalid"))
        assertFalse(Phase21Rules.isValidComplianceTemplate(""))
    }

    @Test
    fun allowsOnlyLoopbackOrStdioMcpEndpoints() {
        assertTrue(Phase21Rules.isAllowedMcpEndpoint("stdio://sciark-mcp"))
        assertTrue(Phase21Rules.isAllowedMcpEndpoint("http://127.0.0.1:8787/mcp"))
        assertTrue(Phase21Rules.isAllowedMcpEndpoint("http://localhost:9000/mcp"))
        assertFalse(Phase21Rules.isAllowedMcpEndpoint("https://remote.example/mcp"))
    }
}
