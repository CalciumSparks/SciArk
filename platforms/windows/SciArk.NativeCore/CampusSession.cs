using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// M2.3.0 client-local campus session state. This is deliberately NOT part of the Rust core
/// protocol: the authenticated session lives in the client's own WebView2 profile and the most the
/// wrapper may store is the user's explicit confirmation of it. See
/// <c>docs/native/M2.3-AUTH-BRIDGE.md</c> (option 2, in-app window with isolated profile).
/// </summary>
public enum CampusSessionState
{
    /// <summary>No local record; the user has not confirmed a campus login on this machine.</summary>
    SignedOut,

    /// <summary>The user explicitly clicked 我已登录 on an allowlisted landing page.</summary>
    SignedIn,

    /// <summary>The local confirmation is older than <see cref="CampusSessionPolicy.SessionLifetime"/>.</summary>
    Expired,

    /// <summary>The page was a login wall or a CAPTCHA, so no login may be claimed.</summary>
    Blocked,
}

/// <summary>The only states that may be written to <c>%LOCALAPPDATA%\SciArk\campus-session.json</c>.</summary>
public static class CampusSessionStates
{
    public const string SignedOut = "signedOut";
    public const string SignedIn = "signedIn";
    public const string Expired = "expired";
    public const string Blocked = "blocked";

    public static bool IsKnown(string? state) =>
        state is not null
        && (state.Equals(SignedOut, StringComparison.Ordinal)
            || state.Equals(SignedIn, StringComparison.Ordinal)
            || state.Equals(Expired, StringComparison.Ordinal)
            || state.Equals(Blocked, StringComparison.Ordinal));
}

/// <summary>
/// The complete on-disk session record. Exactly four properties exist on purpose: state, origin,
/// sourceId and lastCheckedAt. Cookies, tokens, passwords, page titles, profile paths and query
/// strings must never be added here.
/// </summary>
public sealed class CampusSessionRecord
{
    [JsonPropertyName("state")]
    public string State { get; set; } = CampusSessionStates.SignedOut;

    /// <summary>Origin of the landing page where the user confirmed the login, e.g. https://kns.cnki.net.</summary>
    [JsonPropertyName("origin")]
    public string Origin { get; set; } = string.Empty;

    /// <summary>Catalogue source id the window was opened for, if any.</summary>
    [JsonPropertyName("sourceId")]
    public string? SourceId { get; set; }

    /// <summary>ISO-8601 UTC instant of the explicit confirmation (or of the blocked attempt).</summary>
    [JsonPropertyName("lastCheckedAt")]
    public string? LastCheckedAt { get; set; }
}

