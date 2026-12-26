namespace SciArk.NativeCore;

// Phase 19 (0.43.0): CSL 1.0 styles, Zotero/NoteExpress migration, Typst, DOCX & Obsidian.

public static class Phase19Rules
{
    public static bool IsValidCslStyle(string styleId) =>
        styleId.Trim().ToLowerInvariant() is
            "gb-t-7714-2015-numeric" or "gb-t-7714-2015-author-date"
            or "apa-7th" or "ieee" or "nature" or "mla-9th";
}
