//! Persistent window bounds memory and screen-aware sizing helpers.
//!
//! Stores user window geometry (`width`, `height`, `x`, `y`, `is_maximized`) in
//! the OS application data directory (`familion-app.vercel.app/familion/data/window_state.json`) using atomic
//! temp-file writes, and validates restored coordinates against currently
//! connected displays so windows never launch off-screen.

use gpui_kit::{App, Bounds, Pixels, WindowBounds, point, px, size};
use serde::{Deserialize, Serialize};

pub const MIN_WINDOW_WIDTH: f32 = 480.0;
pub const MIN_WINDOW_HEIGHT: f32 = 600.0;
pub const MAX_INITIAL_WIDTH: f32 = 1440.0;
pub const MAX_INITIAL_HEIGHT: f32 = 900.0;
pub const SIDEBAR_COLLAPSE_BREAKPOINT: f32 = 1024.0;
pub const WINDOW_STATE_SAVE_DEBOUNCE_MS: u64 = 300;

const INITIAL_WIDTH_RATIO: f32 = 0.82;
const INITIAL_HEIGHT_RATIO: f32 = 0.85;
const COMPACT_MARGIN_X: f32 = 48.0;
const COMPACT_MARGIN_Y: f32 = 64.0;
const DEFAULT_FALLBACK_WIDTH: f32 = 1280.0;
const DEFAULT_FALLBACK_HEIGHT: f32 = 800.0;
const MIN_REACHABLE_OVERLAP_X: f32 = 120.0;
const MIN_REACHABLE_OVERLAP_Y: f32 = 40.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedWindowState {
    pub width: f32,
    pub height: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub is_maximized: bool,
}

impl Default for SavedWindowState {
    fn default() -> Self {
        compute_initial_state(DisplayRect::new(
            0.0,
            0.0,
            DEFAULT_FALLBACK_WIDTH,
            DEFAULT_FALLBACK_HEIGHT,
        ))
    }
}

impl SavedWindowState {
    /// Updates live window geometry from GPUI `Window::bounds()`.
    ///
    /// Always records `is_maximized`, while only updating `width`, `height`, `x`,
    /// and `y` when windowed (`!is_maximized && !is_fullscreen`) so maximizing
    /// never overwrites the user's custom windowed size.
    pub fn update_from_bounds(
        &mut self,
        bounds: Bounds<Pixels>,
        is_maximized: bool,
        is_fullscreen: bool,
    ) -> bool {
        let mut changed = self.is_maximized != is_maximized;
        self.is_maximized = is_maximized;

        if !is_maximized && !is_fullscreen {
            let next_w = f32::from(bounds.size.width).round();
            let next_h = f32::from(bounds.size.height).round();
            let next_x = f32::from(bounds.origin.x).round();
            let next_y = f32::from(bounds.origin.y).round();

            if next_w.is_finite()
                && next_h.is_finite()
                && next_x.is_finite()
                && next_y.is_finite()
                && next_w >= MIN_WINDOW_WIDTH
                && next_h >= MIN_WINDOW_HEIGHT
                && (self.width != next_w
                    || self.height != next_h
                    || self.x != Some(next_x)
                    || self.y != Some(next_y))
            {
                self.width = next_w;
                self.height = next_h;
                self.x = Some(next_x);
                self.y = Some(next_y);
                changed = true;
            }
        }

        changed
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DisplayRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn from_gpui_bounds(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
        }
    }

    #[inline]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    #[inline]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn intersection_dims(self, x: f32, y: f32, width: f32, height: f32) -> (f32, f32) {
        let overlap_w = (self.right().min(x + width) - self.x.max(x)).max(0.0);
        let overlap_h = (self.bottom().min(y + height) - self.y.max(y)).max(0.0);
        (overlap_w, overlap_h)
    }
}