/// <summary>
/// Reads and writes the client-local session record. The store is intentionally tiny and
/// fail-closed: unknown states, non-http(s) origins and malformed timestamps are rejected instead of
/// being repaired into a claim of login.
/// </summary>
public static class CampusSessionStore
{
    private const int MaxSourceIdLength = 120;

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = true,
    };

    public static string SessionDirectory => CampusWebProfile.RootDirectory;

    /// <summary>Primary location: <c>%LOCALAPPDATA%\SciArk\campus-session.json</c>.</summary>
    public static string SessionFilePath => Path.Combine(SessionDirectory, SessionFileName);

    private const string SessionFileName = "campus-session.json";

    /// <summary>
    /// Candidate locations for the local record, in preference order. Endpoint protection on some
    /// managed Windows machines denies writes below <c>%LOCALAPPDATA%\SciArk</c>; the record then
    /// falls back to the data directory (honouring <c>SCIARK_DATA_DIR</c>/<c>native-data-dir.txt</c>)
    /// and finally to the temporary directory, mirroring the WebView2 profile fallback.
    /// </summary>
    public static IReadOnlyList<string> SessionFileCandidates()
    {
        var candidates = new List<string>();

        void Add(string? directory)
        {
            if (string.IsNullOrWhiteSpace(directory))
            {
                return;
            }

            string path;
            try
            {
                path = Path.Combine(directory, SessionFileName);
            }
            catch (ArgumentException)
            {
                return;
            }

            foreach (var existing in candidates)
            {
                if (string.Equals(existing, path, StringComparison.OrdinalIgnoreCase))
                {
                    return;
                }
            }

            candidates.Add(path);
        }

        Add(SessionDirectory);

        try
        {
            Add(DataDirectoryPreference.DescribeCurrentTarget().DataDir);
        }
        catch
        {
            // A missing preference file is not an error: the primary location is still tried first.
        }

        Add(Path.Combine(Path.GetTempPath(), "SciArk"));
        return candidates;
    }

    /// <summary>
    /// Loads the local record. Returns true with <paramref name="record"/> null when no record exists.
    /// A malformed file is reported through <paramref name="error"/> and treated as signed out.
    /// </summary>
    public static bool TryLoad(out CampusSessionRecord? record, out string? error, string? filePath = null)
    {
        record = null;
        error = null;
        string? path = string.IsNullOrWhiteSpace(filePath) ? null : filePath;
        if (path is null)
        {
            foreach (var candidate in SessionFileCandidates())
            {
                if (File.Exists(candidate))
                {
                    path = candidate;
                    break;
                }
            }

            if (path is null)
            {
                return true;
            }
        }

        try
        {
            if (!File.Exists(path))
            {
                return true;
            }

            var text = File.ReadAllText(path);
            if (string.IsNullOrWhiteSpace(text))
            {
                return true;
            }

            var parsed = JsonSerializer.Deserialize<CampusSessionRecord>(text, JsonOptions);
            if (parsed is null)
            {
                error = "本地登录记录为空或格式未知。";
                return false;
            }

            var state = parsed.State?.Trim() ?? string.Empty;
            if (!CampusSessionStates.IsKnown(state))
            {
                error = $"本地登录记录包含未知状态「{state}」，已按未登录处理。";
                return false;
            }

            if (state.Equals(CampusSessionStates.SignedOut, StringComparison.Ordinal))
            {
                parsed.State = CampusSessionStates.SignedOut;
                parsed.Origin = string.Empty;
                parsed.LastCheckedAt = null;
                record = parsed;
                return true;
            }

            if (!TryNormalizeOrigin(parsed.Origin, out var origin)
                && !state.Equals(CampusSessionStates.Blocked, StringComparison.Ordinal))
            {
                error = "本地登录记录中的来源不是有效的 http/https 地址，已按未登录处理。";
                return false;
            }

            if (!CampusSessionPolicy.TryGetCheckedAt(parsed, out _))
            {
                error = "本地登录记录中的确认时间无效，已按未登录处理。";
                return false;
            }

            parsed.State = state;
            parsed.Origin = origin;
            parsed.SourceId = NormalizeSourceId(parsed.SourceId);
            parsed.LastCheckedAt = NormalizeTimestamp(parsed.LastCheckedAt);
            record = parsed;
            return true;
        }
        catch (JsonException ex)
        {
            // 用户可见的是一句中文原因；原始解析细节保留在括号里便于排查，不把记录内容回显。
            error = "读取本地登录记录失败：记录格式无效，已按未登录处理（" + ex.Message + "）。";
            return false;
        }
        catch (Exception ex)
        {
            error = "读取本地登录记录失败：" + ex.Message;
            return false;
        }
    }

    /// <summary>Writes the local record. Only the four whitelisted properties are ever serialized.</summary>
    public static bool TrySave(CampusSessionRecord record, out string? error, string? filePath = null)
    {
        error = null;

        if (!TryNormalizeRecord(record, out var normalizedRecord, out var normalizeError))
        {
            error = normalizeError;
            return false;
        }

        if (!string.IsNullOrWhiteSpace(filePath))
        {
            return TryWriteRecord(normalizedRecord, filePath, out error);
        }

        var attempted = new List<string>();
        foreach (var candidate in SessionFileCandidates())
        {
            if (TryWriteRecord(normalizedRecord, candidate, out _))
            {
                return true;
            }

            attempted.Add(candidate);
        }

        error = "保存本地登录记录失败：无法写入任何候选位置（" + string.Join("；", attempted) + "）。";
        return false;
    }

    private static bool TryNormalizeRecord(
        CampusSessionRecord record,
        out CampusSessionRecord normalizedRecord,
        out string? error)
    {
        normalizedRecord = record;
        error = null;
        var state = record.State?.Trim() ?? string.Empty;

        if (!CampusSessionStates.IsKnown(state))
        {
            error = $"拒绝保存未知的登录状态「{state}」。";
            return false;
        }

        string origin;
        string? timestamp;
        if (state.Equals(CampusSessionStates.SignedOut, StringComparison.Ordinal))
        {
            origin = string.Empty;
            timestamp = null;
        }
        else
        {
            var hasOrigin = TryNormalizeOrigin(record.Origin, out var normalized);
            if (!hasOrigin && !state.Equals(CampusSessionStates.Blocked, StringComparison.Ordinal))
            {
                error = "登录来源必须是有效的 http/https 地址（只保存来源，不保存路径或查询参数）。";
                return false;
            }

            origin = hasOrigin ? normalized : string.Empty;
            if (!CampusSessionPolicy.TryGetCheckedAt(record, out var checkedAt))
            {
                error = "确认时间必须是有效的 ISO-8601 时间戳。";
                return false;
            }

            timestamp = checkedAt.ToUniversalTime().ToString("O", CultureInfo.InvariantCulture);
        }

        normalizedRecord = new CampusSessionRecord
        {
            State = state,
            Origin = origin,
            SourceId = NormalizeSourceId(record.SourceId),
            LastCheckedAt = timestamp,
        };
        return true;
    }

    private static bool TryWriteRecord(CampusSessionRecord record, string path, out string? error)
    {
        error = null;
        try
        {
            var directory = Path.GetDirectoryName(path);
            if (!string.IsNullOrWhiteSpace(directory))
            {
                Directory.CreateDirectory(directory);
            }

            var json = JsonSerializer.Serialize(record, JsonOptions);
            File.WriteAllText(path, json, new UTF8Encoding(false));
            return true;
        }
        catch (Exception ex)
        {
            error = ex.Message;
            return false;
        }
    }

    /// <summary>Deletes the local record; a missing file is already the desired state.</summary>
    public static bool TryClear(out string? error, string? filePath = null)
    {
        error = null;
        var paths = new List<string>();
        if (!string.IsNullOrWhiteSpace(filePath))
        {
            paths.Add(filePath);
        }
        else
        {
            paths.AddRange(SessionFileCandidates());
        }

        var failures = new List<string>();
        foreach (var path in paths)
        {
            try
            {
                if (File.Exists(path))
                {
                    File.Delete(path);
                }
            }
            catch (Exception ex)
            {
                failures.Add(path + "：" + ex.Message);
            }
        }

        if (failures.Count > 0)
        {
            error = "清除本地登录记录失败：" + string.Join("；", failures);
            return false;
        }

        return true;
    }

    /// <summary>Canonicalizes any absolute http(s) URL to a lower-case <c>scheme://host[:port]</c> origin.</summary>
    public static bool TryNormalizeOrigin(string? value, out string origin)
    {
        origin = string.Empty;
        if (string.IsNullOrWhiteSpace(value))
        {
            return false;
        }

        return Uri.TryCreate(value.Trim(), UriKind.Absolute, out var uri)
               && (uri.Scheme == Uri.UriSchemeHttps || uri.Scheme == Uri.UriSchemeHttp)
               && !string.IsNullOrWhiteSpace(uri.Host)
               && TryOriginOf(uri, out origin);
    }

    public static bool TryOriginOf(Uri uri, out string origin)
    {
        origin = string.Empty;
        if (!uri.IsAbsoluteUri || string.IsNullOrWhiteSpace(uri.Host))
        {
            return false;
        }

        var scheme = uri.Scheme.ToLowerInvariant();
        if (scheme != Uri.UriSchemeHttps && scheme != Uri.UriSchemeHttp)
        {
            return false;
        }

        origin = scheme + "://" + uri.Host.ToLowerInvariant()
            + (uri.IsDefaultPort ? string.Empty : ":" + uri.Port.ToString(CultureInfo.InvariantCulture));
        return true;
    }

    public static string? NormalizeSourceId(string? sourceId)
    {
        if (string.IsNullOrWhiteSpace(sourceId))
        {
            return null;
        }

        var trimmed = sourceId.Trim();
        if (trimmed.Length > MaxSourceIdLength)
        {
            trimmed = trimmed[..MaxSourceIdLength];
        }

        return trimmed.Any(char.IsControl) ? null : trimmed;
    }

    private static string? NormalizeTimestamp(string? value) =>
        CampusSessionPolicy.TryParseTimestamp(value, out var parsed)
            ? parsed.ToUniversalTime().ToString("O", CultureInfo.InvariantCulture)
            : null;
}

