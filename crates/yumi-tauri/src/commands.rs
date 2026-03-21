use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use yumi_core::cache;
use yumi_core::catalog::{self, Catalog, OsImage};
use yumi_core::disk::{self, DiskInfo};
use yumi_core::download::DownloadProgress;
use yumi_core::extract;
use yumi_core::progress::{FlashId, WriteResponse};
use yumi_core::verify;

/// Embedded catalog JSON (shipped with the binary).
const CATALOG_JSON: &str = include_str!("../../../catalog.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashRequest {
    pub image_path: String,
    pub device_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FlashResult {
    pub flash_id: FlashId,
    pub success: bool,
    pub message: Option<String>,
}

/// Get the full image catalog (all boards with their OS images).
#[tauri::command]
pub fn get_catalog() -> Result<Catalog, String> {
    catalog::load_catalog(CATALOG_JSON).map_err(|e| e.to_string())
}

/// Get OS images available for a specific board.
#[tauri::command]
pub fn get_os_for_board(board_id: String) -> Result<Vec<OsImage>, String> {
    let cat = catalog::load_catalog(CATALOG_JSON).map_err(|e| e.to_string())?;
    Ok(catalog::get_os_for_board(&cat, &board_id))
}

/// Create an OsImage from a local file path (drag & drop / browse).
#[tauri::command]
pub fn image_from_path(path: String) -> Result<OsImage, String> {
    catalog::image_from_path(&path).map_err(|e| e.to_string())
}

/// Check if the app has Full Disk Access (macOS).
/// Tries to read a TCC-protected path to detect FDA.
#[tauri::command]
pub fn check_full_disk_access() -> bool {
    #[cfg(target_os = "macos")]
    {
        // Try to read the TCC database — only accessible with FDA
        let home = std::env::var("HOME").unwrap_or_default();
        let tcc_path = format!("{home}/Library/Application Support/com.apple.TCC/TCC.db");
        std::fs::metadata(&tcc_path).is_ok()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Open macOS System Settings to the Full Disk Access page.
#[tauri::command]
pub fn open_fda_settings() {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
            .spawn();
    }
}

/// List all removable disks suitable for flashing.
///
/// Uses platform-specific detection (diskutil on macOS, lsblk on Linux, WMI on Windows).
/// Automatically excludes system disks, NVMe drives, and disks > 512 GB.
#[tauri::command]
pub async fn list_disks() -> Result<Vec<DiskInfo>, String> {
    let backend = disk::create_backend();
    backend.list_removable().map_err(|e| e.to_string())
}

/// Start a flash operation via the elevated yumi-writer sidecar.
///
/// On macOS, uses `osascript` to prompt for admin privileges.
/// Arguments are passed via Command::arg(), never interpolated into shell strings.
#[tauri::command]
pub async fn start_flash(
    app: tauri::AppHandle,
    request: FlashRequest,
) -> Result<FlashResult, String> {
    let flash_id = FlashId::new();

    // Resolve the sidecar path
    let sidecar_path = resolve_sidecar_path(&app)?;

    // Create a temp file for progress reporting
    let progress_file = std::env::temp_dir().join(format!("yumi-flash-{}.progress", uuid::Uuid::new_v4()));
    let progress_path = progress_file
        .to_str()
        .ok_or_else(|| "invalid temp path".to_string())?
        .to_string();

    // Build the sidecar command string with arguments
    let flash_id_str = flash_id.to_string();

    // Copy image to /tmp if it's in a TCC-protected directory (Downloads, Desktop, Documents)
    // because the elevated sidecar (root) can't access these folders on modern macOS.
    let image_path = request.image_path.clone();
    let image_for_sidecar = if needs_tmp_copy(&image_path) {
        let filename = std::path::Path::new(&image_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("yumi-image.img");
        let tmp_path = std::env::temp_dir().join(format!("yumi-{}", filename));
        std::fs::copy(&image_path, &tmp_path)
            .map_err(|e| format!("cannot copy image to tmp: {e}"))?;
        tmp_path.to_str().unwrap_or(&image_path).to_string()
    } else {
        image_path.clone()
    };

    let device_path = request.device_path.clone();
    let sidecar = sidecar_path.clone();
    let progress = progress_path.clone();
    let img_path = image_for_sidecar.clone();

    let result = tokio::task::spawn_blocking(move || {
        run_elevated_sidecar(&sidecar, &img_path, &device_path, &flash_id_str, &progress)
    })
    .await
    .map_err(|e| format!("task join error: {e}"))?;

    // Clean up tmp copy if we made one
    if needs_tmp_copy(&image_path) {
        let filename = std::path::Path::new(&image_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("yumi-image.img");
        let tmp_path = std::env::temp_dir().join(format!("yumi-{}", filename));
        let _ = std::fs::remove_file(tmp_path);
    }

    // Read the progress file for the final result
    let final_response = read_last_response(&progress_path);

    // Clean up progress file
    let _ = std::fs::remove_file(&progress_file);

    match result {
        Ok(()) => match final_response {
            Some(WriteResponse::Done { flash_id }) => Ok(FlashResult {
                flash_id,
                success: true,
                message: None,
            }),
            Some(WriteResponse::Error { flash_id, message }) => Ok(FlashResult {
                flash_id,
                success: false,
                message: Some(message),
            }),
            _ => Ok(FlashResult {
                flash_id,
                success: true,
                message: None,
            }),
        },
        Err(e) => Ok(FlashResult {
            flash_id,
            success: false,
            message: Some(e),
        }),
    }
}

/// Resolve the path to the yumi-writer sidecar binary.
fn resolve_sidecar_path(app: &tauri::AppHandle) -> Result<String, String> {
    let sidecar_name = if cfg!(target_os = "windows") {
        "yumi-writer.exe"
    } else {
        "yumi-writer"
    };

    // Try resource dir first (production)
    if let Ok(resource_dir) = app.path().resource_dir() {
        let sidecar_path = resource_dir.join(sidecar_name);
        if sidecar_path.exists() {
            return sidecar_path
                .to_str()
                .map(|s| s.to_string())
                .ok_or_else(|| "invalid sidecar path".to_string());
        }
    }

    // Fallback: same directory as the executable (dev mode)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let dev_path = dir.join(sidecar_name);
            if dev_path.exists() {
                return dev_path
                    .to_str()
                    .map(|s| s.to_string())
                    .ok_or_else(|| "invalid sidecar path".to_string());
            }
        }
    }

    // Fallback: workspace target/debug/ (cargo tauri dev from workspace root)
    if let Ok(exe) = std::env::current_exe() {
        // Walk up from the exe dir looking for a Cargo workspace root
        let mut dir = exe.parent().map(std::path::Path::to_path_buf);
        while let Some(d) = dir {
            if d.join("Cargo.toml").exists() {
                let workspace_dev = d.join("target").join("debug").join(sidecar_name);
                if workspace_dev.exists() {
                    return workspace_dev
                        .to_str()
                        .map(|s| s.to_string())
                        .ok_or_else(|| "invalid sidecar path".to_string());
                }
            }
            dir = d.parent().map(std::path::Path::to_path_buf);
        }
    }

    Err(format!("sidecar '{sidecar_name}' not found"))
}

/// Run the sidecar with OS-specific privilege elevation.
fn run_elevated_sidecar(
    _sidecar_path: &str,
    image_path: &str,
    device_path: &str,
    flash_id: &str,
    progress_file: &str,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        // Derive raw device and base disk path
        let raw_device = if device_path.starts_with("/dev/disk") && !device_path.starts_with("/dev/rdisk") {
            device_path.replacen("/dev/disk", "/dev/rdisk", 1)
        } else {
            device_path.to_string()
        };
        let disk_num: String = device_path
            .strip_prefix("/dev/rdisk").or_else(|| device_path.strip_prefix("/dev/disk"))
            .unwrap_or(device_path)
            .chars().take_while(|c| c.is_ascii_digit()).collect();
        let base_disk = format!("/dev/disk{disk_num}");

        // Create an askpass script that prompts for password via native macOS dialog
        let askpass_path = std::env::temp_dir().join("yumi-askpass.sh");
        std::fs::write(&askpass_path, "#!/bin/sh\nosascript -e 'display dialog \"Yumi Imager requires admin access to write to the SD card.\" & return & return & \"Password:\" default answer \"\" with hidden answer with icon caution with title \"Yumi Imager\"' -e 'text returned of result' 2>/dev/null\n")
            .map_err(|e| format!("cannot create askpass: {e}"))?;
        let _ = Command::new("chmod").arg("+x").arg(&askpass_path).status();

        // Unmount disk first (doesn't need root)
        let unmount = Command::new("diskutil")
            .arg("unmountDisk")
            .arg(&base_disk)
            .output()
            .map_err(|e| format!("diskutil unmountDisk failed: {e}"))?;
        if !unmount.status.success() {
            let stderr = String::from_utf8_lossy(&unmount.stderr);
            return Err(format!("unmount failed: {stderr}"));
        }

        // Use sudo with SUDO_ASKPASS — sudo is a system binary with Full Disk Access
        let output = Command::new("sudo")
            .env("SUDO_ASKPASS", askpass_path.to_str().unwrap_or(""))
            .arg("-A")
            .arg("dd")
            .arg(format!("if={image_path}"))
            .arg(format!("of={raw_device}"))
            .arg("bs=4m")
            .current_dir("/tmp")
            .output()
            .map_err(|e| format!("sudo dd failed: {e}"))?;

        // Clean up askpass
        let _ = std::fs::remove_file(&askpass_path);

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            if stderr.contains("incorrect password") || stderr.contains("Sorry") {
                return Err("elevation cancelled".to_string());
            }
            return Err(format!("dd failed: {stderr}"));
        }

        // Eject disk
        let _ = Command::new("diskutil").arg("eject").arg(&base_disk).output();

        // Write success to progress file
        let progress_response = WriteResponse::Done { flash_id: flash_id.parse().unwrap_or_default() };
        if let Ok(json) = serde_json::to_string(&progress_response) {
            let _ = std::fs::write(progress_file, format!("{json}\n"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        let status = Command::new("pkexec")
            .arg(sidecar_path)
            .arg("--image")
            .arg(image_path)
            .arg("--device")
            .arg(device_path)
            .arg("--flash-id")
            .arg(flash_id)
            .arg("--progress")
            .arg(progress_file)
            .status()
            .map_err(|e| format!("failed to run pkexec: {e}"))?;

        if !status.success() {
            return Err("elevation cancelled or sidecar failed".to_string());
        }
    }

    #[cfg(target_os = "windows")]
    {
        // The sidecar has a UAC manifest (requireAdministrator).
        // If already elevated, direct execution works.
        // If not, the OS will trigger a UAC prompt automatically.
        let status = Command::new(sidecar_path)
            .arg("--image")
            .arg(image_path)
            .arg("--device")
            .arg(device_path)
            .arg("--flash-id")
            .arg(flash_id)
            .arg("--progress")
            .arg(progress_file)
            .status()
            .map_err(|e| format!("failed to run sidecar: {e}"))?;

        if !status.success() {
            return Err("elevation cancelled or sidecar failed".to_string());
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        return Err("unsupported platform".to_string());
    }

    Ok(())
}

/// Check if a file path is in a macOS TCC-protected directory that root can't access.
fn needs_tmp_copy(path: &str) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return false;
    }
    let protected = ["/Downloads", "/Desktop", "/Documents"];
    protected.iter().any(|dir| path.starts_with(&format!("{home}{dir}")))
}

/// Shell-quote a string for safe inclusion in a shell command.
/// Uses single quotes with proper escaping.
#[cfg(target_os = "macos")]
fn shell_quote(s: &str) -> String {
    // Replace single quotes with '\'' (end quote, escaped quote, start quote)
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Read the last WriteResponse from the progress file.
fn read_last_response(progress_path: &str) -> Option<WriteResponse> {
    let file = std::fs::File::open(progress_path).ok()?;
    let reader = BufReader::new(file);
    let mut last = None;

    for line in reader.lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(resp) = serde_json::from_str::<WriteResponse>(&line) {
            last = Some(resp);
        }
    }

    last
}

/// Download progress event emitted to the frontend.
#[derive(Debug, Clone, Serialize)]
struct DownloadProgressEvent {
    bytes_done: u64,
    bytes_total: u64,
    speed_bps: u64,
    eta_secs: Option<u64>,
}

/// Download an image to the local cache, with progress events.
///
/// If the file is already cached and SHA256 matches, returns immediately.
/// Emits "download-progress" events to the frontend.
#[tauri::command]
pub async fn download_image(
    app: tauri::AppHandle,
    url: String,
    sha256: Option<String>,
) -> Result<String, String> {
    let app_handle = app.clone();
    let progress_cb: Box<dyn Fn(DownloadProgress) + Send + Sync> =
        Box::new(move |p: DownloadProgress| {
            let _ = app_handle.emit(
                "download-progress",
                DownloadProgressEvent {
                    bytes_done: p.bytes_done,
                    bytes_total: p.bytes_total,
                    speed_bps: p.speed_bps,
                    eta_secs: p.eta_secs,
                },
            );
        });

    let path = cache::download_and_prepare(
        &url,
        sha256.as_deref(),
        Some(progress_cb),
    )
    .await
    .map_err(|e| e.to_string())?;

    path.to_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "invalid path encoding".to_string())
}

/// Extract a local archive (.gz/.xz/.zip) to an .img file.
///
/// Returns the path to the extracted .img file.
#[tauri::command]
pub async fn extract_image(archive_path: String) -> Result<String, String> {
    let src = PathBuf::from(&archive_path);
    let dst_dir = src
        .parent()
        .ok_or_else(|| "no parent directory".to_string())?;

    let img_path = extract::extract(&src, dst_dir, None)
        .await
        .map_err(|e| e.to_string())?;

    img_path
        .to_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "invalid path encoding".to_string())
}

/// Verify a file's SHA256 hash.
///
/// Returns true if the hash matches.
#[tauri::command]
pub async fn verify_image(image_path: String, expected_sha256: String) -> Result<bool, String> {
    let path = PathBuf::from(&image_path);
    verify::verify_sha256(&path, &expected_sha256, None)
        .await
        .map_err(|e| e.to_string())
}
