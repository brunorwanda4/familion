use gpui_kit::{Pixels, px};
use serde::{Deserialize, Serialize};

/// Safe area insets representing system window bars (status bar, navigation bar, display cutouts, and IME)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SafeAreaInsets {
    /// Inset from the top edge (status bar + camera cutout / notch)
    pub top: f32,
    /// Inset from the bottom edge (system navigation bar: 3-button or gesture bar)
    pub bottom: f32,
    /// Inset from the left edge (landscape display cutout or gesture bar)
    pub left: f32,
    /// Inset from the right edge (landscape display cutout)
    pub right: f32,
    /// Current software keyboard (IME) height in pixels
    pub ime_height: f32,
}

impl Default for SafeAreaInsets {
    fn default() -> Self {
        Self::zero()
    }
}

impl SafeAreaInsets {
    pub const fn zero() -> Self {
        Self {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
            ime_height: 0.0,
        }
    }

    pub fn new(top: f32, bottom: f32, left: f32, right: f32) -> Self {
        Self {
            top,
            bottom,
            left,
            right,
            ime_height: 0.0,
        }
    }

    pub fn with_ime(mut self, ime_height: f32) -> Self {
        self.ime_height = ime_height;
        self
    }

    pub fn top_px(&self) -> Pixels {
        px(self.top)
    }

    pub fn bottom_px(&self) -> Pixels {
        px(self.bottom)
    }

    pub fn left_px(&self) -> Pixels {
        px(self.left)
    }

    pub fn right_px(&self) -> Pixels {
        px(self.right)
    }

    pub fn ime_px(&self) -> Pixels {
        px(self.ime_height)
    }

    /// Total bottom clearance needed, taking the maximum of navigation bar and soft keyboard
    pub fn total_bottom(&self) -> f32 {
        if self.ime_height > 0.0 {
            self.bottom.max(self.ime_height)
        } else {
            self.bottom
        }
    }

    pub fn total_bottom_px(&self) -> Pixels {
        px(self.total_bottom())
    }

    pub fn has_insets(&self) -> bool {
        self.top > 0.0
            || self.bottom > 0.0
            || self.left > 0.0
            || self.right > 0.0
            || self.ime_height > 0.0
    }
}

/// UI signals sent from the Android platform thread to the GPUI foreground event loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AndroidUiSignal {
    Back,
    InsetsChanged,
}

/// Preferred mobile software keyboard layout for a focused text input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoftKeyboardType {
    /// Standard text keyboard.
    #[default]
    Default,
    /// Keyboard optimized for email addresses.
    EmailAddress,
    /// Telephone dialpad.
    Phone,
    /// Digits-only numeric keypad (`0-9`).
    NumberPad,
    /// Keyboard optimized for URLs.
    Url,
    /// Numeric keypad with decimal separator.
    Decimal,
}