/// <summary>
/// Pure state machine over <see cref="CampusSessionRecord"/> plus the Chinese labels the WinUI views
/// show. The expiry window is a client-local heuristic: SciArk cannot know when the school portal
/// expires the server-side session, and it never claims otherwise.
/// </summary>
public static class CampusSessionPolicy
{
    /// <summary>How long a user confirmation is treated as fresh without re-confirming.</summary>
    public static TimeSpan SessionLifetime => TimeSpan.FromHours(8);

    private static readonly TimeSpan ClockSkew = TimeSpan.FromMinutes(5);

    public static CampusSessionState Evaluate(CampusSessionRecord? record, DateTimeOffset now)
    {
        if (record is null)
        {
            return CampusSessionState.SignedOut;
        }

        var stored = record.State?.Trim() ?? string.Empty;
        if (!CampusSessionStates.IsKnown(stored))
        {
            return CampusSessionState.SignedOut;
        }

        if (stored.Equals(CampusSessionStates.SignedOut, StringComparison.Ordinal))
        {
            return CampusSessionState.SignedOut;
        }

        if (stored.Equals(CampusSessionStates.Blocked, StringComparison.Ordinal))
        {
            return CampusSessionState.Blocked;
        }

        if (stored.Equals(CampusSessionStates.Expired, StringComparison.Ordinal))
        {
            return CampusSessionState.Expired;
        }

        if (!TryGetCheckedAt(record, out var checkedAt)
            || checkedAt - now > ClockSkew
            || now - checkedAt > SessionLifetime)
        {
            return CampusSessionState.Expired;
        }

        return CampusSessionState.SignedIn;
    }

