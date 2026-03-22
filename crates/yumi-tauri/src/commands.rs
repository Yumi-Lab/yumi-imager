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

/// Cancel all running dd processes.
#[tauri::command]
pub fn cancel_flash() {
    #[cfg(unix)]
    {
        let askpass_path = std::env::temp_dir().join("yumi-askpass.sh");
        let _ = Command::new("sudo")
            .env("SUDO_ASKPASS", askpass_path.to_str().unwrap_or(""))
            .arg("-A")
            .arg("killall")
            .arg("dd")
            .output();
    }
}

/// Cancel dd for a specific device by finding its PID via lsof.
#[tauri::command]
pub fn cancel_flash_device(device_path: String) {
    #[cfg(unix)]
    {
        let askpass_path = std::env::temp_dir().join("yumi-askpass.sh");
        // Find PID of dd writing to this device (or its raw variant)
        let raw_device = if device_path.starts_with("/dev/disk") {
            device_path.replacen("/dev/disk", "/dev/rdisk", 1)
        } else {
            device_path.clone()
        };
        // lsof to find the dd process using this device
        if let Ok(output) = Command::new("sudo")
            .env("SUDO_ASKPASS", askpass_path.to_str().unwrap_or(""))
            .arg("-A")
            .arg("lsof")
            .arg("-t")
            .arg(&raw_device)
            .output()
        {
            let pids = String::from_utf8_lossy(&output.stdout);
            for pid in pids.lines() {
                let pid = pid.trim();
                if !pid.is_empty() {
                    let _ = Command::new("sudo")
                        .env("SUDO_ASKPASS", askpass_path.to_str().unwrap_or(""))
                        .arg("-A")
                        .arg("kill")
                        .arg(pid)
                        .output();
                }
            }
        }
    }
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
    let app_handle = app.clone();

    let result = tokio::task::spawn_blocking(move || {
        run_elevated_sidecar(&sidecar, &img_path, &device_path, &flash_id_str, &progress, &app_handle)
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
#[allow(dead_code)]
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
#[allow(dead_code, unused_variables)]
fn run_elevated_sidecar(
    sidecar_path: &str,
    image_path: &str,
    device_path: &str,
    flash_id: &str,
    progress_file: &str,
    app: &tauri::AppHandle,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let _ = sidecar_path; // not used on macOS — using dd directly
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

        // Get image file size for progress calculation
        let image_size = std::fs::metadata(image_path)
            .map(|m| m.len())
            .unwrap_or(0);

        // Create an askpass script that prompts for password via native macOS dialog
        let askpass_path = std::env::temp_dir().join("yumi-askpass.sh");
        std::fs::write(&askpass_path, "#!/bin/sh\nosascript -e 'display dialog \"Yumi Imager requires admin access to write to the SD card.\" & return & return & \"Password:\" default answer \"\" with hidden answer with icon caution with title \"Yumi Imager\"' -e 'text returned of result' 2>/dev/null\n")
            .map_err(|e| format!("cannot create askpass: {e}"))?;
        let _ = Command::new("chmod").arg("+x").arg(&askpass_path).status();

        // Emit preparing state
        let _ = app.emit("download-progress", DownloadProgressEvent {
            device: Some(device_path.to_string()),
            state: Some("preparing".into()),
            bytes_done: 0,
            bytes_total: 0,
            speed_bps: 0,
            eta_secs: None,
        });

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

        // Spawn dd with sudo — capture stderr for progress parsing
        use std::process::Stdio;

        let mut child = Command::new("sudo")
            .env("SUDO_ASKPASS", askpass_path.to_str().unwrap_or(""))
            .arg("-A")
            .arg("dd")
            .arg(format!("if={image_path}"))
            .arg(format!("of={raw_device}"))
            .arg("bs=4m")
            .current_dir("/tmp")
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("sudo dd spawn failed: {e}"))?;

        // Spawn a thread to poll dd progress via pgrep + SIGINFO every 2s
        let askpass_for_signal = askpass_path.clone();
        let app_for_write = app.clone();
        let image_size_for_thread = image_size;
        let child_id = child.id();

        let signal_handle = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let start = std::time::Instant::now();
            loop {
                // Find dd PID via pgrep (any dd process running as root)
                let pgrep = Command::new("pgrep").arg("-x").arg("dd").output();
                if let Ok(out) = pgrep {
                    let pids = String::from_utf8_lossy(&out.stdout);
                    for pid in pids.lines() {
                        let pid = pid.trim();
                        if !pid.is_empty() {
                            // Send SIGINFO — dd will output progress to stderr
                            let _ = Command::new("sudo")
                                .env("SUDO_ASKPASS", askpass_for_signal.to_str().unwrap_or(""))
                                .arg("-A").arg("kill").arg("-INFO").arg(pid)
                                .output();
                        }
                    }
                }
                // Check if sudo (our child) is still running
                let check = Command::new("kill").arg("-0").arg(child_id.to_string()).output();
                if check.map(|o| !o.status.success()).unwrap_or(true) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });

        // Read stderr and parse dd progress lines
        let stderr = child.stderr.take();
        let app_for_progress = app.clone();

        let mut stderr_lines: Vec<String> = Vec::new();
        if let Some(stderr) = stderr {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                if line.contains("bytes transferred") {
                    // Parse: "1234567890 bytes transferred in 12.345 secs (123456789 bytes/sec)"
                    let bytes_written = line.split_whitespace().next()
                        .and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                    let speed = line.split('(').nth(1)
                        .and_then(|s| s.split_whitespace().next())
                        .and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
                    let eta = if speed > 0 && image_size > bytes_written {
                        Some(image_size.saturating_sub(bytes_written) / speed)
                    } else { None };

                    let _ = app_for_progress.emit("download-progress", DownloadProgressEvent {
                        device: Some(device_path.to_string()),
                        state: Some("writing".into()),
                        bytes_done: bytes_written,
                        bytes_total: image_size,
                        speed_bps: speed,
                        eta_secs: eta,
                    });
                }
                stderr_lines.push(line);
            }
        }

        let status = child.wait().map_err(|e| format!("dd wait failed: {e}"))?;
        let _ = signal_handle.join();

        if !status.success() {
            let _ = std::fs::remove_file(&askpass_path);
            let err = stderr_lines.iter()
                .filter(|l| !l.contains("records") && !l.contains("bytes transferred"))
                .cloned().collect::<Vec<_>>().join("; ");
            return Err(format!("dd failed: {}", if err.is_empty() { "unknown error".into() } else { err }));
        }

        // === VERIFY: read back from device and compare SHA256 ===

        use sha2::{Sha256, Digest};
        use std::io::Read as _;

        // Hash source image with progress
        let source_hash = {
            let mut file = std::fs::File::open(image_path)
                .map_err(|e| format!("cannot open source for verify: {e}"))?;
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 4 * 1024 * 1024];
            let mut done: u64 = 0;
            let start = std::time::Instant::now();
            loop {
                let n = file.read(&mut buf).map_err(|e| format!("read error: {e}"))?;
                if n == 0 { break; }
                hasher.update(&buf[..n]);
                done += n as u64;
                let elapsed = start.elapsed().as_secs_f64();
                let speed = if elapsed > 0.0 { (done as f64 / elapsed) as u64 } else { 0 };
                let eta = if speed > 0 { Some((image_size * 2).saturating_sub(done) / speed) } else { None };
                let _ = app.emit("download-progress", DownloadProgressEvent {
                    device: Some(device_path.to_string()),
                    state: Some("verifying".into()),
                    bytes_done: done,
                    bytes_total: image_size * 2,
                    speed_bps: speed,
                    eta_secs: eta,
                });
            }
            format!("{:x}", hasher.finalize())
        };

        // Hash device readback with progress — stream via sudo dd piped to our process
        let device_hash = {
            let block_count = (image_size + 4 * 1024 * 1024 - 1) / (4 * 1024 * 1024);
            let mut dd_read = Command::new("sudo")
                .env("SUDO_ASKPASS", askpass_path.to_str().unwrap_or(""))
                .arg("-A").arg("dd")
                .arg(format!("if={raw_device}"))
                .arg("bs=4m")
                .arg(format!("count={block_count}"))
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null())
                .current_dir("/tmp")
                .spawn()
                .map_err(|e| format!("verify read spawn: {e}"))?;

            let stdout = dd_read.stdout.take()
                .ok_or_else(|| "no stdout from dd read".to_string())?;
            let mut reader = BufReader::new(stdout);
            let mut hasher = Sha256::new();
            let mut buf = vec![0u8; 4 * 1024 * 1024];
            let mut done: u64 = 0;
            let start = std::time::Instant::now();
            loop {
                let n = reader.read(&mut buf).map_err(|e| format!("device read error: {e}"))?;
                if n == 0 { break; }
                let take = std::cmp::min(n as u64, image_size.saturating_sub(done)) as usize;
                hasher.update(&buf[..take]);
                done += n as u64;
                let elapsed = start.elapsed().as_secs_f64();
                let speed = if elapsed > 0.0 { (done as f64 / elapsed) as u64 } else { 0 };
                let eta = if speed > 0 && image_size > done { Some(image_size.saturating_sub(done) / speed) } else { None };
                let _ = app.emit("download-progress", DownloadProgressEvent {
                    device: Some(device_path.to_string()),
                    state: Some("verifying".into()),
                    bytes_done: image_size + std::cmp::min(done, image_size),
                    bytes_total: image_size * 2,
                    speed_bps: speed,
                    eta_secs: eta,
                });
                if done >= image_size { break; }
            }
            let _ = dd_read.wait();
            format!("{:x}", hasher.finalize())
        };

        // Clean up askpass
        let _ = std::fs::remove_file(&askpass_path);

        if source_hash != device_hash {
            return Err(format!("verification failed: hashes don't match (source={}, device={})", &source_hash[..12], &device_hash[..12]));
        }

        // Eject disk
        let _ = Command::new("diskutil").arg("eject").arg(&base_disk).output();

        // Write success to progress file
        let progress_response = WriteResponse::Done { flash_id: flash_id.parse().unwrap_or_default() };
        if let Ok(json) = serde_json::to_string(&progress_response) {
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(progress_file)
                .and_then(|mut f| {
                    use std::io::Write;
                    writeln!(f, "{json}")
                });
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
#[allow(dead_code)]
fn needs_tmp_copy(path: &str) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let home = std::env::var("HOME").unwrap_or_default();
    if home.is_empty() {
        return false;
    }
    let protected = ["/Downloads", "/Desktop", "/Documents", "/Library/Caches"];
    protected.iter().any(|dir| path.starts_with(&format!("{home}{dir}")))
}


/// Read the last WriteResponse from the progress file.
#[allow(dead_code)]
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
    #[serde(skip_serializing_if = "Option::is_none")]
    device: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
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
                    device: None,
                    state: Some("downloading".into()),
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
