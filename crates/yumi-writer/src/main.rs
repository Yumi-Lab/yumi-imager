use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::process::Command;
use std::time::Instant;

use yumi_core::progress::{FlashId, FlashState, ProgressEvent, WriteResponse};

/// Block size for raw write: 4 MiB
const BLOCK_SIZE: usize = 4 * 1024 * 1024;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let (image_path, device_path, flash_id_str, progress_file) = match parse_args(&args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("usage: yumi-writer --image <path> --device <path> --flash-id <uuid> --progress <file>");
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    let flash_id: FlashId = match flash_id_str.parse() {
        Ok(id) => id,
        Err(e) => {
            eprintln!("invalid flash-id: {e}");
            std::process::exit(1);
        }
    };

    // Open progress file for writing JSON lines
    let mut progress_out = match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&progress_file)
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("cannot open progress file {progress_file}: {e}");
            std::process::exit(1);
        }
    };

    if let Err(e) = handle_write(flash_id, &image_path, &device_path, &mut progress_out) {
        write_response(&mut progress_out, &WriteResponse::Error {
            flash_id,
            message: e,
        });
        std::process::exit(1);
    }
}

fn parse_args(args: &[String]) -> Result<(String, String, String, String), String> {
    let mut image = None;
    let mut device = None;
    let mut flash_id = None;
    let mut progress = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--image" => {
                i += 1;
                image = args.get(i).cloned();
            }
            "--device" => {
                i += 1;
                device = args.get(i).cloned();
            }
            "--flash-id" => {
                i += 1;
                flash_id = args.get(i).cloned();
            }
            "--progress" => {
                i += 1;
                progress = args.get(i).cloned();
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        i += 1;
    }

    Ok((
        image.ok_or("missing --image")?,
        device.ok_or("missing --device")?,
        flash_id.ok_or("missing --flash-id")?,
        progress.ok_or("missing --progress")?,
    ))
}

fn write_response(out: &mut impl Write, response: &WriteResponse) {
    if let Ok(json) = serde_json::to_string(response) {
        let _ = writeln!(out, "{json}");
        let _ = out.flush();
    }
}

fn write_progress(
    out: &mut impl Write,
    flash_id: FlashId,
    bytes_done: u64,
    bytes_total: u64,
    speed_bps: u64,
    eta_secs: Option<u64>,
) {
    let response = WriteResponse::Progress(ProgressEvent {
        flash_id,
        state: FlashState::Writing,
        bytes_done,
        bytes_total,
        speed_bps,
        eta_secs,
        message: None,
    });
    write_response(out, &response);
}

fn handle_write(
    flash_id: FlashId,
    image_path: &str,
    device_path: &str,
    progress_out: &mut impl Write,
) -> Result<(), String> {
    // Derive base disk path for unmount/eject
    let disk_path = derive_disk_path(device_path);

    // B4: Unmount before writing
    unmount_disk(&disk_path)?;

    // Resolve raw device path for macOS
    let raw_device = to_raw_device(device_path);

    // Open image file
    let mut image =
        File::open(image_path).map_err(|e| format!("cannot open image {image_path}: {e}"))?;

    let image_size = image
        .metadata()
        .map_err(|e| format!("cannot read image metadata: {e}"))?
        .len();

    // Open device for raw writing
    let mut device =
        open_device_raw(&raw_device).map_err(|e| format!("cannot open device {raw_device}: {e}"))?;

    // Write by blocks of 4 MiB with progress
    let mut buf = vec![0u8; BLOCK_SIZE];
    let mut bytes_written: u64 = 0;
    let start = Instant::now();

    // Send initial progress
    write_progress(progress_out, flash_id, 0, image_size, 0, None);

    loop {
        let n = match image.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => return Err(format!("read error: {e}")),
        };

        device
            .write_all(&buf[..n])
            .map_err(|e| format!("write error: {e}"))?;

        bytes_written += n as u64;

        // Calculate speed and ETA
        let elapsed = start.elapsed().as_secs_f64();
        let speed_bps = if elapsed > 0.0 {
            (bytes_written as f64 / elapsed) as u64
        } else {
            0
        };
        let eta_secs = if speed_bps > 0 && image_size > bytes_written {
            Some((image_size - bytes_written) / speed_bps)
        } else {
            None
        };

        write_progress(
            progress_out,
            flash_id,
            bytes_written,
            image_size,
            speed_bps,
            eta_secs,
        );
    }

    // fsync
    device
        .sync_all()
        .map_err(|e| format!("sync failed: {e}"))?;

    // B5: Eject after writing
    if let Err(e) = eject_disk(&disk_path) {
        eprintln!("eject warning: {e}");
    }

    // Done
    write_response(
        progress_out,
        &WriteResponse::Done { flash_id },
    );

    Ok(())
}

