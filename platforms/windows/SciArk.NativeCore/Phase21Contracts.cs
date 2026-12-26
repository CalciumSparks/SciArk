namespace SciArk.NativeCore;

/// <summary>
/// Phase 21 (1.0.0 GA) contracts: publisher AI disclosure templates,
/// compliance passport, approved local MCP clients, and perf benchmark.
/// </summary>
public static class Phase21Rules
{
    public static readonly IReadOnlyList<string> ComplianceTemplateIds =
    [
        "nature",
        "elsevier",
        "ieee",
        "acm",
        "nsfc",
        "cn-thesis",
    ];

    public static bool IsValidComplianceTemplate(string? templateId) =>
        !string.IsNullOrWhiteSpace(templateId)
        && ComplianceTemplateIds.Contains(templateId.Trim(), StringComparer.OrdinalIgnoreCase);

    public static bool IsAllowedMcpEndpoint(string? endpoint)
    {
        if (string.IsNullOrWhiteSpace(endpoint))
        {
            return false;
        }
        var trimmed = endpoint.Trim();
        return trimmed.StartsWith("http://127.0.0.1", StringComparison.OrdinalIgnoreCase)
               || trimmed.StartsWith("http://localhost", StringComparison.OrdinalIgnoreCase)
               || trimmed.StartsWith("stdio://", StringComparison.OrdinalIgnoreCase);
    }
}
