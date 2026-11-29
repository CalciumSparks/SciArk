using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

// -------------------------------------------------------------------------------------------------
// M4.3 LAN collaboration wire shapes (protocol/native-core-v1.md, "M4.3 additions", contract 1).
//
// The core owns the non-secret collaboration records (identity, invites as hashes, grants, audit).
// Everything in this file is either the mapping used to call those RPCs or the client-side LAN
// payloads (discovery beacon, pairing request/response, signed summary) that never touch SQLite.
// -------------------------------------------------------------------------------------------------

/// <summary>One row of <c>lan_identity</c> as returned by <c>lan.identity</c>/<c>lan.saveIdentity</c>.</summary>
public sealed class LanDevice
{
    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>The optional single-row account label stored by the core (<c>lan_account</c>).</summary>
public sealed class LanAccount
{
    [JsonPropertyName("email")]
    public string Email { get; set; } = string.Empty;

    [JsonPropertyName("displayName")]
    public string DisplayName { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Result of <c>lan.identity</c>; <see cref="Account"/> is null until <c>lan.saveAccount</c>.</summary>
public sealed class LanIdentityResult
{
    [JsonPropertyName("device")]
    public LanDevice Device { get; set; } = new();

    [JsonPropertyName("account")]
    public LanAccount? Account { get; set; }
}

public sealed class LanDeviceResult
{
    [JsonPropertyName("device")]
    public LanDevice Device { get; set; } = new();
}

public sealed class LanAccountResult
{
    [JsonPropertyName("account")]
    public LanAccount? Account { get; set; }
}

/// <summary>The eight-character invite returned once by <c>lan.createInvite</c>.</summary>
public sealed class LanInvite
{
    [JsonPropertyName("inviteId")]
    public string InviteId { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("role")]
    public string Role { get; set; } = string.Empty;

    /// <summary>Plain code, returned only on creation; the core keeps its SHA-256 hex only.</summary>
    [JsonPropertyName("code")]
    public string Code { get; set; } = string.Empty;

    [JsonPropertyName("expiresAt")]
    public string ExpiresAt { get; set; } = string.Empty;
}

public sealed class LanInviteResult
{
    [JsonPropertyName("invite")]
    public LanInvite Invite { get; set; } = new();
}

/// <summary>
/// The <c>peer.account</c> label sent with <c>lan.redeemInvite</c>. Optional: a peer without a
/// configured account sends no object at all.
/// </summary>
public sealed class LanPeerAccount
{
    [JsonPropertyName("email")]
    public string Email { get; set; } = string.Empty;

    [JsonPropertyName("displayName")]
    public string DisplayName { get; set; } = string.Empty;
}

/// <summary>The <c>peer</c> object of <c>lan.redeemInvite</c>.</summary>
public sealed class LanPeerRef
{
    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("account")]
    public LanPeerAccount? Account { get; set; }
}

/// <summary>One row of <c>lan_grants</c>; timestamps are empty strings when unset.</summary>
public sealed class LanGrant
{
    [JsonPropertyName("grantId")]
    public string GrantId { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("projectTitle")]
    public string ProjectTitle { get; set; } = string.Empty;

    [JsonPropertyName("role")]
    public string Role { get; set; } = string.Empty;

    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("deviceName")]
    public string DeviceName { get; set; } = string.Empty;

    [JsonPropertyName("accountEmail")]
    public string AccountEmail { get; set; } = string.Empty;

    [JsonPropertyName("createdAt")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("revokedAt")]
    public string RevokedAt { get; set; } = string.Empty;

    [JsonPropertyName("lastSeenAt")]
    public string LastSeenAt { get; set; } = string.Empty;

    /// <summary>Convenience for the UI: a grant with a non-empty revocation stamp is inert.</summary>
    [JsonIgnore]
    public bool IsRevoked => !string.IsNullOrEmpty(RevokedAt);
}

/// <summary>Result of <c>lan.redeemInvite</c>: the new grant plus the project it belongs to.</summary>
public sealed class LanRedeemResult
{
    [JsonPropertyName("grant")]
    public LanGrant Grant { get; set; } = new();

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("projectTitle")]
    public string ProjectTitle { get; set; } = string.Empty;
}

/// <summary>The guest's local copy sent to <c>lan.importGrant</c>.</summary>
public sealed class LanGrantPayload
{
    [JsonPropertyName("grantId")]
    public string GrantId { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("role")]
    public string Role { get; set; } = string.Empty;

    [JsonPropertyName("hostDeviceId")]
    public string HostDeviceId { get; set; } = string.Empty;

    [JsonPropertyName("hostName")]
    public string HostName { get; set; } = string.Empty;

    [JsonPropertyName("peerEmail")]
    public string? PeerEmail { get; set; }
}

public sealed class LanGrantResult
{
    [JsonPropertyName("grant")]
    public LanGrant Grant { get; set; } = new();
}

