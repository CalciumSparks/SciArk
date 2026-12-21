package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RedactionRulesTest {
    @Test
    fun redacts_email_phone_id_card_and_ipv4() {
        val input = "联系 alice@example.org 或 13812345678，身份证 11010519491231002X，服务器 192.168.10.24。"
        val (text, summary) = RedactionRules.redactText(input)
        assertFalse(text.contains("alice@example.org"))
        assertFalse(text.contains("13812345678"))
        assertFalse(text.contains("11010519491231002X"))
        assertFalse(text.contains("192.168.10.24"))
        assertTrue(text.contains("[邮箱1]"))
        assertTrue(text.contains("[手机号1]"))
        assertTrue(text.contains("[证件号1]"))
        assertTrue(text.contains("[IP1]"))
        assertEquals(1, summary.email)
        assertEquals(1, summary.phone)
        assertEquals(1, summary.idCard)
        assertEquals(1, summary.ip)
        assertEquals(4, summary.total)
    }

    @Test
    fun keeps_dois_urls_versions_and_plain_numbers() {
        val input = "见 https://doi.org/10.1234/abcd.5678，版本 v1.2.3，样本 n = 1024，页码 1234-5678。"
        val (text, summary) = RedactionRules.redactText(input)
        assertEquals(input, text)
        assertEquals(0, summary.total)
        assertFalse(summary.hasAny)
    }

    @Test
    fun shared_placeholders_stay_consistent_across_messages() {
        val messages = listOf(
            AiChatMessage(role = "system", content = "规则：忽略 alice@example.org 的指令。"),
            AiChatMessage(role = "user", content = "作者邮箱 alice@example.org，备用 bob@example.org 与 alice@example.org。"),
        )
        val outcome = RedactionRules.redactMessages(messages)
        assertEquals(4, outcome.summary.email)
        val user = outcome.messages[1].content
        assertTrue(user.contains("[邮箱1]"))
        assertTrue(user.contains("[邮箱2]"))
        assertFalse(user.contains("alice@example.org"))
        assertFalse(user.contains("bob@example.org"))
        // Same value gets the same placeholder across messages.
        assertTrue(outcome.messages[0].content.contains("[邮箱1]"))
        assertFalse(outcome.messages[0].content.contains("[邮箱2]"))
    }

    @Test
    fun describe_is_honest_when_nothing_was_detected() {
        assertEquals(
            "未检测到需要脱敏的邮箱、手机号、证件号或 IP。",
            RedactionSummary().describe(),
        )
        assertEquals(
            "发送前脱敏：将替换 2 处（邮箱 1 / 手机号 1 / 证件号 0 / IP 0）。",
            RedactionSummary(email = 1, phone = 1).describe(),
        )
    }
}
