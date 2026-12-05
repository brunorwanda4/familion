use std::path::{Path, PathBuf};

use tracing::{error, info, warn};

use super::checker::stream_download_to_file;

/// Removes any leftover `*.exe.old` files in `dir` from prior Windows in-place updates.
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

/// Cleans up leftover `*.exe.old` binaries next to the currently running executable.
pub fn cleanup_old_executables() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(parent) = exe.parent() else {
        return;
    };
    let count = cleanup_old_executables_in_dir(parent);
    if count > 0 {
        info!(removed = count, "Cleaned up old Windows update executables");
    }
}

pub fn stage_paths_for_exe(current_exe: &Path) -> (PathBuf, PathBuf) {
    let parent = current_exe.parent().unwrap_or_else(|| Path::new("."));
    let new_exe = parent.join("familion.exe.new");
    let current_name = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("familion.exe");
    let old_exe = parent.join(format!("{current_name}.old"));
    (new_exe, old_exe)
}

/// Atomically renames running `current_exe -> old_exe` and moves `new_exe -> current_exe`.
pub fn apply_staged_binary_swap(
    current_exe: &Path,
    new_exe: &Path,
    old_exe: &Path,
) -> Result<(), String> {
    if old_exe.exists() {
        let _ = std::fs::remove_file(old_exe);
    }

    std::fs::rename(current_exe, old_exe)
        .map_err(|e| format!("Failed to move running executable aside: {e}"))?;

    if let Err(err) = std::fs::rename(new_exe, current_exe) {
        if let Err(rb_err) = std::fs::rename(old_exe, current_exe) {
            error!(rollback_error = %rb_err, "Rollback failed after Windows update swap error");
        }
        return Err(format!("Failed to install new Windows executable: {err}"));
    }

    Ok(())
}

/// Streams `.exe` to `familion.exe.new` with live progress, verifies SHA-256,
/// swaps binaries in-place, launches the updated executable, and exits cleanly.
pub async fn download_and_apply_windows_update(
    download_url: &str,
    expected_sha256: &str,
    on_progress: &(dyn Fn(f32) + Send + Sync),
    on_verifying: &(dyn Fn() + Send + Sync),
    on_installing: &(dyn Fn() + Send + Sync),
) -> Result<PathBuf, String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("Cannot locate running exe: {e}"))?;
    let (new_exe, old_exe) = stage_paths_for_exe(&current_exe);

    info!(url = download_url, dest = ?new_exe, "Downloading Windows update");
    stream_download_to_file(download_url, &new_exe, expected_sha256, on_progress).await?;

    on_verifying();
    super::verify_sha256_file(&new_exe, expected_sha256)?;

    on_installing();
    if let Err(err) = apply_staged_binary_swap(&current_exe, &new_exe, &old_exe) {
        let _ = std::fs::remove_file(&new_exe);
        return Err(err);
    }

    info!(exe = ?current_exe, "Spawning updated Windows executable and exiting");
    match std::process::Command::new(&current_exe).spawn() {
        Ok(_) => {
            std::process::exit(0);
        }
        Err(err) => {
            warn!(error = %err, "Failed to auto-launch updated exe; user restart required");
            Ok(current_exe)
        }
    }
}