public sealed class LanGrantListResult
{
    [JsonPropertyName("grants")]
    public List<LanGrant> Grants { get; set; } = [];
}

public sealed class LanTransferResult
{
    [JsonPropertyName("ownerGrantId")]
    public string OwnerGrantId { get; set; } = string.Empty;

    [JsonPropertyName("previousOwnerGrantId")]
    public string PreviousOwnerGrantId { get; set; } = string.Empty;
}

/// <summary>One <c>lan_audit</c> row; newest first in <c>lan.audit</c> output.</summary>
public sealed class LanAuditEvent
{
    [JsonPropertyName("eventId")]
    public string EventId { get; set; } = string.Empty;

    [JsonPropertyName("at")]
    public string At { get; set; } = string.Empty;

    [JsonPropertyName("event")]
    public string Event { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("detail")]
    public string Detail { get; set; } = string.Empty;
}

public sealed class LanAuditResult
{
    [JsonPropertyName("events")]
    public List<LanAuditEvent> Events { get; set; } = [];
}

// -------------------------------------------------------------------------------------------------
// Client-side pairing/summary payloads (never stored in SQLite).
// -------------------------------------------------------------------------------------------------

/// <summary>The <c>device</c> object of the pair request.</summary>
public sealed class LanPairDevice
{
    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;
}

/// <summary>Body of <c>POST /sciark-lan/v1/pair</c>.</summary>
public sealed class LanPairRequest
{
    [JsonPropertyName("code")]
    public string Code { get; set; } = string.Empty;

    [JsonPropertyName("device")]
    public LanPairDevice Device { get; set; } = new();

    [JsonPropertyName("account")]
    public LanPeerAccount? Account { get; set; }
}

public sealed class LanPairHostDevice
{
    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;
}

/// <summary>Successful pair response; <see cref="Secret"/> is the 32-byte base64 grant secret.</summary>
public sealed class LanPairResponse
{
    [JsonPropertyName("grantId")]
    public string GrantId { get; set; } = string.Empty;

    [JsonPropertyName("projectId")]
    public string ProjectId { get; set; } = string.Empty;

    [JsonPropertyName("projectTitle")]
    public string ProjectTitle { get; set; } = string.Empty;

    [JsonPropertyName("role")]
    public string Role { get; set; } = string.Empty;

    [JsonPropertyName("hostDevice")]
    public LanPairHostDevice HostDevice { get; set; } = new();

    [JsonPropertyName("secret")]
    public string Secret { get; set; } = string.Empty;
}

public sealed class LanSummaryProject
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

public sealed class LanSummaryCounts
{
    [JsonPropertyName("papers")]
    public int Papers { get; set; }

    [JsonPropertyName("drafts")]
    public int Drafts { get; set; }

    [JsonPropertyName("annotations")]
    public int Annotations { get; set; }

    [JsonPropertyName("jobs")]
    public int Jobs { get; set; }
}

public sealed class LanSummaryDraft
{
    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("updatedAt")]
    public string UpdatedAt { get; set; } = string.Empty;
}

/// <summary>Body of <c>GET /sciark-lan/v1/summary?projectId=</c>; read-only by design.</summary>
public sealed class LanSummaryResponse
{
    [JsonPropertyName("project")]
    public LanSummaryProject Project { get; set; } = new();

    [JsonPropertyName("counts")]
    public LanSummaryCounts Counts { get; set; } = new();

    [JsonPropertyName("recentDrafts")]
    public List<LanSummaryDraft> RecentDrafts { get; set; } = [];
}

// -------------------------------------------------------------------------------------------------
// Discovery beacon.
// -------------------------------------------------------------------------------------------------

/// <summary>
/// UDP discovery packet. <see cref="Account"/> carries the account email label only (a beacon must
/// stay under 1200 bytes and must not leak project content); the full account object is only sent in
/// the pairing exchange.
/// </summary>
public sealed class LanBeacon
{
    [JsonPropertyName("proto")]
    public string Proto { get; set; } = LanBeaconCodec.Protocol;

    [JsonPropertyName("deviceId")]
    public string DeviceId { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("account")]
    public string? Account { get; set; }

    [JsonPropertyName("app")]
    public string App { get; set; } = LanBeaconCodec.AppName;

    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("pairPort")]
    public int PairPort { get; set; }

    [JsonPropertyName("projectCount")]
    public int ProjectCount { get; set; }
}

/// <summary>Frozen literals shared by the beacon builder, parser and the tests.</summary>
public static class LanBeaconCodec
{
    public const string Protocol = "sciark-lan@1";
    public const string AppName = "SciArk";
    public const int MaxBytes = 1200;
    public const int DiscoveryPort = 47899;

    private static readonly JsonSerializerOptions SerializerOptions = new()
    {
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
    };

