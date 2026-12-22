using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// P/Invoke wrapper for the Rust core's C ABI (see <c>protocol/native-core-v1.md</c>).
/// <para>
/// Every call is a synchronous JSON request/response round trip:
/// <c>sciark_core_invoke(requestUtf8, out responseUtf8)</c>. A missing or unloadable
/// <c>sciark_core.dll</c> surfaces as <see cref="NativeCoreUnavailableException"/> rather than a
/// process crash, so the UI can show setup guidance.
/// </para>
/// </summary>
public sealed partial class NativeCoreClient
{
    public const string LibraryName = "sciark_core";
    public const string LibraryFileName = "sciark_core.dll";

    /// <summary>Environment override, useful for tests and side-by-side builds.</summary>
    public const string LibraryPathEnvironmentVariable = "SCIARK_CORE_DLL";

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        WriteIndented = false,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
    };

    private static readonly object ResolverGate = new();
    private static IntPtr _libraryHandle = IntPtr.Zero;
    private static string? _loadedLibraryPath;

    private readonly object _invokeGate = new();
    private readonly string? _explicitLibraryPath;
    private IReadOnlyList<string> _searchPaths = [];

    static NativeCoreClient()
    {
        // Resolve the core explicitly: the app is unpackaged, so "next to the exe" must be
        // searched deliberately, and a missing DLL must not throw out of LoadLibrary.
        NativeLibrary.SetDllImportResolver(typeof(NativeCoreClient).Assembly, ResolveLibrary);
    }

    /// <param name="explicitLibraryPath">
    /// Optional absolute path to <c>sciark_core.dll</c>. When null the resolver checks the
    /// <c>SCIARK_CORE_DLL</c> environment variable, the application directory, and the repository
    /// build folders (developer convenience when running straight from <c>bin/</c>).
    /// </param>
    public NativeCoreClient(string? explicitLibraryPath = null)
    {
        _explicitLibraryPath = NullIfBlank(explicitLibraryPath);
        _searchPaths = EnumerateCandidates(_explicitLibraryPath).ToList();
    }

    /// <summary>Last probe result; <see cref="NativeCoreState.Unknown"/> before <see cref="Probe"/>.</summary>
    public NativeCoreStatus Status { get; private set; } = NativeCoreStatus.Unknown([]);

    /// <summary>Absolute path of the library that was actually loaded, when known.</summary>
    public string? LoadedLibraryPath => _loadedLibraryPath;

    /// <summary>Absolute paths probed for the library.</summary>
    public IReadOnlyList<string> SearchPaths => _searchPaths;

    /// <summary>
    /// Loads the library and calls <c>core.version</c>. Never throws; failures are reported in the
    /// returned <see cref="NativeCoreStatus"/> so the launcher can keep rendering.
    /// </summary>
    public NativeCoreStatus Probe()
    {
        _searchPaths = EnumerateCandidates(_explicitLibraryPath).ToList();

        try
        {
            var version = GetVersion();
            var libPath = _loadedLibraryPath;
            Status = NativeCoreStatus.Ready(version, libPath, _searchPaths);
        }
        catch (NativeCoreUnavailableException ex)
        {
            // Reset so a retry after copying the DLL re-runs the probe instead of reusing a miss.
            ResetLibraryCache();
            Status = NativeCoreStatus.Missing(
                "找不到或无法加载原生核心 sciark_core.dll。请构建 Rust 核心后把 DLL 复制到应用目录，或设置 SCIARK_CORE_DLL 环境变量。",
                _searchPaths,
                null);
            _ = ex;
        }
        catch (NativeCoreException ex)
        {
            Status = NativeCoreStatus.Failed($"核心返回错误（{ex.Code}）：{ex.Message}", _searchPaths, _loadedLibraryPath);
        }
        catch (Exception ex)
        {
            Status = NativeCoreStatus.Failed($"核心探测失败：{ex.Message}", _searchPaths, _loadedLibraryPath);
        }

        return Status;
    }

    /// <summary>Invokes a core method and returns its <c>result</c> payload.</summary>
    /// <exception cref="NativeCoreUnavailableException">The native library is missing.</exception>
    /// <exception cref="NativeCoreException">The core answered <c>"ok": false</c>.</exception>
    /// <exception cref="NativeCoreInvocationException">The transport status was non-zero or malformed.</exception>
    public JsonElement Invoke(string method, IReadOnlyDictionary<string, object?>? parameters = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(method);

        var request = new Dictionary<string, object?>
        {
            ["id"] = Guid.NewGuid().ToString("N"),
            ["method"] = method,
            ["params"] = parameters ?? new Dictionary<string, object?>()
        };

        var payload = JsonSerializer.Serialize(request, JsonOptions);
        var responseJson = InvokeTransport(payload, method);
        return ReadEnvelope(responseJson, method);
    }

    /// <summary>Convenience helper that deserializes the result into <typeparamref name="T"/>.</summary>
    public T Invoke<T>(string method, IReadOnlyDictionary<string, object?>? parameters = null)
    {
        var result = Invoke(method, parameters);
        try
        {
            return result.Deserialize<T>(JsonOptions)
                   ?? throw new NativeCoreInvocationException(0, $"核心方法 {method} 返回了空结果。", result.GetRawText());
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 {method} 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    public CoreVersionInfo GetVersion() => Invoke<CoreVersionInfo>("core.version");

    public BootstrapResult Bootstrap() => Invoke<BootstrapResult>("app.bootstrap");

    public IReadOnlyList<ProjectSummary> ListProjects() =>
        Invoke<List<ProjectSummary>>("projects.list") ?? [];

    public ProjectSummary OpenProject(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        return Invoke<ProjectSummary>("projects.open", new Dictionary<string, object?>
        {
            ["id"] = projectId
        });
    }

    public ProjectSummary CreateProject(CreateProjectRequest request)
    {
        ArgumentNullException.ThrowIfNull(request);
        var parameters = new Dictionary<string, object?>
        {
            ["title"] = request.Title,
            ["field"] = request.Field,
            ["question"] = request.Question,
            ["summary"] = request.Summary,
            ["researchType"] = request.ResearchType,
            ["stage"] = request.Stage
        };

        // Optional project folder (core 0.24.0): only sent when supplied so older cores keep their
        // default and never see a blank workspaceDir.
        if (!string.IsNullOrWhiteSpace(request.WorkspaceDir))
        {
            parameters["workspaceDir"] = request.WorkspaceDir;
        }

        return Invoke<ProjectSummary>("projects.create", parameters);
    }

    public CoreSettings GetSettings() => Invoke<CoreSettings>("settings.get");

    /// <summary>Known literature connectors and whether native M2 can use them.</summary>
    public LiteratureSourceList GetLiteratureSources() => Invoke<LiteratureSourceList>("literature.sources");

    /// <summary>
    /// Campus catalogue for the user to open the institution's login/database page in the
    /// default browser. The native app never receives the user's campus password or cookies.
    /// </summary>
    public CampusSourceList GetCampusSources() => Invoke<CampusSourceList>("literature.campusSources");

    /// <summary>
    /// Searches public literature metadata through the core. The method returns <c>ok:true</c> even
    /// when individual sources fail; inspect <see cref="LiteratureSearchResult.Reports"/>.
    /// </summary>
    public LiteratureSearchResult SearchLiterature(string query, IReadOnlyList<string>? sources = null, int limit = 10)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(query);

        var parameters = new Dictionary<string, object?>
        {
            ["query"] = query,
            ["limit"] = limit
        };

        if (sources is { Count: > 0 })
        {
            parameters["sources"] = sources.ToArray();
        }

        return Invoke<LiteratureSearchResult>("literature.search", parameters);
    }

    /// <summary>Imports normalized records into the project's native <c>papers</c> table.</summary>
    public PapersImportResult ImportPapers(string projectId, IReadOnlyList<PaperRecord> records)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentNullException.ThrowIfNull(records);

        return Invoke<PapersImportResult>("papers.import", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["records"] = records.ToArray()
        });
    }

    /// <summary>
    /// Imports RIS records exported from campus databases (<c>papers.importRis</c>, core 0.7.0 /
    /// M2.3a). The core parses the RIS text, stamps <paramref name="source"/> and
    /// <paramref name="tags"/> onto every newly stored row and deduplicates by DOI/title. The result
    /// keeps the same <c>imported</c>/<c>duplicates</c> shape as <c>papers.import</c>. Callers should
    /// treat <c>unknown_method</c> as "this core predates RIS import", not as a general failure.
    /// </summary>
    public PapersImportResult ImportRis(
        string projectId,
        string ris,
        string? source = null,
        IReadOnlyList<string>? tags = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(ris);

        return Invoke<PapersImportResult>("papers.importRis", new RisImportRequest
        {
            ProjectId = projectId,
            Ris = ris,
            Source = source,
            Tags = tags
        }.ToWire());
    }

    /// <summary>
    /// Lists papers stored in one project, newest first (<c>papers.list</c>, core 0.3.0).
    /// Callers should treat <c>unknown_method</c> as "this core predates the library" rather than
    /// as a general failure.
    /// </summary>
    public PaperListResult ListPapers(string projectId, int limit = 50, int offset = 0)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        if (limit is < 1 or > 200)
        {
            throw new ArgumentOutOfRangeException(nameof(limit), limit, "limit must be between 1 and 200.");
        }

        if (offset < 0)
        {
            throw new ArgumentOutOfRangeException(nameof(offset), offset, "offset must be zero or greater.");
        }

        return Invoke<PaperListResult>("papers.list", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["limit"] = limit,
            ["offset"] = offset
        });
    }

    /// <summary>
    /// Imports a local PDF into the project library (<c>papers.importPdf</c>, core 0.6.0). The core
    /// validates the file, copies it into its attachments directory and deduplicates by DOI/title;
    /// optional metadata is only sent when supplied. Callers should treat <c>unknown_method</c> as
    /// "this core predates PDF import" instead of a general failure.
    /// </summary>
    public PdfImportResult ImportPdf(
        string projectId,
        string sourcePath,
        string? title = null,
        IReadOnlyList<string>? authors = null,
        int? year = null,
        string? doi = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(sourcePath);

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["sourcePath"] = sourcePath
        };

        if (!string.IsNullOrWhiteSpace(title))
        {
            parameters["title"] = title.Trim();
        }

        if (authors is { Count: > 0 })
        {
            var cleaned = authors
                .Where(author => !string.IsNullOrWhiteSpace(author))
                .Select(author => author.Trim())
                .ToArray();
            if (cleaned.Length > 0)
            {
                parameters["authors"] = cleaned;
            }
        }

        if (year is > 0)
        {
            parameters["year"] = year.Value;
        }

        if (!string.IsNullOrWhiteSpace(doi))
        {
            parameters["doi"] = doi.Trim();
        }

        return Invoke<PdfImportResult>("papers.importPdf", parameters);
    }

    /// <summary>
    /// Resolves the stored PDF copy for one paper (<c>papers.pdf</c>, core 0.6.0). The core checks that
    /// the paper belongs to the project and that the file still exists; callers must not fabricate a
    /// path when this fails.
    /// </summary>
    public PaperPdfResult GetPaperPdf(string projectId, string paperId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(paperId);

        return Invoke<PaperPdfResult>("papers.pdf", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId
        });
    }

    /// <summary>
    /// Lists the project's drafts, newest first (<c>drafts.list</c>, core 0.4.0). An empty project
    /// returns an empty list rather than an error. Callers should treat <c>unknown_method</c> as
    /// "this core predates the writing cabin" instead of a general failure.
    /// </summary>
    public DraftListResult ListDrafts(string projectId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);

        var result = Invoke("drafts.list", new Dictionary<string, object?>
        {
            ["projectId"] = projectId
        });

        // The documented shape is {drafts:[…]}; accepting a bare array keeps the client tolerant of
        // early 0.4 preview builds without inventing data.
        if (result.ValueKind == JsonValueKind.Array)
        {
            return new DraftListResult
            {
                Drafts = result.Deserialize<List<DraftSummary>>(JsonOptions) ?? []
            };
        }

        try
        {
            return result.Deserialize<DraftListResult>(JsonOptions) ?? new DraftListResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.list 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Loads one full draft (<c>drafts.get</c>, core 0.4.0). A missing project draft — the core
    /// answers <c>not_found</c> when neither an id nor a newest draft exists — returns
    /// <see langword="null"/> so the page can show its empty state without treating it as an error.
    /// </summary>
    public DraftDocument? GetDraft(string projectId, string? draftId = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId
        };

        if (!string.IsNullOrWhiteSpace(draftId))
        {
            parameters["draftId"] = draftId;
        }

        try
        {
            var result = Invoke("drafts.get", parameters);
            return ParseDraft(result, "drafts.get");
        }
        catch (NativeCoreException ex) when (ex.Code == "not_found")
        {
            return null;
        }
    }

    /// <summary>
    /// Creates or updates a draft (<c>drafts.save</c>, core 0.4.0). Omitting
    /// <see cref="DraftSaveRequest.Id"/> creates a new draft and lets the core generate the id; the
    /// core also stamps timestamps and recomputes the word count.
    /// </summary>
    public DraftDocument SaveDraft(string projectId, DraftSaveRequest draft)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentNullException.ThrowIfNull(draft);

        var result = Invoke("drafts.save", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draft"] = draft.ToWire()
        });

        return ParseDraft(result, "drafts.save");
    }

    /// <summary>
    /// Reads the draft object out of a <c>drafts.get</c>/<c>drafts.save</c> result. The contract
    /// returns the draft at the root; <c>{draft:{…}}</c> is accepted as well so a preview build
    /// that wraps the object does not break the editor.
    /// </summary>
    private static DraftDocument ParseDraft(JsonElement result, string method)
    {
        if (result.ValueKind == JsonValueKind.Object)
        {
            if (result.TryGetProperty("draft", out var nested) && nested.ValueKind == JsonValueKind.Object)
            {
                return DeserializeDraft(nested, method);
            }

            if (result.TryGetProperty("id", out _) || result.TryGetProperty("projectId", out _))
            {
                return DeserializeDraft(result, method);
            }
        }

        throw new NativeCoreInvocationException(0, $"{method} 返回了无法识别的草稿结构。", result.GetRawText());
    }

    private static DraftDocument DeserializeDraft(JsonElement payload, string method)
    {
        DraftDocument? draft;
        try
        {
            draft = payload.Deserialize<DraftDocument>(JsonOptions);
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 {method} 的草稿：{ex.Message}", payload.GetRawText(), ex);
        }

        if (draft is null || string.IsNullOrWhiteSpace(draft.Id))
        {
            throw new NativeCoreInvocationException(0, $"{method} 没有返回草稿 id。", payload.GetRawText());
        }

        draft.Title = string.IsNullOrWhiteSpace(draft.Title) ? "未命名文稿" : draft.Title;
        draft.LatexSource ??= string.Empty;
        draft.Sections ??= [];
        return draft;
    }

    /// <summary>
    /// Lists the core's static draft templates (<c>drafts.templates</c>, core 0.5.0 / M3.2). The
    /// order is fixed (article-en, ctexart-zh, report, ieee) so the picker is deterministic.
    /// </summary>
    public DraftTemplateListResult ListDraftTemplates()
    {
        var result = Invoke("drafts.templates");

        try
        {
            if (result.ValueKind == JsonValueKind.Array)
            {
                return new DraftTemplateListResult
                {
                    Templates = result.Deserialize<List<DraftTemplate>>(JsonOptions) ?? []
                };
            }

            return result.Deserialize<DraftTemplateListResult>(JsonOptions) ?? new DraftTemplateListResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.templates 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Lists a draft's snapshots, newest first and capped by the core at 30
    /// (<c>drafts.versions</c>, core 0.5.0 / M3.2). A missing history table is an empty list, not an
    /// error, so a draft from another client can still open its version panel.
    /// </summary>
    public DraftVersionListResult ListDraftVersions(string projectId, string draftId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);

        var result = Invoke("drafts.versions", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId
        });

        try
        {
            if (result.ValueKind == JsonValueKind.Array)
            {
                return new DraftVersionListResult
                {
                    Versions = result.Deserialize<List<DraftVersionSummary>>(JsonOptions) ?? []
                };
            }

            return result.Deserialize<DraftVersionListResult>(JsonOptions) ?? new DraftVersionListResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.versions 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Stores the draft's current title, sections, LaTeX source and template id as a snapshot
    /// (<c>drafts.snapshot</c>, M3.2). A blank label becomes the core's "未命名快照"; the draft
    /// itself is not modified.
    /// </summary>
    public DraftVersionSummary SnapshotDraft(string projectId, string draftId, string? label = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId
        };

        if (!string.IsNullOrWhiteSpace(label))
        {
            parameters["label"] = label.Trim();
        }

        var result = Invoke("drafts.snapshot", parameters);

        try
        {
            if (result.ValueKind == JsonValueKind.Object &&
                result.TryGetProperty("version", out var nested) &&
                nested.ValueKind == JsonValueKind.Object)
            {
                return nested.Deserialize<DraftVersionSummary>(JsonOptions)
                       ?? throw new NativeCoreInvocationException(0, "drafts.snapshot 返回了空版本。", result.GetRawText());
            }

            return result.Deserialize<DraftVersionSummary>(JsonOptions)
                   ?? throw new NativeCoreInvocationException(0, "drafts.snapshot 返回了空版本。", result.GetRawText());
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.snapshot 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Restores one snapshot over the draft (<c>drafts.restore</c>, M3.2) and returns the resulting
    /// draft. The core keeps the history and preserves <c>createdAt</c>; it does not take a safety
    /// snapshot, so callers that want one must call <see cref="SnapshotDraft"/> first.
    /// </summary>
    public DraftDocument RestoreDraft(string projectId, string draftId, string versionId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(versionId);

        var result = Invoke("drafts.restore", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["versionId"] = versionId
        });

        return ParseDraft(result, "drafts.restore");
    }

    /// <summary>
    /// Builds BibTeX for the selected papers (<c>papers.bibtex</c>, core 0.5.0 / M3.2). The ids are
    /// trimmed and de-duplicated by the core, and every id must exist in the project. An empty
    /// selection is valid and returns empty entries.
    /// </summary>
    public BibtexResult GetBibtex(string projectId, IEnumerable<string> paperIds)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentNullException.ThrowIfNull(paperIds);

        var ids = paperIds
            .Where(id => !string.IsNullOrWhiteSpace(id))
            .Select(id => id.Trim())
            .ToArray();

        var result = Invoke("papers.bibtex", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["ids"] = ids
        });

        try
        {
            return result.Deserialize<BibtexResult>(JsonOptions) ?? new BibtexResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 papers.bibtex 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Reports whether the core can typeset with a local Tectonic binary (<c>latex.status</c>,
    /// core 0.4.1 / M3.1). When <see cref="LatexStatus.Available"/> is false the client must keep the
    /// LaTeX source editable and show <see cref="LatexStatus.Reason"/> instead of a fake preview.
    /// </summary>
    public LatexStatus GetLatexStatus()
    {
        var result = Invoke("latex.status");

        try
        {
            return result.Deserialize<LatexStatus>(JsonOptions)
                   ?? throw new NativeCoreInvocationException(0, "latex.status 返回了空结果。", result.GetRawText());
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 latex.status 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Typesets the supplied LaTeX through the core's Tectonic integration (<c>latex.compile</c>,
    /// M3.1). A LaTeX failure is a normal result with <see cref="LatexCompileResult.Compiled"/>
    /// false, a log and parsed errors; only a missing engine, a timeout or invalid parameters are
    /// transport errors. The PDF is returned as base64 so callers can stream it to a temp file.
    /// </summary>
    public LatexCompileResult CompileLatex(string source, string? documentId = null)
    {
        ArgumentNullException.ThrowIfNull(source);

        var parameters = new Dictionary<string, object?>
        {
            ["source"] = source
        };

        if (!string.IsNullOrWhiteSpace(documentId))
        {
            parameters["documentId"] = documentId;
        }

        var result = Invoke("latex.compile", parameters);
        LatexCompileResult? compiled;
        try
        {
            compiled = result.Deserialize<LatexCompileResult>(JsonOptions);
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 latex.compile 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }

        if (compiled is null)
        {
            throw new NativeCoreInvocationException(0, "latex.compile 返回了空结果。", result.GetRawText());
        }

        compiled.Log ??= string.Empty;
        compiled.Errors ??= [];

        if (compiled.Compiled && string.IsNullOrWhiteSpace(compiled.PdfBase64))
        {
            throw new NativeCoreInvocationException(0, "latex.compile 声称编译成功，但没有返回 pdfBase64。", result.GetRawText());
        }

        return compiled;
    }

    // ---------------------------------------------------------------------------------------
    // M2.4 campus registry (core 0.8.0) and M2.5 page schemas (core 0.9.0)
    // ---------------------------------------------------------------------------------------

    /// <summary>
    /// Searches the bundled national campus registry (<c>campus.searchSchools</c>, core 0.8.0).
    /// An empty query returns every school up to <paramref name="limit"/>; ranking is performed by
    /// the core (exact name, prefix, alias, root and VPN host matches).
    /// </summary>
    public CampusSchoolSearchResult SearchCampusSchools(string? query = null, int limit = 30, string? filter = null)
    {
        if (limit < 1)
        {
            throw new ArgumentOutOfRangeException(nameof(limit), "limit must be at least 1");
        }

        var parameters = new Dictionary<string, object?>
        {
            ["query"] = query?.Trim() ?? string.Empty,
            ["limit"] = limit
        };
        if (!string.IsNullOrWhiteSpace(filter))
        {
            parameters["filter"] = filter.Trim();
        }

        return Invoke<CampusSchoolSearchResult>("campus.searchSchools", parameters);
    }

    /// <summary>Reads one registry row with its derived WebVPN templates (<c>campus.school</c>).</summary>
    public CampusSchoolDetail GetCampusSchool(string name)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        return Invoke<CampusSchoolDetail>("campus.school", new Dictionary<string, object?>
        {
            ["name"] = name.Trim()
        });
    }

    /// <summary>
    /// Selects a school and persists the derived WebVPN templates in core settings
    /// (<c>campus.applySchool</c>). The returned selection is the authoritative snapshot.
    /// </summary>
    public CampusSchoolSelection ApplyCampusSchool(string name)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(name);
        var result = Invoke<CampusApplySchoolResult>("campus.applySchool", new Dictionary<string, object?>
        {
            ["name"] = name.Trim()
        });
        return result.School
               ?? throw new NativeCoreInvocationException(0, "campus.applySchool 没有返回学校选择。", null);
    }

    /// <summary>Reads the persisted school selection; null when none has been applied yet.</summary>
    public CampusSchoolSelection? GetSelectedCampusSchool()
    {
        var result = Invoke<CampusSelectedSchoolResult>("campus.selectedSchool");
        return result.School;
    }

    /// <summary>
    /// Asks the core's deterministic heuristic to turn a DOM probe into a page schema
    /// (<c>campus.proposePageSchema</c>, core 0.9.0). The probe must carry its URL.
    /// </summary>
    public CampusPageSchemaProposal ProposeCampusPageSchema(CampusPageProbe probe)
    {
        ArgumentNullException.ThrowIfNull(probe);
        if (string.IsNullOrWhiteSpace(probe.Url))
        {
            throw new ArgumentException("probe.url is required by campus.proposePageSchema", nameof(probe));
        }

        // The bridge does not stamp capturedAt; the core only stores it, so fill it locally.
        if (string.IsNullOrWhiteSpace(probe.CapturedAt))
        {
            probe.CapturedAt = DateTimeOffset.UtcNow.ToString("o");
        }

        return Invoke<CampusPageSchemaProposal>("campus.proposePageSchema", new Dictionary<string, object?>
        {
            ["probe"] = probe
        });
    }

    /// <summary>Lists the campus page schemas stored in core settings (<c>campus.pageSchemas</c>).</summary>
    public IReadOnlyList<CampusPageSchema> GetCampusPageSchemas()
    {
        var result = Invoke<CampusPageSchemaList>("campus.pageSchemas");
        return result.Schemas;
    }

    /// <summary>Upserts a schema by id (<c>campus.savePageSchema</c>); returns the saved list.</summary>
    public CampusPageSchemaSaveResult SaveCampusPageSchema(CampusPageSchema schema)
    {
        ArgumentNullException.ThrowIfNull(schema);
        return Invoke<CampusPageSchemaSaveResult>("campus.savePageSchema", new Dictionary<string, object?>
        {
            ["schema"] = schema
        });
    }

    /// <summary>Deletes one schema by id (<c>campus.deletePageSchema</c>); returns the saved list.</summary>
    public CampusPageSchemaDeleteResult DeleteCampusPageSchema(string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(id);
        return Invoke<CampusPageSchemaDeleteResult>("campus.deletePageSchema", new Dictionary<string, object?>
        {
            ["id"] = id.Trim()
        });
    }

    // ---------------------------------------------------------------------------------------
    // M3.3: PDF annotations and structured citation nodes (core 0.10.0)
    // ---------------------------------------------------------------------------------------

    /// <summary>
    /// Lists the annotations stored for one paper, in page order (<c>papers.annotations</c>, core
    /// 0.10.0). A paper without annotations returns an empty list; callers should treat
    /// <c>unknown_method</c> as "this core predates annotations" instead of a general failure.
    /// </summary>
    public PaperAnnotationListResult GetAnnotations(string projectId, string paperId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(paperId);

        var result = Invoke("papers.annotations", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId
        });

        // Documented shape is {annotations:[…]}; a bare array is tolerated the same way drafts.list
        // is, so an early 0.10 preview still renders instead of failing on the envelope.
        if (result.ValueKind == JsonValueKind.Array)
        {
            return new PaperAnnotationListResult
            {
                Annotations = result.Deserialize<List<PaperAnnotation>>(JsonOptions) ?? []
            };
        }

        try
        {
            return result.Deserialize<PaperAnnotationListResult>(JsonOptions) ?? new PaperAnnotationListResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 papers.annotations 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Upserts one annotation (<c>papers.saveAnnotation</c>, core 0.10.0). An empty
    /// <see cref="PaperAnnotation.Id"/> lets the core generate a UUID; the stored record comes back
    /// with <c>id</c> and timestamps filled in. The core validates geometry/kind itself and answers
    /// <c>invalid_params</c> rather than silently storing a malformed annotation, so this adapter
    /// deliberately does not pre-validate geometry — a client-side "fix" would hide the contract.
    /// </summary>
    public PaperAnnotationSaveResult SaveAnnotation(string projectId, string paperId, PaperAnnotation annotation)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(paperId);
        ArgumentNullException.ThrowIfNull(annotation);

        var result = Invoke("papers.saveAnnotation", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId,
            ["annotation"] = annotation.ToWire()
        });

        try
        {
            return result.Deserialize<PaperAnnotationSaveResult>(JsonOptions) ?? new PaperAnnotationSaveResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 papers.saveAnnotation 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Deletes one annotation by id (<c>papers.deleteAnnotation</c>, core 0.10.0). Deleting an id
    /// that is not there is idempotent: the core answers <c>deleted:false</c> with the unchanged
    /// list instead of an error, so the caller can just refresh.
    /// </summary>
    public PaperAnnotationDeleteResult DeleteAnnotation(string projectId, string paperId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(paperId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);

        var result = Invoke("papers.deleteAnnotation", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId,
            ["id"] = id.Trim()
        });

        try
        {
            return result.Deserialize<PaperAnnotationDeleteResult>(JsonOptions) ?? new PaperAnnotationDeleteResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 papers.deleteAnnotation 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Flattens the paper's annotations into a copy and returns its absolute path
    /// (<c>papers.annotatedPdf</c>, core 0.10.0; <paramref name="pages"/> and
    /// <paramref name="includeNotes"/> arrived with 0.11.0). The stored original is never modified;
    /// the copy lives under <c>&lt;project&gt;/exports/&lt;paperId&gt;-annotated.pdf</c>.
    /// </summary>
    /// <param name="pages">
    /// Optional 1-based page subset, in output order. Annotations on excluded pages are ignored and
    /// the copy keeps only those pages. <c>null</c> or empty means the whole document.
    /// </param>
    /// <param name="includeNotes">
    /// <c>true</c> (core default) draws the note markers; <c>false</c> renders geometry only.
    /// </param>
    public AnnotatedPdfResult GetAnnotatedPdf(
        string projectId,
        string paperId,
        IReadOnlyList<int>? pages = null,
        bool? includeNotes = null)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(paperId);

        var parameters = new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["paperId"] = paperId
        };

        if (pages is { Count: > 0 })
        {
            parameters["pages"] = pages.ToArray();
        }

        if (includeNotes is { } notes)
        {
            parameters["includeNotes"] = notes;
        }

        var result = Invoke("papers.annotatedPdf", parameters);

        try
        {
            return result.Deserialize<AnnotatedPdfResult>(JsonOptions) ?? new AnnotatedPdfResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 papers.annotatedPdf 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Lists the structured citation nodes of one draft (<c>drafts.citations</c>, core 0.10.0).
    /// These are siblings of the inline <c>[P#]</c> markers: the marker stays in the prose, the node
    /// carries the paper, locator and surrounding wording.
    /// </summary>
    public CitationListResult GetCitations(string projectId, string draftId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);

        var result = Invoke("drafts.citations", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId
        });

        if (result.ValueKind == JsonValueKind.Array)
        {
            return new CitationListResult
            {
                Citations = result.Deserialize<List<CitationNode>>(JsonOptions) ?? []
            };
        }

        try
        {
            return result.Deserialize<CitationListResult>(JsonOptions) ?? new CitationListResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.citations 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Saves one structured citation node (<c>drafts.saveCitation</c>, core 0.10.0). The marker is
    /// normally omitted: the core derives <c>[P&lt;n&gt;]</c> from the paper's 1-based position in
    /// <c>papers.list</c> and returns it, so the client inserts exactly what was stored. An unknown
    /// <paramref name="citation"/>.PaperId answers <c>not_found</c>.
    /// </summary>
    public CitationSaveResult SaveCitation(string projectId, string draftId, CitationSaveRequest citation)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentNullException.ThrowIfNull(citation);

        var result = Invoke("drafts.saveCitation", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["citation"] = citation.ToWire()
        });

        try
        {
            return result.Deserialize<CitationSaveResult>(JsonOptions) ?? new CitationSaveResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.saveCitation 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Deletes one citation node by id (<c>drafts.deleteCitation</c>, core 0.10.0). Like annotation
    /// deletion this is idempotent: an unknown id answers <c>deleted:false</c>. Removing a node does
    /// not rewrite the prose; the inline marker stays where the author put it.
    /// </summary>
    public CitationDeleteResult DeleteCitation(string projectId, string draftId, string id)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentException.ThrowIfNullOrWhiteSpace(id);

        var result = Invoke("drafts.deleteCitation", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["id"] = id.Trim()
        });

        try
        {
            return result.Deserialize<CitationDeleteResult>(JsonOptions) ?? new CitationDeleteResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.deleteCitation 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Renders the draft's citation ledger as a bibliography (<c>drafts.bibliography</c>, core
    /// 0.11.0). Returns the per-entry data plus the complete LaTeX <c>thebibliography</c> block and a
    /// numbered plain-text variant. A core that predates 0.11.0 answers <c>unknown_method</c>;
    /// <see cref="IsOlderCore"/> tells callers how to phrase that.
    /// </summary>
    public BibliographyResult GetBibliography(string projectId, string draftId)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);

        var result = Invoke("drafts.bibliography", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId
        });

        try
        {
            return result.Deserialize<BibliographyResult>(JsonOptions) ?? new BibliographyResult();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.bibliography 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Rewrites the <c>[P&lt;n&gt;]</c> markers of <paramref name="text"/> into contiguous numbers
    /// (<c>drafts.renumberCitations</c>, core 0.11.0). The core renders, it does not save: applying
    /// <see cref="RenumberResult.Text"/> through <c>drafts.save</c> is the caller's decision after
    /// the user confirms. Markers with no ledger node come back in
    /// <see cref="RenumberResult.Orphans"/> and are left untouched in the text.
    /// </summary>
    public RenumberResult RenumberCitations(string projectId, string draftId, string text)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(projectId);
        ArgumentException.ThrowIfNullOrWhiteSpace(draftId);
        ArgumentNullException.ThrowIfNull(text);

        var result = Invoke("drafts.renumberCitations", new Dictionary<string, object?>
        {
            ["projectId"] = projectId,
            ["draftId"] = draftId,
            ["text"] = text
        });

        try
        {
            return result.Deserialize<RenumberResult>(JsonOptions) ?? new RenumberResult { Text = text };
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 drafts.renumberCitations 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Reads the persisted AI settings (<c>ai.settings</c>, core 0.12.0). The core answers a complete
    /// object with contract defaults even when nothing was saved. The API key is deliberately absent:
    /// WinUI keeps it DPAPI-protected in <c>ai-key.bin</c>, the core never sees it.
    /// </summary>
    public AiSettings GetAiSettings()
    {
        var result = Invoke("ai.settings");
        try
        {
            return result.Deserialize<AiSettingsResult>(JsonOptions)?.Settings ?? AiSettings.CreateDefault();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 ai.settings 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Persists the non-secret AI settings (<c>ai.saveSettings</c>, core 0.12.0). The core validates
    /// and clamps (<c>invalid_params</c> names the offending field) and preserves unrelated keys in
    /// <c>settings.json</c> → <c>ai</c>. Returns the stored shape, not the request echo.
    /// </summary>
    public AiSettings SaveAiSettings(AiSettings settings)
    {
        ArgumentNullException.ThrowIfNull(settings);

        var result = Invoke("ai.saveSettings", new Dictionary<string, object?>
        {
            ["settings"] = new Dictionary<string, object?>
            {
                ["provider"] = settings.Provider,
                ["baseUrl"] = settings.BaseUrl,
                ["model"] = settings.Model,
                ["temperature"] = settings.Temperature,
                ["maxTokens"] = settings.MaxTokens,
                ["enabled"] = settings.Enabled
            }
        });

        try
        {
            return result.Deserialize<AiSettingsResult>(JsonOptions)?.Settings ?? AiSettings.CreateDefault();
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"无法解析 ai.saveSettings 的返回结果：{ex.Message}", result.GetRawText(), ex);
        }
    }

    /// <summary>
    /// Non-blocking wrapper for UI callers. The native envelope call is synchronous by design, so
    /// this only moves it onto the thread pool; use <see cref="GetAiSettings"/> inside a probe.
    /// </summary>
    public Task<AiSettings> AiSettingsAsync(CancellationToken cancellationToken = default) =>
        Task.Run(GetAiSettings, cancellationToken);

    /// <summary>Non-blocking wrapper around <see cref="SaveAiSettings"/> for UI callers.</summary>
    public Task<AiSettings> AiSaveSettingsAsync(AiSettings settings, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(settings);
        return Task.Run(() => SaveAiSettings(settings), cancellationToken);
    }

    /// <summary>
    /// True when the loaded core predates the contract a call needed: it answered
    /// <c>unknown_method</c> (or one of its historical spellings) instead of a real result. Clients
    /// turn this into a "内核版本较旧" hint rather than an error dialog.
    /// </summary>
    public static bool IsOlderCore(NativeCoreException exception)
    {
        ArgumentNullException.ThrowIfNull(exception);
        return exception.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented";
    }

    /// <summary>Raw <c>sciark_core_version()</c> string, bypassing the JSON envelope.</summary>
    public static string? ReadNativeVersionString()
    {
        try
        {
            var ptr = NativeMethods.sciark_core_version();
            return ptr == IntPtr.Zero ? null : Marshal.PtrToStringUTF8(ptr);
        }
        catch (DllNotFoundException)
        {
            return null;
        }
        catch (EntryPointNotFoundException)
        {
            return null;
        }
    }

    // ---------------------------------------------------------------------------------------
    // Transport
    // ---------------------------------------------------------------------------------------

    private string InvokeTransport(string payload, string method)
    {
        lock (_invokeGate)
        {
            IntPtr response = IntPtr.Zero;
            int status;
            try
            {
                status = NativeMethods.sciark_core_invoke(payload, out response);
            }
            catch (Exception ex) when (IsLibraryLoadFailure(ex))
            {
                ResetLibraryCache();
                throw new NativeCoreUnavailableException(
                    $"无法加载 {LibraryFileName}（{ex.GetType().Name}）。请确认 DLL 与应用同目录、架构为 x64，且为可加载的 cdylib。",
                    _searchPaths,
                    ex);
            }

            string? json = null;
            try
            {
                if (response != IntPtr.Zero)
                {
                    // Copy before freeing: the string is owned by the core.
                    json = Marshal.PtrToStringUTF8(response);
                }
            }
            finally
            {
                if (response != IntPtr.Zero)
                {
                    NativeMethods.sciark_core_free(response);
                }
            }

            if (status != 0)
            {
                throw new NativeCoreInvocationException(
                    status,
                    $"原生核心拒绝了请求（返回码 {status}）：{Truncate(json, 400) ?? "无响应体"}。",
                    json);
            }

            if (string.IsNullOrWhiteSpace(json))
            {
                throw new NativeCoreInvocationException(status, $"核心方法 {method} 没有返回响应体。", json);
            }

            return json!;
        }
    }

    private static JsonElement ReadEnvelope(string responseJson, string method)
    {
        JsonDocument document;
        try
        {
            document = JsonDocument.Parse(responseJson);
        }
        catch (JsonException ex)
        {
            throw new NativeCoreInvocationException(0, $"核心响应不是合法 JSON：{ex.Message}", responseJson, ex);
        }

        using (document)
        {
            var root = document.RootElement;
            if (root.ValueKind != JsonValueKind.Object)
            {
                throw new NativeCoreInvocationException(0, "核心响应不是 JSON 对象。", responseJson);
            }

            var ok = root.TryGetProperty("ok", out var okElement)
                     && (okElement.ValueKind == JsonValueKind.True || okElement.ValueKind == JsonValueKind.False);

            if (!ok)
            {
                throw new NativeCoreInvocationException(0, "核心响应缺少布尔字段 ok。", responseJson);
            }

            if (!okElement.GetBoolean())
            {
                var code = "unknown";
                var message = "核心未提供错误说明。";
                JsonElement? errorData = null;
                if (root.TryGetProperty("error", out var error) && error.ValueKind == JsonValueKind.Object)
                {
                    if (error.TryGetProperty("code", out var codeElement) && codeElement.ValueKind == JsonValueKind.String)
                    {
                        code = codeElement.GetString() ?? code;
                    }

                    if (error.TryGetProperty("message", out var messageElement) && messageElement.ValueKind == JsonValueKind.String)
                    {
                        message = messageElement.GetString() ?? message;
                    }

                    // M2 storage errors carry dataDir/dbPath/storage/projects in error.data.
                    if (error.TryGetProperty("data", out var dataElement))
                    {
                        errorData = dataElement.Clone();
                    }
                }

                throw new NativeCoreException(code, message, method, errorData);
            }

            if (!root.TryGetProperty("result", out var result))
            {
                throw new NativeCoreInvocationException(0, "核心响应缺少 result 字段。", responseJson);
            }

            return result.Clone();
        }
    }

    // ---------------------------------------------------------------------------------------
    // Library resolution
    // ---------------------------------------------------------------------------------------

    private static IntPtr ResolveLibrary(string libraryName, System.Reflection.Assembly assembly, DllImportSearchPath? searchPath)
    {
        if (!string.Equals(libraryName, LibraryName, StringComparison.Ordinal))
        {
            return IntPtr.Zero;
        }

        lock (ResolverGate)
        {
            if (_libraryHandle != IntPtr.Zero)
            {
                return _libraryHandle;
            }

            var explicitPath = NullIfBlank(Environment.GetEnvironmentVariable(LibraryPathEnvironmentVariable));
            foreach (var candidate in EnumerateCandidates(explicitPath))
            {
                if (!File.Exists(candidate))
                {
                    continue;
                }

                if (NativeLibrary.TryLoad(candidate, out var handle))
                {
                    _libraryHandle = handle;
                    _loadedLibraryPath = candidate;
                    return handle;
                }
            }

            return IntPtr.Zero;
        }
    }

    private static IEnumerable<string> EnumerateCandidates(string? explicitPath)
    {
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        if (!string.IsNullOrWhiteSpace(explicitPath))
        {
            var full = SafeFullPath(explicitPath);
            if (full is not null && seen.Add(full))
            {
                yield return full;
            }
        }

        var environmentOverride = NullIfBlank(Environment.GetEnvironmentVariable(LibraryPathEnvironmentVariable));
        if (environmentOverride is not null)
        {
            var full = SafeFullPath(environmentOverride);
            if (full is not null && seen.Add(full))
            {
                yield return full;
            }
        }

        var baseDirectory = SafeFullPath(AppContext.BaseDirectory);
        if (baseDirectory is not null)
        {
            foreach (var candidate in new[]
                     {
                         Path.Combine(baseDirectory, LibraryFileName),
                         Path.Combine(baseDirectory, "runtimes", "win-x64", "native", LibraryFileName),
                         Path.Combine(baseDirectory, "native", LibraryFileName)
                     })
            {
                if (seen.Add(candidate))
                {
                    yield return candidate;
                }
            }
        }

        foreach (var candidate in EnumerateRepositoryCandidates(baseDirectory))
        {
            if (seen.Add(candidate))
            {
                yield return candidate;
            }
        }

        var currentDirectory = SafeFullPath(Directory.GetCurrentDirectory());
        if (currentDirectory is not null)
        {
            var candidate = Path.Combine(currentDirectory, LibraryFileName);
            if (seen.Add(candidate))
            {
                yield return candidate;
            }
        }
    }

    /// <summary>
    /// Developer convenience: when launched from <c>bin/…</c> inside the repository, also look at
    /// <c>core/target/release</c>, <c>core/target/debug</c> and <c>platforms/shared/windows</c>.
    /// </summary>
    private static IEnumerable<string> EnumerateRepositoryCandidates(string? startDirectory)
    {
        var directory = startDirectory is null ? null : new DirectoryInfo(startDirectory);
        for (var depth = 0; directory is not null && depth < 10; depth++, directory = directory.Parent)
        {
            foreach (var relative in new[]
                     {
                         Path.Combine("core", "target", "release", LibraryFileName),
                         Path.Combine("core", "target", "debug", LibraryFileName),
                         Path.Combine("platforms", "shared", "windows", LibraryFileName)
                     })
            {
                var candidate = SafeFullPath(Path.Combine(directory.FullName, relative));
                if (candidate is not null && File.Exists(candidate))
                {
                    yield return candidate;
                }
            }
        }
    }

    private static bool IsLibraryLoadFailure(Exception exception) =>
        exception is DllNotFoundException or EntryPointNotFoundException or BadImageFormatException;

    private static void ResetLibraryCache()
    {
        lock (ResolverGate)
        {
            if (_libraryHandle != IntPtr.Zero)
            {
                NativeLibrary.Free(_libraryHandle);
                _libraryHandle = IntPtr.Zero;
            }

            _loadedLibraryPath = null;
        }
    }

    private static string? SafeFullPath(string? path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            return null;
        }

        try
        {
            return Path.GetFullPath(path);
        }
        catch (Exception)
        {
            return null;
        }
    }

    private static string? NullIfBlank(string? value) => string.IsNullOrWhiteSpace(value) ? null : value.Trim();

    private static string? Truncate(string? value, int max) =>
        value is null ? null : value.Length <= max ? value : value[..max] + "…";

    private static class NativeMethods
    {
        [DllImport(LibraryName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern int sciark_core_invoke(
            [MarshalAs(UnmanagedType.LPUTF8Str)] string requestUtf8,
            out IntPtr responseUtf8);

        [DllImport(LibraryName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern void sciark_core_free(IntPtr responseUtf8);

        [DllImport(LibraryName, CallingConvention = CallingConvention.Cdecl, ExactSpelling = true)]
        internal static extern IntPtr sciark_core_version();
    }
}