/// Computes first-launch window dimensions from the primary display's bounds:
/// 82% width x 85% height capped at `1440 x 900`, clamped within
/// `(display.width - 48.0) x (display.height - 64.0)` for compact laptops.
pub fn compute_initial_state(primary: DisplayRect) -> SavedWindowState {
    let disp_w = if primary.width.is_finite() && primary.width > 0.0 {
        primary.width
    } else {
        DEFAULT_FALLBACK_WIDTH
    };
    let disp_h = if primary.height.is_finite() && primary.height > 0.0 {
        primary.height
    } else {
        DEFAULT_FALLBACK_HEIGHT
    };

    let max_usable_w = (disp_w - COMPACT_MARGIN_X).max(MIN_WINDOW_WIDTH.min(disp_w));
    let max_usable_h = (disp_h - COMPACT_MARGIN_Y).max(MIN_WINDOW_HEIGHT.min(disp_h));

    let raw_w = (disp_w * INITIAL_WIDTH_RATIO).min(MAX_INITIAL_WIDTH);
    let raw_h = (disp_h * INITIAL_HEIGHT_RATIO).min(MAX_INITIAL_HEIGHT);

    let min_w = MIN_WINDOW_WIDTH.min(max_usable_w);
    let min_h = MIN_WINDOW_HEIGHT.min(max_usable_h);

    let width = raw_w.clamp(min_w, max_usable_w).round();
    let height = raw_h.clamp(min_h, max_usable_h).round();

    SavedWindowState {
        width,
        height,
        x: None,
        y: None,
        is_maximized: false,
    }
}

/// Validates and clamps a persisted `SavedWindowState` against currently
/// connected displays, re-centering safely on `primary` if bounds are invalid
/// or a previously used monitor was disconnected.
pub fn resolve_saved_state(
    saved: Option<SavedWindowState>,
    primary: DisplayRect,
    displays: &[DisplayRect],
) -> SavedWindowState {
    let Some(s) = saved else {
        return compute_initial_state(primary);
    };

    if !s.width.is_finite() || !s.height.is_finite() || s.width <= 0.0 || s.height <= 0.0 {
        let mut fallback = compute_initial_state(primary);
        fallback.is_maximized = s.is_maximized;
        return fallback;
    }

    let candidates = if displays.is_empty() {
        std::slice::from_ref(&primary)
    } else {
        displays
    };

    if let (Some(x), Some(y)) = (s.x, s.y)
        && x.is_finite()
        && y.is_finite()
        && let Some(target) = find_reachable_display(x, y, s.width, s.height, candidates)
    {
        let (width, height) = clamp_dims_to_display(s.width, s.height, target);
        let max_x = (target.right() - width).max(target.x);
        let max_y = (target.bottom() - height).max(target.y);
        let clamped_x = x.clamp(target.x, max_x).round();
        let clamped_y = y.clamp(target.y, max_y).round();

        return SavedWindowState {
            width,
            height,
            x: Some(clamped_x),
            y: Some(clamped_y),
            is_maximized: s.is_maximized,
        };
    }

    let (width, height) = clamp_dims_to_display(s.width, s.height, primary);
    SavedWindowState {
        width,
        height,
        x: None,
        y: None,
        is_maximized: s.is_maximized,
    }
}

fn clamp_dims_to_display(width: f32, height: f32, display: DisplayRect) -> (f32, f32) {
    let disp_w = if display.width.is_finite() && display.width > 0.0 {
        display.width
    } else {
        DEFAULT_FALLBACK_WIDTH
    };
    let disp_h = if display.height.is_finite() && display.height > 0.0 {
        display.height
    } else {
        DEFAULT_FALLBACK_HEIGHT
    };

    let min_w = MIN_WINDOW_WIDTH.min(disp_w);
    let min_h = MIN_WINDOW_HEIGHT.min(disp_h);

    (
        width.clamp(min_w, disp_w).round(),
        height.clamp(min_h, disp_h).round(),
    )
}

fn find_reachable_display(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    displays: &[DisplayRect],
) -> Option<DisplayRect> {
    let min_overlap_x = MIN_REACHABLE_OVERLAP_X.min(width * 0.5);
    let mut best: Option<(f32, DisplayRect)> = None;

    for &display in displays {
        let (overlap_w, overlap_h) = display.intersection_dims(x, y, width, height);
        let titlebar_visible =
            y >= display.y - 16.0 && y <= display.bottom() - MIN_REACHABLE_OVERLAP_Y;
        if overlap_w >= min_overlap_x && overlap_h >= MIN_REACHABLE_OVERLAP_Y && titlebar_visible {
            let area = overlap_w * overlap_h;
            if best.is_none_or(|(best_area, _)| area > best_area) {
                best = Some((area, display));
            }
        }
    }

    best.map(|(_, d)| d)
}

/// Returns `true` when the desktop sidebar should auto-expand (`>= 1024px`).
#[inline]
pub fn should_auto_expand_sidebar(viewport_width: f32) -> bool {
    viewport_width >= SIDEBAR_COLLAPSE_BREAKPOINT
}