    /// <summary>Serializes a beacon and refuses anything that would exceed the 1200-byte budget.</summary>
    public static bool TrySerialize(LanBeacon beacon, out string? json, out string? error)
    {
        json = null;
        error = null;

        var validationError = Validate(beacon);
        if (validationError is not null)
        {
            error = validationError;
            return false;
        }

        var text = JsonSerializer.Serialize(beacon, SerializerOptions);
        if (Encoding.UTF8.GetByteCount(text) > MaxBytes)
        {
            error = $"发现信标超过 {MaxBytes} 字节上限。";
            return false;
        }

        json = text;
        return true;
    }

    /// <summary>
    /// Parses and validates one received datagram. Unknown fields are ignored so a newer peer can
    /// add fields without breaking older clients; wrong protocol, app or port is rejected.
    /// </summary>
    public static bool TryParse(string? json, out LanBeacon? beacon, out string? error)
    {
        beacon = null;
        error = null;

        if (string.IsNullOrWhiteSpace(json))
        {
            error = "信标为空。";
            return false;
        }

        if (Encoding.UTF8.GetByteCount(json) > MaxBytes)
        {
            error = $"信标超过 {MaxBytes} 字节上限。";
            return false;
        }

        LanBeacon? parsed;
        try
        {
            parsed = JsonSerializer.Deserialize<LanBeacon>(json);
        }
        catch (JsonException ex)
        {
            error = $"信标 JSON 无效：{ex.Message}";
            return false;
        }

        if (parsed is null)
        {
            error = "信标 JSON 为空。";
            return false;
        }

        error = Validate(parsed);
        if (error is not null)
        {
            return false;
        }

        beacon = parsed;
        return true;
    }

    /// <summary>Validation shared by the builder and the parser.</summary>
    public static string? Validate(LanBeacon beacon)
    {
        if (!string.Equals(beacon.Proto, Protocol, StringComparison.Ordinal))
        {
            return $"协议不匹配：{beacon.Proto}";
        }

        if (!string.Equals(beacon.App, AppName, StringComparison.Ordinal))
        {
            return $"应用标识不匹配：{beacon.App}";
        }

        if (string.IsNullOrWhiteSpace(beacon.DeviceId) || beacon.DeviceId.Length > 64)
        {
            return "deviceId 缺失或过长。";
        }

        if (beacon.DeviceId.Any(char.IsControl))
        {
            return "deviceId 含控制字符。";
        }

        var name = (beacon.Name ?? string.Empty).Trim();
        if (name.Length == 0 || name.Length > 60 || name.Any(char.IsControl))
        {
            return "设备名称必须为 1..60 个可见字符。";
        }

        if (beacon.Account is { } account
            && (account.Length > 200 || account.Any(char.IsControl) || !account.Contains('@')))
        {
            return "account 标签必须是长度不超过 200 的邮箱。";
        }

        if (beacon.PairPort is < 1 or > 65535)
        {
            return $"pairPort 超出 1..65535：{beacon.PairPort}";
        }

        if (beacon.ProjectCount < 0)
        {
            return "projectCount 不能为负数。";
        }

        if (string.IsNullOrWhiteSpace(beacon.Version) || beacon.Version.Length > 32)
        {
            return "version 缺失或过长。";
        }

        return null;
    }

    /// <summary>The contract's account email rule: <c>^[^@\s]+@[^@\s]+\.[^@\s]+$</c>, ≤200 chars.</summary>
    public static bool IsValidAccountEmail(string? address)
    {
        if (string.IsNullOrWhiteSpace(address) || address.Length > 200)
        {
            return false;
        }

        var at = address.IndexOf('@');
        if (at <= 0 || at != address.LastIndexOf('@') || at == address.Length - 1)
        {
            return false;
        }

        var domain = address[(at + 1)..];
        var dot = domain.LastIndexOf('.');
        if (dot <= 0 || dot == domain.Length - 1)
        {
            return false;
        }

        foreach (var ch in address)
        {
            if (char.IsWhiteSpace(ch) || char.IsControl(ch))
            {
                return false;
            }
        }

        return true;
    }
}

// -------------------------------------------------------------------------------------------------
// Invite codes.
// -------------------------------------------------------------------------------------------------

/// <summary>The client-side half of the invite code contract (the core owns generation/validation).</summary>
public static class LanCodes
{
    public const int Length = 8;
    public const string Alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

    /// <summary>Upper-cases and strips spaces and dashes, matching the core's normalisation.</summary>
    public static string Normalize(string? code)
    {
        if (string.IsNullOrEmpty(code))
        {
            return string.Empty;
        }

        var builder = new StringBuilder(code.Length);
        foreach (var ch in code)
        {
            if (ch is ' ' or '-' or '\t')
            {
                continue;
            }

            builder.Append(char.ToUpperInvariant(ch));
        }

        return builder.ToString();
    }

