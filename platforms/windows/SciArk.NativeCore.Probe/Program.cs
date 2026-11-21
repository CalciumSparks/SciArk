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

Console.WriteLine("SciArk NativeCore probe");
Console.WriteLine("=======================");
Console.WriteLine();

// ---------------------------------------------------------------------------------------------
// 1. Library discovery + graceful degradation
// ---------------------------------------------------------------------------------------------
var explicitPath = Environment.GetEnvironmentVariable("SCIARK_CORE_DLL");
var client = new NativeCoreClient(explicitPath);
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

    var bootstrap = client.Bootstrap();
    Check("app.bootstrap returns projects array", bootstrap.Projects is not null);
    Check("app.bootstrap returns settings", bootstrap.Settings is not null);
    Check("app.bootstrap returns a dataDir", !string.IsNullOrWhiteSpace(bootstrap.DataDir), bootstrap.DataDir);

    var bootstrapProjects = bootstrap.Projects ?? [];
    var projects = client.ListProjects();
    Check("projects.list matches bootstrap count", projects.Count == bootstrapProjects.Count,
        $"{projects.Count} vs {bootstrapProjects.Count}");

    var settings = client.GetSettings();
    Check("settings.get returns a theme", !string.IsNullOrWhiteSpace(settings.Theme), settings.Theme);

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