    public static string Label(CampusSessionState state) => state switch
    {
        CampusSessionState.SignedIn => "已登录",
        CampusSessionState.Expired => "已过期",
        CampusSessionState.Blocked => "被拦截",
        _ => "未登录",
    };

    public static string Describe(CampusSessionRecord? record, DateTimeOffset now)
    {
        var state = Evaluate(record, now);
        if (record is null || state == CampusSessionState.SignedOut)
        {
            return "尚未在本机记录校园登录。";
        }

        var time = TryGetCheckedAt(record, out var checkedAt)
            ? checkedAt.ToLocalTime().ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)
            : "时间未知";
        var origin = string.IsNullOrWhiteSpace(record.Origin) ? "来源未知" : record.Origin;

        return state switch
        {
            CampusSessionState.SignedIn =>
                $"用户于 {time} 在 {origin} 确认。这是本机记录，SciArk 不验证学校服务端的会话是否仍有效。",
            CampusSessionState.Expired =>
                $"上次确认是 {time}（{origin}），已超过 {SessionLifetime.TotalHours:0} 小时窗口；请重新登录确认。",
            CampusSessionState.Blocked =>
                $"上次尝试确认时页面被拦截（{time}，{origin}）：仍是登录墙或包含验证码，因此不能视为已登录。",
            _ => "尚未在本机记录校园登录。",
        };
    }

    public static string FormatConfirmedAt(CampusSessionRecord? record)
    {
        return TryGetCheckedAt(record, out var checkedAt)
            ? checkedAt.ToLocalTime().ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)
            : string.Empty;
    }

    public static bool TryGetCheckedAt(CampusSessionRecord? record, out DateTimeOffset checkedAt)
    {
        checkedAt = default;
        return record is not null && TryParseTimestamp(record.LastCheckedAt, out checkedAt);
    }

    public static bool TryParseTimestamp(string? value, out DateTimeOffset parsed)
    {
        parsed = default;
        return !string.IsNullOrWhiteSpace(value)
               && DateTimeOffset.TryParse(
                   value,
                   CultureInfo.InvariantCulture,
                   DateTimeStyles.RoundtripKind,
                   out parsed);
    }
}

/// <summary>
/// The origin allowlist for the in-app campus window. It is derived only from the campus directory
/// (<c>literature.campusSources</c>) and the selected school's entry origins / roots; there is no
/// way for a page to extend it at run time.
/// </summary>
public sealed class CampusOriginAllowlist
{
    private readonly List<string> _origins = [];
    private readonly List<string> _domains = [];

    public static CampusOriginAllowlist Empty { get; } = new();

    /// <summary>Exact origins such as <c>https://kns.cnki.net</c>.</summary>
    public IReadOnlyList<string> Origins => _origins;

    /// <summary>School roots such as <c>qust.edu.cn</c>; every subdomain of a root is allowed.</summary>
    public IReadOnlyList<string> Domains => _domains;

    public int Count => _origins.Count + _domains.Count;

