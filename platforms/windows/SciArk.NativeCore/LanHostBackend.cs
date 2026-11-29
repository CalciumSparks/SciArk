using System.IO;
using System.Text.Json;

namespace SciArk.NativeCore;

/// <summary>
/// Host-side glue between <see cref="LanHostService"/> and the core: validates pairing codes through
/// <c>lan.redeemInvite</c>, mints and DPAPI-protects the 32-byte grant secret, and assembles the
/// read-only summary. The WinUI view talks to this through <see cref="LanHostService"/>; the probe
/// drives it directly for the loopback pair/summary round-trip.
///
/// Nothing here logs or persists the secret outside <see cref="LanSecretStore"/>.
/// </summary>
public sealed class LanHostBackend
{
    private readonly NativeCoreClient _core;
    private readonly LanInviteBoard _board;
    private readonly object _gate = new();
    private Dictionary<string, LanGrant> _grants = new(StringComparer.Ordinal);
    private long _grantsLoadedAt;
    private Func<ProjectSummary?> _activeProject;

    public LanHostBackend(
        NativeCoreClient core,
        LanInviteBoard board,
        Func<ProjectSummary?> activeProject)
    {
        _core = core ?? throw new ArgumentNullException(nameof(core));
        _board = board ?? throw new ArgumentNullException(nameof(board));
        _activeProject = activeProject ?? throw new ArgumentNullException(nameof(activeProject));
    }

    /// <summary>Last failure inside a summary build, for the diagnostics line in the UI.</summary>
    public string? LastError { get; private set; }

    public void SetActiveProjectProvider(Func<ProjectSummary?> provider)
    {
        _activeProject = provider ?? throw new ArgumentNullException(nameof(provider));
    }

    public LanHostOptions BuildOptions(int port = 47900) => new()
    {
        PairHandler = HandlePair,
        SecretLookup = SecretLookup,
        GrantProjectLookup = GrantProjectLookup,
        IsGrantRevoked = IsGrantRevoked,
        SummaryBuilder = BuildSummary,
        Port = port
    };

    // ---------------------------------------------------------------------------------------------
    // Pairing
    // ---------------------------------------------------------------------------------------------

    public LanPairResponse HandlePair(LanPairRequest pair)
    {
        if (pair?.Device is null)
        {
            throw new LanHostException(System.Net.HttpStatusCode.BadRequest, "invalid pairing request");
        }

        var now = DateTimeOffset.UtcNow;
        if (!_board.TryResolve(pair.Code, now, out var entry, out var boardError) || entry is null)
        {
            throw new LanHostException(System.Net.HttpStatusCode.BadRequest, MapBoardError(boardError));
        }

        LanRedeemResult redeemed;
        try
        {
            var peer = new LanPeerRef
            {
                DeviceId = pair.Device.DeviceId,
                Name = pair.Device.Name,
                Account = pair.Account
            };
            redeemed = _core.LanRedeemInvite(entry.InviteId, pair.Code, peer);
        }
        catch (NativeCoreException ex)
        {
            // Older cores simply do not have lan.* yet; the guest gets a clear failure, not a crash.
            throw new LanHostException(
                NativeCoreClient.IsOlderCore(ex)
                    ? System.Net.HttpStatusCode.NotImplemented
                    : System.Net.HttpStatusCode.BadRequest,
                MapRedeemError(ex));
        }

        var grantId = redeemed.Grant?.GrantId;
        if (string.IsNullOrWhiteSpace(grantId))
        {
            throw new LanHostException(System.Net.HttpStatusCode.InternalServerError, "pairing failed");
        }

        var secret = LanSecrets.Create();
        if (!LanSecretStore.TrySave(grantId, secret, out var saveError))
        {
            try
            {
                _core.LanRevokeGrant(redeemed.ProjectId, grantId);
            }
            catch (NativeCoreException)
            {
                // The grant cannot be used without a local secret either way.
            }

            throw new LanHostException(
                System.Net.HttpStatusCode.InternalServerError,
                "failed to persist pairing secret",
                saveError);
        }

        _board.Forget(entry.InviteId);
        RefreshGrantCache();
        RememberGuest(grantId, redeemed.Grant);

        LanDevice host;
        try
        {
            host = _core.LanIdentity().Device;
        }
        catch (NativeCoreException)
        {
            throw new LanHostException(System.Net.HttpStatusCode.InternalServerError, "pairing failed");
        }

        return new LanPairResponse
        {
            GrantId = grantId,
            ProjectId = redeemed.ProjectId,
            ProjectTitle = redeemed.ProjectTitle,
            Role = redeemed.Grant?.Role ?? LanRoles.Participant,
            HostDevice = new LanPairHostDevice { DeviceId = host.DeviceId, Name = host.Name },
            Secret = secret
        };
    }