/// Android-specific system window insets and back-button integration
#[cfg(target_os = "android")]
pub mod platform {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock, RwLock};

    use super::{AndroidUiSignal, SafeAreaInsets, SoftKeyboardType};
    use tracing::info;

    static CURRENT_INSETS: OnceLock<RwLock<SafeAreaInsets>> = OnceLock::new();
    static CONTRAST_HANDLER: OnceLock<Arc<dyn Fn(bool) + Send + Sync>> = OnceLock::new();
    static PREFERRED_KEYBOARD_HANDLER: OnceLock<Arc<dyn Fn(SoftKeyboardType) + Send + Sync>> =
        OnceLock::new();
    static SHOW_KEYBOARD_HANDLER: OnceLock<Arc<dyn Fn(SoftKeyboardType) + Send + Sync>> =
        OnceLock::new();
    static BACK_AVAILABLE: AtomicBool = AtomicBool::new(false);
    #[cfg(feature = "native")]
    static UI_SIGNAL_TX: OnceLock<
        Mutex<Option<tokio::sync::mpsc::UnboundedSender<AndroidUiSignal>>>,
    > = OnceLock::new();

    fn insets_cell() -> &'static RwLock<SafeAreaInsets> {
        CURRENT_INSETS.get_or_init(|| RwLock::new(SafeAreaInsets::new(28.0, 24.0, 0.0, 0.0)))
    }

    /// Installs the foreground channel receiving Android system bar & back-button events.
    #[cfg(feature = "native")]
    pub fn install_android_ui_channel() -> tokio::sync::mpsc::UnboundedReceiver<AndroidUiSignal> {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let cell = UI_SIGNAL_TX.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = cell.lock() {
            *guard = Some(tx);
        }
        rx
    }

    #[cfg(feature = "native")]
    fn send_ui_signal(signal: AndroidUiSignal) {
        if let Some(cell) = UI_SIGNAL_TX.get()
            && let Ok(guard) = cell.lock()
            && let Some(ref tx) = *guard
        {
            let _ = tx.send(signal);
        }
    }

    #[cfg(not(feature = "native"))]
    fn send_ui_signal(_signal: AndroidUiSignal) {}

    /// Updates the live Android safe-area insets reported from `WindowInsetsCompat`.
    pub fn set_system_window_insets(insets: SafeAreaInsets) {
        let mut changed = false;
        if let Ok(mut guard) = insets_cell().write()
            && *guard != insets
        {
            *guard = insets;
            changed = true;
        }
        if changed {
            send_ui_signal(AndroidUiSignal::InsetsChanged);
        }
    }

    /// Records whether the UI currently has an overlay or sub-screen that Android Back can pop.
    pub fn set_android_back_available(available: bool) {
        BACK_AVAILABLE.store(available, Ordering::Relaxed);
    }

    /// Invoked from JNI (`nativeOnBack`): dispatches Back to GPUI if an overlay/sub-screen can pop.
    pub fn request_android_back() -> bool {
        if !BACK_AVAILABLE.load(Ordering::Relaxed) {
            return false;
        }
        send_ui_signal(AndroidUiSignal::Back);
        true
    }

    /// Registers a platform callback from the Android shell to update status/nav bar icon contrast.
    pub fn register_system_bars_contrast_handler(handler: Arc<dyn Fn(bool) + Send + Sync>) -> bool {
        CONTRAST_HANDLER.set(handler).is_ok()
    }

    /// Registers a platform callback that sets the preferred Android IME input type before
    /// `GpuiInputActivity.gpuiShowKeyboard` runs.
    pub fn register_preferred_soft_keyboard_handler(
        handler: Arc<dyn Fn(SoftKeyboardType) + Send + Sync>,
    ) -> bool {
        PREFERRED_KEYBOARD_HANDLER.set(handler).is_ok()
    }

    /// Registers a platform callback that explicitly shows or switches the Android soft keyboard
    /// to a specific [`SoftKeyboardType`].
    pub fn register_show_soft_keyboard_handler(
        handler: Arc<dyn Fn(SoftKeyboardType) + Send + Sync>,
    ) -> bool {
        SHOW_KEYBOARD_HANDLER.set(handler).is_ok()
    }

    /// Updates the preferred Android soft keyboard layout without forcing the keyboard open.
    pub fn set_preferred_soft_keyboard_type(keyboard_type: SoftKeyboardType) {
        if let Some(handler) = PREFERRED_KEYBOARD_HANDLER.get() {
            handler(keyboard_type);
        }
    }

    /// Switches/opens the Android soft keyboard using the requested [`SoftKeyboardType`].
    pub fn show_soft_keyboard_type(keyboard_type: SoftKeyboardType) {
        set_preferred_soft_keyboard_type(keyboard_type);
        if let Some(handler) = SHOW_KEYBOARD_HANDLER.get() {
            handler(keyboard_type);
        }
    }

    /// Queries the live Android WindowInsets reported by `GpuiActivity`.
    pub fn query_system_window_insets() -> SafeAreaInsets {
        insets_cell()
            .read()
            .map(|guard| *guard)
            .unwrap_or_else(|_| SafeAreaInsets::new(28.0, 24.0, 0.0, 0.0))
    }

    /// Updates the system status bar and navigation bar icon contrast.
    /// When `dark_icons` is true, dark icons are set for light status bar backgrounds.
    pub fn set_system_bars_contrast(dark_icons: bool) {
        if let Some(handler) = CONTRAST_HANDLER.get() {
            handler(dark_icons);
        } else {
            info!(
                "Set Android WindowInsetsController appearance light_status_bars: {}",
                dark_icons
            );
        }
    }
}

/// Non-Android desktop/WASM fallback (Windows, Linux, macOS, Browser)
#[cfg(not(target_os = "android"))]
pub mod platform {
    use super::{SafeAreaInsets, SoftKeyboardType};

    pub fn set_system_window_insets(_insets: SafeAreaInsets) {}

    pub fn query_system_window_insets() -> SafeAreaInsets {
        SafeAreaInsets::zero()
    }

    pub fn set_system_bars_contrast(_dark_icons: bool) {}

    pub fn set_preferred_soft_keyboard_type(_keyboard_type: SoftKeyboardType) {}

    pub fn show_soft_keyboard_type(_keyboard_type: SoftKeyboardType) {}

    pub fn set_android_back_available(_available: bool) {}

    pub fn request_android_back() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_area_insets_defaults() {
        let insets = SafeAreaInsets::default();
        assert_eq!(insets.top, 0.0);
        assert_eq!(insets.bottom, 0.0);
        assert!(!insets.has_insets());
    }

    #[test]
    fn test_safe_area_insets_with_ime() {
        let insets = SafeAreaInsets::new(40.0, 48.0, 0.0, 0.0).with_ime(280.0);
        assert_eq!(insets.top, 40.0);
        assert_eq!(insets.bottom, 48.0);
        assert_eq!(insets.ime_height, 280.0);
        assert_eq!(insets.total_bottom(), 280.0);
        assert!(insets.has_insets());
    }

    #[test]
    fn test_platform_query() {
        let insets = platform::query_system_window_insets();
        // Verifies platform function callable without panic
        platform::set_system_bars_contrast(true);
        platform::set_system_bars_contrast(false);
        assert!(insets.top >= 0.0);
    }
}
