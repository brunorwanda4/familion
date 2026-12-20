import { APP_VERSION } from "./config";

export interface ProjectFact {
  label: string;
  value: string;
  detail: string;
}

export const PROJECT_FACTS: ProjectFact[] = [
  {
    label: "Current Version",
    value: `v${APP_VERSION}`,
    detail: "Rust 2024 workspace",
  },
  {
    label: "Native Languages",
    value: "2 (en / rw)",
    detail: "English & Kinyarwanda",
  },
  {
    label: "Workspace Crates",
    value: "8 crates",
    detail: "Domain, API, GPUI, Mobile & WASM",
  },
  {
    label: "Database Migrations",
    value: "22 SQLx",
    detail: "PostgreSQL with Row-Level Security",
  },
];

export interface PlatformDownload {
  id: string;
  name: string;
  target: string;
  artifact: string;
  requirements: string;
  notes: string;
}

export const PLATFORM_DOWNLOADS: PlatformDownload[] = [
  {
    id: "windows",
    name: "Windows (x64)",
    target: "x86_64-pc-windows-msvc",
    artifact: `familion-${APP_VERSION}-windows-setup.exe / familion-windows-x86_64.exe`,
    requirements: "Windows 10 or 11 (64-bit), DirectX 12 / Vulkan GPU driver",
    notes: "Per-user Inno Setup installer or portable executable with local SQLite offline cache.",
  },
  {
    id: "linux",
    name: "Linux (x64)",
    target: "x86_64-unknown-linux-gnu",
    artifact: "familion-linux-x86_64",
    requirements: "64-bit Linux (X11 or Wayland), Vulkan-capable GPU driver",
    notes: "Standalone native GPUI binary with offline SQLite storage.",
  },
  {
    id: "macos",
    name: "macOS (Apple Silicon)",
    target: "aarch64-apple-darwin",
    artifact: "familion-macos-arm64",
    requirements: "macOS on Apple Silicon (M1 or newer), Metal graphics",
    notes: "Native Metal-accelerated GPUI desktop client.",
  },
  {
    id: "android",
    name: "Android (APK)",
    target: "aarch64-linux-android",
    artifact: "familion-android.apk",
    requirements: "Android 7.0+ (API 24+), arm64-v8a device",
    notes: "Mobile GPUI client with safe-area insets and offline sync queue.",
  },
];