    public static CampusOriginAllowlist Build(
        IEnumerable<CampusSourceInfo>? sources,
        CampusSchoolSelection? selection)
    {
        var allowlist = new CampusOriginAllowlist();
        foreach (var source in sources ?? [])
        {
            allowlist.AddUrl(source.SearchUrl);
        }

        if (selection is not null)
        {
            allowlist.AddSchool(selection.Roots, selection.Templates, selection.Entries, selection.VpnHost, selection.VpnLogin, selection.CarsiIdp);
        }

        return allowlist;
    }

    public static CampusOriginAllowlist Build(
        IEnumerable<CampusSourceInfo>? sources,
        CampusSchoolDetail? detail)
    {
        var allowlist = new CampusOriginAllowlist();
        foreach (var source in sources ?? [])
        {
            allowlist.AddUrl(source.SearchUrl);
        }

        if (detail is not null)
        {
            allowlist.AddSchool(detail.Roots, detail.Templates, detail.Entries, detail.Vpn?.Host ?? string.Empty, detail.Vpn?.Login ?? string.Empty, detail.Carsi?.Idp ?? string.Empty);
        }

        return allowlist;
    }

    public bool Allows(string? url) => Allows(url, out _);

    public bool Allows(string? url, out string? reason)
    {
        reason = null;
        if (string.IsNullOrWhiteSpace(url))
        {
            reason = "地址为空";
            return false;
        }

        if (!Uri.TryCreate(url.Trim(), UriKind.Absolute, out var uri))
        {
            reason = "不是有效的绝对地址";
            return false;
        }

        return Allows(uri, out reason);
    }

    public bool Allows(Uri? uri, out string? reason)
    {
        reason = null;
        if (uri is null || !uri.IsAbsoluteUri)
        {
            reason = "不是有效的绝对地址";
            return false;
        }

        var scheme = uri.Scheme.ToLowerInvariant();
        if (scheme != Uri.UriSchemeHttps && scheme != Uri.UriSchemeHttp)
        {
            reason = $"只允许 http/https 地址（当前是 {scheme}）";
            return false;
        }

        if (string.IsNullOrWhiteSpace(uri.Host))
        {
            reason = "地址没有主机名";
            return false;
        }

        if (!CampusSessionStore.TryOriginOf(uri, out var origin))
        {
            reason = "无法解析地址来源";
            return false;
        }

        if (_origins.Contains(origin, StringComparer.OrdinalIgnoreCase))
        {
            return true;
        }

        var host = uri.Host.TrimEnd('.').ToLowerInvariant();
        foreach (var domain in _domains)
        {
            if (host.Equals(domain, StringComparison.Ordinal)
                || host.EndsWith("." + domain, StringComparison.Ordinal))
            {
                return true;
            }
        }

        reason = $"来源 {origin} 不在校园白名单内";
        return false;
    }

    public string Describe()
    {
        if (Count == 0)
        {
            return "白名单为空：没有校园来源或已选学校入口，无法确认登录。";
        }

        var hosts = _origins.Concat(_domains).Take(6).ToList();
        var suffix = Count > hosts.Count ? " 等" : string.Empty;
        return $"{_origins.Count} 个来源域名 + {_domains.Count} 个学校域名（{string.Join("、", hosts)}{suffix}）";
    }

    public bool Equals(CampusOriginAllowlist? other) =>
        other is not null
        && _origins.Count == other._origins.Count
        && _domains.Count == other._domains.Count
        && _origins.SequenceEqual(other._origins, StringComparer.OrdinalIgnoreCase)
        && _domains.SequenceEqual(other._domains, StringComparer.OrdinalIgnoreCase);

    public override bool Equals(object? obj) => obj is CampusOriginAllowlist other && Equals(other);

    public override int GetHashCode() => HashCode.Combine(_origins.Count, _domains.Count);

    private void AddSchool(
        IEnumerable<string>? roots,
        IReadOnlyDictionary<string, string>? templates,
        IReadOnlyDictionary<string, string>? entries,
        string? vpnHost,
        string? vpnLogin = null,
        string? carsiIdp = null)
    {
        AddUrl(vpnLogin);
        AddUrl(carsiIdp);

        foreach (var template in templates?.Values ?? [])
        {
            AddUrl(template);
        }

        foreach (var entry in entries?.Values ?? [])
        {
            AddUrl(entry);
        }

        if (!string.IsNullOrWhiteSpace(vpnHost))
        {
            AddOriginFromHost(vpnHost!);
        }

        foreach (var root in roots ?? [])
        {
            AddRootDomain(root);
        }
    }

