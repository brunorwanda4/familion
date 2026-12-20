//! Mobile platform entry points for Familion (`umuryango-app`).

extern crate gpui_mobile;

#[cfg(target_os = "android")]
mod android_entry;
