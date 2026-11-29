using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// M4.3 LAN collaboration RPCs (<c>lan.*</c>). The core stores identity, invite hashes, grants and
/// the audit trail; discovery/pairing/summary transport lives in <see cref="LanDiscoveryService"/>,
/// <see cref="LanHostService"/> and <see cref="LanGuestClient"/>.
///
/// The wrapper keeps the core's validation authoritative: names, e-mail shapes, invite codes and
/// grant state are checked by the core, so errors arrive as <see cref="NativeCoreException"/> with
/// the contract's <c>invalid_params</c>/<c>not_found</c> codes and messages.
/// </summary>
public sealed partial class NativeCoreClient
{
    /// <summary><c>lan.identity {}</c> → <c>{ device, account }</c>; creates the device row on first call.</summary>
    public LanIdentityResult LanIdentity() =>
        InvokeLan<LanIdentityResult>("lan.identity", new Dictionary<string, object?>());

    /// <summary><c>lan.saveIdentity { name }</c>; the name must be 1..60 characters after trim.</summary>
    public LanDeviceResult LanSaveIdentity(string name)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["name"] = name ?? string.Empty
        };

        return InvokeLan<LanDeviceResult>("lan.saveIdentity", parameters);
    }

    /// <summary><c>lan.saveAccount { email, displayName }</c>; displayName may be empty.</summary>
    public LanAccountResult LanSaveAccount(string email, string displayName)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["email"] = email ?? string.Empty,
            ["displayName"] = displayName ?? string.Empty
        };

        return InvokeLan<LanAccountResult>("lan.saveAccount", parameters);
    }

    /// <summary><c>lan.clearAccount {}</c> → <c>{ account: null }</c>.</summary>
    public LanAccountResult LanClearAccount() =>
        InvokeLan<LanAccountResult>("lan.clearAccount", new Dictionary<string, object?>());

    /// <summary>
    /// <c>lan.createInvite { projectId, role, ttlMinutes? }</c>. The invite code is returned once;
    /// the core stores only its SHA-256 hex. <paramref name="ttlMinutes"/> defaults to the core's 10.
    /// </summary>
    public LanInviteResult LanCreateInvite(string projectId, int? ttlMinutes = null, string role = LanRoles.Participant)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["role"] = role
        };

        if (ttlMinutes is { } ttl)
        {
            parameters["ttlMinutes"] = ttl;
        }

        return InvokeLan<LanInviteResult>("lan.createInvite", parameters);
    }

    /// <summary>
    /// <c>lan.redeemInvite { inviteId, code, peer }</c> → <c>{ grant, projectId, projectTitle }</c>.
    /// Expired, mismatched and already-used codes surface as <c>invalid_params</c> with the contract
    /// messages.
    /// </summary>
    public LanRedeemResult LanRedeemInvite(string inviteId, string code, LanPeerRef peer)
    {
        var peerWire = new Dictionary<string, object?>
        {
            ["deviceId"] = peer.DeviceId,
            ["name"] = peer.Name
        };

        if (peer.Account is { } account
            && (!string.IsNullOrWhiteSpace(account.Email) || !string.IsNullOrWhiteSpace(account.DisplayName)))
        {
            peerWire["account"] = new Dictionary<string, object?>
            {
                ["email"] = account.Email,
                ["displayName"] = account.DisplayName
            };
        }

        var parameters = new Dictionary<string, object?>
        {
            ["inviteId"] = inviteId,
            ["code"] = code,
            ["peer"] = peerWire
        };

        return InvokeLan<LanRedeemResult>("lan.redeemInvite", parameters);
    }

    /// <summary>
    /// <c>lan.importGrant { projectId, projectTitle, grant }</c>: the guest's local copy after a
    /// successful pairing so both sides can list the relationship.
    /// </summary>
    public LanGrantResult LanImportGrant(string projectId, string projectTitle, LanGrantPayload grant)
    {
        var grantWire = new Dictionary<string, object?>
        {
            ["grantId"] = grant.GrantId,
            ["projectId"] = grant.ProjectId,
            ["role"] = grant.Role,
            ["hostDeviceId"] = grant.HostDeviceId,
            ["hostName"] = grant.HostName
        };

        if (!string.IsNullOrWhiteSpace(grant.PeerEmail))
        {
            grantWire["peerEmail"] = grant.PeerEmail;
        }

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["projectTitle"] = projectTitle,
            ["grant"] = grantWire
        };

        return InvokeLan<LanGrantResult>("lan.importGrant", parameters);
    }

    /// <summary><c>lan.grants { projectId? }</c>; newest first.</summary>
    public IReadOnlyList<LanGrant> LanGrants(string? projectId = null)
    {
        var parameters = new Dictionary<string, object?>();
        if (!string.IsNullOrWhiteSpace(projectId))
        {
            parameters["projectId"] = projectId;
        }

        return InvokeLan<LanGrantListResult>("lan.grants", parameters).Grants;
    }

    /// <summary><c>lan.revokeGrant { projectId, grantId }</c>; idempotent.</summary>
    public LanGrantResult LanRevokeGrant(string projectId, string grantId)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["grantId"] = grantId
        };

        return InvokeLan<LanGrantResult>("lan.revokeGrant", parameters);
    }

    /// <summary>
    /// <c>lan.transferOwnership { projectId, toGrantId, actorDeviceId }</c>. The actor must be the
    /// current owner; the target grant must be active and in the same project.
    /// </summary>
    public LanTransferResult LanTransferOwnership(string projectId, string toGrantId, string actorDeviceId)
    {
        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["toGrantId"] = toGrantId,
            ["actorDeviceId"] = actorDeviceId
        };

        return InvokeLan<LanTransferResult>("lan.transferOwnership", parameters);
    }

    /// <summary><c>lan.audit { projectId?, limit? }</c>; newest first, limit default 50 / max 200.</summary>
    public IReadOnlyList<LanAuditEvent> LanAudit(string? projectId = null, int? limit = null)
    {
        var parameters = new Dictionary<string, object?>();
        if (!string.IsNullOrWhiteSpace(projectId))
        {
            parameters["projectId"] = projectId;
        }

        if (limit is { } value)
        {
            parameters["limit"] = value;
        }

        return InvokeLan<LanAuditResult>("lan.audit", parameters).Events;
    }

    /// <summary>Shared error mapping so a malformed <c>lan.*</c> payload is named consistently.</summary>
    private T InvokeLan<T>(string method, IReadOnlyDictionary<string, object?> parameters)
        where T : class
    {
        try
        {
            return Invoke<T>(method, parameters);
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(
                0,
                $"无法解析 {method} 的返回结果：{ex.Message}",
                null,
                ex);
        }
    }
}