    private void AddUrl(string? url)
    {
        if (string.IsNullOrWhiteSpace(url))
        {
            return;
        }

        var candidate = url.Replace("{q}", string.Empty, StringComparison.Ordinal).Trim();
        if (Uri.TryCreate(candidate, UriKind.Absolute, out var uri)
            && (uri.Scheme == Uri.UriSchemeHttps || uri.Scheme == Uri.UriSchemeHttp)
            && CampusSessionStore.TryOriginOf(uri, out var origin))
        {
            AddOrigin(origin);
        }
    }

    private void AddRootDomain(string? root)
    {
        if (string.IsNullOrWhiteSpace(root))
        {
            return;
        }

        var candidate = root.Trim().TrimEnd('.');
        if (candidate.Contains("://", StringComparison.Ordinal))
        {
            if (Uri.TryCreate(candidate, UriKind.Absolute, out var uri) && !string.IsNullOrWhiteSpace(uri.Host))
            {
                candidate = uri.Host;
            }
            else
            {
                return;
            }
        }

        if (candidate.Length == 0
            || candidate.Contains('/', StringComparison.Ordinal)
            || candidate.Contains(':', StringComparison.Ordinal)
            || Uri.CheckHostName(candidate) == UriHostNameType.Unknown)
        {
            return;
        }

        candidate = candidate.ToLowerInvariant();
        if (!_domains.Contains(candidate, StringComparer.OrdinalIgnoreCase))
        {
            _domains.Add(candidate);
        }
    }

    private void AddOriginFromHost(string host)
    {
        var candidate = host.Trim();
        if (!candidate.Contains("://", StringComparison.Ordinal))
        {
            candidate = "https://" + candidate;
        }

        AddUrl(candidate);
    }

    private void AddOrigin(string origin)
    {
        if (!string.IsNullOrWhiteSpace(origin)
            && !_origins.Contains(origin, StringComparer.OrdinalIgnoreCase))
        {
            _origins.Add(origin);
        }
    }
}

public enum CampusLoginGateKind
{
    Allowed,
    NotLoaded,
    SchemeRejected,
    NotAllowlisted,
    ProbeUnavailable,
    LoginWall,
    Captcha,
}

/// <summary>Outcome of the explicit 我已登录 confirmation.</summary>
public sealed class CampusLoginGateResult
{
    internal CampusLoginGateResult(CampusLoginGateKind kind, string message, string? origin = null)
    {
        Kind = kind;
        Message = message;
        Origin = origin;
    }

    public CampusLoginGateKind Kind { get; }

    public string Message { get; }

    public string? Origin { get; }

    public bool IsAllowed => Kind == CampusLoginGateKind.Allowed;

    /// <summary>True when the current page must be presented as 被拦截 instead of 已登录.</summary>
    public bool IsBlocked => Kind is CampusLoginGateKind.LoginWall
        or CampusLoginGateKind.Captcha
        or CampusLoginGateKind.NotAllowlisted
        or CampusLoginGateKind.SchemeRejected;
}

/// <summary>
/// The gate in front of 我已登录: the page must be an allowlisted http(s) landing page AND the shared
/// campus-page probe must not report a login wall or CAPTCHA. A redirect alone never counts.
/// </summary>
public static class CampusLoginGate
{
    public static CampusLoginGateResult Evaluate(
        string? pageUrl,
        CampusOriginAllowlist? allowlist,
        CampusPageProbe? probe)
    {
        if (string.IsNullOrWhiteSpace(pageUrl)
            || pageUrl.Equals("about:blank", StringComparison.OrdinalIgnoreCase))
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.NotLoaded,
                "页面尚未加载完成，请等校园页面显示后再确认。");
        }

        if (!Uri.TryCreate(pageUrl.Trim(), UriKind.Absolute, out var uri))
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.SchemeRejected,
                "当前地址不是有效的绝对地址，无法确认登录。");
        }

        var scheme = uri.Scheme.ToLowerInvariant();
        if (scheme != Uri.UriSchemeHttps && scheme != Uri.UriSchemeHttp)
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.SchemeRejected,
                $"当前地址使用 {scheme} 协议；校园登录只确认 http/https 页面。",
                CampusSessionStore.TryOriginOf(uri, out var blockedOrigin) ? blockedOrigin : null);
        }

        var origin = CampusSessionStore.TryOriginOf(uri, out var parsedOrigin) ? parsedOrigin : string.Empty;
        string? reason = null;
        if (allowlist is null || !allowlist.Allows(uri, out reason))
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.NotAllowlisted,
                $"当前页面来源 {origin} 不在校园白名单内（{reason}）。白名单只包含校园来源域名和所选学校的入口域名，请回到校园入口再确认登录。",
                origin);
        }

        if (probe is null)
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.ProbeUnavailable,
                "无法读取当前页面结构（可能被内容安全策略限制），因此无法确认它不是登录墙或验证码页。请等页面加载完成后重试。",
                origin);
        }

        if (probe.Captcha)
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.Captcha,
                "当前页包含验证码或人机验证，不能确认为已登录；请完成验证并进入检索结果页后再确认。",
                origin);
        }

        if (probe.LoginWall)
        {
            return new CampusLoginGateResult(
                CampusLoginGateKind.LoginWall,
                "当前页仍像学校登录页（登录墙），不能确认为已登录；请先完成学校登录并打开检索结果页。",
                origin);
        }

        return new CampusLoginGateResult(
            CampusLoginGateKind.Allowed,
            "已记录本地登录状态（只保存在这台电脑，不含密码、Cookie 或令牌）。",
            origin);
    }
}

