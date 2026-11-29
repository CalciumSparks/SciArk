using System.Globalization;

namespace SciArk.NativeCore;

/// <summary>Why an invite code could not be resolved to an invite id.</summary>
public enum LanInviteError
{
    None = 0,
    Empty,
    Malformed,
    Unknown,
    Expired
}

/// <summary>
/// Host-side registry of the invite codes this device is currently displaying. The core stores only
/// a SHA-256 of the code, so <c>lan.redeemInvite</c> needs the <c>inviteId</c> that produced it; this
/// board is the in-memory link between a code the user typed in and that id. Nothing is persisted —
/// a restart invalidates displayed codes, which is the intended behaviour.
/// </summary>
public sealed class LanInviteBoard
{
    private readonly object _gate = new();
    private readonly Dictionary<string, Entry> _entries = new(StringComparer.Ordinal);

    public sealed record Entry(string InviteId, string ProjectId, string ProjectTitle, DateTimeOffset ExpiresAt);

    public int Count
    {
        get
        {
            lock (_gate)
            {
                return _entries.Count;
            }
        }
    }

    /// <summary>Remembers a freshly created invite. The code is stored normalized (upper case).</summary>
    public void Track(LanInvite invite, string? projectTitle = null, DateTimeOffset? now = null)
    {
        if (invite is null || string.IsNullOrWhiteSpace(invite.InviteId) || string.IsNullOrWhiteSpace(invite.Code))
        {
            return;
        }

        var code = LanCodes.Normalize(invite.Code);
        if (!LanCodes.IsWellFormed(code))
        {
            return;
        }

        var expires = ParseExpiresAt(invite.ExpiresAt) ?? (now ?? DateTimeOffset.UtcNow).AddMinutes(10);
        lock (_gate)
        {
            _entries[code] = new Entry(
                invite.InviteId,
                invite.ProjectId,
                projectTitle ?? string.Empty,
                expires);
        }
    }

    /// <summary>The core returns RFC 3339 timestamps; tolerate a missing offset.</summary>
    public static DateTimeOffset? ParseExpiresAt(string? text)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            return null;
        }

        return DateTimeOffset.TryParse(
            text,
            CultureInfo.InvariantCulture,
            DateTimeStyles.AssumeUniversal | DateTimeStyles.AdjustToUniversal,
            out var parsed)
            ? parsed
            : null;
    }

    public void Forget(string inviteId)
    {
        if (string.IsNullOrWhiteSpace(inviteId))
        {
            return;
        }

        lock (_gate)
        {
            foreach (var pair in _entries.Where(p => string.Equals(p.Value.InviteId, inviteId, StringComparison.Ordinal)).ToList())
            {
                _entries.Remove(pair.Key);
            }
        }
    }

    /// <summary>Resolves a code without consuming it (the host consumes only after the core accepts).</summary>
    public bool TryResolve(string? code, DateTimeOffset now, out Entry? entry, out LanInviteError error)
    {
        entry = null;
        var normalized = LanCodes.Normalize(code ?? string.Empty);
        if (string.IsNullOrWhiteSpace(normalized))
        {
            error = LanInviteError.Empty;
            return false;
        }

        if (!LanCodes.IsWellFormed(normalized))
        {
            error = LanInviteError.Malformed;
            return false;
        }

        lock (_gate)
        {
            if (!_entries.TryGetValue(normalized, out var found))
            {
                error = LanInviteError.Unknown;
                return false;
            }

            if (found.ExpiresAt <= now)
            {
                _entries.Remove(normalized);
                error = LanInviteError.Expired;
                return false;
            }

            entry = found;
            error = LanInviteError.None;
            return true;
        }
    }

    /// <summary>
    /// Resolves and consumes the code a guest submitted, so a code cannot be redeemed twice from
    /// this device. Failures leave the entry in place unless it already expired.
    /// </summary>
    public bool TryTake(string? code, DateTimeOffset now, out Entry? entry, out string? error)
    {
        if (!TryResolve(code, now, out entry, out var resolveError))
        {
            error = ErrorText(resolveError);
            return false;
        }

        error = null;
        Forget(entry!.InviteId);
        return true;
    }

    public static string ErrorText(LanInviteError error) => error switch
    {
        LanInviteError.Empty => "请输入 8 位配对码。",
        LanInviteError.Malformed => "配对码应为 8 位字母或数字（不含 I、O、0、1）。",
        LanInviteError.Expired => "配对码已过期，请重新生成。",
        LanInviteError.Unknown => "配对码不在本机待配对列表中，请确认后重试。",
        _ => "配对码不可用。"
    };

    /// <summary>Currently displayed codes, newest expiry first.</summary>
    public IReadOnlyList<(string Code, Entry Entry)> Snapshot()
    {
        lock (_gate)
        {
            return _entries
                .OrderByDescending(pair => pair.Value.ExpiresAt)
                .Select(pair => (pair.Key, pair.Value))
                .ToList();
        }
    }

    /// <summary>Removes entries whose expiry has passed; returns how many were removed.</summary>
    public int Prune(DateTimeOffset now)
    {
        lock (_gate)
        {
            var expired = _entries.Where(pair => pair.Value.ExpiresAt <= now).Select(pair => pair.Key).ToList();
            foreach (var code in expired)
            {
                _entries.Remove(code);
            }

            return expired.Count;
        }
    }

    /// <summary>Human countdown used by the invite card ("剩余 9:41" → "9:41").</summary>
    public static string CountdownText(DateTimeOffset expiresAt, DateTimeOffset now)
    {
        var remaining = expiresAt - now;
        if (remaining <= TimeSpan.Zero)
        {
            return "已过期";
        }

        var totalSeconds = (int)Math.Floor(remaining.TotalSeconds);
        return string.Create(CultureInfo.InvariantCulture, $"{totalSeconds / 60}:{totalSeconds % 60:00}");
    }
}
