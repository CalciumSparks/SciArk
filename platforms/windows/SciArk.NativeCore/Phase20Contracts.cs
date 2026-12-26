namespace SciArk.NativeCore;

// Phase 20 (0.44.0): E2EE sync delta ledger & live data grounding bindings.

public static class Phase20Rules
{
    public static bool IsValidConflictChoice(string choice) =>
        choice.Trim().ToLowerInvariant() is "keep_local" or "accept_remote" or "keep_both";
}