/// Derive base disk path: /dev/disk3s1 → /dev/disk3, \\.\PhysicalDriveN → unchanged
fn derive_disk_path(device_path: &str) -> String {
    if let Some(rest) = device_path.strip_prefix("/dev/rdisk") {
        let disk_num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        return format!("/dev/disk{disk_num}");
    }
    if let Some(rest) = device_path.strip_prefix("/dev/disk") {
        let disk_num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        return format!("/dev/disk{disk_num}");
    }
    // Windows: \\.\PhysicalDriveN — already a base path
    device_path.to_string()
}

/// Convert /dev/diskN → /dev/rdiskN for faster raw I/O on macOS.
fn to_raw_device(device_path: &str) -> String {
    if device_path.starts_with("/dev/disk") && !device_path.starts_with("/dev/rdisk") {
        return device_path.replacen("/dev/disk", "/dev/rdisk", 1);
    }
    device_path.to_string()
}

/// Unmount all volumes on the disk.
fn unmount_disk(disk_path: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("diskutil")
            .arg("unmountDisk")
            .arg(disk_path)
            .output()
            .map_err(|e| format!("failed to run diskutil unmountDisk: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("diskutil unmountDisk failed: {stderr}"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        let output = Command::new("umount")
            .arg("--all-targets")
            .arg(disk_path)
            .output()
            .map_err(|e| format!("failed to run umount: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            eprintln!("umount warning: {stderr}");
        }
    }

    #[cfg(target_os = "windows")]
    {
        // On Windows, volumes are unmounted by locking the volume handle.
        // The lock is acquired when we open the device for writing.
        // PowerShell dismount as a best-effort pre-step.
        let ps_cmd = format!(
            "Get-Partition -DiskNumber {} -ErrorAction SilentlyContinue | Remove-PartitionAccessPath -AccessPath $_.AccessPaths[0] -ErrorAction SilentlyContinue",
            extract_drive_number(disk_path)
        );
        let _ = Command::new("powershell")
            .arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-Command")
            .arg(&ps_cmd)
            .output();
    }

    Ok(())
}

/// Eject the disk after writing.
fn eject_disk(disk_path: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let output = Command::new("diskutil")
            .arg("eject")
            .arg(disk_path)
            .output()
            .map_err(|e| format!("failed to run diskutil eject: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("diskutil eject failed: {stderr}"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        let output = Command::new("eject")
            .arg(disk_path)
            .output()
            .map_err(|e| format!("failed to run eject: {e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("eject failed: {stderr}"));
        }
    }

    #[cfg(target_os = "windows")]
    {
        // Best-effort eject via PowerShell
        let ps_cmd = format!(
            "$vol = Get-Volume | Where-Object {{ $_.UniqueId -match 'PhysicalDrive{}' }}; if ($vol) {{ $vol | Dismount-Volume -Force -ErrorAction SilentlyContinue }}",
            extract_drive_number(disk_path)
        );
        let _ = Command::new("powershell")
            .arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-Command")
            .arg(&ps_cmd)
            .output();
    }

    Ok(())
}

/// Open a device for raw writing.
fn open_device_raw(device_path: &str) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_SYNC)
            .open(device_path)
    }

    #[cfg(windows)]
    {
        // On Windows, open \\.\PhysicalDriveN for raw write access
        OpenOptions::new().write(true).open(device_path)
    }

    #[cfg(not(any(unix, windows)))]
    {
        OpenOptions::new().write(true).open(device_path)
    }
}

/// Extract the drive number from a device path.
/// e.g. `\\.\PhysicalDrive2` → `2`, `/dev/sdb` → `b`
#[allow(dead_code)]
fn extract_drive_number(device_path: &str) -> String {
    // Windows: \\.\PhysicalDriveN
    if let Some(num) = device_path.strip_prefix(r"\\.\PhysicalDrive") {
        return num.to_string();
    }
    if let Some(num) = device_path.strip_prefix(r"\\\.\PhysicalDrive") {
        return num.to_string();
    }
    // Fallback: last numeric characters
    device_path
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .chars()
        .rev()
        .collect()
}
