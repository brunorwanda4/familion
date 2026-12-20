use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use tracing::{info, warn};

use super::checker::stream_download_to_file;

pub const MANUAL_DOWNLOAD_URL: &str = "https://familion-app.vercel.app/download";

const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsInstallOutcome {
    Launched,
    ManualRequired,
}

/// Returns `%TEMP%\familion-updates` where Windows update installers are staged.
pub fn updates_temp_dir() -> PathBuf {
    std::env::temp_dir().join("familion-updates")
}

/// Returns `true` when `unins000.exe` exists next to `current_exe` (Inno Setup install).
pub fn is_installed_mode(current_exe: &Path) -> bool {
    current_exe
        .parent()
        .map(|parent| parent.join("unins000.exe").is_file())
        .unwrap_or(false)
}

/// Extracts a safe `.exe` installer filename from `download_url`, falling back to
/// `familion-windows-setup.exe`.
pub fn installer_filename_from_url(download_url: &str) -> String {
    let without_fragment = download_url.split('#').next().unwrap_or(download_url);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);
    let candidate = without_query.rsplit(['/', '\\']).next().unwrap_or("");
    if !candidate.is_empty()
        && candidate != "."
        && candidate != ".."
        && !candidate.contains("..")
        && candidate.to_ascii_lowercase().ends_with(".exe")
    {
        candidate.to_string()
    } else {
        "familion-windows-setup.exe".to_string()
    }
}

/// Verifies that `installer_path` exists inside `expected_temp_dir` and has a `.exe` extension.
pub fn validate_installer_path(
    installer_path: &Path,
    expected_temp_dir: &Path,
) -> Result<(), String> {
    let has_exe_ext = installer_path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !has_exe_ext {
        return Err("Update installer must have a .exe extension.".to_string());
    }

    let canon_dir = std::fs::canonicalize(expected_temp_dir)
        .map_err(|e| format!("Failed to resolve updates temp folder: {e}"))?;
    let canon_installer = std::fs::canonicalize(installer_path)
        .map_err(|e| format!("Downloaded installer not found: {e}"))?;

    if !canon_installer.is_file() {
        return Err("Downloaded installer path is not a file.".to_string());
    }
    if !canon_installer.starts_with(&canon_dir) {
        return Err("Update installer path is outside the updates temp folder.".to_string());
    }

    Ok(())
}

/// Removes any leftover `*-windows-setup.exe` files in `dir`.
pub fn cleanup_old_installers_in_dir(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.to_ascii_lowercase().ends_with("-windows-setup.exe")
            && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// Removes any leftover `*.exe.old` files in `dir` from legacy in-place updates.
pub fn cleanup_old_executables_in_dir(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str())
            && name.to_ascii_lowercase().ends_with(".exe.old")
            && std::fs::remove_file(&path).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// Cleans up leftover `*-windows-setup.exe` installers in `%TEMP%\familion-updates`
/// and any legacy `*.exe.old` files next to the running executable.
pub fn cleanup_old_executables() {
    let removed_installers = cleanup_old_installers_in_dir(&updates_temp_dir());
    if removed_installers > 0 {
        info!(
            removed = removed_installers,
            "Cleaned up old Windows setup installers"
        );
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        let removed_old = cleanup_old_executables_in_dir(parent);
        if removed_old > 0 {
            info!(
                removed = removed_old,
                "Cleaned up legacy Windows update executables"
            );
        }
    }
}

/// Downloads the Windows Inno Setup installer into `%TEMP%\familion-updates\`,
/// verifies SHA-256 and installer path, launches it detached, and exits the app.
///
/// If `unins000.exe` is missing next to the running executable (e.g. portable mode),
/// returns `WindowsInstallOutcome::ManualRequired` so the caller can open the
/// manual download page.
pub async fn download_and_apply_windows_update(
    download_url: &str,
    expected_sha256: &str,
    on_progress: &(dyn Fn(f32) + Send + Sync),
    on_verifying: &(dyn Fn() + Send + Sync),
    on_installing: &(dyn Fn() + Send + Sync),
) -> Result<WindowsInstallOutcome, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate running exe: {e}"))?;

    if !is_installed_mode(&current_exe) {
        warn!(
            exe = ?current_exe,
            "unins000.exe not found next to running executable; falling back to manual download"
        );
        return Ok(WindowsInstallOutcome::ManualRequired);
    }

    let updates_dir = updates_temp_dir();
    std::fs::create_dir_all(&updates_dir)
        .map_err(|e| format!("Failed to create updates temp folder: {e}"))?;

    let filename = installer_filename_from_url(download_url);
    let installer_path = updates_dir.join(filename);

    info!(url = download_url, dest = ?installer_path, "Downloading Windows update installer");
    stream_download_to_file(download_url, &installer_path, expected_sha256, on_progress).await?;

    on_verifying();
    super::verify_sha256_file(&installer_path, expected_sha256)?;
    validate_installer_path(&installer_path, &updates_dir)?;

    on_installing();
    info!(installer = ?installer_path, "Launching Windows installer detached and exiting");
    std::process::Command::new(&installer_path)
        .args(["/SILENT", "/CLOSEAPPLICATIONS"])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn()
        .map_err(|e| format!("Failed to launch Windows installer: {e}"))?;

    std::process::exit(0);
}
