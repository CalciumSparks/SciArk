namespace SciArk.NativeCore;

// Phase 15 (0.39.0) contracts: privacy scan/audit, db health/backup/restore, local shares.

public static class Phase15Rules
{
    public static bool IsValidShareScope(string scope) =>
        scope.Trim().ToLowerInvariant() is "draft" or "evidence" or "notes" or "review";
}
