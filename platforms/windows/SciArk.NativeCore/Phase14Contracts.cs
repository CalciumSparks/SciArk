namespace SciArk.NativeCore;

// Phase 14 (0.38.0) contracts: multi-style references, batch apply, export formats, letters.

public static class Phase14Rules
{
    public static bool IsValidCitationStyle(string style) =>
        style.Trim().ToLowerInvariant() is
            "numeric-brackets" or "author-date-apa" or "gb-t-7714" or "ieee" or "mla-9";

    public static bool IsValidExportFormat(string format) =>
        format.Trim().ToLowerInvariant() is "markdown" or "html" or "latex" or "docx";

    public static bool IsValidLetterKind(string kind) =>
        kind.Trim().ToLowerInvariant() is "cover" or "rebuttal";
}
