//! Adaptive default window sizing based on monitor resolution, work area, and DPI scale.
//!
//! Pure cross-platform geometry helpers so both `main` and `campus-browser` open at a
//! comfortable proportion on 4K (`3840x2160` -> `2592x1536`), 2.8K HiDPI, 2K, 1080p,
//! laptop (`1366x768`), and ultrawide monitors without overflowing the taskbar.

/// Sizing ratios and bounds for an adaptive desktop window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSizingSpec {
    pub width_ratio: f64,
    pub height_ratio: f64,
    pub min_logical_width: f64,
    pub min_logical_height: f64,
    pub max_aspect_ratio: f64,
    pub work_margin_x_logical: f64,
    pub work_margin_y_logical: f64,
    fallback_logical_width: f64,
    fallback_logical_height: f64,
}

impl WindowSizingSpec {
    /// Primary SciArk workspace window (`3840x2160` -> `2592x1536`).
    pub const fn main_window() -> Self {
        Self {
            width_ratio: 0.675,
            height_ratio: 0.711,
            min_logical_width: 1024.0,
            min_logical_height: 680.0,
            max_aspect_ratio: 1.85,
            work_margin_x_logical: 24.0,
            work_margin_y_logical: 24.0,
            fallback_logical_width: 1360.0,
            fallback_logical_height: 860.0,
        }
    }

    /// Isolated campus browser window (`3840x2160` -> `2227x1339`).
    pub const fn campus_browser() -> Self {
        Self {
            width_ratio: 0.58,
            height_ratio: 0.62,
            min_logical_width: 720.0,
            min_logical_height: 500.0,
            max_aspect_ratio: 1.85,
            work_margin_x_logical: 32.0,
            work_margin_y_logical: 56.0,
            fallback_logical_width: 1160.0,
            fallback_logical_height: 780.0,
        }
    }
}

/// Normalize a monitor scale factor, falling back to `1.0` for invalid values.
pub fn normalize_scale_factor(scale_factor: f64) -> f64 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

/// Compute an adaptive inner window size in **physical pixels**.
pub fn compute_adaptive_window_size(
    monitor_w: u32,
    monitor_h: u32,
    work_w: u32,
    work_h: u32,
    scale_factor: f64,
    spec: WindowSizingSpec,
) -> (u32, u32) {
    let scale = normalize_scale_factor(scale_factor);
    if monitor_w == 0 || monitor_h == 0 {
        return (
            (spec.fallback_logical_width * scale).round().max(1.0) as u32,
            (spec.fallback_logical_height * scale).round().max(1.0) as u32,
        );
    }

    let raw_h = (monitor_h as f64 * spec.height_ratio).round();
    let raw_w = (monitor_w as f64 * spec.width_ratio).round();

    let mut target_w = raw_w.min((raw_h * spec.max_aspect_ratio).round());
    let mut target_h = raw_h;

    target_w = target_w.max((spec.min_logical_width * scale).round());
    target_h = target_h.max((spec.min_logical_height * scale).round());

    let eff_work_w = if work_w > 0 { work_w } else { monitor_w } as f64;
    let eff_work_h = if work_h > 0 { work_h } else { monitor_h } as f64;

    let max_w = (eff_work_w - (spec.work_margin_x_logical * scale).round())
        .max((640.0 * scale).min(eff_work_w));
    let max_h = (eff_work_h - (spec.work_margin_y_logical * scale).round())
        .max((480.0 * scale).min(eff_work_h));

    (
        target_w.min(max_w).round().max(1.0) as u32,
        target_h.min(max_h).round().max(1.0) as u32,
    )
}

/// Compute an adaptive inner window size in **logical pixels** (for `WebviewWindowBuilder::inner_size`).
pub fn compute_adaptive_logical_size(
    monitor_w: u32,
    monitor_h: u32,
    work_w: u32,
    work_h: u32,
    scale_factor: f64,
    spec: WindowSizingSpec,
) -> (f64, f64) {
    let scale = normalize_scale_factor(scale_factor);
    let (pw, ph) = compute_adaptive_window_size(monitor_w, monitor_h, work_w, work_h, scale, spec);
    (pw as f64 / scale, ph as f64 / scale)
}