    private void RememberGuest(string grantId, LanGrant? grant)
    {
        if (grant is null)
        {
            return;
        }

        lock (_gate)
        {
            _grants[grantId] = grant;
            _grantsLoadedAt = Environment.TickCount64;
        }
    }

    private static string MapBoardError(LanInviteError error) => error switch
    {
        LanInviteError.Expired => "invite code expired",
        LanInviteError.None => "invite code does not match",
        _ => "invite code does not match"
    };

    private static string MapRedeemError(NativeCoreException ex)
    {
        var text = ex.Message ?? string.Empty;
        if (text.Contains("expired", StringComparison.OrdinalIgnoreCase))
        {
            return "invite code expired";
        }

        if (text.Contains("already used", StringComparison.OrdinalIgnoreCase))
        {
            return "invite code already used";
        }

        if (text.Contains("does not match", StringComparison.OrdinalIgnoreCase))
        {
            return "invite code does not match";
        }

        return "invalid pairing request";
    }

    // ---------------------------------------------------------------------------------------------
    // Signed reads
    // ---------------------------------------------------------------------------------------------

    public string? SecretLookup(string grantId)
    {
        if (!LanSecretStore.IsValidGrantId(grantId))
        {
            return null;
        }

        return LanSecretStore.TryLoad(grantId, out var secret, out _) ? secret : null;
    }

    public string? GrantProjectLookup(string grantId)
    {
        EnsureGrantCache(force: false);
        lock (_gate)
        {
            return _grants.TryGetValue(grantId, out var grant) ? grant.ProjectId : null;
        }
    }

    public bool IsGrantRevoked(string grantId)
    {
        EnsureGrantCache(force: false);
        lock (_gate)
        {
            return _grants.TryGetValue(grantId, out var grant) && grant.IsRevoked;
        }
    }

    /// <summary>Re-reads <c>lan.grants</c> into the cache used by the request handlers.</summary>
    public void RefreshGrantCache()
    {
        try
        {
            var list = _core.LanGrants();
            lock (_gate)
            {
                _grants = list.ToDictionary(grant => grant.GrantId, StringComparer.Ordinal);
                _grantsLoadedAt = Environment.TickCount64;
            }
        }
        catch (NativeCoreException)
        {
            // The cache stays as-is; the handler simply will not recognise new grants yet.
        }
    }

    private void EnsureGrantCache(bool force)
    {
        lock (_gate)
        {
            if (!force && _grantsLoadedAt != 0 && Environment.TickCount64 - _grantsLoadedAt < 5000)
            {
                return;
            }
        }

        RefreshGrantCache();
    }

    /// <summary>
    /// Builds the read-only summary for the project this window has open. Grants for other projects
    /// resolve to 404 until that project is opened; the collaboration page only shares the open one.
    /// </summary>
    public LanSummaryResponse? BuildSummary(string projectId)
    {
        var project = _activeProject();
        if (project is null || !string.Equals(project.Id, projectId, StringComparison.Ordinal))
        {
            return null;
        }

        try
        {
            var papers = _core.ListPapers(projectId, 200, 0);
            var annotations = 0;
            foreach (var paper in papers.Papers.Take(100))
            {
                annotations += _core.GetAnnotations(projectId, paper.Id).Annotations.Count;
            }

            var drafts = _core.ListDrafts(projectId);
            var jobs = _core.ListJobs(projectId, 200);

            var recent = drafts.Drafts
                .OrderByDescending(draft => ParseTimestamp(draft.UpdatedAt))
                .Take(3)
                .Select(draft => new LanSummaryDraft
                {
                    Title = draft.Title,
                    UpdatedAt = draft.UpdatedAt
                })
                .ToList();

            LastError = null;
            return new LanSummaryResponse
            {
                Project = new LanSummaryProject
                {
                    Id = project.Id,
                    Title = project.Title,
                    UpdatedAt = project.UpdatedAt
                },
                Counts = new LanSummaryCounts
                {
                    Papers = papers.Total,
                    Drafts = drafts.Drafts.Count,
                    Annotations = annotations,
                    Jobs = jobs.Count
                },
                RecentDrafts = recent
            };
        }
        catch (NativeCoreException ex)
        {
            LastError = $"生成共享摘要失败：{ex.Message}";
            return null;
        }
        catch (JsonException ex)
        {
            LastError = $"无法读取项目内容：{ex.Message}";
            return null;
        }
        catch (IOException ex)
        {
            LastError = $"无法读取项目文件：{ex.Message}";
            return null;
        }
    }

    private static DateTimeOffset ParseTimestamp(string? iso)
    {
        return DateTimeOffset.TryParse(
            iso,
            System.Globalization.CultureInfo.InvariantCulture,
            System.Globalization.DateTimeStyles.AssumeUniversal | System.Globalization.DateTimeStyles.AdjustToUniversal,
            out var parsed)
            ? parsed
            : DateTimeOffset.MinValue;
    }
}
