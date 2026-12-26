namespace SciArk.NativeCore;

// Phase 16 (0.40.0): offline synthetic sandbox demo project & V2 hub slot constants.

public static class Phase16Rules
{
    public static IReadOnlyList<string> NewV2SubTabIds { get; } =
        ["plan", "screening", "publish", "deliverables"];

    public static bool HasCompleteV2HubSlots() =>
        WorkspaceNavigationRules.IsValidSubTab("desk", "plan")
        && WorkspaceNavigationRules.IsValidSubTab("discover", "screening")
        && WorkspaceNavigationRules.IsValidSubTab("write", "publish")
        && WorkspaceNavigationRules.IsValidSubTab("review", "deliverables");
}