/// Compute a top-left position centered inside the given monitor work area,
/// clamped so the window never starts above or left of the work area origin.
pub fn compute_centered_position(
    work_x: i32,
    work_y: i32,
    work_w: u32,
    work_h: u32,
    win_w: u32,
    win_h: u32,
) -> (i32, i32) {
    let dx = ((work_w as i64 - win_w as i64).max(0) / 2) as i32;
    let dy = ((work_h as i64 - win_h as i64).max(0) / 2) as i32;
    (work_x.saturating_add(dx), work_y.saturating_add(dy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_window_on_4k_targets_2592x1536_across_scales() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let work_h = 2160 - (48.0 * scale) as u32;
            let (w, h) = compute_adaptive_window_size(
                3840,
                2160,
                3840,
                work_h,
                scale,
                WindowSizingSpec::main_window(),
            );
            assert_eq!((w, h), (2592, 1536), "unexpected size for scale {scale}");
        }
    }

    #[test]
    fn main_window_on_2880x1800_hidpi_respects_logical_min_and_work_area() {
        let (w, h) = compute_adaptive_window_size(
            2880,
            1800,
            2880,
            1704,
            2.0,
            WindowSizingSpec::main_window(),
        );
        assert_eq!((w, h), (2048, 1360));
        assert!(w <= 2880 - 48);
        assert!(h <= 1704 - 96);
    }

    #[test]
    fn main_window_on_1440p_and_1080p_at_100_percent() {
        assert_eq!(
            compute_adaptive_window_size(
                2560,
                1440,
                2560,
                1392,
                1.0,
                WindowSizingSpec::main_window()
            ),
            (1728, 1024)
        );
        assert_eq!(
            compute_adaptive_window_size(
                1920,
                1080,
                1920,
                1032,
                1.0,
                WindowSizingSpec::main_window()
            ),
            (1296, 768)
        );
    }

    #[test]
    fn main_window_on_1080p_150_percent_clamps_inside_work_area() {
        let (w, h) = compute_adaptive_window_size(
            1920,
            1080,
            1920,
            1008,
            1.5,
            WindowSizingSpec::main_window(),
        );
        assert!(w <= 1920 - 36, "width {w} exceeded work area");
        assert!(h <= 1008 - 36, "height {h} exceeded work area minus margin");
    }

    #[test]
    fn main_window_on_1366x768_fits_comfortably() {
        let (w, h) = compute_adaptive_window_size(
            1366,
            768,
            1366,
            728,
            1.0,
            WindowSizingSpec::main_window(),
        );
        assert!(w <= 1342);
        assert!(h <= 680);
    }

    #[test]
    fn ultrawide_caps_aspect_ratio() {
        let (w, h) = compute_adaptive_window_size(
            5120,
            1440,
            5120,
            1392,
            1.0,
            WindowSizingSpec::main_window(),
        );
        assert_eq!(h, 1024);
        assert_eq!(w, 1894);
    }

    #[test]
    fn campus_browser_on_4k_is_proportioned() {
        let (w, h) = compute_adaptive_window_size(
            3840,
            2160,
            3840,
            2112,
            1.5,
            WindowSizingSpec::campus_browser(),
        );
        assert_eq!((w, h), (2227, 1339));
    }

    #[test]
    fn invalid_inputs_use_safe_fallback() {
        let (w, h) =
            compute_adaptive_window_size(0, 0, 0, 0, f64::NAN, WindowSizingSpec::main_window());
        assert_eq!((w, h), (1360, 860));
        let (lw, lh) =
            compute_adaptive_logical_size(0, 0, 0, 0, 2.0, WindowSizingSpec::campus_browser());
        assert_eq!((lw, lh), (1160.0, 780.0));
    }

    #[test]
    fn centered_position_handles_primary_and_negative_secondary_monitor() {
        assert_eq!(
            compute_centered_position(0, 0, 3840, 2112, 2592, 1536),
            (624, 288)
        );
        assert_eq!(
            compute_centered_position(-1920, 0, 1920, 1032, 1296, 768),
            (-1608, 132)
        );
        // Window larger than work area clamps to work origin.
        assert_eq!(
            compute_centered_position(100, 40, 800, 600, 1024, 700),
            (100, 40)
        );
    }
}
