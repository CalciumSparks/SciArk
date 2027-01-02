import type { ModelChatMessage } from './core';

export interface RedactionSummary {
  email: number;
  phone: number;
  idCard: number;
  ip: number;
  total: number;
  hasAny: boolean;
  describe: () => string;
}

export interface RedactionOutcome {
  messages: ModelChatMessage[];
  summary: RedactionSummary;
}

const EMAIL_REGEX = /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g;
const ID_CARD_REGEX = /(?<![0-9A-Za-z])\d{17}[0-9Xx](?![0-9A-Za-z])/g;
const PHONE_REGEX = /(?<!\d)1[3-9]\d{9}(?!\d)/g;
const IP_REGEX =
  /(?<!\d)(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\.){3}(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(?!\d)/g;

function buildSummary(email: number, phone: number, idCard: number, ip: number): RedactionSummary {
  const total = email + phone + idCard + ip;
  return {
    email,
    phone,
    idCard,
    ip,
    total,
    hasAny: total > 0,
    describe: () =>
      total === 0
        ? '未检测到需要脱敏的邮箱、手机号、证件号或 IP。'
        : `发送前脱敏：将替换 ${total} 处（邮箱 ${email} / 手机号 ${phone} / 证件号 ${idCard} / IP ${ip}）。`,
  };
}

/**
 * Deterministic, local-only redaction applied to outbound AI messages before leaving the device.
 * Mirrors Android `RedactionRules.kt`. The placeholder map exists only in memory for a single send.
 */
export function redactMessages(messages: ModelChatMessage[]): RedactionOutcome {
  const placeholders = new Map<string, string>();
  const counts = { email: 0, phone: 0, idCard: 0, ip: 0 };
  const seq = { email: 0, phone: 0, idCard: 0, ip: 0 };

  const replaceWith = (
    text: string,
    regex: RegExp,
    kind: 'email' | 'phone' | 'idCard' | 'ip',
    label: string,
  ): string => {
    regex.lastIndex = 0;
    return text.replace(regex, (match) => {
      counts[kind] += 1;
      const key = `${kind}:${match}`;
      let placeholder = placeholders.get(key);
      if (!placeholder) {
        seq[kind] += 1;
        placeholder = `[${label}${seq[kind]}]`;
        placeholders.set(key, placeholder);
      }
      return placeholder;
    });
  };

  const redacted = messages.map((msg) => {
    let content = msg.content;
    content = replaceWith(content, EMAIL_REGEX, 'email', '邮箱');
    content = replaceWith(content, ID_CARD_REGEX, 'idCard', '证件号');
    content = replaceWith(content, PHONE_REGEX, 'phone', '手机号');
    content = replaceWith(content, IP_REGEX, 'ip', 'IP');
    return { ...msg, content };
  });

  return {
    messages: redacted,
    summary: buildSummary(counts.email, counts.phone, counts.idCard, counts.ip),
  };
}

export function redactText(text: string): { text: string; summary: RedactionSummary } {
  const outcome = redactMessages([{ role: 'user', content: text }]);
  return {
    text: outcome.messages[0]?.content ?? text,
    summary: outcome.summary,
  };
}