/// Resolves the initial `SavedWindowState` and GPUI `WindowBounds` from connected displays.
pub fn resolve_startup_window(cx: &App) -> (SavedWindowState, WindowBounds) {
    let displays: Vec<DisplayRect> = cx
        .displays()
        .into_iter()
        .map(|d| DisplayRect::from_gpui_bounds(d.bounds()))
        .collect();
    let primary_display = cx.primary_display();
    let primary_id = primary_display.as_ref().map(|d| d.id());
    let primary_rect = primary_display
        .as_ref()
        .map(|d| DisplayRect::from_gpui_bounds(d.bounds()))
        .or_else(|| displays.first().copied())
        .unwrap_or_else(|| {
            DisplayRect::new(0.0, 0.0, DEFAULT_FALLBACK_WIDTH, DEFAULT_FALLBACK_HEIGHT)
        });

    #[cfg(all(feature = "native", not(target_os = "android")))]
    let loaded = load_window_state();
    #[cfg(any(not(feature = "native"), target_os = "android"))]
    let loaded = None;

    let resolved = resolve_saved_state(loaded, primary_rect, &displays);
    let win_size = size(px(resolved.width), px(resolved.height));

    let restored_bounds = match (resolved.x, resolved.y) {
        (Some(x), Some(y)) => Bounds {
            origin: point(px(x), px(y)),
            size: win_size,
        },
        _ => Bounds::centered(primary_id, win_size, cx),
    };

    let window_bounds = if resolved.is_maximized {
        WindowBounds::Maximized(restored_bounds)
    } else {
        WindowBounds::Windowed(restored_bounds)
    };

    (resolved, window_bounds)
}

#[cfg(feature = "native")]
pub fn window_state_path() -> Option<std::path::PathBuf> {
    if cfg!(target_os = "android") {
        return None;
    }
    directories::ProjectDirs::from("app", "familion-app.vercel.app", "familion")
        .map(|proj_dirs| proj_dirs.data_dir().join("window_state.json"))
}

#[cfg(feature = "native")]
pub fn load_window_state() -> Option<SavedWindowState> {
    window_state_path().and_then(|path| load_from_path(&path))
}

#[cfg(feature = "native")]
pub fn load_from_path(path: &std::path::Path) -> Option<SavedWindowState> {
    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<SavedWindowState>(&content).ok()
}

#[cfg(feature = "native")]
pub fn save_window_state(state: &SavedWindowState) -> std::io::Result<()> {
    let Some(path) = window_state_path() else {
        return Ok(());
    };
    save_to_path(&path, state)
}

