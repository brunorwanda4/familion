//! Platform abstraction traits so core domain and shared app logic
//! never call native-only APIs (`std::fs`, `std::time::Instant`/`SystemTime`,
//! or OS threads) directly when targeting `wasm32-unknown-unknown`.

/// Key-value persistence abstraction (SQLite/files on native, `localStorage` +
/// in-memory fallback on WebAssembly).
pub trait PlatformStorage {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&mut self, key: &str, value: &str) -> Result<(), String>;
    fn remove(&mut self, key: &str) -> Result<(), String>;
}

/// Wall-clock timestamp abstraction (`chrono`/`SystemTime` on native,
/// `js_sys::Date::now()` on WebAssembly).
pub trait PlatformClock {
    /// Current Unix timestamp in milliseconds.
    fn now_millis(&self) -> f64;
}

/// External link opener (`open`/`Intent` on native, `window.open` on WebAssembly).
pub trait PlatformUrlOpener {
    fn open_url(&self, url: &str) -> Result<(), String>;
}
