namespace SciArk.NativeCore;

// Phase 18 (0.42.0): verifiable extraction tables, citation graph & local rerank fallback.

public static class Phase18Rules
{
    public static bool IsValidCellStatus(string status) =>
        status.Trim().ToLowerInvariant() is "extracted" or "not_reported" or "ambiguous";
}