#[cfg(feature = "native")]
pub fn save_to_path(path: &std::path::Path, state: &SavedWindowState) -> std::io::Result<()> {
    use std::io::Write;

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let tmp_name = format!(
        "{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("window_state.json")
    );
    let tmp_path = path.with_file_name(tmp_name);
    let bytes = serde_json::to_vec_pretty(state)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err))?;

    {
        let mut file = std::fs::File::create(&tmp_path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }

    std::fs::rename(&tmp_path, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_launch_caps_large_displays_at_1440_by_900() {
        let state = compute_initial_state(DisplayRect::new(0.0, 0.0, 2560.0, 1440.0));
        assert_eq!(state.width, 1440.0);
        assert_eq!(state.height, 900.0);
        assert_eq!(state.x, None);
        assert_eq!(state.y, None);
        assert!(!state.is_maximized);

        let fhd = compute_initial_state(DisplayRect::new(0.0, 0.0, 1920.0, 1080.0));
        assert_eq!(fhd.width, 1440.0);
        assert_eq!(fhd.height, 900.0);
    }

    #[test]
    fn first_launch_scales_and_clamps_for_compact_laptop_screens() {
        let laptop_768 = compute_initial_state(DisplayRect::new(0.0, 0.0, 1366.0, 768.0));
        assert!(laptop_768.width <= 1366.0 - 48.0);
        assert!(laptop_768.height <= 768.0 - 64.0);
        assert!(laptop_768.width >= MIN_WINDOW_WIDTH);
        assert!(laptop_768.height >= MIN_WINDOW_HEIGHT);
        assert_eq!(laptop_768.width, 1120.0);
        assert_eq!(laptop_768.height, 653.0);

        let laptop_720 = compute_initial_state(DisplayRect::new(0.0, 0.0, 1280.0, 720.0));
        assert!(laptop_720.width <= 1280.0 - 48.0);
        assert!(laptop_720.height <= 720.0 - 64.0);
        assert_eq!(laptop_720.width, 1050.0);
        assert_eq!(laptop_720.height, 612.0);
    }

    #[test]
    fn subsequent_launch_preserves_valid_bounds_and_maximized_flag() {
        let primary = DisplayRect::new(0.0, 0.0, 1920.0, 1080.0);
        let secondary = DisplayRect::new(1920.0, 0.0, 1920.0, 1080.0);
        let saved = SavedWindowState {
            width: 1200.0,
            height: 780.0,
            x: Some(2100.0),
            y: Some(120.0),
            is_maximized: true,
        };

        let resolved = resolve_saved_state(Some(saved.clone()), primary, &[primary, secondary]);
        assert_eq!(resolved, saved);
    }

    #[test]
    fn disconnected_secondary_monitor_clamps_and_recenters_on_primary() {
        let primary = DisplayRect::new(0.0, 0.0, 1366.0, 768.0);
        let saved = SavedWindowState {
            width: 1600.0,
            height: 1000.0,
            x: Some(2200.0),
            y: Some(140.0),
            is_maximized: false,
        };

        let resolved = resolve_saved_state(Some(saved), primary, &[primary]);
        assert_eq!(resolved.width, 1366.0);
        assert_eq!(resolved.height, 768.0);
        assert_eq!(resolved.x, None);
        assert_eq!(resolved.y, None);
        assert!(!resolved.is_maximized);
    }

    #[test]
    fn offscreen_negative_coordinates_or_nan_recover_cleanly() {
        let primary = DisplayRect::new(0.0, 0.0, 1920.0, 1080.0);
        let offscreen = SavedWindowState {
            width: 900.0,
            height: 700.0,
            x: Some(-1800.0),
            y: Some(120.0),
            is_maximized: false,
        };
        let resolved = resolve_saved_state(Some(offscreen), primary, &[primary]);
        assert_eq!(resolved.x, None);
        assert_eq!(resolved.y, None);
        assert_eq!(resolved.width, 900.0);
        assert_eq!(resolved.height, 700.0);

        let corrupted = SavedWindowState {
            width: f32::NAN,
            height: -50.0,
            x: Some(10.0),
            y: Some(10.0),
            is_maximized: true,
        };
        let recovered = resolve_saved_state(Some(corrupted), primary, &[primary]);
        assert_eq!(recovered.width, 1440.0);
        assert_eq!(recovered.height, 900.0);
        assert_eq!(recovered.x, None);
        assert_eq!(recovered.y, None);
        assert!(recovered.is_maximized);
    }

    #[test]
    fn maximizing_never_overwrites_windowed_bounds() {
        let mut state = SavedWindowState {
            width: 1120.0,
            height: 700.0,
            x: Some(100.0),
            y: Some(60.0),
            is_maximized: false,
        };

        let maximized_bounds = Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(1920.0), px(1080.0)),
        };
        assert!(state.update_from_bounds(maximized_bounds, true, false));
        assert!(state.is_maximized);
        assert_eq!(state.width, 1120.0);
        assert_eq!(state.height, 700.0);
        assert_eq!(state.x, Some(100.0));
        assert_eq!(state.y, Some(60.0));
    }

    #[test]
    fn sidebar_auto_collapse_threshold_is_1024px() {
        assert!(!should_auto_expand_sidebar(1023.0));
        assert!(should_auto_expand_sidebar(1024.0));
        assert!(should_auto_expand_sidebar(1440.0));
    }

    #[cfg(feature = "native")]
    #[test]
    fn atomic_save_and_reload_roundtrip() {
        let dir = tempfile::tempdir().expect("tempdir should succeed");
        let path = dir.path().join("familion").join("window_state.json");

        let initial = SavedWindowState {
            width: 1200.0,
            height: 760.0,
            x: Some(80.0),
            y: Some(50.0),
            is_maximized: false,
        };
        save_to_path(&path, &initial).expect("initial save should succeed");
        assert_eq!(load_from_path(&path), Some(initial));
        assert!(!path.with_file_name("window_state.json.tmp").exists());

        let updated = SavedWindowState {
            width: 1320.0,
            height: 840.0,
            x: Some(110.0),
            y: Some(70.0),
            is_maximized: true,
        };
        save_to_path(&path, &updated).expect("atomic overwrite should succeed");
        assert_eq!(load_from_path(&path), Some(updated));
        assert!(!path.with_file_name("window_state.json.tmp").exists());
    }
}
