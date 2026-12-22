package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 0.24 项目文件夹规则：与内核 validate_workspace_dir / project_workspace_dir 对齐。 */
class ProjectWorkspaceRulesTest {

    @Test
    fun `isAbsolute accepts posix drive and unc roots`() {
        assertTrue(ProjectWorkspaceRules.isAbsolute("/storage/emulated/0/SciArkProjects"))
        assertTrue(ProjectWorkspaceRules.isAbsolute("  /data/sciark/projects/p1  "))
        assertTrue(ProjectWorkspaceRules.isAbsolute("C:\\Users\\demo\\SciArkProjects"))
        assertTrue(ProjectWorkspaceRules.isAbsolute("d:/Projects/SciArk"))
        assertTrue(ProjectWorkspaceRules.isAbsolute("\\\\server\\share\\SciArk"))
    }

    @Test
    fun `isAbsolute rejects relative and malformed paths`() {
        assertFalse(ProjectWorkspaceRules.isAbsolute(""))
        assertFalse(ProjectWorkspaceRules.isAbsolute("   "))
        assertFalse(ProjectWorkspaceRules.isAbsolute("projects/demo"))
        assertFalse(ProjectWorkspaceRules.isAbsolute("./SciArkProjects"))
        assertFalse(ProjectWorkspaceRules.isAbsolute("C:"))
        assertFalse(ProjectWorkspaceRules.isAbsolute("C:relative"))
        assertFalse(ProjectWorkspaceRules.isAbsolute("1:/not-a-drive"))
        assertFalse(ProjectWorkspaceRules.isAbsolute("~/SciArkProjects"))
        assertFalse(ProjectWorkspaceRules.isAbsolute("relative\\Windows\\path"))
    }

    @Test
    fun `validate allows blank and absolute paths and rejects relative paths`() {
        assertNull(ProjectWorkspaceRules.validate(""))
        assertNull(ProjectWorkspaceRules.validate("   "))
        assertNull(ProjectWorkspaceRules.validate("/storage/emulated/0/Documents/SciArkProjects"))
        assertNull(ProjectWorkspaceRules.validate("D:\\Research\\SciArk"))

        assertEquals(
            "项目文件夹必须是绝对路径（以 / 或盘符开头）",
            ProjectWorkspaceRules.validate("Documents/SciArkProjects"),
        )
        assertEquals(
            "项目文件夹必须是绝对路径（留空恢复默认目录）",
            ProjectWorkspaceRules.validate(
                "Documents/SciArkProjects",
                ProjectWorkspaceRules.INVALID_DESK_MESSAGE,
            ),
        )
    }

    @Test
    fun `validate rejects control characters and overlong paths like the core`() {
        assertEquals(
            "项目文件夹不能包含控制字符",
            ProjectWorkspaceRules.validate("/tmp/bad\u0007name"),
        )
        val tooLong = "/" + "a".repeat(ProjectWorkspaceRules.MAX_DIR_CHARS)
        assertEquals(
            "项目文件夹不能超过 ${ProjectWorkspaceRules.MAX_DIR_CHARS} 个字符",
            ProjectWorkspaceRules.validate(tooLong),
        )
        val atLimit = "/" + "a".repeat(ProjectWorkspaceRules.MAX_DIR_CHARS - 1)
        assertNull(ProjectWorkspaceRules.validate(atLimit))
    }

    @Test
    fun `resolvedLabel prefers explicit workspaceDir and falls back to default folder`() {
        val explicit = ProjectSummary(
            id = "p1",
            title = "课题",
            workspaceDir = "/storage/emulated/0/SciArkProjects/p1",
        )
        assertEquals(
            "/storage/emulated/0/SciArkProjects/p1",
            ProjectWorkspaceRules.resolvedLabel(explicit, dataDir = "/data/sciark"),
        )

        val legacy = ProjectSummary(id = "p2", title = "旧内核课题")
        assertEquals(
            "/data/sciark/projects/p2",
            ProjectWorkspaceRules.resolvedLabel(legacy, dataDir = "/data/sciark"),
        )
        assertEquals(
            "<数据目录>/projects/p2",
            ProjectWorkspaceRules.resolvedLabel(legacy, dataDir = ""),
        )
        assertEquals(
            "/data/sciark/projects/p2",
            ProjectWorkspaceRules.resolvedLabel(workspaceDir = null, projectId = "p2", dataDir = "/data/sciark/"),
        )
        assertEquals(
            "C:/SciArk/p1",
            ProjectWorkspaceRules.resolvedLabel(workspaceDir = " C:/SciArk/p1 ", projectId = "p1", dataDir = ""),
        )
        assertEquals(
            "/data/sciark/projects/p1",
            ProjectWorkspaceRules.resolvedLabel(workspaceDir = "   ", projectId = "p1", dataDir = "/data/sciark"),
        )
    }
}
