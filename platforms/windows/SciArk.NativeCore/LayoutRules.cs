namespace SciArk.NativeCore;

/// <summary>
/// Window-width breakpoints for the research desk rail and dense panels. Widths are logical
/// pixels (DIPs), so the same values work at 100%-200% display scaling.
/// </summary>
public static class LayoutRules
{
    public const double WideMinWidth = 1100;
    public const double StandardMinWidth = 860;
    public const double WideRailWidth = 232;
    public const double StandardRailWidth = 184;
    public const double NarrowRailWidth = 72;
    public const double CopilotWidth = 340;

    /// <summary>Rail width for a given window/content width: &gt;=1100 → 232, 860..1099 → 184, &lt;860 → 72.</summary>
    public static double RailWidth(double width)
    {
        if (double.IsNaN(width) || double.IsInfinity(width)) return WideRailWidth;
        if (width >= WideMinWidth) return WideRailWidth;
        if (width >= StandardMinWidth) return StandardRailWidth;
        return NarrowRailWidth;
    }

    /// <summary>True below the standard breakpoint: nav labels are hidden, icons stay visible.</summary>
    public static bool IsNarrow(double width) => !(width >= StandardMinWidth);

    /// <summary>Nav labels (and the brand text) are shown at standard and wide widths only.</summary>
    public static bool ShowRailLabels(double width) => width >= StandardMinWidth;

    /// <summary>At narrow widths the copilot panel takes a smaller column instead of squeezing the document.</summary>
    public static double CopilotWidthFor(double width)
    {
        if (double.IsNaN(width) || double.IsInfinity(width)) return CopilotWidth;
        return width < StandardMinWidth ? 320 : CopilotWidth;
    }
}