    /// <summary>True when the normalised code is exactly eight characters of the contract alphabet.</summary>
    public static bool IsWellFormed(string? code)
    {
        var normalized = Normalize(code);
        return normalized.Length == Length && normalized.All(ch => Alphabet.Contains(ch, StringComparison.Ordinal));
    }

    /// <summary>Renders a code for display: <c>ABCD-EFGH</c>.</summary>
    public static string Format(string? code)
    {
        var normalized = Normalize(code);
        return normalized.Length == Length
            ? $"{normalized[..4]}-{normalized[4..]}"
            : normalized;
    }
}

/// <summary>Role and audit event constants from the M4.3 contract.</summary>
public static class LanRoles
{
    public const string Owner = "owner";
    public const string Participant = "participant";

    /// <summary>Display label used by the Windows UI (the wire value stays English).</summary>
    public static string Label(string? role) => role switch
    {
        Owner => "所有者",
        Participant => "参与者",
        _ => string.IsNullOrWhiteSpace(role) ? "未知角色" : role
    };
}

/// <summary>Audit event names recorded by the core.</summary>
public static class LanEvents
{
    public const string InviteCreated = "invite.created";
    public const string InviteRedeemed = "invite.redeemed";
    public const string GrantImported = "grant.imported";
    public const string GrantRevoked = "grant.revoked";
    public const string OwnershipTransferred = "ownership.transferred";

    public static string Label(string? value) => value switch
    {
        InviteCreated => "邀请已创建",
        InviteRedeemed => "邀请已兑换",
        GrantImported => "授权已导入",
        GrantRevoked => "授权已撤销",
        OwnershipTransferred => "所有权已移交",
        _ => string.IsNullOrWhiteSpace(value) ? "事件" : value
    };
}

// -------------------------------------------------------------------------------------------------
// HMAC signing for the read-only summary endpoint.
// -------------------------------------------------------------------------------------------------

/// <summary>
/// Signature scheme shared by the host and the guest:
/// <c>hex(HMAC-SHA256(secret, grantId + "\n" + timestamp + "\n" + method + "\n" + path))</c>.
/// <c>path</c> includes the query string exactly as sent.
/// </summary>
public static class LanSigning
{
    public const int ClockSkewSeconds = 300;

    /// <summary>Current unix time in seconds (the timestamp header is unix seconds, not milliseconds).</summary>
    public static long NowUnix() => DateTimeOffset.UtcNow.ToUnixTimeSeconds();

    public static string BuildPayload(string grantId, string timestamp, string method, string path) =>
        $"{grantId}\n{timestamp}\n{method.ToUpperInvariant()}\n{path}";

    /// <summary>Computes the lowercase hex signature for a base64 secret.</summary>
    public static string ComputeHex(string secretBase64, string grantId, string timestamp, string method, string path)
    {
        var key = Convert.FromBase64String(secretBase64);
        var payload = Encoding.UTF8.GetBytes(BuildPayload(grantId, timestamp, method, path));
        return Convert.ToHexStringLower(HMACSHA256.HashData(key, payload));
    }

    /// <summary>Constant-time verification of a supplied hex signature.</summary>
    public static bool VerifyHex(
        string secretBase64,
        string grantId,
        string timestamp,
        string method,
        string path,
        string? suppliedHex)
    {
        if (string.IsNullOrWhiteSpace(suppliedHex))
        {
            return false;
        }

        string expected;
        byte[] supplied;
        try
        {
            expected = ComputeHex(secretBase64, grantId, timestamp, method, path);
            supplied = Convert.FromHexString(suppliedHex.Trim());
        }
        catch (Exception)
        {
            return false;
        }

        var expectedBytes = Convert.FromHexString(expected);
        return supplied.Length == expectedBytes.Length
            && CryptographicOperations.FixedTimeEquals(supplied, expectedBytes);
    }

    /// <summary>True when a unix-second timestamp is within the allowed clock skew.</summary>
    public static bool IsTimestampFresh(string? timestampText, long nowUnix, int skewSeconds = ClockSkewSeconds) =>
        long.TryParse(timestampText, out var timestamp)
        && Math.Abs(nowUnix - timestamp) <= skewSeconds;
}

/// <summary>Creates the random 32-byte base64 grant secret handed out during pairing.</summary>
public static class LanSecrets
{
    public const int SecretBytes = 32;

    public static string Create() => Convert.ToBase64String(RandomNumberGenerator.GetBytes(SecretBytes));

    /// <summary>True when the value decodes to at least 16 and at most 128 bytes.</summary>
    public static bool IsWellFormed(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return false;
        }

        try
        {
            var bytes = Convert.FromBase64String(value);
            return bytes.Length is >= 16 and <= 128;
        }
        catch (FormatException)
        {
            return false;
        }
    }
}