/// <summary>
/// The dedicated WebView2 user-data folder used by the in-app campus window, plus the best-effort
/// deletion used by 退出并清除. WebView2 deletes a profile asynchronously after the browser process
/// exits, so a failed delete leaves a marker file and is retried on the next open instead of being
/// silently reported as success.
/// </summary>
public static class CampusWebProfile
{
    public const string ProfileFolderName = "campus-webview";
    public const string ResetMarkerName = "campus-webview.reset";

    public static string RootDirectory => Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
        "SciArk");

    public static string ProfileDirectory => Path.Combine(RootDirectory, ProfileFolderName);

    public static string ResetMarkerPath => Path.Combine(RootDirectory, ResetMarkerName);

    /// <summary>
    /// Marker locations in preference order: the default root, the data directory and the temp
    /// directory. Managed hosts that deny <c>%LOCALAPPDATA%\SciArk</c> still get a retry marker.
    /// </summary>
    public static IReadOnlyList<string> ResetMarkerCandidates()
    {
        var candidates = new List<string>();

        void Add(string? directory)
        {
            if (string.IsNullOrWhiteSpace(directory))
            {
                return;
            }

            string path;
            try
            {
                path = Path.Combine(directory, ResetMarkerName);
            }
            catch (ArgumentException)
            {
                return;
            }

            foreach (var existing in candidates)
            {
                if (string.Equals(existing, path, StringComparison.OrdinalIgnoreCase))
                {
                    return;
                }
            }

            candidates.Add(path);
        }

        Add(RootDirectory);

        try
        {
            Add(DataDirectoryPreference.DescribeCurrentTarget().DataDir);
        }
        catch
        {
            // A missing preference file is not an error; the default root is still tried first.
        }

        Add(Path.Combine(Path.GetTempPath(), "SciArk"));
        return candidates;
    }

    public static bool HasPendingReset() => ResetMarkerCandidates().Any(File.Exists);

    /// <summary>
    /// Writes the retry marker. Returns false when no location was writable so the caller can avoid
    /// promising a retry that will never happen.
    /// </summary>
    public static bool RequestReset()
    {
        var written = false;
        foreach (var path in ResetMarkerCandidates())
        {
            try
            {
                var directory = Path.GetDirectoryName(path);
                if (!string.IsNullOrWhiteSpace(directory))
                {
                    Directory.CreateDirectory(directory);
                }

                File.WriteAllText(path, "pending", new UTF8Encoding(false));
                written = true;
            }
            catch (Exception)
            {
                // Keep trying the remaining locations.
            }
        }

        return written;
    }

    public static void ClearResetMarker()
    {
        foreach (var path in ResetMarkerCandidates())
        {
            try
            {
                if (File.Exists(path))
                {
                    File.Delete(path);
                }
            }
            catch (Exception)
            {
                // Best effort: leaving the marker only forces one more delete attempt later.
            }
        }
    }

    /// <summary>
    /// Profile folders tried in order by the in-app campus window. The primary lives under
    /// <c>%LOCALAPPDATA%\SciArk</c>; managed Windows hosts sometimes deny writes there, so the window
    /// falls back to the selected data directory and then to temp. 退出并清除 removes every candidate
    /// so a fallback profile cannot keep a stale session alive.
    /// </summary>
    public static IReadOnlyList<string> ProfileCandidates()
    {
        var candidates = new List<string> { ProfileDirectory };
        try
        {
            var dataDir = DataDirectoryPreference.DescribeCurrentTarget().DataDir;
            if (!string.IsNullOrWhiteSpace(dataDir))
            {
                candidates.Add(Path.Combine(dataDir, ProfileFolderName));
            }
        }
        catch (Exception)
        {
            // A broken data-directory preference only removes one fallback, never the primary.
        }

        try
        {
            candidates.Add(Path.Combine(Path.GetTempPath(), "SciArk", ProfileFolderName));
        }
        catch (Exception)
        {
            // Without a temp path the earlier candidates remain.
        }

        var unique = new List<string>();
        foreach (var candidate in candidates)
        {
            if (string.IsNullOrWhiteSpace(candidate))
            {
                continue;
            }

            if (unique.Exists(existing => existing.Equals(candidate, StringComparison.OrdinalIgnoreCase)))
            {
                continue;
            }

            unique.Add(candidate);
        }

        return unique;
    }

    /// <summary>
    /// Deletes every candidate profile folder, even when one of them cannot be removed.
    /// </summary>
    /// <remarks>
    /// Managed hosts can deny deletion of <c>%LOCALAPPDATA%\SciArk\campus-webview</c> while the window
    /// actually ran on a fallback profile. Returning on the first failure would leave the profile that
    /// holds the cookies behind, so each candidate is attempted independently and the error carries
    /// the paths that still exist. The caller keeps the reset marker and retries on the next launch.
    /// </remarks>
    public static bool TryDeleteProfileDirectory(out string? error) =>
        TryDeleteDirectories(ProfileCandidates(), out error);

    /// <summary>
    /// Deletes each directory independently. A failure leaves the rest of the work done and reports
    /// every path that still exists, so a locked fallback cannot hide behind an unremovable primary.
    /// </summary>
    public static bool TryDeleteDirectories(IEnumerable<string> directories, out string? error)
    {
        error = null;
        var failures = new List<string>();
        foreach (var candidate in directories)
        {
            if (string.IsNullOrWhiteSpace(candidate))
            {
                continue;
            }

            if (!Directory.Exists(candidate))
            {
                continue;
            }

            if (!TryDeleteDirectory(candidate, out var candidateError) && Directory.Exists(candidate))
            {
                failures.Add(candidate + "（" + (candidateError ?? "未知原因") + "）");
            }
        }

        if (failures.Count == 0)
        {
            return true;
        }

        error = "以下校园配置目录未能删除：" + string.Join("；", failures) + "。其余目录已清除。";
        return false;
    }

    public static bool TryApplyPendingReset(out string? error)
    {
        error = null;
        if (!HasPendingReset())
        {
            return true;
        }

        if (!TryDeleteProfileDirectory(out error))
        {
            return false;
        }

        ClearResetMarker();
        return true;
    }

    /// <summary>
    /// Deletes a directory with a few retries. WebView2 holds the folder until its browser process
    /// exits, which is asynchronous; the caller shows the honest result instead of claiming a clean
    /// logout. The path is validated so a bad caller cannot delete a volume root.
    /// </summary>
    public static bool TryDeleteDirectory(string directory, out string? error)
    {
        error = null;
        if (string.IsNullOrWhiteSpace(directory))
        {
            error = "配置目录路径为空。";
            return false;
        }

        string full;
        try
        {
            full = Path.GetFullPath(directory);
        }
        catch (Exception ex)
        {
            error = "无法解析配置目录路径：" + ex.Message;
            return false;
        }

        var trimmed = full.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        if (trimmed.Length <= 2 || !trimmed.Contains(ProfileFolderName, StringComparison.OrdinalIgnoreCase))
        {
            error = "拒绝删除校园配置目录以外的路径。";
            return false;
        }

        for (var attempt = 0; attempt < 5; attempt++)
        {
            try
            {
                if (Directory.Exists(full))
                {
                    Directory.Delete(full, recursive: true);
                }

                error = null;
                return true;
            }
            catch (Exception ex)
            {
                error = "删除 WebView2 配置目录失败：" + ex.Message;
                Thread.Sleep(attempt == 0 ? 120 : 350);
            }
        }

        return false;
    }
}
