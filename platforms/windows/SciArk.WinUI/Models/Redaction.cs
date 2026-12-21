using System.Text.RegularExpressions;

namespace SciArk.WinUI.Models;

/// <summary>Counts of sensitive spans detected in one outbound AI request.</summary>
public sealed record RedactionSummary(int Email, int Phone, int IdCard, int Ip)
{
    public int Total => Email + Phone + IdCard + Ip;
    public bool HasAny => Total > 0;

    public string Describe() => Total == 0
        ? "未检测到需要脱敏的邮箱、手机号、证件号或 IP。"
        : $"发送前脱敏：将替换 {Total} 处（邮箱 {Email} / 手机号 {Phone} / 证件号 {IdCard} / IP {Ip}）。";
}

public sealed record RedactionOutcome(List<DeskTaskMessage> Messages, RedactionSummary Summary);

/// <summary>
/// Deterministic, local-only redaction applied to outbound AI messages (0.23, inspired by 研序).
/// The replacement map lives only in memory for one send; nothing is written to disk. Detection
/// is deliberately conservative and users still confirm the egress scope before sending.
/// </summary>
public static class Redaction
{
    private static readonly Regex EmailRegex = new(
        @"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}",
        RegexOptions.Compiled | RegexOptions.CultureInvariant);

    private static readonly Regex IdCardRegex = new(
        @"(?<![0-9A-Za-z])[0-9]{17}[0-9Xx](?![0-9A-Za-z])",
        RegexOptions.Compiled | RegexOptions.CultureInvariant);

    private static readonly Regex PhoneRegex = new(
        @"(?<![0-9])1[3-9][0-9]{9}(?![0-9])",
        RegexOptions.Compiled | RegexOptions.CultureInvariant);

    private static readonly Regex IpRegex = new(
        @"(?<![0-9])(?:(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])\.){3}(?:25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])(?![0-9])",
        RegexOptions.Compiled | RegexOptions.CultureInvariant);

    /// <summary>Redact one text block; numbering restarts for each call.</summary>
    public static string RedactText(string text)
    {
        var outcome = RedactMessages([new DeskTaskMessage { Role = "user", Content = text }]);
        return outcome.Messages[0].Content;
    }

    /// <summary>Count what would be redacted without exposing the redacted text.</summary>
    public static RedactionSummary Summarize(IReadOnlyList<DeskTaskMessage> messages) =>
        RedactMessages(messages).Summary;

    /// <summary>
    /// Redact every message while sharing one placeholder map so the same email or phone number
    /// receives the same numbered placeholder across system/user messages.
    /// </summary>
    public static RedactionOutcome RedactMessages(IReadOnlyList<DeskTaskMessage> messages)
    {
        var state = new State();
        var redacted = new List<DeskTaskMessage>(messages.Count);
        foreach (var message in messages)
        {
            var content = message.Content ?? string.Empty;
            content = Replace(content, EmailRegex, "email", "邮箱", state, () => state.Email++);
            content = Replace(content, IdCardRegex, "idCard", "证件号", state, () => state.IdCard++);
            content = Replace(content, PhoneRegex, "phone", "手机号", state, () => state.Phone++);
            content = Replace(content, IpRegex, "ip", "IP", state, () => state.Ip++);
            redacted.Add(new DeskTaskMessage { Role = message.Role, Content = content });
        }
        return new RedactionOutcome(
            redacted,
            new RedactionSummary(state.Email, state.Phone, state.IdCard, state.Ip));
    }

    private sealed class State
    {
        public Dictionary<string, string> Placeholders { get; } = new(StringComparer.Ordinal);
        public int Email { get; set; }
        public int Phone { get; set; }
        public int IdCard { get; set; }
        public int Ip { get; set; }
        public int EmailSeq { get; set; }
        public int PhoneSeq { get; set; }
        public int IdCardSeq { get; set; }
        public int IpSeq { get; set; }
    }

    private static string Replace(string text, Regex regex, string key, string label, State state, Action count)
    {
        return regex.Replace(text, match =>
        {
            count();
            var mapKey = key + ":" + match.Value;
            if (state.Placeholders.TryGetValue(mapKey, out var existing))
            {
                return existing;
            }
            var seq = key switch
            {
                "email" => ++state.EmailSeq,
                "idCard" => ++state.IdCardSeq,
                "phone" => ++state.PhoneSeq,
                _ => ++state.IpSeq
            };
            var placeholder = $"[{label}{seq}]";
            state.Placeholders[mapKey] = placeholder;
            return placeholder;
        });
    }
}
