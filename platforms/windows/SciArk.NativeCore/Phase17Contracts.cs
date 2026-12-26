namespace SciArk.NativeCore;

// Phase 17 (0.41.0): pluggable PDF parser adapters, bbox anchors, and loopback Web Clipper.

public static class Phase17Rules
{
    public static bool IsValidParserId(string id) =>
        id.Trim().ToLowerInvariant() is
            "lopdf-builtin" or "docling-local" or "mineru-local" or "paddleocr-local";

    public static bool IsValidNormalizedBbox(double x0, double y0, double x1, double y1) =>
        x0 is >= 0 and <= 1 && y0 is >= 0 and <= 1
        && x1 is >= 0 and <= 1 && y1 is >= 0 and <= 1
        && x1 >= x0 && y1 >= y0;
}
