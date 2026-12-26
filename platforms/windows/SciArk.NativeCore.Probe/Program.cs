using System.Globalization;
using System.IO.Compression;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using SciArk.NativeCore;

// Headless verification for the NativeCore wrapper. Runs without WinUI so CI (or a developer
// without Windows App SDK build tooling) can still validate the JSON envelope and the
// missing-library degradation path against the real sciark_core.dll when it is present.

var failures = 0;
var checks = 0;

void Check(string name, bool condition, string? detail = null)
{
    checks++;
    if (condition)
    {
        Console.WriteLine($"  PASS  {name}");
        return;
    }

    failures++;
    Console.WriteLine($"  FAIL  {name}{(detail is null ? string.Empty : $" — {detail}")}");
}

static bool Throws<TException>(Action action)
    where TException : Exception
{
    try
    {
        action();
        return false;
    }
    catch (TException)
    {
        return true;
    }
    catch
    {
        return false;
    }
}

// Returns the core error code of a failing lan.* call, or null when the call succeeded.
static string? LanErrorCode(Action action)
{
    try
    {
        action();
        return null;
    }
    catch (NativeCoreException ex)
    {
        return ex.Code;
    }
    catch (Exception)
    {
        return "exception";
    }
}

// Returns the NativeCoreException of a failing call, or null when the call succeeded.
static NativeCoreException? LanError(Action action)
{
    try
    {
        action();
        return null;
    }
    catch (NativeCoreException ex)
    {
        return ex;
    }
    catch (Exception)
    {
        return null;
    }
}

// Returns the core error code of a failing call, or null when it succeeded.
static string? TryCoreError(Action action)
{
    try
    {
        action();
        return null;
    }
    catch (NativeCoreException ex)
    {
        return ex.Code;
    }
    catch (Exception)
    {
        return "exception";
    }
}

// Finds an executable on PATH (used for the fake CLI scripts' node.exe interpreter).
static string? FindOnPath(string fileName)
{
    var path = Environment.GetEnvironmentVariable("PATH") ?? string.Empty;
    foreach (var directory in path.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries))
    {
        try
        {
            var candidate = Path.Combine(directory.Trim().Trim('"'), fileName);
            if (File.Exists(candidate)) return candidate;
        }
        catch (Exception)
        {
        }
    }

    return null;
}

// Returns the core error message of a failing lan.* call, or null when the call succeeded.
static string? LanErrorMessage(Action action)
{
    try
    {
        action();
        return null;
    }
    catch (NativeCoreException ex)
    {
        return ex.Message;
    }
    catch (Exception ex)
    {
        return ex.Message;
    }
}

// Minimal one-page PDF used for the M2.2 import round-trip. It carries a correct xref table so the
// core (and WebView2 in the app) can open it, without checking in a binary fixture.
static byte[] BuildMinimalPdf(string text)
{
    var objects = new List<string>
    {
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        null!
    };

    var stream = $"BT /F1 14 Tf 20 120 Td ({text}) Tj ET";
    objects[4] = $"<< /Length {stream.Length} >>\nstream\n{stream}\nendstream";

    var builder = new StringBuilder("%PDF-1.4\n");
    var offsets = new List<int>();
    for (var i = 0; i < objects.Count; i++)
    {
        offsets.Add(builder.Length);
        builder.Append(i + 1).Append(" 0 obj\n").Append(objects[i]).Append("\nendobj\n");
    }

    var xref = builder.Length;
    builder.Append("xref\n0 ").Append(objects.Count + 1).Append("\n0000000000 65535 f \n");
    foreach (var offset in offsets)
    {
        builder.Append(offset.ToString("D10")).Append(" 00000 n \n");
    }

    builder.Append("trailer\n<< /Size ").Append(objects.Count + 1).Append(" /Root 1 0 R >>\nstartxref\n")
        .Append(xref).Append("\n%%EOF\n");
    return Encoding.ASCII.GetBytes(builder.ToString());
}

// Minimal multi-page PDF used by the M3.4 page-subset export checks, where the copy has to keep a
// chosen subset (and reorder it) instead of the whole document.
static byte[] BuildMultiPagePdf(int pageCount, string text)
{
    var objects = new List<string> { "<< /Type /Catalog /Pages 2 0 R >>" };
    var kids = new StringBuilder();
    for (var page = 1; page <= pageCount; page++)
    {
        kids.Append(3 + (page - 1) * 2).Append(" 0 R ");
    }

    objects.Add($"<< /Type /Pages /Kids [{kids.ToString().TrimEnd()}] /Count {pageCount} >>");
    var stream = $"BT /F1 14 Tf 20 120 Td ({text} page) Tj ET";
    var fontObject = 3 + pageCount * 2;
    for (var page = 1; page <= pageCount; page++)
    {
        var contentObject = 4 + (page - 1) * 2;
        objects.Add($"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 {fontObject} 0 R >> >> /Contents {contentObject} 0 R >>");
        objects.Add($"<< /Length {stream.Length} >>\nstream\n{stream}\nendstream");
    }

    objects.Add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");

    var builder = new StringBuilder("%PDF-1.4\n");
    var offsets = new List<int>();
    for (var i = 0; i < objects.Count; i++)
    {
        offsets.Add(builder.Length);
        builder.Append(i + 1).Append(" 0 obj\n").Append(objects[i]).Append("\nendobj\n");
    }

    var xref = builder.Length;
    builder.Append("xref\n0 ").Append(objects.Count + 1).Append("\n0000000000 65535 f \n");
    foreach (var offset in offsets)
    {
        builder.Append(offset.ToString("D10")).Append(" 00000 n \n");
    }

    builder.Append("trailer\n<< /Size ").Append(objects.Count + 1).Append(" /Root 1 0 R >>\nstartxref\n")
        .Append(xref).Append("\n%%EOF\n");
    return Encoding.ASCII.GetBytes(builder.ToString());
}

Console.WriteLine("SciArk NativeCore probe");
Console.WriteLine("=======================");
Console.WriteLine();

// ---------------------------------------------------------------------------------------------
// 1. Library discovery + graceful degradation
// ---------------------------------------------------------------------------------------------
var explicitPath = Environment.GetEnvironmentVariable("SCIARK_CORE_DLL");
var client = new NativeCoreClient(explicitPath);
var requestedDataDir = Environment.GetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable);
var status = client.Probe();

Console.WriteLine($"Probe state : {status.State}");
Console.WriteLine($"Summary     : {status.ShortLabel}");
Console.WriteLine($"Library     : {status.LibraryPath ?? "(not loaded)"}");
Console.WriteLine("Search paths:");
foreach (var path in status.SearchPaths)
{
    Console.WriteLine($"  - {path} ({(File.Exists(path) ? "exists" : "missing")})");
}

Console.WriteLine();
Console.WriteLine("Envelope / degradation");

if (status.IsReady)
{
    Check("core.version reports contract 1", status.Version?.Contract == 1, $"contract={status.Version?.Contract}");
    Check("core.version reports a SemVer string", !string.IsNullOrWhiteSpace(status.Version?.Version), status.Version?.Version);

    var nativeVersion = NativeCoreClient.ReadNativeVersionString();
    Check("sciark_core_version() returns a string", !string.IsNullOrWhiteSpace(nativeVersion), nativeVersion);

    BootstrapResult? bootstrap = null;
    try
    {
        bootstrap = client.Bootstrap();
    }
    catch (NativeCoreException ex) when (ex.IsStorageError)
    {
        Check("storage_error is reported as a JSON error, not a crash", true);
        Console.WriteLine($"  NOTE  default data directory is not writable ({ex.Message}); retrying with the probe scratch directory.");

        var scratchDataDir = Path.Combine(AppContext.BaseDirectory, "probe-data");
        Directory.CreateDirectory(scratchDataDir);
        DataDirectoryPreference.Apply(scratchDataDir);
        bootstrap = client.Bootstrap();
        Check("bootstrap succeeds after choosing a writable directory", bootstrap.Projects is not null);
    }

    if (bootstrap is not null)
    {
        Check("app.bootstrap returns projects array", bootstrap.Projects is not null);
        Check("app.bootstrap returns settings", bootstrap.Settings is not null);
        Check("app.bootstrap returns a dataDir", !string.IsNullOrWhiteSpace(bootstrap.DataDir), bootstrap.DataDir);

        var bootstrapProjects = bootstrap.Projects ?? [];
        var projects = client.ListProjects();
        Check("projects.list matches bootstrap count", projects.Count == bootstrapProjects.Count,
            $"{projects.Count} vs {bootstrapProjects.Count}");

        var settings = client.GetSettings();
        Check("settings.get returns a theme", !string.IsNullOrWhiteSpace(settings.Theme), settings.Theme);
    }

    try
    {
        client.Invoke("projects.thisMethodDoesNotExist");
        Check("unknown method raises a JSON error", false, "no exception");
    }
    catch (NativeCoreException ex)
    {
        Check("unknown method raises a JSON error", !string.IsNullOrWhiteSpace(ex.Code), $"code={ex.Code}");
    }

    try
    {
        client.Invoke("projects.open", new Dictionary<string, object?> { ["id"] = "00000000-0000-0000-0000-000000000000" });
        Check("opening a missing project raises not_found style error", false, "no exception");
    }
    catch (NativeCoreException ex)
    {
        Check("opening a missing project raises a JSON error", !string.IsNullOrWhiteSpace(ex.Code), $"code={ex.Code}");
    }
}
else
{
    Check("missing library is reported, not thrown", status.State == NativeCoreState.MissingLibrary);
    Check("missing library message is actionable",
        status.Message is not null && status.Message.Contains("sciark_core.dll", StringComparison.Ordinal),
        status.Message);
    Check("probe lists search paths", status.SearchPaths.Count > 0, $"{status.SearchPaths.Count} paths");

    var direct = new NativeCoreClient(Path.Combine(Path.GetTempPath(), "sciark-core-does-not-exist", "sciark_core.dll"));
    var directStatus = direct.Probe();
    Check("explicit bogus path degrades to MissingLibrary", directStatus.State == NativeCoreState.MissingLibrary, directStatus.State.ToString());
}

// ---------------------------------------------------------------------------------------------
// 2. .sciarkproj descriptor reading (no core required)
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("Project file descriptor");

// Keep scratch files inside the build output: some locked-down shells deny directory creation
// outside the workspace even though %TEMP% is readable.
var tempDir = Path.Combine(AppContext.BaseDirectory, "probe-scratch", Guid.NewGuid().ToString("N"));
Directory.CreateDirectory(tempDir);
try
{
    var descriptorPath = Path.Combine(tempDir, "demo.sciarkproj");
    var descriptorJson = JsonSerializer.Serialize(new
    {
        format = "sciark-project",
        version = 1,
        savedAt = "2026-01-01T00:00:00.000Z",
        project = new
        {
            id = "6f1c2c2a-0000-4000-8000-000000000001",
            title = "示例课题",
            field = "城市社会学",
            question = "社区更新如何影响邻里信任？",
            summary = "",
            stage = "literature",
            researchType = "empirical"
        }
    });
    File.WriteAllText(descriptorPath, descriptorJson);

    var descriptor = ProjectFileReader.Read(descriptorPath);
    Check("valid descriptor id is parsed", descriptor.Project.Id == "6f1c2c2a-0000-4000-8000-000000000001", descriptor.Project.Id);
    Check("valid descriptor title is parsed", descriptor.Project.Title == "示例课题", descriptor.Project.Title);

    var badPath = Path.Combine(tempDir, "bad.sciarkproj");
    File.WriteAllText(badPath, """{"format":"something-else","version":1}""");
    try
    {
        ProjectFileReader.Read(badPath);
        Check("wrong format is rejected", false, "no exception");
    }
    catch (ProjectFileException ex)
    {
        Check("wrong format is rejected", ex.Message.Contains("sciark-project", StringComparison.Ordinal), ex.Message);
    }
}
finally
{
    try
    {
        Directory.Delete(tempDir, recursive: true);
    }
    catch (IOException)
    {
        // best effort
    }
}

// ---------------------------------------------------------------------------------------------
// 3. M2 contracts + data-directory preference (no core required)
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("M2 contracts");

var storagePayload = JsonSerializer.SerializeToElement(new
{
    dataDir = @"C:\SciArk\data",
    dbPath = @"C:\SciArk\data\sciark.db",
    storage = new { kind = "permission_denied", writable = false, dbExists = true },
    projects = new[]
    {
        new
        {
            id = "11111111-1111-4111-8111-111111111111",
            title = "存储回退示例",
            field = "环境科学",
            question = "数据库不可读时还能看到什么？",
            summary = "",
            researchType = "empirical",
            stage = "question",
            filePath = (string?)null,
            updatedAt = "2026-01-01T00:00:00.000Z"
        }
    }
});

var storageInfo = StorageErrorInfo.TryParse(storagePayload, "readonly database");
Check("storage_error error.data parses dataDir/dbPath",
    storageInfo is { DataDir: @"C:\SciArk\data", DbPath: @"C:\SciArk\data\sciark.db" },
    storageInfo?.DataDir);
Check("storage_error storage detail parses",
    storageInfo?.Storage.Kind == "permission_denied" && storageInfo.Storage.Writable == false && storageInfo.Storage.DbExists == true,
    $"{storageInfo?.Storage.Kind}/{storageInfo?.Storage.Writable}/{storageInfo?.Storage.DbExists}");
Check("storage_error recent projects parse", storageInfo?.Projects.Count == 1 && storageInfo.Projects[0].Title == "存储回退示例",
    $"{storageInfo?.Projects.Count} projects");
Check("storage_error without structured data is tolerated", StorageErrorInfo.TryParse(null, null) is null);
Check("non-object error.data is tolerated",
    StorageErrorInfo.TryParse(JsonSerializer.SerializeToElement(new[] { "not", "an", "object" }), null) is null);

var minimalPaper = JsonSerializer.Deserialize<PaperSummary>("""{"id":"p1","title":"仅标题"}""");
Check("PaperSummary tolerates omitted optional fields",
    minimalPaper is { CitationCount: 0, Year: null, AddedAt: "", Source: "" }
        && minimalPaper.Tags.Count == 0
        && minimalPaper.Authors.Count == 0,
    $"citationCount={minimalPaper?.CitationCount} tags={minimalPaper?.Tags.Count} addedAt='{minimalPaper?.AddedAt}'");

var minimalList = JsonSerializer.Deserialize<PaperListResult>("""{"total":0,"papers":[]}""");
Check("PaperListResult parses an empty page", minimalList is { Total: 0 } && minimalList.Papers.Count == 0);

Console.WriteLine();
Console.WriteLine("Project workspace directory contracts");

var workspaceJson = JsonSerializer.Deserialize<ProjectSummary>(
    """{"id":"p-ws","title":"Workspace","workspaceDir":"C:\\work\\demo","filePath":"C:\\work\\demo","updatedAt":"2026-01-01T00:00:00.000Z"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ProjectSummary parses workspaceDir from projects.* responses",
    workspaceJson is { WorkspaceDir: @"C:\work\demo", FilePath: @"C:\work\demo" },
    $"workspaceDir='{workspaceJson?.WorkspaceDir}' filePath='{workspaceJson?.FilePath}'");

var legacyProjectJson = JsonSerializer.Deserialize<ProjectSummary>(
    """{"id":"p-old","title":"Legacy","updatedAt":"2026-01-01T00:00:00.000Z"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ProjectSummary tolerates cores that omit workspaceDir",
    legacyProjectJson is { WorkspaceDir: null, FilePath: null },
    $"workspaceDir='{legacyProjectJson?.WorkspaceDir ?? "(null)"}'");

var updateWireWithoutDir = new ProjectUpdate { Title = "Only title" }.ToWire("p-ws");
Check("ProjectUpdate omits workspaceDir when unset",
    !updateWireWithoutDir.ContainsKey("workspaceDir") && (string?)updateWireWithoutDir["title"] == "Only title",
    string.Join(",", updateWireWithoutDir.Keys));

var updateWireWithDir = new ProjectUpdate { WorkspaceDir = @"C:\work\moved" }.ToWire("p-ws");
Check("ProjectUpdate sends workspaceDir when supplied",
    (string?)updateWireWithDir["workspaceDir"] == @"C:\work\moved"
        && !updateWireWithDir.ContainsKey("title")
        && !updateWireWithDir.ContainsKey("question"),
    string.Join(",", updateWireWithDir.Keys));

var updateWireClearingDir = new ProjectUpdate { WorkspaceDir = string.Empty }.ToWire("p-ws");
Check("ProjectUpdate sends an empty workspaceDir to clear back to the default",
    updateWireClearingDir.TryGetValue("workspaceDir", out var clearingValue) && (string?)clearingValue == string.Empty,
    "workspaceDir key missing or not empty");

var updateWireDefault = new ProjectUpdate();
Check("ProjectUpdate.ToWire rejects a blank project id",
    Throws<ArgumentException>(() => updateWireDefault.ToWire("  ")));

if (status.IsReady)
{
    var workspaceProbeRoot = Path.Combine(AppContext.BaseDirectory, "probe-workspace", Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(workspaceProbeRoot);
    var workspaceFolder = Path.Combine(workspaceProbeRoot, "my-folder");
    try
    {
        // Opt-in live round-trip: creates a disposable project and folders, so it only runs with
        // a scratch data directory (SCIARK_PROBE_LIBRARY=1 + SCIARK_DATA_DIR).
        var workspaceSupported = false;
        if (Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
        {
            var created = client.CreateProject(new CreateProjectRequest
            {
                Title = $"Probe Workspace {Guid.NewGuid():N}",
                Field = "Probe",
                Question = "workspaceDir round-trip",
                Summary = "Disposable project created by SciArk.NativeCore.Probe.",
                WorkspaceDir = workspaceFolder
            });
            workspaceSupported = created.WorkspaceDir is not null;
            if (!workspaceSupported)
            {
                Check("projects.create ignores workspaceDir on older cores", !Directory.Exists(workspaceFolder));
                Console.WriteLine("  NOTE  deploy core 0.24.0 (workspaceDir) to verify the project folder round-trip.");
            }
            else
            {
                Check("projects.create uses an explicit workspaceDir and creates the folder",
                    created.WorkspaceDir == workspaceFolder && Directory.Exists(workspaceFolder),
                    $"workspaceDir='{created.WorkspaceDir}' exists={Directory.Exists(workspaceFolder)}");

                var opened = client.OpenProject(created.Id);
                Check("projects.open reports the recorded workspaceDir",
                    opened.WorkspaceDir == workspaceFolder, $"workspaceDir='{opened.WorkspaceDir}'");

                var listed = client.ListProjects();
                Check("projects.list reports workspaceDir for every project",
                    listed.Count > 0 && listed.All(project => !string.IsNullOrWhiteSpace(project.WorkspaceDir))
                        && listed.Any(project => project.Id == created.Id && project.WorkspaceDir == workspaceFolder),
                    $"projects={listed.Count} withDir={listed.Count(project => !string.IsNullOrWhiteSpace(project.WorkspaceDir))}");

                var movedFolder = Path.Combine(workspaceProbeRoot, "moved");
                var moved = client.UpdateProject(created.Id, new ProjectUpdate { WorkspaceDir = movedFolder });
                Check("projects.update moves workspaceDir without moving old files",
                    moved.WorkspaceDir == movedFolder && Directory.Exists(movedFolder) && Directory.Exists(workspaceFolder),
                    $"workspaceDir='{moved.WorkspaceDir}' movedExists={Directory.Exists(movedFolder)} oldExists={Directory.Exists(workspaceFolder)}");

                var untouched = client.UpdateProject(created.Id, new ProjectUpdate { Summary = "kept folder" });
                Check("projects.update without workspaceDir leaves the folder unchanged",
                    untouched.WorkspaceDir == movedFolder && untouched.Summary == "kept folder",
                    $"workspaceDir='{untouched.WorkspaceDir}' summary='{untouched.Summary}'");

                try
                {
                    client.UpdateProject(created.Id, new ProjectUpdate { WorkspaceDir = "relative/folder" });
                    Check("projects.update rejects a relative workspaceDir", false, "expected invalid_params");
                }
                catch (NativeCoreException ex)
                {
                    Check("projects.update rejects a relative workspaceDir with invalid_params",
                        ex.Code == "invalid_params", $"code={ex.Code} message={ex.Message}");
                }

                var cleared = client.UpdateProject(created.Id, new ProjectUpdate { WorkspaceDir = string.Empty });
                var probeDataDir = client.Bootstrap().DataDir;
                var expectedDefault = string.IsNullOrWhiteSpace(probeDataDir)
                    ? string.Empty
                    : Path.Combine(probeDataDir, "projects", created.Id);
                Check("projects.update with an empty workspaceDir clears back to the default folder",
                    !string.IsNullOrWhiteSpace(cleared.WorkspaceDir)
                        && string.IsNullOrEmpty(cleared.FilePath)
                        && (expectedDefault.Length == 0
                            || Path.GetFullPath(cleared.WorkspaceDir!).Equals(Path.GetFullPath(expectedDefault), StringComparison.OrdinalIgnoreCase)),
                    $"workspaceDir='{cleared.WorkspaceDir}' filePath='{cleared.FilePath}' expected='{expectedDefault}'");

                // Invalid relative folder is rejected before any row is written.
                try
                {
                    client.CreateProject(new CreateProjectRequest
                    {
                        Title = $"Probe Relative Folder {Guid.NewGuid():N}",
                        Field = "Probe",
                        Question = "relative folder rejected",
                        Summary = string.Empty,
                        WorkspaceDir = "relative/folder"
                    });
                    Check("projects.create rejects a relative workspaceDir", false, "expected invalid_params");
                }
                catch (NativeCoreException ex)
                {
                    Check("projects.create rejects a relative workspaceDir with invalid_params",
                        ex.Code == "invalid_params", $"code={ex.Code} message={ex.Message}");
                }
            }
        }
        else
        {
            Console.WriteLine("  NOTE  set SCIARK_PROBE_LIBRARY=1 with a scratch SCIARK_DATA_DIR for a workspaceDir create/update round-trip.");
        }
    }
    catch (NativeCoreException ex)
    {
        Check("workspaceDir RPCs degrade gracefully on older cores", NativeCoreClient.IsOlderCore(ex),
            $"code={ex.Code} message={ex.Message}");
    }
    finally
    {
        try
        {
            Directory.Delete(workspaceProbeRoot, recursive: true);
        }
        catch (IOException)
        {
            // best effort
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Phase 2 (core 0.25.0) archive DTOs: offline parse checks + MaterialImportRequest wire shape.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("0.25.0 archive contracts");

var enrichedEvidence = JsonSerializer.Deserialize<EvidenceCard>(
    """{"id":"ev1","projectId":"p1","paperId":"paper1","passageId":"ps1","quote":"q","quoteHash":"h","note":"","tags":[],"status":"active","createdAt":"t","updatedAt":"t","paperTitle":"Title","paperAuthors":["A. One","B. Two"],"paperYear":2024,"citationKey":"one2024","page":3,"linkedNoteIds":["n1","n2"]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("EvidenceCard parses enriched paper/citation/page/note fields",
    enrichedEvidence is
    {
        PaperTitle: "Title",
        PaperYear: 2024,
        CitationKey: "one2024",
        Page: 3,
    }
        && enrichedEvidence.PaperAuthors.Count == 2
        && enrichedEvidence.LinkedNoteIds.Count == 2,
    $"title='{enrichedEvidence?.PaperTitle}' year={enrichedEvidence?.PaperYear} key='{enrichedEvidence?.CitationKey}' page={enrichedEvidence?.Page}");

var legacyEvidence = JsonSerializer.Deserialize<EvidenceCard>(
    """{"id":"ev0","projectId":"p1","paperId":"paper1","passageId":"ps1","quote":"q","quoteHash":"h","note":"","tags":[],"status":"active","createdAt":"t","updatedAt":"t"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("EvidenceCard tolerates older cores without enriched fields",
    legacyEvidence is { PaperTitle: "", CitationKey: "", PaperYear: null, Page: null }
        && legacyEvidence.PaperAuthors.Count == 0
        && legacyEvidence.LinkedNoteIds.Count == 0);

var evidenceSummaryJson = JsonSerializer.Deserialize<EvidenceSummary>(
    """{"schema":"sciark-evidence@1","total":3,"active":2,"stale":1,"byStatus":[{"status":"active","count":2},{"status":"stale","count":1}],"bySourceType":[{"sourceType":"fulltext","count":3}],"byPaper":[{"paperId":"p1","paperTitle":"T","total":3,"active":2,"stale":1}]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("EvidenceSummary parses totals, byStatus, bySourceType and byPaper",
    evidenceSummaryJson is { Schema: "sciark-evidence@1", Total: 3, Active: 2, Stale: 1 }
        && evidenceSummaryJson.ByStatus.Count == 2
        && evidenceSummaryJson.BySourceType.Count == 1
        && evidenceSummaryJson.ByPaper.FirstOrDefault()?.PaperTitle == "T",
    $"schema={evidenceSummaryJson?.Schema} total={evidenceSummaryJson?.Total}");

var revalidateAllJson = JsonSerializer.Deserialize<EvidenceRevalidateAllResult>(
    """{"revalidated":2,"active":1,"stale":1,"items":[{"id":"ev1","paperId":"p1","beforeStatus":"stale","afterStatus":"active","reason":"exact_match"}]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("EvidenceRevalidateAllResult parses items and reasons",
    revalidateAllJson is { Revalidated: 2, Active: 1, Stale: 1 }
        && revalidateAllJson.Items.FirstOrDefault() is { BeforeStatus: "stale", AfterStatus: "active", Reason: "exact_match" });

var evidenceDiffJson = JsonSerializer.Deserialize<EvidenceDiff>(
    """{"card":{"id":"ev1","projectId":"p1","paperId":"p1","passageId":"ps1","quote":"changed","quoteHash":"h2","note":"","tags":[],"status":"stale","createdAt":"t","updatedAt":"t"},"explanation":{"status":"stale","reason":"passage_changed","quoteFound":false,"passageExists":true,"beforeQuoteHash":"h1","currentPassageHash":"h2","currentSnippet":"new text","message":"changed"}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("EvidenceDiff parses card and explanation",
    evidenceDiffJson is { Card.Id: "ev1", Explanation: { Status: "stale", Reason: "passage_changed", PassageExists: true, CurrentSnippet: "new text" } }
        && !evidenceDiffJson.Explanation.QuoteFound,
    $"reason={evidenceDiffJson?.Explanation?.Reason}");

var materialJson = JsonSerializer.Deserialize<MaterialSummary>(
    """{"id":"m1","projectId":"p1","paperId":"paper1","kind":"md","fileName":"notes.md","mime":"text/markdown","source":"paste","storedPath":"/x","sha256":"abc","bytes":12,"parserVersion":"1","status":"parsed","errorCode":"","errorMessage":"","pageCount":0,"charCount":42,"ingestedAt":"t","updatedAt":"t"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("MaterialSummary parses kind/status/sha/charCount",
    materialJson is { Kind: "md", Status: "parsed", Sha256: "abc", Bytes: 12, CharCount: 42 },
    $"kind={materialJson?.Kind} status={materialJson?.Status}");

var materialCaps = JsonSerializer.Deserialize<MaterialCapabilities>(
    """{"schema":"sciark-materials@1","parserVersion":"1","formats":[{"id":"pdf","label":"PDF","input":"path","extractsText":true}],"ocr":{"available":false,"note":"no"},"limits":{"maxBytes":1000,"maxTextChars":500},"passageChars":400}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("MaterialCapabilities parses formats, ocr and limits",
    materialCaps is { Schema: "sciark-materials@1", PassageChars: 400 }
        && materialCaps.Formats.Count == 1
        && !materialCaps.Ocr.Available
        && materialCaps.Limits.MaxBytes == 1000);

var materialDiffJson = JsonSerializer.Deserialize<MaterialDiff>(
    """{"materialId":"m1","from":{"id":"s1","projectId":"p1","materialId":"m1","capturedAt":"t1","source":"import","sha256":"a","parserVersion":"1","contentHash":"c1","passageCount":2},"to":{"id":"s2","projectId":"p1","materialId":"m1","capturedAt":"t2","source":"snapshot","sha256":"b","parserVersion":"1","contentHash":"c2","passageCount":3},"added":[{"ordinal":2,"textHash":"h2","snippet":"new"}],"modified":[{"ordinal":0,"beforeHash":"h0","afterHash":"h1","snippet":"edit"}],"removed":[],"unchanged":1,"summary":"2 changed"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("MaterialDiff parses from/to snapshots and added/modified/removed items",
    materialDiffJson is { MaterialId: "m1", Unchanged: 1, Summary: "2 changed" }
        && materialDiffJson.From?.Id == "s1"
        && materialDiffJson.To.PassageCount == 3
        && materialDiffJson.Added.FirstOrDefault() is { Ordinal: 2, TextHash: "h2" }
        && materialDiffJson.Modified.FirstOrDefault() is { BeforeHash: "h0", AfterHash: "h1" }
        && materialDiffJson.Removed.Count == 0);

var importWire = new MaterialImportRequest
{
    ProjectId = "p1",
    Format = "md",
    Text = "hello",
    Title = "T",
};
var importWireKeys = importWire.ToWire().Keys.ToHashSet();
Check("MaterialImportRequest.ToWire omits blank optional fields",
    importWireKeys.SetEquals(["projectId", "format", "text", "title"])
        && !importWireKeys.Contains("sourcePath")
        && !importWireKeys.Contains("fileName")
        && !importWireKeys.Contains("authors")
        && !importWireKeys.Contains("year")
        && !importWireKeys.Contains("ocr"),
    string.Join(",", importWireKeys));

var importWireFull = new MaterialImportRequest
{
    ProjectId = "p1",
    Format = "pdf",
    SourcePath = "C:\\x\\a.pdf",
    FileName = "a.pdf",
    Authors = ["A", " "],
    Year = 2024,
    Ocr = true,
}.ToWire();
Check("MaterialImportRequest.ToWire includes supplied optional values and drops blank authors",
    (string?)importWireFull["sourcePath"] == "C:\\x\\a.pdf"
        && (string?)importWireFull["fileName"] == "a.pdf"
        && importWireFull["authors"] is string[] { Length: 1 }
        && (int?)importWireFull["year"] == 2024
        && importWireFull["ocr"] is true
        && !importWireFull.ContainsKey("text"),
    string.Join(",", importWireFull.Keys));

var noteJson = JsonSerializer.Deserialize<NoteDto>(
    """{"id":"n1","projectId":"p1","kind":"archive","title":"T","body":"B","folder":"F","paperId":"","evidenceCardId":"ev1","fileName":"a.pdf","storedPath":"/a","sha256":"abc","bytes":10,"mime":"application/pdf","tags":["t1"],"links":[{"targetType":"evidence","targetId":"ev1"}],"createdAt":"c","updatedAt":"u"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("NoteDto parses kind, attachment, tags and links",
    noteJson is { Kind: "archive", Folder: "F", FileName: "a.pdf", Sha256: "abc" }
        && noteJson.Tags.Count == 1
        && noteJson.Links.FirstOrDefault() is { TargetType: "evidence", TargetId: "ev1" });

var noteFoldersJson = JsonSerializer.Deserialize<NoteFoldersResult>(
    """{"folders":[{"folder":"F","count":2,"kinds":[{"kind":"note","count":2}]}],"total":2}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("NoteFoldersResult parses folders, kinds and total",
    noteFoldersJson is { Total: 2 } && noteFoldersJson.Folders.FirstOrDefault() is { Folder: "F", Count: 2 }
        && noteFoldersJson.Folders[0].Kinds.FirstOrDefault()?.Kind == "note");

var noteCreateWire = new NoteCreateRequest { ProjectId = "p1", Title = "T", Tags = [" a ", " ", "b"] }.ToWire();
var noteCreateBare = new NoteCreateRequest { ProjectId = "p1", Title = "T" }.ToWire();
Check("NoteCreateRequest.ToWire omits blank optional fields and trims tags",
    noteCreateBare.Keys.ToHashSet().SetEquals(["projectId", "title"])
        && noteCreateWire["tags"] is string[] { Length: 2 }
        && !noteCreateWire.ContainsKey("body")
        && !noteCreateWire.ContainsKey("sourcePath"),
    string.Join(",", noteCreateBare.Keys));
var noteUpdateWire = new NoteUpdateRequest { ProjectId = "p1", Id = "n1", Folder = "  " }.ToWire();
Check("NoteUpdateRequest.ToWire sends empty folder to clear it and omits unset fields",
    noteUpdateWire.TryGetValue("folder", out var updateFolder) && (string?)updateFolder == string.Empty
        && !noteUpdateWire.ContainsKey("tags")
        && !noteUpdateWire.ContainsKey("body"),
    string.Join(",", noteUpdateWire.Keys));

var glossaryJson = JsonSerializer.Deserialize<GlossaryTerm>(
    """{"id":"g1","projectId":"p1","term":"LMP","definition":"def","aliases":["a"],"sourcePaperId":"p1","sourcePassageId":"ps1","createdAt":"c","updatedAt":"u"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("GlossaryTerm parses aliases and source ids",
    glossaryJson is { Term: "LMP", Definition: "def", SourcePaperId: "p1", SourcePassageId: "ps1" }
        && glossaryJson.Aliases.Count == 1);
var glossaryWire = new GlossaryTermRequest { ProjectId = "p1", Term = "LMP", Definition = "def", Aliases = [] }.ToWire();
Check("GlossaryTermRequest.ToWire omits blank aliases and source ids",
    glossaryWire.Keys.ToHashSet().SetEquals(["projectId", "term", "definition"]),
    string.Join(",", glossaryWire.Keys));

var explainJson = JsonSerializer.Deserialize<ExplainEntry>(
    """{"id":"e1","projectId":"p1","paperId":"paper1","passageId":"ps1","sourceType":"fulltext","sourceId":"paper1","sentence":"S","kind":"formula","context":"C","background":"B","answer":"A","modelId":"m:1","verified":true,"createdAt":"t"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ExplainEntry parses kind, verified and source refs",
    explainJson is { Kind: "formula", Verified: true, PassageId: "ps1", Sentence: "S", Answer: "A" });
var explainWire = new ExplainRecordRequest { ProjectId = "p1", Sentence = "S", Answer = "A", Kind = "term", Verified = false }.ToWire();
Check("ExplainRecordRequest.ToWire omits unset optional fields and keeps verified=false",
    explainWire.Keys.ToHashSet().SetEquals(["projectId", "sentence", "answer", "kind", "verified"])
        && explainWire["verified"] is false,
    string.Join(",", explainWire.Keys));
// ---------------------------------------------------------------------------------------------
// Phase 3 (core 0.26.0) synthesis &amp; research-map DTOs: offline parse checks.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("0.26.0 synthesis & research map contracts");

var synthesisMatrixJson = JsonSerializer.Deserialize<SynthesisMatrixResult>(
    """
    {"schema":"sciark-synthesis@1","projectId":"p1","draftId":"d1","draftTitle":"Draft","generatedAt":"t","revision":3,
     "summary":{"claims":2,"accepted":1,"proposed":1,"rejected":0,"stale":0,"evidenceCards":1,"activeEvidence":1,"staleEvidence":0,"papers":1,"conflicts":1},
     "rows":[{"id":"c1","claimText":"Claim text","claimHash":"ch","sectionKey":"intro","sectionTitle":"引言","blockIndex":0,"relation":"support","confidence":0.9,"status":"accepted","anchorInRange":true,"evidenceCardId":"ev1","passageId":"ps1","evidence":{"cardId":"ev1","passageId":"ps1","passageText":"n = 120 [P1]","passageHash":"ph","quote":"n = 120","quoteHash":"qh","evidenceStatus":"active","sourceType":"fulltext","sourceId":"paper1","locator":{"page":2},"paperId":"paper1","paperTitle":"Title","paperAuthors":["A. One"],"paperYear":2024,"citationKey":"one2024","page":2,"linkedNoteIds":["n1"]},"sourceStatus":"ok"}],
     "conflicts":[{"id":"cf1","kind":"contradiction","claimText":"Claim text","sectionKey":"intro","blockIndex":0,"summary":"Sources disagree","alternative":"Different populations","question":"Which population?","supports":[{"claimId":"c1","passageId":"ps1","evidenceCardId":"ev1","relation":"support","status":"accepted","paperId":"paper1","paperTitle":"Title","quote":"n = 120"}],"contradicts":[{"claimId":"c2","passageId":"ps2","relation":"contradict","status":"proposed","paperId":"paper2","paperTitle":"Other","quote":"no effect"}],"needsMaterial":["Need a replication","Need a control arm"]}],
     "evidence":[{"cardId":"ev1","passageId":"ps1","passageText":"n = 120 [P1]","paperId":"paper1","paperTitle":"Title","paperAuthors":[],"citationKey":"one2024","linkedNoteIds":[]}]}
    """,
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
var matrixRow = synthesisMatrixJson?.Rows.FirstOrDefault();
Check("SynthesisMatrixResult parses summary, rows, evidence and anchor fields",
    synthesisMatrixJson is { Schema: "sciark-synthesis@1", Revision: 3, DraftTitle: "Draft" }
        && synthesisMatrixJson.Summary is { Claims: 2, Accepted: 1, Proposed: 1, StaleEvidence: 0, Conflicts: 1 }
        && matrixRow is { SectionTitle: "引言", AnchorInRange: true, SourceStatus: "ok", Relation: "support", Confidence: 0.9, BlockIndex: 0 }
        && matrixRow.Evidence is { CardId: "ev1", CitationKey: "one2024", PaperYear: 2024, Page: 2, EvidenceStatus: "active", SourceType: "fulltext" }
        && matrixRow.Evidence.LinkedNoteIds.Count == 1
        && synthesisMatrixJson.Evidence.Count == 1,
    $"schema={synthesisMatrixJson?.Schema} rows={synthesisMatrixJson?.Rows.Count} status={matrixRow?.SourceStatus}");

var matrixMinimalRow = JsonSerializer.Deserialize<SynthesisMatrixResult>(
    """{"schema":"sciark-synthesis@1","projectId":"p1","draftId":"d1","rows":[{"id":"c1","claimText":"C","sectionKey":"s","blockIndex":0,"relation":"mention","confidence":0,"status":"proposed","anchorInRange":false,"passageId":"","sourceStatus":"evidence_missing"}],"conflicts":[],"evidence":[]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("SynthesisClaimRow tolerates absent sectionTitle/evidenceCardId/evidence",
    matrixMinimalRow?.Rows.FirstOrDefault() is { SectionTitle: null, EvidenceCardId: null, Evidence: null, SourceStatus: "evidence_missing", AnchorInRange: false }
        && matrixMinimalRow.Summary.Claims == 0
        && matrixMinimalRow.Conflicts.Count == 0);

var conflict = synthesisMatrixJson?.Conflicts.FirstOrDefault();
Check("SynthesisConflict parses nested supports/contradicts and needsMaterial",
    conflict is { Id: "cf1", Kind: "contradiction", Summary: "Sources disagree", Alternative: "Different populations", Question: "Which population?" }
        && conflict.Supports.FirstOrDefault() is { ClaimId: "c1", EvidenceCardId: "ev1", PaperTitle: "Title", Relation: "support" }
        && conflict.Contradicts.FirstOrDefault() is { ClaimId: "c2", EvidenceCardId: null, Relation: "contradict" }
        && conflict.NeedsMaterial.Count == 2 && conflict.NeedsMaterial[0] == "Need a replication",
    $"kind={conflict?.Kind} supports={conflict?.Supports.Count} needs={conflict?.NeedsMaterial.Count}");

var synthesisGraphJson = JsonSerializer.Deserialize<SynthesisGraphResult>(
    """{"schema":"sciark-synthesis@1","projectId":"p1","draftId":"d1","generatedAt":"t","nodes":[{"id":"n1","type":"claim","label":"C","sectionKey":"intro","blockIndex":0,"status":"accepted","meta":{"k":1}},{"id":"n2","type":"paper","label":"Title","paperId":"paper1","meta":null}],"edges":[{"id":"e1","from":"n1","to":"n2","kind":"supports","label":"supports"}],"summary":{"nodes":2,"edges":1,"claims":1,"evidence":1,"papers":1,"conflicts":0}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("SynthesisGraphResult parses nodes, edges and summary",
    synthesisGraphJson is { Schema: "sciark-synthesis@1" }
        && synthesisGraphJson.Summary is { Nodes: 2, Edges: 1, Claims: 1, Evidence: 1, Papers: 1, Conflicts: 0 }
        && synthesisGraphJson.Nodes.FirstOrDefault() is { Id: "n1", Type: "claim", BlockIndex: 0, Status: "accepted" } firstNode
        && firstNode.Meta is { ValueKind: JsonValueKind.Object }
        && synthesisGraphJson.Nodes.Skip(1).FirstOrDefault() is { PaperId: "paper1", SectionKey: null, BlockIndex: null, Meta: null }
        && synthesisGraphJson.Edges.FirstOrDefault() is { Id: "e1", From: "n1", To: "n2", Kind: "supports", Label: "supports" },
    $"nodes={synthesisGraphJson?.Nodes.Count} edges={synthesisGraphJson?.Edges.Count}");

var synthesisConflictsJson = JsonSerializer.Deserialize<SynthesisConflictsResult>(
    """{"schema":"sciark-synthesis@1","projectId":"p1","draftId":"d1","generatedAt":"t","conflicts":[{"id":"cf1","kind":"contradiction","claimText":"C","sectionKey":"intro","blockIndex":0,"summary":"S","alternative":"A","question":"Q","supports":[],"contradicts":[],"needsMaterial":[]}],"summary":{"conflicts":1}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("synthesis.conflicts envelope parses conflicts and summary",
    synthesisConflictsJson is { Schema: "sciark-synthesis@1" }
        && synthesisConflictsJson.Summary.Conflicts == 1
        && synthesisConflictsJson.Conflicts.FirstOrDefault() is { Id: "cf1", Supports.Count: 0 });

var recomputeJson = JsonSerializer.Deserialize<SynthesisRecomputeResult>(
    """{"schema":"sciark-recompute@1","projectId":"p1","draftId":"d1","generatedAt":"t","items":[{"id":"r1","kind":"sample_size","verdict":"match","claim":"n = 120","detail":"matches source","inputs":["120","120"],"source":{"passageId":"ps1","evidenceCardId":"ev1","paperTitle":"Title"},"anchor":{"sectionKey":"intro","sectionTitle":"引言","paragraphIndex":1,"snippet":"n = 120"}},{"id":"r2","kind":"citation_p","verdict":"mismatch","claim":"[P2]","detail":"not in bibliography","inputs":["P2"],"source":{"passageId":null,"evidenceCardId":null,"paperTitle":null},"anchor":{"sectionKey":"intro","sectionTitle":"引言","paragraphIndex":1,"snippet":"[P2]"}},{"id":"r3","kind":"number","verdict":"cannot_verify","claim":"42%","detail":"","inputs":[],"source":{},"anchor":{"sectionKey":"intro","sectionTitle":"引言","paragraphIndex":0,"snippet":"42%"}}],"summary":{"total":3,"match":1,"mismatch":1,"cannotVerify":1},"filters":{"sectionKey":null,"blockIndex":null}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("SynthesisRecomputeResult parses verdicts, kinds, anchors, optional source and filters",
    recomputeJson is { Schema: "sciark-recompute@1" }
        && recomputeJson.Summary is { Total: 3, Match: 1, Mismatch: 1, CannotVerify: 1 }
        && recomputeJson.Items.FirstOrDefault() is { Kind: "sample_size", Verdict: "match" } item0
        && item0.Inputs.Count == 2
        && item0.Source.PaperTitle == "Title" && item0.Source.PassageId == "ps1" && item0.Source.EvidenceCardId == "ev1"
        && item0.Anchor is { SectionKey: "intro", SectionTitle: "引言", ParagraphIndex: 1, Snippet: "n = 120" }
        && recomputeJson.Items.Skip(1).FirstOrDefault() is { Verdict: "mismatch", Kind: "citation_p" } item1
        && item1.Source.PassageId is null && item1.Source.PaperTitle is null
        && recomputeJson.Items.Skip(2).FirstOrDefault() is { Verdict: "cannot_verify", Inputs.Count: 0 }
        && recomputeJson.Filters.SectionKey is null && recomputeJson.Filters.BlockIndex is null,
    $"schema={recomputeJson?.Schema} verdicts={string.Join(",", recomputeJson?.Items.Select(i => i.Verdict) ?? [])}");

var researchMapJson = JsonSerializer.Deserialize<ResearchMapResult>(
    """
    {"map":{"schema":"sciark-researchmap@1","projectId":"p1","label":"Map","draftId":"d1","revision":2,"generatedAt":"t",
     "topics":[{"topic":"Microplastics","paperCount":2,"analyzed":1,"missingAnalysis":1,"stances":{"supports":1,"mixed":0,"refutes":1,"unclear":0},"designs":["RCT"],"methods":["PCR"],"populations":["Adults"],"evidenceCount":3,"activeEvidence":2,"claimCount":1,"papers":[{"paperId":"paper1","title":"Title","year":2024,"stance":"supports","design":"RCT"}]}],
     "methods":[{"name":"PCR","count":2,"paperIds":["paper1","paper2"]}],
     "populations":[{"name":"Adults","count":1,"paperIds":["paper1"]}],
     "controversies":[{"id":"cf1","kind":"contradiction","claimText":"C","sectionKey":"intro","blockIndex":0,"summary":"S","alternative":"A","question":"Q","supports":[],"contradicts":[],"needsMaterial":[]}],
     "gaps":[{"topic":"Microplastics","kind":"no_evidence","detail":"Missing longitudinal data"}],
     "evidenceGaps":[{"topic":"Microplastics","kind":"missing_analysis","detail":"One paper not analyzed"}],
     "counts":{"papers":2,"analyzed":1,"missingAnalysis":1,"evidence":3,"activeEvidence":2,"staleEvidence":1,"claims":1,"acceptedClaims":1,"pendingClaims":0,"materials":1,"notes":0,"glossaryTerms":2}}}
    """,
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
var researchMap = researchMapJson?.Map;
Check("researchmap.generate parses topics, stances, methods, populations, controversies, gaps and counts",
    researchMap is { Schema: "sciark-researchmap@1", Revision: 2, Label: "Map" }
        && researchMap.Topics.FirstOrDefault() is { Topic: "Microplastics", PaperCount: 2, MissingAnalysis: 1, EvidenceCount: 3, ActiveEvidence: 2 } topic
        && topic.Stances is { Supports: 1, Mixed: 0, Refutes: 1, Unclear: 0 }
        && topic.Methods.Count == 1 && topic.Populations.Count == 1 && topic.Designs.Count == 1
        && topic.Papers.FirstOrDefault() is { PaperId: "paper1", Year: 2024, Stance: "supports", Design: "RCT" }
        && researchMap.Methods.FirstOrDefault() is { Name: "PCR", Count: 2 } method && method.PaperIds.Count == 2
        && researchMap.Populations.FirstOrDefault() is { Name: "Adults", Count: 1 }
        && researchMap.Controversies.Count == 1
        && researchMap.Gaps.FirstOrDefault() is { Topic: "Microplastics", Kind: "no_evidence", Detail: "Missing longitudinal data" }
        && researchMap.EvidenceGaps.FirstOrDefault() is { Kind: "missing_analysis" }
        && researchMap.Counts is { Papers: 2, Analyzed: 1, MissingAnalysis: 1, Evidence: 3, ActiveEvidence: 2, StaleEvidence: 1, Claims: 1, AcceptedClaims: 1, PendingClaims: 0, Materials: 1, Notes: 0, GlossaryTerms: 2 },
    $"schema={researchMap?.Schema} topics={researchMap?.Topics.Count} counts.papers={researchMap?.Counts.Papers}");

var researchMapListJson = JsonSerializer.Deserialize<ResearchMapListResult>(
    """{"snapshots":[{"id":"m1","projectId":"p1","label":"Map","draftId":"d1","revision":2,"contentHash":"hash1","createdAt":"t","counts":{"papers":2,"analyzed":1,"missingAnalysis":1,"evidence":3,"activeEvidence":2,"staleEvidence":1,"claims":1,"acceptedClaims":1,"pendingClaims":0,"materials":1,"notes":0,"glossaryTerms":2}}]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ResearchMapListResult parses snapshot metadata and counts",
    researchMapListJson?.Snapshots.FirstOrDefault() is { Id: "m1", ContentHash: "hash1", Revision: 2 } meta
        && meta.Counts.Papers == 2 && meta.Counts.GlossaryTerms == 2);

var researchMapSnapshotJson = JsonSerializer.Deserialize<ResearchMapSnapshotResult>(
    """{"snapshot":{"id":"m1","projectId":"p1","label":"Map","draftId":"d1","revision":2,"contentHash":"hash1","createdAt":"t","counts":{"papers":2},"payload":{"schema":"sciark-researchmap@1","projectId":"p1","label":"Map","draftId":"d1","revision":2,"generatedAt":"t","topics":[],"methods":[],"populations":[],"controversies":[],"gaps":[],"evidenceGaps":[],"counts":{"papers":2}}}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("researchmap.get snapshot carries meta fields and payload schema",
    researchMapSnapshotJson?.Snapshot is { Id: "m1", ContentHash: "hash1" } snap
        && snap.Payload.Schema == "sciark-researchmap@1" && snap.Payload.Counts.Papers == 2);

var researchMapDiffJson = JsonSerializer.Deserialize<ResearchMapDiffResult>(
    """{"schema":"sciark-researchmap-diff@1","from":{"id":"m1","projectId":"p1","label":"A","draftId":"d1","revision":1,"contentHash":"h1","createdAt":"t1","counts":{"papers":1}},"to":{"id":"m2","projectId":"p1","label":"B","draftId":"d1","revision":2,"contentHash":"h2","createdAt":"t2","counts":{"papers":2}},"sameContent":false,"topicsAdded":["New topic"],"topicsRemoved":["Old topic"],"topicChanges":[{"topic":"T","change":"changed","fields":[{"name":"paperCount","before":1,"after":2},{"name":"label","before":"x","after":null}]}],"methodsAdded":["PCR"],"methodsRemoved":["WB"],"gapsAdded":[{"topic":"T","kind":"no_evidence","detail":"D"}],"gapsRemoved":[],"controversiesAdded":[],"controversiesRemoved":[],"counts":[{"name":"papers","before":1,"after":2}],"summary":{"text":"2 changes"}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
var topicChange = researchMapDiffJson?.TopicChanges.FirstOrDefault();
var diffCount = researchMapDiffJson?.Counts.FirstOrDefault();
Check("ResearchMapDiffResult parses before/after JsonElement values, gaps and counts",
    researchMapDiffJson is { Schema: "sciark-researchmap-diff@1", SameContent: false }
        && researchMapDiffJson.From is { Id: "m1", Revision: 1 } && researchMapDiffJson.To is { Id: "m2", Revision: 2 }
        && researchMapDiffJson.TopicsAdded.Count == 1 && researchMapDiffJson.TopicsRemoved.Count == 1
        && topicChange is { Topic: "T", Change: "changed" }
        && topicChange.Fields.Count == 2
        && topicChange.Fields[0] is { Name: "paperCount" } field0
        && field0.Before is { ValueKind: JsonValueKind.Number } beforeNumber && beforeNumber.GetInt32() == 1
        && field0.After is { ValueKind: JsonValueKind.Number } afterNumber && afterNumber.GetInt32() == 2
        && topicChange.Fields[1] is { Name: "label" } field1
        && field1.Before is { ValueKind: JsonValueKind.String } beforeString && beforeString.GetString() == "x"
        && field1.After is null
        && researchMapDiffJson.MethodsAdded.Count == 1 && researchMapDiffJson.MethodsRemoved.Count == 1
        && researchMapDiffJson.GapsAdded.Count == 1 && researchMapDiffJson.GapsRemoved.Count == 0
        && diffCount is { Name: "papers" } && diffCount.Before?.GetInt32() == 1 && diffCount.After?.GetInt32() == 2
        && researchMapDiffJson.Summary.ValueKind == JsonValueKind.Object
        && researchMapDiffJson.Summary.TryGetProperty("text", out var diffSummaryText) && diffSummaryText.GetString() == "2 changes",
    $"topicsAdded={researchMapDiffJson?.TopicsAdded.Count} changes={researchMapDiffJson?.TopicChanges.Count} counts={researchMapDiffJson?.Counts.Count}");

var diffStringSummary = JsonSerializer.Deserialize<ResearchMapDiffResult>(
    """{"schema":"sciark-researchmap-diff@1","from":{},"to":{},"sameContent":true,"summary":"identical"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ResearchMapDiffResult tolerates string summary and absent lists",
    diffStringSummary is { SameContent: true }
        && diffStringSummary.Summary.ValueKind == JsonValueKind.String && diffStringSummary.Summary.GetString() == "identical"
        && diffStringSummary.TopicsAdded.Count == 0 && diffStringSummary.TopicChanges.Count == 0
        && diffStringSummary.Counts.Count == 0 && diffStringSummary.GapsRemoved.Count == 0);

// ---------------------------------------------------------------------------------------------
// Phase 4 (core 0.27.0) writing workbench DTOs: offline parse checks (no network).
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("0.27.0 writing workbench contracts");

var previewDiffJson = JsonSerializer.Deserialize<PreviewDiffResult>(
    """{"schema":"sciark-editor@1","same":false,"hunks":[{"index":0,"kind":"equal","original":"结果表明，","proposed":"结果表明，"},{"index":1,"kind":"delete","original":"重要组成部分","proposed":""},{"index":2,"kind":"insert","original":"","proposed":"核心成分"},{"index":3,"kind":"equal","original":"去除率为 82%[P1]。","proposed":"去除率为 82%[P1]。"}],"stats":{"originalChars":30,"proposedChars":28,"equalChars":22,"insertedChars":4,"deletedChars":6},"guard":{"ok":true,"violations":[],"summary":"保真校验通过"}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("PreviewDiffResult parses hunks, stats and guard",
    previewDiffJson is { Schema: "sciark-editor@1", Same: false, HasChanges: true }
        && previewDiffJson.Hunks.Count == 4
        && previewDiffJson.Hunks[0] is { Index: 0, Kind: "equal" }
        && previewDiffJson.Hunks[1] is { Index: 1, Kind: "delete", Original: "重要组成部分" }
        && previewDiffJson.Hunks[2] is { Index: 2, Kind: "insert", Proposed: "核心成分" }
        && previewDiffJson.Stats is { OriginalChars: 30, ProposedChars: 28, EqualChars: 22, InsertedChars: 4, DeletedChars: 6 }
        && previewDiffJson.Guard is { Ok: true, Summary: "保真校验通过" } && previewDiffJson.Guard.Violations.Count == 0,
    $"schema={previewDiffJson?.Schema} hunks={previewDiffJson?.Hunks.Count} ok={previewDiffJson?.Guard.Ok}");

var previewDiffSame = JsonSerializer.Deserialize<PreviewDiffResult>(
    """{"schema":"sciark-editor@1","same":true,"hunks":[],"stats":{},"guard":{"ok":true,"violations":[{"code":"number","detail":"82% -> 28%"}]}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("PreviewDiffResult tolerates same result, absent hunks stats and guard violations",
    previewDiffSame is { Same: true, HasChanges: false }
        && previewDiffSame.Hunks.Count == 0
        && previewDiffSame.Stats.OriginalChars == 0
        && previewDiffSame.Guard.Violations.FirstOrDefault() is { Code: "number", Detail: "82% -> 28%" });

var applyPartialJson = JsonSerializer.Deserialize<ApplyPartialResult>(
    """{"suggestion":{"id":"s1","draftId":"d1","sectionKey":"intro","blockIndex":0,"status":"partially_accepted","source":"manual","originalText":"A","proposedText":"B"},"applied":true,"draft":{"id":"d1","title":"Draft","revision":4,"sections":[{"key":"intro","title":"引言","content":"B"}]},"appliedHunks":[1],"skippedHunks":[2,3],"mergedText":"B"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ApplyPartialResult parses suggestion, draft, applied/skipped hunks and mergedText",
    applyPartialJson is { Applied: true, MergedText: "B" }
        && applyPartialJson.Suggestion is { Id: "s1", DraftId: "d1", Status: "partially_accepted" }
        && applyPartialJson.Draft is { Id: "d1", Revision: 4 } && applyPartialJson.Draft.Sections.Count == 1
        && applyPartialJson.AppliedHunks.SequenceEqual([1])
        && applyPartialJson.SkippedHunks.SequenceEqual([2, 3]),
    $"applied={applyPartialJson?.Applied} hunks={string.Join(",", applyPartialJson?.AppliedHunks ?? [])}");

var applyPartialStale = JsonSerializer.Deserialize<ApplyPartialResult>(
    """{"suggestion":{"id":"s1","status":"stale"},"applied":false,"draft":null,"appliedHunks":[],"skippedHunks":[],"mergedText":""}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ApplyPartialResult tolerates stale response with null draft and empty lists",
    applyPartialStale is { Applied: false, Draft: null, MergedText: "" }
        && applyPartialStale.Suggestion.Status == "stale"
        && applyPartialStale.AppliedHunks.Count == 0 && applyPartialStale.SkippedHunks.Count == 0);

var revertJson = JsonSerializer.Deserialize<RevertResult>(
    """{"suggestion":{"id":"s1","status":"reverted"},"reverted":true,"draft":{"id":"d1","revision":5,"sections":[]},"reason":"restored"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("RevertResult parses reverted flag, draft and reason",
    revertJson is { Reverted: true, Reason: "restored" }
        && revertJson.Suggestion is { Id: "s1", Status: "reverted" }
        && revertJson.Draft is { Revision: 5 });

var revertNoop = JsonSerializer.Deserialize<RevertResult>(
    """{"suggestion":{"id":"s1","status":"pending"},"reverted":false,"draft":null,"reason":"not_accepted"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("RevertResult tolerates reverted=false with null draft",
    revertNoop is { Reverted: false, Draft: null, Reason: "not_accepted" });

var conflictException = new NativeCoreException("conflict", "revision mismatch", "editor.revert",
    JsonSerializer.Deserialize<JsonElement>("""{"currentRevision":7,"hint":"reload"}"""));
var conflictNoRevision = new NativeCoreException("conflict", "revision mismatch", "editor.revert", null);
Check("TryGetConflictCurrentRevision reads data.currentRevision and tolerates absent data",
    NativeCoreClient.TryGetConflictCurrentRevision(conflictException) == 7
        && NativeCoreClient.TryGetConflictCurrentRevision(conflictNoRevision) is null);

var longformAuditJson = JsonSerializer.Deserialize<LongformAuditResult>(
    """{"schema":"sciark-longform@1","projectId":"p1","built":true,"chapters":[{"chapterId":"c1","title":"引言","order":1,"sectionKey":"intro","status":"drafting","words":300,"actualWords":120,"targetWords":240,"percent":50,"contract":{"papers":5,"citations":3,"figures":1},"actual":{"papers":2,"citations":1,"figures":0},"warnings":[{"kind":"below_target","message":"字数未达目标"}]}],"warnings":["1 章未完成"],"completeBlocked":true,"summary":{"chapters":1,"done":0,"planned":0,"drafting":1,"words":120,"targetWords":240,"percent":50}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("LongformAuditResult parses chapters, budget vs actual, warnings and summary",
    longformAuditJson is { Schema: "sciark-longform@1", ProjectId: "p1", Built: true, CompleteBlocked: true }
        && longformAuditJson.Warnings.Count == 1
        && longformAuditJson.Summary is { Chapters: 1, Done: 0, Drafting: 1, Words: 120, TargetWords: 240, Percent: 50 }
        && longformAuditJson.Chapters.FirstOrDefault() is { ChapterId: "c1", SectionKey: "intro", Status: "drafting", Words: 300, ActualWords: 120, TargetWords: 240, Percent: 50 } chapter
        && chapter.Contract is { Papers: 5, Citations: 3, Figures: 1 }
        && chapter.Actual is { Papers: 2, Citations: 1, Figures: 0 }
        && chapter.Warnings.FirstOrDefault() is { Kind: "below_target", Message: "字数未达目标" },
    $"schema={longformAuditJson?.Schema} chapters={longformAuditJson?.Chapters.Count} blocked={longformAuditJson?.CompleteBlocked}");

var longformAuditUnbuilt = JsonSerializer.Deserialize<LongformAuditResult>(
    """{"schema":"sciark-longform@1","projectId":"p1","built":false,"chapters":[],"warnings":[],"completeBlocked":false,"summary":{"chapters":0,"done":0,"planned":0,"drafting":0,"words":0,"targetWords":0,"percent":0}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("LongformAuditResult tolerates unbuilt plan with empty chapters",
    longformAuditUnbuilt is { Built: false, CompleteBlocked: false } && longformAuditUnbuilt.Chapters.Count == 0 && longformAuditUnbuilt.Summary.Chapters == 0);

var bilingualPairJson = JsonSerializer.Deserialize<BilingualSaveResult>(
    """{"pair":{"id":"bp1","projectId":"p1","draftId":"d1","sectionKey":"intro","sectionTitle":"引言","blockIndex":0,"lang":"en","text":"The removal rate was 82% [P1].","textHash":"th","sourceText":"去除率为 82%[P1]。","sourceHash":"sh","currentSourceHash":"sh","sourceChanged":false,"updatedAt":"t"}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("BilingualSaveResult parses pair fields and sourceChanged",
    bilingualPairJson?.Pair is { Id: "bp1", SectionKey: "intro", BlockIndex: 0, Lang: "en", SourceChanged: false, SourceHash: "sh", CurrentSourceHash: "sh" }
        && bilingualPairJson.Pair.Text.Contains("82%", StringComparison.Ordinal),
    $"id={bilingualPairJson?.Pair.Id} lang={bilingualPairJson?.Pair.Lang}");

var bilingualListJson = JsonSerializer.Deserialize<BilingualListResult>(
    """{"schema":"sciark-bilingual@1","projectId":"p1","draftId":"d1","pairs":[{"id":"bp1","sectionKey":"intro","blockIndex":0,"lang":"en","sourceChanged":true}],"summary":{"pairs":1,"sourceChanged":1}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("BilingualListResult parses pairs and summary counts",
    bilingualListJson is { Schema: "sciark-bilingual@1", ProjectId: "p1", DraftId: "d1" }
        && bilingualListJson.Pairs.FirstOrDefault() is { Id: "bp1", SourceChanged: true }
        && bilingualListJson.Summary is { Pairs: 1, SourceChanged: 1 });

var bilingualCompareJson = JsonSerializer.Deserialize<BilingualCompareResult>(
    """{"schema":"sciark-bilingual@1","projectId":"p1","draftId":"d1","pairs":[{"id":"bp1","projectId":"p1","draftId":"d1","sectionKey":"intro","sectionTitle":"引言","blockIndex":0,"lang":"en","sourceLang":"zh","sourceText":"去除率为 82%[P1]。","translatedText":"The rate was 82%.","sourceHash":"sh","currentSourceHash":"sh2","sourceChanged":true,"status":"needs_review","issues":[{"kind":"number","detail":"82% vs 28%","source":"82%","target":"28%"},{"kind":"citation","detail":"missing [P1]","source":"[P1]","target":null},{"kind":"missing_translation","detail":"no translation","source":null,"target":null}]}],"summary":{"paragraphs":2,"translated":1,"missing":1,"aligned":0,"needsReview":1}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("BilingualCompareResult parses comparisons, issues and summary",
    bilingualCompareJson is { Schema: "sciark-bilingual@1" }
        && bilingualCompareJson.Summary is { Paragraphs: 2, Translated: 1, Missing: 1, Aligned: 0, NeedsReview: 1 }
        && bilingualCompareJson.Pairs.FirstOrDefault() is { Id: "bp1", Status: "needs_review", SourceChanged: true, SourceLang: "zh", Lang: "en" } comparison
        && comparison.Issues.Count == 3
        && comparison.Issues[0] is { Kind: "number", Detail: "82% vs 28%", Source: "82%", Target: "28%" }
        && comparison.Issues[1] is { Kind: "citation", Target: null }
        && comparison.Issues[2] is { Kind: "missing_translation", Source: null, Target: null },
    $"schema={bilingualCompareJson?.Schema} status={bilingualCompareJson?.Pairs.FirstOrDefault()?.Status} issues={bilingualCompareJson?.Pairs.FirstOrDefault()?.Issues.Count}");

var referenceCheckJson = JsonSerializer.Deserialize<ReferenceCheckResult>(
    """{"schema":"sciark-reference-check@1","query":"microplastics sedimentation","doi":"10.1000/xyz","title":"Sleep and memory","candidates":[{"index":0,"title":"Microplastics in rivers","authors":["A. One","B. Two"],"year":2024,"venue":"Water Research","doi":"10.1000/xyz","url":"https://example.org/a","source":"crossref","match":"doi_match"},{"index":1,"title":"River microplastics","authors":[],"year":null,"venue":"","doi":null,"url":null,"source":"arxiv","match":"title_match"},{"index":2,"title":"Unclear record","authors":[],"year":2023,"venue":"Preprint","doi":null,"url":null,"source":"arxiv","match":"unconfirmed"}],"reports":[{"source":"crossref","status":"ok","count":1,"ms":120,"message":null,"rateLimited":false},{"source":"arxiv","status":"empty","count":0,"ms":40,"message":"no hits","rateLimited":false}],"savedReportId":"r1","boundary":"仅返回公开题录线索。"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReferenceCheckResult parses candidates, reports, savedReportId and boundary",
    referenceCheckJson is { Schema: "sciark-reference-check@1", SavedReportId: "r1", Boundary: "仅返回公开题录线索。" }
        && referenceCheckJson.Query == "microplastics sedimentation" && referenceCheckJson.Doi == "10.1000/xyz"
        && referenceCheckJson.Candidates.Count == 3
        && referenceCheckJson.Candidates[0] is { Index: 0, Match: "doi_match", Source: "crossref", Year: 2024 } match0
        && match0.Authors.Count == 2 && match0.Url == "https://example.org/a"
        && referenceCheckJson.Candidates[1] is { Match: "title_match", Year: null, Doi: null, Url: null }
        && referenceCheckJson.Candidates[2] is { Match: "unconfirmed", Venue: "Preprint" }
        && referenceCheckJson.Reports.Count == 2
        && referenceCheckJson.Reports[0] is { Source: "crossref", Status: "ok", Count: 1, Ms: 120 }
        && referenceCheckJson.Reports[1] is { Status: "empty", RateLimited: false },
    $"schema={referenceCheckJson?.Schema} candidates={referenceCheckJson?.Candidates.Count} reports={referenceCheckJson?.Reports.Count}");

var referenceCheckMinimal = JsonSerializer.Deserialize<ReferenceCheckResult>(
    """{"schema":"sciark-reference-check@1","query":"","doi":"","title":"","candidates":[],"reports":[],"savedReportId":null,"boundary":""}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReferenceCheckResult tolerates empty candidates, null savedReportId and blank boundary",
    referenceCheckMinimal is { Candidates.Count: 0, Reports.Count: 0, SavedReportId: null, Boundary: "" });

Check("writing client methods validate arguments before invoking the core",
    Throws<ArgumentException>(() => client.PreviewEditorDiff(" "))
        && Throws<ArgumentNullException>(() => client.ApplyEditorPartial("p1", "s1", null!))
        && Throws<ArgumentException>(() => client.SaveBilingualPair("p1", "d1", "intro", 0, "", "t"))
        && Throws<ArgumentOutOfRangeException>(() => client.SaveBilingualPair("p1", "d1", "intro", -1, "en", "t"))
        && Throws<ArgumentException>(() => client.RevertEditorSuggestion("p1", " "))
        && Throws<ArgumentOutOfRangeException>(() => client.RevertEditorSuggestion("p1", "s1", baseRevision: -1))
        && Throws<ArgumentException>(() => client.AuditLongform(""))
        && Throws<ArgumentException>(() => client.DeleteBilingualPair("p1", " "))
        && Throws<ArgumentOutOfRangeException>(() => client.LongformBuild("p1", targetWords: 50)));

// ---------------------------------------------------------------------------------------------
// Phase 5 (core 0.28.0) review reports, statcheck, integrity, figures & PDF preflight DTOs:
// offline parse checks (no network, no core calls).
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("0.28.0 audit & publishing prep contracts");

var reviewReportMetaJson = JsonSerializer.Deserialize<ReviewReportMeta>(
    """{"id":"rr1","projectId":"p1","draftId":"d1","draftTitle":"投稿前文稿","format":"json","label":"投稿前复核","contentHash":"abcdef0123456789","ruleVersion":"sciark-review-rules@1","inputHash":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","createdAt":"2026-12-20T08:00:00Z","findings":4,"reviewed":1}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReviewReportMeta parses id, format, hashes, ruleVersion and counts",
    reviewReportMetaJson is { Id: "rr1", ProjectId: "p1", DraftId: "d1", DraftTitle: "投稿前文稿", Format: "json", Label: "投稿前复核" }
        && reviewReportMetaJson.ContentHash == "abcdef0123456789"
        && reviewReportMetaJson.RuleVersion == "sciark-review-rules@1"
        && reviewReportMetaJson.InputHash.Length == 64
        && reviewReportMetaJson.Findings == 4 && reviewReportMetaJson.Reviewed == 1,
    $"id={reviewReportMetaJson?.Id} format={reviewReportMetaJson?.Format} findings={reviewReportMetaJson?.Findings}");

var reviewReportCreateJson = JsonSerializer.Deserialize<ReviewReportCreateResult>(
    """{"report":{"id":"rr1","projectId":"p1","draftId":"d1","draftTitle":"Draft","format":"html","label":"","contentHash":"h1","ruleVersion":"sciark-review-rules@1","inputHash":"i1","createdAt":"t","findings":2,"reviewed":0},"content":"<!doctype html><html><body>报告</body></html>"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReviewReportCreateResult parses report meta and rendered content",
    reviewReportCreateJson is { Content.Length: > 0 }
        && reviewReportCreateJson.Report is { Id: "rr1", Format: "html", Findings: 2, Reviewed: 0 }
        && reviewReportCreateJson.Content.Contains("<!doctype html>", StringComparison.OrdinalIgnoreCase),
    $"format={reviewReportCreateJson?.Report.Format} contentLen={reviewReportCreateJson?.Content.Length}");

var reviewReportUnsaved = JsonSerializer.Deserialize<ReviewReportCreateResult>(
    """{"report":{"id":"","projectId":"p1","draftId":"d1","format":"markdown","label":"","contentHash":"h2","ruleVersion":"","inputHash":"","createdAt":"t","findings":0,"reviewed":0},"content":"# 报告"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReviewReportCreateResult tolerates unsaved reports with empty id and ruleVersion",
    reviewReportUnsaved?.Report is { Id: "", Format: "markdown", RuleVersion: "", InputHash: "" }
        && reviewReportUnsaved.Content.StartsWith("# ", StringComparison.Ordinal));

var reviewReportListJson = JsonSerializer.Deserialize<ReviewReportListResult>(
    """{"reports":[{"id":"rr2","format":"markdown","label":"二稿","findings":1,"reviewed":0},{"id":"rr1","format":"json","label":"初稿","findings":3,"reviewed":2}]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReviewReportListResult parses reports array",
    reviewReportListJson is { Reports.Count: 2 }
        && reviewReportListJson.Reports[0] is { Id: "rr2", Format: "markdown", Label: "二稿" }
        && reviewReportListJson.Reports[1] is { Id: "rr1", Reviewed: 2 },
    $"reports={reviewReportListJson?.Reports.Count}");

var reviewReportSnapshotJson = JsonSerializer.Deserialize<ReviewReportSnapshotResult>(
    """{"report":{"id":"rr1","projectId":"p1","draftId":"d1","draftTitle":"Draft","format":"json","label":"初稿","contentHash":"h","ruleVersion":"sciark-review-rules@1","inputHash":"i","createdAt":"t","findings":1,"reviewed":1,"payload":{"schema":"sciark-report@1","findings":[]}}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ReviewReportSnapshotResult parses meta fields and raw JsonElement payload",
    reviewReportSnapshotJson?.Report is { Id: "rr1", Format: "json", Findings: 1 }
        && reviewReportSnapshotJson.Report.Payload.ValueKind == JsonValueKind.Object
        && reviewReportSnapshotJson.Report.Payload.TryGetProperty("schema", out var payloadSchema)
        && payloadSchema.GetString() == "sciark-report@1",
    $"payloadKind={reviewReportSnapshotJson?.Report.Payload.ValueKind}");

var statcheckJson = JsonSerializer.Deserialize<StatCheckRunResult>(
    """{"schema":"sciark-statcheck@1","projectId":"p1","draftId":"d1","generatedAt":"2026-12-20T08:00:00Z","ruleVersion":"sciark-statcheck@1","items":[{"id":"sc1","kind":"grim","status":"incompatible","claim":"13% (N=20)","detail":"13% * 20 = 2.6 不是整数","inputs":["13%","20"],"anchor":{"sectionKey":"results","sectionTitle":"结果","paragraphIndex":0,"snippet":"13%"}},{"id":"sc2","kind":"arithmetic","status":"compatible","claim":"2 + 3 = 5","detail":"重算一致","inputs":["2","3","5"],"anchor":{"sectionKey":"results","sectionTitle":"结果","paragraphIndex":0,"snippet":"2 + 3 = 5"}},{"id":"sc3","kind":"p_value","status":"cannot_verify","claim":"p = 1.2","detail":"超出范围","inputs":["1.2"],"anchor":{"sectionKey":"results","sectionTitle":"","paragraphIndex":-1,"snippet":""}}],"summary":{"total":3,"compatible":1,"incompatible":1,"cannotVerify":1}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("StatCheckRunResult parses kinds, statuses, anchors, inputs and summary",
    statcheckJson is { Schema: "sciark-statcheck@1", ProjectId: "p1", DraftId: "d1", RuleVersion: "sciark-statcheck@1" }
        && statcheckJson.Summary is { Total: 3, Compatible: 1, Incompatible: 1, CannotVerify: 1 }
        && statcheckJson.Items.Count == 3
        && statcheckJson.Items[0] is { Id: "sc1", Kind: "grim", Status: "incompatible", Claim: "13% (N=20)" } grim
        && grim.Inputs.SequenceEqual(["13%", "20"])
        && grim.Anchor is { SectionKey: "results", SectionTitle: "结果", ParagraphIndex: 0, Snippet: "13%" }
        && statcheckJson.Items[1] is { Kind: "arithmetic", Status: "compatible" }
        && statcheckJson.Items[2] is { Kind: "p_value", Status: "cannot_verify", Anchor.ParagraphIndex: -1 },
    $"schema={statcheckJson?.Schema} items={statcheckJson?.Items.Count} summary={statcheckJson?.Summary.Total}/{statcheckJson?.Summary.Incompatible}");

var statcheckEmpty = JsonSerializer.Deserialize<StatCheckRunResult>(
    """{"schema":"sciark-statcheck@1","projectId":"p1","items":[],"summary":{}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("StatCheckRunResult tolerates empty items and absent summary counts",
    statcheckEmpty is { Items.Count: 0 } && statcheckEmpty.Summary.Total == 0 && statcheckEmpty.RuleVersion == "");

var integrityJson = JsonSerializer.Deserialize<IntegrityReportResult>(
    """{"schema":"sciark-integrity@1","projectId":"p1","draftId":"d1","generatedAt":"2026-12-20T08:00:00Z","ruleVersion":"sciark-integrity@1","status":"warning","sections":[{"id":"evidence","title":"证据","items":[{"kind":"stale_evidence","level":"warning","title":"证据卡已过期","detail":"原文已改动","referenceId":"ec1","anchor":null}],"counts":{"warnings":1,"verifiedFindings":0}},{"id":"review","title":"复核发现","items":[{"kind":"finding","level":"verified_finding","title":"数字不一致","detail":"82% vs 28%","referenceId":"f1","anchor":{"sectionKey":"results","sectionTitle":"结果","paragraphIndex":1,"snippet":"82%"}}],"counts":{"warnings":0,"verifiedFindings":1}}],"summary":{"warnings":1,"verifiedFindings":1,"high":1,"clarify":0,"note":2}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("IntegrityReportResult parses schema, status, section ids, item levels/anchors and summary",
    integrityJson is { Schema: "sciark-integrity@1", ProjectId: "p1", DraftId: "d1", Status: "warning", RuleVersion: "sciark-integrity@1" }
        && integrityJson.Sections.Count == 2
        && integrityJson.Sections[0] is { Id: "evidence", Title: "证据" } evidence
        && evidence.Items.FirstOrDefault() is { Kind: "stale_evidence", Level: "warning", ReferenceId: "ec1", Anchor: null }
        && evidence.Counts is { Warnings: 1, VerifiedFindings: 0 }
        && integrityJson.Sections[1] is { Id: "review", Title: "复核发现", Counts.Warnings: 0, Counts.VerifiedFindings: 1 } reviewSection
        && reviewSection.Items.FirstOrDefault() is { Kind: "finding", Level: "verified_finding", ReferenceId: "f1" } finding
        && finding.Anchor is { SectionKey: "results", ParagraphIndex: 1, Snippet: "82%" }
        && integrityJson.Summary is { Warnings: 1, VerifiedFindings: 1, High: 1, Clarify: 0, Note: 2 },
    $"status={integrityJson?.Status} sections={integrityJson?.Sections.Count} warnings={integrityJson?.Summary.Warnings}");

var integrityVerified = JsonSerializer.Deserialize<IntegrityReportResult>(
    """{"schema":"sciark-integrity@1","projectId":"p1","status":"verified","ruleVersion":"","sections":[],"summary":{}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("IntegrityReportResult tolerates verified status with empty sections and summary",
    integrityVerified is { Status: "verified", Sections.Count: 0 } && integrityVerified.Summary.Warnings == 0);

var colorCheckJson = JsonSerializer.Deserialize<ColorCheckResult>(
    """{"schema":"sciark-colors@1","background":"#ffffff","colors":[{"color":"#000000","ratio":21.0,"level":"AA"},{"color":"#cccccc","ratio":1.61,"level":"fail"}],"pairwise":[{"first":"#000000","second":"#cccccc","ratio":11.04,"distinguishable":true,"note":"亮度差异明显"}],"cvdBoundary":"仅按亮度对比度近似判断，不等同色觉障碍模拟。","summary":{"total":2,"aa":1,"aaLarge":0,"fail":1,"similarPairs":0}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ColorCheckResult parses schema, background, colors, pairwise, cvdBoundary and summary",
    colorCheckJson is { Schema: "sciark-colors@1", Background: "#ffffff", CvdBoundary: "仅按亮度对比度近似判断，不等同色觉障碍模拟。" }
        && colorCheckJson.Colors.Count == 2
        && colorCheckJson.Colors[0] is { Color: "#000000", Ratio: 21.0, Level: "AA" }
        && colorCheckJson.Colors[1] is { Color: "#cccccc", Level: "fail" }
        && colorCheckJson.Pairwise.FirstOrDefault() is { First: "#000000", Second: "#cccccc", Distinguishable: true, Note: "亮度差异明显" }
        && colorCheckJson.Summary is { Total: 2, Aa: 1, AaLarge: 0, Fail: 1, SimilarPairs: 0 },
    $"schema={colorCheckJson?.Schema} colors={colorCheckJson?.Colors.Count} fail={colorCheckJson?.Summary.Fail}");

Check("ColorCheckResult.ToReport maps the reusable contrast fields without schema",
    colorCheckJson?.ToReport() is { Background: "#ffffff" } report
        && report.Colors.Count == 2 && report.Pairwise.Count == 1
        && report.CvdBoundary.StartsWith("仅按", StringComparison.Ordinal)
        && report.Summary.Fail == 1);

var colorCheckEmpty = JsonSerializer.Deserialize<ColorCheckResult>(
    """{"schema":"sciark-colors@1","background":"#f5f5f5","colors":[],"pairwise":[],"summary":{}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("ColorCheckResult tolerates empty colors, pairwise and summary without cvdBoundary",
    colorCheckEmpty is { Colors.Count: 0, Pairwise.Count: 0, CvdBoundary: "", Background: "#f5f5f5" }
        && colorCheckEmpty.Summary.Total == 0);

var figureJson = JsonSerializer.Deserialize<FigureRecord>(
    """{"id":"fg1","projectId":"p1","draftId":"d1","figureKey":"fig1","title":"去除率随时间变化","kind":"chart","sourceData":"results.csv 第 4 行","evidenceCardIds":["ec1","ec2"],"materialId":"m1","parameters":{"bin":12,"metric":"removal"},"colors":["#1f6f5c","#d97706"],"notes":"单位：百分比","createdAt":"2026-12-20T08:00:00Z","updatedAt":"2026-12-20T08:05:00Z","contrast":{"background":"#ffffff","colors":[{"color":"#1f6f5c","ratio":5.8,"level":"AA"}],"pairwise":[],"cvdBoundary":"近似","summary":{"total":1,"aa":1,"aaLarge":0,"fail":0,"similarPairs":0}}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("FigureRecord parses provenance fields, parameters object and contrast",
    figureJson is { Id: "fg1", ProjectId: "p1", DraftId: "d1", FigureKey: "fig1", Title: "去除率随时间变化", Kind: "chart", MaterialId: "m1", Notes: "单位：百分比" }
        && figureJson.SourceData.StartsWith("results.csv", StringComparison.Ordinal)
        && figureJson.EvidenceCardIds.SequenceEqual(["ec1", "ec2"])
        && figureJson.Colors.SequenceEqual(["#1f6f5c", "#d97706"])
        && figureJson.Parameters.ValueKind == JsonValueKind.Object && figureJson.Parameters.GetProperty("bin").GetInt32() == 12
        && figureJson.Contrast is { Background: "#ffffff", Summary.Total: 1, Summary.Aa: 1 }
        && figureJson.Contrast.Colors.FirstOrDefault() is { Color: "#1f6f5c", Level: "AA" },
    $"id={figureJson?.Id} kind={figureJson?.Kind} keys={figureJson?.FigureKey} contrast={figureJson?.Contrast?.Summary.Total}");

var figureMinimal = JsonSerializer.Deserialize<FigureRecord>(
    """{"id":"fg2","projectId":"p1","figureKey":"tab1","kind":"table"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("FigureRecord tolerates absent lists, parameters and contrast",
    figureMinimal is { FigureKey: "tab1", Kind: "table" }
        && figureMinimal.EvidenceCardIds.Count == 0 && figureMinimal.Colors.Count == 0
        && figureMinimal.Parameters.ValueKind == JsonValueKind.Undefined
        && figureMinimal.Contrast.Colors.Count == 0 && figureMinimal.Contrast.Summary.Total == 0);

var figureSaveJson = JsonSerializer.Deserialize<FigureSaveResult>(
    """{"figure":{"id":"fg1","projectId":"p1","figureKey":"fig1","kind":"figure","contrast":{"background":"#ffffff"}}}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("FigureSaveResult parses figure envelope with tolerant contrast defaults",
    figureSaveJson?.Figure is { Id: "fg1", FigureKey: "fig1", Kind: "figure", Contrast.Background: "#ffffff" }
        && figureSaveJson.Figure.Contrast.Summary.Total == 0);

var figureListJson = JsonSerializer.Deserialize<FigureListResult>(
    """{"schema":"sciark-figures@1","projectId":"p1","draftId":"d1","figures":[{"id":"fg1","figureKey":"fig1"},{"id":"fg2","figureKey":"tab1"}]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("FigureListResult parses schema, project/draft scope and figures",
    figureListJson is { Schema: "sciark-figures@1", ProjectId: "p1", DraftId: "d1", Figures.Count: 2 }
        && figureListJson.Figures[1] is { Id: "fg2", FigureKey: "tab1" });

var figureWire = new FigureSaveRequest
{
    ProjectId = " p1 ",
    DraftId = " ",
    FigureKey = " fig1 ",
    Title = "标题",
    Kind = "chart",
    SourceData = "数据",
    EvidenceCardIds = [" ec1 ", " ", "ec2"],
    MaterialId = " ",
    Colors = [" #1f6f5c ", ""],
    Notes = " 备注 ",
}.ToWire();
Check("FigureSaveRequest.ToWire trims required fields and omits blank optionals",
    figureWire["projectId"] as string == "p1"
        && figureWire["figureKey"] as string == "fig1"
        && figureWire["title"] as string == "标题"
        && figureWire["kind"] as string == "chart"
        && figureWire["sourceData"] as string == "数据"
        && figureWire["notes"] as string == "备注"
        && figureWire.TryGetValue("evidenceCardIds", out var evidenceWire) && evidenceWire is string[] { Length: 2 } ids && ids[0] == "ec1" && ids[1] == "ec2"
        && figureWire.TryGetValue("colors", out var colorsWire) && colorsWire is string[] { Length: 1 } colorIds && colorIds[0] == "#1f6f5c"
        && !figureWire.ContainsKey("draftId") && !figureWire.ContainsKey("materialId")
        && !figureWire.ContainsKey("parameters"));

var figureWireParameters = new FigureSaveRequest
{
    ProjectId = "p1",
    FigureKey = "fig2",
    EvidenceCardIds = [],
    Colors = [],
    Parameters = JsonSerializer.SerializeToElement(new { bin = 12 }),
}.ToWire();
Check("FigureSaveRequest.ToWire sends explicit empty lists and object parameters",
    figureWireParameters.TryGetValue("evidenceCardIds", out var emptyEvidence) && emptyEvidence is string[] { Length: 0 }
        && figureWireParameters.TryGetValue("colors", out var emptyColors) && emptyColors is string[] { Length: 0 }
        && figureWireParameters.TryGetValue("parameters", out var parameterWire) && parameterWire is JsonElement { ValueKind: JsonValueKind.Object }
        && !figureWireParameters.ContainsKey("title"));

Check("FigureSaveRequest.ToWire validates required fields and object parameters",
    Throws<ArgumentException>(() => new FigureSaveRequest { ProjectId = " ", FigureKey = "f" }.ToWire())
        && Throws<ArgumentException>(() => new FigureSaveRequest { ProjectId = "p1", FigureKey = " " }.ToWire())
        && Throws<ArgumentException>(() => new FigureSaveRequest { ProjectId = "p1", FigureKey = "f", Parameters = JsonSerializer.SerializeToElement("text") }.ToWire()));

var preflightJson = JsonSerializer.Deserialize<PdfPreflightResult>(
    """{"schema":"sciark-pdf-preflight@1","projectId":"p1","paperId":"paper1","fileName":"probe.pdf","bytes":2048,"pages":2,"sha256":"0123456789abcdef","status":"warning","checks":[{"id":"pages","label":"页数","status":"pass","detail":"2 页"},{"id":"metadata","label":"元数据","status":"warn","detail":"缺少标题元数据"}],"metadata":{"title":"Probe PDF","author":"SciArk Probe","subject":"","creator":"probe","producer":"core"},"boundary":"预检只检查本机 PDF 结构，不替代出版方检查。"}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("PdfPreflightResult parses schema, file info, status, checks, metadata and boundary",
    preflightJson is { Schema: "sciark-pdf-preflight@1", ProjectId: "p1", PaperId: "paper1", FileName: "probe.pdf", Bytes: 2048, Pages: 2, Status: "warning" }
        && preflightJson.Sha256 == "0123456789abcdef"
        && preflightJson.Checks.Count == 2
        && preflightJson.Checks[0] is { Id: "pages", Label: "页数", Status: "pass", Detail: "2 页" }
        && preflightJson.Checks[1] is { Id: "metadata", Status: "warn" }
        && preflightJson.Metadata is { Title: "Probe PDF", Author: "SciArk Probe", Subject: "", Creator: "probe", Producer: "core" }
        && preflightJson.Boundary.StartsWith("预检只检查", StringComparison.Ordinal),
    $"status={preflightJson?.Status} checks={preflightJson?.Checks.Count} pages={preflightJson?.Pages}");

var preflightMinimal = JsonSerializer.Deserialize<PdfPreflightResult>(
    """{"schema":"sciark-pdf-preflight@1","projectId":"p1","paperId":"paper2","status":"failed","checks":[]}""",
    new JsonSerializerOptions { PropertyNameCaseInsensitive = true });
Check("PdfPreflightResult tolerates absent checks, metadata and boundary",
    preflightMinimal is { Status: "failed", Checks.Count: 0, Bytes: 0, Pages: 0, Sha256: "", Boundary: "" }
        && preflightMinimal.Metadata.Title == "" && preflightMinimal.Metadata.Author == "");

Check("audit client methods validate arguments before invoking the core",
    Throws<ArgumentException>(() => client.CreateReviewReport(" ", null, "json"))
        && Throws<ArgumentException>(() => client.CreateReviewReport("p1", null, " "))
        && Throws<ArgumentException>(() => client.ListReviewReports(" "))
        && Throws<ArgumentOutOfRangeException>(() => client.ListReviewReports("p1", 0))
        && Throws<ArgumentException>(() => client.GetReviewReport("p1", " "))
        && Throws<ArgumentException>(() => client.DeleteReviewReport(" ", "r1"))
        && Throws<ArgumentException>(() => client.RunStatcheck(""))
        && Throws<ArgumentOutOfRangeException>(() => client.RunStatcheck("p1", blockIndex: -1))
        && Throws<ArgumentException>(() => client.GetIntegrityReport(" "))
        && Throws<ArgumentNullException>(() => client.CheckFigureColors(null!))
        && Throws<ArgumentNullException>(() => client.SaveFigure(null!))
        && Throws<ArgumentException>(() => client.SaveFigure(new FigureSaveRequest { ProjectId = "p1", FigureKey = " " }))
        && Throws<ArgumentException>(() => client.ListFigures(" "))
        && Throws<ArgumentException>(() => client.GetFigure("p1", " "))
        && Throws<ArgumentException>(() => client.DeleteFigure("p1", ""))
        && Throws<ArgumentException>(() => client.PreflightPdf("p1", " ")));

var updateSettingsWire = JsonSerializer.Deserialize<UpdateSettings>(
    """{"manifestUrl":"  https://example.org/sciark-release.json  "}""", UpdateJson.Options);
Check("UpdateSettings trims manifestUrl for display and save",
    updateSettingsWire?.NormalizedManifestUrl == "https://example.org/sciark-release.json"
    && UpdateSettings.CreateDefault().NormalizedManifestUrl.Length == 0,
    $"url='{updateSettingsWire?.NormalizedManifestUrl}'");

var updateEnvelope = JsonSerializer.Deserialize<UpdateSettingsResult>(
    """{"settings":{"manifestUrl":""}}""", UpdateJson.Options);
Check("app.updateSettings envelope tolerates an unconfigured source",
    updateEnvelope?.Settings is { } emptyUpdateSettings && emptyUpdateSettings.NormalizedManifestUrl.Length == 0);

var updateCheck = JsonSerializer.Deserialize<UpdateCheckResult>(
    """
    {"current":"0.14.0","latest":"0.15.0","available":true,"channel":"stable",
     "notes":"更新检查首航","checkedAt":"2026-12-01T12:00:00Z",
     "asset":{"file":"SciArk-0.15.0-win-x64.zip","bytes":5242880,
              "sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}}
    """, UpdateJson.Options);
Check("app.checkUpdate maps the windows asset file/bytes/sha256",
    updateCheck is { Available: true, Channel: "stable", Asset: { Bytes: 5242880 } }
    && updateCheck.Asset.File == "SciArk-0.15.0-win-x64.zip"
    && updateCheck.Asset.Sha256?.Length == 64
    && updateCheck.Asset.SizeLabel == "5.0 MB",
    $"{updateCheck?.VersionLine} size={updateCheck?.Asset?.SizeLabel} notes='{updateCheck?.Notes}'");

var serverGivenUpdate = JsonSerializer.Deserialize<UpdateCheckResult>(
    """{"current":"0.15.0","latest":"0.15.0","available":true,"asset":null}""", UpdateJson.Options);
Check("available is server-given and never recomputed from the version pair",
    serverGivenUpdate is { Available: true }
    && serverGivenUpdate.VersionLine.StartsWith("有新版本", StringComparison.Ordinal),
    serverGivenUpdate?.VersionLine);

var noAssetUpdate = JsonSerializer.Deserialize<UpdateCheckResult>(
    """{"current":"0.15.0","latest":"0.15.0","available":false}""", UpdateJson.Options);
Check("app.checkUpdate without a platform asset is tolerated",
    noAssetUpdate is { Available: false, Asset: null, Channel: null }
    && noAssetUpdate.VersionLine == "已是最新：当前 0.15.0 · 清单 0.15.0",
    noAssetUpdate?.VersionLine);

var updateSettingsFull = JsonSerializer.Deserialize<UpdateSettings>(
    """{"manifestUrl":"","githubRepo":" CalciumSparks/SciArk ","autoCheck":false,"autoUpdate":false}""",
    UpdateJson.Options);
Check("UpdateSettings maps githubRepo, autoCheck and autoUpdate",
    updateSettingsFull?.NormalizedGithubRepo == "CalciumSparks/SciArk"
    && updateSettingsFull.AutoCheck == false
    && updateSettingsFull.AutoUpdate == false
    && updateSettingsFull.NormalizedManifestUrl.Length == 0,
    $"repo='{updateSettingsFull?.NormalizedGithubRepo}' autoCheck={updateSettingsFull?.AutoCheck} autoUpdate={updateSettingsFull?.AutoUpdate}");

var updateSettingsDefaults = JsonSerializer.Deserialize<UpdateSettings>(
    """{"manifestUrl":"https://example.org/sciark-release.json"}""", UpdateJson.Options);
Check("UpdateSettings defaults missing githubRepo/autoCheck/autoUpdate",
    updateSettingsDefaults is { AutoCheck: true, AutoUpdate: true }
    && updateSettingsDefaults.NormalizedGithubRepo.Length == 0,
    $"repo='{updateSettingsDefaults?.NormalizedGithubRepo}' autoCheck={updateSettingsDefaults?.AutoCheck} autoUpdate={updateSettingsDefaults?.AutoUpdate}");

Check("UpdateSettings.CreateDefault enables autoCheck and autoUpdate",
    UpdateSettings.CreateDefault() is { AutoCheck: true, AutoUpdate: true }
    && UpdateSettings.CreateDefault().NormalizedGithubRepo.Length == 0);

var githubUpdateCheck = JsonSerializer.Deserialize<UpdateCheckResult>(
    """
    {"current":"0.23.0","latest":"0.24.0","available":true,"channel":"stable",
     "notes":"GitHub Release 0.24.0","checkedAt":"2026-12-22T12:00:00Z",
     "source":"github","sourceNote":"已改用 GitHub Release 最新版本清单",
     "downloadUrl":"https://github.com/CalciumSparks/SciArk/releases/download/v0.24.0/SciArk-0.24.0-win-x64.zip",
     "releaseUrl":"https://github.com/CalciumSparks/SciArk/releases/tag/v0.24.0",
     "asset":{"file":"SciArk-0.24.0-win-x64.zip","bytes":4096,
              "sha256":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"}}
    """, UpdateJson.Options);
Check("app.checkUpdate maps GitHub Release source, downloadUrl, releaseUrl and sourceNote",
    githubUpdateCheck is { Available: true, Source: "github" }
    && githubUpdateCheck.DownloadUrl?.EndsWith("/SciArk-0.24.0-win-x64.zip", StringComparison.Ordinal) == true
    && githubUpdateCheck.ReleaseUrl == "https://github.com/CalciumSparks/SciArk/releases/tag/v0.24.0"
    && githubUpdateCheck.SourceNote?.Contains("GitHub Release", StringComparison.Ordinal) == true
    && githubUpdateCheck.Asset?.File == "SciArk-0.24.0-win-x64.zip",
    $"source={githubUpdateCheck?.Source} download={githubUpdateCheck?.DownloadUrl} release={githubUpdateCheck?.ReleaseUrl}");

var manifestSourceCheck = JsonSerializer.Deserialize<UpdateCheckResult>(
    """{"current":"0.23.0","latest":"0.23.0","available":false,"source":"manifest"}""", UpdateJson.Options);
Check("app.checkUpdate tolerates results without GitHub fields",
    manifestSourceCheck is { Available: false, Source: "manifest", DownloadUrl: null, ReleaseUrl: null, SourceNote: null });

var overlongUpdateUrl = new string('a', UpdateSettings.MaxManifestUrlLength + 1);
var overlongUrlRejected = Throws<ArgumentException>(() => client.SaveUpdateSettings(overlongUpdateUrl));
Check("saveUpdateSettings rejects a manifestUrl over 500 characters",
    overlongUrlRejected
    && Throws<ArgumentException>(() => client.CheckUpdate(overlongUpdateUrl))
    && Throws<ArgumentException>(() => client.SaveUpdateSettings(new UpdateSettingsRequest { ManifestUrl = overlongUpdateUrl })),
    overlongUrlRejected ? null : "no exception");

Console.WriteLine();
Console.WriteLine("0.24.0 update download rules");

Check("ValidateGithubRepo accepts owner/repo slugs and blank",
    UpdateDownloadRules.ValidateGithubRepo("CalciumSparks/SciArk") is null
    && UpdateDownloadRules.ValidateGithubRepo("owner/repo.js") is null
    && UpdateDownloadRules.ValidateGithubRepo("a-b_c/d.e") is null
    && UpdateDownloadRules.ValidateGithubRepo("") is null
    && UpdateDownloadRules.ValidateGithubRepo("   ") is null
    && UpdateDownloadRules.ValidateGithubRepo(null) is null);

var badRepos = new[]
{
    "noslash",
    "a/b/c",
    "/repo",
    "owner/",
    ".owner/repo",
    "owner/repo.",
    "owner/..",
    "owner/re po",
    new string('a', UpdateDownloadRules.MaxGithubRepoLength + 1)
};
Check("ValidateGithubRepo rejects malformed slugs",
    badRepos.All(repo => UpdateDownloadRules.ValidateGithubRepo(repo) is not null),
    string.Join("; ", badRepos.Where(repo => UpdateDownloadRules.ValidateGithubRepo(repo) is null)));

Check("IsAllowedDownloadUrl accepts HTTPS and loopback HTTP only",
    UpdateDownloadRules.IsAllowedDownloadUrl("https://github.com/CalciumSparks/SciArk/releases/download/v0.24.0/x.zip")
    && UpdateDownloadRules.IsAllowedDownloadUrl("http://localhost:8080/x.zip")
    && UpdateDownloadRules.IsAllowedDownloadUrl("http://127.0.0.1:8080/x.zip")
    && UpdateDownloadRules.IsAllowedDownloadUrl("http://[::1]:8080/x.zip")
    && !UpdateDownloadRules.IsAllowedDownloadUrl("http://example.com/x.zip")
    && !UpdateDownloadRules.IsAllowedDownloadUrl("http://192.168.1.10/x.zip")
    && !UpdateDownloadRules.IsAllowedDownloadUrl("ftp://example.com/x.zip")
    && !UpdateDownloadRules.IsAllowedDownloadUrl("https://user:secret@github.com/x.zip")
    && !UpdateDownloadRules.IsAllowedDownloadUrl("https://")
    && !UpdateDownloadRules.IsAllowedDownloadUrl("")
    && !UpdateDownloadRules.IsAllowedDownloadUrl(null));

Check("ValidateAssetFileName accepts zip names and rejects traversal",
    UpdateDownloadRules.ValidateAssetFileName("SciArk-0.24.0-win-x64.zip") is null
    && UpdateDownloadRules.ValidateAssetFileName("SciArk-0.24.0-win-x64.ZIP") is null
    && UpdateDownloadRules.ValidateAssetFileName("SciArk-0.24.0-win-x64.zip", "windows") is null
    && UpdateDownloadRules.ValidateAssetFileName("notes.txt") is not null
    && UpdateDownloadRules.ValidateAssetFileName("../evil.zip") is not null
    && UpdateDownloadRules.ValidateAssetFileName("a/b.zip") is not null
    && UpdateDownloadRules.ValidateAssetFileName("a\\b.zip") is not null
    && UpdateDownloadRules.ValidateAssetFileName("C:evil.zip") is not null
    && UpdateDownloadRules.ValidateAssetFileName("bad\nname.zip") is not null
    && UpdateDownloadRules.ValidateAssetFileName("") is not null
    && UpdateDownloadRules.ValidateAssetFileName(new string('a', 197) + ".zip") is not null
    && UpdateDownloadRules.ValidateAssetFileName(null) is not null);

Check("NormalizeSha256 lowercases and rejects malformed values",
    UpdateDownloadRules.NormalizeSha256("0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF")
        == "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
    && UpdateDownloadRules.NormalizeSha256("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde") is null
    && UpdateDownloadRules.NormalizeSha256(new string('g', 64)) is null
    && UpdateDownloadRules.NormalizeSha256(null) is null);

Check("SafeVersionDirectory keeps SemVer and neutralizes path characters",
    UpdateDownloadRules.SafeVersionDirectory("0.24.0") == "0.24.0"
    && UpdateDownloadRules.SafeVersionDirectory("0.24.0-rc.1") == "0.24.0-rc.1"
    && UpdateDownloadRules.SafeVersionDirectory("../evil") is { } safeEvil
    && !safeEvil.Contains('/') && !safeEvil.Contains('\\') && !safeEvil.StartsWith('.')
    && UpdateDownloadRules.SafeVersionDirectory("...") == "unknown"
    && UpdateDownloadRules.SafeVersionDirectory("") == "unknown");

var insideRoot = Path.Combine(Path.GetTempPath(), "sciark-inside-root");
Check("IsInside enforces directory boundaries after normalization",
    UpdateDownloadRules.IsInside(insideRoot, Path.Combine(insideRoot, "0.24.0", "app", "SciArk.WinUI.exe"))
    && UpdateDownloadRules.IsInside(insideRoot, insideRoot)
    && !UpdateDownloadRules.IsInside(insideRoot, insideRoot + "-evil")
    && !UpdateDownloadRules.IsInside(insideRoot, Path.Combine(insideRoot, "..", "escape", "x.txt"))
    && !UpdateDownloadRules.IsInside(insideRoot, Path.Combine(Path.GetTempPath(), "other", "x.txt"))
    && !UpdateDownloadRules.IsInside("", insideRoot));

Console.WriteLine();
Console.WriteLine("0.24.0 verified download and staging (loopback only)");

var updateProbeRoot = Path.Combine(AppContext.BaseDirectory, "probe-scratch", "update-probe-" + Guid.NewGuid().ToString("N")[..8]);
Directory.CreateDirectory(updateProbeRoot);
var previousUpdateDir = Environment.GetEnvironmentVariable(UpdateStaging.UpdateDirectoryVariable);
Environment.SetEnvironmentVariable(UpdateStaging.UpdateDirectoryVariable, updateProbeRoot);

static bool ThrowsUpdate(Action action) => Throws<UpdateDownloadException>(action);

static string ServeOnce(byte[] body, out TcpListener listener)
{
    var local = new TcpListener(IPAddress.Loopback, 0);
    local.Start();
    var port = ((IPEndPoint)local.LocalEndpoint).Port;
    var thread = new Thread(() =>
    {
        try
        {
            using var client = local.AcceptTcpClient();
            using var stream = client.GetStream();
            var buffer = new byte[4096];
            var seen = 0;
            while (seen < buffer.Length)
            {
                var read = stream.Read(buffer, seen, buffer.Length - seen);
                if (read <= 0)
                {
                    break;
                }

                seen += read;
                if (Encoding.ASCII.GetString(buffer, 0, seen).Contains("\r\n\r\n", StringComparison.Ordinal))
                {
                    break;
                }
            }

            var header = Encoding.ASCII.GetBytes(
                $"HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
            stream.Write(header, 0, header.Length);
            stream.Write(body, 0, body.Length);
            stream.Flush();
        }
        catch (Exception)
        {
            // The client may close early on failure checks; nothing to report.
        }
        finally
        {
            try
            {
                local.Stop();
            }
            catch (Exception)
            {
            }
        }
    })
    {
        IsBackground = true
    };
    thread.Start();
    listener = local;
    return $"http://127.0.0.1:{port}/SciArk-probe-win-x64.zip";
}

static byte[] BuildProbeZip(params (string Name, string Content)[] entries)
{
    using var memory = new MemoryStream();
    using (var archive = new ZipArchive(memory, ZipArchiveMode.Create, leaveOpen: true))
    {
        foreach (var (name, content) in entries)
        {
            var entry = archive.CreateEntry(name);
            using var stream = entry.Open();
            var bytes = Encoding.UTF8.GetBytes(content);
            stream.Write(bytes, 0, bytes.Length);
        }
    }

    return memory.ToArray();
}

try
{
    var payload = Encoding.UTF8.GetBytes("hello update package payload");
    var payloadSha = Convert.ToHexStringLower(SHA256.HashData(payload));
    var goodTarget = Path.Combine(updateProbeRoot, "download", "SciArk-probe-win-x64.zip");
    var goodUrl = ServeOnce(payload, out _);
    var progressStages = new List<string>();
    var progress = new SyncProgress<UpdateDownloadProgress>(item => progressStages.Add(item.Stage));
    var downloadResult = UpdateDownloader.DownloadAndVerifyAsync(
            goodUrl, payload.Length, payloadSha, goodTarget, progress)
        .GetAwaiter()
        .GetResult();
    Check("UpdateDownloader downloads, verifies and moves the asset into place",
        downloadResult.Path == Path.GetFullPath(goodTarget)
        && downloadResult.Bytes == payload.Length
        && downloadResult.Sha256 == payloadSha
        && downloadResult.FileName == "SciArk-probe-win-x64.zip"
        && File.Exists(goodTarget)
        && !File.Exists(goodTarget + ".part")
        && File.ReadAllBytes(goodTarget).SequenceEqual(payload)
        && progressStages.Contains("verified"),
        $"path={downloadResult.Path} bytes={downloadResult.Bytes} stages={string.Join(",", progressStages)}");
    Check("IsVerifiedFile accepts the verified target and rejects mismatches",
        UpdateDownloader.IsVerifiedFile(goodTarget, payload.Length, payloadSha)
        && UpdateDownloader.IsVerifiedFile(goodTarget, payload.Length, payloadSha.ToUpperInvariant())
        && !UpdateDownloader.IsVerifiedFile(goodTarget, payload.Length + 1, payloadSha)
        && !UpdateDownloader.IsVerifiedFile(goodTarget, payload.Length, new string('0', 64))
        && !UpdateDownloader.IsVerifiedFile(Path.Combine(updateProbeRoot, "missing.zip"), payload.Length, payloadSha));

    var badTarget = Path.Combine(updateProbeRoot, "download", "SciArk-bad-win-x64.zip");
    var badUrl = ServeOnce(payload, out _);
    var mismatchSha = new string('0', 64);
    var shaMismatchRejected = ThrowsUpdate(() =>
        UpdateDownloader.DownloadAndVerifyAsync(badUrl, payload.Length, mismatchSha, badTarget).GetAwaiter().GetResult());
    Check("UpdateDownloader rejects a SHA-256 mismatch and discards the download",
        shaMismatchRejected && !File.Exists(badTarget) && !File.Exists(badTarget + ".part"));

    var sizeTarget = Path.Combine(updateProbeRoot, "download", "SciArk-size-win-x64.zip");
    var sizeUrl = ServeOnce(payload, out _);
    var sizeMismatchRejected = ThrowsUpdate(() =>
        UpdateDownloader.DownloadAndVerifyAsync(sizeUrl, payload.Length + 5, payloadSha, sizeTarget).GetAwaiter().GetResult());
    Check("UpdateDownloader rejects a size mismatch and discards the download",
        sizeMismatchRejected && !File.Exists(sizeTarget) && !File.Exists(sizeTarget + ".part"));

    Check("UpdateDownloader rejects disallowed URLs before any network access",
        ThrowsUpdate(() => UpdateDownloader.DownloadAndVerifyAsync(
            "http://example.com/up.zip", payload.Length, payloadSha, sizeTarget).GetAwaiter().GetResult())
        && ThrowsUpdate(() => UpdateDownloader.DownloadAndVerifyAsync(
            "https://github.com/CalciumSparks/SciArk/releases/latest/download/manifest.json",
            payload.Length, payloadSha, sizeTarget).GetAwaiter().GetResult())
        && ThrowsUpdate(() => UpdateDownloader.DownloadAndVerifyAsync(
            goodUrl, payload.Length, payloadSha, Path.Combine(updateProbeRoot, "download", "../escape.zip")).GetAwaiter().GetResult()));

    // Staging: staged target path, safe extraction, required files, ready/applied markers.
    var version = "0.24.0";
    var stagedTarget = UpdateStaging.TargetPath(version, "SciArk-0.24.0-win-x64.zip");
    Check("UpdateStaging.TargetPath stages under <root>/<version>/<file>",
        UpdateDownloadRules.IsInside(updateProbeRoot, stagedTarget)
        && Path.GetFileName(stagedTarget) == "SciArk-0.24.0-win-x64.zip"
        && Path.GetFileName(Path.GetDirectoryName(stagedTarget)) == version,
        stagedTarget);

    var completeZip = Path.Combine(updateProbeRoot, "complete.zip");
    var completeZipBytes = BuildProbeZip(
        ("SciArk.WinUI.exe", "stub exe"),
        ("SciArk.WinUI.pri", "stub pri"),
        ("sciark_core.dll", "stub dll"),
        ("SciArk.WinUI.deps.json", "{}"),
        ("SciArk.WinUI.runtimeconfig.json", "{}"),
        ("Assets/nested.txt", "nested"));
    File.WriteAllBytes(completeZip, completeZipBytes);
    var extractionRoot = Path.Combine(updateProbeRoot, "extract");
    var ready = UpdateStaging.ExtractVerifiedZip(completeZip, version, extractionRoot);
    var readyFile = Path.Combine(extractionRoot, version, UpdateStaging.ReadyFileName);
    Check("ExtractVerifiedZip extracts required files, writes update-ready.json and returns exePath",
        ready.Version == version
        && File.Exists(ready.ExePath)
        && File.Exists(Path.Combine(ready.AppDir, "sciark_core.dll"))
        && File.Exists(Path.Combine(ready.AppDir, "Assets", "nested.txt"))
        && File.Exists(readyFile)
        && UpdateDownloadRules.IsInside(extractionRoot, ready.AppDir)
        && UpdateStaging.ReadReadyInfo(version, extractionRoot) is { } reread
        && reread.ExePath == ready.ExePath,
        $"exe={ready.ExePath} appDir={ready.AppDir}");

    var wrongShaRejected = ThrowsUpdate(() =>
        UpdateStaging.ExtractVerifiedZip(completeZip, "0.24.0-sha", extractionRoot, new string('0', 64)));
    Check("ExtractVerifiedZip rejects a zip whose SHA-256 differs from the verified digest",
        wrongShaRejected && !Directory.Exists(Path.Combine(extractionRoot, "0.24.0-sha", UpdateStaging.AppFolderName)));

    var unsafeZip = Path.Combine(updateProbeRoot, "unsafe.zip");
    File.WriteAllBytes(unsafeZip, BuildProbeZip(
        ("SciArk.WinUI.exe", "stub exe"),
        ("../evil.txt", "escape"),
        ("SciArk.WinUI.pri", "stub pri"),
        ("sciark_core.dll", "stub dll"),
        ("SciArk.WinUI.deps.json", "{}"),
        ("SciArk.WinUI.runtimeconfig.json", "{}")));
    var unsafeRoot = Path.Combine(updateProbeRoot, "extract-unsafe");
    var unsafeRejected = ThrowsUpdate(() => UpdateStaging.ExtractVerifiedZip(unsafeZip, "9.9.9", unsafeRoot));
    Check("ExtractVerifiedZip rejects zip entries that escape the app directory",
        unsafeRejected
        && !File.Exists(Path.Combine(updateProbeRoot, "evil.txt"))
        && !File.Exists(Path.Combine(unsafeRoot, "evil.txt"))
        && !Directory.Exists(Path.Combine(unsafeRoot, "9.9.9", UpdateStaging.AppFolderName)));

    var missingZip = Path.Combine(updateProbeRoot, "missing.zip");
    File.WriteAllBytes(missingZip, BuildProbeZip(("SciArk.WinUI.exe", "stub exe")));
    var missingRejected = ThrowsUpdate(() =>
        UpdateStaging.ExtractVerifiedZip(missingZip, "0.25.0", Path.Combine(updateProbeRoot, "extract-missing")));
    Check("ExtractVerifiedZip rejects a zip missing required packaged files",
        missingRejected, "missing required files were not rejected");

    Check("IsRunningFromZipExtraction detects staging folders only",
        UpdateStaging.IsRunningFromZipExtraction(ready.AppDir, extractionRoot)
        && UpdateStaging.IsRunningFromZipExtraction(Path.Combine(extractionRoot, version), extractionRoot)
        && !UpdateStaging.IsRunningFromZipExtraction(extractionRoot, extractionRoot)
        && !UpdateStaging.IsRunningFromZipExtraction(Path.Combine(updateProbeRoot, "app"), extractionRoot));

    var appliedWritten = UpdateStaging.TryWriteAppliedMarker(version, DateTimeOffset.UtcNow, out var appliedError);
    Check("applied marker round-trips under the update root",
        appliedWritten
        && File.Exists(Path.Combine(updateProbeRoot, UpdateStaging.AppliedFileName))
        && UpdateStaging.ReadAppliedMarker() is { Version: "0.24.0" },
        appliedError ?? "marker missing");

    // Default rules object: IsVerifiedFile tolerates a missing path and bad digest.
    Check("UpdateDownloadResult defaults are non-null strings",
        new UpdateDownloadResult() is { Path: "", Sha256: "", Version: "", FileName: "" }
        && new UpdateDownloadProgress().Stage == string.Empty);
    _ = payloadSha;
}
finally
{
    Environment.SetEnvironmentVariable(UpdateStaging.UpdateDirectoryVariable, previousUpdateDir);
    try
    {
        Directory.Delete(updateProbeRoot, recursive: true);
    }
    catch (Exception)
    {
        // best effort cleanup
    }
}

var preferenceRoot = Path.Combine(AppContext.BaseDirectory, "probe-preference");
Directory.CreateDirectory(preferenceRoot);
var savedDataDir = Environment.GetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable);
var savedDbPath = Environment.GetEnvironmentVariable(DataDirectoryPreference.DatabasePathVariable);
try
{
    Check("writable directory passes validation",
        DataDirectoryPreference.TryValidateWritable(preferenceRoot, out var validationError), validationError);

    var regularFile = Path.Combine(preferenceRoot, "regular-file.txt");
    File.WriteAllText(regularFile, "x");
    Check("regular file fails writable validation",
        !DataDirectoryPreference.TryValidateWritable(regularFile, out _));

    DataDirectoryPreference.Apply(preferenceRoot);
    var target = DataDirectoryPreference.DescribeCurrentTarget();
    Check("apply routes the core at the chosen directory",
        string.Equals(Path.GetFullPath(target.DataDir), Path.GetFullPath(preferenceRoot), StringComparison.OrdinalIgnoreCase),
        target.DataDir);
    Check("apply clears an explicit database path",
        string.IsNullOrEmpty(Environment.GetEnvironmentVariable(DataDirectoryPreference.DatabasePathVariable)));

    DataDirectoryPreference.ResetEnvironment();
    Check("reset clears the data-dir override",
        string.IsNullOrEmpty(Environment.GetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable)));

    // The reset above only exercises the preference layer. Restore the data directory the
    // caller asked for so later checks (the opt-in import→list round-trip) still target it
    // instead of silently falling back to the default directory.
    if (!string.IsNullOrWhiteSpace(requestedDataDir))
    {
        DataDirectoryPreference.Apply(requestedDataDir);
    }
}
finally
{
    Environment.SetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable, savedDataDir);
    Environment.SetEnvironmentVariable(DataDirectoryPreference.DatabasePathVariable, savedDbPath);
    try
    {
        Directory.Delete(preferenceRoot, recursive: true);
    }
    catch (IOException)
    {
        // best effort
    }
}

// ---------------------------------------------------------------------------------------------
// Phase 6 (0.29.0) onboarding rules, layout breakpoints and optional rerank fallback:
// offline logic checks (no network, no core calls).
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("0.29.0 onboarding, layout & rerank rules");

var onboardingSteps = OnboardingRules.Steps;
Check("OnboardingSteps has 6 steps with unique ids and targets in route order",
    onboardingSteps.Count == 6
        && onboardingSteps.Select(step => step.Id).Distinct(StringComparer.Ordinal).Count() == 6
        && onboardingSteps.All(step => step.Number.Length == 2 && step.Title.Length > 0 && step.Description.Length > 0 && step.ActionLabel.Length > 0 && step.Target.Length > 0)
        && string.Join(",", onboardingSteps.Select(step => step.Target)) == "models,discover,discover,read,synthesize,write",
    string.Join(",", onboardingSteps.Select(step => step.Id)));
Check("Onboarding privacy line states local-only keys and no manuscript upload",
    OnboardingRules.PrivacyLine.Contains("本机凭据存储", StringComparison.Ordinal)
        && OnboardingRules.PrivacyLine.Contains("不会上传文稿", StringComparison.Ordinal));
Check("Onboarding model step copy mentions TokenDance, BYOK, local CLI and local ONNX",
    onboardingSteps[0].Description.Contains("TokenDance", StringComparison.Ordinal)
        && onboardingSteps[0].Description.Contains("BYOK", StringComparison.Ordinal)
        && onboardingSteps[0].Description.Contains("本地 CLI", StringComparison.Ordinal)
        && onboardingSteps[0].Description.Contains("Claude Code", StringComparison.Ordinal)
        && onboardingSteps[0].Description.Contains("Codex", StringComparison.Ordinal)
        && onboardingSteps[0].Description.Contains("ONNX", StringComparison.Ordinal)
        && onboardingSteps[0].Description.Contains("本机", StringComparison.Ordinal),
    onboardingSteps[0].Description);

var onboardingEmpty = OnboardingRules.ComputeProgress(new OnboardingFacts());
Check("Onboarding empty facts: 0/6 complete, next target is models, nothing guessed",
    onboardingEmpty is { Completed: 0, Total: 6, AllComplete: false, NextStepIndex: 0, NextTarget: "models" }
        && onboardingEmpty.StepCompletion.Count == 6
        && onboardingEmpty.StepCompletion.All(done => !done),
    $"completed={onboardingEmpty.Completed}/{onboardingEmpty.Total} next={onboardingEmpty.NextTarget}");
var onboardingUnknown = OnboardingRules.ComputeProgress(new OnboardingFacts
{
    ProfilesCount = 3, PapersTotal = 7, EvidenceCount = 4, ClaimsCount = 2, SuggestionsCount = 5,
    AcceptedSuggestionsCount = 1, HasDraft = true, ReviewCompleted = true,
});
Check("Onboarding unknown facts with stray counts never count as complete",
    onboardingUnknown is { Completed: 0, NextTarget: "models" } && onboardingUnknown.StepCompletion.All(done => !done),
    $"completed={onboardingUnknown.Completed} next={onboardingUnknown.NextTarget}");

var onboardingModels = OnboardingRules.ComputeProgress(new OnboardingFacts { ProfilesKnown = true, ProfilesCount = 1 });
Check("Onboarding step 1 completes with a profile and jumps to discover",
    onboardingModels is { Completed: 1, NextTarget: "discover" } && onboardingModels.StepCompletion[0] && !onboardingModels.StepCompletion[1],
    $"completed={onboardingModels.Completed} next={onboardingModels.NextTarget}");
var onboardingModelsEnabled = OnboardingRules.ComputeProgress(new OnboardingFacts { ProfilesKnown = true, ProfilesCount = 2, HasEnabledProfile = true });
Check("Onboarding step 1 also completes via enabled profile flag",
    onboardingModelsEnabled.Completed == 1 && onboardingModelsEnabled.StepCompletion[0]);
var onboardingPapers = OnboardingRules.ComputeProgress(new OnboardingFacts { ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 3 });
Check("Onboarding papers complete steps 2 and 3, next target read",
    onboardingPapers is { Completed: 3, NextTarget: "read", NextStepIndex: 3 }
        && onboardingPapers.StepCompletion[1] && onboardingPapers.StepCompletion[2]
        && !onboardingPapers.StepCompletion[3],
    $"completed={onboardingPapers.Completed} next={onboardingPapers.NextTarget}");
var onboardingEvidence = OnboardingRules.ComputeProgress(new OnboardingFacts { ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 3, EvidenceKnown = true, EvidenceCount = 2 });
Check("Onboarding evidence completes step 4, next target synthesize",
    onboardingEvidence is { Completed: 4, NextTarget: "synthesize" },
    $"completed={onboardingEvidence.Completed} next={onboardingEvidence.NextTarget}");
var onboardingEvidenceActiveOnly = OnboardingRules.ComputeProgress(new OnboardingFacts
{ ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 1, EvidenceKnown = true, ActiveEvidenceCount = 1 });
Check("Onboarding active evidence count also completes step 4",
    onboardingEvidenceActiveOnly.StepCompletion[3] && onboardingEvidenceActiveOnly.Completed == 4);
var onboardingClaims = OnboardingRules.ComputeProgress(new OnboardingFacts
{ ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 3, EvidenceKnown = true, EvidenceCount = 2, ClaimsKnown = true, ClaimsCount = 1 });
Check("Onboarding claims complete step 5, next target write",
    onboardingClaims is { Completed: 5, NextTarget: "write" } && onboardingClaims.StepCompletion[4],
    $"completed={onboardingClaims.Completed} next={onboardingClaims.NextTarget}");
var onboardingSuggestions = OnboardingRules.ComputeProgress(new OnboardingFacts
{ ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 3, EvidenceKnown = true, EvidenceCount = 2, SuggestionsKnown = true, SuggestionsCount = 1 });
Check("Onboarding pending suggestions also complete step 5",
    onboardingSuggestions.StepCompletion[4] && onboardingSuggestions.Completed == 5);
var onboardingReview = OnboardingRules.ComputeProgress(new OnboardingFacts
{ ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 3, EvidenceKnown = true, EvidenceCount = 2, ClaimsKnown = true, ClaimsCount = 1, ReviewKnown = true, ReviewCompleted = true });
Check("Onboarding review completes all 6 steps with nextTarget null",
    onboardingReview is { Completed: 6, Total: 6, AllComplete: true, NextTarget: null, NextTitle: null }
        && onboardingReview.StepCompletion.All(done => done),
    $"completed={onboardingReview.Completed}/{onboardingReview.Total} next={onboardingReview.NextTarget}");
var onboardingAccepted = OnboardingRules.ComputeProgress(new OnboardingFacts
{ ProfilesKnown = true, ProfilesCount = 1, PapersKnown = true, PapersTotal = 3, EvidenceKnown = true, EvidenceCount = 2, SuggestionsKnown = true, SuggestionsCount = 2, AcceptedSuggestionsCount = 1 });
Check("Onboarding accepted suggestion completes step 6",
    onboardingAccepted is { Completed: 6, NextTarget: null } && onboardingAccepted.StepCompletion[5],
    $"completed={onboardingAccepted.Completed} next={onboardingAccepted.NextTarget}");

var onboardingRoot = Path.Combine(AppContext.BaseDirectory, "probe-onboarding", Guid.NewGuid().ToString("N"));
var previousOnboardingDir = Environment.GetEnvironmentVariable(OnboardingState.DirectoryVariable);
var previousDataDirForOnboarding = Environment.GetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable);
try
{
    Environment.SetEnvironmentVariable(OnboardingState.DirectoryVariable, onboardingRoot);
    Check("OnboardingState resolves the override directory and onboarding.json path",
        string.Equals(Path.GetFullPath(OnboardingState.ResolveFilePath()), Path.GetFullPath(Path.Combine(onboardingRoot, "onboarding.json")), StringComparison.OrdinalIgnoreCase));

    var missingState = OnboardingState.Load();
    Check("OnboardingState missing file loads as not dismissed",
        missingState is { Dismissed: false, UpdatedAt: "" });

    var savedOnboarding = OnboardingState.TrySetDismissed(true, dataDirOverride: null, out var dismissedState, out var onboardingSaveError);
    Check("OnboardingState TrySetDismissed writes { dismissed: true, updatedAt } JSON",
        savedOnboarding
            && File.Exists(Path.Combine(onboardingRoot, "onboarding.json"))
            && dismissedState.Dismissed
            && dismissedState.UpdatedAt.Length > 0
            && File.ReadAllText(Path.Combine(onboardingRoot, "onboarding.json")).Contains("\"dismissed\": true", StringComparison.Ordinal),
        onboardingSaveError ?? "file missing");
    var reloadedOnboarding = OnboardingState.Load();
    Check("OnboardingState load round-trips dismissed and updatedAt",
        reloadedOnboarding.Dismissed
            && reloadedOnboarding.UpdatedAt == dismissedState.UpdatedAt,
        $"dismissed={reloadedOnboarding.Dismissed} updatedAt='{reloadedOnboarding.UpdatedAt}'");

    var reopenSaved = OnboardingState.TrySetDismissed(false, dataDirOverride: null, out var reopenedState, out var reopenError);
    Check("OnboardingState TrySetDismissed(false) persists re-enabled guide",
        reopenSaved && !OnboardingState.Load().Dismissed && reopenedState.UpdatedAt.Length > 0,
        reopenError ?? "still dismissed");

    File.WriteAllText(Path.Combine(onboardingRoot, "onboarding.json"), "{ not valid json");
    var corruptOnboarding = OnboardingState.Load();
    Check("OnboardingState tolerates malformed JSON with default state",
        corruptOnboarding is { Dismissed: false, UpdatedAt: "" });
    File.WriteAllText(Path.Combine(onboardingRoot, "onboarding.json"), "null");
    Check("OnboardingState tolerates null JSON with default state",
        OnboardingState.Load().Dismissed == false);

    var explicitDir = Path.Combine(onboardingRoot, "explicit-data");
    var onboardingExplicitPath = Path.Combine(explicitDir, "onboarding.json");
    Environment.SetEnvironmentVariable(OnboardingState.DirectoryVariable, null);
    var savedExplicit = OnboardingState.TrySave(new OnboardingState { Dismissed = true, UpdatedAt = "2026-12-23T00:00:00Z" }, explicitDir, out var explicitError);
    Check("OnboardingState explicit dataDir override stores under that directory",
        savedExplicit && File.Exists(onboardingExplicitPath) && OnboardingState.Load(explicitDir).UpdatedAt == "2026-12-23T00:00:00Z",
        explicitError ?? "not written");
    Environment.SetEnvironmentVariable(OnboardingState.DirectoryVariable, onboardingRoot);
}
finally
{
    Environment.SetEnvironmentVariable(OnboardingState.DirectoryVariable, previousOnboardingDir);
    Environment.SetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable, previousDataDirForOnboarding);
    try
    {
        if (Directory.Exists(onboardingRoot)) Directory.Delete(onboardingRoot, recursive: true);
    }
    catch (Exception)
    {
        // best effort cleanup
    }
}

var previousDataDirForFallback = Environment.GetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable);
var previousOnboardingDirForFallback = Environment.GetEnvironmentVariable(OnboardingState.DirectoryVariable);
try
{
    Environment.SetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable, null);
    Environment.SetEnvironmentVariable(OnboardingState.DirectoryVariable, null);
    Check("OnboardingState default directory falls back to %LOCALAPPDATA%\\SciArk when no override is set",
        string.Equals(
            Path.GetFullPath(OnboardingState.ResolveDirectory(dataDirOverride: null)),
            Path.GetFullPath(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "SciArk")),
            StringComparison.OrdinalIgnoreCase),
        OnboardingState.ResolveDirectory(dataDirOverride: null));
    Environment.SetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable, Path.Combine(Path.GetTempPath(), "sciark-onboarding-data"));
    Check("OnboardingState follows SCIARK_DATA_DIR when set",
        string.Equals(
            Path.GetFullPath(OnboardingState.ResolveDirectory(dataDirOverride: null)),
            Path.GetFullPath(Path.Combine(Path.GetTempPath(), "sciark-onboarding-data")),
            StringComparison.OrdinalIgnoreCase),
        OnboardingState.ResolveDirectory(dataDirOverride: null));
}
finally
{
    Environment.SetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable, previousDataDirForFallback);
    Environment.SetEnvironmentVariable(OnboardingState.DirectoryVariable, previousOnboardingDirForFallback);
}

Check("LayoutRules rail width maps 1100+→232, 860..1099→184, <860→72",
    LayoutRules.RailWidth(1400) == 232
        && LayoutRules.RailWidth(1100) == 232
        && LayoutRules.RailWidth(1099) == 184
        && LayoutRules.RailWidth(860) == 184
        && LayoutRules.RailWidth(859) == 72
        && LayoutRules.RailWidth(600) == 72
        && LayoutRules.RailWidth(0) == 72,
    $"1400={LayoutRules.RailWidth(1400)} 1099={LayoutRules.RailWidth(1099)} 860={LayoutRules.RailWidth(860)} 859={LayoutRules.RailWidth(859)}");
Check("LayoutRules narrow flag and label visibility agree at breakpoints",
    LayoutRules.IsNarrow(859) && !LayoutRules.IsNarrow(860) && !LayoutRules.IsNarrow(1100)
        && !LayoutRules.ShowRailLabels(859) && LayoutRules.ShowRailLabels(860) && LayoutRules.ShowRailLabels(1100));
Check("LayoutRules handles NaN/Infinity and narrow copilot width",
    LayoutRules.RailWidth(double.NaN) == 232
        && LayoutRules.RailWidth(double.PositiveInfinity) == 232
        && LayoutRules.CopilotWidthFor(double.NaN) == 340
        && LayoutRules.CopilotWidthFor(1000) == 340
        && LayoutRules.CopilotWidthFor(800) == 320);

var rerankStatus = LocalRerank.GetRerankPackStatus();
Check("LocalRerank status is pending-pin and never claims installed",
    rerankStatus.Id == "bge-reranker-v2-m3"
        && rerankStatus.State == "pending-pin"
        && !rerankStatus.Installed
        && !rerankStatus.Verified
        && rerankStatus.ModelId == "bge-reranker-v2-m3"
        && rerankStatus.TotalBytes == 0
        && rerankStatus.Files.Count == 0
        && rerankStatus.DisplayName.Contains("bge-reranker-v2-m3", StringComparison.Ordinal)
        && rerankStatus.DisplayName.Contains("尚未固定文件哈希", StringComparison.Ordinal)
        && rerankStatus.Detail.Contains("SHA-256", StringComparison.Ordinal)
        && rerankStatus.Detail.Contains("回退", StringComparison.Ordinal)
        && rerankStatus.Detail.Contains("暂未交付下载", StringComparison.Ordinal),
    $"state={rerankStatus.State} installed={rerankStatus.Installed} detail={rerankStatus.Detail}");

var embeddingStatuses = LocalModelPacks.ListStatuses();
Check("LocalModelPacks.ListStatuses still lists only the pinned embedding pack",
    embeddingStatuses.Count == 1
        && embeddingStatuses[0].Id == LocalModelPacks.EmbeddingPackId
        && embeddingStatuses.All(item => item.Id != LocalRerank.PackId)
        && embeddingStatuses[0].DisplayName.Contains("嵌入模型", StringComparison.Ordinal),
    string.Join(",", embeddingStatuses.Select(item => $"{item.Id}:{item.DisplayName}")));

var rerankCandidates = new[]
{
    "Microplastics settle faster in estuarine sediment",
    "Sedimentation rates of microplastics in rivers",
    "Unrelated literature about urban housing",
    "microplastics microplastics microplastics sediment",
};
var rerankFirst = LocalRerank.RerankCandidates("microplastics sediment", rerankCandidates, topK: 10);
var rerankSecond = LocalRerank.RerankCandidates("microplastics sediment", rerankCandidates, topK: 10);
Check("LocalRerank lexical fallback is deterministic and reports fallback fields",
    !rerankFirst.UsedModel
        && rerankFirst.ModelId == "lexical-fallback"
        && rerankFirst.FallbackReason == "optional rerank pack pending pinned SHA-256; lexical fallback used"
        && rerankFirst.Items.Count == rerankCandidates.Length
        && rerankFirst.Items.Select(item => item.Index).SequenceEqual(rerankSecond.Items.Select(item => item.Index))
        && rerankFirst.Items.Select(item => item.Score).SequenceEqual(rerankSecond.Items.Select(item => item.Score)),
    $"usedModel={rerankFirst.UsedModel} model={rerankFirst.ModelId} reason={rerankFirst.FallbackReason}");
Check("LocalRerank orders matching candidates above the unrelated one with original indices",
    rerankFirst.Items[^1].Index == 2
        && rerankFirst.Items[0].Score > 0
        && rerankFirst.Items.All(item => item.Text == rerankCandidates[item.Index])
        && rerankFirst.Items.Zip(rerankFirst.Items.Skip(1), (a, b) => a.Score >= b.Score).All(ok => ok),
    string.Join(";", rerankFirst.Items.Select(item => $"{item.Index}:{item.Score}")));

var rerankTies = LocalRerank.RerankCandidates("alpha", new[] { "alpha one", "beta", "alpha one" }, topK: 5);
Check("LocalRerank breaks equal scores by original index (stable ties)",
    rerankTies.Items.Count == 3
        && rerankTies.Items[0].Index == 0
        && rerankTies.Items[1].Index == 2
        && rerankTies.Items[2].Index == 1
        && rerankTies.Items[0].Score == rerankTies.Items[1].Score,
    string.Join(",", rerankTies.Items.Select(item => $"{item.Index}:{item.Score}")));

var rerankTopK = LocalRerank.RerankCandidates("alpha", new[] { "alpha 1", "alpha 2", "alpha 3", "alpha 4", "alpha 5", "alpha 6" }, topK: 2);
Check("LocalRerank respects topK and topK=0 returns no items",
    rerankTopK.Items.Count == 2
        && rerankTopK.Items.All(item => item.Index < 2)
        && LocalRerank.RerankCandidates("alpha", rerankCandidates, topK: 0).Items.Count == 0,
    $"count={rerankTopK.Items.Count}");

var rerankEmpty = LocalRerank.RerankCandidates("microplastics", Array.Empty<string>(), topK: 5);
var rerankBlankQuery = LocalRerank.RerankCandidates("   ", new[] { "a", "b" }, topK: 5);
Check("LocalRerank handles empty candidates and blank queries with zero scores in original order",
    rerankEmpty.Items.Count == 0
        && !rerankEmpty.UsedModel
        && rerankEmpty.FallbackReason.Length > 0
        && rerankBlankQuery.Items.Count == 2
        && rerankBlankQuery.Items[0].Index == 0
        && rerankBlankQuery.Items[1].Index == 1
        && rerankBlankQuery.Items.All(item => item.Score == 0 && !rerankBlankQuery.UsedModel),
    $"empty={rerankEmpty.Items.Count} blank={rerankBlankQuery.Items.Count}");

var rerankPhrase = LocalRerank.RerankCandidates("microplastics sediment", new[] { "sediment and microplastics apart", "microplastics sediment together" }, topK: 2);
Check("LocalRerank awards a query phrase bonus over scattered terms",
    rerankPhrase.Items[0].Index == 1 && rerankPhrase.Items[0].Score > rerankPhrase.Items[1].Score,
    string.Join(",", rerankPhrase.Items.Select(item => $"{item.Index}:{item.Score}")));

var rerankCjk = LocalRerank.RerankCandidates("微塑料 沉降", new[] { "城市河流的微塑料沉降通量", "城市住房价格研究", "沉积物中的沉降过程" }, topK: 3);
Check("LocalRerank tokenizes CJK bigrams and ranks Chinese matches first",
    rerankCjk.Items[0].Index == 0
        && rerankCjk.Items[0].Score > rerankCjk.Items[1].Score
        && rerankCjk.Items[1].Index == 2
        && rerankCjk.Items[2].Index == 1
        && rerankCjk.Items[2].Score == 0,
    string.Join(",", rerankCjk.Items.Select(item => $"{item.Index}:{item.Score}")));

var rerankSingleAscii = LocalRerank.RerankCandidates("a", new[] { "alpha", "beta" }, topK: 2);
Check("LocalRerank ignores single-character ASCII query terms",
    rerankSingleAscii.Items.All(item => item.Score == 0) && rerankSingleAscii.Items[0].Index == 0);
Check("LocalRerank rejects a negative topK",
    Throws<ArgumentOutOfRangeException>(() => LocalRerank.RerankCandidates("q", Array.Empty<string>(), topK: -1))
        && Throws<ArgumentNullException>(() => LocalRerank.RerankCandidates("q", null!)));
var rerankStubResult = LocalRerank.RerankCandidates("microplastics", rerankCandidates, topK: 3);
Check("LocalRerank model path stays stubbed until hashes are pinned (always lexical fallback)",
    !LocalRerank.TryModelRerank("microplastics", rerankCandidates, 3, out var stubbed)
        && !stubbed.UsedModel
        && stubbed.FallbackReason == LocalRerank.FallbackReasonText
        && stubbed.Items.Select(item => item.Index).SequenceEqual(rerankStubResult.Items.Select(item => item.Index)));

if (status.IsReady)
{
    var sourcesAvailable = false;
    try
    {
        var sources = client.GetLiteratureSources();
        sourcesAvailable = true;
        Check("literature.sources returns at least one source", sources.Sources.Count > 0, $"{sources.Sources.Count} sources");
        var enabledCount = sources.Sources.Count(source => source.Enabled);
        Check("literature.sources enables the nine free providers", enabledCount >= 9, $"{enabledCount} enabled");
        try
        {
            var campus = client.GetCampusSources();
            Check("literature.campusSources returns 33 campus sources", campus.Sources.Count == 33, $"{campus.Sources.Count} sources");
            Check("campus catalogue has an openable URL", campus.Sources.Any(s => !string.IsNullOrWhiteSpace(s.SearchUrl)));
            Check("campus catalogue labels 知识视界智库系统", campus.Sources.Any(s => s.Label.Contains("知识视界", StringComparison.Ordinal)), "campus-db-30");
        }
        catch (NativeCoreException ex)
        {
            Check("literature.campusSources is available in core 0.7.0", false, ex.Code);
        }
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_implemented")
    {
        Check("core without M2 degrades literature.sources to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);

        try
        {
            client.SearchLiterature("microplastic sedimentation", limit: 1);
            Check("core without M2 degrades literature.search", false, "search unexpectedly succeeded");
        }
        catch (NativeCoreException searchError)
        {
            Check("core without M2 degrades literature.search",
                searchError.Code is "unknown_method" or "method_not_found" or "not_implemented",
                $"code={searchError.Code} message='{searchError.Message}' type={searchError.GetType().Name}");
        }
    }
    catch (Exception ex)
    {
        Check("literature.sources does not crash the probe", false, ex.Message);
    }

    if (sourcesAvailable)
    {
        var expandOk = LiteratureSmartSearch.TryParseExpand(
            "```json\n{\"english\":\"microplastics AND sedimentation\",\"chinese\":\"微塑料 沉积\",\"concepts\":[\"microplastics\"]}\n```",
            out var expandPlan);
        Check("LiteratureSmartSearch parses expand JSON", expandOk && expandPlan.Queries("原始问题").Count == 3);
        var rankOk = LiteratureSmartSearch.TryParseRank(
            "{\"summary\":\"分析\",\"items\":[{\"index\":0,\"score\":0.8,\"reason\":\"相关\"}]}",
            1,
            out var rankPlan);
        Check("LiteratureSmartSearch validates rank JSON", rankOk && rankPlan.Items.Count == 1);
        var merged = LiteratureSmartSearch.MergeAndDedupe(new[]
        {
            new PaperRecord { Title = "Paper one", Doi = "10.1/ABC", Source = "crossref", Abstract = "short" },
            new PaperRecord { Title = "Paper one", Doi = "https://doi.org/10.1/abc", Source = "openalex", Abstract = "longer abstract" },
        });
        Check("LiteratureSmartSearch merges duplicates", merged.Count == 1 && merged[0].Abstract == "longer abstract");
        var campusTarget = LiteratureSmartSearch.BuildCampusTarget(
            new CampusSourceInfo { Id = "campus-cnki", Label = "CNKI", SearchUrl = "https://kns.cnki.net/kns?kw={q}" },
            new CampusSchoolSelection { Templates = new Dictionary<string, string> { ["cnki"] = "https://wvpn.example.edu/https/token/kns?kw={q}" } },
            "a b");
        Check("LiteratureSmartSearch resolves campus template queries",
            campusTarget is { EmbeddedQuery: true } && campusTarget.Url.Contains("kw=a%20b"),
            campusTarget?.Url);

        // 0.23.0 deterministic tie-breaks: equal lexical scores prefer the more credible source,
        // then newer year, then an http(s) open-access link, then original order.
        Check("LiteratureSmartSearch SourcePriority orders sources",
            LiteratureSmartSearch.SourcePriority("crossref") == 0
                && LiteratureSmartSearch.SourcePriority("openalex") == 1
                && LiteratureSmartSearch.SourcePriority("campus-cnki") == 20
                && LiteratureSmartSearch.SourcePriority("unknown-provider") == 15,
            $"crossref={LiteratureSmartSearch.SourcePriority("crossref")} campus={LiteratureSmartSearch.SourcePriority("campus-cnki")} unknown={LiteratureSmartSearch.SourcePriority("unknown-provider")}");
        Check("LiteratureSmartSearch SupportsOpenAccessLink accepts only http/https",
            LiteratureSmartSearch.SupportsOpenAccessLink(new PaperRecord { Url = "https://doi.org/10.1/abc" })
                && !LiteratureSmartSearch.SupportsOpenAccessLink(new PaperRecord { Url = "ftp://example.org/a.pdf" })
                && !LiteratureSmartSearch.SupportsOpenAccessLink(new PaperRecord { Url = null }),
            null);
        var tieRecords = new[]
        {
            new PaperRecord { Title = "Microplastics sediment flux", Year = 2020, Source = "unknown-provider", Url = "https://example.org/unknown" },
            new PaperRecord { Title = "Microplastics sediment flux", Year = 2020, Source = "crossref", Url = null },
            new PaperRecord { Title = "Microplastics sediment flux", Year = 2024, Source = "crossref", Url = null },
            new PaperRecord { Title = "Microplastics sediment flux", Year = 2024, Source = "crossref", Url = "https://example.org/crossref-2024" },
        };
        var tieRanked = LiteratureSmartSearch.HeuristicRank("microplastics sediment flux", tieRecords);
        Check("LiteratureSmartSearch tie-break prefers crossref, then newer year, then OA link",
            tieRanked.Count == 4
                && tieRanked[0].Record.Year == 2024
                && tieRanked[0].Record.Url == "https://example.org/crossref-2024"
                && tieRanked[1].Record.Year == 2024
                && tieRanked[1].Record.Url is null
                && tieRanked[2].Record.Year == 2020
                && tieRanked[2].Record.Source == "crossref"
                && tieRanked[3].Record.Source == "unknown-provider"
                && tieRanked.All(item => Math.Abs(item.Score - tieRanked[0].Score) < 0.0001),
            string.Join(" > ", tieRanked.Select(item => $"{item.Record.Source}:{item.Record.Year}:{(string.IsNullOrEmpty(item.Record.Url) ? "no-url" : "url")}:{item.Score:0.000}")));
        var equalPlan = new LiteratureRankPlan
        {
            Summary = "并列评分",
            Items = [.. tieRecords.Select((_, index) => new LiteratureRankEntry { Index = index, Score = 0.5, Reason = "并列" })]
        };
        var appliedTie = LiteratureSmartSearch.ApplyRankPlan("microplastics sediment flux", tieRecords, equalPlan);
        Check("LiteratureSmartSearch ApplyRankPlan breaks equal model scores deterministically",
            appliedTie[0].Record.Url == "https://example.org/crossref-2024"
                && appliedTie[1].Record.Url is null
                && appliedTie[2].Record.Year == 2020
                && appliedTie[3].Record.Source == "unknown-provider",
            string.Join(" > ", appliedTie.Select(item => $"{item.Record.Source}:{item.Record.Year}:{(string.IsNullOrEmpty(item.Record.Url) ? "no-url" : "url")}")));

        var searchPayload = LiteratureSmartSearch.BuildSearchReportPayload(
            "microplastics",
            ["microplastics"],
            smart: true,
            modelExpandUsed: false,
            modelRankUsed: false,
            reports:
            [
                new LiteratureSourceReport { Source = "crossref", Status = "ok", Count = 2, Ms = 120, RateLimited = false, Suggestion = "重试" }
            ],
            contributions:
            [
                new LiteratureSourceContribution { Source = "crossref", BeforeDedupe = 2, Unique = 1, Merged = 1 }
            ],
            totalBeforeDedupe: 2,
            duplicatesRemoved: 1,
            totalUnique: 1,
            returned: 1,
            notes: ["本地回退"]);
        Check("LiteratureSmartSearch.BuildSearchReportPayload uses camelCase keys and omits timestamps",
            searchPayload.ContainsKey("totalBeforeDedupe")
                && searchPayload.ContainsKey("duplicatesRemoved")
                && searchPayload.ContainsKey("totalUnique")
                && searchPayload.ContainsKey("returned")
                && searchPayload.ContainsKey("modelExpandUsed")
                && searchPayload.ContainsKey("modelRankUsed")
                && searchPayload.ContainsKey("contributions")
                && !searchPayload.ContainsKey("generatedAt")
                && !searchPayload.ContainsKey("createdAt")
                && JsonSerializer.Serialize(searchPayload).Contains("beforeDedupe", StringComparison.Ordinal),
            string.Join(",", searchPayload.Keys));

        // 0.23.0 campus calibration status and discovery report round-trip.
        try
        {
            var calibration = client.CampusCalibration();
            Check("campus.calibration reports schema and 31 uncalibrated adapters",
                calibration.Schema == "sciark-campus-calibration@1"
                    && calibration.Platforms.Count == 31
                    && calibration.Platforms.All(platform => !platform.Calibrated)
                    && calibration.Platforms.All(platform => platform.Fixture.Length > 0),
                $"schema={calibration.Schema} platforms={calibration.Platforms.Count} calibrated={calibration.Platforms.Count(platform => platform.Calibrated)}");
        }
        catch (NativeCoreException ex)
        {
            Check("campus.calibration is available in core 0.23.0", NativeCoreClient.IsOlderCore(ex), $"code={ex.Code} message={ex.Message}");
        }

        try
        {
            var reportQuery = $"probe discover {Guid.NewGuid():N}";
            var savedReport = client.SaveDiscoveryReport(null, "search", reportQuery, searchPayload);
            Check("discover.report.save returns a stored report with id and createdAt",
                !string.IsNullOrWhiteSpace(savedReport.Id)
                    && savedReport.Kind == "search"
                    && savedReport.Query == reportQuery
                    && !string.IsNullOrWhiteSpace(savedReport.CreatedAt)
                    && savedReport.Payload.ValueKind == JsonValueKind.Object,
                $"id={savedReport.Id} kind={savedReport.Kind} createdAt={savedReport.CreatedAt}");
            var listedReports = client.ListDiscoveryReports(null, 20);
            Check("discover.reports.list reads back the saved query",
                listedReports.Reports.Any(report => report.Id == savedReport.Id && report.Query == reportQuery),
                $"reports={listedReports.Reports.Count} first='{listedReports.Reports.FirstOrDefault()?.Query}'");
            try
            {
                client.SaveDiscoveryReport(null, "bogus-kind", reportQuery, searchPayload);
                Check("discover.report.save rejects an invalid kind", false, "expected invalid_params");
            }
            catch (NativeCoreException ex)
            {
                Check("discover.report.save rejects an invalid kind with invalid_params",
                    ex.Code == "invalid_params", $"code={ex.Code} message={ex.Message}");
            }
        }
        catch (NativeCoreException ex)
        {
            Check("discover.report.save/reports.list are available in core 0.23.0", NativeCoreClient.IsOlderCore(ex), $"code={ex.Code} message={ex.Message}");
        }

        // 0.23.0 ai.verify repair suggestions for literature.expand / literature.rank.
        try
        {
            var verifyReply = "{\"english\":\"\",\"chinese\":\"\"}";
            var verifyRaw = client.Invoke("ai.verify", new Dictionary<string, object?>
            {
                ["taskId"] = "literature.expand",
                ["payload"] = new Dictionary<string, object?> { ["reply"] = verifyReply },
            });
            if (verifyRaw.ValueKind == JsonValueKind.Object && verifyRaw.TryGetProperty("suggestions", out _))
            {
                var verify = verifyRaw.Deserialize<AiVerifyResult>(new JsonSerializerOptions { PropertyNameCaseInsensitive = true })!;
                Check("ai.verify for literature.expand returns ok=false with non-empty suggestions",
                    !verify.Ok && verify.Suggestions.Count > 0 && verify.Suggestions.All(item => !string.IsNullOrWhiteSpace(item)),
                    $"ok={verify.Ok} suggestions={string.Join(" | ", verify.Suggestions)}");
            }
            else
            {
                Check("ai.verify literature suggestions degrade gracefully on older cores",
                    NativeCoreClient.IsOlderCore(new NativeCoreException("unknown_method", "no suggestions field")),
                    "response omits suggestions; deploy core 0.23.0 to verify repair hints");
            }
        }
        catch (NativeCoreException ex)
        {
            Check("ai.verify literature suggestions are available in core 0.23.0", NativeCoreClient.IsOlderCore(ex), $"code={ex.Code} message={ex.Message}");
        }

        Console.WriteLine("  NOTE  M2 literature methods are present; live network search is exercised by the WinUI app, not this probe.");
    }
}

// ---------------------------------------------------------------------------------------------
// 4. Stored library (`papers.list`, core 0.3.0)
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("Stored library");

Check("papers.list validates limit before calling the core",
    Throws<ArgumentOutOfRangeException>(() => client.ListPapers("any-project", limit: 0)));
Check("papers.list validates offset before calling the core",
    Throws<ArgumentOutOfRangeException>(() => client.ListPapers("any-project", limit: 50, offset: -1)));

if (status.IsReady)
{
    PaperListResult? unknownProjectPage = null;
    try
    {
        unknownProjectPage = client.ListPapers("00000000-0000-0000-0000-000000000000");
        Check("papers.list renders an empty library for an unknown project",
            unknownProjectPage.Total == 0 && unknownProjectPage.Papers.Count == 0,
            $"total={unknownProjectPage.Total} papers={unknownProjectPage.Papers.Count}");
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_implemented")
    {
        Check("core without papers.list degrades to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
        Console.WriteLine("  NOTE  deploy core 0.3.0 to verify the stored-library mapping and count.");
    }
    catch (NativeCoreException ex)
    {
        Check("papers.list does not fail for an unknown project", false, $"code={ex.Code} message={ex.Message}");
    }

    // Opt-in live round-trip. It writes a disposable project, so it must only run against a
    // scratch data directory: SCIARK_PROBE_LIBRARY=1 with SCIARK_DATA_DIR pointing at one.
    if (unknownProjectPage is not null && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
    {
        var project = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe Library {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "papers.list round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });

        var records = new List<PaperRecord>
        {
            new()
            {
                Title = "Probe paper alpha",
                Authors = ["A. Author", "B. Author"],
                Year = 2024,
                Venue = "Probe Journal",
                Doi = "10.5555/probe-alpha",
                Abstract = "A probe record.",
                Source = "crossref"
            },
            new()
            {
                Title = "Probe paper beta",
                Authors = ["C. Author"],
                Year = 2023,
                Venue = "Probe Venue"
            }
        };

        var import = client.ImportPapers(project.Id, records);
        Check("papers.import stores both probe records",
            import.Imported == 2 && import.Duplicates == 0,
            $"imported={import.Imported} duplicates={import.Duplicates}");

        var page = client.ListPapers(project.Id);
        Check("papers.list total matches the imported count", page.Total == 2, $"total={page.Total}");
        Check("papers.list returns both stored papers",
            page.Papers.Select(paper => paper.Title).OrderBy(title => title).SequenceEqual(["Probe paper alpha", "Probe paper beta"]),
            string.Join(" | ", page.Papers.Select(paper => paper.Title)));

        var alpha = page.Papers.FirstOrDefault(paper => paper.Title == "Probe paper alpha");
        Check("papers.list preserves authors/year/venue/doi",
            alpha is { Year: 2024, Venue: "Probe Journal", Doi: "10.5555/probe-alpha" }
                && alpha.Authors.Count == 2,
            $"year={alpha?.Year} venue='{alpha?.Venue}' doi='{alpha?.Doi}' authors={alpha?.Authors.Count}");

        var beta = page.Papers.FirstOrDefault(paper => paper.Title == "Probe paper beta");
        Check("papers.list defaults citationCount/tags for native rows",
            beta is { CitationCount: 0 } && beta.Tags.Count == 0,
            $"citationCount={beta?.CitationCount} tags={beta?.Tags.Count}");
        Check("papers.list falls back to source 'manual' when absent", beta?.Source == "manual", beta?.Source);
        Check("papers.list returns addedAt for every stored paper",
            page.Papers.All(paper => !string.IsNullOrWhiteSpace(paper.AddedAt)),
            string.Join(",", page.Papers.Select(paper => paper.AddedAt)));

        var duplicateImport = client.ImportPapers(project.Id, records);
        Check("re-importing the same records reports duplicates",
            duplicateImport.Imported == 0 && duplicateImport.Duplicates == 2,
            $"imported={duplicateImport.Imported} duplicates={duplicateImport.Duplicates}");

        var page2 = client.ListPapers(project.Id, limit: 1, offset: 1);
        Check("papers.list applies limit/offset but reports the project-wide total",
            page2.Total == 2 && page2.Papers.Count == 1,
            $"total={page2.Total} shown={page2.Papers.Count}");
    }
    else if (unknownProjectPage is not null)
    {
        Console.WriteLine("  NOTE  set SCIARK_PROBE_LIBRARY=1 with a scratch SCIARK_DATA_DIR for an import→list round-trip.");
    }
}

// ---------------------------------------------------------------------------------------------
// 5. Drafts (`drafts.*`, core 0.4.0)
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("Drafts");

var draftJsonOptions = new JsonSerializerOptions { PropertyNameCaseInsensitive = true };

var saveWire = new DraftSaveRequest
{
    Title = "Wire 检查",
    Sections = [new DraftSection { Key = "intro", Title = "引言", Content = "正文" }],
    LatexSource = "\\section{引言}"
}.ToWire();

Check("drafts.save wire omits server-owned fields",
    !saveWire.ContainsKey("createdAt") && !saveWire.ContainsKey("updatedAt") && !saveWire.ContainsKey("wordCount"),
    string.Join(",", saveWire.Keys));
Check("drafts.save wire includes title/sections/latexSource",
    saveWire.ContainsKey("title") && saveWire.ContainsKey("sections") && saveWire.ContainsKey("latexSource"));
Check("drafts.save wire omits an empty id",
    !saveWire.ContainsKey("id"));

var minimalDraftList = JsonSerializer.Deserialize<DraftListResult>("""{"drafts":[]}""", draftJsonOptions);
Check("DraftListResult parses an empty draft list", minimalDraftList is { } && minimalDraftList.Drafts.Count == 0);

var parsedDraft = JsonSerializer.Deserialize<DraftDocument>(
    """
    {
      "id": "d1",
      "projectId": "p1",
      "title": "示例草稿",
      "sections": [
        {"key": "intro", "title": "引言", "content": "微塑料沉降"}
      ],
      "latexSource": "\\section{引言}",
      "createdAt": "2026-01-01T00:00:00.000Z",
      "updatedAt": "2026-01-02T00:00:00.000Z",
      "wordCount": 5
    }
    """,
    draftJsonOptions);
Check("DraftDocument parses sections and latexSource",
    parsedDraft is { WordCount: 5 }
        && parsedDraft.Sections.Count == 1
        && parsedDraft.Sections[0].Title == "引言"
        && parsedDraft.LatexSource == "\\section{引言}",
    $"sections={parsedDraft?.Sections.Count} latex='{parsedDraft?.LatexSource}'");

var draftsSupported = false;
if (status.IsReady)
{
    try
    {
        var emptyPage = client.ListDrafts("00000000-0000-0000-0000-000000000000");
        draftsSupported = true;
        Check("drafts.list tolerates an unknown project",
            emptyPage.Drafts.Count == 0,
            $"{emptyPage.Drafts.Count} drafts");
    }
    catch (NativeCoreException ex) when (ex.Code == "not_found")
    {
        draftsSupported = true;
        Console.WriteLine("  NOTE  drafts.list reports not_found for an unknown project (accepted).");
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
    {
        Check("core without a drafts contract degrades to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
        Console.WriteLine("  NOTE  deploy core 0.4.0 to verify drafts.list/get/save end to end.");
    }
    catch (NativeCoreException ex)
    {
        Check("drafts.list does not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
    }

    // Opt-in live round-trip, same scratch-data guard as the library round-trip: it creates a
    // disposable project and draft, so it must only run against a scratch SCIARK_DATA_DIR.
    if (draftsSupported && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
    {
        var draftProject = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe Drafts {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "drafts round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });

        var createdDraft = client.SaveDraft(draftProject.Id, new DraftSaveRequest
        {
            Title = "Probe 草稿",
            Sections =
            [
                new DraftSection { Key = "intro", Title = "引言", Content = "微塑料沉降通量" },
                new DraftSection { Key = "method", Title = "方法", Content = "降雨前后采样" }
            ],
            LatexSource = "\\section{引言}\n微塑料沉降通量"
        });

        Check("drafts.save generates an id", !string.IsNullOrWhiteSpace(createdDraft.Id), createdDraft.Id);
        Check("drafts.save stamps timestamps",
            !string.IsNullOrWhiteSpace(createdDraft.CreatedAt) && !string.IsNullOrWhiteSpace(createdDraft.UpdatedAt),
            $"created={createdDraft.CreatedAt} updated={createdDraft.UpdatedAt}");
        Check("drafts.save keeps both sections",
            createdDraft.Sections.Count == 2 && createdDraft.Sections[1].Title == "方法",
            $"{createdDraft.Sections.Count} sections");
        Check("drafts.save recomputes a positive word count",
            createdDraft.Sections.Count > 0
                && createdDraft.Sections.All(section => section.WordCount is > 0)
                && createdDraft.Sections.Sum(section => section.WordCount ?? 0) > 0,
            $"section wordCounts={string.Join(",", createdDraft.Sections.Select(section => section.WordCount))} document={createdDraft.WordCount}");

        var savedWordCount = createdDraft.Sections.Sum(section => section.WordCount ?? 0);

        var draftList = client.ListDrafts(draftProject.Id);
        Check("drafts.list shows the saved draft",
            draftList.Drafts.Count == 1 && draftList.Drafts[0].Id == createdDraft.Id,
            $"{draftList.Drafts.Count} drafts");
        Check("drafts.list reports the section count",
            draftList.Drafts.Count == 1 && draftList.Drafts[0].SectionCount == 2,
            $"sectionCount={draftList.Drafts.FirstOrDefault()?.SectionCount}");
        Check("drafts.list reports the sum of section word counts",
            draftList.Drafts.Count == 1 && draftList.Drafts[0].WordCount == savedWordCount,
            $"list={draftList.Drafts.FirstOrDefault()?.WordCount} sections={savedWordCount}");

        var fetchedDraft = client.GetDraft(draftProject.Id, createdDraft.Id);
        Check("drafts.get returns the same id, source and sections",
            fetchedDraft is not null
                && fetchedDraft.Id == createdDraft.Id
                && fetchedDraft.LatexSource == createdDraft.LatexSource
                && fetchedDraft.Sections.Count == 2,
            $"id={fetchedDraft?.Id} sections={fetchedDraft?.Sections.Count}");

        var newestDraft = client.GetDraft(draftProject.Id);
        Check("drafts.get without an id returns the newest draft",
            newestDraft?.Id == createdDraft.Id,
            newestDraft?.Id);

        var updatedDraft = client.SaveDraft(draftProject.Id, new DraftSaveRequest
        {
            Id = createdDraft.Id,
            Title = "Probe 草稿（已更新）",
            Sections = createdDraft.Sections,
            LatexSource = createdDraft.LatexSource
        });
        Check("drafts.save updates the existing draft in place",
            updatedDraft.Id == createdDraft.Id && updatedDraft.Title == "Probe 草稿（已更新）",
            $"id={updatedDraft.Id} title='{updatedDraft.Title}'");
    }
    else if (draftsSupported)
    {
        Console.WriteLine("  NOTE  set SCIARK_PROBE_LIBRARY=1 with a scratch SCIARK_DATA_DIR for a drafts save→get→list round-trip.");
    }
}

// ---------------------------------------------------------------------------------------------
// 6. Typesetting (`latex.*`, core 0.4.1 / M3.1). An unavailable engine is a normal answer, not
//    a failure; only a missing contract method is reported as a degraded core.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("Typesetting");

var parsedLatexStatus = JsonSerializer.Deserialize<LatexStatus>(
    """{"available":false,"engine":"tectonic","binary":null,"cacheDir":"C:\\tmp\\tectonic-cache","reason":"tectonic was not found"}""",
    draftJsonOptions);
Check("LatexStatus parses an unavailable engine with a reason",
    parsedLatexStatus is { Available: false, Engine: "tectonic" }
        && !string.IsNullOrWhiteSpace(parsedLatexStatus.CacheDir)
        && parsedLatexStatus.Reason?.Contains("not found") == true,
    $"reason={parsedLatexStatus?.Reason}");

var parsedLatexFailure = JsonSerializer.Deserialize<LatexCompileResult>(
    """{"compiled":false,"engine":"tectonic","log":"main.tex:7: Undefined control sequence.","errors":[{"line":7,"message":"Undefined control sequence."}],"durationMs":1234}""",
    draftJsonOptions);
Check("LatexCompileResult parses a failed compile with location and log",
    parsedLatexFailure is { Compiled: false, DurationMs: 1234, Errors: { Count: 1 } failureErrors }
        && failureErrors[0].Line == 7
        && parsedLatexFailure.Log?.Contains("main.tex:7") == true,
    $"errors={parsedLatexFailure?.Errors?.Count} log={parsedLatexFailure?.Log?.Length}");

var parsedLatexSuccess = JsonSerializer.Deserialize<LatexCompileResult>(
    """{"compiled":true,"engine":"tectonic","pdfBase64":"JVBERi0=","log":"","errors":[],"durationMs":900}""",
    draftJsonOptions);
Check("LatexCompileResult exposes the PDF only when compiled",
    parsedLatexSuccess is { Compiled: true, PdfBase64: "JVBERi0=" }
        && parsedLatexFailure!.PdfBase64 is null,
    $"compiled={parsedLatexSuccess?.Compiled} pdf={(parsedLatexSuccess?.PdfBase64 is null ? "null" : "present")}");

var latexSupported = false;
var latexAvailable = false;
if (status.IsReady)
{
    try
    {
        var latexStatus = client.GetLatexStatus();
        latexSupported = true;
        latexAvailable = latexStatus.Available;
        Check("latex.status reports the tectonic engine",
            latexStatus.Engine == "tectonic" && !string.IsNullOrWhiteSpace(latexStatus.CacheDir),
            $"engine={latexStatus.Engine} cache={latexStatus.CacheDir}");
        Check("latex.status exposes a binary exactly when it is available",
            latexStatus.Available ? !string.IsNullOrWhiteSpace(latexStatus.Binary) : string.IsNullOrWhiteSpace(latexStatus.Binary),
            $"available={latexStatus.Available} binary={latexStatus.Binary}");
        Check("latex.status explains an unavailable engine",
            latexStatus.Available || !string.IsNullOrWhiteSpace(latexStatus.Reason),
            latexStatus.Reason);

        if (latexStatus.Available)
        {
            Console.WriteLine($"  NOTE  tectonic available: {latexStatus.Binary}");
        }
        else
        {
            Console.WriteLine($"  NOTE  tectonic unavailable: {latexStatus.Reason}");
        }
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
    {
        Check("core without a typesetting contract degrades to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
        Console.WriteLine("  NOTE  deploy core 0.4.1 (M3.1) to verify latex.status/latex.compile end to end.");
    }
    catch (NativeCoreException ex)
    {
        Check("latex.status does not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
    }

    if (latexSupported)
    {
        try
        {
            client.CompileLatex(string.Empty);
            Check("latex.compile rejects an empty source", false, "empty source was accepted");
        }
        catch (NativeCoreException ex) when (ex.Code == "invalid_params")
        {
            Check("latex.compile rejects an empty source", true);
        }
        catch (NativeCoreException ex)
        {
            Check("latex.compile rejects an empty source", false, $"code={ex.Code} message={ex.Message}");
        }

        // A real compile needs a Tectonic bundle; the first run may download it, so it stays
        // opt-in and only runs when the caller has both a scratch core and network/cache ready.
        if (latexAvailable && Environment.GetEnvironmentVariable("SCIARK_PROBE_LATEX") == "1")
        {
            var sample = "\\documentclass{article}\\begin{document}SciArk probe.\\end{document}";
            var compiled = client.CompileLatex(sample, "probe");
            Check("latex.compile produces a PDF for a minimal article",
                compiled.Compiled
                    && !string.IsNullOrWhiteSpace(compiled.PdfBase64)
                    && compiled.PdfBase64.Length > 100,
                $"compiled={compiled.Compiled} duration={compiled.DurationMs}ms pdfChars={compiled.PdfBase64?.Length ?? 0}");
            Check("latex.compile reports the engine and no errors on success",
                compiled.Engine == "tectonic" && compiled.Errors is { Count: 0 },
                $"engine={compiled.Engine} errors={compiled.Errors?.Count}");
        }

        // CJK coverage needs the ctex bundle, which is a larger download than the article
        // class; keep it behind its own switch and print the log on failure for diagnosis.
        if (latexAvailable && Environment.GetEnvironmentVariable("SCIARK_PROBE_LATEX_CTEX") == "1")
        {
            var sample = "\\documentclass[UTF8]{ctexart}\\begin{document}SciArk 中文排版探针。\\end{document}";
            var sourceFile = Environment.GetEnvironmentVariable("SCIARK_PROBE_LATEX_SOURCE");
            if (!string.IsNullOrWhiteSpace(sourceFile) && File.Exists(sourceFile))
            {
                sample = File.ReadAllText(sourceFile);
            }
            // The desktop host points TMP/TEMP at a writable scratch directory right before
            // the P/Invoke call; this switch reproduces that for the probe process.
            var tempOverride = Environment.GetEnvironmentVariable("SCIARK_PROBE_LATEX_TMP");
            var previousTmp = Environment.GetEnvironmentVariable("TMP");
            var previousTemp = Environment.GetEnvironmentVariable("TEMP");
            LatexCompileResult compiled;
            try
            {
                if (!string.IsNullOrWhiteSpace(tempOverride))
                {
                    Directory.CreateDirectory(tempOverride);
                    Environment.SetEnvironmentVariable("TMP", tempOverride);
                    Environment.SetEnvironmentVariable("TEMP", tempOverride);
                }
                compiled = client.CompileLatex(sample, "probe-ctex");
            }
            finally
            {
                Environment.SetEnvironmentVariable("TMP", previousTmp);
                Environment.SetEnvironmentVariable("TEMP", previousTemp);
            }
            Check("latex.compile produces a PDF for a CJK ctexart document",
                compiled.Compiled
                    && !string.IsNullOrWhiteSpace(compiled.PdfBase64)
                    && compiled.PdfBase64.Length > 100,
                $"compiled={compiled.Compiled} duration={compiled.DurationMs}ms pdfChars={compiled.PdfBase64?.Length ?? 0}");
            if (!compiled.Compiled)
            {
                Console.WriteLine("  LOG  " + (compiled.Log ?? "(no log)").Replace("\n", "\n  LOG  "));
            }
        }
        else if (latexAvailable)
        {
            Console.WriteLine("  NOTE  set SCIARK_PROBE_LATEX=1 to run a real Tectonic compile (bundle may download).");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// 7. Draft templates, history and citations (`drafts.templates/versions/snapshot/restore`,
//    `papers.bibtex`, core 0.5.0 / M3.2). A core without these methods is reported as a degraded
//    contract, never as a failed check.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("Drafting tools");

var parsedTemplates = JsonSerializer.Deserialize<DraftTemplateListResult>(
    """
    {"templates":[{"id":"ctexart-zh","name":"中文 ctexart","description":"中文论文结构","language":"zh","latexSource":"\\documentclass[UTF8]{ctexart}","sectionTitles":["引言","方法","结果"]}]}
    """,
    draftJsonOptions);
Check("DraftTemplateListResult parses name/language/section titles",
    parsedTemplates is { Templates.Count: 1 }
        && parsedTemplates.Templates[0].SectionTitles.Count == 3
        && parsedTemplates.Templates[0].Language == "zh",
    $"templates={parsedTemplates?.Templates.Count} sections={parsedTemplates?.Templates.FirstOrDefault()?.SectionTitles.Count}");

var parsedVersions = JsonSerializer.Deserialize<DraftVersionListResult>(
    """{"versions":[{"id":"v1","draftId":"d1","label":"投稿前","title":"示例","wordCount":42,"createdAt":"2026-01-01T00:00:00.000Z"}]}""",
    draftJsonOptions);
Check("DraftVersionListResult parses label and word count",
    parsedVersions is { Versions.Count: 1 } && parsedVersions.Versions[0] is { Label: "投稿前", WordCount: 42 },
    $"versions={parsedVersions?.Versions.Count}");

var parsedBibtex = JsonSerializer.Deserialize<BibtexResult>(
    """{"entries":[{"paperId":"p1","key":"li2024river","bibtex":"@article{li2024river, title={River}}"}],"thebibliography":"\\begin{thebibliography}{1}\\bibitem{li2024river} Li. River.\\end{thebibliography}"}""",
    draftJsonOptions);
Check("BibtexResult parses entries and the bibliography block",
    parsedBibtex is { Entries.Count: 1 }
        && parsedBibtex.Entries[0].Key == "li2024river"
        && parsedBibtex.Thebibliography.Contains("\\bibitem{li2024river}"),
    $"entries={parsedBibtex?.Entries.Count}");

var draftingSupported = false;
if (status.IsReady)
{
    try
    {
        var templates = client.ListDraftTemplates();
        draftingSupported = true;
        Check("drafts.templates returns the four static templates in contract order",
            templates.Templates.Select(template => template.Id).SequenceEqual(["article-en", "ctexart-zh", "report", "ieee"]),
            string.Join(",", templates.Templates.Select(template => template.Id)));
        Check("every template carries a name, language and source",
            templates.Templates.All(template =>
                !string.IsNullOrWhiteSpace(template.Name)
                && !string.IsNullOrWhiteSpace(template.Language)
                && !string.IsNullOrWhiteSpace(template.LatexSource)),
            $"{templates.Templates.Count} templates");
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
    {
        Check("core without an M3.2 drafting contract degrades to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
        Console.WriteLine("  NOTE  deploy core 0.5.0 to verify templates/versions/snapshot/restore/bibtex end to end.");
    }
    catch (NativeCoreException ex)
    {
        Check("drafts.templates does not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
    }

    if (draftingSupported && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
    {
        var toolProject = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe Draft Tools {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "M3.2 drafting round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });

        var toolDraft = client.SaveDraft(toolProject.Id, new DraftSaveRequest
        {
            Title = "Probe 模板草稿",
            Sections = [new DraftSection { Key = "intro", Title = "引言", Content = "版本一" }],
            LatexSource = "\\section{引言}\n版本一",
            TemplateId = "ctexart-zh"
        });

        var snapshot = client.SnapshotDraft(toolProject.Id, toolDraft.Id, "探针快照");
        Check("drafts.snapshot returns a labelled version",
            !string.IsNullOrWhiteSpace(snapshot.Id) && snapshot.Label == "探针快照" && snapshot.DraftId == toolDraft.Id,
            $"id={snapshot.Id} label={snapshot.Label}");

        var versions = client.ListDraftVersions(toolProject.Id, toolDraft.Id);
        Check("drafts.versions lists the snapshot newest first",
            versions.Versions.Count == 1 && versions.Versions[0].Id == snapshot.Id,
            $"{versions.Versions.Count} versions");

        var changedDraft = client.SaveDraft(toolProject.Id, new DraftSaveRequest
        {
            Id = toolDraft.Id,
            Title = "Probe 模板草稿（已改）",
            Sections = [new DraftSection { Key = "intro", Title = "引言", Content = "版本二" }],
            LatexSource = "\\section{引言}\n版本二",
            TemplateId = "ctexart-zh"
        });
        Check("drafts.save moves the draft past the snapshot", changedDraft.Title.Contains("已改"), changedDraft.Title);

        var restored = client.RestoreDraft(toolProject.Id, toolDraft.Id, snapshot.Id);
        Check("drafts.restore brings back the snapshot content",
            restored.Title == "Probe 模板草稿"
                && restored.Sections.Count == 1
                && restored.Sections[0].Content == "版本一"
                && restored.TemplateId == "ctexart-zh",
            $"title='{restored.Title}' content='{restored.Sections.FirstOrDefault()?.Content}'");
        Check("drafts.restore keeps the version history",
            client.ListDraftVersions(toolProject.Id, toolDraft.Id).Versions.Count == 1);

        client.ImportPapers(toolProject.Id,
        [
            new PaperRecord
            {
                Title = "River microplastics",
                Authors = ["Li Wei"],
                Year = 2024,
                Venue = "Water Research",
                Doi = "10.5555/m32-river"
            },
            new PaperRecord
            {
                Title = "Sediment traps",
                Authors = ["Ana Silva"],
                Year = 2022,
                Venue = "Limnology",
                Doi = "10.5555/m32-trap"
            }
        ]);

        var toolPapers = client.ListPapers(toolProject.Id).Papers;
        Check("papers.import stored the two citation records", toolPapers.Count == 2, $"{toolPapers.Count} papers");

        var emptyBibtex = client.GetBibtex(toolProject.Id, []);
        Check("papers.bibtex accepts an empty selection", emptyBibtex.Entries.Count == 0 && emptyBibtex.Thebibliography == string.Empty);

        var cited = client.GetBibtex(toolProject.Id, toolPapers.Select(paper => paper.Id));
        Check("papers.bibtex returns one deterministic entry per paper",
            cited.Entries.Count == 2
                && cited.Entries.All(entry => !string.IsNullOrWhiteSpace(entry.Key))
                && cited.Entries.Select(entry => entry.Key).Distinct().Count() == 2,
            $"keys={string.Join(",", cited.Entries.Select(entry => entry.Key))}");
        Check("papers.bibtex returns a usable thebibliography block",
            cited.Thebibliography.Contains("\\begin{thebibliography}")
                && cited.Entries.All(entry => entry.Bibtex.Contains("@")),
            $"chars={cited.Thebibliography.Length}");

        // Optional deterministic project for screen-capture evidence. The app UI needs a project
        // with imported papers to exercise papers.list -> papers.bibtex without a live network call.
        if (Environment.GetEnvironmentVariable("SCIARK_PROBE_DEMO") == "1")
        {
            var demoProject = client.CreateProject(new CreateProjectRequest
            {
                Title = "城市河流微塑料的沉降通量",
                Field = "环境科学",
                Question = "M3.2 写作舱演示数据",
                Summary = "Project seeded by SciArk.NativeCore.Probe for UI evidence screenshots."
            });
            client.ImportPapers(demoProject.Id,
            [
                new PaperRecord
                {
                    Title = "River microplastics: settling fluxes in urban channels",
                    Authors = ["Li Wei", "Chen Yu"],
                    Year = 2024,
                    Venue = "Water Research",
                    Doi = "10.5555/m32-river"
                },
                new PaperRecord
                {
                    Title = "Sediment traps for microplastic flux measurements",
                    Authors = ["Ana Silva"],
                    Year = 2022,
                    Venue = "Limnology and Oceanography",
                    Doi = "10.5555/m32-trap"
                }
            ]);
            var demoPapers = client.ListPapers(demoProject.Id).Papers;
            Check("demo project for UI evidence carries both citation records",
                demoPapers.Count == 2,
                $"project='{demoProject.Title}' papers={demoPapers.Count}");

            // Give the first demo paper a real PDF attachment so the library screenshot can show the
            // badge and the in-app viewer without a live network fetch. Core deduplicates by DOI and
            // attaches the file to the existing record (duplicate=true).
            var demoPdfDirectory = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
            if (string.IsNullOrWhiteSpace(demoPdfDirectory))
            {
                demoPdfDirectory = AppContext.BaseDirectory;
            }

            Directory.CreateDirectory(demoPdfDirectory);
            // SCIARK_PROBE_DEMO_PDF lets the UI evidence run use a real multi-page PDF instead of the
            // one-page fixture: Windows.Data.Pdf needs renderable pages for the annotation reader.
            var demoPdfSource = Environment.GetEnvironmentVariable("SCIARK_PROBE_DEMO_PDF");
            var demoPdfPath = Path.Combine(
                demoPdfDirectory,
                string.IsNullOrWhiteSpace(demoPdfSource)
                    ? $"demo-pdf-{Guid.NewGuid():N}.pdf"
                    : "river-microplastics-settling-fluxes.pdf");
            try
            {
                if (!string.IsNullOrWhiteSpace(demoPdfSource) && File.Exists(demoPdfSource))
                {
                    File.Copy(demoPdfSource, demoPdfPath, overwrite: true);
                }
                else
                {
                    File.WriteAllBytes(demoPdfPath, BuildMinimalPdf("SciArk M2.2 PDF attachment"));
                }
                var demoPdf = client.ImportPdf(
                    demoProject.Id,
                    demoPdfPath,
                    title: "River microplastics: settling fluxes in urban channels",
                    authors: ["Li Wei", "Chen Yu"],
                    year: 2024,
                    doi: "10.5555/m32-river");
                Check("demo project attaches a PDF to the existing paper (duplicate path)",
                    demoPdf.HasPdf && demoPdf.PdfSize > 0 && demoPdf.Duplicate && demoPapers.Any(paper => paper.Id == demoPdf.PaperId),
                    $"paperId={demoPdf.PaperId} size={demoPdf.PdfSize} duplicate={demoPdf.Duplicate}");
                var withPdf = client.ListPapers(demoProject.Id).Papers.Count(paper => paper.HasPdf);
                Check("demo project library reports exactly one PDF attachment", withPdf == 1, $"papersWithPdf={withPdf}");

                // 带标注阅读器的界面证据：预置一条荧光笔与一条备注，截图里能看到真实标注。
                var demoRect = new AnnotationRect { X = 0.11, Y = 0.115, W = 0.66, H = 0.026 };
                var demoHighlight = client.SaveAnnotation(demoProject.Id, demoPdf.PaperId, new PaperAnnotation
                {
                    Page = 1,
                    Kind = "highlight",
                    Color = "#c8a24a",
                    Opacity = 0.28,
                    Rect = demoRect,
                    Quads = [new AnnotationRect { X = demoRect.X, Y = demoRect.Y, W = demoRect.W, H = demoRect.H }],
                    Quote = "River microplastics: settling fluxes in urban channels"
                });
                var demoNote = client.SaveAnnotation(demoProject.Id, demoPdf.PaperId, new PaperAnnotation
                {
                    Page = 1,
                    Kind = "note",
                    Color = "#b3452f",
                    Opacity = 1.0,
                    Rect = new AnnotationRect { X = 0.84, Y = 0.2, W = 0.024, H = 0.016 },
                    Note = "通量随平均流速的四次方增长，正文与 Shields 型输运模型的结论一致。"
                });
                Check("demo project seeds a highlight and a note annotation",
                    demoHighlight.Annotation?.Id is { Length: > 0 } && demoNote.Annotation?.Id is { Length: > 0 },
                    $"highlight={demoHighlight.Annotation?.Id} note={demoNote.Annotation?.Id}");

                // M3.4 evidence: a draft that already cites a paper, so the writing cabin's
                // bibliography panel has a marker to render once core 0.11.0 is deployed.
                var demoDraft = client.SaveDraft(demoProject.Id, new DraftSaveRequest
                {
                    Title = "演示草稿：沉降通量初稿",
                    LatexSource = "\\documentclass{article}\n\\begin{document}\n城市河流微塑料的沉降通量与平均流速的四次方成正比 [P1]，与 Shields 型输运模型的结论一致。\n\\end{document}\n"
                });
                client.SaveCitation(demoProject.Id, demoDraft.Id, new CitationSaveRequest
                {
                    PaperId = demoPdf.PaperId,
                    Locator = "p. 4"
                });
                Check("demo project seeds a draft with one structured citation",
                    demoDraft.Id is { Length: > 0 },
                    $"draft={demoDraft.Id}");
            }
            catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
            {
                Console.WriteLine("  NOTE  demo PDF skipped: this core does not support papers.importPdf.");
            }
            finally
            {
                try
                {
                    File.Delete(demoPdfPath);
                }
                catch
                {
                    // Best effort: probe fixtures under the scratch data dir are disposable.
                }
            }

            // M9 / ED-1 demo evidence: a draft with a stock phrase goes through diagnostics -> rule
            // suggestions -> accept -> provenance, the same native calls the WinUI module 14 uses.
            try
            {
                var demoEditorDraft = client.SaveDraft(demoProject.Id, new DraftSaveRequest
                {
                    Title = "演示草稿：写作诊断",
                    Sections =
                    [
                        new DraftSection
                        {
                            Key = "intro",
                            Title = "引言",
                            Content = "值得注意的是，城市河流的微塑料沉降通量仍然缺少统一口径。\n\n本文用沉积物陷阱估算沉降通量。"
                        }
                    ]
                });

                var demoDiagnostics = client.EditorDiagnostics(demoProject.Id, demoEditorDraft.Id, "intro");
                Check("demo editor diagnoses the seeded stock phrase",
                    demoDiagnostics.FlaggedCount >= 1
                        && demoDiagnostics.Paragraphs.Any(paragraph => paragraph.Diagnostics.Any(diagnostic => diagnostic.Kind == "stock_phrase")),
                    $"flagged={demoDiagnostics.FlaggedCount} paragraphs={demoDiagnostics.Paragraphs.Count}");

                var demoSuggest = client.EditorSuggest(demoProject.Id, demoEditorDraft.Id, "intro");
                Check("demo editor creates at least one rule suggestion",
                    demoSuggest.Created >= 1 && demoSuggest.Suggestions.Count >= 1,
                    $"created={demoSuggest.Created} skipped={demoSuggest.Skipped} suggestions={demoSuggest.Suggestions.Count}");

                var demoPending = demoSuggest.Suggestions.First(suggestion => suggestion.Status == "pending");
                var demoDecision = client.EditorDecide(demoProject.Id, demoEditorDraft.Id, demoPending.Id, "accept");
                Check("demo editor applies an accepted suggestion to one paragraph",
                    demoDecision.Applied && demoDecision.Suggestion.Status == "accepted",
                    $"applied={demoDecision.Applied} status={demoDecision.Suggestion.Status}");

                var demoProvenance = client.EditorProvenance(demoProject.Id, demoEditorDraft.Id);
                Check("demo editor provenance counts the accepted suggestion",
                    demoProvenance.Summary.AcceptedSuggestion >= 1,
                    $"acceptedSuggestion={demoProvenance.Summary.AcceptedSuggestion} rows={demoProvenance.Paragraphs.Count}");
            }
            catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
            {
                Console.WriteLine("  NOTE  demo editor skipped: this core does not support editor.*.");
            }
        }
    }
    else if (draftingSupported)
    {
        Console.WriteLine("  NOTE  set SCIARK_PROBE_LIBRARY=1 with a scratch SCIARK_DATA_DIR for a template/version/bibtex round-trip.");
    }
}

// ---------------------------------------------------------------------------------------------
// 8. PDF import/read (`papers.importPdf`, `papers.pdf`, core 0.6.0 / M2.2). A core without these
//    methods is reported as a degraded contract, never as a failed check.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("PDF attachments");

var parsedPdfImport = JsonSerializer.Deserialize<PdfImportResult>(
    """{"paperId":"p1","title":"River microplastics","hasPdf":true,"pdfSize":4096,"duplicate":false}""",
    draftJsonOptions);
Check("PdfImportResult parses paper id, size and duplicate flag",
    parsedPdfImport is { PaperId: "p1", HasPdf: true, PdfSize: 4096, Duplicate: false },
    $"paperId={parsedPdfImport?.PaperId} size={parsedPdfImport?.PdfSize}");

var parsedPaperPdf = JsonSerializer.Deserialize<PaperPdfResult>(
    """{"path":"C:\\data\\attachments\\a.pdf","size":4096,"fileName":"a.pdf"}""",
    draftJsonOptions);
Check("PaperPdfResult parses path, size and file name",
    parsedPaperPdf is { Size: 4096, FileName: "a.pdf" } && parsedPaperPdf.Path.EndsWith("a.pdf", StringComparison.Ordinal),
    $"path={parsedPaperPdf?.Path}");

var parsedPdfList = JsonSerializer.Deserialize<PaperListResult>(
    """{"total":1,"papers":[{"id":"p1","title":"With PDF","hasPdf":true,"pdfSize":4096}]}""",
    draftJsonOptions);
Check("PaperSummary parses hasPdf/pdfSize from papers.list",
    parsedPdfList is { Papers.Count: 1 } && parsedPdfList.Papers[0] is { HasPdf: true, PdfSize: 4096 },
    $"hasPdf={parsedPdfList?.Papers.FirstOrDefault()?.HasPdf} size={parsedPdfList?.Papers.FirstOrDefault()?.PdfSize}");

var pdfSupported = false;
if (status.IsReady)
{
    var fixtureDirectory = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
    if (string.IsNullOrWhiteSpace(fixtureDirectory))
    {
        fixtureDirectory = AppContext.BaseDirectory;
    }

    Directory.CreateDirectory(fixtureDirectory);
    var fixturePath = Path.Combine(fixtureDirectory, $"probe-pdf-{Guid.NewGuid():N}.pdf");
    try
    {
        File.WriteAllBytes(fixturePath, BuildMinimalPdf("SciArk probe PDF"));

        try
        {
            client.ImportPdf("probe-project-that-does-not-exist", fixturePath);
            pdfSupported = true;
        }
        catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
        {
            Check("core without an M2.2 PDF contract degrades to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
            Console.WriteLine("  NOTE  deploy core 0.6.0 to verify papers.importPdf/papers.pdf end to end.");
        }
        catch (NativeCoreException ex) when (ex.Code is "not_found" or "invalid_params" or "invalid_pdf" or "unreadable_file")
        {
            // The method exists; it rejected the unknown project or the fixture before side effects.
            pdfSupported = true;
        }
        catch (NativeCoreException ex)
        {
            Check("papers.importPdf does not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
        }

        if (pdfSupported && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
        {
            var pdfProject = client.CreateProject(new CreateProjectRequest
            {
                Title = $"Probe PDF {Guid.NewGuid():N}",
                Field = "Probe",
                Question = "M2.2 PDF round-trip",
                Summary = "Disposable project created by SciArk.NativeCore.Probe."
            });

            var imported = client.ImportPdf(
                pdfProject.Id,
                fixturePath,
                title: "Probe PDF paper",
                authors: ["SciArk Probe"],
                year: 2026,
                doi: "10.5555/probe-pdf");
            Check("papers.importPdf stores a new paper with the PDF attachment",
                !string.IsNullOrWhiteSpace(imported.PaperId)
                    && imported.HasPdf
                    && imported.PdfSize > 0
                    && imported.Duplicate is false,
                $"paperId={imported.PaperId} size={imported.PdfSize} duplicate={imported.Duplicate}");

            var pdfPapers = client.ListPapers(pdfProject.Id).Papers;
            var stored = pdfPapers.FirstOrDefault(paper => paper.Id == imported.PaperId);
            Check("papers.list reports hasPdf and pdfSize for the imported paper",
                stored is { HasPdf: true } && stored.PdfSize == imported.PdfSize,
                $"papers={pdfPapers.Count} hasPdf={stored?.HasPdf} size={stored?.PdfSize}");

            var storedPdf = client.GetPaperPdf(pdfProject.Id, imported.PaperId);
            Check("papers.pdf returns an existing local copy",
                File.Exists(storedPdf.Path) && storedPdf.Size == imported.PdfSize,
                $"path={storedPdf.Path} size={storedPdf.Size}");
            Check("papers.pdf reports the attachment file name",
                storedPdf.FileName.EndsWith(".pdf", StringComparison.OrdinalIgnoreCase),
                storedPdf.FileName);

            var duplicate = client.ImportPdf(
                pdfProject.Id,
                fixturePath,
                title: "Probe PDF paper",
                authors: ["SciArk Probe"],
                year: 2026,
                doi: "10.5555/probe-pdf");
            Check("papers.importPdf deduplicates by DOI and reuses the paper id",
                duplicate.Duplicate && duplicate.PaperId == imported.PaperId && duplicate.HasPdf,
                $"paperId={duplicate.PaperId} duplicate={duplicate.Duplicate}");
            Check("papers.importPdf does not create a second paper row",
                client.ListPapers(pdfProject.Id).Total == 1,
                $"total={client.ListPapers(pdfProject.Id).Total}");

            var badPaperId = Throws<NativeCoreException>(() => client.GetPaperPdf(pdfProject.Id, "does-not-exist"));
            Check("papers.pdf rejects an unknown paper id", badPaperId);
        }
    }
    finally
    {
        try
        {
            File.Delete(fixturePath);
        }
        catch
        {
            // The fixture lives in %TEMP%; a leftover file is harmless.
        }
    }
}

// ---------------------------------------------------------------------------------------------
// 9. RIS handoff (`papers.importRis`, core 0.7.0 / M2.3a). The Web GUI stays the source of truth
//    for the contract; the WinUI client only forwards file text plus source/tags. Cores without
//    the method are reported as a degraded contract, never as a failed check.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("RIS import handoff");

var parsedRisImport = JsonSerializer.Deserialize<PapersImportResult>(
    """{"imported":2,"duplicates":1}""",
    draftJsonOptions);
Check("PapersImportResult parses imported/duplicates for papers.importRis",
    parsedRisImport is { Imported: 2, Duplicates: 1 },
    $"imported={parsedRisImport?.Imported} duplicates={parsedRisImport?.Duplicates}");

var parsedRisList = JsonSerializer.Deserialize<PaperListResult>(
    """{"total":1,"papers":[{"id":"p1","title":"Campus paper","source":"campus","citationCount":3,"tags":["Campus","WOS"]}]}""",
    draftJsonOptions);
Check("papers.list rows parse the Campus tag and citation count",
    parsedRisList is { Papers.Count: 1 }
        && parsedRisList.Papers[0].Tags.Contains("Campus")
        && parsedRisList.Papers[0].CitationCount == 3,
    $"tags={string.Join(",", parsedRisList?.Papers.FirstOrDefault()?.Tags ?? new List<string>())}");

var risWire = new RisImportRequest
{
    ProjectId = "p1",
    Ris = "TY  - JOUR\r\nER  - \r\n",
    Source = "campus",
    Tags = ["Campus", "  "]
}.ToWire();
Check("papers.importRis wire carries projectId, RIS text, source and the Campus tag",
    risWire["projectId"] as string == "p1"
        && risWire["ris"] as string == "TY  - JOUR\r\nER  - \r\n"
        && risWire["source"] as string == "campus"
        && risWire["tags"] is string[] { Length: 1 } wireTags
        && wireTags[0] == "Campus",
    $"source={risWire["source"]} tags={string.Join(",", risWire["tags"] as string[] ?? Array.Empty<string>())}");

var minimalRisWire = new RisImportRequest
{
    ProjectId = "p1",
    Ris = "TY  - JOUR\r\nER  - \r\n"
}.ToWire();
Check("papers.importRis wire omits source and tags when the caller supplies none",
    !minimalRisWire.ContainsKey("source") && !minimalRisWire.ContainsKey("tags"),
    string.Join(",", minimalRisWire.Keys));

var risSupported = false;
if (status.IsReady)
{
    const string risSample =
        "TY  - JOUR\r\nTI  - Probe RIS one\r\nAU  - Probe, Alice\r\nPY  - 2026\r\n"
        + "JO  - Probe Journal\r\nDO  - 10.5555/probe-ris-1\r\nER  - \r\n"
        + "TY  - JOUR\r\nT1  - Probe RIS two\r\nA1  - Probe, Bob\r\nY1  - 2025\r\n"
        + "JF  - Probe Journal\r\nER  - \r\n";

    try
    {
        client.ImportRis(
            "probe-project-that-does-not-exist",
            "TY  - JOUR\r\nTI  - probe\r\nER  - \r\n",
            "campus",
            ["Campus"]);
        risSupported = true;
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
    {
        Check("core without an M2.3a RIS contract degrades to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
        Console.WriteLine("  NOTE  deploy core 0.7.0 to verify papers.importRis end to end.");
    }
    catch (NativeCoreException ex) when (ex.Code is "not_found" or "invalid_params" or "invalid_ris" or "ris_too_large" or "too_many_records")
    {
        // The method exists; it rejected the unknown project or the tiny sample before side effects.
        risSupported = true;
    }
    catch (NativeCoreException ex)
    {
        Check("papers.importRis does not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
    }

    if (risSupported && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
    {
        var risProject = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe RIS {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "M2.3a RIS handoff round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });

        var risImported = client.ImportRis(risProject.Id, risSample, "campus", ["Campus"]);
        Check("papers.importRis imports every parsed RIS record",
            risImported.Imported == 2 && risImported.Duplicates == 0,
            $"imported={risImported.Imported} duplicates={risImported.Duplicates}");

        var risPapers = client.ListPapers(risProject.Id).Papers;
        Check("papers.importRis stamps the requested source and Campus tag",
            risPapers.Count == 2
                && risPapers.All(paper => paper.Source == "campus")
                && risPapers.All(paper => paper.Tags.Contains("Campus")),
            $"papers={risPapers.Count} sources={string.Join(",", risPapers.Select(paper => paper.Source))}");

        var risDuplicate = client.ImportRis(risProject.Id, risSample, "campus", ["Campus"]);
        Check("papers.importRis deduplicates by DOI and title",
            risDuplicate.Imported == 0 && risDuplicate.Duplicates == 2,
            $"imported={risDuplicate.Imported} duplicates={risDuplicate.Duplicates}");
        Check("papers.importRis does not create duplicate rows",
            client.ListPapers(risProject.Id).Total == 2,
            $"total={client.ListPapers(risProject.Id).Total}");

        try
        {
            client.ImportRis(risProject.Id, "# not an RIS file\r\n", "campus", ["Campus"]);
            Check("papers.importRis rejects text without RIS records", false, "expected invalid_params");
        }
        catch (NativeCoreException ex)
        {
            Check("papers.importRis rejects text without RIS records",
                ex.Code == "invalid_params", $"code={ex.Code} message={ex.Message}");
        }
    }
    else if (risSupported)
    {
        Console.WriteLine("  NOTE  set SCIARK_PROBE_LIBRARY=1 with a scratch SCIARK_DATA_DIR for a RIS import round-trip.");
    }
}

// ---------------------------------------------------------------------------------------------
// 9. M2.4 campus registry and M2.5 page schemas (core 0.8.0 / 0.9.0)
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("Campus registry and page schemas");

// Client-side argument guards run without a deployed core.
Check("campus.searchSchools validates limit before calling the core",
    Throws<ArgumentOutOfRangeException>(() => client.SearchCampusSchools(limit: 0)));
Check("campus.proposePageSchema requires a probe URL locally",
    Throws<ArgumentException>(() => client.ProposeCampusPageSchema(new CampusPageProbe())));
Check("campus.deletePageSchema requires a non-empty id locally",
    Throws<ArgumentException>(() => client.DeleteCampusPageSchema("  ")));

var campusRegistrySupported = false;
var probe = new CampusPageProbe
{
    Url = "https://webvpn.tsinghua.edu.cn/https/probe/wos/woscc/basic-search",
    Title = "Web of Science 检索结果",
    Source = "campus-db-1",
    PlatformId = "web_of_science",
    Forms =
    [
        new CampusPageForm
        {
            Selector = "form#search",
            Action = "/wos/woscc/basic-search",
            Method = "get",
            Inputs =
            [
                new CampusPageFormInput { Name = "kw", Type = "text", Placeholder = "检索", Selector = "input#kw" },
                new CampusPageFormInput { Name = "submit", Type = "submit", Selector = "button[type=submit]" },
            ]
        }
    ],
    Candidates =
    [
        new CampusPageCandidate
        {
            Selector = "div.result-item",
            Count = 5,
            SampleTitles = ["Probe campus result alpha", "Probe campus result beta", "Probe campus result gamma"],
        }
    ]
};

CampusPageSchemaProposal? proposal = null;
if (status.IsReady)
{
    try
    {
        var search = client.SearchCampusSchools("清华大学", limit: 3);
        campusRegistrySupported = true;
        Check("campus.searchSchools echoes the query and returns matches",
            search.Query == "清华大学" && search.Total >= 1 && search.Schools.Count >= 1,
            $"query='{search.Query}' total={search.Total} returned={search.Schools.Count}");
        Check("campus.searchSchools ranks the exact school name first",
            search.Schools.Count > 0 && search.Schools[0].Name == "清华大学",
            search.Schools.Count > 0 ? search.Schools[0].Name : "no rows");

        var summary = search.Schools.Count > 0 ? search.Schools[0] : null;
        Check("campus.searchSchools exposes the registry access fields",
            summary is not null
                && summary.Roots.Contains("tsinghua.edu.cn")
                && summary.VpnHost == "webvpn.tsinghua.edu.cn"
                && summary.Access == "webvpn"
                && summary.EntryCount > 0
                && !string.IsNullOrWhiteSpace(summary.CarsiIdp),
            summary is null
                ? "no rows"
                : $"roots={string.Join(",", summary.Roots)} vpnHost={summary.VpnHost} access={summary.Access} entries={summary.EntryCount}");

        var detail = client.GetCampusSchool("清华大学");
        Check("campus.school derives 30 database rows plus the three channels",
            detail.Name == "清华大学"
                && detail.Templates.Count == 33
                && detail.Templates.ContainsKey("campus-db-1")
                && detail.Templates.ContainsKey("cnki")
                && detail.Templates.ContainsKey("wanfang")
                && detail.Templates.ContainsKey("scholar")
                && detail.Templates["campus-db-1"].StartsWith("https://webvpn.tsinghua.edu.cn/https/", StringComparison.Ordinal),
            $"templates={detail.Templates.Count}");
        Check("campus.school reports WebVPN and CARSI metadata",
            detail.Access == "webvpn"
                && detail.Vpn?.Host == "webvpn.tsinghua.edu.cn"
                && !string.IsNullOrWhiteSpace(detail.Vpn.Product)
                && detail.Carsi?.Idp == "https://idp.tsinghua.edu.cn/idp/shibboleth",
            $"vpn={detail.Vpn?.Host} product={detail.Vpn?.Product} carsi={detail.Carsi?.Idp}");

        try
        {
            client.GetCampusSchool("不存在的学校 Probe");
            Check("campus.school returns not_found for an unknown school", false, "expected NativeCoreException");
        }
        catch (NativeCoreException ex)
        {
            Check("campus.school returns not_found for an unknown school", ex.Code == "not_found", $"code={ex.Code}");
        }

        try
        {
            client.SearchCampusSchools("清华", limit: 1, filter: "bogus");
            Check("campus.searchSchools rejects an unknown access filter", false, "expected invalid_params");
        }
        catch (NativeCoreException ex)
        {
            Check("campus.searchSchools rejects an unknown access filter", ex.Code == "invalid_params", $"code={ex.Code}");
        }

        proposal = client.ProposeCampusPageSchema(probe);
        Check("campus.proposePageSchema derives selectors from the probe",
            proposal.Schema is not null
                && proposal.Schema.Id.StartsWith("page-", StringComparison.Ordinal)
                && proposal.Schema.QueryInputSelector == "input#kw"
                && proposal.Schema.SubmitSelector == "button[type=submit]"
                && proposal.Schema.ItemSelector == "div.result-item"
                && !string.IsNullOrWhiteSpace(proposal.Schema.TitleSelector)
                && !string.IsNullOrWhiteSpace(proposal.Schema.NextPageSelector),
            proposal.Schema is null
                ? "no schema"
                : $"query={proposal.Schema.QueryInputSelector} item={proposal.Schema.ItemSelector} title={proposal.Schema.TitleSelector}");
        Check("campus.proposePageSchema clamps confidence and stamps provenance",
            proposal.Schema is not null
                && proposal.Confidence is >= 0.2 and <= 0.9
                && Math.Abs(proposal.Confidence - 0.9) < 0.001
                && proposal.Schema.GeneratedBy == "heuristic"
                && !string.IsNullOrWhiteSpace(proposal.Schema.CapturedAt)
                && proposal.Notes.Contains("启发式捕获"),
            $"confidence={proposal.Confidence} generatedBy={proposal.Schema?.GeneratedBy} notes='{proposal.Notes}'");

        var wallProbe = new CampusPageProbe
        {
            Url = probe.Url,
            Title = "统一身份认证",
            Source = probe.Source,
            LoginWall = true,
            Candidates = probe.Candidates,
        };
        var wallProposal = client.ProposeCampusPageSchema(wallProbe);
        Check("campus.proposePageSchema lowers confidence and warns on a login wall",
            wallProposal.Confidence < proposal.Confidence && wallProposal.Notes.Contains("登录墙"),
            $"confidence={wallProposal.Confidence} notes='{wallProposal.Notes}'");
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_implemented" or "not_impl")
    {
        Check("core without M2.4/M2.5 degrades the campus contract to a JSON error", !string.IsNullOrWhiteSpace(ex.Code), ex.Code);
        Console.WriteLine("  NOTE  deploy core 0.9.0 to verify the campus registry and page-schema mapping.");
    }
    catch (NativeCoreException ex)
    {
        Check("campus M2.4/M2.5 calls do not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
    }
}

if (status.IsReady && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1" && proposal?.Schema is not null)
{
    try
    {
        var selection = client.ApplyCampusSchool("清华大学");
        Check("campus.applySchool persists a WebVPN selection with 33 templates",
            selection.Name == "清华大学"
                && selection.VpnHost == "webvpn.tsinghua.edu.cn"
                && selection.Templates.Count == 33
                && !string.IsNullOrWhiteSpace(selection.DerivedAt),
            $"school={selection.Name} templates={selection.Templates.Count} derivedAt={selection.DerivedAt}");

        var selected = client.GetSelectedCampusSchool();
        Check("campus.selectedSchool reads back the applied selection",
            selected?.Name == "清华大学" && selected?.Templates.Count == 33,
            selected is null ? "no selection" : $"school={selected.Name} templates={selected.Templates.Count}");

        var saved = client.SaveCampusPageSchema(proposal.Schema);
        var savedId = saved.Schema?.Id ?? string.Empty;
        Check("campus.savePageSchema stores the proposed schema",
            !string.IsNullOrEmpty(savedId)
                && saved.Schemas.Any(schema => schema.Id == savedId)
                && saved.Schemas.Count(schema => schema.Id == savedId) == 1,
            $"savedId={savedId} schemas={saved.Schemas.Count}");

        var upserted = client.SaveCampusPageSchema(proposal.Schema);
        Check("campus.savePageSchema upserts by the stable proposal id",
            upserted.Schemas.Count(schema => schema.Id == savedId) == 1
                && upserted.Schemas.Count == saved.Schemas.Count,
            $"before={saved.Schemas.Count} after={upserted.Schemas.Count}");

        var listed = client.GetCampusPageSchemas();
        Check("campus.pageSchemas lists the saved schemas",
            listed.Count == upserted.Schemas.Count && listed.Any(schema => schema.Id == savedId),
            $"listed={listed.Count} expected={upserted.Schemas.Count}");

        var normalized = client.SaveCampusPageSchema(new CampusPageSchema
        {
            Url = "https://webvpn.tsinghua.edu.cn/https/probe/normalize",
            Title = "规范化探针",
            ItemSelector = new string('a', 450),
            GeneratedBy = "bogus",
            Confidence = 2.0,
            Notes = "probe normalization",
        });
        Check("campus.savePageSchema normalizes ids, selectors and confidence",
            normalized.Schema is not null
                && normalized.Schema.Id.Length > 0
                && normalized.Schema.ItemSelector.Length == 400
                && normalized.Schema.GeneratedBy == "heuristic"
                && Math.Abs(normalized.Schema.Confidence - 1.0) < 0.001,
            normalized.Schema is null
                ? "no schema"
                : $"id={normalized.Schema.Id} selectors={normalized.Schema.ItemSelector.Length} generatedBy={normalized.Schema.GeneratedBy} confidence={normalized.Schema.Confidence}");
        if (normalized.Schema is not null)
        {
            client.DeleteCampusPageSchema(normalized.Schema.Id);
        }

        var deleted = client.DeleteCampusPageSchema(savedId);
        Check("campus.deletePageSchema removes the saved schema",
            deleted.Deleted && deleted.Schemas.All(schema => schema.Id != savedId),
            $"deleted={deleted.Deleted} schemas={deleted.Schemas.Count}");

        var missing = client.DeleteCampusPageSchema("probe-missing-schema-id");
        Check("campus.deletePageSchema reports an unknown id without deleting rows",
            !missing.Deleted && missing.Schemas.Count == deleted.Schemas.Count,
            $"deleted={missing.Deleted} schemas={missing.Schemas.Count}");
    }
    catch (NativeCoreException ex)
    {
        Check("campus apply/schema round-trip does not fail unexpectedly", false, $"code={ex.Code} message={ex.Message}");
    }
}
else if (status.IsReady && campusRegistrySupported)
{
    Console.WriteLine("  NOTE  set SCIARK_PROBE_LIBRARY=1 with a scratch SCIARK_DATA_DIR for the campus apply/schema round-trip.");
}

// ---------------------------------------------------------------------------------------------
// 10. M2.3.0 in-app campus login: origin allowlist + client-local session state machine.
//     These checks never touch the real %LOCALAPPDATA% profile; they use throwaway temp folders.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("M2.3.0 campus login (allowlist / session)");

var probeSources = new List<CampusSourceInfo>
{
    new() { Id = "campus-cnki", Label = "CNKI", Group = "chinese", SearchUrl = "https://kns.cnki.net/kns8s/defaultresult/index?kw={q}" },
    new() { Id = "campus-wanfang", Label = "万方", Group = "chinese", SearchUrl = "https://s.wanfangdata.com.cn/paper?q={q}" },
    new() { Id = "campus-manual", Label = "需登录入口", Group = "trial", Manual = true },
};

var probeSelection = new CampusSchoolSelection
{
    Name = "探针大学",
    Roots = ["qust.edu.cn"],
    VpnHost = "webvpn.qust.edu.cn",
    VpnLogin = "https://idp.qust.edu.cn/login",
    CarsiIdp = "https://carsi.qust.edu.cn/idp",
    Templates =
    {
        ["cnki"] = "https://webvpn.qust.edu.cn/https/abc123/kns8s/defaultresult/index",
        ["campus-db-1"] = "https://webvpn.qust.edu.cn/https/def456/",
    },
    Entries = { ["图书馆"] = "https://lib.qust.edu.cn/" },
};

var probeAllowlist = CampusOriginAllowlist.Build(probeSources, probeSelection);
Check("allowlist is derived from catalogue sources and the selected school",
    probeAllowlist.Origins.Contains("https://kns.cnki.net")
    && probeAllowlist.Origins.Contains("https://webvpn.qust.edu.cn")
    && probeAllowlist.Domains.Contains("qust.edu.cn"),
    probeAllowlist.Describe());
Check("allowlist includes the selected school WebVPN login page",
    probeAllowlist.Allows("https://idp.qust.edu.cn/login"),
    probeAllowlist.Describe());
Check("allowlist includes the selected school CARSI identity provider",
    probeAllowlist.Allows("https://carsi.qust.edu.cn/idp"),
    probeAllowlist.Describe());
Check("allowlist allows a catalogue search page",
    probeAllowlist.Allows("https://kns.cnki.net/kns8s/defaultresult/index?kw=graph"));
Check("allowlist allows a subdomain of the selected school root",
    probeAllowlist.Allows("https://lib.qust.edu.cn/portal"));
Check("allowlist blocks an unrelated origin",
    !probeAllowlist.Allows("https://evil.example.com/login"));
Check("allowlist blocks non-http(s) addresses",
    !probeAllowlist.Allows("file:///C:/Windows/win.ini")
    && !probeAllowlist.Allows("javascript:alert(1)"));
Check("allowlist ignores manual sources without a URL",
    probeAllowlist.Origins.All(origin => !origin.Contains("manual", StringComparison.OrdinalIgnoreCase)));
Check("allowlist reports a Chinese reason for a blocked origin",
    !probeAllowlist.Allows("https://evil.example.com/", out var blockedReason)
    && !string.IsNullOrWhiteSpace(blockedReason));

var probeDetail = new CampusSchoolDetail
{
    Name = "探针大学",
    Roots = ["qust.edu.cn"],
    Vpn = new CampusVpn { Host = "webvpn.qust.edu.cn", Login = "https://idp.qust.edu.cn/login" },
    Templates = { ["cnki"] = "https://webvpn.qust.edu.cn/https/abc123/" },
    Entries = { ["图书馆"] = "https://lib.qust.edu.cn/" },
};
var probeAllowlistFromDetail = CampusOriginAllowlist.Build(probeSources, probeDetail);
Check("allowlist built from campus.school detail matches the selection build",
    probeAllowlistFromDetail.Allows("https://lib.qust.edu.cn/")
    && probeAllowlistFromDetail.Allows("https://idp.qust.edu.cn/login")
    && probeAllowlistFromDetail.Domains.Contains("qust.edu.cn"));

var landingUrl = "https://kns.cnki.net/kns8s/defaultresult/index?kw=graph";
var landingProbe = new CampusPageProbe { Url = landingUrl, Title = "检索结果", Source = "campus-cnki" };
var allowedGate = CampusLoginGate.Evaluate(landingUrl, probeAllowlist, landingProbe);
Check("login gate allows an allowlisted landing page without a login wall",
    allowedGate.Kind == CampusLoginGateKind.Allowed
    && allowedGate.IsAllowed
    && allowedGate.Origin == "https://kns.cnki.net",
    allowedGate.Kind.ToString());
Check("login gate blocks a login wall",
    CampusLoginGate.Evaluate(landingUrl, probeAllowlist, new CampusPageProbe { Url = landingUrl, LoginWall = true })
        .Kind == CampusLoginGateKind.LoginWall);
Check("login gate blocks a CAPTCHA page",
    CampusLoginGate.Evaluate(landingUrl, probeAllowlist, new CampusPageProbe { Url = landingUrl, Captcha = true })
        .Kind == CampusLoginGateKind.Captcha);
Check("login gate refuses a non-allowlisted origin",
    CampusLoginGate.Evaluate("https://evil.example.com/", probeAllowlist, landingProbe)
        .Kind == CampusLoginGateKind.NotAllowlisted);
Check("login gate refuses a non-http scheme",
    CampusLoginGate.Evaluate("file:///C:/secret.txt", probeAllowlist, landingProbe)
        .Kind == CampusLoginGateKind.SchemeRejected);
Check("login gate treats about:blank as not loaded",
    CampusLoginGate.Evaluate("about:blank", probeAllowlist, landingProbe)
        .Kind == CampusLoginGateKind.NotLoaded);
Check("login gate refuses when the page probe is unavailable",
    CampusLoginGate.Evaluate(landingUrl, probeAllowlist, null)
        .Kind == CampusLoginGateKind.ProbeUnavailable);

var probeScratchRoot = Path.Combine(AppContext.BaseDirectory, "probe-scratch");
var sessionRoot = Path.Combine(probeScratchRoot, "m230-session-" + Guid.NewGuid().ToString("N"));
var sessionFile = Path.Combine(sessionRoot, "campus-session.json");
try
{
    var now = DateTimeOffset.UtcNow;
    var signedIn = new CampusSessionRecord
    {
        State = CampusSessionStates.SignedIn,
        Origin = "https://kns.cnki.net/kns8s/defaultresult/index?kw=graph",
        SourceId = "campus-cnki",
        LastCheckedAt = now.ToString("O", CultureInfo.InvariantCulture),
    };
    Check("session record saves into a scratch folder",
        CampusSessionStore.TrySave(signedIn, out var saveError, sessionFile), saveError);
    Check("session record loads back",
        CampusSessionStore.TryLoad(out var loaded, out var loadError, sessionFile) && loaded is not null,
        loadError);
    Check("session origin is stored without path or query",
        loaded?.Origin == "https://kns.cnki.net", loaded?.Origin);
    Check("session sourceId round-trips", loaded?.SourceId == "campus-cnki", loaded?.SourceId);

    var json = File.ReadAllText(sessionFile);
    using (var document = JsonDocument.Parse(json))
    {
        var keys = document.RootElement.EnumerateObject()
            .Select(property => property.Name)
            .ToHashSet(StringComparer.Ordinal);
        Check("session JSON contains exactly the four whitelisted keys",
            keys.SetEquals(["state", "origin", "sourceId", "lastCheckedAt"]),
            string.Join(",", keys));
    }

    Check("session JSON contains no cookie/token/password material",
        !json.Contains("cookie", StringComparison.OrdinalIgnoreCase)
        && !json.Contains("token", StringComparison.OrdinalIgnoreCase)
        && !json.Contains("password", StringComparison.OrdinalIgnoreCase)
        && !json.Contains("authorization", StringComparison.OrdinalIgnoreCase));

    Check("session.save rejects an unknown state",
        !CampusSessionStore.TrySave(
            new CampusSessionRecord
            {
                State = "loggedIn",
                Origin = "https://kns.cnki.net",
                LastCheckedAt = now.ToString("O", CultureInfo.InvariantCulture),
            },
            out _,
            sessionFile));
    Check("session.save rejects a non-http origin for a signed-in record",
        !CampusSessionStore.TrySave(
            new CampusSessionRecord
            {
                State = CampusSessionStates.SignedIn,
                Origin = "file:///C:/secret",
                LastCheckedAt = now.ToString("O", CultureInfo.InvariantCulture),
            },
            out _,
            sessionFile));

    Check("session policy reports a fresh confirmation as 已登录",
        CampusSessionPolicy.Evaluate(loaded, now) == CampusSessionState.SignedIn
        && CampusSessionPolicy.Label(CampusSessionState.SignedIn) == "已登录");
    Check("session policy reports an old confirmation as 已过期",
        CampusSessionPolicy.Evaluate(
            new CampusSessionRecord
            {
                State = CampusSessionStates.SignedIn,
                Origin = "https://kns.cnki.net",
                LastCheckedAt = now.AddHours(-9).ToString("O", CultureInfo.InvariantCulture),
            },
            now) == CampusSessionState.Expired
        && CampusSessionPolicy.Label(CampusSessionState.Expired) == "已过期");
    Check("session policy reports a blocked page as 被拦截",
        CampusSessionPolicy.Evaluate(
            new CampusSessionRecord
            {
                State = CampusSessionStates.Blocked,
                Origin = "https://kns.cnki.net",
                LastCheckedAt = now.ToString("O", CultureInfo.InvariantCulture),
            },
            now) == CampusSessionState.Blocked
        && CampusSessionPolicy.Label(CampusSessionState.Blocked) == "被拦截");
    Check("session policy reports a missing record as 未登录",
        CampusSessionPolicy.Evaluate(null, now) == CampusSessionState.SignedOut
        && CampusSessionPolicy.Label(CampusSessionState.SignedOut) == "未登录");
    Check("session policy treats an unknown stored state as 未登录",
        CampusSessionPolicy.Evaluate(
            new CampusSessionRecord { State = "whatever", Origin = "https://kns.cnki.net" },
            now) == CampusSessionState.SignedOut);

    Check("session.clear removes the local record",
        CampusSessionStore.TryClear(out var clearError, sessionFile)
        && !File.Exists(sessionFile)
        && CampusSessionStore.TryLoad(out var afterClear, out _, sessionFile)
        && afterClear is null,
        clearError);

    File.WriteAllText(sessionFile, "{ this is not json");
    Check("session.load fails closed on malformed JSON",
        !CampusSessionStore.TryLoad(out var malformed, out var malformedError, sessionFile)
        && malformed is null
        && !string.IsNullOrWhiteSpace(malformedError));
}
finally
{
    try
    {
        if (Directory.Exists(sessionRoot))
        {
            Directory.Delete(sessionRoot, recursive: true);
        }
    }
    catch (Exception)
    {
        // A leftover scratch folder in %TEMP% must never fail the probe run.
    }
}

var profileRoot = Path.Combine(probeScratchRoot, "sciark-probe-campus-webview-" + Guid.NewGuid().ToString("N"));
try
{
    Directory.CreateDirectory(Path.Combine(profileRoot, "Default"));
    File.WriteAllText(Path.Combine(profileRoot, "Default", "Preferences"), "{}");
    Check("profile delete removes a disposable campus-webview folder",
        CampusWebProfile.TryDeleteDirectory(profileRoot, out var profileError) && !Directory.Exists(profileRoot),
        profileError);
    Check("profile delete refuses a path outside campus-webview",
        !CampusWebProfile.TryDeleteDirectory(Path.GetTempPath(), out var refusal)
        && !string.IsNullOrWhiteSpace(refusal));

    // 一个候选目录被占用时，其余候选仍必须被删：否则登出会把真正持有 Cookie 的回退配置留下。
    var deletable = Path.Combine(probeScratchRoot, "sciark-probe-campus-webview-" + Guid.NewGuid().ToString("N"));
    var locked = Path.Combine(probeScratchRoot, "sciark-probe-campus-webview-" + Guid.NewGuid().ToString("N"));
    Directory.CreateDirectory(Path.Combine(deletable, "Default"));
    File.WriteAllText(Path.Combine(deletable, "Default", "Preferences"), "{}");
    Directory.CreateDirectory(Path.Combine(locked, "Default"));
    var lockedFile = Path.Combine(locked, "Default", "Preferences");
    File.WriteAllText(lockedFile, "{}");
    try
    {
        using (new FileStream(lockedFile, FileMode.Open, FileAccess.ReadWrite, FileShare.None))
        {
            var deletedAll = CampusWebProfile.TryDeleteDirectories(
                new[] { locked, deletable }, out var multiError);
            Check("profile delete keeps going after one candidate is locked",
                !deletedAll
                && !Directory.Exists(deletable)
                && Directory.Exists(locked)
                && (multiError ?? string.Empty).Contains("未能删除", StringComparison.Ordinal),
                multiError);
        }

        const string resetMarker = "campus-webview.reset";
        var markerCandidates = CampusWebProfile.ResetMarkerCandidates();
        Check("reset marker falls back past the default root",
            markerCandidates.Count >= 2
            && markerCandidates.All(path => path.EndsWith(resetMarker, StringComparison.Ordinal))
            && markerCandidates[0].StartsWith(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                StringComparison.OrdinalIgnoreCase),
            string.Join(" | ", markerCandidates));
    }
    finally
    {
        foreach (var leftover in new[] { deletable, locked })
        {
            try
            {
                if (Directory.Exists(leftover))
                {
                    Directory.Delete(leftover, recursive: true);
                }
            }
            catch (Exception)
            {
                // Best effort cleanup only.
            }
        }
    }
}
finally
{
    try
    {
        if (Directory.Exists(profileRoot))
        {
            Directory.Delete(profileRoot, recursive: true);
        }
    }
    catch (Exception)
    {
        // Best effort cleanup only.
    }
}

// ---------------------------------------------------------------------------------------------
// 12. M3.3 annotations and structured citations (`papers.annotations/saveAnnotation/
//     deleteAnnotation/annotatedPdf`, `drafts.citations/saveCitation/deleteCitation`,
//     core 0.10.0). A core without these methods is reported as a degraded contract, never as a
//     failed check.
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("M3.3 annotations and structured citations");

var parsedAnnotation = JsonSerializer.Deserialize<PaperAnnotation>(
    """{"id":"a1","paperId":"p1","page":2,"kind":"highlight","color":"#c8a24a","opacity":0.28,"rect":{"x":0.1,"y":0.2,"w":0.3,"h":0.05},"quads":[{"x":0.1,"y":0.2,"w":0.3,"h":0.05}],"strokeWidth":0.002,"quote":"river","createdAt":"2026-11-24T10:00:00Z","updatedAt":"2026-11-24T10:05:00Z"}""",
    draftJsonOptions);
Check("PaperAnnotation parses the normalized highlight geometry",
    parsedAnnotation is { Page: 2, Kind: "highlight", Color: "#c8a24a", Opacity: 0.28 }
    && parsedAnnotation.Rect is { X: 0.1, W: 0.3 }
    && parsedAnnotation.Quads is { Count: 1 },
    $"page={parsedAnnotation?.Page} kind={parsedAnnotation?.Kind} rectW={parsedAnnotation?.Rect?.W}");

var inkWire = JsonSerializer.SerializeToElement(
    new PaperAnnotation
    {
        PaperId = "p1",
        Page = 1,
        Kind = "ink",
        Color = "#3f6e5a",
        Opacity = 1,
        StrokeWidth = 0.0022,
        Points = [new AnnotationPoint { X = 0.1, Y = 0.1 }, new AnnotationPoint { X = 0.4, Y = 0.2 }]
    }.ToWire());
Check("PaperAnnotation.ToWire emits ink points and omits id/rect/createdAt",
    inkWire.TryGetProperty("points", out var inkPoints)
    && inkPoints.GetArrayLength() == 2
    && !inkWire.TryGetProperty("id", out _)
    && !inkWire.TryGetProperty("rect", out _)
    && !inkWire.TryGetProperty("createdAt", out _)
    && !inkWire.TryGetProperty("updatedAt", out _),
    inkWire.GetRawText());

var emptyAnnotations = JsonSerializer.Deserialize<PaperAnnotationListResult>(
    """{"annotations":[]}""",
    draftJsonOptions);
Check("papers.annotations parses an empty list for a clean paper",
    emptyAnnotations is { Annotations.Count: 0 });

var parsedAnnotatedPdf = JsonSerializer.Deserialize<AnnotatedPdfResult>(
    """{"path":"C:\\data\\projects\\p\\exports\\p1-annotated.pdf","pages":3,"annotations":7}""",
    draftJsonOptions);
Check("AnnotatedPdfResult parses path, page count and drawn annotations",
    parsedAnnotatedPdf is { Pages: 3, Annotations: 7 }
    && parsedAnnotatedPdf.Path.EndsWith("p1-annotated.pdf", StringComparison.Ordinal),
    $"path={parsedAnnotatedPdf?.Path}");

var parsedCitation = JsonSerializer.Deserialize<CitationNode>(
    """{"id":"c1","paperId":"p1","marker":"[P2]","key":"smith2020","prefix":"e.g. ","suffix":"","locator":"p. 12","createdAt":"2026-11-24T10:00:00Z"}""",
    draftJsonOptions);
Check("CitationNode parses marker, key, prefix and locator",
    parsedCitation is { Marker: "[P2]", Key: "smith2020", Locator: "p. 12" }
    && parsedCitation.PaperId == "p1",
    $"marker={parsedCitation?.Marker} key={parsedCitation?.Key}");

var citationWire = JsonSerializer.SerializeToElement(
    new CitationSaveRequest { PaperId = "p1", Locator = "p. 12" }.ToWire());
Check("CitationSaveRequest.ToWire sends paperId plus only the filled fields",
    citationWire.TryGetProperty("paperId", out var wirePaper)
    && wirePaper.GetString() == "p1"
    && citationWire.TryGetProperty("locator", out _)
    && !citationWire.TryGetProperty("marker", out _)
    && !citationWire.TryGetProperty("prefix", out _)
    && !citationWire.TryGetProperty("suffix", out _),
    citationWire.GetRawText());

var annotationsSupported = false;
if (status.IsReady)
{
    try
    {
        client.GetAnnotations("probe-project-that-does-not-exist", "probe-paper-that-does-not-exist");
        annotationsSupported = true;
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
    {
        Check("core without an M3.3 annotation contract degrades to a JSON error", true, $"code={ex.Code}");
        Console.WriteLine("  NOTE  deploy core 0.10.0 to verify papers.annotations / papers.annotatedPdf end to end.");
    }
    catch (NativeCoreException ex) when (ex.Code is "not_found" or "invalid_params")
    {
        annotationsSupported = true;
    }
    catch (Exception ex)
    {
        Check("papers.annotations answers a JSON contract error", false, ex.Message);
    }
}

var citationsSupported = false;
if (status.IsReady)
{
    try
    {
        client.GetCitations("probe-project-that-does-not-exist", "probe-draft-that-does-not-exist");
        citationsSupported = true;
    }
    catch (NativeCoreException ex) when (ex.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented")
    {
        Check("core without an M3.3 citation contract degrades to a JSON error", true, $"code={ex.Code}");
        Console.WriteLine("  NOTE  deploy core 0.10.0 to verify drafts.citations / drafts.saveCitation end to end.");
    }
    catch (NativeCoreException ex) when (ex.Code is "not_found" or "invalid_params")
    {
        citationsSupported = true;
    }
    catch (Exception ex)
    {
        Check("drafts.citations answers a JSON contract error", false, ex.Message);
    }
}

if (citationsSupported)
{
    Console.WriteLine("  NOTE  drafts.citations is answered by this core; save/delete are verified in the WinUI cabin.");
}

if (annotationsSupported && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
{
    var annotationDirectory = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
    if (string.IsNullOrWhiteSpace(annotationDirectory))
    {
        annotationDirectory = AppContext.BaseDirectory;
    }

    Directory.CreateDirectory(annotationDirectory);
    var annotationFixture = Path.Combine(annotationDirectory, $"probe-annotation-{Guid.NewGuid():N}.pdf");
    try
    {
        File.WriteAllBytes(annotationFixture, BuildMinimalPdf("SciArk annotation probe"));
        var annotationProject = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe annotations {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "M3.3 annotation round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });
        var annotationPaper = client.ImportPdf(
            annotationProject.Id,
            annotationFixture,
            title: "Probe annotation paper",
            authors: ["SciArk Probe"],
            year: 2026,
            doi: $"10.5555/probe-annotation-{Guid.NewGuid():N}");

        var storedAnnotation = client.SaveAnnotation(annotationProject.Id, annotationPaper.PaperId, new PaperAnnotation
        {
            Page = 1,
            Kind = "highlight",
            Color = "#c8a24a",
            Opacity = 0.28,
            Rect = new AnnotationRect { X = 0.1, Y = 0.2, W = 0.3, H = 0.02 },
            Quads = [new AnnotationRect { X = 0.1, Y = 0.2, W = 0.3, H = 0.02 }],
            StrokeWidth = 0.002,
            Quote = "SciArk annotation probe"
        });
        Check("papers.saveAnnotation returns a stored node with an id",
            storedAnnotation.Annotation is { Id.Length: > 0, Page: 1, Kind: "highlight" }
            && storedAnnotation.Annotations.Count == 1,
            $"id={storedAnnotation.Annotation?.Id} count={storedAnnotation.Annotations.Count}");

        var reloaded = client.GetAnnotations(annotationProject.Id, annotationPaper.PaperId);
        Check("papers.annotations returns the saved highlight",
            reloaded.Annotations.Count == 1 && reloaded.Annotations[0].Rect is { W: 0.3 },
            $"count={reloaded.Annotations.Count}");

        var annotatedPdf = client.GetAnnotatedPdf(annotationProject.Id, annotationPaper.PaperId);
        Check("papers.annotatedPdf writes a readable flattened copy",
            annotatedPdf.Pages >= 1
            && annotatedPdf.Annotations == 1
            && File.Exists(annotatedPdf.Path),
            $"path={annotatedPdf.Path} pages={annotatedPdf.Pages} annotations={annotatedPdf.Annotations}");

        var deleted = client.DeleteAnnotation(annotationProject.Id, annotationPaper.PaperId, storedAnnotation.Annotation!.Id);
        Check("papers.deleteAnnotation removes the node and reports it",
            deleted.Deleted && deleted.Annotations.Count == 0,
            $"deleted={deleted.Deleted} count={deleted.Annotations.Count}");

        var unknownDraftCitation = Throws<NativeCoreException>(() => client.SaveCitation(
            annotationProject.Id,
            "probe-draft-that-does-not-exist",
            new CitationSaveRequest { PaperId = "paper-that-does-not-exist" }));
        Check("drafts.saveCitation rejects an unknown draft", unknownDraftCitation);

        var invalidKind = false;
        try
        {
            client.SaveAnnotation(annotationProject.Id, annotationPaper.PaperId, new PaperAnnotation
            {
                Page = 1,
                Kind = "sparkle",
                Color = "#c8a24a",
                Opacity = 0.3,
                Rect = new AnnotationRect { X = 0.1, Y = 0.1, W = 0.2, H = 0.02 }
            });
        }
        catch (NativeCoreException ex) when (ex.Code is "invalid_params")
        {
            invalidKind = true;
        }

        Check("papers.saveAnnotation rejects an unknown kind", invalidKind);

        var repeatDelete = client.DeleteAnnotation(annotationProject.Id, annotationPaper.PaperId, storedAnnotation.Annotation!.Id);
        Check("papers.deleteAnnotation is idempotent for an unknown id",
            !repeatDelete.Deleted && repeatDelete.Annotations.Count == 0,
            $"deleted={repeatDelete.Deleted} count={repeatDelete.Annotations.Count}");

        var citationDraft = client.SaveDraft(annotationProject.Id, new DraftSaveRequest
        {
            Title = "Probe citation draft",
            LatexSource = "\\documentclass{article}\\begin{document}probe\\end{document}"
        });
        var structuredCitation = client.SaveCitation(annotationProject.Id, citationDraft.Id, new CitationSaveRequest
        {
            PaperId = annotationPaper.PaperId,
            Locator = "p. 1"
        });
        Check("drafts.saveCitation fills a default marker",
            structuredCitation.Citation is { Marker: { Length: > 2 } marker, Locator: "p. 1" } && marker[0] == '[',
            $"marker={structuredCitation.Citation?.Marker} count={structuredCitation.Citations.Count}");
    }
    finally
    {
        try
        {
            File.Delete(annotationFixture);
        }
        catch
        {
            // The fixture lives in the data directory; a leftover file is harmless.
        }
    }
}

// ---- M3.4 bibliography, citation renumbering and annotation export options -------------------
// The wrapper contract is checked against fixtures so it runs with any core (or without one).
// The live round-trip is gated twice: the core must answer drafts.bibliography (0.11.0) and
// SCIARK_PROBE_LIBRARY must be set. With the 0.10.0 DLL the new methods answer unknown_method and
// the live checks are SKIPped rather than failed.

Console.WriteLine();
Console.WriteLine("M3.4 bibliography, renumbering and annotation export options");

var bibliographyFixture = JsonSerializer.Deserialize<BibliographyResult>("""
{
  "entries": [
    {
      "marker": "[P1]",
      "paperId": "paper-1",
      "key": "ning2024",
      "authors": "Ning et al.",
      "title": "Riverine microplastics",
      "venue": "Water Research",
      "year": 2024,
      "doi": "10.5555/probe",
      "url": "https://example.org/probe",
      "text": "Ning et al.. Riverine microplastics. Water Research, 2024.",
      "aliases": ["[P7]"]
    },
    {
      "marker": "[P2]",
      "paperId": "paper-2",
      "authors": "Li",
      "title": "Settling flux",
      "venue": "Env. Sci.",
      "year": null,
      "text": "Li. Settling flux. Env. Sci.."
    }
  ],
  "latex": "\\begin{thebibliography}{99}\n\\bibitem{ning2024} Ning et al.. Riverine microplastics. Water Research, 2024.\n\\end{thebibliography}",
  "plainText": "[1] Ning et al.. Riverine microplastics. Water Research, 2024.",
  "missingPapers": ["paper-9"]
}
""", draftJsonOptions);

Check("drafts.bibliography fixture keeps markers, aliases and missing papers",
    bibliographyFixture is { Entries.Count: 2, MissingPapers: ["paper-9"] }
        && bibliographyFixture.Entries[0] is { Marker: "[P1]", PaperId: "paper-1", Aliases: ["[P7]"], Year: 2024 }
        && bibliographyFixture.Entries[1].Year is null,
    bibliographyFixture is null ? "null" : $"count={bibliographyFixture.Entries.Count} missing={bibliographyFixture.MissingPapers.Count}");

Check("drafts.bibliography fixture carries the rendered LaTeX and plain-text blocks",
    bibliographyFixture?.Latex.Contains("\\begin{thebibliography}", StringComparison.Ordinal) == true
        && bibliographyFixture.Latex.Contains("\\bibitem{ning2024}", StringComparison.Ordinal)
        && bibliographyFixture.PlainText.Contains("[1]", StringComparison.Ordinal),
    $"latex={bibliographyFixture?.Latex.Length} plain={bibliographyFixture?.PlainText.Length}");

var sparseBibliography = JsonSerializer.Deserialize<BibliographyResult>(
    """{"entries":[{"marker":"[P3]","paperId":"paper-3","text":"Probe."}],"latex":"","plainText":"","missingPapers":[]}""",
    draftJsonOptions);
Check("drafts.bibliography tolerates entries without optional fields",
    sparseBibliography is { Entries: [{ Title: null, Authors: null, Year: null, Aliases.Count: 0 }] },
    sparseBibliography is null ? "null" : $"title={sparseBibliography.Entries[0].Title ?? "null"}");

var renumberFixture = JsonSerializer.Deserialize<RenumberResult>("""
{"text":"见 [P1] 与 [P2]。","changed":true,"mapping":[{"id":"c1","from":3,"to":1},{"id":"c2","from":7,"to":2}],"orphans":["[P9]"]}
""", draftJsonOptions);
Check("drafts.renumberCitations fixture maps old numbers to new ones",
    renumberFixture is { Changed: true, Orphans: ["[P9]"] }
        && renumberFixture.Mapping.Count == 2
        && renumberFixture.Mapping[0] is { Id: "c1", From: 3, To: 1 },
    renumberFixture is null ? "null" : $"mapping={renumberFixture.Mapping.Count}");

var unchangedRenumber = JsonSerializer.Deserialize<RenumberResult>(
    """{"text":"无引用。","changed":false}""", draftJsonOptions);
Check("drafts.renumberCitations without changes defaults the lists and keeps the text",
    unchangedRenumber is { Text: "无引用。", Changed: false, Mapping.Count: 0, Orphans.Count: 0 },
    unchangedRenumber is null ? "null" : $"text={unchangedRenumber.Text}");

var annotatedWithPages = JsonSerializer.Deserialize<AnnotatedPdfResult>(
    """{"path":"C:/tmp/probe.pdf","pages":2,"annotations":3,"includedPages":[2]}""", draftJsonOptions);
Check("papers.annotatedPdf fixture reports the pages that were kept",
    annotatedWithPages is { Pages: 2, IncludedPages: [2] } && annotatedWithPages.IncludedPages.SequenceEqual([2]),
    annotatedWithPages is null ? "null" : $"included={annotatedWithPages.IncludedPages.Count}");

var annotatedLegacy = JsonSerializer.Deserialize<AnnotatedPdfResult>(
    """{"path":"C:/tmp/probe.pdf","pages":2,"annotations":3}""", draftJsonOptions);
Check("papers.annotatedPdf tolerates a 0.10.0 result without includedPages",
    annotatedLegacy is { IncludedPages.Count: 0 },
    annotatedLegacy is null ? "null" : $"included={annotatedLegacy.IncludedPages.Count}");

var bibliographyWire = JsonSerializer.Serialize(new BibliographyResult
{
    Entries = [new BibliographyEntry { Marker = "[P1]", PaperId = "p1", Text = "Probe." }],
    Latex = "x",
    PlainText = "y"
});
var renumberWire = JsonSerializer.Serialize(new RenumberResult { Text = "t", Changed = true });
var annotatedWire = JsonSerializer.Serialize(new AnnotatedPdfResult { Path = "p", Pages = 1, Annotations = 1, IncludedPages = [2] });
Check("M3.4 contracts serialize camelCase names the core expects",
    bibliographyWire.Contains("\"missingPapers\":[]", StringComparison.Ordinal)
        && bibliographyWire.Contains("\"paperId\":\"p1\"", StringComparison.Ordinal)
        && bibliographyWire.Contains("\"aliases\":[]", StringComparison.Ordinal)
        && renumberWire.Contains("\"changed\":true", StringComparison.Ordinal)
        && renumberWire.Contains("\"orphans\":[]", StringComparison.Ordinal)
        && annotatedWire.Contains("\"includedPages\":[2]", StringComparison.Ordinal),
    bibliographyWire);

Check("M3.4 older-core detector recognises the unknown_method family",
    NativeCoreClient.IsOlderCore(new NativeCoreException("unknown_method", "unknown method"))
        && NativeCoreClient.IsOlderCore(new NativeCoreException("not_implemented", "not implemented"))
        && !NativeCoreClient.IsOlderCore(new NativeCoreException("not_found", "missing"))
        && !NativeCoreClient.IsOlderCore(new NativeCoreException("invalid_params", "bad")),
    "unknown_method/not_implemented vs not_found/invalid_params");

var m34Supported = false;
if (status.IsReady)
{
    try
    {
        client.GetBibliography("probe-project-that-does-not-exist", "probe-draft-that-does-not-exist");
        m34Supported = true;
    }
    catch (NativeCoreException ex) when (ex.Code is "not_found" or "invalid_params")
    {
        m34Supported = true;
    }
    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
    {
        Check("drafts.bibliography is available in core 0.11.0", false,
            $"drafts.bibliography answered {ex.Code}; deploy the 0.11.0 core with copy-core.ps1 and rerun the probe.");
    }
    catch (NativeCoreException ex)
    {
        Check("drafts.bibliography answers a JSON contract error", false, $"code={ex.Code} message={ex.Message}");
    }
    catch (Exception ex)
    {
        Check("drafts.bibliography answers a JSON contract error", false, ex.Message);
    }
}

if (m34Supported && Environment.GetEnvironmentVariable("SCIARK_PROBE_LIBRARY") == "1")
{
    var m34Directory = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
    if (string.IsNullOrWhiteSpace(m34Directory)) m34Directory = AppContext.BaseDirectory;
    Directory.CreateDirectory(m34Directory);
    var m34Fixture = Path.Combine(m34Directory, $"probe-m34-{Guid.NewGuid():N}.pdf");
    var m34MultiFixture = Path.Combine(m34Directory, $"probe-m34-multi-{Guid.NewGuid():N}.pdf");
    const string m34Placeholder = "\\documentclass{article}\n\\begin{document}\n占位段落。\n\\end{document}\n";
    try
    {
        File.WriteAllBytes(m34Fixture, BuildMinimalPdf("SciArk M3.4 bibliography probe"));
        File.WriteAllBytes(m34MultiFixture, BuildMultiPagePdf(2, "SciArk M3.4 export probe"));
        var m34Project = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe M3.4 {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "M3.4 bibliography round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });
        var m34Paper = client.ImportPdf(
            m34Project.Id,
            m34Fixture,
            title: "Probe bibliography paper",
            authors: ["SciArk Probe"],
            year: 2026,
            doi: $"10.5555/probe-m34-{Guid.NewGuid():N}");
        var m34SecondPaper = client.ImportPdf(
            m34Project.Id,
            m34Fixture,
            title: "Probe second bibliography paper",
            authors: ["SciArk Probe", "Second Author"],
            year: 2025,
            doi: $"10.5555/probe-m34-second-{Guid.NewGuid():N}");
        var m34MultiPaper = client.ImportPdf(
            m34Project.Id,
            m34MultiFixture,
            title: "Probe export options paper",
            authors: ["SciArk Probe"],
            year: 2026,
            doi: $"10.5555/probe-m34-export-{Guid.NewGuid():N}");
        var m34Draft = client.SaveDraft(m34Project.Id, new DraftSaveRequest
        {
            Title = "Probe M3.4 draft",
            LatexSource = m34Placeholder
        });

        client.SaveAnnotation(m34Project.Id, m34MultiPaper.PaperId, new PaperAnnotation
        {
            Page = 2,
            Kind = "highlight",
            Color = "#c8a24a",
            Opacity = 0.28,
            Rect = new AnnotationRect { X = 0.1, Y = 0.1, W = 0.4, H = 0.05 }
        });
        client.SaveAnnotation(m34Project.Id, m34MultiPaper.PaperId, new PaperAnnotation
        {
            Page = 1,
            Kind = "highlight",
            Color = "#3f6e5a",
            Opacity = 0.28,
            Rect = new AnnotationRect { X = 0.1, Y = 0.6, W = 0.5, H = 0.06 }
        });
        client.SaveAnnotation(m34Project.Id, m34MultiPaper.PaperId, new PaperAnnotation
        {
            Page = 1,
            Kind = "note",
            Color = "#c8a24a",
            Opacity = 1,
            Rect = new AnnotationRect { X = 0.2, Y = 0.2, W = 0.024, H = 0.016 },
            Note = "探针备注"
        });

        // Editing re-sends the node the client received with a new geometry/colour/note and the same
        // id, so the core keeps createdAt and the annotation stays a single node.
        var m34Editable = client.GetAnnotations(m34Project.Id, m34MultiPaper.PaperId).Annotations
            .FirstOrDefault(annotation => annotation.Kind == "highlight" && annotation.Page == 1);
        var m34Edited = m34Editable is null
            ? null
            : client.SaveAnnotation(m34Project.Id, m34MultiPaper.PaperId, new PaperAnnotation
            {
                Id = m34Editable.Id,
                Page = 1,
                Kind = "highlight",
                Color = "#b3452f",
                Opacity = 0.28,
                Rect = new AnnotationRect { X = 0.15, Y = 0.55, W = 0.45, H = 0.07 },
                Note = "编辑后的备注"
            });
        Check("papers.saveAnnotation edits the same node and keeps createdAt",
            m34Editable is not null
                && m34Edited?.Annotation is { } editedHighlight
                && editedHighlight.Id == m34Editable.Id
                && editedHighlight.CreatedAt == m34Editable.CreatedAt
                && editedHighlight.Color == "#b3452f"
                && editedHighlight.Note == "编辑后的备注"
                && m34Edited.Annotations.Count == 3,
            $"id={m34Editable?.Id} created={m34Editable?.CreatedAt} edited={m34Edited?.Annotation?.CreatedAt} count={m34Edited?.Annotations.Count}");

        var firstCitation = client.SaveCitation(m34Project.Id, m34Draft.Id, new CitationSaveRequest { PaperId = m34Paper.PaperId });
        var secondCitation = client.SaveCitation(m34Project.Id, m34Draft.Id, new CitationSaveRequest { PaperId = m34SecondPaper.PaperId });
        var duplicateCitation = client.SaveCitation(m34Project.Id, m34Draft.Id, new CitationSaveRequest { PaperId = m34Paper.PaperId, Marker = "[P7]" });
        Check("drafts.saveCitation assigns distinct markers per node",
            firstCitation.Citation is { Marker: { Length: > 2 } } firstMarker
                && secondCitation.Citation is { Marker: { Length: > 2 } } secondMarker
                && duplicateCitation.Citation is { Marker: "[P7]" }
                && !string.Equals(firstMarker.Marker, secondMarker.Marker, StringComparison.Ordinal),
            $"first={firstCitation.Citation?.Marker} second={secondCitation.Citation?.Marker} duplicate={duplicateCitation.Citation?.Marker}");

        // Text order deliberately differs from ledger order, and [P9] has no node at all.
        var m34Source = $"\\documentclass{{article}}\n\\begin{{document}}\n先引 {secondCitation.Citation!.Marker}，再引 {firstCitation.Citation!.Marker}，散落 {duplicateCitation.Citation!.Marker}，孤立 [P9]。\n\\end{{document}}\n";
        var m34SavedDraft = client.SaveDraft(m34Project.Id, new DraftSaveRequest
        {
            Id = m34Draft.Id,
            Title = "Probe M3.4 draft",
            LatexSource = m34Source
        });

        var bibliography = client.GetBibliography(m34Project.Id, m34SavedDraft.Id);
        var mergedEntry = bibliography.Entries.Count > 1 ? bibliography.Entries[1] : null;
        Check("drafts.bibliography orders entries by the first marker appearance",
            bibliography.Entries.Count == 2
                && bibliography.Entries[0].PaperId == m34SecondPaper.PaperId
                && bibliography.Entries[1].PaperId == m34Paper.PaperId,
            $"entries={bibliography.Entries.Count} first={bibliography.Entries.FirstOrDefault()?.PaperId}");
        Check("drafts.bibliography merges duplicate nodes into aliases",
            mergedEntry is not null
                && mergedEntry.Aliases.Contains(duplicateCitation.Citation!.Marker, StringComparer.Ordinal),
            $"aliases={(mergedEntry is null ? "-" : string.Join(",", mergedEntry.Aliases))}");
        Check("drafts.bibliography renders entry text from the paper metadata",
            mergedEntry is not null
                && mergedEntry.Text.Contains("SciArk Probe", StringComparison.Ordinal)
                && mergedEntry.Text.Contains("Probe bibliography paper", StringComparison.Ordinal),
            $"text={mergedEntry?.Text}");
        Check("drafts.bibliography emits a complete thebibliography block",
            bibliography.Latex.Contains("\\begin{thebibliography}", StringComparison.Ordinal)
                && bibliography.Latex.Contains("\\end{thebibliography}", StringComparison.Ordinal)
                && bibliography.Latex.Contains("\\bibitem", StringComparison.Ordinal),
            $"latex={bibliography.Latex.Length} chars");
        Check("drafts.bibliography numbers the plain-text block",
            bibliography.PlainText.Contains("[1]", StringComparison.Ordinal)
                && bibliography.PlainText.Contains("[2]", StringComparison.Ordinal),
            $"plain={bibliography.PlainText.Length} chars");

        var renumber = client.RenumberCitations(m34Project.Id, m34SavedDraft.Id, m34Source);
        var renumberedMarkers = System.Text.RegularExpressions.Regex
            .Matches(renumber.Text, @"\[P(\d+)\]")
            .Select(match => match.Groups[1].Value)
            .ToArray();
        Check("drafts.renumberCitations renumbers by first appearance",
            renumber.Changed && renumberedMarkers.SequenceEqual(["1", "2", "3", "9"]),
            $"changed={renumber.Changed} markers={string.Join(",", renumberedMarkers)}");
        Check("drafts.renumberCitations reports the mapping for swapped markers",
            renumber.Mapping.Any(pair => pair.From == 2 && pair.To == 1),
            $"mapping={string.Join(",", renumber.Mapping.Select(pair => $"{pair.From}->{pair.To}"))}");
        Check("drafts.renumberCitations keeps orphan markers in the text",
            renumber.Orphans.Contains("[P9]", StringComparer.Ordinal)
                && renumber.Text.Contains("[P9]", StringComparison.Ordinal),
            $"orphans={string.Join(",", renumber.Orphans)}");

        var missingDraftRenumber = client.RenumberCitations(m34Project.Id, "probe-draft-that-does-not-exist", "正文 [P1] 与 [P2]。");
        Check("drafts.renumberCitations treats an unknown draft's markers as orphans",
            missingDraftRenumber.Orphans.Count >= 2,
            $"orphans={string.Join(",", missingDraftRenumber.Orphans)}");

        var fullExport = client.GetAnnotatedPdf(m34Project.Id, m34MultiPaper.PaperId);
        Check("papers.annotatedPdf exports the whole document with an empty includedPages",
            File.Exists(fullExport.Path) && fullExport.Pages == 2 && fullExport.IncludedPages.Count == 0,
            $"path={fullExport.Path} pages={fullExport.Pages} included={fullExport.IncludedPages.Count}");
        var subsetExport = client.GetAnnotatedPdf(m34Project.Id, m34MultiPaper.PaperId, [2, 1]);
        Check("papers.annotatedPdf keeps a page subset in the requested order",
            File.Exists(subsetExport.Path)
                && subsetExport.Pages == 2
                && subsetExport.IncludedPages.SequenceEqual([2, 1]),
            $"included={string.Join(",", subsetExport.IncludedPages)} pages={subsetExport.Pages}");
        var withNotes = client.GetAnnotatedPdf(m34Project.Id, m34MultiPaper.PaperId, [1]);
        Check("papers.annotatedPdf draws note marks when notes are included",
            File.Exists(withNotes.Path) && withNotes.Pages == 1 && withNotes.Annotations == 2,
            $"included={string.Join(",", withNotes.IncludedPages)} annotations={withNotes.Annotations}");
        var geometryOnly = client.GetAnnotatedPdf(m34Project.Id, m34MultiPaper.PaperId, [1], includeNotes: false);
        Check("papers.annotatedPdf renders geometry only when notes are excluded",
            File.Exists(geometryOnly.Path)
                && geometryOnly.Pages == 1
                && geometryOnly.IncludedPages.SequenceEqual([1])
                && geometryOnly.Annotations == 1,
            $"included={string.Join(",", geometryOnly.IncludedPages)} annotations={geometryOnly.Annotations}");
    }
    finally
    {
        try
        {
            File.Delete(m34Fixture);
            File.Delete(m34MultiFixture);
        }
        catch
        {
            // The fixtures live in the data directory; leftover files are harmless.
        }
    }
}

// ---------------------------------------------------------------------------------------------
// AI settings / DPAPI key / HTTP client / refinement (M4.1; the RPC block needs core 0.12.0)
// ---------------------------------------------------------------------------------------------
Console.WriteLine();
Console.WriteLine("AI settings / key / client (M4.1)");

static bool RawContains(byte[] bytes, string text) =>
    bytes.Length > 0 && Encoding.UTF8.GetString(bytes).Contains(text, StringComparison.Ordinal);

var defaultAiJson = JsonSerializer.Serialize(AiSettings.CreateDefault());
using (var aiDocument = JsonDocument.Parse(defaultAiJson))
{
    var root = aiDocument.RootElement;
    var keys = root.EnumerateObject().Select(property => property.Name).ToArray();
    Check("AiSettings JSON uses the camelCase contract keys",
        keys.SequenceEqual(["provider", "baseUrl", "model", "temperature", "maxTokens", "enabled"]),
        string.Join(",", keys));
    Check("AiSettings defaults match the M4.1 contract",
        root.GetProperty("provider").GetString() == "tokendance"
        && root.GetProperty("baseUrl").GetString() == "https://tokendance.space/gateway/v1"
        && root.GetProperty("model").GetString() == "deepseek-flash-latest"
        && Math.Abs(root.GetProperty("temperature").GetDouble() - 0.7) < 1e-9
        && root.GetProperty("maxTokens").GetInt32() == 2048
        && root.GetProperty("enabled").ValueKind == JsonValueKind.False,
        defaultAiJson);
}

var parsedAiSettings = JsonSerializer.Deserialize<AiSettings>(
    """{"provider":"openai","baseUrl":"https://api.openai.com/v1","model":"gpt-4o-mini","temperature":1.2,"maxTokens":4096,"enabled":true}""");
Check("AiSettings reads the contract JSON shape",
    parsedAiSettings is { Provider: "openai", Model: "gpt-4o-mini", MaxTokens: 4096, Enabled: true }
    && parsedAiSettings.BaseUrl == "https://api.openai.com/v1"
    && Math.Abs(parsedAiSettings.Temperature - 1.2) < 1e-9,
    $"provider={parsedAiSettings?.Provider} model={parsedAiSettings?.Model} maxTokens={parsedAiSettings?.MaxTokens}");

var probeChatRequest = new AiChatRequest
{
    Model = "stub-model",
    Messages = [AiChatMessage.User("ping")],
    Temperature = 0.3,
    MaxTokens = 256,
    Stream = false,
};
var probeChatRequestJson = JsonSerializer.Serialize(probeChatRequest);
using (var requestDocument = JsonDocument.Parse(probeChatRequestJson))
{
    var root = requestDocument.RootElement;
    var bodyKeys = root.EnumerateObject().Select(property => property.Name).ToArray();
    var firstMessage = root.GetProperty("messages").EnumerateArray().First();
    Check("chat request body has the OpenAI shape and stream=false",
        bodyKeys.SequenceEqual(["model", "messages", "temperature", "max_tokens", "stream"])
        && root.GetProperty("model").GetString() == "stub-model"
        && firstMessage.GetProperty("role").GetString() == "user"
        && firstMessage.GetProperty("content").GetString() == "ping"
        && Math.Abs(root.GetProperty("temperature").GetDouble() - 0.3) < 1e-9
        && root.GetProperty("max_tokens").GetInt32() == 256
        && root.GetProperty("stream").ValueKind == JsonValueKind.False,
        probeChatRequestJson);
}

string? capturedAuthorization = null;
string? capturedBody = null;
string? capturedUrl = null;
using (var stubClient = new AiClient(new ProbeHttpHandler(async request =>
{
    capturedUrl = request.RequestUri?.ToString();
    capturedAuthorization = request.Headers.Authorization?.ToString();
    capturedBody = request.Content is null ? null : await request.Content.ReadAsStringAsync();
    const string reply =
        """{"id":"stub-1","model":"stub-model-echo","choices":[{"index":0,"message":{"role":"assistant","content":"本地 stub 回复"},"finish_reason":"stop"}],"usage":{"prompt_tokens":7,"completion_tokens":3,"total_tokens":10}}""";
    return new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent(reply, Encoding.UTF8, "application/json"),
    };
})))
{
    var stubSettings = new AiSettings
    {
        Provider = "custom",
        BaseUrl = "http://127.0.0.1:18765/v1/",
        Model = "stub-model",
        Temperature = 0.2,
        MaxTokens = 128,
    };
    var stubResult = stubClient
        .ChatAsync(stubSettings, "sk-probe-not-real", [AiChatMessage.User("ping")])
        .GetAwaiter()
        .GetResult();

    Check("chat client posts to {baseUrl}/chat/completions with Bearer auth",
        capturedUrl == "http://127.0.0.1:18765/v1/chat/completions"
        && capturedAuthorization == "Bearer sk-probe-not-real",
        $"url={capturedUrl} auth={(capturedAuthorization is null ? "(missing)" : "Bearer ***")}");
    Check("chat client parses choices[0].message.content and usage",
        stubResult.Success
        && stubResult.Content == "本地 stub 回复"
        && stubResult.Model == "stub-model-echo"
        && stubResult.Usage?.TotalTokens == 10
        && stubResult.StatusCode == 200,
        $"success={stubResult.Success} content={stubResult.Content} model={stubResult.Model} total={stubResult.Usage?.TotalTokens} error={stubResult.Error}");
    Check("chat request body carries no API key",
        capturedBody is not null
        && capturedBody.Contains("\"max_tokens\":128", StringComparison.Ordinal)
        && capturedBody.Contains("\"stream\":false", StringComparison.Ordinal)
        && !capturedBody.Contains("sk-probe-not-real", StringComparison.Ordinal)
        && !capturedBody.Contains("apiKey", StringComparison.OrdinalIgnoreCase),
        capturedBody);
}

var statusMappings = new (int Status, string Expected)[]
{
    (401, "密钥无效或未授权"),
    (403, "无权访问该模型"),
    (404, "地址或模型不存在"),
    (429, "请求过多"),
    (500, "服务端错误"),
};
foreach (var (httpStatus, expected) in statusMappings)
{
    using var statusClient = new AiClient(new ProbeHttpHandler(_ => Task.FromResult(new HttpResponseMessage((HttpStatusCode)httpStatus)
    {
        Content = new StringContent("{\"error\":\"stub\"}", Encoding.UTF8, "application/json"),
    })));
    var mapped = statusClient
        .ChatAsync(
            new AiSettings { BaseUrl = "http://127.0.0.1:18765/v1", Model = "stub-model" },
            "sk-probe-not-real",
            [AiChatMessage.User("ping")])
        .GetAwaiter()
        .GetResult();
    Check($"HTTP {httpStatus} maps to the Chinese contract message",
        !mapped.Success
        && mapped.StatusCode == httpStatus
        && mapped.Error?.Contains(expected, StringComparison.Ordinal) == true,
        $"success={mapped.Success} status={mapped.StatusCode} error={mapped.Error}");
}

var authorizeUri = TokenDanceOAuth.BuildAuthorizeUri("http://127.0.0.1:51423/callback", "test-challenge");
var authorizeQuery = authorizeUri.Query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries)
    .Select(part => part.Split('=', 2))
    .ToDictionary(pair => Uri.UnescapeDataString(pair[0]), pair => Uri.UnescapeDataString(pair[1]));
Check("TokenDance OAuth URL carries official app_url, key_name and S256 PKCE",
    TokenDanceOAuth.AppUrl == "https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2"
    && TokenDanceOAuth.KeyName == "SciArk"
    && authorizeUri.Scheme == "https"
    && authorizeUri.Host == "tokendance.space"
    && authorizeUri.AbsolutePath == "/auth"
    && authorizeQuery.GetValueOrDefault("callback_url") == "http://127.0.0.1:51423/callback"
    && authorizeQuery.GetValueOrDefault("code_challenge") == "test-challenge"
    && authorizeQuery.GetValueOrDefault("code_challenge_method") == "S256"
    && authorizeQuery.GetValueOrDefault("key_name") == "SciArk"
    && authorizeQuery.GetValueOrDefault("app_url") == "https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2"
    && authorizeQuery.GetValueOrDefault("app_url") == TokenDanceOAuth.AppUrl,
    authorizeUri.AbsoluteUri);

const string tokenDanceReply =
    """{"id":"stub-1","model":"stub-model-echo","choices":[{"index":0,"message":{"role":"assistant","content":"本地 stub 回复"},"finish_reason":"stop"}],"usage":{"prompt_tokens":7,"completion_tokens":3,"total_tokens":10}}""";

string? capturedTokenDanceAppUrl = null;
using (var tokenDanceClient = new AiClient(new ProbeHttpHandler(request =>
{
    capturedTokenDanceAppUrl = request.Headers.TryGetValues("X-App-URL", out var values) ? values.FirstOrDefault() : null;
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent(tokenDanceReply, Encoding.UTF8, "application/json"),
    });
})))
{
    var tokenDanceResult = tokenDanceClient
        .ChatAsync(
            new AiSettings { Provider = "tokendance", BaseUrl = TokenDanceOAuth.BaseUrl, Model = TokenDanceOAuth.DefaultChatModel },
            "sk-probe-not-real",
            [AiChatMessage.User("ping")])
        .GetAwaiter()
        .GetResult();
    Check("legacy AiClient sends X-App-URL attribution to TokenDance",
        tokenDanceResult.Success
        && capturedTokenDanceAppUrl == TokenDanceOAuth.AppUrl
        && capturedTokenDanceAppUrl == "https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2",
        $"success={tokenDanceResult.Success} X-App-URL={capturedTokenDanceAppUrl}");
}

var recoveryMappings = new (string Action, string Expected)[]
{
    ("top_up_balance", "余额不足"),
    ("reauthorize_api_key", "重新连接 TokenDance 账户"),
    ("api_key_quota", "周期额度已用完"),
};
var tokenDanceProfile = new ModelProfile
{
    Id = "probe-tokendance",
    Label = "Probe TokenDance",
    Kind = "chat",
    Transport = "openai",
    BaseUrl = TokenDanceOAuth.BaseUrl,
    Model = TokenDanceOAuth.DefaultChatModel,
    Enabled = true,
};
string? capturedGatewayAppUrl = null;
using (var tokenDanceGateway = new ModelGateway(new ProbeHttpHandler(request =>
{
    capturedGatewayAppUrl = request.Headers.TryGetValues("X-App-URL", out var values) ? values.FirstOrDefault() : null;
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent(tokenDanceReply, Encoding.UTF8, "application/json"),
    });
})))
{
    var gatewayResult = tokenDanceGateway
        .ChatAsync(tokenDanceProfile, "sk-probe-not-real", [ModelChatMessage.User("ping")])
        .GetAwaiter()
        .GetResult();
    Check("ModelGateway sends X-App-URL attribution to TokenDance",
        gatewayResult.Success && capturedGatewayAppUrl == TokenDanceOAuth.AppUrl,
        $"success={gatewayResult.Success} X-App-URL={capturedGatewayAppUrl}");
}

foreach (var (action, expected) in recoveryMappings)
{
    using var recoveryClient = new AiClient(new ProbeHttpHandler(_ =>
    {
        var response = new HttpResponseMessage((HttpStatusCode)402)
        {
            Content = new StringContent("{\"error\":\"stub\"}", Encoding.UTF8, "application/json"),
        };
        response.Headers.TryAddWithoutValidation("TokenDance-Recovery-Action", action);
        return Task.FromResult(response);
    }));
    var legacyMapped = recoveryClient
        .ChatAsync(
            new AiSettings { BaseUrl = TokenDanceOAuth.BaseUrl, Model = TokenDanceOAuth.DefaultChatModel },
            "sk-probe-not-real",
            [AiChatMessage.User("ping")])
        .GetAwaiter()
        .GetResult();
    Check($"legacy AiClient maps TokenDance-Recovery-Action {action}",
        !legacyMapped.Success && legacyMapped.Error?.Contains(expected, StringComparison.Ordinal) == true,
        legacyMapped.Error);

    using var recoveryGateway = new ModelGateway(new ProbeHttpHandler(_ =>
    {
        var response = new HttpResponseMessage((HttpStatusCode)402)
        {
            Content = new StringContent("{\"error\":\"stub\"}", Encoding.UTF8, "application/json"),
        };
        response.Headers.TryAddWithoutValidation("TokenDance-Recovery-Action", action);
        return Task.FromResult(response);
    }));
    var gatewayMapped = recoveryGateway
        .ChatAsync(tokenDanceProfile, "sk-probe-not-real", [ModelChatMessage.User("ping")])
        .GetAwaiter()
        .GetResult();
    Check($"ModelGateway maps TokenDance-Recovery-Action {action}",
        !gatewayMapped.Success && gatewayMapped.Error?.Contains(expected, StringComparison.Ordinal) == true,
        gatewayMapped.Error);
}

Check("provider validation accepts the supported contract values",
    AiSettings.IsKnownProvider("tokendance")
    && AiSettings.IsKnownProvider("deepseek")
    && AiSettings.IsKnownProvider(" OpenAI ")
    && AiSettings.IsKnownProvider("custom")
    && !AiSettings.IsKnownProvider("anthropic")
    && !AiSettings.IsKnownProvider(null));

var clampedSettings = new AiSettings
{
    Temperature = 9,
    MaxTokens = 0,
    BaseUrl = "https://tokendance.space/gateway/v1/",
    Model = "  deepseek-flash-latest  ",
}.Normalize();
Check("settings normalization clamps temperature/maxTokens and trims strings",
    clampedSettings.Temperature == 2
    && clampedSettings.MaxTokens == 1
    && clampedSettings.BaseUrl == "https://tokendance.space/gateway/v1"
    && clampedSettings.Model == "deepseek-flash-latest",
    $"t={clampedSettings.Temperature} max={clampedSettings.MaxTokens} base={clampedSettings.BaseUrl} model={clampedSettings.Model}");

var badProviderRejected = !new AiSettings { Provider = "bogus" }.TryValidateForRequest(out var badProviderError)
    && badProviderError!.Contains("服务商", StringComparison.Ordinal);
var badUrlRejected = !new AiSettings { BaseUrl = "ftp://example.com/v1" }.TryValidateForRequest(out var badUrlError)
    && badUrlError!.Contains("baseUrl", StringComparison.Ordinal);
Check("request pre-flight rejects an unknown provider and a non-http baseUrl",
    badProviderRejected && badUrlRejected,
    $"{badProviderError} / {badUrlError}");

var keyCandidates = AiKeyStore.KeyFileCandidates();
Check("ai-key.bin candidates mirror the campus session order",
    keyCandidates.Count is >= 1 and <= 3
    && keyCandidates.All(path => Path.GetFileName(path) == "ai-key.bin")
    && keyCandidates[0] == Path.Combine(CampusSessionStore.SessionDirectory, "ai-key.bin")
    && keyCandidates[^1] == Path.Combine(Path.GetTempPath(), "SciArk", "ai-key.bin"),
    string.Join(" | ", keyCandidates));

if (OperatingSystem.IsWindows())
{
    // Keep the test file inside the probe data directory: the sandbox may deny writes to %TEMP%.
    var keyDirectory = string.IsNullOrWhiteSpace(requestedDataDir) ? AppContext.BaseDirectory : requestedDataDir;
    var keyPath = Path.Combine(keyDirectory, $"probe-ai-key-{Guid.NewGuid():N}.bin");
    var probeKey = "sk-probe-not-real-" + Guid.NewGuid().ToString("N");
    var keySaved = AiKeyStore.TrySave(probeKey, out var keySaveError, keyPath);
    var keyLoadedOk = AiKeyStore.TryLoad(out var loadedKey, out var keyLoadError, keyPath);
    var keyBytes = keySaved && File.Exists(keyPath) ? File.ReadAllBytes(keyPath) : [];
    var plaintextVisible = RawContains(keyBytes, probeKey);
    var keyCleared = AiKeyStore.TryDeleteFile(keyPath, out var keyDeleteError) && !File.Exists(keyPath);
    Check("DPAPI ai-key.bin round-trips and never stores plaintext",
        keySaved && keyLoadedOk && loadedKey == probeKey && !plaintextVisible && keyCleared,
        $"saved={keySaved} loaded={keyLoadedOk} plaintext={plaintextVisible} cleared={keyCleared} errors={keySaveError ?? keyLoadError ?? keyDeleteError}");
}
else
{
    Check("DPAPI ai-key.bin round-trips and never stores plaintext", false, "not running on Windows");
}

var probePage = new CampusPageProbe
{
    Url = "https://example.edu/search?q=test",
    Title = "检索结果",
    Source = "probe-fixture",
    Text = "SECRET-PAGE-BODY 不应出现在提示中",
    Forms =
    [
        new CampusPageForm
        {
            Selector = "form#search",
            Method = "get",
            Inputs =
            [
                new CampusPageFormInput { Name = "q", Type = "text", Selector = "input#q" },
            ],
        },
    ],
    Candidates =
    [
        new CampusPageCandidate { Selector = "article.item", Count = 3, SampleTitles = ["标题 A", "标题 B"] },
    ],
};
var heuristicSchema = new CampusPageSchema
{
    QueryInputSelector = "input#q",
    SubmitSelector = "button[type=submit]",
    ItemSelector = "li.result",
    TitleSelector = "h3.title",
    LinkSelector = "a.link",
    AuthorsSelector = ".authors",
    YearSelector = ".year",
    VenueSelector = ".venue",
    AbstractSelector = ".abstract",
    NextPageSelector = "a.next",
    Confidence = 0.55,
    Notes = "heuristic",
};
var aiReply =
    """{"fields":{"queryInputSelector":"input#q","itemSelector":"article.item","titleSelector":".invented-title","authorsSelector":null},"notes":"stub 推断"}""";
var refined = AiRefinement.Apply(probePage, heuristicSchema, aiReply, "stub-model");
Check("AI refinement keeps only selectors that appeared in the probe",
    refined.Success
    && refined.AppliedCount == 2
    && refined.DroppedCount == 1
    && refined.KeptCount == 8
    && refined.Schema.QueryInputSelector == "input#q"
    && refined.Schema.ItemSelector == "article.item"
    && refined.Schema.TitleSelector == "h3.title"
    && refined.Schema.AuthorsSelector == ".authors",
    $"success={refined.Success} applied={refined.AppliedCount} dropped={refined.DroppedCount} kept={refined.KeptCount} notes={refined.Notes}");
Check("AI refinement marks the stored schema as AI-generated",
    refined.Schema.GeneratedBy == "ai"
    && refined.Schema.AiModel == "stub-model"
    && refined.Schema.Confidence == 0.55,
    $"by={refined.Schema.GeneratedBy} model={refined.Schema.AiModel} confidence={refined.Schema.Confidence}");

var refinementPrompt = AiRefinement.BuildPrompt(probePage);
Check("AI refinement prompt is bounded, JSON-shaped and never carries page text",
    refinementPrompt.Length <= AiRefinement.MaxPromptChars
    && refinementPrompt.Contains("\"itemSelector\"", StringComparison.Ordinal)
    && refinementPrompt.Contains("article.item", StringComparison.Ordinal)
    && !refinementPrompt.Contains("SECRET-PAGE-BODY", StringComparison.Ordinal)
    && !refinementPrompt.Contains(probePage.Text, StringComparison.Ordinal),
    $"length={refinementPrompt.Length}");

var inventedOnly = AiRefinement.Apply(
    probePage,
    heuristicSchema,
    """{"fields":{"itemSelector":".nope","titleSelector":"div.fake"},"notes":"x"}""",
    "stub-model");
Check("AI refinement failure keeps the heuristic schema untouched",
    !inventedOnly.Success
    && !string.IsNullOrWhiteSpace(inventedOnly.Error)
    && ReferenceEquals(inventedOnly.Schema, heuristicSchema)
    && heuristicSchema.GeneratedBy == "heuristic",
    $"success={inventedOnly.Success} error={inventedOnly.Error}");

if (status.IsReady)
{
    AiSettings? originalAiSettings = null;
    try
    {
        originalAiSettings = client.GetAiSettings();
        Check("ai.settings returns a complete contract-shaped object",
            AiSettings.IsKnownProvider(originalAiSettings.Provider)
            && !string.IsNullOrWhiteSpace(originalAiSettings.BaseUrl)
            && !string.IsNullOrWhiteSpace(originalAiSettings.Model)
            && originalAiSettings.Temperature is >= 0 and <= 2
            && originalAiSettings.MaxTokens is >= 1 and <= 32768,
            $"provider={originalAiSettings.Provider} baseUrl={originalAiSettings.BaseUrl} model={originalAiSettings.Model}");

        var savedAi = client.SaveAiSettings(new AiSettings
        {
            Provider = "custom",
            BaseUrl = "http://127.0.0.1:18765/v1/",
            Model = "stub-probe-model",
            Temperature = 0.5,
            MaxTokens = 512,
            Enabled = true,
        });
        Check("ai.saveSettings trims baseUrl and returns the stored shape",
            savedAi.Provider == "custom"
            && savedAi.BaseUrl == "http://127.0.0.1:18765/v1"
            && savedAi.Model == "stub-probe-model"
            && Math.Abs(savedAi.Temperature - 0.5) < 1e-9
            && savedAi.MaxTokens == 512
            && savedAi.Enabled,
            $"provider={savedAi.Provider} baseUrl={savedAi.BaseUrl} model={savedAi.Model} enabled={savedAi.Enabled}");

        var reloadedAi = client.GetAiSettings();
        Check("ai.settings reads back the saved shape",
            reloadedAi.Provider == "custom"
            && reloadedAi.Model == "stub-probe-model"
            && reloadedAi.MaxTokens == 512
            && reloadedAi.Enabled,
            $"provider={reloadedAi.Provider} model={reloadedAi.Model} maxTokens={reloadedAi.MaxTokens}");

        var invalidRejected = false;
        string? invalidCode = null;
        string? invalidMessage = null;
        try
        {
            client.SaveAiSettings(new AiSettings { Provider = "bogus" });
        }
        catch (NativeCoreException ex)
        {
            invalidRejected = true;
            invalidCode = ex.Code;
            invalidMessage = ex.Message;
        }

        Check("ai.saveSettings rejects an unknown provider with invalid_params",
            invalidRejected
            && invalidCode == "invalid_params"
            && invalidMessage?.Contains("provider", StringComparison.Ordinal) == true,
            $"code={invalidCode} message={invalidMessage}");
    }
    catch (NativeCoreException ex)
    {
        Check("ai.settings / ai.saveSettings are implemented (core >= 0.12.0)", false,
            $"code={ex.Code} message={ex.Message}");
    }
    finally
    {
        if (originalAiSettings is not null)
        {
            try
            {
                client.SaveAiSettings(originalAiSettings);
            }
            catch (NativeCoreException ex)
            {
                Console.WriteLine($"  NOTE  could not restore AI settings: {ex.Code}");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// M4.2 compute jobs (contract 1, core 0.13.0): DTO rules, log batching, artifact scanning,
// path containment, runtime detection and the real process runner (against a fake gateway).
// ---------------------------------------------------------------------------------------
{
    var jobsDataRoot = Path.Combine(
        Environment.GetEnvironmentVariable("SCIARK_DATA_DIR") is { Length: > 0 } dataDirOverride
            ? dataDirOverride
            : AppContext.BaseDirectory,
        "probe-jobs");
    Directory.CreateDirectory(jobsDataRoot);

    static string? ResolveProbePython()
    {
        var explicitPath = Environment.GetEnvironmentVariable("SCIARK_PROBE_PYTHON");
        if (!string.IsNullOrWhiteSpace(explicitPath) && File.Exists(explicitPath))
        {
            return Path.GetFullPath(explicitPath);
        }

        var detected = JobRuntimeDetector.DetectPython();
        if (detected.Available)
        {
            return detected.ExecutablePath;
        }

        var roots = new[]
        {
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Python"),
            Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),
        };
        foreach (var root in roots)
        {
            try
            {
                if (!Directory.Exists(root))
                {
                    continue;
                }

                foreach (var directory in Directory.EnumerateDirectories(root, "Python3*"))
                {
                    var exePath = Path.Combine(directory, "python.exe");
                    if (File.Exists(exePath) && JobRuntimeDetector.DetectPython(exePath).Available)
                    {
                        return exePath;
                    }
                }
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
            }
        }

        return null;
    }

    static void WriteProbeScript(string projectRoot, string name, string content)
    {
        var scriptDirectory = Path.Combine(projectRoot, "scripts");
        Directory.CreateDirectory(scriptDirectory);
        File.WriteAllText(
            Path.Combine(scriptDirectory, name),
            content.ReplaceLineEndings("\n"),
            new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
    }

    static async Task<string?> WaitForProbeJobAsync(ProbeJobGateway gateway, string projectId, int afterCount, int timeoutMs)
    {
        var deadline = DateTimeOffset.UtcNow.AddMilliseconds(timeoutMs);
        while (DateTimeOffset.UtcNow < deadline)
        {
            var jobs = gateway.ListJobs(projectId, JobLimits.MaxListLimit);
            if (jobs.Count > afterCount)
            {
                return jobs[0].Id;
            }

            await Task.Delay(50);
        }

        return null;
    }

    // ---- contracts --------------------------------------------------------------------
    Check("job kinds accept only their contract extensions",
        JobKinds.AcceptsScriptPath(JobKinds.Python, "run.py")
        && JobKinds.AcceptsScriptPath(JobKinds.Python, "run.PYW")
        && !JobKinds.AcceptsScriptPath(JobKinds.Python, "run.r")
        && JobKinds.AcceptsScriptPath(JobKinds.R, "plot.R")
        && !JobKinds.AcceptsScriptPath(JobKinds.R, "plot.py")
        && JobKinds.AcceptsScriptPath(JobKinds.Shell, "make")
        && JobKinds.AcceptsScriptPath(JobKinds.Shell, "run.ps1")
        && !JobKinds.AcceptsScriptPath(JobKinds.Shell, "run.exe"));

    Check("job status machine matches core transitions",
        JobStatuses.CanTransition(JobStatuses.Queued, JobStatuses.Running)
        && JobStatuses.CanTransition(JobStatuses.Queued, JobStatuses.Cancelled)
        && JobStatuses.CanTransition(JobStatuses.Running, JobStatuses.Succeeded)
        && !JobStatuses.CanTransition(JobStatuses.Queued, JobStatuses.Succeeded)
        && !JobStatuses.CanTransition(JobStatuses.Succeeded, JobStatuses.Running)
        && JobStatuses.IsTerminal(JobStatuses.Interrupted)
        && !JobStatuses.IsTerminal(JobStatuses.Running));

    var validRequest = CreateJobRequest.CreateDefault(JobKinds.Python, "聚合分析", "scripts/run.py");
    validRequest.Args = ["--fast", "42"];
    var badKindRequest = CreateJobRequest.CreateDefault("julia", "聚合分析", "scripts/run.py");
    var badTitleRequest = CreateJobRequest.CreateDefault(JobKinds.Python, new string('长', 121), "scripts/run.py");
    var badTimeoutRequest = CreateJobRequest.CreateDefault(JobKinds.Python, "聚合分析", "scripts/run.py");
    badTimeoutRequest.TimeoutSeconds = 0;
    var tooManyArgsRequest = CreateJobRequest.CreateDefault(JobKinds.Python, "聚合分析", "scripts/run.py");
    tooManyArgsRequest.Args = [.. Enumerable.Repeat("x", 21)];
    var badExtensionRequest = CreateJobRequest.CreateDefault(JobKinds.R, "画图", "scripts/run.py");

    Check("create request validation mirrors the core rules",
        validRequest.TryValidate(out _)
        && !badKindRequest.TryValidate(out _)
        && !badTitleRequest.TryValidate(out _)
        && !badTimeoutRequest.TryValidate(out _)
        && !tooManyArgsRequest.TryValidate(out _)
        && !badExtensionRequest.TryValidate(out _));

    var patchWire = new JobPatch()
        .WithStatus(JobStatuses.Running)
        .WithExitCode(0)
        .WithArtifacts([new JobArtifact("out/table.csv", 12)])
        .ToWire();
    Check("job patch wire only carries the fields that were set",
        patchWire.Count == 3
        && patchWire.ContainsKey("status")
        && patchWire.ContainsKey("exitCode")
        && patchWire.ContainsKey("artifacts")
        && !patchWire.ContainsKey("logChunk"),
        string.Join(",", patchWire.Keys));

    Check("job times render durations and ISO stamps",
        JobTimes.FormatDuration("2026-01-01T00:00:00Z", "2026-01-01T00:00:12.5Z") == "12.5 秒"
        && JobTimes.FormatDuration("2026-01-01T00:00:00Z", "2026-01-01T00:02:30Z") == "2 分 30 秒"
        && JobTimes.FormatDuration(null, null).Length == 0
        && JobTimes.TryParse(JobTimes.NowIso(), out _));

    // ---- log batcher ------------------------------------------------------------------
    var batcher = new JobLogBatcher();
    batcher.AppendLine("first line");
    batcher.AppendLine("second line");
    var batcherNow = DateTimeOffset.UtcNow;
    var earlyTake = batcher.Take(batcherNow);
    var laterTake = batcher.Take(batcherNow.AddMilliseconds(300));
    Check("log batcher holds lines until the 250 ms window elapses",
        earlyTake is null && laterTake == "first line\nsecond line\n" && !batcher.HasPending,
        $"early={earlyTake?.Length.ToString() ?? "null"} later={laterTake?.Length.ToString() ?? "null"}");

    var oversizeBatcher = new JobLogBatcher();
    oversizeBatcher.Append(new string('x', 70_000));
    var oversizeChunk = oversizeBatcher.Take(DateTimeOffset.UtcNow);
    Check("log batcher splits output that exceeds the 60000 char cap",
        oversizeChunk is { Length: JobLogBatcher.MaxChunkChars } && oversizeBatcher.PendingChars == 10_000,
        $"chunk={oversizeChunk?.Length} pending={oversizeBatcher.PendingChars}");

    // ---- artifact scanner -------------------------------------------------------------
    var scanRoot = Path.Combine(jobsDataRoot, "scan");
    if (Directory.Exists(scanRoot))
    {
        Directory.Delete(scanRoot, recursive: true);
    }

    Directory.CreateDirectory(Path.Combine(scanRoot, "out"));
    File.WriteAllText(Path.Combine(scanRoot, JobPaths.LogFileName), "runner log");
    File.WriteAllText(Path.Combine(scanRoot, "result.txt"), "three");
    File.WriteAllText(Path.Combine(scanRoot, "out", "table.csv"), "x,y\n1,2\n");
    var scannedArtifacts = JobArtifactScanner.Scan(scanRoot);
    Check("artifact scanner reports nested files, skips job.log and sorts by name",
        scannedArtifacts.Count == 2
        && scannedArtifacts[0].Name == "out/table.csv"
        && scannedArtifacts[1].Name == "result.txt"
        && scannedArtifacts[1].Bytes == 5,
        string.Join(",", scannedArtifacts.Select(a => $"{a.Name}:{a.Bytes}")));

    // ---- paths ------------------------------------------------------------------------
    var probeProjectRoot = Path.Combine(jobsDataRoot, "project");
    Directory.CreateDirectory(Path.Combine(probeProjectRoot, "scripts"));
    File.WriteAllText(Path.Combine(probeProjectRoot, "scripts", "run.py"), "print('probe')");
    File.WriteAllText(Path.Combine(probeProjectRoot, "scripts", "quick.ps1"), "Write-Output 'probe'");
    File.WriteAllText(Path.Combine(probeProjectRoot, "outside-marker.txt"), "x");

    var probeProject = new ProjectSummary
    {
        Id = "probe-project",
        Title = "M4.2 探针项目",
        FilePath = probeProjectRoot,
    };

    var resolvedProjectDir = JobPaths.ResolveProjectDirectory(probeProject, jobsDataRoot);
    var scriptResolved = JobPaths.TryResolveScript(probeProjectRoot, "scripts/run.py", out var probeScriptPath, out _);
    var escapeRejected = !JobPaths.TryResolveScript(probeProjectRoot, "..\\escape.py", out _, out _);
    var missingRejected = !JobPaths.TryResolveScript(probeProjectRoot, "scripts/missing.py", out _, out _);
    var artifactsResolved = JobPaths.TryResolveArtifactsDirectory(probeProjectRoot, null, "job-1", out var probeArtifactsPath, out _);
    Check("job paths stay inside the project folder and reject escapes",
        string.Equals(Path.GetFullPath(resolvedProjectDir).TrimEnd(Path.DirectorySeparatorChar), Path.GetFullPath(probeProjectRoot).TrimEnd(Path.DirectorySeparatorChar), StringComparison.OrdinalIgnoreCase)
        && scriptResolved && escapeRejected && missingRejected && artifactsResolved
        && JobPaths.IsInside(probeProjectRoot, probeArtifactsPath)
        && JobPaths.ToProjectRelative(probeProjectRoot, probeArtifactsPath) == "jobs/job-1",
        $"script={probeScriptPath} artifacts={JobPaths.ToProjectRelative(probeProjectRoot, probeArtifactsPath)}");

    var shellPlanOk = ComputeJobRunner.TryCreatePlan(
        probeProject, jobsDataRoot,
        CreateJobRequest.CreateDefault(JobKinds.Shell, "规划校验", "scripts/quick.ps1"),
        new JobRuntimesSettings(), out _, out var shellPlanError);
    var missingPlanRejected = !ComputeJobRunner.TryCreatePlan(
        probeProject, jobsDataRoot,
        CreateJobRequest.CreateDefault(JobKinds.Shell, "规划校验", "scripts/missing.ps1"),
        new JobRuntimesSettings(), out _, out var missingPlanError);
    Check("runner plan resolves a shell script and explains missing ones",
        shellPlanOk && missingPlanRejected
        && missingPlanError?.Contains("不存在", StringComparison.Ordinal) == true,
        shellPlanError ?? missingPlanError);

    // ---- runtime detection ------------------------------------------------------------
    var detectedPython = JobRuntimeDetector.DetectPython();
    var detectedR = JobRuntimeDetector.DetectR();
    Check("runtime detection reports python and R with actionable hints",
        (detectedPython.Available ? detectedPython.Version.Contains("Python", StringComparison.OrdinalIgnoreCase) : detectedPython.Hint.Contains("Python", StringComparison.Ordinal))
        && (detectedR.Available ? detectedR.Version.Length > 0 : detectedR.Hint.Contains("Rscript", StringComparison.Ordinal)),
        $"python={(detectedPython.Available ? detectedPython.Version : detectedPython.Hint)} | r={(detectedR.Available ? detectedR.Version : detectedR.Hint)}");

    var probePythonPath = ResolveProbePython();
    if (probePythonPath is null)
    {
        Console.WriteLine("  NOTE  no python.exe found; set SCIARK_PROBE_PYTHON to cover the real-process runner checks.");
    }
    else
    {
        var pythonRuntime = JobRuntimeDetector.DetectPython(probePythonPath);
        Check("manual python path is detected with its version",
            pythonRuntime.Available
                && (Path.GetFileName(pythonRuntime.ExecutablePath).Equals("python.exe", StringComparison.OrdinalIgnoreCase)
                    || Path.GetFileName(pythonRuntime.ExecutablePath).Equals("python3.exe", StringComparison.OrdinalIgnoreCase)
                    || Path.GetFileName(pythonRuntime.ExecutablePath).Equals("python3.cmd", StringComparison.OrdinalIgnoreCase)),
            $"path={pythonRuntime.ExecutablePath} version={pythonRuntime.Version}");

        var jobGateway = new ProbeJobGateway();
        using var runner = new ComputeJobRunner(jobGateway);

        JobStartPlan PlanFor(string scriptName, params string[] args)
        {
            var request = CreateJobRequest.CreateDefault(JobKinds.Python, $"探针任务 {scriptName}", $"scripts/{scriptName}");
            request.Args = [.. args];
            return new JobStartPlan
            {
                Project = probeProject,
                ProjectDirectory = probeProjectRoot,
                ScriptFullPath = Path.Combine(probeProjectRoot, "scripts", scriptName),
                Request = request,
                Runtime = pythonRuntime,
            };
        }

        WriteProbeScript(probeProjectRoot, "ok.py", """
            import os
            import sys

            argument = sys.argv[1] if len(sys.argv) > 1 else "none"
            print(f"probe job {argument}")
            os.makedirs("out", exist_ok=True)
            with open("result.txt", "w", encoding="utf-8") as handle:
                handle.write("probe artifact\n")
            with open(os.path.join("out", "table.csv"), "w", encoding="utf-8") as handle:
                handle.write("x,y\n1,2\n")
            print("probe job done")
            """);
        WriteProbeScript(probeProjectRoot, "sleep.py", """
            import time

            print("sleeping", flush=True)
            time.sleep(20)
            """);
        WriteProbeScript(probeProjectRoot, "exit3.py", """
            import sys

            print("boom", file=sys.stderr)
            sys.exit(3)
            """);
        WriteProbeScript(probeProjectRoot, "long.py", """
            import time

            print("long running", flush=True)
            time.sleep(30)
            """);
        WriteProbeScript(probeProjectRoot, "quick.py", """
            import time

            print("quick", flush=True)
            time.sleep(0.4)
            """);

        var okJob = await runner.RunAsync(PlanFor("ok.py", "42"));
        Check("runner executes a real python job and reports success",
            okJob.Status == JobStatuses.Succeeded
            && okJob.ExitCode == 0
            && okJob.LogBytes > 0
            && okJob.LogTail.Contains("probe job 42", StringComparison.Ordinal)
            && okJob.StartedAt is not null
            && okJob.FinishedAt is not null,
            $"status={okJob.Status} exit={okJob.ExitCode} logBytes={okJob.LogBytes}");
        Check("runner scans artifacts and keeps the job log on disk",
            okJob.Artifacts.Any(a => a.Name == "result.txt")
            && okJob.Artifacts.Any(a => a.Name == "out/table.csv")
            && File.Exists(Path.Combine(probeProjectRoot, "jobs", okJob.Id, JobPaths.LogFileName))
            && !okJob.Artifacts.Any(a => a.Name == JobPaths.LogFileName),
            string.Join(",", okJob.Artifacts.Select(a => a.Name)));

        var timeoutPlan = PlanFor("sleep.py");
        timeoutPlan.Request.TimeoutSeconds = 2;
        var timeoutWatch = System.Diagnostics.Stopwatch.StartNew();
        var timedOutJob = await runner.RunAsync(timeoutPlan);
        timeoutWatch.Stop();
        Check("runner enforces timeoutSeconds by killing the process tree",
            timedOutJob.Status == JobStatuses.Failed
            && timedOutJob.ExitCode == -1
            && timedOutJob.Message.Contains("超过", StringComparison.Ordinal)
            && timeoutWatch.Elapsed < TimeSpan.FromSeconds(15),
            $"elapsed={timeoutWatch.Elapsed.TotalSeconds:0.0}s message={timedOutJob.Message}");

        var failedJob = await runner.RunAsync(PlanFor("exit3.py"));
        Check("runner records a non-zero exit code as failed",
            failedJob.Status == JobStatuses.Failed
            && failedJob.ExitCode == 3
            && failedJob.Message.Contains("3", StringComparison.Ordinal),
            $"status={failedJob.Status} exit={failedJob.ExitCode}");

        var jobsBeforeCancel = jobGateway.ListJobs(probeProject.Id, JobLimits.MaxListLimit).Count;
        var cancelTask = runner.RunAsync(PlanFor("long.py"));
        var longJobId = await WaitForProbeJobAsync(jobGateway, probeProject.Id, jobsBeforeCancel, 5_000);
        await Task.Delay(300);
        var cancelAccepted = longJobId is not null && runner.Cancel(longJobId);
        var cancelledJob = await cancelTask;
        Check("runner cancels a running job and marks it cancelled",
            cancelAccepted && cancelledJob.Status == JobStatuses.Cancelled && cancelledJob.ExitCode == -1,
            $"accepted={cancelAccepted} status={cancelledJob.Status} exit={cancelledJob.ExitCode}");

        var firstJob = runner.RunAsync(PlanFor("quick.py"));
        var secondJob = runner.RunAsync(PlanFor("quick.py"));
        await Task.WhenAll(firstJob, secondJob);
        Check("runner runs at most one job per project at a time",
            jobGateway.MaxConcurrentRunning == 1
            && firstJob.Result.Status == JobStatuses.Succeeded
            && secondJob.Result.Status == JobStatuses.Succeeded,
            $"maxConcurrent={jobGateway.MaxConcurrentRunning}");
    }

    // ---- live core RPCs ---------------------------------------------------------------
    if (status.IsReady)
    {
        try
        {
            var jobsProject = client.CreateProject(new CreateProjectRequest
            {
                Title = "M4.2 计算任务探针",
                Field = "计算科学",
                Question = "jobs.* 冒烟测试",
                Summary = "Project created by SciArk.NativeCore.Probe for the M4.2 compute jobs checks.",
            });

            var createdJob = client.CreateJob(jobsProject.Id, new CreateJobRequest
            {
                Kind = JobKinds.Python,
                Title = "探针任务",
                ScriptPath = "scripts/probe.py",
                Args = ["--fast"],
                TimeoutSeconds = 120,
            });
            Check("jobs.create stores a queued contract-shaped job",
                createdJob.Id.Length > 0
                && createdJob.ProjectId == jobsProject.Id
                && createdJob.Status == JobStatuses.Queued
                && createdJob.ExitCode is null
                && createdJob.LogBytes == 0
                && createdJob.TimeoutSeconds == 120
                && createdJob.CreatedAt.Length > 0,
                $"id={createdJob.Id} status={createdJob.Status} timeout={createdJob.TimeoutSeconds}");

            var runningJob = client.UpdateJob(jobsProject.Id, createdJob.Id, new JobPatch()
                .WithStatus(JobStatuses.Running)
                .WithStartedAt(JobTimes.NowIso())
                .WithLogChunk("你好，计算任务\n"));
            Check("jobs.update appends logChunk and counts UTF-8 bytes",
                runningJob.Status == JobStatuses.Running
                && runningJob.LogTail.Contains("你好", StringComparison.Ordinal)
                && runningJob.LogBytes == 22,
                $"logBytes={runningJob.LogBytes} tail={runningJob.LogTail.TrimEnd()}");

            var finishedJob = client.UpdateJob(jobsProject.Id, createdJob.Id, new JobPatch()
                .WithStatus(JobStatuses.Succeeded)
                .WithExitCode(0)
                .WithMessage("脚本执行完成。")
                .WithFinishedAt(JobTimes.NowIso())
                .WithArtifacts([new JobArtifact("out/result.csv", 12)]));
            Check("jobs.update writes terminal status, exitCode and artifacts",
                finishedJob.Status == JobStatuses.Succeeded
                && finishedJob.ExitCode == 0
                && finishedJob.Artifacts.Count == 1
                && finishedJob.FinishedAt is not null,
                $"status={finishedJob.Status} exit={finishedJob.ExitCode} artifacts={finishedJob.Artifacts.Count}");

            var listedJobs = client.ListJobs(jobsProject.Id);
            var fetchedJob = client.GetJob(jobsProject.Id, createdJob.Id);
            Check("jobs.list / jobs.get return the stored job",
                listedJobs.Count >= 1
                && listedJobs[0].Id == createdJob.Id
                && fetchedJob.Id == createdJob.Id
                && fetchedJob.Artifacts.Count == 1,
                $"listed={listedJobs.Count} first={listedJobs.FirstOrDefault()?.Id}");

            var transitionRejected = false;
            string? transitionCode = null;
            try
            {
                client.UpdateJob(jobsProject.Id, createdJob.Id, new JobPatch().WithStatus(JobStatuses.Running));
            }
            catch (NativeCoreException ex)
            {
                transitionRejected = true;
                transitionCode = ex.Code;
            }

            Check("jobs.update rejects an illegal status transition with invalid_params",
                transitionRejected && transitionCode == "invalid_params", $"code={transitionCode}");

            var queuedJob = client.CreateJob(jobsProject.Id, new CreateJobRequest
            {
                Kind = JobKinds.R,
                Title = "待中断任务",
                ScriptPath = "scripts/plot.R",
            });
            var interruptedCount = client.ReconcileInterruptedJobs(jobsProject.Id);
            var reconciledJob = client.GetJob(jobsProject.Id, queuedJob.Id);
            Check("jobs.reconcileInterrupted folds queued rows into interrupted",
                interruptedCount >= 1
                && reconciledJob.Status == JobStatuses.Interrupted
                && reconciledJob.Message == JobLimits.InterruptedMessage
                && reconciledJob.FinishedAt is not null,
                $"count={interruptedCount} status={reconciledJob.Status} message={reconciledJob.Message}");

            var unknownJobRejected = false;
            string? unknownJobCode = null;
            try
            {
                client.GetJob(jobsProject.Id, "00000000-0000-0000-0000-000000000000");
            }
            catch (NativeCoreException ex)
            {
                unknownJobRejected = true;
                unknownJobCode = ex.Code;
            }

            Check("jobs.get on an unknown id returns the not_found code",
                unknownJobRejected && unknownJobCode is "not_found" or "core_not_found", $"code={unknownJobCode}");

            var removedJobs = client.ClearJobs(jobsProject.Id);
            Check("jobs.clear removes the terminal jobs of the probe project",
                removedJobs >= 2 && client.ListJobs(jobsProject.Id).Count == 0,
                $"removed={removedJobs}");
        }
        catch (NativeCoreException ex)
        {
            Check("jobs.* RPCs are implemented (core >= 0.13.0)", false,
                $"code={ex.Code} message={ex.Message}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// M4.3 LAN collaboration: beacon budget, discovery TTL, HMAC signing, invite board, DPAPI grant
// secrets, and a full loopback pair + signed summary run against LanHostService.
// The lan.* RPC checks below need core >= 0.14.0; older cores announce a SKIP instead of failing.
// ---------------------------------------------------------------------------------------------

var beaconSample = new LanBeacon
{
    DeviceId = "probe-device-01",
    Name = "探针工作站",
    Account = "probe@example.org",
    Version = "0.1.0",
    PairPort = 47900,
    ProjectCount = 2
};

var beaconSerialized = LanBeaconCodec.TrySerialize(beaconSample, out var beaconJson, out var beaconSerializeError);
var beaconBytes = beaconJson is null ? 0 : Encoding.UTF8.GetByteCount(beaconJson);
Check("lan beacon serializes within the 1200-byte budget",
    beaconSerialized && beaconBytes is > 0 and <= LanBeaconCodec.MaxBytes,
    beaconSerializeError ?? $"bytes={beaconBytes}");

LanBeacon? parsedBeacon = null;
var beaconRoundTrip = beaconSerialized
    && LanBeaconCodec.TryParse(beaconJson, out parsedBeacon, out _)
    && parsedBeacon is not null;
Check("lan beacon round-trips proto/app/device/port",
    beaconRoundTrip
    && parsedBeacon!.Proto == LanBeaconCodec.Protocol
    && parsedBeacon.App == LanBeaconCodec.AppName
    && parsedBeacon.DeviceId == beaconSample.DeviceId
    && parsedBeacon.PairPort == 47900,
    beaconRoundTrip ? null : "beacon.parse failed");

var foreignBeaconJson = beaconJson?.Replace(LanBeaconCodec.Protocol, "sciark-lan@2", StringComparison.Ordinal);
Check("lan beacon rejects a foreign protocol version",
    foreignBeaconJson is not null && !LanBeaconCodec.TryParse(foreignBeaconJson, out _, out _));

var oversizedBeacon = new LanBeacon { DeviceId = "probe-device-02", Name = new string('长', 700), PairPort = 47901 };
Check("lan beacon rejects a payload beyond 1200 bytes",
    !LanBeaconCodec.TrySerialize(oversizedBeacon, out _, out _));

Check("lan codes normalize separators and reject ambiguous glyphs",
    LanCodes.Normalize(" abcd-2345 ") == "ABCD2345"
    && LanCodes.IsWellFormed("ABCD2345")
    && !LanCodes.IsWellFormed("ABCDI23O")
    && LanCodes.Format("ABCD2345") == "ABCD-2345");

var peerTracker = new LanPeerTracker();
var trackerNow = DateTimeOffset.UtcNow;
var trackerTtl = TimeSpan.FromSeconds(15);
var sawOwnBeacon = peerTracker.Observe(
    beaconSample,
    new IPEndPoint(IPAddress.Loopback, LanBeaconCodec.DiscoveryPort),
    trackerNow,
    beaconSample.DeviceId,
    trackerTtl);
var remoteBeacon = new LanBeacon
{
    DeviceId = "probe-peer-device",
    Name = "隔壁的机器",
    App = LanBeaconCodec.AppName,
    Proto = LanBeaconCodec.Protocol,
    Version = "0.1.0",
    PairPort = 47901,
    ProjectCount = 1
};
var sawRemoteBeacon = peerTracker.Observe(
    remoteBeacon,
    new IPEndPoint(IPAddress.Parse("192.168.1.20"), LanBeaconCodec.DiscoveryPort),
    trackerNow,
    beaconSample.DeviceId,
    trackerTtl);
Check("lan discovery ignores the local device and keeps a remote peer",
    !sawOwnBeacon && sawRemoteBeacon && peerTracker.Count == 1,
    $"own={sawOwnBeacon} remote={sawRemoteBeacon} count={peerTracker.Count}");

var peersNow = peerTracker.Snapshot(trackerNow, trackerTtl).Count;
var peersAfterTtl = peerTracker.Snapshot(trackerNow.AddSeconds(16), trackerTtl).Count;
Check("lan discovery expires peers seen more than 15 s ago",
    peersNow == 1 && peersAfterTtl == 0,
    $"now={peersNow} after16s={peersAfterTtl}");

var signingTimestamp = LanSigning.NowUnix().ToString(CultureInfo.InvariantCulture);
var signingPath = "/sciark-lan/v1/summary?projectId=probe-project";
var signingSecret = LanSecrets.Create();
var signingGrant = "probe-grant-signing";
var signingHex = LanSigning.ComputeHex(signingSecret, signingGrant, signingTimestamp, "GET", signingPath);
Check("lan summary HMAC verifies the signed target and rejects a tampered path",
    LanSigning.VerifyHex(signingSecret, signingGrant, signingTimestamp, "GET", signingPath, signingHex)
    && !LanSigning.VerifyHex(signingSecret, signingGrant, signingTimestamp, "GET", signingPath + "&peer=1", signingHex));

var staleTimestamp = (LanSigning.NowUnix() - 400).ToString(CultureInfo.InvariantCulture);
Check("lan timestamps outside ±300 s count as stale",
    LanSigning.IsTimestampFresh(signingTimestamp, LanSigning.NowUnix())
    && !LanSigning.IsTimestampFresh(staleTimestamp, LanSigning.NowUnix()));

Check("lan grant secrets are 32 bytes of base64 and malformed values are refused",
    LanSecrets.IsWellFormed(LanSecrets.Create()) && !LanSecrets.IsWellFormed("not-base64"));

var inviteBoard = new LanInviteBoard();
var boardNow = DateTimeOffset.UtcNow;
inviteBoard.Track(
    new LanInvite
    {
        InviteId = "probe-invite-board",
        ProjectId = "probe-project-board",
        Role = LanRoles.Participant,
        Code = "PRBE2345",
        ExpiresAt = boardNow.AddMinutes(10).ToString("O")
    },
    "Board project",
    boardNow);
var boardResolved = inviteBoard.TryResolve("prbe 2345", boardNow, out var boardEntry, out var boardResolveError);
var boardMismatch = inviteBoard.TryResolve("ZZZZ2345", boardNow, out _, out var boardMismatchError);
Check("invite board resolves a spaced/lowercase code and reports a mismatch",
    boardResolved && boardResolveError == LanInviteError.None && boardEntry?.InviteId == "probe-invite-board"
    && !boardMismatch && boardMismatchError == LanInviteError.Unknown,
    $"resolved={boardResolved} mismatch={boardMismatchError}");

inviteBoard.Track(
    new LanInvite
    {
        InviteId = "probe-invite-expired",
        ProjectId = "probe-project-board",
        Role = LanRoles.Participant,
        Code = "ZZZZ2345",
        ExpiresAt = boardNow.AddMinutes(-1).ToString("O")
    },
    now: boardNow);
var boardExpired = inviteBoard.TryResolve("ZZZZ2345", boardNow, out _, out var boardExpiredError);
Check("invite board reports an expired code", !boardExpired && boardExpiredError == LanInviteError.Expired, boardExpiredError.ToString());

// The DPAPI fixture lives under the probe data dir (or the working directory) so the check also
// runs in a sandboxed CI process that cannot create directories under %TEMP%.
var secretProbeRoot = Environment.GetEnvironmentVariable("SCIARK_DATA_DIR");
if (string.IsNullOrWhiteSpace(secretProbeRoot))
{
    secretProbeRoot = Directory.GetCurrentDirectory();
}

var secretProbeDir = Path.Combine(secretProbeRoot, "probe-lan", Guid.NewGuid().ToString("N")[..8]);
Directory.CreateDirectory(secretProbeDir);
var dpapiGrantId = "probe-grant-" + Guid.NewGuid().ToString("N")[..10];
var dpapiSecretValue = LanSecrets.Create();
var dpapiPath = Path.Combine(secretProbeDir, LanSecretStore.FileNameFor(dpapiGrantId));
var dpapiSaved = LanSecretStore.TrySave(dpapiGrantId, dpapiSecretValue, out var dpapiSaveError, dpapiPath);
string? dpapiRoundTrip = null;
var dpapiLoaded = dpapiSaved && LanSecretStore.TryLoad(dpapiGrantId, out dpapiRoundTrip, out _, dpapiPath);
var dpapiPlaintextVisible = dpapiLoaded
    && Encoding.ASCII.GetString(File.ReadAllBytes(dpapiPath)).Contains(dpapiSecretValue, StringComparison.Ordinal);
var dpapiDeleted = dpapiSaved && LanSecretStore.TryDeleteFile(dpapiPath, out _) && !File.Exists(dpapiPath);
try
{
    if (Directory.Exists(secretProbeDir))
    {
        Directory.Delete(secretProbeDir, recursive: true);
    }
}
catch (IOException)
{
}
catch (UnauthorizedAccessException)
{
}

Check("lan grant secrets survive a DPAPI round-trip without plaintext on disk",
    dpapiSaved && dpapiLoaded && dpapiRoundTrip == dpapiSecretValue && !dpapiPlaintextVisible && dpapiDeleted,
    dpapiSaveError ?? "dpapi round-trip failed");

// Loopback end-to-end: fake pairing/summary backend so the check runs without lan.* support, then
// the guest client is exercised against the real HTTP endpoint (headers, signatures, timestamps).
var hostPortProbe = new TcpListener(IPAddress.Loopback, 0);
hostPortProbe.Start();
var lanHostPort = ((IPEndPoint)hostPortProbe.LocalEndpoint).Port;
hostPortProbe.Stop();

var lanHostGrant = "probe-grant-" + Guid.NewGuid().ToString("N")[..12];
var lanHostSecret = LanSecrets.Create();
var lanHostProject = "probe-lan-project";
var lanUpdatedAt = DateTimeOffset.UtcNow.ToString("O");
var lanHostSummary = new LanSummaryResponse
{
    Project = new LanSummaryProject { Id = lanHostProject, Title = "探针协作课题", UpdatedAt = lanUpdatedAt },
    Counts = new LanSummaryCounts { Papers = 2, Drafts = 1, Annotations = 3, Jobs = 0 },
    RecentDrafts = [new LanSummaryDraft { Title = "Probe draft", UpdatedAt = lanUpdatedAt }]
};

using var lanHost = new LanHostService(new LanHostOptions
{
    PairHandler = request =>
    {
        if (LanCodes.Normalize(request.Code) != "PRBE2345")
        {
            throw new LanHostException(HttpStatusCode.BadRequest, "invite code does not match");
        }

        return new LanPairResponse
        {
            GrantId = lanHostGrant,
            ProjectId = lanHostProject,
            ProjectTitle = "探针协作课题",
            Role = LanRoles.Participant,
            HostDevice = new LanPairHostDevice { DeviceId = "probe-host-device", Name = "探针主机" },
            Secret = lanHostSecret
        };
    },
    SecretLookup = grant => string.Equals(grant, lanHostGrant, StringComparison.Ordinal) ? lanHostSecret : null,
    GrantProjectLookup = grant => string.Equals(grant, lanHostGrant, StringComparison.Ordinal) ? lanHostProject : null,
    IsGrantRevoked = _ => false,
    SummaryBuilder = projectId => string.Equals(projectId, lanHostProject, StringComparison.Ordinal) ? lanHostSummary : null,
    Port = lanHostPort
});
var lanHostStarted = lanHost.Start();
var lanHostPortActual = lanHost.Port;

using var lanGuest = new LanGuestClient { Timeout = TimeSpan.FromSeconds(10) };

LanPairResponse? lanPairResponse = null;
string? lanPairFailure = null;
try
{
    lanPairResponse = await lanGuest.PairAsync(
        "127.0.0.1",
        lanHostPortActual,
        "prbe-2345",
        new LanPairDevice { DeviceId = "probe-guest-device", Name = "探针访客" },
        new LanPeerAccount { Email = "guest@example.org", DisplayName = "访客" });
}
catch (Exception ex)
{
    lanPairFailure = ex.Message;
}

Check("pair endpoint hands the guest its grant secret",
    lanHostStarted && lanPairResponse is not null
    && lanPairResponse.Secret == lanHostSecret
    && lanPairResponse.Role == LanRoles.Participant
    && LanSecrets.IsWellFormed(lanPairResponse.Secret),
    lanPairFailure ?? $"host={lanHostStarted}");

LanSummaryResponse? lanSummaryResponse = null;
string? lanSummaryFailure = null;
try
{
    lanSummaryResponse = await lanGuest.FetchSummaryAsync(
        "127.0.0.1", lanHostPortActual, lanHostGrant, lanHostSecret, lanHostProject);
}
catch (Exception ex)
{
    lanSummaryFailure = ex.Message;
}

Check("signed summary read returns counts and recent drafts",
    lanSummaryResponse is not null
    && lanSummaryResponse.Project.Id == lanHostProject
    && lanSummaryResponse.Counts.Papers == 2
    && lanSummaryResponse.Counts.Annotations == 3
    && lanSummaryResponse.RecentDrafts.Count == 1
    && lanSummaryResponse.RecentDrafts[0].Title == "Probe draft",
    lanSummaryFailure);

HttpStatusCode lanWrongSecretStatus = 0;
try
{
    await lanGuest.FetchSummaryAsync("127.0.0.1", lanHostPortActual, lanHostGrant, LanSecrets.Create(), lanHostProject);
}
catch (LanClientException ex)
{
    lanWrongSecretStatus = ex.Status ?? 0;
}

Check("signed summary read rejects a wrong secret with 401",
    lanWrongSecretStatus == HttpStatusCode.Unauthorized, $"status={(int)lanWrongSecretStatus}");

HttpStatusCode lanUnknownGrantStatus = 0;
try
{
    await lanGuest.FetchSummaryAsync("127.0.0.1", lanHostPortActual, "probe-grant-unknown", LanSecrets.Create(), lanHostProject);
}
catch (LanClientException ex)
{
    lanUnknownGrantStatus = ex.Status ?? 0;
}

Check("signed summary read rejects an unknown grant with 401",
    lanUnknownGrantStatus == HttpStatusCode.Unauthorized, $"status={(int)lanUnknownGrantStatus}");

HttpStatusCode lanStaleStatus = 0;
using (var lanRawHttp = new HttpClient { Timeout = TimeSpan.FromSeconds(10) })
{
    var lanStaleTimestamp = (LanSigning.NowUnix() - 1200).ToString(CultureInfo.InvariantCulture);
    var lanRawTarget = $"/sciark-lan/v1/summary?projectId={Uri.EscapeDataString(lanHostProject)}";
    using var lanStaleRequest = new HttpRequestMessage(HttpMethod.Get, $"http://127.0.0.1:{lanHostPortActual}{lanRawTarget}");
    lanStaleRequest.Headers.Add("X-SciArk-Grant", lanHostGrant);
    lanStaleRequest.Headers.Add("X-SciArk-Timestamp", lanStaleTimestamp);
    lanStaleRequest.Headers.Add("X-SciArk-Signature",
        LanSigning.ComputeHex(lanHostSecret, lanHostGrant, lanStaleTimestamp, "GET", lanRawTarget));
    using var lanStaleResponse = await lanRawHttp.SendAsync(lanStaleRequest);
    lanStaleStatus = lanStaleResponse.StatusCode;
}

Check("signed summary read rejects a timestamp outside ±300 s with 401",
    lanStaleStatus == HttpStatusCode.Unauthorized, $"status={(int)lanStaleStatus}");

HttpStatusCode lanWrongProjectStatus = 0;
try
{
    await lanGuest.FetchSummaryAsync("127.0.0.1", lanHostPortActual, lanHostGrant, lanHostSecret, "another-project");
}
catch (LanClientException ex)
{
    lanWrongProjectStatus = ex.Status ?? 0;
}

Check("signed summary read rejects a project outside the grant with 403",
    lanWrongProjectStatus == HttpStatusCode.Forbidden, $"status={(int)lanWrongProjectStatus}");

HttpStatusCode lanBadCodeStatus = 0;
string? lanBadCodeError = null;
try
{
    await lanGuest.PairAsync(
        "127.0.0.1",
        lanHostPortActual,
        "ZZZZ2345",
        new LanPairDevice { DeviceId = "probe-guest-device", Name = "探针访客" });
}
catch (LanClientException ex)
{
    lanBadCodeStatus = ex.Status ?? 0;
    lanBadCodeError = ex.RemoteError;
}

Check("pair endpoint rejects an unknown code with 400 and the contract text",
    lanBadCodeStatus == HttpStatusCode.BadRequest
    && lanBadCodeError is not null
    && lanBadCodeError.Contains("does not match", StringComparison.Ordinal),
    $"status={(int)lanBadCodeStatus} error={lanBadCodeError}");

HttpStatusCode lanUnknownRouteStatus = 0;
using (var lanRouteHttp = new HttpClient { Timeout = TimeSpan.FromSeconds(10) })
{
    using var lanRouteResponse = await lanRouteHttp.GetAsync($"http://127.0.0.1:{lanHostPortActual}/sciark-lan/v1/nope");
    lanUnknownRouteStatus = lanRouteResponse.StatusCode;
}

Check("pair endpoint answers unknown paths with 404", lanUnknownRouteStatus == HttpStatusCode.NotFound, $"status={(int)lanUnknownRouteStatus}");

lanHost.Stop();

// Core-gated lan.* RPCs.
LanIdentityResult? lanIdentity = null;
string? lanCoreSkip = null;
try
{
    lanIdentity = client.LanIdentity();
}
catch (NativeCoreException ex)
{
    lanCoreSkip = $"code={ex.Code} message={ex.Message}";
}

if (lanIdentity is null || string.IsNullOrWhiteSpace(lanIdentity.Device.DeviceId))
{
    Console.WriteLine($"  SKIP  lan.* RPC checks (core < 0.14.0: {lanCoreSkip ?? "no device"})");
}
else
{
    try
    {
        Check("lan.identity creates a device on first call",
            !string.IsNullOrWhiteSpace(lanIdentity.Device.DeviceId)
            && !string.IsNullOrWhiteSpace(lanIdentity.Device.Name)
            && !string.IsNullOrWhiteSpace(lanIdentity.Device.CreatedAt),
            $"id={lanIdentity.Device.DeviceId} name={lanIdentity.Device.Name}");

        var lanRenamed = client.LanSaveIdentity("  探针主机  ");
        Check("lan.saveIdentity trims and persists the device name",
            lanRenamed.Device.Name == "探针主机",
            $"name={lanRenamed.Device.Name}");

        var longNameCode = LanErrorCode(() => client.LanSaveIdentity(new string('x', 61)));
        Check("lan.saveIdentity rejects a 61-character name", longNameCode is "invalid_params", $"code={longNameCode}");

        var badEmailCode = LanErrorCode(() => client.LanSaveAccount("not-an-email", "访客"));
        Check("lan.saveAccount rejects a malformed email", badEmailCode is "invalid_params", $"code={badEmailCode}");

        var savedAccount = client.LanSaveAccount("probe@example.org", "探针访客");
        Check("lan.saveAccount stores a valid account",
            savedAccount.Account is not null
            && savedAccount.Account.Email == "probe@example.org"
            && savedAccount.Account.DisplayName == "探针访客",
            $"email={savedAccount.Account?.Email}");

        var clearedAccount = client.LanClearAccount();
        Check("lan.clearAccount removes the stored account", clearedAccount.Account is null);

        var lanProject = client.CreateProject(new CreateProjectRequest
        {
            Title = $"Probe LAN {Guid.NewGuid():N}",
            Field = "Probe",
            Question = "lan.* collaboration round-trip",
            Summary = "Disposable project created by SciArk.NativeCore.Probe."
        });

        var lanInviteCreated = client.LanCreateInvite(lanProject.Id, 10);
        var lanInviteExpires = DateTimeOffset.TryParse(
            lanInviteCreated.Invite.ExpiresAt,
            CultureInfo.InvariantCulture,
            DateTimeStyles.RoundtripKind,
            out var lanInviteExpiry);
        var lanInviteWindow = lanInviteExpires
            ? lanInviteExpiry - DateTimeOffset.UtcNow
            : TimeSpan.Zero;
        Check("lan.createInvite returns an 8-character code bound to the project",
            lanInviteCreated.Invite.ProjectId == lanProject.Id
            && lanInviteCreated.Invite.Role == LanRoles.Participant
            && LanCodes.IsWellFormed(lanInviteCreated.Invite.Code)
            && lanInviteWindow > TimeSpan.FromMinutes(9)
            && lanInviteWindow < TimeSpan.FromMinutes(11),
            $"code={lanInviteCreated.Invite.Code} window={lanInviteWindow.TotalMinutes:F1}m");

        var shortTtlCode = LanErrorCode(() => client.LanCreateInvite(lanProject.Id, 4));
        Check("lan.createInvite rejects a ttl below 5 minutes", shortTtlCode is "invalid_params", $"code={shortTtlCode}");

        var lanPeer = new LanPeerRef
        {
            DeviceId = "probe-peer-device",
            Name = "探针访客",
            Account = new LanPeerAccount { Email = "guest@example.org", DisplayName = "访客" }
        };

        var wrongCodeName = LanErrorMessage(() =>
            client.LanRedeemInvite(lanInviteCreated.Invite.InviteId, "ZZZZ2345", lanPeer));
        Check("lan.redeemInvite rejects a wrong code with the contract message",
            wrongCodeName is not null && wrongCodeName.Contains("does not match", StringComparison.Ordinal),
            wrongCodeName ?? "redeem unexpectedly succeeded");

        var lanRedeemed = client.LanRedeemInvite(
            lanInviteCreated.Invite.InviteId,
            lanInviteCreated.Invite.Code,
            lanPeer);
        Check("lan.redeemInvite creates a participant grant for the peer",
            lanRedeemed.Grant.Role == LanRoles.Participant
            && lanRedeemed.Grant.DeviceId == "probe-peer-device"
            && lanRedeemed.ProjectId == lanProject.Id
            && lanRedeemed.ProjectTitle == lanProject.Title,
            $"grant={lanRedeemed.Grant.GrantId} role={lanRedeemed.Grant.Role}");

        var replayName = LanErrorMessage(() =>
            client.LanRedeemInvite(lanInviteCreated.Invite.InviteId, lanInviteCreated.Invite.Code, lanPeer));
        Check("lan.redeemInvite rejects a replayed code",
            replayName is not null && replayName.Contains("already used", StringComparison.Ordinal),
            replayName ?? "replay unexpectedly succeeded");

        var lanGrants = client.LanGrants(lanProject.Id);
        var lanParticipantGrant = lanGrants.FirstOrDefault(grant => grant.GrantId == lanRedeemed.Grant.GrantId);
        Check("lan.grants lists the active participant grant",
            lanParticipantGrant is not null
            && lanParticipantGrant.DeviceName == "探针访客"
            && string.IsNullOrEmpty(lanParticipantGrant.RevokedAt),
            $"count={lanGrants.Count}");

        var lanTransferCode = LanErrorCode(() =>
            client.LanTransferOwnership(lanProject.Id, lanRedeemed.Grant.GrantId, "probe-peer-device"));
        Check("lan.transferOwnership rejects an actor that is not the owner",
            lanTransferCode is "not_found" or "invalid_params",
            $"code={lanTransferCode}");

        var lanRevoked = client.LanRevokeGrant(lanProject.Id, lanRedeemed.Grant.GrantId);
        var lanRevokedAgain = client.LanRevokeGrant(lanProject.Id, lanRedeemed.Grant.GrantId);
        Check("lan.revokeGrant stamps the grant and is idempotent",
            !string.IsNullOrEmpty(lanRevoked.Grant.RevokedAt)
            && !string.IsNullOrEmpty(lanRevokedAgain.Grant.RevokedAt),
            $"first={lanRevoked.Grant.RevokedAt} second={lanRevokedAgain.Grant.RevokedAt}");

        var lanAudit = client.LanAudit(lanProject.Id, 50);
        var lanAuditEvents = lanAudit.Select(entry => entry.Event).ToHashSet(StringComparer.Ordinal);
        Check("lan.audit records invite and revoke events newest first",
            lanAudit.Count >= 3
            && lanAuditEvents.Contains(LanEvents.InviteCreated)
            && lanAuditEvents.Contains(LanEvents.InviteRedeemed)
            && lanAuditEvents.Contains(LanEvents.GrantRevoked)
            && lanAudit[0].Event == LanEvents.GrantRevoked,
            $"count={lanAudit.Count} first={lanAudit.FirstOrDefault()?.Event}");
    }
    catch (NativeCoreException ex)
    {
        Check("lan.* RPCs are implemented (core >= 0.14.0)", false, $"code={ex.Code} message={ex.Message}");
    }
}

if (status.IsReady)
{
    try
    {
        var liveSources = client.GetCampusSources();
        var liveSelection = client.GetSelectedCampusSchool();
        var liveAllowlist = CampusOriginAllowlist.Build(liveSources.Sources, liveSelection);
        Check("live catalogue produces a non-empty allowlist", liveAllowlist.Count > 0, liveAllowlist.Describe());
        if (liveSelection is not null && liveSelection.Roots.Count > 0)
        {
            Check("live selected school adds its root domains", liveAllowlist.Domains.Count > 0);
        }
    }
    catch (NativeCoreException ex)
    {
        Check("live catalogue can be turned into an allowlist", false, $"code={ex.Code} message={ex.Message}");
    }
}

if (status.IsReady)
{
    Console.WriteLine();
    Console.WriteLine("M5.1 update RPCs (core >= 0.15.0)");

    var runningCoreVersion = status.Version?.Version ?? string.Empty;
    var previousUpdateUrl = string.Empty;
    var previousGithubRepo = string.Empty;
    var previousAutoCheck = true;
    var previousAutoUpdate = true;
    var updateSettingsReadable = false;

    try
    {
        var previousSettings = client.GetUpdateSettings();
        previousUpdateUrl = previousSettings.NormalizedManifestUrl;
        previousGithubRepo = previousSettings.NormalizedGithubRepo;
        previousAutoCheck = previousSettings.AutoCheck;
        previousAutoUpdate = previousSettings.AutoUpdate;
        updateSettingsReadable = true;
        Check("app.updateSettings returns a stored update source",
            previousUpdateUrl.Length <= UpdateSettings.MaxManifestUrlLength
            && UpdateDownloadRules.ValidateGithubRepo(previousGithubRepo) is null,
            $"url='{previousUpdateUrl}' repo='{previousGithubRepo}'");
    }
    catch (NativeCoreException ex)
    {
        Check("app.updateSettings degrades to a JSON error, not a crash",
            NativeCoreClient.IsOlderCore(ex), $"code={ex.Code} message={ex.Message}");
    }

    // 端到端只用本地文件清单，不引入网络：写进数据目录，测完删掉，最后把原来的更新源写回去。
    var probeDataDir = Environment.GetEnvironmentVariable(DataDirectoryPreference.DataDirectoryVariable);
    if (string.IsNullOrWhiteSpace(probeDataDir))
    {
        try
        {
            probeDataDir = client.Bootstrap().DataDir;
        }
        catch (NativeCoreException ex)
        {
            probeDataDir = null;
            Console.WriteLine($"  NOTE  update round trip skipped, data directory unavailable: {ex.Code} {ex.Message}");
        }
    }

    // 数据目录不可写时只跳过，不把环境问题算成产品失败（默认目录在受控机器上可能是只读的）。
    if (!string.IsNullOrWhiteSpace(probeDataDir)
        && !DataDirectoryPreference.TryValidateWritable(probeDataDir, out var updateDirError))
    {
        Console.WriteLine($"  NOTE  update round trip skipped, data directory is not writable: {updateDirError}");
        probeDataDir = null;
    }

    if (updateSettingsReadable && !string.IsNullOrWhiteSpace(runningCoreVersion)
        && !string.IsNullOrWhiteSpace(probeDataDir))
    {
        var bumpedVersion = BumpPatch(runningCoreVersion);
        const string assetSha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        var assetFile = $"SciArk-{bumpedVersion}-win-x64.zip";
        var manifestPath = Path.Combine(probeDataDir, "probe-release-manifest.json");
        var missingPath = Path.Combine(probeDataDir, "probe-release-missing.json");
        var manifest = $$"""
            {
              "schema": "sciark-release@1",
              "version": "{{bumpedVersion}}",
              "channel": "beta",
              "generatedAt": "{{DateTimeOffset.UtcNow:O}}",
              "notes": "probe end-to-end manifest",
              "assets": {
                "windows": { "file": "{{assetFile}}", "bytes": 4096, "sha256": "{{assetSha}}" }
              }
            }
            """;

        try
        {
            File.WriteAllText(manifestPath, manifest);
            File.Delete(missingPath);

            var savedUpdate = client.SaveUpdateSettings(manifestPath);
            Check("app.saveUpdateSettings returns the manifest path it stored",
                savedUpdate.NormalizedManifestUrl == manifestPath, savedUpdate.NormalizedManifestUrl);

            var liveUpdate = client.CheckUpdate(string.Empty, "windows");
            Check("app.checkUpdate reads the saved manifest end to end",
                liveUpdate.Available && liveUpdate.Current == runningCoreVersion && liveUpdate.Latest == bumpedVersion,
                $"{liveUpdate.VersionLine} available={liveUpdate.Available} channel={liveUpdate.Channel}");
            Check("app.checkUpdate maps the manifest asset for the windows platform",
                liveUpdate.Asset?.File == assetFile && liveUpdate.Asset?.Bytes == 4096,
                $"{liveUpdate.Asset?.File} {liveUpdate.Asset?.SizeLabel}");
            Check("app.checkUpdate keeps the manifest sha256 verbatim",
                liveUpdate.Asset?.Sha256 == assetSha, liveUpdate.Asset?.Sha256);

            try
            {
                client.CheckUpdate(missingPath, "windows");
                Check("app.checkUpdate reports not_found for a missing manifest", false, "no exception");
            }
            catch (NativeCoreException ex)
            {
                Check("app.checkUpdate reports not_found for a missing manifest",
                    ex.Code == "not_found", $"code={ex.Code} message={ex.Message}");
            }

            // 0.24.0 fields: githubRepo / autoCheck / autoUpdate and checkUpdate source/sourceNote.
            // Cores before 0.24.0 ignore the new request fields and answer without source; probe
            // for source validation first so those cores SKIP instead of failing the round trip.
            var supportsGithubSource = false;
            try
            {
                client.CheckUpdate(string.Empty, "windows", "bogus");
            }
            catch (NativeCoreException ex) when (ex.Code == "invalid_params")
            {
                supportsGithubSource = true;
            }

            if (!supportsGithubSource)
            {
                Console.WriteLine($"  SKIP  0.24.0 update settings/source checks (core {runningCoreVersion} ignores source)");
            }
            else
            {
                try
                {
                    var savedFull = client.SaveUpdateSettings(new UpdateSettingsRequest
                    {
                        GithubRepo = "CalciumSparks/SciArk",
                        AutoCheck = false,
                        AutoUpdate = false
                    });
                    Check("app.saveUpdateSettings persists githubRepo and auto flags",
                        savedFull.NormalizedManifestUrl == manifestPath
                        && savedFull.NormalizedGithubRepo == "CalciumSparks/SciArk"
                        && !savedFull.AutoCheck
                        && !savedFull.AutoUpdate,
                        $"url='{savedFull.NormalizedManifestUrl}' repo='{savedFull.NormalizedGithubRepo}' autoCheck={savedFull.AutoCheck} autoUpdate={savedFull.AutoUpdate}");

                    var rereadFull = client.GetUpdateSettings();
                    Check("app.updateSettings round-trips githubRepo and auto flags",
                        rereadFull.NormalizedGithubRepo == "CalciumSparks/SciArk"
                        && !rereadFull.AutoCheck
                        && !rereadFull.AutoUpdate,
                        $"repo='{rereadFull.NormalizedGithubRepo}' autoCheck={rereadFull.AutoCheck} autoUpdate={rereadFull.AutoUpdate}");

                    var autoUpdate = client.CheckUpdate(string.Empty, "windows", "auto", false, "CalciumSparks/SciArk");
                    Check("app.checkUpdate with source=auto reads the configured manifest first",
                        autoUpdate.Source == "manifest" && autoUpdate.Available && autoUpdate.Latest == bumpedVersion,
                        $"source='{autoUpdate.Source}' latest='{autoUpdate.Latest}' note='{autoUpdate.SourceNote}'");

                    try
                    {
                        client.SaveUpdateSettings(string.Empty, "bad repo with spaces", true, true);
                        Check("app.saveUpdateSettings rejects a malformed githubRepo", false, "no exception");
                    }
                    catch (NativeCoreException ex)
                    {
                        Check("app.saveUpdateSettings rejects a malformed githubRepo",
                            ex.Code == "invalid_params", $"code={ex.Code} message={ex.Message}");
                    }

                    try
                    {
                        client.CheckUpdate(string.Empty, "windows", "bogus");
                        Check("app.checkUpdate rejects an unknown source", false, "no exception");
                    }
                    catch (NativeCoreException ex)
                    {
                        Check("app.checkUpdate rejects an unknown source",
                            ex.Code == "invalid_params", $"code={ex.Code} message={ex.Message}");
                    }
                }
                catch (NativeCoreException ex) when (ex.Code is "invalid_params" or "unknown_method")
                {
                    Console.WriteLine($"  SKIP  0.24.0 update setting/check fields (core {runningCoreVersion}: {ex.Message})");
                }
            }
        }
        catch (NativeCoreException ex)
        {
            Check("app.saveUpdateSettings/checkUpdate complete the manifest round trip",
                NativeCoreClient.IsOlderCore(ex), $"code={ex.Code} message={ex.Message}");
        }
        finally
        {
            try
            {
                File.Delete(manifestPath);
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
            {
                // 清理失败不影响结论：文件在数据目录里，下次运行会覆盖。
            }

            if (updateSettingsReadable)
            {
                try
                {
                    client.SaveUpdateSettings(previousUpdateUrl, previousGithubRepo, previousAutoCheck, previousAutoUpdate);
                }
                catch (NativeCoreException ex) when (ex.Code is "invalid_params" or "unknown_method")
                {
                    try
                    {
                        client.SaveUpdateSettings(previousUpdateUrl);
                    }
                    catch (NativeCoreException fallback)
                    {
                        Console.WriteLine($"  NOTE  could not restore the stored update source: {fallback.Code} {fallback.Message}");
                    }
                }
                catch (NativeCoreException ex)
                {
                    Console.WriteLine($"  NOTE  could not restore the stored update source: {ex.Code} {ex.Message}");
                }
            }
        }
    }
}

static string BumpPatch(string version)
{
    var numeric = version.Split('-')[0];
    var parts = numeric.Split('.');
    return parts.Length == 3 && int.TryParse(parts[2], out var patch)
        ? $"{parts[0]}.{parts[1]}.{patch + 1}"
        : version + ".1";
}

// ---------------------------------------------------------------------------
// M6: connector registry, connector audit events and run traces.
// ---------------------------------------------------------------------------
var demoMode = Environment.GetEnvironmentVariable("SCIARK_PROBE_DEMO") == "1";
if (demoMode && status.IsReady)
{
    try
    {
        var m6Project = client.CreateProject(new CreateProjectRequest
        {
            Title = "M6 连接器与轨迹演示",
            Field = "科研工程",
            Question = "验证外部工具审计与运行轨迹契约",
        });

        var registry = client.ConnectorRegistry();
        Check("connector.registry returns sciark-connectors@1",
            registry.Schema == "sciark-connectors@1", registry.Schema);
        Check("connector.registry lists the read-only discovery connectors",
            registry.Connectors.Count >= 10, $"{registry.Connectors.Count} connectors");
        Check("connector.registry marks tools that need an account",
            registry.Connectors.Any(spec => spec.RequiresAccount),
            string.Join(",", registry.Connectors.Where(spec => spec.RequiresAccount).Select(spec => spec.Id)));

        var recorded = client.Invoke("connector.record", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["connectorId"] = "oalib",
            ["action"] = "discover",
            ["target"] = "https://www.oalib.com/search?q=microplastics",
            ["paramsSummary"] = "query=microplastics&limit=20",
            ["status"] = "ok",
            ["userConfirmed"] = false,
        });
        var recordedEvent = recorded.GetProperty("event");
        var recordedEventId = recordedEvent.GetProperty("eventId").GetString();
        Check("connector.record appends an ok event with its target",
            recordedEvent.GetProperty("status").GetString() == "ok"
                && recordedEvent.GetProperty("target").GetString()?.Contains("oalib.com") == true,
            $"{recordedEventId}");

        try
        {
            client.Invoke("connector.record", new Dictionary<string, object?>
            {
                ["projectId"] = m6Project.Id,
                ["connectorId"] = "imagetwin",
                ["action"] = "upload",
                ["status"] = "ok",
            });
            Check("connector.record enforces confirmation for upload tools", false, "no exception");
        }
        catch (NativeCoreException ex)
        {
            Check("connector.record enforces confirmation for upload tools",
                ex.Code == "invalid_params", $"code={ex.Code}");
        }

        try
        {
            client.Invoke("connector.record", new Dictionary<string, object?>
            {
                ["projectId"] = m6Project.Id,
                ["connectorId"] = "not-a-connector",
                ["action"] = "discover",
                ["status"] = "ok",
            });
            Check("connector.record rejects an unknown connector", false, "no exception");
        }
        catch (NativeCoreException ex)
        {
            Check("connector.record rejects an unknown connector",
                ex.Code == "invalid_params", $"code={ex.Code}");
        }

        var started = client.Invoke("run.start", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["kind"] = "fulltext",
            ["title"] = "M6 轨迹样例",
        });
        var runId = started.GetProperty("run").GetProperty("runId").GetString();
        Check("run.start opens a running trace",
            started.GetProperty("run").GetProperty("status").GetString() == "running", $"{runId}");

        client.Invoke("run.frame", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["runId"] = runId,
            ["kind"] = "input",
            ["title"] = "读取题录",
            ["payload"] = "DOI 10.1000/m6-demo",
        });
        client.Invoke("run.frame", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["runId"] = runId,
            ["kind"] = "tool",
            ["title"] = "OALib 发现",
            ["payload"] = "3 个候选链接",
        });

        var frames = client.Invoke("run.frames", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["runId"] = runId,
        });
        var frameArray = frames.GetProperty("frames");
        Check("run.frames returns frames ordered by seq",
            frameArray.GetArrayLength() == 2
                && frameArray[0].GetProperty("seq").GetInt64() == 1
                && frameArray[1].GetProperty("seq").GetInt64() == 2,
            $"{frameArray.GetArrayLength()} frames");

        var finished = client.Invoke("run.finish", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["runId"] = runId,
            ["status"] = "succeeded",
            ["summary"] = "两个帧，未调用任何第三方服务",
        });
        Check("run.finish closes the trace with a finish time",
            finished.GetProperty("run").GetProperty("status").GetString() == "succeeded"
                && finished.GetProperty("run").GetProperty("finishedAt").ValueKind != JsonValueKind.Null,
            $"{runId}");

        var timeline = client.Invoke("trace.timeline", new Dictionary<string, object?>
        {
            ["projectId"] = m6Project.Id,
            ["limit"] = 20,
        });
        var entries = timeline.GetProperty("entries");
        var hasConnector = false;
        var hasRun = false;
        foreach (var entry in entries.EnumerateArray())
        {
            if (entry.GetProperty("entryType").GetString() == "connector"
                && entry.GetProperty("refId").GetString() == recordedEventId)
            {
                hasConnector = true;
            }

            if (entry.GetProperty("entryType").GetString() == "run"
                && entry.GetProperty("refId").GetString() == runId)
            {
                hasRun = true;
            }
        }

        Check("trace.timeline merges connector events and runs", hasConnector && hasRun,
            $"entries={entries.GetArrayLength()}");
    }
    catch (NativeCoreException ex)
    {
        Check("M6 connector/trace APIs are available", NativeCoreClient.IsOlderCore(ex),
            $"code={ex.Code} message={ex.Message}");
    }
}

// ---------------------------------------------------------------------------
// AN-1: structured paper analysis and topic coverage (core 0.18.0).
// ---------------------------------------------------------------------------
if (demoMode && status.IsReady)
{
    try
    {
        var analysisProject = client.CreateProject(new CreateProjectRequest
        {
            Title = "AN-1 结构化分析与主题覆盖演示",
            Field = "睡眠医学",
            Question = "验证 analysis.* 契约与主题覆盖汇总",
        });

        // Tags reach the papers table through the RIS import path; they become coverage topics.
        var sleepRis =
            "TY  - JOUR\r\nTI  - Does sleep coaching improve shift-worker recovery?\r\n"
            + "AU  - Chen, Mira\r\nPY  - 2025\r\nJO  - Sleep Health\r\n"
            + "AB  - We used a randomized controlled trial of 180 shift workers. "
            + "Results showed the coached group's sleep quality was significantly improved "
            + "and their recovery scores were significantly higher. However, follow-up was short.\r\n"
            + "DO  - 10.5555/an1-sleep\r\nER  - \r\n";
        client.ImportRis(analysisProject.Id, sleepRis, "probe", ["sleep"]);

        var trapRis =
            "TY  - JOUR\r\nTI  - Sediment traps for microplastic flux measurements\r\n"
            + "AU  - Silva, Ana\r\nPY  - 2022\r\nJO  - Limnology and Oceanography\r\n"
            + "DO  - 10.5555/an1-trap\r\nER  - \r\n";
        client.ImportRis(analysisProject.Id, trapRis, "probe", ["microplastics"]);

        var analysisPapers = client.ListPapers(analysisProject.Id).Papers;
        var sleepPaper = analysisPapers.First(paper => paper.Doi == "10.5555/an1-sleep");
        var trapPaper = analysisPapers.First(paper => paper.Doi == "10.5555/an1-trap");

        var beforeRun = client.AnalysisGet(analysisProject.Id, sleepPaper.Id);
        Check("analysis.get returns null before the first run", beforeRun.Analysis is null);

        var stored = client.AnalysisRun(analysisProject.Id, sleepPaper.Id);
        Check("analysis.run stores a rule analysis with a topic label",
            stored.Analysis.Engine == "rule"
                && stored.Analysis.Design == "rct"
                && stored.Analysis.Stance == "supports"
                && stored.Analysis.Evidence == "moderate"
                && stored.Analysis.Labels.Any(label => label.Axis == "topic" && label.Label == "sleep"),
            $"engine={stored.Analysis.Engine} design={stored.Analysis.Design} stance={stored.Analysis.Stance} labels={stored.Analysis.Labels.Count}");

        var afterRun = client.AnalysisGet(analysisProject.Id, sleepPaper.Id);
        Check("analysis.get returns the stored analysis after run",
            afterRun.Analysis is not null
                && afterRun.Analysis.PaperId == sleepPaper.Id
                && afterRun.Analysis.PaperTitle == sleepPaper.Title
                && !string.IsNullOrWhiteSpace(afterRun.Analysis.UpdatedAt),
            $"updatedAt={afterRun.Analysis?.UpdatedAt}");

        var analyses = client.AnalysisList(analysisProject.Id, limit: 10);
        Check("analysis.list reports the single analyzed paper",
            analyses.Total == 1
                && analyses.Records.Count == 1
                && analyses.Records[0].PaperId == sleepPaper.Id,
            $"total={analyses.Total} records={analyses.Records.Count}");

        var coverage = client.AnalysisCoverage(analysisProject.Id);
        var sleepRow = coverage.Rows.FirstOrDefault(row => row.Topic == "sleep");
        var trapRow = coverage.Rows.FirstOrDefault(row => row.Topic == "microplastics");
        Check("analysis.coverage counts analyzed and missing papers per topic",
            coverage.TotalPapers == 2
                && coverage.Analyzed == 1
                && coverage.MissingAnalysis == 1
                && coverage.NoAbstract == 1
                && sleepRow is { Total: 1, Supports: 1, MissingAnalysis: 0 }
                && sleepRow.Designs.Contains("rct")
                && trapRow is { Total: 1, MissingAnalysis: 1 }
                && coverage.Markdown.Contains("主题覆盖声明")
                && coverage.Gaps.Count > 0
                && !string.IsNullOrWhiteSpace(coverage.GeneratedAt),
            $"papers={coverage.TotalPapers} analyzed={coverage.Analyzed} missing={coverage.MissingAnalysis} "
                + $"rows={coverage.Rows.Count} gaps={coverage.Gaps.Count}");

        var unknownCode = LanErrorCode(() => client.AnalysisGet(analysisProject.Id, trapPaper.Id + "-missing"));
        Check("analysis.get rejects an unknown paper with not_found",
            unknownCode == "not_found", $"code={unknownCode}");
    }
    catch (NativeCoreException ex)
    {
        Check("AN-1 analysis APIs are available", NativeCoreClient.IsOlderCore(ex),
            $"code={ex.Code} message={ex.Message}");
    }
}

// ---------------------------------------------------------------------------
// GV-1: project-level local Git (core 0.20.0).
// ---------------------------------------------------------------------------
if (demoMode && status.IsReady)
{
    try
    {
        var vcsProject = client.CreateProject(new CreateProjectRequest
        {
            Title = "GV-1 版本控制演示",
            Field = "科研工程",
            Question = "验证 vcs.status / init / commit / log / events 契约",
        });

        var uninitialized = client.VcsStatus(vcsProject.Id);
        Check("vcs.status reports an uninitialized repository",
            uninitialized.Schema == "sciark-vcs@1"
                && !uninitialized.Initialized
                && uninitialized.Commits == 0
                && uninitialized.RepoPath.Length > 0
                && !uninitialized.Dirty,
            $"schema={uninitialized.Schema} initialized={uninitialized.Initialized} "
                + $"commits={uninitialized.Commits} git={uninitialized.GitAvailable} repo={uninitialized.RepoPath}");

        if (!uninitialized.GitAvailable)
        {
            Console.WriteLine("  NOTE  git is not installed; vcs.init/commit/log/events checks skipped.");
        }
        else
        {
            var initialized = client.VcsInit(vcsProject.Id);
            Check("vcs.init creates the repository and the first commit",
                initialized.Initialized
                    && initialized.Commits >= 1
                    && initialized.Head is { Length: > 0 }
                    && initialized.Branch is { Length: > 0 },
                $"initialized={initialized.Initialized} commits={initialized.Commits} "
                    + $"branch={initialized.Branch} head={initialized.HeadShort}");

            // A no-op commit records no event, so exercise the real path first: save a draft and
            // commit it, then verify the empty commit stays created=false.
            client.SaveDraft(vcsProject.Id, new DraftSaveRequest
            {
                Title = "GV-1 演示草稿",
                Sections =
                [
                    new DraftSection { Key = "intro", Title = "引言", Content = "版本控制探针草稿。" },
                ],
            });

            var changedCommit = client.VcsCommit(vcsProject.Id, "探针草稿提交");
            Check("vcs.commit creates a commit for changed drafts",
                changedCommit.Created
                    && changedCommit.Commit is not null
                    && changedCommit.Commit.Message == "探针草稿提交"
                    && changedCommit.Commit.Hash != initialized.Head,
                $"created={changedCommit.Created} commit={changedCommit.Commit?.ShortHash} "
                    + $"message={changedCommit.Commit?.Message} head={initialized.HeadShort}");

            var emptyCommit = client.VcsCommit(vcsProject.Id, string.Empty);
            Check("vcs.commit without changes returns created=false at HEAD",
                !emptyCommit.Created
                    && emptyCommit.Commit is not null
                    && emptyCommit.Commit.Hash == changedCommit.Commit?.Hash,
                $"created={emptyCommit.Created} commit={emptyCommit.Commit?.ShortHash} head={changedCommit.Commit?.ShortHash}");

            var vcsLog = client.VcsLog(vcsProject.Id, 50);
            Check("vcs.log lists at least the init commit",
                vcsLog.Commits.Count >= 2
                    && vcsLog.Commits[0].Hash == changedCommit.Commit?.Hash
                    && vcsLog.Commits.Any(entry => entry.Hash == initialized.Head),
                $"count={vcsLog.Commits.Count} first={vcsLog.Commits.FirstOrDefault()?.ShortHash}");

            var vcsEvents = client.VcsEvents(vcsProject.Id, 20);
            var eventKinds = vcsEvents.Events.Select(entry => entry.Kind).ToHashSet(StringComparer.Ordinal);
            Check("vcs.events records init and commit events",
                eventKinds.Contains("init") && eventKinds.Contains("commit"),
                $"count={vcsEvents.Events.Count} kinds={string.Join(",", eventKinds)}");
        }
    }
    catch (NativeCoreException ex)
    {
        Check("GV-1 vcs.* RPCs are available", NativeCoreClient.IsOlderCore(ex),
            $"code={ex.Code} message={ex.Message}");
    }
}

// ============================================ LG-1 long form (core 0.21.0)
if (demoMode && status.IsReady)
{
    try
    {
        var longformProject = client.CreateProject(new CreateProjectRequest
        {
            Title = "LG-1 长文规划演示",
            Field = "科研工程",
            Question = "验证 longform.get/build/chapter/digest/digests/progress 契约",
        });

        var emptyForm = client.LongformGet(longformProject.Id);

        // build derives chapters from the newest draft's sections, so seed two sections first.
        client.SaveDraft(longformProject.Id, new DraftSaveRequest
        {
            Title = "LG-1 演示长文",
            Sections =
            [
                new DraftSection { Key = "intro", Title = "引言", Content = "长文规划探针：研究动机与问题边界。" },
                new DraftSection { Key = "method", Title = "方法", Content = "长文规划探针：数据与实验设计。" },
            ],
        });

        var built = client.LongformBuild(longformProject.Id);
        var builtChapters = built.Blueprint?.Chapters ?? [];
        var firstChapter = builtChapters.FirstOrDefault();
        Check("longform.build derives a sciark-longform@1 blueprint from the draft",
            emptyForm.Blueprint is null
                && built.Blueprint is not null
                && built.Blueprint.Schema == "sciark-longform@1"
                && builtChapters.Count >= 1
                && builtChapters[0].SectionKey == "intro"
                && built.Blueprint.Volumes.Count >= 1,
            $"schema={built.Blueprint?.Schema} chapters={builtChapters.Count} "
                + $"volume={built.Blueprint?.Volumes.FirstOrDefault()?.Id} title={built.Blueprint?.Title}");

        if (firstChapter is null)
        {
            throw new InvalidOperationException("longform.build returned no chapters");
        }

        var digest = client.LongformDigest(
            longformProject.Id,
            firstChapter.Id,
            "引言已完成首轮论证，证据缺口是近三年综述。",
            3,
            1800,
            true);
        var progress = client.LongformProgress(longformProject.Id);
        Check("longform.digest records a checkpoint and progress counts it",
            digest.Digest.ChapterId == firstChapter.Id
                && digest.Digest.Citations == 3
                && digest.Chapter.Status == "done"
                && digest.Chapter.Words >= 1800
                && progress.Schema == "sciark-longform@1"
                && progress.Built
                && progress.Chapters >= 1
                && progress.Done == 1
                && progress.Percent >= 0
                && progress.Evidence.Citations >= builtChapters.Sum(chapter => chapter.Contract?.Citations ?? 0),
            $"built={progress.Built} chapters={progress.Chapters} done={progress.Done} "
                + $"words={progress.Words}/{progress.TargetWords} percent={progress.Percent} "
                + $"next={progress.NextChapter?.Title}");

        Check("longform.chapter reports not_found for an unknown chapter",
            LanErrorCode(() => client.LongformChapter(
                longformProject.Id,
                firstChapter.Id + "-missing",
                "drafting")) == "not_found",
            $"chapter={firstChapter.Id}");

        var digests = client.LongformDigests(longformProject.Id, firstChapter.Id, 5);
        Check("longform.digests returns the added checkpoint newest first",
            digests.Digests.Count == 1
                && digests.Digests[0].Id == digest.Digest.Id
                && digests.Digests[0].ChapterId == firstChapter.Id,
            $"count={digests.Digests.Count} first={digests.Digests.FirstOrDefault()?.Id}");
    }
    catch (NativeCoreException ex)
    {
        Check("LG-1 longform.* RPCs are available", NativeCoreClient.IsOlderCore(ex),
            $"code={ex.Code} message={ex.Message}");
    }
}

// ============================================ Phase 2 archive (core 0.25.0)
if (demoMode && status.IsReady)
{
    try
    {
        var phase2Project = client.CreateProject(new CreateProjectRequest
        {
            Title = "Phase 2 资料库演示",
            Field = "科研工程",
            Question = "验证 materials/notes/glossary/explain 与 evidence.summary/diff 契约",
        });

        var caps = client.IngestCapabilities();
        Check("materials.capabilities reports formats and OCR unavailable",
            caps.Schema.Length > 0
                && caps.Formats.Count > 0
                && caps.Formats.Any(format => format.Id == "md" && format.ExtractsText)
                && !caps.Ocr.Available
                && caps.PassageChars > 0,
            $"schema={caps.Schema} formats={caps.Formats.Count} ocr={caps.Ocr.Available} passageChars={caps.PassageChars}");

        const string materialPhrase = "photocatalytic nitrogen fixation";
        const string materialText =
            "# 光催化固氮\n\n" +
            "光催化固氮（photocatalytic nitrogen fixation）利用半导体吸收光子产生电子与空穴，在常温常压下将氮气还原为氨。本文评估其在微塑料共存体系中的选择性。\n\n" +
            "第二段：实验显示，当微塑料浓度升高时，氨产率下降约百分之三十，表明传质受阻与活性位点遮蔽是主要抑制机制。\n\n" +
            "第三段：总结：光催化固氮是低碳合成氨路线的重要候选，但长期稳定性仍需进一步验证。";

        var imported = client.ImportMaterial(new MaterialImportRequest
        {
            ProjectId = phase2Project.Id,
            Format = "md",
            FileName = "phase2-terms.md",
            Text = materialText,
            Title = "Phase 2 Terms 材料",
        });
        Check("materials.import parses markdown text into passages and a paper",
            imported.Material.Id.Length > 0
                && imported.Material.Kind == "md"
                && imported.Material.Status == "parsed"
                && imported.Material.CharCount > 0
                && imported.PassageCount > 0
                && imported.PaperId.Length > 0
                && imported.Snapshot.Id.Length > 0,
            $"id={imported.Material.Id} status={imported.Material.Status} chars={imported.Material.CharCount} "
                + $"passages={imported.PassageCount} paper={imported.PaperId}");

        var materialId = imported.Material.Id;
        var listedMaterials = client.ListMaterials(phase2Project.Id, kind: "md");
        Check("materials.list returns the imported material",
            listedMaterials.Any(material => material.Id == materialId)
                && client.GetMaterial(phase2Project.Id, materialId).Id == materialId,
            $"count={listedMaterials.Count}");

        var readMaterial = client.ReadMaterial(phase2Project.Id, materialId);
        Check("materials.read returns the extracted text",
            readMaterial.Text.Contains(materialPhrase, StringComparison.Ordinal),
            $"chars={readMaterial.Text.Length}");

        var materialSearch = client.QuerySearch(phase2Project.Id, materialPhrase, limit: 10, sourceType: "material");
        var materialHit = materialSearch.Hits.FirstOrDefault();
        Check("search.query finds the material passage",
            materialHit is not null && materialHit.SourceType == "material" && materialHit.PassageId.Length > 0,
            $"hits={materialSearch.Hits.Count} sourceType={materialHit?.SourceType}");

        var snap1 = client.SnapshotMaterial(phase2Project.Id, materialId);
        var snapshots = client.ListMaterialSnapshots(phase2Project.Id, materialId, 20);
        Check("materials.snapshot records an immutable snapshot",
            snapshots.Count >= 2 && snapshots.Any(snapshot => snapshot.Id == snap1.Id),
            $"count={snapshots.Count} latest={snapshots.FirstOrDefault()?.Id}");

        var materialDiff = client.DiffMaterial(phase2Project.Id, materialId);
        Check("materials.diff compares the newest snapshot with the previous one",
            materialDiff.MaterialId == materialId
                && materialDiff.To.Id.Length > 0
                && materialDiff.From is not null
                && materialDiff.Added.Count == 0
                && materialDiff.Modified.Count == 0
                && materialDiff.Removed.Count == 0
                && materialDiff.Unchanged > 0
                && materialDiff.Summary.Length > 0,
            $"from={materialDiff.From?.Id} to={materialDiff.To.Id} unchanged={materialDiff.Unchanged} summary={materialDiff.Summary}");

        if (materialHit is null)
        {
            throw new InvalidOperationException("material search returned no hits");
        }

        var card = client.CreateEvidence(phase2Project.Id, materialHit.PassageId, tags: ["材料"]);
        Check("evidence.create from a material passage enriches bibliographic fields",
            card.Id.Length > 0
                && card.PaperTitle.Length > 0
                && card.CitationKey.Length > 0
                && card.LinkedNoteIds.Count == 0,
            $"id={card.Id} paperTitle='{card.PaperTitle}' citationKey='{card.CitationKey}' page={card.Page}");

        var fetchedEvidence = client.ListEvidence(phase2Project.Id);
        Check("evidence.list carries citationKey, paperTitle and empty linkedNoteIds",
            fetchedEvidence.Cards.Any(item => item.Id == card.Id
                && item.CitationKey == card.CitationKey
                && item.PaperTitle == card.PaperTitle
                && item.LinkedNoteIds.Count == 0),
            $"count={fetchedEvidence.Cards.Count}");

        var summary = client.EvidenceSummary(phase2Project.Id);
        Check("evidence.summary aggregates totals, status, source type and papers",
            summary.Schema == "sciark-evidence@1"
                && summary.Total == fetchedEvidence.Cards.Count
                && summary.Active + summary.Stale == summary.Total
                && summary.Active >= 1
                && summary.ByStatus.Count > 0
                && summary.BySourceType.Count > 0
                && summary.ByPaper.Any(paper => paper.PaperId == card.PaperId && paper.Total >= 1),
            $"schema={summary.Schema} total={summary.Total} active={summary.Active} stale={summary.Stale} "
                + $"papers={summary.ByPaper.Count}");

        var revalidateAll = client.RevalidateAllEvidence(phase2Project.Id);
        Check("evidence.revalidateAll keeps matching quotes active",
            revalidateAll.Revalidated == fetchedEvidence.Cards.Count
                && revalidateAll.Active >= 1
                && revalidateAll.Active + revalidateAll.Stale == revalidateAll.Revalidated
                && revalidateAll.Items.Any(item => item.Id == card.Id && item.AfterStatus == "active" && item.Reason == "quote_still_matches"),
            $"revalidated={revalidateAll.Revalidated} active={revalidateAll.Active} stale={revalidateAll.Stale} "
                + $"items={revalidateAll.Items.Count}");

        var evidenceDiff = client.EvidenceDiff(phase2Project.Id, card.Id);
        Check("evidence.diff explains an active exact match",
            evidenceDiff.Card.Id == card.Id
                && evidenceDiff.Explanation.Status == "active"
                && evidenceDiff.Explanation.Reason == "exact_match"
                && evidenceDiff.Explanation.QuoteFound
                && evidenceDiff.Explanation.PassageExists
                && evidenceDiff.Explanation.Message.Length > 0,
            $"status={evidenceDiff.Explanation.Status} reason={evidenceDiff.Explanation.Reason} "
                + $"quoteFound={evidenceDiff.Explanation.QuoteFound} message={evidenceDiff.Explanation.Message}");

        // Notes / screenshots / archives
        var note = client.CreateNote(new NoteCreateRequest
        {
            ProjectId = phase2Project.Id,
            Kind = "archive",
            Title = "归档笔记 Phase 2 Terms",
            Body = "记录光催化固氮与微塑料的相互作用。",
            Folder = "方法",
            Tags = ["probe", "terms"],
        });
        Check("notes.create stores kind, folder and tags",
            note.Id.Length > 0 && note.Kind == "archive" && note.Folder == "方法" && note.Tags.Count == 2 && note.Links.Count == 0,
            $"id={note.Id} kind={note.Kind} folder={note.Folder} tags={note.Tags.Count}");

        var listedNotes = client.ListNotes(phase2Project.Id, query: "归档笔记");
        var folders = client.ListNoteFolders(phase2Project.Id);
        Check("notes.list and notes.folders find the new note and folder",
            listedNotes.Any(item => item.Id == note.Id)
                && folders.Total >= 1
                && folders.Folders.Any(folder => folder.Folder == "方法" && folder.Kinds.Any(kind => kind.Kind == "archive")),
            $"notes={listedNotes.Count} total={folders.Total} folders={folders.Folders.Count}");

        var linked = client.LinkNote(phase2Project.Id, note.Id, "evidence", card.Id);
        Check("notes.link attaches the evidence target",
            linked.Links.Any(link => link.TargetType == "evidence" && link.TargetId == card.Id),
            $"links={linked.Links.Count}");
        var linkedCard = client.ListEvidence(phase2Project.Id, limit: 200).Cards.FirstOrDefault(item => item.Id == card.Id);
        Check("evidence.list reports linkedNoteIds after notes.link",
            linkedCard is not null && linkedCard.LinkedNoteIds.Contains(note.Id),
            $"linkedNoteIds={linkedCard?.LinkedNoteIds.Count}");
        Check("notes.get returns the linked note",
            client.GetNote(phase2Project.Id, note.Id).Links.Any(link => link.TargetId == card.Id));

        var updatedNote = client.UpdateNote(new NoteUpdateRequest
        {
            ProjectId = phase2Project.Id,
            Id = note.Id,
            Title = "归档笔记 Phase 2 Terms（已更新）",
            Body = "更新后的正文。",
            Folder = "结果",
            Tags = ["updated"],
        });
        Check("notes.update changes title, body, folder and tags",
            updatedNote.Title.Contains("已更新", StringComparison.Ordinal)
                && updatedNote.Folder == "结果"
                && updatedNote.Tags.Count == 1 && updatedNote.Tags[0] == "updated"
                && updatedNote.Links.Any(link => link.TargetId == card.Id),
            $"title='{updatedNote.Title}' folder={updatedNote.Folder} links={updatedNote.Links.Count}");

        var unlinked = client.UnlinkNote(phase2Project.Id, note.Id, "evidence", card.Id);
        Check("notes.unlink removes the target",
            unlinked.Links.All(link => link.TargetId != card.Id),
            $"links={unlinked.Links.Count}");
        Check("notes.delete removes the note", client.DeleteNote(phase2Project.Id, note.Id));

        // Glossary
        var glossaryTerm = client.AddGlossaryTerm(new GlossaryTermRequest
        {
            ProjectId = phase2Project.Id,
            Term = "光催化固氮",
            Definition = "利用光生电子在常温常压下将氮气还原为氨的路线。",
            Aliases = ["photocatalytic nitrogen fixation"],
            SourcePaperId = imported.PaperId,
            SourcePassageId = materialHit.PassageId,
        });
        var glossaryList = client.ListGlossaryTerms(phase2Project.Id, "光催化");
        Check("glossary.add/list/delete round-trip",
            glossaryTerm.Id.Length > 0
                && glossaryTerm.Aliases.Count == 1
                && glossaryList.Any(term => term.Id == glossaryTerm.Id && term.SourcePassageId == materialHit.PassageId)
                && client.DeleteGlossaryTerm(phase2Project.Id, glossaryTerm.Id),
            $"id={glossaryTerm.Id} listed={glossaryList.Count}");

        // Explain history
        var explainEntry = client.RecordExplain(new ExplainRecordRequest
        {
            ProjectId = phase2Project.Id,
            PaperId = materialHit.PaperId,
            PassageId = materialHit.PassageId,
            SourceType = materialHit.SourceType,
            SourceId = materialHit.SourceId,
            Sentence = "光催化固氮利用半导体吸收光子产生电子与空穴，在常温常压下将氮气还原为氨。",
            Kind = "formula",
            Context = "相邻段落上下文",
            Background = "研究生读者",
            Answer = "【通俗易懂】\n【专业解读】\n【深入探究】",
            ModelId = "probe:model",
            Verified = true,
        });
        var explainHistory = client.ListExplainHistory(phase2Project.Id, passageId: materialHit.PassageId);
        var fetchedExplain = client.GetExplain(phase2Project.Id, explainEntry.Id);
        Check("explain.record/history/get round-trip",
            explainEntry.Id.Length > 0
                && explainEntry.Kind == "formula"
                && explainEntry.Verified
                && explainHistory.Any(entry => entry.Id == explainEntry.Id)
                && fetchedExplain.Answer == explainEntry.Answer,
            $"id={explainEntry.Id} kind={explainEntry.Kind} history={explainHistory.Count}");

        // copilot.explain kind + referenceNote
        var explainPrepared = client.Invoke("ai.tasks.prepare", new Dictionary<string, object?>
        {
            ["taskId"] = "copilot.explain",
            ["inputs"] = new Dictionary<string, object?>
            {
                ["sentence"] = "E = mc^2 表明质量与能量等价。",
                ["context"] = string.Empty,
                ["background"] = string.Empty,
                ["researchQuestion"] = string.Empty,
                ["kind"] = "formula",
                ["referenceNote"] = "式(1) 质能方程",
            },
        });
        var explainEgress = explainPrepared.TryGetProperty("egress", out var egressEl) ? egressEl : default;
        var explainMessages = explainPrepared.TryGetProperty("messages", out var messagesEl) && messagesEl.ValueKind == JsonValueKind.Array
            ? string.Join("\n", messagesEl.EnumerateArray().Select(message =>
                message.TryGetProperty("content", out var content) ? content.GetString() ?? string.Empty : string.Empty))
            : string.Empty;
        var explainKindOk = explainEgress.ValueKind == JsonValueKind.Object
            && explainEgress.TryGetProperty("kind", out var kindEl) && kindEl.GetString() == "formula"
            && explainEgress.TryGetProperty("referenceNoteChars", out var refCharsEl)
                && refCharsEl.TryGetInt32(out var refChars) && refChars == "式(1) 质能方程".Length;
        Check("ai.tasks.prepare copilot.explain reports explain kind and referenceNoteChars in egress",
            explainKindOk,
            $"egress={explainEgress.GetRawText()}");
        Check("copilot.explain prompt carries the reference note and three-tier headings",
            explainMessages.Contains("式(1) 质能方程", StringComparison.Ordinal)
                && explainMessages.Contains("【通俗易懂】", StringComparison.Ordinal)
                && explainMessages.Contains("【专业解读】", StringComparison.Ordinal)
                && explainMessages.Contains("【深入探究】", StringComparison.Ordinal),
            $"chars={explainMessages.Length}");

        string? invalidKindCode = null;
        try
        {
            client.Invoke("ai.tasks.prepare", new Dictionary<string, object?>
            {
                ["taskId"] = "copilot.explain",
                ["inputs"] = new Dictionary<string, object?>
                {
                    ["sentence"] = "E = mc^2 表明质量与能量等价。",
                    ["kind"] = "bogus",
                },
            });
        }
        catch (NativeCoreException ex)
        {
            invalidKindCode = ex.Code;
        }
        Check("copilot.explain rejects an unknown kind with invalid_params", invalidKindCode == "invalid_params", $"code={invalidKindCode}");

        string? longRefCode = null;
        try
        {
            client.Invoke("ai.tasks.prepare", new Dictionary<string, object?>
            {
                ["taskId"] = "copilot.explain",
                ["inputs"] = new Dictionary<string, object?>
                {
                    ["sentence"] = "E = mc^2 表明质量与能量等价。",
                    ["kind"] = "term",
                    ["referenceNote"] = new string('x', 301),
                },
            });
        }
        catch (NativeCoreException ex)
        {
            longRefCode = ex.Code;
        }
        Check("copilot.explain rejects referenceNote over 300 chars with invalid_params", longRefCode == "invalid_params", $"code={longRefCode}");
    }
    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
    {
        Console.WriteLine($"  SKIP  Phase 2 archive RPC checks (core < 0.25.0: {ex.Code})");
    }
    catch (NativeCoreException ex)
    {
        Check("Phase 2 archive RPCs are available", false, $"code={ex.Code} message={ex.Message}");
    }
}

// ============================================ Phase 3 synthesis & research map (core 0.26.0)
if (demoMode && status.IsReady)
{
    // Probe support without creating a project: an older core answers unknown_method before the
    // missing-project lookup, while a 0.26+ core answers not_found.
    NativeCoreException? phase3Unsupported = null;
    try
    {
        client.GetSynthesisMatrix("probe-missing-project-phase3");
    }
    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
    {
        phase3Unsupported = ex;
    }
    catch (NativeCoreException)
    {
        // Synthesize RPCs exist (not_found for the missing project).
    }
    catch (Exception ex)
    {
        Check("Phase 3 synthesis RPCs are available", false, $"probe error: {ex.Message}");
    }

    if (phase3Unsupported is not null)
    {
        Console.WriteLine($"  SKIP  Phase 3 synthesis RPC checks (core < 0.26.0: {phase3Unsupported.Code})");
    }
    else
    {
        try
        {
            var phase3Project = client.CreateProject(new CreateProjectRequest
            {
                Title = "Phase 3 综合工作台演示",
                Field = "科研工程",
                Question = "验证 synthesis.* 与 researchmap.* 契约",
            });

            client.ImportPapers(phase3Project.Id,
            [
                new PaperRecord
                {
                    Title = "Phase 3 Synthesis Paper",
                    Authors = ["A. Author"],
                    Year = 2025,
                    Venue = "Probe Journal",
                    Abstract = "Probe synthesis paper record.",
                    Source = "crossref"
                }
            ]);

            const string synthesisMaterialText =
                "实验一：样本量 n = 120，原文摘录显示沉降率约 50%。\n\n" +
                "实验二：样本量 n = 120，结果未发现明显效果。";
            var synthesisMaterial = client.ImportMaterial(new MaterialImportRequest
            {
                ProjectId = phase3Project.Id,
                Format = "md",
                FileName = "phase3-synthesis.md",
                Text = synthesisMaterialText,
                Title = "Phase 3 综合材料",
            });
            var passageOne = client.QuerySearch(phase3Project.Id, "沉降率约 50%", limit: 5).Hits.FirstOrDefault()
                ?? throw new InvalidOperationException("synthesis material passage one not found");
            var passageTwo = client.QuerySearch(phase3Project.Id, "未发现明显效果", limit: 5).Hits.FirstOrDefault()
                ?? throw new InvalidOperationException("synthesis material passage two not found");
            var synthesisCardOne = client.CreateEvidence(phase3Project.Id, passageOne.PassageId, tags: ["synthesis"]);
            var synthesisCardTwo = client.CreateEvidence(phase3Project.Id, passageTwo.PassageId, tags: ["synthesis"]);

            var synthesisDraft = client.SaveDraft(phase3Project.Id, new DraftSaveRequest
            {
                Title = "Phase 3 综合文稿",
                Sections =
                [
                    new DraftSection
                    {
                        Key = "intro",
                        Title = "引言",
                        Content = "背景段落：微塑料会改变絮凝沉降。\n\n样本量 n = 120，见 [P1]，且 2 + 2 = 4，约 50% 的颗粒发生沉降。"
                    },
                    new DraftSection
                    {
                        Key = "results",
                        Title = "结果",
                        Content = "结果段落：另见 [P9] 与 3 × 4 = 12，以及 \\cite{missing2025} 引用。\n\n结论段落：效果受剂量调节。"
                    },
                ],
            });

            var supportClaim = client.CreateClaim(
                phase3Project.Id,
                synthesisDraft.Id,
                "intro",
                1,
                "样本量 n = 120",
                passageOne.PassageId,
                synthesisCardOne.Id,
                relation: "support",
                score: 0.9,
                modelId: "probe:manual");
            var contradictClaim = client.CreateClaim(
                phase3Project.Id,
                synthesisDraft.Id,
                "intro",
                1,
                "样本量 n = 120",
                passageTwo.PassageId,
                synthesisCardTwo.Id,
                relation: "contradict",
                score: 0.8,
                modelId: "probe:manual");
            client.DecideClaim(phase3Project.Id, supportClaim.Id, "accept");

            // synthesis.matrix / graph / conflicts
            var matrix = client.GetSynthesisMatrix(phase3Project.Id, synthesisDraft.Id);
            var phase3MatrixRow = matrix.Rows.FirstOrDefault(row => row.Id == supportClaim.Id);
            Check("synthesis.matrix returns schema, draft metadata, rows and summary",
                matrix.Schema == "sciark-synthesis@1"
                    && matrix.ProjectId == phase3Project.Id
                    && matrix.DraftId == synthesisDraft.Id
                    && matrix.DraftTitle.Length > 0
                    && matrix.Revision >= 0
                    && matrix.Rows.Count >= 2
                    && phase3MatrixRow is not null
                    && phase3MatrixRow.ClaimText.Length > 0
                    && phase3MatrixRow.Relation == "support"
                    && phase3MatrixRow.Status == "accepted"
                    && phase3MatrixRow.SectionKey == "intro"
                    && phase3MatrixRow.BlockIndex == 1
                    && phase3MatrixRow.AnchorInRange
                    && phase3MatrixRow.Evidence is { PaperTitle.Length: > 0, CitationKey.Length: > 0 }
                    && matrix.Summary.Claims >= 2
                    && matrix.Summary.Accepted >= 1
                    && matrix.Summary.ActiveEvidence >= 2
                    && matrix.Summary.Papers >= 1
                    && matrix.Summary.Conflicts >= 1,
                $"schema={matrix.Schema} rows={matrix.Rows.Count} claims={matrix.Summary.Claims} accepted={matrix.Summary.Accepted} "
                    + $"evidence={matrix.Summary.ActiveEvidence} papers={matrix.Summary.Papers} conflicts={matrix.Summary.Conflicts} "
                    + $"rowStatus={phase3MatrixRow?.Status} anchor={phase3MatrixRow?.AnchorInRange} src={phase3MatrixRow?.SourceStatus}");

            var matrixConflict = matrix.Conflicts.FirstOrDefault();
            Check("synthesis.matrix reports a neutral relation conflict with sources and checklist",
                matrixConflict is not null
                    && matrixConflict.Kind == "relation_conflict"
                    && matrixConflict.Summary.Length > 0
                    && matrixConflict.Question.Length > 0
                    && matrixConflict.Supports.Count >= 1
                    && matrixConflict.Contradicts.Count >= 1
                    && matrixConflict.NeedsMaterial.Count >= 1
                    && matrixConflict.Supports.All(source => source.PaperTitle.Length > 0 && source.Quote.Length > 0)
                    && matrixConflict.Contradicts.All(source => source.PaperTitle.Length > 0 && source.Quote.Length > 0),
                $"conflicts={matrix.Conflicts.Count} kind={matrixConflict?.Kind} supports={matrixConflict?.Supports.Count} "
                    + $"contradicts={matrixConflict?.Contradicts.Count} needs={matrixConflict?.NeedsMaterial.Count}");

            var graph = client.GetSynthesisGraph(phase3Project.Id, synthesisDraft.Id);
            Check("synthesis.graph returns deterministic nodes, edges and consistent summary",
                graph.Schema == "sciark-synthesis@1"
                    && graph.Nodes.Count > 0
                    && graph.Edges.Count > 0
                    && graph.Nodes.Any(node => node.Type == "claim")
                    && graph.Edges.Any(edge => edge.Kind == "claim_conflict" || edge.Kind == "claim_evidence")
                    && graph.Summary.Nodes == graph.Nodes.Count
                    && graph.Summary.Edges == graph.Edges.Count
                    && graph.Summary.Claims >= 2
                    && graph.Summary.Evidence >= 2
                    && graph.Summary.Papers >= 1
                    && graph.Summary.Conflicts >= 1,
                $"nodes={graph.Nodes.Count} edges={graph.Edges.Count} claims={graph.Summary.Claims} "
                    + $"evidence={graph.Summary.Evidence} papers={graph.Summary.Papers} conflicts={graph.Summary.Conflicts}");

            var conflicts = client.GetSynthesisConflicts(phase3Project.Id, synthesisDraft.Id);
            Check("synthesis.conflicts matches the matrix conflict count",
                conflicts.Schema == "sciark-synthesis@1"
                    && conflicts.Conflicts.Count >= 1
                    && conflicts.Summary.Conflicts == conflicts.Conflicts.Count
                    && conflicts.Conflicts.Any(item => item.Id == matrixConflict?.Id && item.ClaimText == matrixConflict?.ClaimText),
                $"conflicts={conflicts.Conflicts.Count} summary={conflicts.Summary.Conflicts}");

            // synthesis.recompute
            var recompute = client.RecomputeSynthesis(phase3Project.Id, synthesisDraft.Id);
            var allowedVerdicts = new HashSet<string>(["match", "mismatch", "cannot_verify"]);
            var allowedKinds = new HashSet<string>(["arithmetic", "percentage", "sample_size", "number", "citation_p", "citation_key"]);
            var verdictCountsConsistent = recompute.Summary.Match == recompute.Items.Count(item => item.Verdict == "match")
                && recompute.Summary.Mismatch == recompute.Items.Count(item => item.Verdict == "mismatch")
                && recompute.Summary.CannotVerify == recompute.Items.Count(item => item.Verdict == "cannot_verify")
                && recompute.Summary.Total == recompute.Items.Count
                && recompute.Summary.Match + recompute.Summary.Mismatch + recompute.Summary.CannotVerify == recompute.Summary.Total;
            Check("synthesis.recompute returns verdicts with consistent summary and anchors",
                recompute.Schema == "sciark-recompute@1"
                    && recompute.ProjectId == phase3Project.Id
                    && recompute.DraftId == synthesisDraft.Id
                    && recompute.Items.Count >= 1
                    && recompute.Items.All(item => allowedVerdicts.Contains(item.Verdict))
                    && recompute.Items.All(item => allowedKinds.Contains(item.Kind))
                    && recompute.Items.All(item => item.Claim is { Length: > 0 } && item.Anchor is { SectionKey.Length: > 0 } && item.Detail is not null)
                    && verdictCountsConsistent
                    && recompute.Items.Any(item => item.Kind == "sample_size" || item.Kind == "arithmetic" || item.Kind == "citation_p"),
                $"schema={recompute.Schema} total={recompute.Summary.Total} match={recompute.Summary.Match} "
                    + $"mismatch={recompute.Summary.Mismatch} cannotVerify={recompute.Summary.CannotVerify} items={recompute.Items.Count}");

            var recomputeScoped = client.RecomputeSynthesis(phase3Project.Id, synthesisDraft.Id, "results");
            Check("synthesis.recompute honors section and block filters",
                recomputeScoped.Filters.SectionKey == "results"
                    && recomputeScoped.Filters.BlockIndex is null
                    && recomputeScoped.Items.All(item => item.Anchor.SectionKey == "results")
                    && recomputeScoped.Summary.Total == recomputeScoped.Items.Count,
                $"section={recomputeScoped.Filters.SectionKey} items={recomputeScoped.Items.Count}");

            var recomputeBlock = client.RecomputeSynthesis(phase3Project.Id, synthesisDraft.Id, "intro", 1);
            Check("synthesis.recompute block filter reports blockIndex and anchors",
                recomputeBlock.Filters.SectionKey == "intro"
                    && recomputeBlock.Filters.BlockIndex == 1
                    && recomputeBlock.Items.All(item => item.Anchor.SectionKey == "intro" && item.Anchor.ParagraphIndex == 1),
                $"section={recomputeBlock.Filters.SectionKey} block={recomputeBlock.Filters.BlockIndex} items={recomputeBlock.Items.Count}");

            // researchmap.generate / save / list / get / diff / delete
            var generatedMap = client.GenerateResearchMap(phase3Project.Id, "Phase 3 地图", synthesisDraft.Id);
            Check("researchmap.generate returns schema, topics, counts and gaps",
                generatedMap.Schema == "sciark-researchmap@1"
                    && generatedMap.ProjectId == phase3Project.Id
                    && generatedMap.DraftId == synthesisDraft.Id
                    && generatedMap.Label == "Phase 3 地图"
                    && generatedMap.Topics.Count >= 1
                    && generatedMap.Counts.Papers >= 1
                    && generatedMap.Counts.Evidence >= 2
                    && generatedMap.Counts.ActiveEvidence >= 2
                    && generatedMap.Counts.Claims >= 2
                    && generatedMap.Counts.AcceptedClaims >= 1,
                $"schema={generatedMap.Schema} topics={generatedMap.Topics.Count} papers={generatedMap.Counts.Papers} "
                    + $"evidence={generatedMap.Counts.ActiveEvidence} claims={generatedMap.Counts.Claims}");

            var savedMapA = client.SaveResearchMap(phase3Project.Id, "Phase 3 快照 A", synthesisDraft.Id);
            Check("researchmap.save stores a snapshot with contentHash and counts",
                savedMapA.Id.Length > 0
                    && savedMapA.ProjectId == phase3Project.Id
                    && savedMapA.Label == "Phase 3 快照 A"
                    && string.Equals(savedMapA.DraftId, synthesisDraft.Id, StringComparison.Ordinal)
                    && savedMapA.Revision == generatedMap.Revision
                    && savedMapA.ContentHash.Length == 64
                    && savedMapA.CreatedAt.Length > 0
                    && savedMapA.Counts.Papers == generatedMap.Counts.Papers
                    && savedMapA.Counts.Evidence == generatedMap.Counts.Evidence,
                $"id={savedMapA.Id} hash={savedMapA.ContentHash[..Math.Min(12, savedMapA.ContentHash.Length)]} revision={savedMapA.Revision}");

            var savedMapB = client.SaveResearchMap(phase3Project.Id, "Phase 3 快照 B", synthesisDraft.Id);
            Check("researchmap.save yields the same contentHash for unchanged state",
                savedMapB.Id.Length > 0
                    && savedMapB.Id != savedMapA.Id
                    && savedMapB.ContentHash == savedMapA.ContentHash,
                $"a={savedMapA.ContentHash[..Math.Min(12, savedMapA.ContentHash.Length)]} b={savedMapB.ContentHash[..Math.Min(12, savedMapB.ContentHash.Length)]}");

            var mapList = client.ListResearchMaps(phase3Project.Id, 20);
            Check("researchmap.list returns both saved snapshots",
                mapList.Any(item => item.Id == savedMapA.Id) && mapList.Any(item => item.Id == savedMapB.Id),
                $"count={mapList.Count}");

            var fetchedMap = client.GetResearchMap(phase3Project.Id, savedMapA.Id);
            Check("researchmap.get returns snapshot meta plus payload schema",
                fetchedMap.Id == savedMapA.Id
                    && fetchedMap.ContentHash == savedMapA.ContentHash
                    && fetchedMap.Payload.Schema == "sciark-researchmap@1"
                    && fetchedMap.Payload.ProjectId == phase3Project.Id
                    && fetchedMap.Payload.Counts.Papers == generatedMap.Counts.Papers
                    && fetchedMap.Payload.Topics.Count == generatedMap.Topics.Count,
                $"id={fetchedMap.Id} payloadSchema={fetchedMap.Payload.Schema} topics={fetchedMap.Payload.Topics.Count}");

            var sameDiff = client.DiffResearchMaps(phase3Project.Id, savedMapA.Id, savedMapB.Id);
            Check("researchmap.diff reports sameContent:true for unchanged snapshots",
                sameDiff.Schema == "sciark-researchmap-diff@1"
                    && sameDiff.SameContent
                    && sameDiff.From.Id == savedMapA.Id
                    && sameDiff.To.Id == savedMapB.Id
                    && (sameDiff.Summary.ValueKind == JsonValueKind.String || sameDiff.Summary.ValueKind == JsonValueKind.Object)
                    && sameDiff.TopicsAdded.Count == 0
                    && sameDiff.TopicsRemoved.Count == 0
                    && sameDiff.TopicChanges.Count == 0
                    && sameDiff.MethodsAdded.Count == 0
                    && sameDiff.GapsAdded.Count == 0,
                $"same={sameDiff.SameContent} from={sameDiff.From.Id} to={sameDiff.To.Id} topicsAdded={sameDiff.TopicsAdded.Count}");

            // A third snapshot after adding a claim must differ from the first one.
            client.CreateClaim(
                phase3Project.Id,
                synthesisDraft.Id,
                "results",
                0,
                "结果段落",
                passageOne.PassageId,
                synthesisCardOne.Id,
                relation: "mention",
                score: 0.5,
                modelId: "probe:manual");
            var savedMapC = client.SaveResearchMap(phase3Project.Id, "Phase 3 快照 C", synthesisDraft.Id);
            var changedDiff = client.DiffResearchMaps(phase3Project.Id, savedMapA.Id, savedMapC.Id);
            Check("researchmap.diff reports changes after a new claim",
                !changedDiff.SameContent
                    && changedDiff.From.Id == savedMapA.Id
                    && changedDiff.To.Id == savedMapC.Id
                    && changedDiff.Summary.ValueKind is JsonValueKind.String or JsonValueKind.Object
                    && changedDiff.Counts.Any(count => count.Name == "claims" && count.Before is not null && count.After is not null)
                    && (changedDiff.TopicsAdded.Count + changedDiff.TopicsRemoved.Count + changedDiff.TopicChanges.Count
                        + changedDiff.GapsAdded.Count + changedDiff.GapsRemoved.Count + changedDiff.ControversiesAdded.Count
                        + changedDiff.ControversiesRemoved.Count + changedDiff.Counts.Count > 0),
                $"same={changedDiff.SameContent} topicsAdded={changedDiff.TopicsAdded.Count} changes={changedDiff.TopicChanges.Count} counts={changedDiff.Counts.Count}");

            Check("researchmap.get/diff reject unknown snapshot ids with not_found",
                LanErrorCode(() => client.GetResearchMap(phase3Project.Id, savedMapA.Id + "-missing")) == "not_found"
                    && LanErrorCode(() => client.DeleteResearchMap(phase3Project.Id, savedMapA.Id + "-missing")) == "not_found"
                    && LanErrorCode(() => client.DiffResearchMaps(phase3Project.Id, savedMapA.Id + "-missing", savedMapB.Id)) == "not_found"
                    && LanErrorCode(() => client.DiffResearchMaps(phase3Project.Id, savedMapA.Id, savedMapB.Id + "-missing")) == "not_found",
                "expected not_found for unknown snapshot ids");

            Check("researchmap.delete removes snapshots and they disappear from the list",
                client.DeleteResearchMap(phase3Project.Id, savedMapA.Id)
                    && client.DeleteResearchMap(phase3Project.Id, savedMapB.Id)
                    && client.DeleteResearchMap(phase3Project.Id, savedMapC.Id)
                    && client.ListResearchMaps(phase3Project.Id, 20).All(item =>
                        item.Id != savedMapA.Id && item.Id != savedMapB.Id && item.Id != savedMapC.Id),
                "delete did not remove all probe snapshots");

            // The matrix conflict should still be there after all the mutations.
            var recheck = client.GetSynthesisConflicts(phase3Project.Id, synthesisDraft.Id);
            Check("synthesis.conflicts survives unrelated snapshot operations",
                recheck.Conflicts.Any(item => item.Id == matrixConflict?.Id),
                $"conflicts={recheck.Conflicts.Count}");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            Console.WriteLine($"  SKIP  Phase 3 synthesis RPC checks (core < 0.26.0: {ex.Code})");
        }
        catch (NativeCoreException ex)
        {
            Check("Phase 3 synthesis & researchmap RPCs are available", false, $"code={ex.Code} message={ex.Message}");
        }
        catch (InvalidOperationException ex)
        {
            Check("Phase 3 synthesis probe fixture setup", false, ex.Message);
        }
    }
}

// ============================================ Phase 4 writing workbench (core 0.27.0)
if (demoMode && status.IsReady)
{
    // Probe support without creating a project: an older core answers unknown_method before the
    // missing-project lookup, while a 0.27+ core answers not_found.
    NativeCoreException? phase4Unsupported = null;
    try
    {
        client.AuditLongform("probe-missing-project-phase4");
    }
    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
    {
        phase4Unsupported = ex;
    }
    catch (NativeCoreException)
    {
        // Writing RPCs exist (not_found for the missing project).
    }
    catch (Exception ex)
    {
        Check("Phase 4 writing RPCs are available", false, $"probe error: {ex.Message}");
    }

    if (phase4Unsupported is not null)
    {
        Console.WriteLine($"  SKIP  Phase 4 writing RPC checks (core < 0.27.0: {phase4Unsupported.Code})");
    }
    else
    {
        try
        {
            var phase4Project = client.CreateProject(new CreateProjectRequest
            {
                Title = "Phase 4 写作工作台演示",
                Field = "科研工程",
                Question = "验证 editor.previewDiff/applyPartial/revert、longform.audit、bilingual.* 与 reference.check 契约",
            });

            client.ImportPapers(phase4Project.Id,
            [
                new PaperRecord
                {
                    Title = "Smith 2020 Sleep",
                    Authors = ["J. Smith"],
                    Year = 2020,
                    Venue = "Probe Journal",
                    Abstract = "Probe writing workbench paper record.",
                    Source = "crossref"
                }
            ]);

            const string originalParagraph = "结果表明，去除率为 82%[P1]，图 1 显示重要研究结论重要研究结论重要研究结论。";
            const string proposedParagraph = "结果表明，去除率为 82%[P1]，图 1 显示重要研究结论，详见补充材料。";
            var phase4Draft = client.ApplyDocument(new DocumentApplyRequest
            {
                ProjectId = phase4Project.Id,
                Title = "Phase 4 写作工作台文稿",
                BaseRevision = 0,
                Kind = "manual",
                Label = "Phase 4 新建文稿",
                Sections =
                [
                    new DocumentSectionInput { Key = "intro", Title = "引言", Content = originalParagraph },
                ],
            });
            Check("Phase 4 fixture creates a structured draft via document.apply",
                phase4Draft.Id.Length > 0 && phase4Draft.Revision >= 1
                    && phase4Draft.Sections.Count == 1 && phase4Draft.Sections[0].Content == originalParagraph,
                $"draft={phase4Draft.Id} revision={phase4Draft.Revision}");

            // ---- editor.previewDiff (explicit original/proposed, no suggestion)
            var directPreview = client.PreviewEditorDiff(phase4Project.Id, originalText: originalParagraph, proposedText: proposedParagraph);
            var directChanged = directPreview.Hunks.Where(hunk => hunk.Kind != "equal").ToList();
            Check("editor.previewDiff returns hunks, stats and a passing guard for a faithful rewrite",
                directPreview.Schema == "sciark-editor@1"
                    && !directPreview.Same
                    && directPreview.Hunks.Count >= 1
                    && directChanged.Count >= 2
                    && directPreview.Hunks.All(hunk => hunk.Kind is "equal" or "insert" or "delete")
                    && directPreview.Hunks.All(hunk => hunk.Index >= 0)
                    && directPreview.Stats.OriginalChars == originalParagraph.Length
                    && directPreview.Stats.ProposedChars == proposedParagraph.Length
                    && directPreview.Stats.EqualChars > 0
                    && directPreview.Stats.InsertedChars > 0
                    && directPreview.Stats.DeletedChars > 0
                    && directPreview.Guard.Ok
                    && directPreview.Guard.Violations.Count == 0,
                $"schema={directPreview.Schema} same={directPreview.Same} hunks={directPreview.Hunks.Count} changed={directChanged.Count} "
                    + $"stats={directPreview.Stats.OriginalChars}/{directPreview.Stats.ProposedChars}/{directPreview.Stats.EqualChars}/{directPreview.Stats.InsertedChars}/{directPreview.Stats.DeletedChars} guard={directPreview.Guard.Ok}");

            var samePreview = client.PreviewEditorDiff(phase4Project.Id, originalText: originalParagraph, proposedText: originalParagraph);
            Check("editor.previewDiff reports same=true and no changed hunks for identical text",
                samePreview.Schema == "sciark-editor@1"
                    && samePreview.Same
                    && samePreview.Hunks.All(hunk => hunk.Kind == "equal")
                    && samePreview.Stats.InsertedChars == 0
                    && samePreview.Stats.DeletedChars == 0,
                $"same={samePreview.Same} hunks={samePreview.Hunks.Count} inserted={samePreview.Stats.InsertedChars} deleted={samePreview.Stats.DeletedChars}");

            var numberChangePreview = client.PreviewEditorDiff(
                phase4Project.Id,
                originalText: originalParagraph,
                proposedText: "结果表明，去除率为 28%[P1]，图 1 显示核心成分。");
            Check("editor.previewDiff guard fails when a protected number changes",
                numberChangePreview.Schema == "sciark-editor@1"
                    && !numberChangePreview.Guard.Ok
                    && numberChangePreview.Guard.Violations.Count >= 1
                    && numberChangePreview.Guard.Summary.Length > 0,
                $"guard={numberChangePreview.Guard.Ok} violations={numberChangePreview.Guard.Violations.Count} summary={numberChangePreview.Guard.Summary}");

            // ---- create manual suggestion, preview by id, partial adoption, revert
            var phase4Suggestion = client.Invoke<Suggestion>("editor.createSuggestion", new Dictionary<string, object?>
            {
                ["projectId"] = phase4Project.Id,
                ["draftId"] = phase4Draft.Id,
                ["sectionKey"] = "intro",
                ["blockIndex"] = 0,
                ["originalText"] = originalParagraph,
                ["proposedText"] = proposedParagraph,
                ["rationale"] = "Phase 4 partial adoption probe",
                ["source"] = "manual",
            });
            Check("editor.createSuggestion stores a pending manual suggestion",
                phase4Suggestion.Id.Length > 0 && phase4Suggestion.Status == "pending" && phase4Suggestion.Source == "manual",
                $"id={phase4Suggestion.Id} status={phase4Suggestion.Status} source={phase4Suggestion.Source}");

            var suggestionPreview = client.PreviewEditorDiff(phase4Project.Id, suggestionId: phase4Suggestion.Id);
            var suggestionChanged = suggestionPreview.Hunks.Where(hunk => hunk.Kind != "equal").Select(hunk => hunk.Index).ToList();
            Check("editor.previewDiff by suggestionId matches the direct diff",
                suggestionPreview.Schema == "sciark-editor@1"
                    && !suggestionPreview.Same
                    && suggestionChanged.Count >= 2
                    && suggestionPreview.Guard.Ok
                    && suggestionPreview.Stats.OriginalChars == directPreview.Stats.OriginalChars
                    && suggestionPreview.Stats.ProposedChars == directPreview.Stats.ProposedChars,
                $"hunks={suggestionPreview.Hunks.Count} changed={suggestionChanged.Count} guard={suggestionPreview.Guard.Ok}");

            var invalidSelection = LanErrorCode(() => client.ApplyEditorPartial(phase4Project.Id, phase4Suggestion.Id, [], draftId: phase4Draft.Id));
            var outOfRangeSelection = LanErrorCode(() => client.ApplyEditorPartial(phase4Project.Id, phase4Suggestion.Id, [9999], draftId: phase4Draft.Id));
            Check("editor.applyPartial rejects an empty or unknown hunk selection with invalid_params",
                invalidSelection == "invalid_params" && outOfRangeSelection == "invalid_params",
                $"empty={invalidSelection} unknown={outOfRangeSelection}");

            var lastChangedHunk = suggestionChanged[^1];
            var partial = client.ApplyEditorPartial(
                phase4Project.Id,
                phase4Suggestion.Id,
                [lastChangedHunk],
                draftId: phase4Draft.Id,
                label: "部分采纳建议");
            Check("editor.applyPartial applies only the selected hunk and reports skipped hunks",
                partial.Applied
                    && partial.Suggestion.Id == phase4Suggestion.Id
                    && partial.Suggestion.Status == "accepted"
                    && partial.AppliedHunks.Count == 1 && partial.AppliedHunks[0] == lastChangedHunk
                    && partial.SkippedHunks.Count >= 1
                    && partial.Draft is not null
                    && partial.MergedText.Length > 0
                    && partial.MergedText != originalParagraph
                    && partial.MergedText != proposedParagraph
                    && partial.Draft.Sections.Count == 1
                    && partial.Draft.Sections[0].Content == partial.MergedText,
                $"applied={partial.Applied} status={partial.Suggestion?.Status} appliedHunks={string.Join(",", partial.AppliedHunks ?? [])} "
                    + $"skippedHunks={string.Join(",", partial.SkippedHunks ?? [])} mergedLen={partial.MergedText?.Length}");

            var afterPartialDoc = client.GetDocument(phase4Project.Id, phase4Draft.Id);
            Check("partial adoption persists the merged paragraph in the draft",
                afterPartialDoc.Revision == phase4Draft.Revision + 1
                    && afterPartialDoc.Sections.Count == 1
                    && afterPartialDoc.Sections[0].Content == partial.MergedText,
                $"revision={afterPartialDoc.Revision} contentLen={afterPartialDoc.Sections.FirstOrDefault()?.Content.Length}");

            var revert = client.RevertEditorSuggestion(phase4Project.Id, phase4Suggestion.Id, draftId: phase4Draft.Id);
            var revertedDoc = client.GetDocument(phase4Project.Id, phase4Draft.Id);
            Check("editor.revert restores the paragraph and appends a restore revision",
                revert.Reverted
                    && revert.Draft is not null
                    && revertedDoc.Revision == afterPartialDoc.Revision + 1
                    && revertedDoc.Sections.Count == 1
                    && revertedDoc.Sections[0].Content == originalParagraph
                    && revert.Reason.Length >= 0,
                $"reverted={revert.Reverted} revision={revertedDoc.Revision} reason={revert.Reason} content={revertedDoc.Sections.FirstOrDefault()?.Content}");

            // ---- editor.diagnostics with additive kinds (template / repeated / long paragraph)
            var repeatedSentence = "本文旨在探讨微塑料的沉降机制并分析其影响因素";
            var longParagraph = string.Join("", Enumerable.Repeat("重要研究结论在沉积物中反复出现并影响沉降通量。", 40));
            var diagnosticsContent = string.Join("\n\n",
            [
                repeatedSentence + "。" + repeatedSentence + "。",
                longParagraph,
                "重要研究结论重要研究结论重要研究结论重要研究结论重要研究结论重要研究结论重要研究结论。",
            ]);
            var diagnosticsDoc = client.PatchSection(phase4Project.Id, phase4Draft.Id, "intro", diagnosticsContent, revertedDoc.Revision, label: "Phase 4 诊断测试");
            var phase4Diagnostics = client.EditorDiagnostics(phase4Project.Id, phase4Draft.Id, "intro");
            var allowedKinds = new HashSet<string>(["long_sentence", "hedge_stack", "stock_phrase", "list_of_three", "template_tone", "repeated_sentence", "repeated_phrase", "long_paragraph"]);
            var seenKinds = phase4Diagnostics.Paragraphs.SelectMany(p => p.Diagnostics).Select(d => d.Kind).ToHashSet();
            var newKinds = new HashSet<string>(["template_tone", "repeated_sentence", "repeated_phrase", "long_paragraph"]);
            Check("editor.diagnostics surfaces additive writing kinds for repeated/template/long-paragraph fixtures",
                phase4Diagnostics.Schema.Length > 0
                    && phase4Diagnostics.FlaggedCount >= 1
                    && phase4Diagnostics.Paragraphs.Count >= 1
                    && seenKinds.IsSubsetOf(allowedKinds)
                    && seenKinds.Any(newKinds.Contains)
                    && phase4Diagnostics.Paragraphs.All(p => p.Diagnostics.All(d => d.Message.Length > 0 && d.Severity.Length > 0)),
                $"flagged={phase4Diagnostics.FlaggedCount} kinds={string.Join(",", seenKinds)} paragraphs={phase4Diagnostics.Paragraphs.Count}");

            // ---- longform.build / longform.audit / longform.digest / longform.progress
            var auditBeforeBuild = client.AuditLongform(phase4Project.Id);
            Check("longform.audit reports built=false before the first blueprint build",
                auditBeforeBuild.Schema == "sciark-longform@1"
                    && !auditBeforeBuild.Built
                    && auditBeforeBuild.Chapters.Count == 0
                    && auditBeforeBuild.CompleteBlocked,
                $"schema={auditBeforeBuild.Schema} built={auditBeforeBuild.Built} chapters={auditBeforeBuild.Chapters.Count}");

            var builtBlueprint = client.LongformBuild(phase4Project.Id, draftId: phase4Draft.Id);
            var blueprintChapters = builtBlueprint.Blueprint?.Chapters ?? [];
            var audit = client.AuditLongform(phase4Project.Id);
            var firstAuditChapter = audit.Chapters.FirstOrDefault();
            Check("longform.audit reports built blueprint, budget vs actual and completeBlocked",
                audit.Schema == "sciark-longform@1"
                    && audit.ProjectId == phase4Project.Id
                    && audit.Built
                    && audit.Chapters.Count >= 1
                    && audit.Chapters.Count == blueprintChapters.Count
                    && firstAuditChapter is { SectionKey.Length: > 0, Contract.Papers: > 0, Contract.Citations: > 0, Contract.Figures: > 0 }
                    && firstAuditChapter.Title.Length > 0 && firstAuditChapter.Order >= 1
                    && firstAuditChapter.Actual.Papers >= 0 && firstAuditChapter.Actual.Citations >= 0 && firstAuditChapter.Actual.Figures >= 0
                    && firstAuditChapter.ActualWords >= 0 && firstAuditChapter.Words >= 0 && firstAuditChapter.TargetWords >= 100
                    && firstAuditChapter.Percent is >= 0 and <= 100
                    && audit.Summary.Chapters == audit.Chapters.Count
                    && audit.Summary.Done + audit.Summary.Planned + audit.Summary.Drafting == audit.Summary.Chapters
                    && audit.CompleteBlocked,
                $"built={audit.Built} chapters={audit.Chapters.Count} blocked={audit.CompleteBlocked} summaryChapters={audit.Summary.Chapters} "
                    + $"contract={firstAuditChapter?.Contract.Papers}/{firstAuditChapter?.Contract.Citations}/{firstAuditChapter?.Contract.Figures} "
                    + $"actual={firstAuditChapter?.Actual.Papers}/{firstAuditChapter?.Actual.Citations}/{firstAuditChapter?.Actual.Figures}");

            if (firstAuditChapter is not null)
            {
                var conflictDoc = client.GetDocument(phase4Project.Id, phase4Draft.Id);
            client.PatchSection(phase4Project.Id, phase4Draft.Id, "intro", originalParagraph, conflictDoc.Revision, label: "Phase 4 冲突前置复位");
            var conflictSuggestion = client.Invoke<Suggestion>("editor.createSuggestion", new Dictionary<string, object?>
            {
                ["projectId"] = phase4Project.Id,
                ["draftId"] = phase4Draft.Id,
                ["sectionKey"] = "intro",
                ["blockIndex"] = 0,
                ["originalText"] = originalParagraph,
                ["proposedText"] = "结果表明，去除率为 82%[P1]，图 1 显示核心成分。",
                ["rationale"] = "Phase 4 revert conflict probe",
                ["source"] = "manual",
            });
            var conflictPreview = client.PreviewEditorDiff(phase4Project.Id, suggestionId: conflictSuggestion.Id);
            var conflictHunks = conflictPreview.Hunks.Where(hunk => hunk.Kind != "equal").Select(hunk => hunk.Index).ToList();
            var conflictAccept = client.ApplyEditorPartial(phase4Project.Id, conflictSuggestion.Id, conflictHunks, draftId: phase4Draft.Id, label: "采纳以测试撤回冲突");
            var conflictBase = client.GetDocument(phase4Project.Id, phase4Draft.Id).Revision;
            var shifted = client.PatchSection(phase4Project.Id, phase4Draft.Id, "intro", originalParagraph + "\n\n第二轮附加段落。", conflictBase, label: "Phase 4 冲突前置改动");
            var conflictError = LanError(() => client.RevertEditorSuggestion(phase4Project.Id, conflictSuggestion.Id, draftId: phase4Draft.Id, baseRevision: conflictBase));
            Check("editor.revert with a stale baseRevision returns conflict with data.currentRevision",
                conflictAccept.Applied
                    && conflictError is not null
                    && conflictError.Code == "conflict"
                    && NativeCoreClient.TryGetConflictCurrentRevision(conflictError) == shifted.Revision,
                $"accepted={conflictAccept.Applied} code={conflictError?.Code} current={(conflictError is null ? null : NativeCoreClient.TryGetConflictCurrentRevision(conflictError))} revision={shifted.Revision}");

            var notDoneDigest = client.LongformDigest(phase4Project.Id, firstAuditChapter.ChapterId, "Phase 4 摘要检查点（未完成）", 1, 200, false);
                var afterNotDone = client.AuditLongform(phase4Project.Id);
                var stillOpen = afterNotDone.Chapters.FirstOrDefault(c => c.ChapterId == firstAuditChapter.ChapterId);
                Check("longform.digest with markDone=false does not mark the chapter done",
                    notDoneDigest.Digest.ChapterId == firstAuditChapter.ChapterId
                        && notDoneDigest.Chapter.Status != "done"
                        && stillOpen is not null && stillOpen.Status != "done"
                        && afterNotDone.CompleteBlocked,
                    $"status={stillOpen?.Status} blocked={afterNotDone.CompleteBlocked}");

                var doneDigest = client.LongformDigest(phase4Project.Id, firstAuditChapter.ChapterId, "Phase 4 摘要检查点（完成）", 2, 400, true);
                var afterDone = client.AuditLongform(phase4Project.Id);
                var progressAfterDone = client.LongformProgress(phase4Project.Id);
                var digests = client.LongformDigests(phase4Project.Id, firstAuditChapter.ChapterId, 20);
                var allSingleDone = audit.Chapters.Count == 1;
                Check("longform.digest with markDone=true updates audit status, progress and digest history",
                    doneDigest.Chapter.Status == "done"
                        && afterDone.Chapters.Any(c => c.ChapterId == firstAuditChapter.ChapterId && c.Status == "done")
                        && afterDone.Summary.Done >= 1
                        && progressAfterDone.Done >= 1
                        && digests.Digests.Count >= 2
                        && digests.Digests.Any(d => d.Summary.Contains("完成", StringComparison.Ordinal))
                        && (allSingleDone ? !afterDone.CompleteBlocked : true),
                    $"done={afterDone.Summary.Done} progressDone={progressAfterDone.Done} blocked={afterDone.CompleteBlocked} digests={digests.Digests.Count}");
            }

            // ---- bilingual.save / compare / list / delete / sourceChanged
            var bilingualInitial = client.CompareBilingual(phase4Project.Id, phase4Draft.Id, "en");
            Check("bilingual.compare reports missing translations before any save",
                bilingualInitial.Schema == "sciark-bilingual@1"
                    && bilingualInitial.ProjectId == phase4Project.Id
                    && bilingualInitial.DraftId == phase4Draft.Id
                    && bilingualInitial.Summary.Paragraphs >= 1
                    && bilingualInitial.Summary.Missing == bilingualInitial.Summary.Paragraphs
                    && bilingualInitial.Summary.Translated == 0
                    && bilingualInitial.Summary.Aligned == 0
                    && bilingualInitial.Pairs.Count == bilingualInitial.Summary.Paragraphs
                    && bilingualInitial.Pairs.All(pair => pair.Status == "missing" && pair.Lang == "en"
                        && pair.Issues.Any(issue => issue.Kind == "missing_translation")),
                $"schema={bilingualInitial.Schema} paragraphs={bilingualInitial.Summary.Paragraphs} missing={bilingualInitial.Summary.Missing} pairs={bilingualInitial.Pairs.Count}");

            var sourceParagraph1 = originalParagraph;
            var alignedTranslation = "The results suggest that the removal rate is 82%[P1], and Figure 1 shows the important research conclusion.";
            var savedAligned = client.SaveBilingualPair(phase4Project.Id, phase4Draft.Id, "intro", 0, "en", alignedTranslation);
            Check("bilingual.save stores a paragraph pair with hashes and sourceChanged=false",
                savedAligned.Pair.Id.Length > 0
                    && savedAligned.Pair.ProjectId == phase4Project.Id
                    && savedAligned.Pair.DraftId == phase4Draft.Id
                    && savedAligned.Pair.SectionKey == "intro"
                    && savedAligned.Pair.BlockIndex == 0
                    && savedAligned.Pair.Lang == "en"
                    && savedAligned.Pair.Text == alignedTranslation
                    && savedAligned.Pair.TextHash.Length > 0
                    && savedAligned.Pair.SourceHash.Length > 0
                    && savedAligned.Pair.CurrentSourceHash == savedAligned.Pair.SourceHash
                    && !savedAligned.Pair.SourceChanged
                    && savedAligned.Pair.SourceText == sourceParagraph1,
                $"id={savedAligned.Pair.Id} sourceChanged={savedAligned.Pair.SourceChanged} hashes={savedAligned.Pair.SourceHash.Length}/{savedAligned.Pair.TextHash.Length}");

            var alignedCompare = client.CompareBilingual(phase4Project.Id, phase4Draft.Id, "en");
            Check("bilingual.compare marks a faithful translation aligned",
                alignedCompare.Summary.Translated >= 1
                    && alignedCompare.Summary.Aligned >= 1
                    && alignedCompare.Pairs.Any(pair => pair.Id == savedAligned.Pair.Id && pair.Status == "aligned"
                        && pair.TranslatedText == alignedTranslation && pair.Issues.Count == 0),
                $"translated={alignedCompare.Summary.Translated} aligned={alignedCompare.Summary.Aligned} "
                    + $"status={alignedCompare.Pairs.FirstOrDefault()?.Status} issues={alignedCompare.Pairs.FirstOrDefault()?.Issues.Count} "
                    + $"kinds={string.Join(",", alignedCompare.Pairs.FirstOrDefault()?.Issues.Select(i => i.Kind + ":" + i.Detail) ?? [])} "
                    + $"sourceEq={savedAligned.Pair.SourceText == sourceParagraph1} textEq={savedAligned.Pair.Text == alignedTranslation} "
                    + $"src={savedAligned.Pair.SourceText} tr={savedAligned.Pair.Text}");

            const string badTranslation = "This paragraph changed the numbers to 28% and dropped the citation.";
            client.SaveBilingualPair(phase4Project.Id, phase4Draft.Id, "intro", 0, "en", badTranslation);
            var reviewCompare = client.CompareBilingual(phase4Project.Id, phase4Draft.Id, "en");
            var reviewPair = reviewCompare.Pairs.FirstOrDefault(pair => pair.Id == savedAligned.Pair.Id);
            Check("bilingual.compare flags a translation with mismatched numbers/citations as needs_review",
                reviewCompare.Summary.NeedsReview >= 1
                    && reviewPair is { Status: "needs_review", TranslatedText: badTranslation }
                    && reviewPair.Issues.Any(issue => issue.Kind == "number")
                    && reviewPair.Issues.Any(issue => issue.Kind == "citation"),
                $"needsReview={reviewCompare.Summary.NeedsReview} status={reviewPair?.Status} issues={string.Join(",", reviewPair?.Issues.Select(i => i.Kind) ?? [])}");

            var bilingualList = client.ListBilingualPairs(phase4Project.Id, phase4Draft.Id, "en");
            Check("bilingual.list returns stored pairs and summary",
                bilingualList.Schema == "sciark-bilingual@1"
                    && bilingualList.Pairs.Count >= 1
                    && bilingualList.Pairs.Any(pair => pair.Id == savedAligned.Pair.Id && pair.Text == badTranslation)
                    && bilingualList.Summary.Pairs == bilingualList.Pairs.Count
                    && bilingualList.Summary.SourceChanged == 0,
                $"pairs={bilingualList.Pairs.Count} summary={bilingualList.Summary.Pairs} changed={bilingualList.Summary.SourceChanged}");

            var changedContent = diagnosticsDoc.Sections[0].Content.Replace("微塑料", "纳米塑料");
            var beforeSourceChange = client.GetDocument(phase4Project.Id, phase4Draft.Id);
            var updatedSourceDoc = client.PatchSection(phase4Project.Id, phase4Draft.Id, "intro", changedContent, beforeSourceChange.Revision, label: "Phase 4 修改源段落");
            var changedCompare = client.CompareBilingual(phase4Project.Id, phase4Draft.Id, "en");
            var changedPair = changedCompare.Pairs.FirstOrDefault(pair => pair.SectionKey == "intro" && pair.BlockIndex == 0 && pair.Lang == "en");
            Check("bilingual.compare marks the pair sourceChanged after the draft paragraph changes",
                updatedSourceDoc.Revision > diagnosticsDoc.Revision
                    && changedPair is not null
                    && changedPair.SourceChanged
                    && changedPair.Status == "needs_review"
                    && changedPair.Issues.Any(issue => issue.Kind == "source_changed"),
                $"revision={updatedSourceDoc.Revision} sourceChanged={changedPair?.SourceChanged} status={changedPair?.Status} issues={string.Join(",", changedPair?.Issues.Select(i => i.Kind) ?? [])}");

            var deletedPair = client.DeleteBilingualPair(phase4Project.Id, savedAligned.Pair.Id);
            var afterDeleteList = client.ListBilingualPairs(phase4Project.Id, phase4Draft.Id, "en");
            Check("bilingual.delete removes the pair and list reflects it",
                deletedPair
                    && afterDeleteList.Pairs.All(pair => pair.Id != savedAligned.Pair.Id)
                    && afterDeleteList.Summary.Pairs == afterDeleteList.Pairs.Count,
                $"deleted={deletedPair} remaining={afterDeleteList.Pairs.Count}");

            // ---- reference.check validation only (never triggers network in probe)
            var emptyRefCode = LanErrorCode(() => client.CheckReference());
            var shortRefCode = LanErrorCode(() => client.CheckReference(query: "a"));
            Check("reference.check rejects empty params and too-short query with invalid_params without networking",
                emptyRefCode == "invalid_params" && shortRefCode == "invalid_params",
                $"empty={emptyRefCode} short={shortRefCode}");
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            Console.WriteLine($"  SKIP  Phase 4 writing RPC checks (core < 0.27.0: {ex.Code})");
        }
        catch (NativeCoreException ex)
        {
            Check("Phase 4 writing RPCs are available", false, $"code={ex.Code} message={ex.Message}");
        }
        catch (InvalidOperationException ex)
        {
            Check("Phase 4 writing probe fixture setup", false, ex.Message);
        }
    }
}

// ============================================ BYOK & Local CLI (core 0.30.0; client-side)
Console.WriteLine();
Console.WriteLine("BYOK & Local CLI model connections");

// DTO shape: cliAgent is optional and omitted when null.
var byokProfileJson = """{"id":"p-byok","label":"BYOK","kind":"chat","transport":"byok","baseUrl":"https://api.example.com/v1","model":"gpt-4o-mini","enabled":true}""";
var parsedByok = JsonSerializer.Deserialize<ModelProfile>(byokProfileJson)!;
Check("ModelProfile DTO parses/omits nullable cliAgent and keeps byok fields",
    parsedByok.Transport == "byok"
        && parsedByok.BaseUrl == "https://api.example.com/v1"
        && parsedByok.CliAgent is null
        && !JsonSerializer.Serialize(parsedByok).Contains("cliAgent", StringComparison.Ordinal),
    JsonSerializer.Serialize(parsedByok));
var localCliProfile = new ModelProfile
{
    Id = "p-cli",
    Label = "Claude CLI",
    Kind = "chat",
    Transport = "local-cli",
    BaseUrl = string.Empty,
    Model = string.Empty,
    Enabled = true,
    CliAgent = " claude ",
};
var localCliJson = JsonSerializer.Serialize(localCliProfile);
var reparsedCli = JsonSerializer.Deserialize<ModelProfile>(localCliJson)!;
Check("ModelProfile DTO round-trips cliAgent",
    localCliJson.Contains("\"cliAgent\":\" claude \"", StringComparison.Ordinal)
        && reparsedCli.CliAgent == " claude ",
    localCliJson);

// Prompt flattening is deterministic.
var cliPrompt = LocalCliRunner.BuildPrompt(
[
    ModelChatMessage.System("S1"),
    ModelChatMessage.User("U1"),
    ModelChatMessage.Assistant("A1"),
]);
Check("LocalCliRunner.BuildPrompt flattens roles deterministically",
    cliPrompt == "[system]\nS1\n\n[user]\nU1\n\n[assistant]\nA1",
    cliPrompt.Replace("\n", "\\n"));

// Argument safety: fixed flags, no bypass, prompt over stdin.
var claudeArgs = LocalCliRunner.BuildArgumentsClaude(new ModelProfile { Model = "" });
var claudeArgsWithModel = LocalCliRunner.BuildArgumentsClaude(new ModelProfile { Model = "claude-sonnet-4-5" });
Check("BuildArgumentsClaude uses safe flags, empty tools list and optional model override",
    claudeArgs.SequenceEqual(["-p", "--output-format", "json", "--safe-mode", "--no-session-persistence", "--tools", ""])
        && claudeArgsWithModel.SequenceEqual(["-p", "--output-format", "json", "--safe-mode", "--no-session-persistence", "--model", "claude-sonnet-4-5", "--tools", ""])
        && !claudeArgsWithModel.Concat(claudeArgs).Any(arg =>
            arg.Contains("dangerously", StringComparison.OrdinalIgnoreCase)
            || arg.Contains("bypassPermissions", StringComparison.OrdinalIgnoreCase)
            || arg.Contains("--permission-mode", StringComparison.OrdinalIgnoreCase)),
    string.Join(" | ", claudeArgsWithModel));
var codexArgs = LocalCliRunner.BuildArgumentsCodex(new ModelProfile { Model = "gpt-5-codex" }, @"C:\Temp\out.txt");
Check("BuildArgumentsCodex uses read-only sandbox, ephemeral, JSON and last-message file",
    codexArgs.SequenceEqual(["exec", "--skip-git-repo-check", "--sandbox", "read-only", "--color", "never", "--ephemeral", "--json", "-o", @"C:\Temp\out.txt", "-m", "gpt-5-codex", "-"])
        && !codexArgs.Any(arg => arg.Contains("danger-full-access", StringComparison.OrdinalIgnoreCase) || arg.Contains("workspace-write", StringComparison.OrdinalIgnoreCase)),
    string.Join(" | ", codexArgs));
var codexArgsNoModel = LocalCliRunner.BuildArgumentsCodex(new ModelProfile { Model = "" }, @"C:\Temp\out.txt");
Check("BuildArgumentsCodex omits model flags when no override is set",
    codexArgsNoModel[^1] == "-" && !codexArgsNoModel.Contains("-m"),
    string.Join(" | ", codexArgsNoModel));

// Unsafe model override is rejected before any process is launched.
var unsafeModelFailure = LocalCliRunner.ChatAsync(
    new ModelProfile
    {
        Id = "danger",
        Label = "danger",
        Kind = "chat",
        Transport = "local-cli",
        BaseUrl = string.Empty,
        Model = "ok; calc.exe",
        CliAgent = "claude",
    },
    [ModelChatMessage.User("hi")]).GetAwaiter().GetResult();
Check("LocalCliRunner rejects unsafe model overrides before spawning",
    !unsafeModelFailure.Success && unsafeModelFailure.Error?.Contains("模型名称无效", StringComparison.Ordinal) == true,
    unsafeModelFailure.Error);

// Pure Claude output parser.
var claudeSample = """{"is_error":false,"subtype":"success","stop_reason":"end_turn","result":"  连接成功。\n第二行  ","usage":{"input_tokens":1300,"output_tokens":16,"cache_read_input_tokens":0},"modelUsage":{"claude-test-model":{"inputTokens":1300,"outputTokens":16}}}""";
var claudeSuccess = LocalCliRunner.ParseClaudeOutput(claudeSample, null, 1234, 0);
Check("ParseClaudeOutput success reports result, usage and model from modelUsage",
    claudeSuccess.Success
        && claudeSuccess.Content == "连接成功。\n第二行"
        && claudeSuccess.Model == "claude-test-model"
        && claudeSuccess.Usage is { PromptTokens: 1300, CompletionTokens: 16, TotalTokens: 1316 }
        && claudeSuccess.FinishReason == "end_turn"
        && claudeSuccess.StatusCode == 0
        && claudeSuccess.ElapsedMilliseconds == 1234,
    $"success={claudeSuccess.Success} model={claudeSuccess.Model} tokens={claudeSuccess.Usage?.TotalTokens} error={claudeSuccess.Error}");
var claudeModelOverride = LocalCliRunner.ParseClaudeOutput(claudeSample, "claude-opus-4-5", 10, 0);
Check("ParseClaudeOutput prefers the configured model override",
    claudeModelOverride.Success && claudeModelOverride.Model == "claude-opus-4-5",
    claudeModelOverride.Model);
var claudeErrorJson = """{"is_error":true,"subtype":"error_during_execution","result":"模型不可用 sk-ant-secret1234567890","usage":{"input_tokens":5,"output_tokens":0}}""";
var claudeErrorResult = LocalCliRunner.ParseClaudeOutput(claudeErrorJson, "", null, 20, 1);
Check("ParseClaudeOutput maps is_error/non-zero exit to Chinese failure without secrets",
    !claudeErrorResult.Success
        && claudeErrorResult.Error?.Contains("本地 Claude Code 调用失败（退出码 1）", StringComparison.Ordinal) == true
        && !claudeErrorResult.Error!.Contains("sk-ant-secret1234567890", StringComparison.Ordinal)
        && claudeErrorResult.ElapsedMilliseconds == 20,
    claudeErrorResult.Error);
var claudeEmptyResult = LocalCliRunner.ParseClaudeOutput("""{"is_error":false,"subtype":"success","result":"","usage":{"input_tokens":1,"output_tokens":0}}""", "warning: \u0007 noisy stderr", null, 30, 0);
Check("ParseClaudeOutput rejects an empty success result",
    !claudeEmptyResult.Success && claudeEmptyResult.Error?.Contains("未返回有效结果", StringComparison.Ordinal) == true,
    claudeEmptyResult.Error);
var claudeNonJson = LocalCliRunner.ParseClaudeOutput("not json at all", "Error: process crashed \u001b[31m", "claude-x", 40, 2);
Check("ParseClaudeOutput handles non-JSON stdout with sanitized stderr",
    !claudeNonJson.Success
        && claudeNonJson.Model == "claude-x"
        && claudeNonJson.Error?.Contains("退出码 2", StringComparison.Ordinal) == true
        && claudeNonJson.Error!.Contains("Error: process crashed", StringComparison.Ordinal)
        && !claudeNonJson.Error.Contains('\u001b')
        && claudeNonJson.Error.Length <= 380,
    claudeNonJson.Error);
var claudeLogPrefix = LocalCliRunner.ParseClaudeOutput("some log line\n" + claudeSample, null, 50, 0);
Check("ParseClaudeOutput tolerates leading log lines before the JSON object",
    claudeLogPrefix.Success && claudeLogPrefix.Content == "连接成功。\n第二行",
    claudeLogPrefix.Error);

// Pure Codex output parser.
var codexFile = LocalCliRunner.ParseCodexOutput("{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":120,\"output_tokens\":8}}", "  CODEX_OK\n", null, 77, 0);
Check("ParseCodexOutput prefers last-message file content and maps usage",
    codexFile.Success
        && codexFile.Content == "CODEX_OK"
        && codexFile.Model == "codex"
        && codexFile.Usage is { PromptTokens: 120, CompletionTokens: 8, TotalTokens: 128 }
        && codexFile.ElapsedMilliseconds == 77,
    $"success={codexFile.Success} content={codexFile.Content} tokens={codexFile.Usage?.TotalTokens}");
var codexJsonl = string.Join("\n",
    """{"type":"thread.started","thread_id":"t1"}""",
    """{"type":"turn.started"}""",
    """{"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"第一段"}}""",
    """{"type":"item.completed","item":{"id":"i2","type":"reasoning","text":"thinking..."}}""",
    """{"type":"item.completed","item":{"id":"i3","type":"agent_message","text":"  最终回答\n第二行 "}}""",
    """{"type":"turn.completed","usage":{"input_tokens":50,"output_tokens":9}}""");
var codexFallback = LocalCliRunner.ParseCodexOutput(codexJsonl, null, "gpt-5-codex", 90, 0);
Check("ParseCodexOutput falls back to the last JSONL agent_message and usage",
    codexFallback.Success
        && codexFallback.Content == "最终回答\n第二行"
        && codexFallback.Model == "gpt-5-codex"
        && codexFallback.Usage is { PromptTokens: 50, CompletionTokens: 9, TotalTokens: 59 },
    $"success={codexFallback.Success} content={codexFallback.Content} error={codexFallback.Error}");
var codexAltShape = LocalCliRunner.ParseCodexOutput("""{"type":"agent_message","text":"ALT"}""" + "\n" + """{"result":"RES"}""", null, null, 1, 0);
Check("ParseCodexOutput accepts alternate agent_message/result shapes",
    codexAltShape.Success && codexAltShape.Content == "ALT",
    codexAltShape.Content);
var codexFailed = LocalCliRunner.ParseCodexOutput(
    """{"type":"turn.failed","error":{"message":"sandbox denied sk-proj-secret1234567890"}}""",
    "ignored",
    null,
    10,
    1);
Check("ParseCodexOutput maps a failed turn to Chinese failure without secrets",
    !codexFailed.Success
        && codexFailed.Error?.Contains("本地 Codex CLI 调用失败（退出码 1", StringComparison.Ordinal) == true
        && !codexFailed.Error!.Contains("sk-proj-secret1234567890", StringComparison.Ordinal),
    codexFailed.Error);
var codexPlainTextIgnored = LocalCliRunner.ParseCodexOutput("just some warning log CODEX_OK", null, "codex", 10, 0);
Check("ParseCodexOutput ignores non-JSON stdout noise",
    !codexPlainTextIgnored.Success && codexPlainTextIgnored.Content.Length == 0,
    codexPlainTextIgnored.Error);

// Gateway routing: BYOK HTTP, TokenDance attribution, local-cli without HTTP/key.
var byokHttpProfile = new ModelProfile
{
    Id = "probe-byok",
    Label = "Probe BYOK",
    Kind = "chat",
    Transport = "byok",
    BaseUrl = "https://api.example.com/v1",
    Model = "gpt-4o-mini",
    Enabled = true,
};
string? byokAuthorization = null;
string? byokAppUrl = null;
string? byokUrl = null;
var byokHttpCalled = 0;
using (var byokGateway = new ModelGateway(new ProbeHttpHandler(request =>
{
    byokHttpCalled++;
    byokUrl = request.RequestUri?.ToString();
    byokAuthorization = request.Headers.TryGetValues("Authorization", out var authValues) ? authValues.FirstOrDefault() : null;
    byokAppUrl = request.Headers.TryGetValues("X-App-URL", out var appValues) ? appValues.FirstOrDefault() : null;
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent(tokenDanceReply, Encoding.UTF8, "application/json"),
    });
})))
{
    var byokResult = byokGateway.ChatAsync(byokHttpProfile, "sk-byok-not-real", [ModelChatMessage.User("ping")]).GetAwaiter().GetResult();
    Check("ModelGateway accepts transport byok and sends Bearer without X-App-URL on non-TokenDance hosts",
        byokResult.Success
            && byokHttpCalled == 1
            && byokUrl == "https://api.example.com/v1/chat/completions"
            && byokAuthorization == "Bearer sk-byok-not-real"
            && byokAppUrl is null,
        $"success={byokResult.Success} url={byokUrl} auth={(byokAuthorization is null ? "(missing)" : "Bearer ***")} appUrl={byokAppUrl ?? "(none)"}");
}
string? tokenDanceByokAppUrl = null;
using (var tokenDanceByokGateway = new ModelGateway(new ProbeHttpHandler(request =>
{
    tokenDanceByokAppUrl = request.Headers.TryGetValues("X-App-URL", out var appValues) ? appValues.FirstOrDefault() : null;
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent(tokenDanceReply, Encoding.UTF8, "application/json"),
    });
})))
{
    var tdByokProfile = new ModelProfile
    {
        Id = "probe-byok-td",
        Label = "BYOK TokenDance",
        Kind = "chat",
        Transport = "byok",
        BaseUrl = TokenDanceOAuth.BaseUrl,
        Model = TokenDanceOAuth.DefaultChatModel,
        Enabled = true,
    };
    var tdByokResult = tokenDanceByokGateway.ChatAsync(tdByokProfile, "sk-byok-not-real", [ModelChatMessage.User("ping")]).GetAwaiter().GetResult();
    Check("ModelGateway keeps X-App-URL attribution for TokenDance hosts on byok transport",
        tdByokResult.Success && tokenDanceByokAppUrl == TokenDanceOAuth.AppUrl,
        $"success={tdByokResult.Success} X-App-URL={tokenDanceByokAppUrl}");
}
var byokMissingKeyResult = new ModelGateway().ChatAsync(
    new ModelProfile
    {
        Id = "probe-byok-nokey-" + Guid.NewGuid().ToString("N"),
        Label = "BYOK no key",
        Kind = "chat",
        Transport = "byok",
        BaseUrl = "https://api.example.com/v1",
        Model = "gpt-4o-mini",
        Enabled = true,
    },
    [ModelChatMessage.User("ping")]).GetAwaiter().GetResult();
Check("ModelGateway gives a generic key error for byok (not TokenDance-specific)",
    !byokMissingKeyResult.Success
        && byokMissingKeyResult.Error?.Contains("尚未保存", StringComparison.Ordinal) == true
        && !byokMissingKeyResult.Error.Contains("TokenDance", StringComparison.Ordinal),
    byokMissingKeyResult.Error);
var byokEmbedLocalCli = new ModelGateway(new ProbeHttpHandler(_ => throw new InvalidOperationException("HTTP must not be called for local-cli")))
    .EmbedAsync(
        new ModelProfile { Id = "x", Label = "x", Kind = "embedding", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
        ["a"]).GetAwaiter().GetResult();
Check("ModelGateway EmbedAsync rejects local-cli with a clear message",
    !byokEmbedLocalCli.Success && byokEmbedLocalCli.Error?.Contains("local-cli 仅用于聊天模型", StringComparison.Ordinal) == true,
    byokEmbedLocalCli.Error);

// Model list fetching (OpenAI-compatible GET {baseUrl}/models): pure parse, endpoint policy and HTTP.
var openAiModels = ModelGateway.ParseModelListJson(
    """{"object":"list","data":[{"id":"  gpt-4o  ","object":"model"},{"id":"gpt-4o-mini"},{"id":""},{"id":"   "},{"id":"gpt-4o"},{"id":"bad\u0001id"},{"id":"Model"},{"id":"model"}]}""");
Check("ParseModelListJson trims, skips blanks/control chars, dedupes case-sensitively and keeps provider order",
    openAiModels.SequenceEqual(["gpt-4o", "gpt-4o-mini", "Model", "model"]),
    string.Join("|", openAiModels));

var providerAliasModels = ModelGateway.ParseModelListJson("""{"models":[{"id":"m1"},{"id":"m2"},{"id":"m1"},"m3"]}""");
Check("ParseModelListJson tolerates a models[] array of objects and strings",
    providerAliasModels.SequenceEqual(["m1", "m2", "m3"]), string.Join("|", providerAliasModels));

var topArrayModels = ModelGateway.ParseModelListJson("""[{"id":"x"},"y",{"name":"ignored"},{"id":"x"}]""");
Check("ParseModelListJson tolerates a top-level array of {id} objects and strings",
    topArrayModels.SequenceEqual(["x", "y"]), string.Join("|", topArrayModels));

var emptyArrayModels = ModelGateway.ParseModelListJson("""{"object":"list","data":[]}""");
Check("ParseModelListJson accepts an empty data array as an empty successful list",
    emptyArrayModels.Count == 0, $"count={emptyArrayModels.Count}");

Check("TryParseModelListJson rejects invalid JSON, non-list objects and unusable entries",
    !ModelGateway.TryParseModelListJson("not json", out _, out var badJsonError)
        && badJsonError?.Contains("无法解析的模型列表", StringComparison.Ordinal) == true
        && !ModelGateway.TryParseModelListJson("""{"foo":1}""", out _, out _)
        && !ModelGateway.TryParseModelListJson("""{"data":[{"id":""},123,{"id":"bad\nid"}]}""", out _, out _)
        && !ModelGateway.TryParseModelListJson("""{"data":"nope"}""", out _, out _),
    badJsonError);

var longIdModel = new string('a', 200);
var overLengthModel = new string('b', 201);
var cappedModels = ModelGateway.ParseModelListJson(
    "{\"data\":[" + string.Join(",", Enumerable.Range(0, 510).Select(i => $"{{\"id\":\"m{i}\"}}")) + ",{\"id\":\"" + longIdModel + "\"}]}");
Check("ParseModelListJson keeps ids up to 200 chars and caps the list at 500 entries",
    cappedModels.Count == ModelGateway.MaxModelListEntries
        && cappedModels[0] == "m0"
        && cappedModels[^1] == "m499",
    $"count={cappedModels.Count} first={cappedModels.FirstOrDefault()} last={cappedModels.LastOrDefault()}");
var boundaryLength = ModelGateway.ParseModelListJson($$"""{"data":[{"id":"{{longIdModel}}"},{"id":"{{overLengthModel}}"}]}""");
Check("ParseModelListJson keeps a 200-char id and drops a 201-char id",
    boundaryLength.Count == 1 && boundaryLength[0].Length == 200, $"count={boundaryLength.Count}");

var openAiEndpointOk = ModelGateway.TryBuildModelListEndpoint("https://api.openai.com/v1", out var modelsEndpointOpenAi, out _);
var slashEndpointOk = ModelGateway.TryBuildModelListEndpoint("https://api.openai.com/v1/", out var modelsEndpointSlash, out _);
var localhostEndpointOk = ModelGateway.TryBuildModelListEndpoint("http://localhost:11434/v1", out var modelsEndpointLocalhost, out _);
var loopbackIpEndpointOk = ModelGateway.TryBuildModelListEndpoint("http://127.0.0.1:1234/v1", out _, out _);
Check("TryBuildModelListEndpoint builds {baseUrl}/models with https and loopback http rules",
    openAiEndpointOk
        && modelsEndpointOpenAi.ToString() == "https://api.openai.com/v1/models"
        && slashEndpointOk
        && modelsEndpointSlash.ToString() == "https://api.openai.com/v1/models"
        && localhostEndpointOk
        && modelsEndpointLocalhost.ToString() == "http://localhost:11434/v1/models"
        && loopbackIpEndpointOk,
    $"openai={modelsEndpointOpenAi} slash={modelsEndpointSlash} localhost={modelsEndpointLocalhost}");
var remoteHttpRejected = !ModelGateway.TryBuildModelListEndpoint("http://api.example.com/v1", out _, out var remoteHttpError);
var queryRejected = !ModelGateway.TryBuildModelListEndpoint("https://api.example.com/v1?x=1", out _, out _);
var fragmentRejected = !ModelGateway.TryBuildModelListEndpoint("https://api.example.com/v1#frag", out _, out _);
var blankBaseUrlRejected = !ModelGateway.TryBuildModelListEndpoint("", out _, out _);
Check("TryBuildModelListEndpoint rejects remote http, query, fragment and userinfo base urls",
    remoteHttpRejected
        && remoteHttpError?.Contains("https://", StringComparison.Ordinal) == true
        && queryRejected
        && fragmentRejected
        && blankBaseUrlRejected,
    remoteHttpError);

var modelListByokProfile = new ModelProfile
{
    Id = "probe-list-byok",
    Label = "Probe BYOK list",
    Kind = "chat",
    Transport = "byok",
    BaseUrl = "https://api.example.com/v1",
    Model = string.Empty,
    Enabled = true,
};
string? listMethod = null;
string? listUrl = null;
string? listAuthorization = null;
string? listAccept = null;
string? listAppUrl = null;
var listHasBody = true;
var listCalls = 0;
using (var listGateway = new ModelGateway(new ProbeHttpHandler(request =>
{
    listCalls++;
    listMethod = request.Method.Method;
    listUrl = request.RequestUri?.ToString();
    listAuthorization = request.Headers.TryGetValues("Authorization", out var authValues) ? authValues.FirstOrDefault() : null;
    listAccept = request.Headers.Accept.FirstOrDefault()?.MediaType;
    listAppUrl = request.Headers.TryGetValues("X-App-URL", out var appValues) ? appValues.FirstOrDefault() : null;
    listHasBody = request.Content is not null;
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent("""{"object":"list","data":[{"id":"gpt-4o-mini"},{"id":"deepseek-chat"},{"id":"gpt-4o-mini"}]}""", Encoding.UTF8, "application/json"),
    });
})))
{
    var listedModels = listGateway.ListModelsAsync(modelListByokProfile, "sk-byok-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync sends GET {baseUrl}/models with Bearer, Accept json, no body and no X-App-URL for byok",
        listedModels.Success
            && listCalls == 1
            && listMethod == "GET"
            && listUrl == "https://api.example.com/v1/models"
            && listAuthorization == "Bearer sk-byok-not-real"
            && listAccept == "application/json"
            && listAppUrl is null
            && !listHasBody
            && listedModels.Models.SequenceEqual(["gpt-4o-mini", "deepseek-chat"])
            && listedModels.StatusCode == 200
            && listedModels.Error is null,
        $"success={listedModels.Success} method={listMethod} url={listUrl} accept={listAccept} appUrl={listAppUrl ?? "(none)"} body={listHasBody} models={string.Join("|", listedModels.Models)} error={listedModels.Error}");
}

// Embedding and rerank profiles use the same endpoint; blank model is allowed.
foreach (var kind in new[] { "embedding", "rerank" })
{
    using var kindGateway = new ModelGateway(new ProbeHttpHandler(request =>
        Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
        {
            Content = new StringContent("""{"data":[{"id":"bge-reranker-v2-m3"}]}""", Encoding.UTF8, "application/json"),
        })));
    var kindResult = kindGateway.ListModelsAsync(
        new ModelProfile { Id = "", Label = "k", Kind = kind, Transport = "byok", BaseUrl = "https://api.example.com/v1", Model = "" },
        "sk-byok-not-real").GetAwaiter().GetResult();
    Check($"ModelGateway.ListModelsAsync accepts {kind} profiles with a blank model",
        kindResult.Success && kindResult.Models.SequenceEqual(["bge-reranker-v2-m3"]),
        kindResult.Error);
}

string? tokenDanceListAppUrl = null;
string? tokenDanceListUrl = null;
using (var tokenDanceListGateway = new ModelGateway(new ProbeHttpHandler(request =>
{
    tokenDanceListAppUrl = request.Headers.TryGetValues("X-App-URL", out var appValues) ? appValues.FirstOrDefault() : null;
    tokenDanceListUrl = request.RequestUri?.ToString();
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent("""{"data":[{"id":"deepseek-flash-latest"}]}""", Encoding.UTF8, "application/json"),
    });
})))
{
    var tdListResult = tokenDanceListGateway.ListModelsAsync(
        new ModelProfile { Id = "probe-td-list", Label = "TokenDance", Kind = "chat", Transport = "openai", BaseUrl = TokenDanceOAuth.BaseUrl, Model = "" },
        "sk-td-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync keeps X-App-URL attribution on the TokenDance host",
        tdListResult.Success
            && tdListResult.Models.SequenceEqual(["deepseek-flash-latest"])
            && tokenDanceListUrl == TokenDanceOAuth.BaseUrl + "/models"
            && tokenDanceListAppUrl == TokenDanceOAuth.AppUrl,
        $"success={tdListResult.Success} url={tokenDanceListUrl} X-App-URL={tokenDanceListAppUrl}");
}

using (var unauthorizedListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.Unauthorized)
    {
        Content = new StringContent("""{"error":"stub"}""", Encoding.UTF8, "application/json"),
    }))))
{
    var unauthorizedList = unauthorizedListGateway.ListModelsAsync(modelListByokProfile, "sk-secret-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync maps HTTP 401 to a Chinese failure without echoing the key",
        !unauthorizedList.Success
            && unauthorizedList.StatusCode == 401
            && unauthorizedList.Error?.Contains("密钥无效或未授权", StringComparison.Ordinal) == true
            && unauthorizedList.Error?.Contains("sk-secret-not-real", StringComparison.Ordinal) == false
            && unauthorizedList.Models.Count == 0,
        unauthorizedList.Error);
}

using (var redirectListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
{
    var redirect = new HttpResponseMessage(HttpStatusCode.Found)
    {
        Content = new StringContent("stub", Encoding.UTF8, "text/plain"),
    };
    redirect.Headers.Location = new Uri("https://evil.example.com/models");
    return Task.FromResult(redirect);
})))
{
    var crossOriginList = redirectListGateway.ListModelsAsync(modelListByokProfile, "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync rejects a cross-origin redirect without following it",
        !crossOriginList.Success
            && crossOriginList.StatusCode == 302
            && crossOriginList.Error?.Contains("跨源重定向", StringComparison.Ordinal) == true
            && crossOriginList.Error?.Contains("已拒绝", StringComparison.Ordinal) == true,
        crossOriginList.Error);
}

using (var sameOriginRedirectListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
{
    var redirect = new HttpResponseMessage(HttpStatusCode.MovedPermanently)
    {
        Content = new StringContent("stub", Encoding.UTF8, "text/plain"),
    };
    redirect.Headers.Location = new Uri("/v1/models2", UriKind.Relative);
    return Task.FromResult(redirect);
})))
{
    var sameOriginList = sameOriginRedirectListGateway.ListModelsAsync(modelListByokProfile, "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync rejects a same-origin redirect without following it",
        !sameOriginList.Success
            && sameOriginList.StatusCode == 301
            && sameOriginList.Error?.Contains("未自动跟随", StringComparison.Ordinal) == true,
        sameOriginList.Error);
}

using (var oversizedListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent("{\"data\":[{\"id\":\"" + new string('x', ModelGateway.MaxModelListResponseBytes + 16) + "\"}]}", Encoding.UTF8, "application/json"),
    }))))
{
    var oversizedList = oversizedListGateway.ListModelsAsync(modelListByokProfile, "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync enforces the 1 MiB response cap",
        !oversizedList.Success
            && oversizedList.Error?.Contains(ModelGateway.MaxModelListResponseBytes.ToString(CultureInfo.InvariantCulture), StringComparison.Ordinal) == true
            && oversizedList.Error?.Contains("字节上限", StringComparison.Ordinal) == true
            && oversizedList.Error?.Contains("sk-not-real", StringComparison.Ordinal) == false,
        oversizedList.Error);
}

using (var malformedListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent("not-json", Encoding.UTF8, "application/json"),
    }))))
{
    var malformedList = malformedListGateway.ListModelsAsync(modelListByokProfile, "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync reports unparseable responses in Chinese",
        !malformedList.Success && malformedList.Error?.Contains("无法解析的模型列表", StringComparison.Ordinal) == true,
        malformedList.Error);
}

using (var emptyListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
    {
        Content = new StringContent("""{"object":"list","data":[]}""", Encoding.UTF8, "application/json"),
    }))))
{
    var emptyList = emptyListGateway.ListModelsAsync(modelListByokProfile, "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync succeeds with an empty list when data is empty",
        emptyList.Success && emptyList.Models.Count == 0 && emptyList.Error is null,
        emptyList.Error);
}

using (var timeoutListGateway = new ModelGateway(new DelayedProbeHttpHandler(async (_, cancellationToken) =>
{
    await Task.Delay(TimeSpan.FromSeconds(30), cancellationToken);
    return new HttpResponseMessage(HttpStatusCode.OK);
}))
{
    ModelListTimeout = TimeSpan.FromMilliseconds(50),
})
{
    var timeoutList = timeoutListGateway.ListModelsAsync(modelListByokProfile, "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync times out with Chinese guidance",
        !timeoutList.Success
            && timeoutList.Error?.Contains("模型列表请求超时", StringComparison.Ordinal) == true
            && timeoutList.Error?.Contains("baseUrl", StringComparison.Ordinal) == true,
        timeoutList.Error);
}

var listHttpCalls = 0;
using (var localCliListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
{
    listHttpCalls++;
    return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK));
})))
{
    var localCliList = localCliListGateway.ListModelsAsync(
        new ModelProfile { Id = "probe-list-cli", Label = "CLI", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" }).GetAwaiter().GetResult();
    var localCliExplicitList = localCliListGateway.ListModelsAsync(
        new ModelProfile { Id = "probe-list-cli", Label = "CLI", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "" }, "sk-not-real").GetAwaiter().GetResult();
    var localOnnxList = localCliListGateway.ListModelsAsync(
        new ModelProfile { Id = "probe-list-onnx", Label = "ONNX", Kind = "embedding", Transport = "local-onnx", BaseUrl = "", Model = "multilingual-e5-small-qint8" }).GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync rejects local-cli and local-onnx profiles without HTTP",
        !localCliList.Success && !localCliExplicitList.Success && !localOnnxList.Success
            && localCliList.Error?.Contains("仅 TokenDance 与 BYOK", StringComparison.Ordinal) == true
            && localCliExplicitList.Error?.Contains("仅 TokenDance 与 BYOK", StringComparison.Ordinal) == true
            && localOnnxList.Error?.Contains("仅 TokenDance 与 BYOK", StringComparison.Ordinal) == true
            && listHttpCalls == 0,
        $"httpCalls={listHttpCalls} cli={localCliList.Error} cliKey={localCliExplicitList.Error} onnx={localOnnxList.Error}");
}

using (var invalidKindListGateway = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)))))
{
    var layoutList = invalidKindListGateway.ListModelsAsync(
        new ModelProfile { Id = "probe-list-layout", Label = "Layout", Kind = "layout", Transport = "openai", BaseUrl = TokenDanceOAuth.BaseUrl, Model = "" },
        "sk-not-real").GetAwaiter().GetResult();
    Check("ModelGateway.ListModelsAsync rejects layout kind profiles",
        !layoutList.Success && layoutList.Error?.Contains("只有聊天/嵌入/重排", StringComparison.Ordinal) == true,
        layoutList.Error);
}

var emptyKeyList = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)))).ListModelsAsync(modelListByokProfile, "   ").GetAwaiter().GetResult();
Check("ModelGateway.ListModelsAsync explicit-key overload rejects an empty key with a Chinese prompt",
    !emptyKeyList.Success && emptyKeyList.Error == "请先填写 API Key。", emptyKeyList.Error);

var missingStoredKeyList = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK))))
    .ListModelsAsync(
        new ModelProfile
        {
            Id = "probe-list-nokey-" + Guid.NewGuid().ToString("N"),
            Label = "BYOK no key",
            Kind = "chat",
            Transport = "byok",
            BaseUrl = "https://api.example.com/v1",
            Model = "",
            Enabled = true,
        }).GetAwaiter().GetResult();
Check("ModelGateway.ListModelsAsync without explicit key reports a missing stored key (byok)",
    !missingStoredKeyList.Success && missingStoredKeyList.Error?.Contains("尚未保存", StringComparison.Ordinal) == true,
    missingStoredKeyList.Error);

var missingStoredKeyTokenDance = new ModelGateway(new ProbeHttpHandler(_ =>
    Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK))))
    .ListModelsAsync(
        new ModelProfile
        {
            Id = "probe-list-nokey-td-" + Guid.NewGuid().ToString("N"),
            Label = "TokenDance no key",
            Kind = "chat",
            Transport = "openai",
            BaseUrl = TokenDanceOAuth.BaseUrl,
            Model = "",
            Enabled = true,
        }).GetAwaiter().GetResult();
Check("ModelGateway.ListModelsAsync without explicit key reports a missing stored key (TokenDance)",
    !missingStoredKeyTokenDance.Success && missingStoredKeyTokenDance.Error?.Contains("尚未保存", StringComparison.Ordinal) == true,
    missingStoredKeyTokenDance.Error);

if (OperatingSystem.IsWindows())
{
    // Stored-key path: save a throwaway DPAPI key under an isolated key directory and verify the
    // no-explicit-key overload loads it and sends Bearer.
    var listKeyDir = Path.Combine(AppContext.BaseDirectory, "probe-scratch", "list-keys-" + Guid.NewGuid().ToString("N")[..8]);
    Directory.CreateDirectory(listKeyDir);
    var previousKeyDir = Environment.GetEnvironmentVariable("SCIARK_MODEL_KEY_DIR");
    Environment.SetEnvironmentVariable("SCIARK_MODEL_KEY_DIR", listKeyDir);
    try
    {
        var storedProfile = new ModelProfile
        {
            Id = "probe-list-stored-" + Guid.NewGuid().ToString("N")[..8],
            Label = "Stored key BYOK",
            Kind = "chat",
            Transport = "byok",
            BaseUrl = "https://api.example.com/v1",
            Model = "",
            Enabled = true,
        };
        var savedListKey = ModelKeyVault.SaveKey(storedProfile.Id, storedProfile.BaseUrl, "sk-stored-not-real", out var listKeySaveError);
        string? storedAuthorization = null;
        using var storedKeyGateway = new ModelGateway(new ProbeHttpHandler(request =>
        {
            storedAuthorization = request.Headers.TryGetValues("Authorization", out var authValues) ? authValues.FirstOrDefault() : null;
            return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK)
            {
                Content = new StringContent("""{"data":[{"id":"gpt-4o-mini"}]}""", Encoding.UTF8, "application/json"),
            });
        }));
        var storedList = storedKeyGateway.ListModelsAsync(storedProfile).GetAwaiter().GetResult();
        Check("ModelGateway.ListModelsAsync loads the origin-bound stored DPAPI key when no explicit key is given",
            savedListKey
                && storedList.Success
                && storedList.Models.SequenceEqual(["gpt-4o-mini"])
                && storedAuthorization == "Bearer sk-stored-not-real",
            $"saved={savedListKey} saveErr={listKeySaveError} success={storedList.Success} auth={(storedAuthorization is null ? "(missing)" : "Bearer ***")} error={storedList.Error}");
    }
    finally
    {
        Environment.SetEnvironmentVariable("SCIARK_MODEL_KEY_DIR", previousKeyDir);
        try { if (Directory.Exists(listKeyDir)) Directory.Delete(listKeyDir, recursive: true); } catch (Exception) { }
    }
}

// Process-based offline tests with fake CLI scripts (Node inside .cmd wrappers).
if (OperatingSystem.IsWindows() && FindOnPath("node.exe") is { } nodePath)
{
    var previousClaude = Environment.GetEnvironmentVariable("SCIARK_CLAUDE_CLI_PATH");
    var previousCodex = Environment.GetEnvironmentVariable("SCIARK_CODEX_CLI_PATH");
    var previousTimeout = Environment.GetEnvironmentVariable(LocalCliRunner.TimeoutEnvironmentVariable);
    var previousWorkRoot = Environment.GetEnvironmentVariable(LocalCliRunner.WorkRootEnvironmentVariable);
    var previousFakeLoggedIn = Environment.GetEnvironmentVariable("FAKE_CODEX_LOGGED_IN");
    var previousFakeArgsFile = Environment.GetEnvironmentVariable("FAKE_ARGS_FILE");
    var fakeRoot = Path.Combine(tempDir, "fake-cli");
    Directory.CreateDirectory(fakeRoot);
    var cliWorkRoot = Path.Combine(tempDir, "cli-work");
    Directory.CreateDirectory(cliWorkRoot);
    Environment.SetEnvironmentVariable(LocalCliRunner.WorkRootEnvironmentVariable, cliWorkRoot);
    try
    {
        var argsFile = Path.Combine(fakeRoot, "args.txt");
        var stdinFile = Path.Combine(fakeRoot, "stdin.txt");
        Environment.SetEnvironmentVariable("FAKE_ARGS_FILE", argsFile);
        var fakeClaudeArgsPath = Path.Combine(fakeRoot, "claude-argv.txt");
        var fakeClaudeStdinPath = Path.Combine(fakeRoot, "claude-stdin.txt");
        var fakeCodexArgsPath = Path.Combine(fakeRoot, "codex-argv.txt");
        var fakeCodexStdinPath = Path.Combine(fakeRoot, "codex-stdin.txt");

        var fakeClaude = Path.Combine(fakeRoot, "fake-claude.cmd");
        File.WriteAllText(fakeClaude,
            "@echo off\r\n" + $"\"{nodePath}\" \"%~dp0fake-claude.js\" %*\r\n",
            new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
        File.WriteAllText(Path.Combine(fakeRoot, "fake-claude.js"),
            """
            const fs = require('fs');
            const argv = process.argv.slice(2);
            fs.writeFileSync(process.env.FAKE_CLAUDE_ARGS_FILE, JSON.stringify(argv));
            if (argv.includes('--version')) { console.log('2.1.357 (Claude Code)'); process.exit(0); }
            if (argv.includes('auth')) {
              if (process.env.FAKE_CLAUDE_MODE === 'loggedout') { console.log(JSON.stringify({loggedIn:false})); process.exit(0); }
              console.log(JSON.stringify({loggedIn:true, authMethod:'oauth_token'})); process.exit(0);
            }
            let input = '';
            process.stdin.setEncoding('utf8');
            process.stdin.on('data', chunk => input += chunk);
            process.stdin.on('end', () => {
              fs.writeFileSync(process.env.FAKE_CLAUDE_STDIN_FILE, input);
              if (process.env.FAKE_CLAUDE_MODE === 'error') {
                console.log(JSON.stringify({is_error:true, subtype:'error_during_execution', result:'stub error', usage:{input_tokens:1, output_tokens:0}}));
                process.exit(1);
              }
              if (process.env.FAKE_CLAUDE_MODE === 'sleep') { setTimeout(() => { console.log('{}'); }, 15000); return; }
              console.log(JSON.stringify({is_error:false, subtype:'success', stop_reason:'end_turn', result:'OK',
                usage:{input_tokens:42, output_tokens:5, cache_read_input_tokens:0},
                modelUsage:{'fake-claude-model':{inputTokens:42, outputTokens:5}}}));
            });
            """,
            new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
        var fakeCodex = Path.Combine(fakeRoot, "fake-codex.cmd");
        File.WriteAllText(fakeCodex,
            "@echo off\r\n" + $"\"{nodePath}\" \"%~dp0fake-codex.js\" %*\r\n",
            new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
        File.WriteAllText(Path.Combine(fakeRoot, "fake-codex.js"),
            """
            const fs = require('fs');
            const argv = process.argv.slice(2);
            fs.writeFileSync(process.env.FAKE_CODEX_ARGS_FILE, JSON.stringify(argv));
            if (argv.includes('--version')) { console.log('codex-cli 9.9.9'); process.exit(0); }
            if (argv[0] === 'login') {
              if (process.env.FAKE_CODEX_LOGGED_IN === '0') { console.log('Not logged in'); process.exit(1); }
              console.log('Logged in'); process.exit(0);
            }
            if (argv[0] === 'exec') {
              const outIndex = argv.indexOf('-o');
              const outFile = outIndex >= 0 ? argv[outIndex + 1] : null;
              if (process.env.FAKE_CODEX_LOGGED_IN === '0') { process.stderr.write('Not logged in\n'); process.exit(1); }
              let input = '';
              process.stdin.setEncoding('utf8');
              process.stdin.on('data', chunk => input += chunk);
              process.stdin.on('end', () => {
                fs.writeFileSync(process.env.FAKE_CODEX_STDIN_FILE, input);
                if (outFile) fs.writeFileSync(outFile, 'CODEX_OK');
                console.log(JSON.stringify({type:'thread.started', thread_id:'t'}));
                console.log(JSON.stringify({type:'item.completed', item:{id:'i1', type:'agent_message', text:'CODEX_OK from jsonl'}}));
                console.log(JSON.stringify({type:'turn.completed', usage:{input_tokens:30, output_tokens:4}}));
                process.exit(0);
              });
              return;
            }
            console.log('unknown args'); process.exit(2);
            """,
            new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_ARGS_FILE", fakeClaudeArgsPath);
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_STDIN_FILE", fakeClaudeStdinPath);
        Environment.SetEnvironmentVariable("FAKE_CODEX_ARGS_FILE", fakeCodexArgsPath);
        Environment.SetEnvironmentVariable("FAKE_CODEX_STDIN_FILE", fakeCodexStdinPath);

        Environment.SetEnvironmentVariable("SCIARK_CLAUDE_CLI_PATH", fakeClaude);
        Environment.SetEnvironmentVariable("SCIARK_CODEX_CLI_PATH", fakeCodex);
        Environment.SetEnvironmentVariable("FAKE_CODEX_LOGGED_IN", "1");

        var detectedAll = LocalCliAgents.DetectAll();
        Check("LocalCliAgents.DetectAll probes fake claude and codex (installed, logged in, version, no account details)",
            detectedAll.Count == 2
                && detectedAll[0] is { Agent: "claude", Installed: true, LoggedIn: true, Ready: true, Version: "2.1.357 (Claude Code)" }
                && detectedAll[1] is { Agent: "codex", Installed: true, LoggedIn: true, Ready: true, Version: "codex-cli 9.9.9" }
                && detectedAll.All(status => !status.Detail.Contains("oauth_token", StringComparison.Ordinal) && status.ExecutablePath.Length > 0),
            string.Join(" | ", detectedAll.Select(status => $"{status.Agent}:{status.Installed}/{status.LoggedIn}/{status.Version}/{status.Detail}")));

        Environment.SetEnvironmentVariable("FAKE_CODEX_LOGGED_IN", "0");
        var loggedOutCodex = LocalCliAgents.Detect("codex");
        Check("LocalCliAgents detects installed-but-logged-out codex honestly",
            loggedOutCodex is { Installed: true, LoggedIn: false, Ready: false }
                && loggedOutCodex.Detail.Contains("codex login", StringComparison.Ordinal),
            $"{loggedOutCodex.Installed}/{loggedOutCodex.LoggedIn} {loggedOutCodex.Detail}");
        Environment.SetEnvironmentVariable("FAKE_CODEX_LOGGED_IN", "1");

        var missingClaudePath = Path.Combine(fakeRoot, "does-not-exist-claude.cmd");
        Environment.SetEnvironmentVariable("SCIARK_CLAUDE_CLI_PATH", missingClaudePath);
        var missingClaude = LocalCliAgents.Detect("claude");
        Check("LocalCliAgents reports a missing CLI with honest guidance",
            missingClaude is { Installed: false, LoggedIn: false, Ready: false }
                && missingClaude.Detail.Contains("未找到命令 claude", StringComparison.Ordinal),
            missingClaude.Detail);

        // Missing CLI inside ChatAsync returns a not-found failure without running anything.
        var missingRun = LocalCliRunner.ChatAsync(
            new ModelProfile { Id = "m", Label = "m", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
            [ModelChatMessage.User("hi")]).GetAwaiter().GetResult();
        Check("LocalCliRunner.ChatAsync reports a missing CLI clearly",
            !missingRun.Success && missingRun.Error?.Contains("未找到本机 Agent CLI", StringComparison.Ordinal) == true,
            missingRun.Error);

        Environment.SetEnvironmentVariable("SCIARK_CLAUDE_CLI_PATH", fakeClaude);
        var claudeResult = LocalCliRunner.ChatAsync(
            new ModelProfile { Id = "fake-claude", Label = "Fake Claude", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
            [ModelChatMessage.System("SYS"), ModelChatMessage.User("USER-PROMPT")]).GetAwaiter().GetResult();
        var capturedClaudeArgs = File.Exists(fakeClaudeArgsPath) ? File.ReadAllText(fakeClaudeArgsPath) : string.Empty;
        var capturedClaudeStdin = File.Exists(fakeClaudeStdinPath) ? File.ReadAllText(fakeClaudeStdinPath) : string.Empty;
        Check("LocalCliRunner runs fake claude via cmd wrapper, sends prompt over stdin and parses result",
            claudeResult.Success
                && claudeResult.Content == "OK"
                && claudeResult.Model == "fake-claude-model"
                && claudeResult.Usage is { PromptTokens: 42, CompletionTokens: 5, TotalTokens: 47 }
                && capturedClaudeStdin == "[system]\nSYS\n\n[user]\nUSER-PROMPT"
                && capturedClaudeArgs.Contains("\"--tools\"", StringComparison.Ordinal)
                && capturedClaudeArgs.Contains("\"\"", StringComparison.Ordinal)
                && capturedClaudeArgs.Contains("\"--safe-mode\"", StringComparison.Ordinal)
                && !capturedClaudeArgs.Contains("USER-PROMPT", StringComparison.Ordinal),
            $"success={claudeResult.Success} content={claudeResult.Content} model={claudeResult.Model} tokens={claudeResult.Usage?.TotalTokens} args={capturedClaudeArgs} stdin={capturedClaudeStdin.Replace("\n", "\\n")} error={claudeResult.Error}");

        // The error mode is controlled via an env var read by the fake script; set it around the call.
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_MODE", "error");
        var claudeFailRun = LocalCliRunner.ChatAsync(
            new ModelProfile { Id = "fake-claude", Label = "Fake Claude", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "claude-sonnet-4-5", CliAgent = "claude" },
            [ModelChatMessage.User("hi")]).GetAwaiter().GetResult();
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_MODE", null);
        Check("LocalCliRunner surfaces claude is_error/exit code as a Chinese failure",
            !claudeFailRun.Success
                && claudeFailRun.Model == "claude-sonnet-4-5"
                && claudeFailRun.Error?.Contains("本地 Claude Code", StringComparison.Ordinal) == true
                && !string.IsNullOrEmpty(claudeFailRun.Error),
            claudeFailRun.Error);

        var codexResult = LocalCliRunner.ChatAsync(
            new ModelProfile { Id = "fake-codex", Label = "Fake Codex", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "codex" },
            [ModelChatMessage.User("CODEX-PROMPT")]).GetAwaiter().GetResult();
        var capturedCodexArgs = File.Exists(fakeCodexArgsPath) ? File.ReadAllText(fakeCodexArgsPath) : string.Empty;
        var capturedCodexStdin = File.Exists(fakeCodexStdinPath) ? File.ReadAllText(fakeCodexStdinPath) : string.Empty;
        Check("LocalCliRunner runs fake codex, reads last-message file, JSONL usage and safe args",
            codexResult.Success
                && codexResult.Content == "CODEX_OK"
                && codexResult.Model == "codex"
                && codexResult.Usage is { PromptTokens: 30, CompletionTokens: 4, TotalTokens: 34 }
                && capturedCodexStdin == "[user]\nCODEX-PROMPT"
                && capturedCodexArgs.Contains("\"exec\"", StringComparison.Ordinal)
                && capturedCodexArgs.Contains("\"--sandbox\"", StringComparison.Ordinal)
                && capturedCodexArgs.Contains("\"read-only\"", StringComparison.Ordinal)
                && capturedCodexArgs.Contains("\"--ephemeral\"", StringComparison.Ordinal)
                && capturedCodexArgs.Contains("\"-o\"", StringComparison.Ordinal)
                && capturedCodexArgs.Contains("\"-\"", StringComparison.Ordinal)
                && !capturedCodexArgs.Contains("CODEX-PROMPT", StringComparison.Ordinal),
            $"success={codexResult.Success} content={codexResult.Content} model={codexResult.Model} tokens={codexResult.Usage?.TotalTokens} args={capturedCodexArgs} stdin={capturedCodexStdin.Replace("\n", "\\n")} error={codexResult.Error}");

        Environment.SetEnvironmentVariable("FAKE_CODEX_LOGGED_IN", "0");
        var codexLoggedOutRun = LocalCliRunner.ChatAsync(
            new ModelProfile { Id = "fake-codex", Label = "Fake Codex", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "codex" },
            [ModelChatMessage.User("hi")]).GetAwaiter().GetResult();
        Environment.SetEnvironmentVariable("FAKE_CODEX_LOGGED_IN", "1");
        Check("LocalCliRunner maps a logged-out codex failure to login guidance",
            !codexLoggedOutRun.Success && codexLoggedOutRun.Error?.Contains("codex login", StringComparison.Ordinal) == true,
            codexLoggedOutRun.Error);

        // Timeout path: fake claude sleeps; override timeout is clamped to the 5s minimum.
        Environment.SetEnvironmentVariable("SCIARK_CLI_TIMEOUT_MS", "100");
        var clampedTimeout = LocalCliRunner.ResolveTimeoutMilliseconds();
        Check("LocalCliRunner.ResolveTimeoutMilliseconds clamps env override to 5s..600s",
            clampedTimeout == LocalCliRunner.MinTimeoutMilliseconds
                && LocalCliRunner.ResolveTimeoutMilliseconds(999_999) == LocalCliRunner.MaxTimeoutMilliseconds,
            $"clamped={clampedTimeout}");
        Environment.SetEnvironmentVariable("SCIARK_CLI_TIMEOUT_MS", null);

        Environment.SetEnvironmentVariable("FAKE_CLAUDE_MODE", "sleep");
        var timedOut = LocalCliRunner.ChatAsync(
            new ModelProfile { Id = "fake-claude", Label = "Fake Claude", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
            [ModelChatMessage.User("hi")],
            timeoutMilliseconds: 5_000).GetAwaiter().GetResult();
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_MODE", null);
        Check("LocalCliRunner times out and reports Chinese guidance",
            !timedOut.Success && timedOut.Error?.Contains("本地 CLI 超时", StringComparison.Ordinal) == true,
            timedOut.Error);

        // Gateway routing: local-cli never touches the HTTP handler and needs no stored key.
        var gatewayHttpCalls = 0;
        using var localCliGateway = new ModelGateway(new ProbeHttpHandler(_ =>
        {
            gatewayHttpCalls++;
            return Task.FromResult(new HttpResponseMessage(HttpStatusCode.OK));
        }));
        var routed = localCliGateway.ChatAsync(
            new ModelProfile { Id = "nosuchkey-" + Guid.NewGuid().ToString("N"), Label = "Fake Claude", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
            [ModelChatMessage.User("via gateway")]).GetAwaiter().GetResult();
        Check("ModelGateway routes local-cli profiles to LocalCliRunner without HTTP or key lookup",
            routed.Success && routed.Content == "OK" && gatewayHttpCalls == 0,
            $"success={routed.Success} httpCalls={gatewayHttpCalls} error={routed.Error}");
        var streamedDeltas = new List<string>();
        var streamed = localCliGateway.ChatStreamAsync(
            new ModelProfile { Id = "nosuchkey-" + Guid.NewGuid().ToString("N"), Label = "Fake Claude", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
            [ModelChatMessage.User("via stream")],
            delta => { streamedDeltas.Add(delta); return Task.CompletedTask; }).GetAwaiter().GetResult();
        Check("ModelGateway ChatStreamAsync delivers the local-cli reply as one delta",
            streamed.Success && streamedDeltas.Count == 1 && streamedDeltas[0] == "OK" && gatewayHttpCalls == 0,
            $"success={streamed.Success} deltas={streamedDeltas.Count} httpCalls={gatewayHttpCalls}");
        var localCliExplicitKey = localCliGateway.ChatAsync(
            new ModelProfile { Id = "nosuchkey2", Label = "Fake Claude", Kind = "chat", Transport = "local-cli", BaseUrl = "", Model = "", CliAgent = "claude" },
            "ignored-key",
            [ModelChatMessage.User("explicit key overload")]).GetAwaiter().GetResult();
        Check("ModelGateway local-cli ignores an explicit apiKey overload",
            localCliExplicitKey.Success && gatewayHttpCalls == 0,
            localCliExplicitKey.Error);
    }
    finally
    {
        Environment.SetEnvironmentVariable("SCIARK_CLAUDE_CLI_PATH", previousClaude);
        Environment.SetEnvironmentVariable("SCIARK_CODEX_CLI_PATH", previousCodex);
        Environment.SetEnvironmentVariable("SCIARK_CLI_TIMEOUT_MS", previousTimeout);
        Environment.SetEnvironmentVariable(LocalCliRunner.WorkRootEnvironmentVariable, previousWorkRoot);
        Environment.SetEnvironmentVariable("FAKE_CODEX_LOGGED_IN", previousFakeLoggedIn);
        Environment.SetEnvironmentVariable("FAKE_ARGS_FILE", previousFakeArgsFile);
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_ARGS_FILE", null);
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_STDIN_FILE", null);
        Environment.SetEnvironmentVariable("FAKE_CODEX_ARGS_FILE", null);
        Environment.SetEnvironmentVariable("FAKE_CODEX_STDIN_FILE", null);
        Environment.SetEnvironmentVariable("FAKE_CLAUDE_MODE", null);
        try { if (Directory.Exists(fakeRoot)) Directory.Delete(fakeRoot, recursive: true); } catch (Exception) { }
    }
}
else
{
    Console.WriteLine("  NOTE  fake CLI process checks skipped (Windows + node.exe required).");
}

// Live core profile checks: byok/local-cli save and cliAgent round-trip. Older cores (<=0.29)
// reject the new transports with invalid_params; that is reported as SKIP, not failure.
if (demoMode && status.IsReady)
{
    var liveByokLabel = "Probe BYOK " + Guid.NewGuid().ToString("N")[..8];
    var liveLocalCliLabel = "Probe Local CLI " + Guid.NewGuid().ToString("N")[..8];
    try
    {
        var savedByok = client.SaveModelProfile(new ModelProfile
        {
            Label = liveByokLabel,
            Kind = "chat",
            Transport = "byok",
            BaseUrl = "https://api.example.com/v1",
            Model = "gpt-4o-mini",
            Enabled = true,
        });
        Check("models.profiles.save persists a byok chat profile (core 0.30+)",
            savedByok.Id.Length > 0
                && savedByok.Transport == "byok"
                && savedByok.BaseUrl == "https://api.example.com/v1"
                && savedByok.Model == "gpt-4o-mini"
                && savedByok.CliAgent is null,
            $"id={savedByok.Id} transport={savedByok.Transport} baseUrl={savedByok.BaseUrl} model={savedByok.Model} cliAgent={savedByok.CliAgent}");

        var savedCli = client.SaveModelProfile(new ModelProfile
        {
            Label = liveLocalCliLabel,
            Kind = "chat",
            Transport = "local-cli",
            BaseUrl = string.Empty,
            Model = string.Empty,
            Enabled = true,
            CliAgent = "claude",
        });
        Check("models.profiles.save persists a local-cli chat profile with cliAgent and empty model/baseUrl (core 0.30+)",
            savedCli.Id.Length > 0
                && savedCli.Transport == "local-cli"
                && savedCli.CliAgent == "claude"
                && savedCli.BaseUrl.Length == 0
                && savedCli.Model.Length == 0,
            $"id={savedCli.Id} transport={savedCli.Transport} cliAgent={savedCli.CliAgent} baseUrl='{savedCli.BaseUrl}' model='{savedCli.Model}'");

        var listed = client.GetModelProfiles().Profiles;
        Check("models.profiles.get returns saved byok and local-cli profiles with cliAgent",
            listed.Any(item => item.Id == savedByok.Id && item.Transport == "byok")
                && listed.Any(item => item.Id == savedCli.Id && item.Transport == "local-cli" && item.CliAgent == "claude"),
            $"profiles={listed.Count}");

        var convenience = client.SaveModelProfile(null, liveLocalCliLabel + " codex", "chat", "local-cli", string.Empty, string.Empty, cliAgent: "codex");
        Check("SaveModelProfile convenience overload passes cliAgent",
            convenience.CliAgent == "codex" && convenience.Transport == "local-cli",
            $"id={convenience.Id} cliAgent={convenience.CliAgent}");

        // Invalid combinations are rejected by the core.
        var badLayout = TryCoreError(() => client.SaveModelProfile(new ModelProfile
        {
            Label = liveByokLabel + " bad",
            Kind = "layout",
            Transport = "byok",
            BaseUrl = "https://api.example.com/v1",
            Model = "gpt-4o-mini",
        }));
        var badCliAgent = TryCoreError(() => client.SaveModelProfile(new ModelProfile
        {
            Label = liveByokLabel + " bad2",
            Kind = "chat",
            Transport = "byok",
            BaseUrl = "https://api.example.com/v1",
            Model = "gpt-4o-mini",
            CliAgent = "claude",
        }));
        Check("models.profiles.save rejects layout+byok and cliAgent on non-local-cli",
            badLayout == "invalid_params" && badCliAgent == "invalid_params",
            $"layout={badLayout} cliAgent={badCliAgent}");

        foreach (var id in new[] { savedByok.Id, savedCli.Id, convenience.Id })
        {
            client.DeleteModelProfile(id);
        }
        var afterDelete = client.GetModelProfiles().Profiles;
        Check("byok and local-cli probe profiles delete cleanly",
            afterDelete.All(item => item.Id != savedByok.Id && item.Id != savedCli.Id && item.Id != convenience.Id),
            $"remaining={afterDelete.Count}");
    }
    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
    {
        Console.WriteLine($"  SKIP  BYOK/local-cli profile save checks (older core: {ex.Code}: {ex.Message})");
    }
    catch (NativeCoreException ex) when (ex.Code == "invalid_params" && ex.Message.Contains("transport must be", StringComparison.OrdinalIgnoreCase))
    {
        Console.WriteLine($"  SKIP  BYOK/local-cli profile save checks (core still accepts openai/local-onnx only: {ex.Message})");
    }
    catch (NativeCoreException ex)
    {
        Check("BYOK/local-cli profile save checks are available", false, $"code={ex.Code} message={ex.Message}");
    }
}

// ============================================ Phase 5 audit & publishing prep (core 0.28.0)
if (demoMode && status.IsReady)
{
    // Probe support without creating a project: an older core answers unknown_method before the
    // missing-project lookup, while a 0.28+ core answers not_found.
    NativeCoreException? phase5Unsupported = null;
    try
    {
        client.ListReviewReports("probe-missing-project-phase5");
    }
    catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
    {
        phase5Unsupported = ex;
    }
    catch (NativeCoreException)
    {
        // Audit RPCs exist (not_found for the missing project).
    }
    catch (Exception ex)
    {
        Check("Phase 5 audit RPCs are available", false, $"probe error: {ex.Message}");
    }

    if (phase5Unsupported is not null)
    {
        Console.WriteLine($"  SKIP  Phase 5 audit & publishing RPC checks (core < 0.28.0: {phase5Unsupported.Code})");
    }
    else
    {
        try
        {
            var phase5Project = client.CreateProject(new CreateProjectRequest
            {
                Title = "Phase 5 复核导出与发布准备演示",
                Field = "科研工程",
                Question = "验证 review.report/statcheck.run/integrity.report/figure.*/papers.preflight 契约",
            });

            const string statsParagraph =
                "各 10 名与 15 名参与者，共 30 名；错误算式 2 + 3 = 6；p = 1.2；百分比 13% 与 N=20。";
            const string secondParagraph =
                "对照组 8 名与干预组 12 名，共 20 名；均值 3.0，标准差 0.5，样本量 20 的结果可供复核；相对变化 25%（N=40）。";
            var phase5Draft = client.ApplyDocument(new DocumentApplyRequest
            {
                ProjectId = phase5Project.Id,
                Title = "Phase 5 复核演示文稿",
                BaseRevision = 0,
                Kind = "manual",
                Label = "Phase 5 新建文稿",
                Sections =
                [
                    new DocumentSectionInput { Key = "results", Title = "结果", Content = statsParagraph + "\n\n" + secondParagraph },
                ],
            });
            Check("Phase 5 fixture creates a structured draft via document.apply",
                phase5Draft.Id.Length > 0 && phase5Draft.Revision >= 1
                    && phase5Draft.Sections.Count == 1
                    && phase5Draft.Sections[0].Content.Contains("2 + 3 = 6", StringComparison.Ordinal),
                $"draft={phase5Draft.Id} revision={phase5Draft.Revision}");

            // ---- review.run additive ruleVersion / inputHash (core 0.28.0)
            var phase5Review = client.Invoke<JsonElement>("review.run", new Dictionary<string, object?>
            {
                ["projectId"] = phase5Project.Id,
                ["draftId"] = phase5Draft.Id,
            });
            var reviewRuleVersion = phase5Review.TryGetProperty("ruleVersion", out var rv) ? rv.GetString() ?? "" : "";
            var reviewInputHash = phase5Review.TryGetProperty("inputHash", out var ih) ? ih.GetString() ?? "" : "";
            Check("review.run reports additive ruleVersion and inputHash",
                reviewRuleVersion.Length > 0 && reviewInputHash.Length == 64 && reviewInputHash.All(Uri.IsHexDigit),
                $"ruleVersion={reviewRuleVersion} inputHashLen={reviewInputHash.Length}");

            // ---- review.report json / html / markdown
            var jsonReport = client.CreateReviewReport(phase5Project.Id, phase5Draft.Id, "json", "Phase 5 JSON 报告", save: true);
            Check("review.report json with save=true stores a report and returns canonical JSON content",
                jsonReport.Report.Id.Length > 0
                    && jsonReport.Report.ProjectId == phase5Project.Id
                    && jsonReport.Report.DraftId == phase5Draft.Id
                    && jsonReport.Report.Format == "json"
                    && jsonReport.Report.Label == "Phase 5 JSON 报告"
                    && jsonReport.Report.ContentHash.Length > 0
                    && jsonReport.Report.RuleVersion.Length > 0
                    && jsonReport.Report.InputHash.Length > 0
                    && jsonReport.Report.CreatedAt.Length > 0
                    && jsonReport.Report.Findings >= 0
                    && jsonReport.Content.Length > 0,
                $"id={jsonReport.Report.Id} format={jsonReport.Report.Format} label={jsonReport.Report.Label} hash={jsonReport.Report.ContentHash}");

            var reportPayload = JsonDocument.Parse(jsonReport.Content).RootElement;
            var reportSchema = reportPayload.TryGetProperty("schema", out var rs) ? rs.GetString() ?? "" : "";
            Check("review.report json content parses as a JSON report object with schema and boundary",
                reportPayload.ValueKind == JsonValueKind.Object
                    && reportSchema.StartsWith("sciark-report@", StringComparison.Ordinal)
                    && reportPayload.TryGetProperty("findings", out var findingsEl) && findingsEl.ValueKind == JsonValueKind.Array
                    && reportPayload.TryGetProperty("summary", out var reportSummaryEl) && reportSummaryEl.ValueKind == JsonValueKind.Object,
                $"schema={reportSchema} contentLen={jsonReport.Content.Length}");

            var htmlReport = client.CreateReviewReport(phase5Project.Id, phase5Draft.Id, "html", save: true);
            var htmlLower = htmlReport.Content.ToLowerInvariant();
            Check("review.report html returns a self-contained escaped document with boundary",
                htmlReport.Report.Id.Length > 0 && htmlReport.Report.Format == "html"
                    && htmlLower.Contains("<!doctype html", StringComparison.Ordinal)
                    && htmlLower.Contains("<html", StringComparison.Ordinal)
                    && htmlLower.Contains("charset", StringComparison.Ordinal)
                    && !htmlReport.Content.Contains("<script", StringComparison.OrdinalIgnoreCase)
                    && htmlReport.Content.Contains("同行评审", StringComparison.Ordinal)
                    && htmlReport.Content.Contains("出版保证", StringComparison.Ordinal),
                $"id={htmlReport.Report.Id} len={htmlReport.Content.Length} doctype={htmlLower.Contains("<!doctype html", StringComparison.Ordinal)} script={htmlLower.Contains("<script", StringComparison.Ordinal)}");

            var markdownReport = client.CreateReviewReport(phase5Project.Id, phase5Draft.Id, "markdown", save: false);
            Check("review.report markdown with save=false renders markdown and leaves id empty",
                markdownReport.Report.Id.Length == 0
                    && markdownReport.Report.Format == "markdown"
                    && markdownReport.Content.StartsWith("#", StringComparison.Ordinal)
                    && markdownReport.Content.Contains("SciArk", StringComparison.Ordinal),
                $"id='{markdownReport.Report.Id}' format={markdownReport.Report.Format} len={markdownReport.Content.Length}");

            var badFormatCode = LanErrorCode(() => client.CreateReviewReport(phase5Project.Id, phase5Draft.Id, "pdf", save: false));
            Check("review.report rejects an unsupported format with invalid_params",
                badFormatCode == "invalid_params", $"format=pdf code={badFormatCode}");

            // ---- review.reports / review.reportGet / review.reportDelete
            var phase5Reports = client.ListReviewReports(phase5Project.Id, 20);
            Check("review.reports lists the saved reports newest first",
                phase5Reports.Any(meta => meta.Id == jsonReport.Report.Id && meta.Format == "json")
                    && phase5Reports.Any(meta => meta.Id == htmlReport.Report.Id && meta.Format == "html")
                    && phase5Reports.All(meta => meta.Id != markdownReport.Report.Id)
                    && phase5Reports.All(meta => meta.ProjectId == phase5Project.Id && meta.Findings >= 0),
                $"reports={phase5Reports.Count} ids={string.Join(",", phase5Reports.Select(meta => meta.Id))}");

            var savedSnapshot = client.GetReviewReport(phase5Project.Id, jsonReport.Report.Id);
            Check("review.reportGet returns meta fields plus a JSON payload object",
                savedSnapshot.Id == jsonReport.Report.Id
                    && savedSnapshot.Format == "json"
                    && savedSnapshot.ContentHash == jsonReport.Report.ContentHash
                    && savedSnapshot.Payload.ValueKind == JsonValueKind.Object
                    && savedSnapshot.Payload.TryGetProperty("schema", out var snapshotSchema)
                    && snapshotSchema.GetString() == reportSchema,
                $"id={savedSnapshot.Id} payloadKind={savedSnapshot.Payload.ValueKind}");

            Check("review.reportGet / review.reportDelete reject unknown ids with not_found",
                LanErrorCode(() => client.GetReviewReport(phase5Project.Id, jsonReport.Report.Id + "-missing")) == "not_found"
                    && LanErrorCode(() => client.DeleteReviewReport(phase5Project.Id, jsonReport.Report.Id + "-missing")) == "not_found",
                "expected not_found for unknown report ids");

            var deletedHtml = client.DeleteReviewReport(phase5Project.Id, htmlReport.Report.Id);
            var deletedJson = client.DeleteReviewReport(phase5Project.Id, jsonReport.Report.Id);
            var afterDeleteReports = client.ListReviewReports(phase5Project.Id, 20);
            Check("review.reportDelete removes saved reports and list reflects it",
                deletedHtml && deletedJson
                    && afterDeleteReports.All(meta => meta.Id != htmlReport.Report.Id && meta.Id != jsonReport.Report.Id),
                $"deletedHtml={deletedHtml} deletedJson={deletedJson} remaining={afterDeleteReports.Count}");

            // ---- statcheck.run
            var statcheck = client.RunStatcheck(phase5Project.Id, phase5Draft.Id);
            var allowedStatKinds = new HashSet<string>(["grim", "grimmer", "p_value", "arithmetic", "percentage", "group_sum", "sample_size"]);
            var allowedStatStatuses = new HashSet<string>(["compatible", "incompatible", "cannot_verify"]);
            var incompatibleItems = statcheck.Items.Where(item => item.Status == "incompatible").ToList();
            Check("statcheck.run returns schema, ruleVersion, items and consistent summary",
                statcheck.Schema == "sciark-statcheck@1"
                    && statcheck.ProjectId == phase5Project.Id
                    && statcheck.DraftId == phase5Draft.Id
                    && statcheck.GeneratedAt.Length > 0
                    && statcheck.RuleVersion == "sciark-statcheck@1"
                    && statcheck.Items.Count > 0
                    && statcheck.Items.All(item => item.Id.Length > 0 && allowedStatKinds.Contains(item.Kind) && allowedStatStatuses.Contains(item.Status) && item.Claim.Length > 0)
                    && statcheck.Items.All(item => item.Anchor is { SectionKey: "results", SectionTitle: "结果" } && item.Anchor.ParagraphIndex >= 0)
                    && statcheck.Summary.Total == statcheck.Items.Count
                    && statcheck.Summary.Compatible == statcheck.Items.Count(item => item.Status == "compatible")
                    && statcheck.Summary.Incompatible == statcheck.Items.Count(item => item.Status == "incompatible")
                    && statcheck.Summary.CannotVerify == statcheck.Items.Count(item => item.Status == "cannot_verify"),
                $"items={statcheck.Items.Count} kinds={string.Join(",", statcheck.Items.Select(i => i.Kind).Distinct())} statuses={string.Join(",", statcheck.Items.Select(i => i.Status).Distinct())} summary={statcheck.Summary.Total}/{statcheck.Summary.Compatible}/{statcheck.Summary.Incompatible}/{statcheck.Summary.CannotVerify}");

            Check("statcheck.run flags the probe fixture clues (group sum / arithmetic / p value / GRIM)",
                incompatibleItems.Count >= 1
                    && statcheck.Items.Any(item => item.Kind == "arithmetic")
                    && statcheck.Items.Any(item => item.Kind == "p_value")
                    && statcheck.Items.Any(item => item.Kind is "group_sum" or "sample_size" or "grim" or "percentage"),
                $"incompatible={incompatibleItems.Count} kinds={string.Join(",", statcheck.Items.Select(i => i.Kind).Distinct())}");

            var scopedStatcheck = client.RunStatcheck(phase5Project.Id, phase5Draft.Id, "results", 0);
            Check("statcheck.run honours sectionKey/blockIndex filters",
                scopedStatcheck.Items.Count >= 1
                    && scopedStatcheck.Items.All(item => item.Anchor.SectionKey == "results" && item.Anchor.ParagraphIndex == 0)
                    && scopedStatcheck.Items.Count <= statcheck.Items.Count
                    && scopedStatcheck.Summary.Total == scopedStatcheck.Items.Count,
                $"scoped={scopedStatcheck.Items.Count} all={statcheck.Items.Count}");

            var missingSectionStat = LanErrorCode(() => client.RunStatcheck(phase5Project.Id, phase5Draft.Id, "no-such-section"));
            Check("statcheck.run either rejects an unknown section with not_found/invalid_params or returns an empty run",
                missingSectionStat is "not_found" or "invalid_params"
                    || (missingSectionStat is null
                        && client.RunStatcheck(phase5Project.Id, phase5Draft.Id, "no-such-section").Items.Count == 0),
                $"code={missingSectionStat}");

            // ---- integrity.report
            var integrity = client.GetIntegrityReport(phase5Project.Id, phase5Draft.Id);
            var allowedSections = new HashSet<string>(["evidence", "claims", "evidence_status", "suggestions", "review", "sources", "pdf"]);
            var allowedLevels = new HashSet<string>(["warning", "verified_finding"]);
            var integrityItems = integrity.Sections.SelectMany(section => section.Items).ToList();
            Check("integrity.report returns schema, status, section ids, items and summary",
                integrity.Schema == "sciark-integrity@1"
                    && integrity.ProjectId == phase5Project.Id
                    && integrity.DraftId == phase5Draft.Id
                    && integrity.GeneratedAt.Length > 0
                    && integrity.RuleVersion.Length > 0
                    && integrity.Status is "warning" or "verified"
                    && integrity.Sections.Count > 0
                    && integrity.Sections.All(section => allowedSections.Contains(section.Id) && section.Title.Length > 0)
                    && integrityItems.All(item => item.Kind.Length > 0 && item.Level is "warning" or "verified_finding" && item.Title.Length > 0)
                    && integrity.Sections.All(section =>
                        section.Counts.Warnings == section.Items.Count(item => item.Level == "warning")
                        && section.Counts.VerifiedFindings == section.Items.Count(item => item.Level == "verified_finding"))
                    && integrity.Summary.Warnings == integrityItems.Count(item => item.Level == "warning")
                    && integrity.Summary.VerifiedFindings == integrityItems.Count(item => item.Level == "verified_finding")
                    && integrity.Summary.High >= 0 && integrity.Summary.Clarify >= 0 && integrity.Summary.Note >= 0,
                $"status={integrity.Status} sections={string.Join(",", integrity.Sections.Select(s => s.Id))} items={integrityItems.Count} summary={integrity.Summary.Warnings}/{integrity.Summary.VerifiedFindings}");

            Check("integrity.report status matches warning count and review findings appear as verified findings",
                (integrity.Status == "warning") == (integrity.Summary.Warnings > 0 || integrity.Summary.VerifiedFindings > 0)
                    && (integrity.Summary.Warnings == 0 || integrity.Summary.Warnings == integrityItems.Count(item => item.Level == "warning")),
                $"status={integrity.Status} warnings={integrity.Summary.Warnings} verified={integrity.Summary.VerifiedFindings}");

            Check("integrity.report rejects a missing project with not_found",
                LanErrorCode(() => client.GetIntegrityReport("probe-missing-project-phase5")) == "not_found",
                "expected not_found");

            // ---- figure.colorCheck
            var colorCheck = client.CheckFigureColors(["#000000", "#cccccc"], "#ffffff");
            var blackEntry = colorCheck.Colors.FirstOrDefault(entry => string.Equals(entry.Color, "#000000", StringComparison.OrdinalIgnoreCase));
            var grayEntry = colorCheck.Colors.FirstOrDefault(entry => string.Equals(entry.Color, "#cccccc", StringComparison.OrdinalIgnoreCase));
            Check("figure.colorCheck computes known contrast ratios for black/gray on white",
                colorCheck.Schema == "sciark-colors@1"
                    && string.Equals(colorCheck.Background, "#ffffff", StringComparison.OrdinalIgnoreCase)
                    && colorCheck.Colors.Count == 2
                    && blackEntry is { Level: "AA" } && Math.Abs(blackEntry.Ratio - 21.0) < 0.05
                    && grayEntry is { Level: "fail" } && grayEntry.Ratio < 2.0
                    && colorCheck.Pairwise.Count == 1
                    && colorCheck.Pairwise[0] is { Distinguishable: true } pair
                    && Math.Abs(pair.Ratio - 13.0) < 1.0
                    && colorCheck.CvdBoundary.Length > 0
                    && colorCheck.Summary is { Total: 2, Aa: 1, AaLarge: 0, Fail: 1 }
                    && colorCheck.Summary.SimilarPairs == colorCheck.Pairwise.Count(p => !p.Distinguishable),
                $"colors={colorCheck.Colors.Count} black={blackEntry?.Ratio}/{blackEntry?.Level} gray={grayEntry?.Ratio}/{grayEntry?.Level} pairwise={colorCheck.Pairwise.Count} boundaryLen={colorCheck.CvdBoundary.Length}");

            var defaultBgCheck = client.CheckFigureColors(["#1f6f5c", "#d97706"], null);
            Check("figure.colorCheck omits a blank background and reports similar pairs",
                defaultBgCheck.Schema == "sciark-colors@1"
                    && defaultBgCheck.Background.Length > 0
                    && defaultBgCheck.Colors.Count == 2
                    && defaultBgCheck.Pairwise.Count == 1
                    && defaultBgCheck.Pairwise[0].Note.Length >= 0
                    && defaultBgCheck.Summary.Total == 2,
                $"background={defaultBgCheck.Background} pairwise={defaultBgCheck.Pairwise.Count} similar={defaultBgCheck.Summary.SimilarPairs}");

            var badHexCode = LanErrorCode(() => client.CheckFigureColors(["#zzzzzz"], "#ffffff"));
            var emptyColorsCode = LanErrorCode(() => client.CheckFigureColors([], "#ffffff"));
            Check("figure.colorCheck rejects invalid hex and empty color lists with invalid_params",
                badHexCode == "invalid_params" && (emptyColorsCode == "invalid_params" || emptyColorsCode is null),
                $"badHex={badHexCode} empty={emptyColorsCode}");

            // ---- figure.save / list / get / upsert / delete
            var savedFigure = client.SaveFigure(new FigureSaveRequest
            {
                ProjectId = phase5Project.Id,
                DraftId = phase5Draft.Id,
                FigureKey = "fig1",
                Title = "去除率对比",
                Kind = "chart",
                SourceData = "results.csv 第 4 行",
                Colors = ["#000000", "#cccccc"],
                Notes = "Phase 5 图表溯源",
            });
            Check("figure.save creates a figure record with provenance and contrast",
                savedFigure.Id.Length > 0
                    && savedFigure.ProjectId == phase5Project.Id
                    && savedFigure.DraftId == phase5Draft.Id
                    && savedFigure.FigureKey == "fig1"
                    && savedFigure.Title == "去除率对比"
                    && savedFigure.Kind == "chart"
                    && savedFigure.SourceData == "results.csv 第 4 行"
                    && savedFigure.Colors.SequenceEqual(["#000000", "#cccccc"])
                    && savedFigure.Contrast.Background.Length > 0
                    && savedFigure.Contrast.Colors.Count == 2
                    && savedFigure.Contrast.Summary.Total == 2
                    && savedFigure.CreatedAt.Length > 0 && savedFigure.UpdatedAt.Length > 0,
                $"id={savedFigure.Id} key={savedFigure.FigureKey} contrast={savedFigure.Contrast.Summary.Total}/{savedFigure.Contrast.Summary.Aa}/{savedFigure.Contrast.Summary.Fail}");

            var upsertedFigure = client.SaveFigure(new FigureSaveRequest
            {
                ProjectId = phase5Project.Id,
                DraftId = phase5Draft.Id,
                FigureKey = "fig1",
                Title = "去除率对比（更新）",
                Kind = "figure",
                Notes = "更新备注",
            });
            Check("figure.save upserts by figureKey keeping the same id",
                upsertedFigure.Id == savedFigure.Id
                    && upsertedFigure.Title == "去除率对比（更新）"
                    && upsertedFigure.Kind == "figure"
                    && upsertedFigure.Notes == "更新备注",
                $"id={upsertedFigure.Id} title={upsertedFigure.Title} kind={upsertedFigure.Kind}");

            var tableFigure = client.SaveFigure(new FigureSaveRequest
            {
                ProjectId = phase5Project.Id,
                DraftId = phase5Draft.Id,
                FigureKey = "table1",
                Title = "样本量表",
                Kind = "table",
            });

            var figureList = client.ListFigures(phase5Project.Id, phase5Draft.Id);
            Check("figure.list returns schema, scope and saved figures",
                figureList.Schema == "sciark-figures@1"
                    && figureList.ProjectId == phase5Project.Id
                    && figureList.DraftId == phase5Draft.Id
                    && figureList.Figures.Count == 2
                    && figureList.Figures.Any(f => f.Id == savedFigure.Id && f.FigureKey == "fig1")
                    && figureList.Figures.Any(f => f.Id == tableFigure.Id && f.FigureKey == "table1" && f.Kind == "table"),
                $"schema={figureList.Schema} figures={figureList.Figures.Count} keys={string.Join(",", figureList.Figures.Select(f => f.FigureKey))}");

            var fetchedFigure = client.GetFigure(phase5Project.Id, savedFigure.Id);
            Check("figure.get reads one figure record",
                fetchedFigure.Id == savedFigure.Id && fetchedFigure.FigureKey == "fig1" && fetchedFigure.ProjectId == phase5Project.Id,
                $"id={fetchedFigure.Id} key={fetchedFigure.FigureKey}");

            var deletedFigure = client.DeleteFigure(phase5Project.Id, tableFigure.Id);
            var deletedSecondFigure = client.DeleteFigure(phase5Project.Id, savedFigure.Id);
            var afterDeleteFigures = client.ListFigures(phase5Project.Id, phase5Draft.Id);
            Check("figure.delete removes figures and list reflects it",
                deletedFigure && deletedSecondFigure
                    && afterDeleteFigures.Figures.All(f => f.Id != tableFigure.Id && f.Id != savedFigure.Id),
                $"deleted={deletedFigure}/{deletedSecondFigure} remaining={afterDeleteFigures.Figures.Count}");

            Check("figure.get / figure.delete reject unknown ids with not_found",
                LanErrorCode(() => client.GetFigure(phase5Project.Id, savedFigure.Id + "-missing")) == "not_found"
                    && LanErrorCode(() => client.DeleteFigure(phase5Project.Id, savedFigure.Id + "-missing")) == "not_found",
                "expected not_found for unknown figure ids");

            // ---- papers.preflight (local minimal PDF, no network)
            var phase5PdfDir = Path.Combine(tempDir, "phase5-pdf-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(phase5PdfDir);
            var phase5PdfPath = Path.Combine(phase5PdfDir, "phase5-probe.pdf");
            try
            {
                File.WriteAllBytes(phase5PdfPath, BuildMinimalPdf("SciArk Phase 5 preflight probe"));
                var importedPdf = client.ImportPdf(
                    phase5Project.Id,
                    phase5PdfPath,
                    title: "Phase 5 Preflight Paper",
                    authors: ["SciArk Probe"],
                    year: 2026,
                    doi: "10.5555/probe-phase5");
                var preflight = client.PreflightPdf(phase5Project.Id, importedPdf.PaperId);
                var allowedCheckStatuses = new HashSet<string>(["pass", "warn", "fail"]);
                Check("papers.preflight returns schema, file facts, pages, sha256, status, checks and boundary",
                    preflight.Schema == "sciark-pdf-preflight@1"
                        && preflight.ProjectId == phase5Project.Id
                        && preflight.PaperId == importedPdf.PaperId
                        && preflight.FileName.Length > 0
                        && preflight.Bytes > 0
                        && preflight.Pages == 1
                        && preflight.Sha256.Length == 64
                        && preflight.Status is "ok" or "warning" or "failed"
                        && preflight.Checks.Count > 0
                        && preflight.Checks.All(check => check.Id.Length > 0 && check.Label.Length > 0 && allowedCheckStatuses.Contains(check.Status))
                        && preflight.Metadata is not null
                        && preflight.Boundary.Length > 0,
                    $"schema={preflight.Schema} status={preflight.Status} bytes={preflight.Bytes} pages={preflight.Pages} checks={preflight.Checks.Count} sha={preflight.Sha256.Length}");
                Check("papers.preflight status agrees with check rows",
                    preflight.Status == "failed"
                        ? preflight.Checks.Any(check => check.Status == "fail")
                        : preflight.Status == "warning"
                            ? preflight.Checks.All(check => check.Status != "fail")
                            : preflight.Checks.All(check => check.Status == "pass"),
                    $"status={preflight.Status} statuses={string.Join(",", preflight.Checks.Select(check => check.Status))}");

                // Each paper's preflight is scoped to the selected paper only.
                var missingPreflightCode = LanErrorCode(() => client.PreflightPdf(phase5Project.Id, importedPdf.PaperId + "-missing"));
                var missingProjectPreflightCode = LanErrorCode(() => client.PreflightPdf("probe-missing-project-phase5", importedPdf.PaperId));
                Check("papers.preflight rejects missing papers and projects with not_found",
                    missingPreflightCode == "not_found" && missingProjectPreflightCode == "not_found",
                    $"paper={missingPreflightCode} project={missingProjectPreflightCode}");
            }
            finally
            {
                try { if (Directory.Exists(phase5PdfDir)) Directory.Delete(phase5PdfDir, recursive: true); } catch { }
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            Console.WriteLine($"  SKIP  Phase 5 audit & publishing RPC checks (core < 0.28.0: {ex.Code})");
        }
        catch (NativeCoreException ex)
        {
            Check("Phase 5 audit RPCs are available", false, $"code={ex.Code} message={ex.Message}");
        }
        catch (InvalidOperationException ex)
        {
            Check("Phase 5 audit probe fixture setup", false, ex.Message);
        }
    }
}

// Meridian 2.0 navigation taxonomy, command palette, concept slides & Phase 7.1 context estimate:
Console.WriteLine("Meridian 2.0 navigation, palette, concept slides & context estimate");

Check("WorkspaceNavigationRules exposes all six stations with non-empty sub-tabs",
    WorkspaceNavigationRules.Stations.Count == 6
        && WorkspaceNavigationRules.Stations.All(station =>
            WorkspaceNavigationRules.SubTabsFor(station).Count >= 2
                && WorkspaceNavigationRules.IsValidSubTab(station, WorkspaceNavigationRules.DefaultSubTabFor(station))
                && WorkspaceNavigationRules.IsValidSubTab(station, WorkspaceNavigationRules.AllSubTabId)
                && !WorkspaceNavigationRules.IsValidSubTab(station, "nonexistent")));

Check("CommandPaletteRules returns full catalog when query is empty and filters accurately",
    CommandPaletteRules.Filter(null, 50).Count == CommandPaletteRules.Catalog.Count
        && CommandPaletteRules.Filter("复核").Any(item => item.Target == "review")
        && CommandPaletteRules.Filter("BYOK").Any(item => item.Target == "models")
        && CommandPaletteRules.Filter("概念").Any(item => item.Target == "tour")
        && CommandPaletteRules.Filter("zzznonexistentquery").Count == 0);

Check("OnboardingRules.ConceptSlides has 4 complete interactive walkthrough slides",
    OnboardingRules.ConceptSlides.Count == 4
        && OnboardingRules.ConceptSlides.Select(s => s.Id).Distinct(StringComparer.Ordinal).Count() == 4
        && OnboardingRules.ConceptSlides.All(s =>
            s.Number.Length == 2
                && s.Title.Length > 0
                && s.Summary.Length > 0
                && s.Highlights.Count >= 3
                && s.ActionLabel.Length > 0)
        && OnboardingRules.Steps.All(step =>
            step.ConceptTitle.Length > 0
                && step.ConceptSummary.Length > 0
                && step.CoachTip.Length > 0));

var ctxOk = ContextEstimateRules.Estimate(systemPromptChars: 200, evidenceChars: 400, queryText: "microplastics", outputBudget: 1024, contextWindow: 8192);
var ctxNear = ContextEstimateRules.Estimate(evidenceChars: 1400, outputBudget: 200, contextWindow: 1000);
var ctxOver = ContextEstimateRules.Estimate(evidenceChars: 2000, outputBudget: 200, contextWindow: 1000);
var ctxCjk = ContextEstimateRules.Estimate(queryText: "微塑料沉降通量与降雨的关系", outputBudget: 0, contextWindow: 8192);
var ctxAscii = ContextEstimateRules.Estimate(queryText: "microplastics", outputBudget: 0, contextWindow: 8192);
Check("ContextEstimateRules computes deterministic buckets, statuses and CJK weighting",
    ctxOk is { Schema: "sciark-context@1", IsEstimate: true, Status: "ok" }
        && ctxNear.Status == "near_limit"
        && ctxOver.Status == "over_limit"
        && ctxCjk.EstimatedTokens > ctxAscii.EstimatedTokens
        && ContextEstimateRules.FormatChipLabel(ctxOk).Contains("tok", StringComparison.Ordinal));

Check("AdversarialReviewRules enforces model independence and forbids local-cli reviewer",
    !AdversarialReviewRules.AreIndependent("byok", "https://api.example.com/v1", "m1", "byok", "https://api.example.com/v1", "m1")
        && AdversarialReviewRules.AreIndependent("byok", "https://api.example.com/v1", "m1", "byok", "https://api.example.com/v1", "m2")
        && !AdversarialReviewRules.AreIndependent("openai", "https://api.tokendance.ai/v1", "m1", "local-cli", "", "claude"));

Check("Phase10Rules validates screening stages, decisions and deliverable kinds",
    Phase10Rules.IsValidStage("title_abstract")
        && Phase10Rules.IsValidStage("fulltext")
        && !Phase10Rules.IsValidStage("other")
        && Phase10Rules.IsValidDecision("include")
        && !Phase10Rules.IsValidDecision("delete")
        && Phase10Rules.IsValidDeliverableKind("submission-pack")
        && !Phase10Rules.IsValidDeliverableKind("unknown"));

Check("Phase11Rules validates SRS ratings",
    Phase11Rules.IsValidRating("again")
        && Phase11Rules.IsValidRating("good")
        && Phase11Rules.IsValidRating("4")
        && !Phase11Rules.IsValidRating("unknown"));

Check("Phase13Rules validates session modes and redaction cap",
    Phase13Rules.IsValidSessionMode("answer")
        && Phase13Rules.IsValidSessionMode("explain")
        && !Phase13Rules.IsValidSessionMode("other")
        && Phase13Rules.MaxRedactionTerms == 200);

Check("Phase14Rules validates citation styles, export formats and letter kinds",
    Phase14Rules.IsValidCitationStyle("gb-t-7714")
        && Phase14Rules.IsValidCitationStyle("ieee")
        && !Phase14Rules.IsValidCitationStyle("unknown")
        && Phase14Rules.IsValidExportFormat("docx")
        && !Phase14Rules.IsValidExportFormat("exe")
        && Phase14Rules.IsValidLetterKind("cover")
        && !Phase14Rules.IsValidLetterKind("other"));

Check("Phase15Rules validates local read-only share scopes",
    Phase15Rules.IsValidShareScope("evidence")
        && Phase15Rules.IsValidShareScope("review")
        && !Phase15Rules.IsValidShareScope("credentials"));

Check("Phase16Rules confirms all four Meridian V2 UI hub slots are registered",
    Phase16Rules.HasCompleteV2HubSlots()
        && CommandPaletteRules.Filter("prisma").Any(item => item.SubTab == "screening")
        && CommandPaletteRules.Filter("备份").Any(item => item.SubTab == "deliverables"));

Check("Phase17Rules validates PDF parser IDs and normalized bbox coordinates",
    Phase17Rules.IsValidParserId("docling-local")
        && Phase17Rules.IsValidParserId("mineru-local")
        && !Phase17Rules.IsValidParserId("unknown")
        && Phase17Rules.IsValidNormalizedBbox(0.1, 0.2, 0.9, 0.8)
        && !Phase17Rules.IsValidNormalizedBbox(0.2, 0.2, 1.2, 0.8));

Check("Phase18Rules validates verifiable extraction cell statuses",
    Phase18Rules.IsValidCellStatus("extracted")
        && Phase18Rules.IsValidCellStatus("not_reported")
        && !Phase18Rules.IsValidCellStatus("invented"));

Check("Phase19Rules validates CSL 1.0 style identifiers including GB/T 7714-2015",
    Phase19Rules.IsValidCslStyle("gb-t-7714-2015-numeric")
        && Phase19Rules.IsValidCslStyle("nature")
        && !Phase19Rules.IsValidCslStyle("invalid"));

Check("Phase20Rules validates E2EE sync conflict resolution choices",
    Phase20Rules.IsValidConflictChoice("keep_both")
        && Phase20Rules.IsValidConflictChoice("keep_local")
        && !Phase20Rules.IsValidConflictChoice("overwrite"));

Check("Phase21Rules validates compliance templates and loopback MCP endpoints",
    Phase21Rules.IsValidComplianceTemplate("nature")
        && Phase21Rules.IsValidComplianceTemplate("nsfc")
        && !Phase21Rules.IsValidComplianceTemplate("unknown")
        && Phase21Rules.IsAllowedMcpEndpoint("stdio://sciark-mcp")
        && Phase21Rules.IsAllowedMcpEndpoint("http://127.0.0.1:8787/mcp")
        && !Phase21Rules.IsAllowedMcpEndpoint("https://evil.example/mcp"));

Console.WriteLine();
Console.WriteLine($"{checks - failures}/{checks} checks passed.");

if (failures > 0)
{
    return 1;
}

if (!status.IsReady)
{
    Console.WriteLine("Native core not deployed; local wrapper checks passed. Run copy-core.ps1 or set SCIARK_CORE_DLL.");
    return 2;
}

return 0;

/// <summary>Synchronous progress sink for the update downloader probe checks.</summary>
internal sealed class SyncProgress<T>(Action<T> handler) : IProgress<T>
{
    public void Report(T value) => handler(value);
}

/// <summary>Fake transport for the M4.1 AI client checks; no socket is opened.</summary>
internal sealed class ProbeHttpHandler(Func<HttpRequestMessage, Task<HttpResponseMessage>> handler) : HttpMessageHandler
{
    protected override Task<HttpResponseMessage> SendAsync(
        HttpRequestMessage request,
        CancellationToken cancellationToken) => handler(request);
}

/// <summary>Fake transport whose handler receives the caller's cancellation token (for timeout checks).</summary>
internal sealed class DelayedProbeHttpHandler(
    Func<HttpRequestMessage, CancellationToken, Task<HttpResponseMessage>> handler) : HttpMessageHandler
{
    protected override Task<HttpResponseMessage> SendAsync(
        HttpRequestMessage request,
        CancellationToken cancellationToken) => handler(request, cancellationToken);
}

/// <summary>In-memory job store for the compute-runner checks; mirrors the core's log bookkeeping.</summary>
internal sealed class ProbeJobGateway : IComputeJobGateway
{
    private readonly object _gate = new();
    private readonly List<ComputeJob> _jobs = [];
    private int _sequence;

    /// <summary>Highest number of simultaneously running jobs observed for one project.</summary>
    public int MaxConcurrentRunning { get; private set; }

    public ComputeJob CreateJob(string projectId, CreateJobRequest request)
    {
        lock (_gate)
        {
            var now = JobTimes.NowIso();
            var job = new ComputeJob
            {
                Id = $"job-{Interlocked.Increment(ref _sequence)}",
                ProjectId = projectId,
                Kind = request.Kind,
                Title = request.Title,
                ScriptPath = request.ScriptPath,
                Args = [.. request.Args],
                TimeoutSeconds = request.TimeoutSeconds,
                ArtifactsDir = request.ArtifactsDir,
                Status = JobStatuses.Queued,
                CreatedAt = now,
                UpdatedAt = now,
            };
            _jobs.Add(job);
            return job.Clone();
        }
    }

    public IReadOnlyList<ComputeJob> ListJobs(string projectId, int limit = JobLimits.DefaultListLimit)
    {
        lock (_gate)
        {
            return _jobs.Where(job => job.ProjectId == projectId)
                .Reverse()
                .Take(limit)
                .Select(job => job.Clone())
                .ToList();
        }
    }

    public ComputeJob GetJob(string projectId, string jobId)
    {
        lock (_gate)
        {
            return Find(projectId, jobId).Clone();
        }
    }

    public ComputeJob UpdateJob(string projectId, string jobId, JobPatch patch)
    {
        lock (_gate)
        {
            var job = Find(projectId, jobId);
            if (patch.Status is not null)
            {
                job.Status = patch.Status;
                if (patch.Status == JobStatuses.Running)
                {
                    var running = _jobs.Count(item => item.ProjectId == projectId && item.Status == JobStatuses.Running);
                    MaxConcurrentRunning = Math.Max(MaxConcurrentRunning, running);
                }
            }

            if (patch.ExitCode is { } exitCode)
            {
                job.ExitCode = exitCode;
            }

            if (patch.Message is not null)
            {
                job.Message = patch.Message;
            }

            if (patch.StartedAt is not null)
            {
                job.StartedAt = patch.StartedAt;
            }

            if (patch.FinishedAt is not null)
            {
                job.FinishedAt = patch.FinishedAt;
            }

            if (patch.Artifacts is not null)
            {
                job.Artifacts = [.. patch.Artifacts];
            }

            if (!string.IsNullOrEmpty(patch.LogChunk))
            {
                job.LogBytes += Encoding.UTF8.GetByteCount(patch.LogChunk);
                job.LogTail += patch.LogChunk;
                if (job.LogTail.Length > JobLimits.MaxLogTailChars)
                {
                    job.LogTail = JobLimits.LogTruncationMarker
                        + job.LogTail[^JobLimits.MaxLogTailChars..];
                }
            }

            job.UpdatedAt = JobTimes.NowIso();
            return job.Clone();
        }
    }

    public int ClearJobs(string projectId, IReadOnlyList<string>? jobIds = null)
    {
        lock (_gate)
        {
            return jobIds is null
                ? _jobs.RemoveAll(job => job.ProjectId == projectId && job.IsTerminal)
                : _jobs.RemoveAll(job => job.ProjectId == projectId && jobIds.Contains(job.Id, StringComparer.Ordinal));
        }
    }

    public int ReconcileInterruptedJobs(string projectId)
    {
        lock (_gate)
        {
            var count = 0;
            foreach (var job in _jobs.Where(job => job.ProjectId == projectId && job.IsActive))
            {
                job.Status = JobStatuses.Interrupted;
                job.Message = JobLimits.InterruptedMessage;
                job.FinishedAt = JobTimes.NowIso();
                job.UpdatedAt = job.FinishedAt;
                count++;
            }

            return count;
        }
    }

    private ComputeJob Find(string projectId, string jobId) =>
        _jobs.FirstOrDefault(job => job.ProjectId == projectId && job.Id == jobId)
        ?? throw new InvalidOperationException($"probe job {jobId} is missing");
}

