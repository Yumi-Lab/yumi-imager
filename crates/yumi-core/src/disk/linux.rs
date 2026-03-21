use std::process::Command;

use tracing::{debug, warn};

use crate::error::YumiError;

use super::{apply_safety_filters, DiskBackend, DiskInfo};

pub struct LinuxDiskBackend;

impl DiskBackend for LinuxDiskBackend {
    fn list_removable(&self) -> Result<Vec<DiskInfo>, YumiError> {
        let system_disk = find_system_disk()?;
        debug!("system disk identified: {}", system_disk);

        let output = Command::new("lsblk")
            .arg("-J")
            .arg("-b") // bytes
            .arg("-o")
            .arg("NAME,SIZE,TYPE,RM,MOUNTPOINT,MODEL")
            .output()
            .map_err(|e| YumiError::Io(e))?;

        if !output.status.success() {
            return Err(YumiError::DiskNotFound("lsblk failed".to_string()));
        }

        let json_str = String::from_utf8_lossy(&output.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&json_str)
            .map_err(|e| YumiError::DiskNotFound(format!("failed to parse lsblk JSON: {e}")))?;

        let mut result = Vec::new();

        if let Some(devices) = parsed.get("blockdevices").and_then(|v| v.as_array()) {
            for dev in devices {
                let name = dev.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let dev_type = dev.get("type").and_then(|v| v.as_str()).unwrap_or("");

                // Only consider whole disks
                if dev_type != "disk" {
                    continue;
                }

                // Skip NVMe drives
                if name.contains("nvme") {
                    debug!("skipping {} (NVMe)", name);
                    continue;
                }

                // Skip system disk
                if name == system_disk {
                    debug!("skipping {} (system disk)", name);
                    continue;
                }

                // Check removable flag
                let removable = dev.get("rm").and_then(|v| {
                    v.as_bool().or_else(|| v.as_u64().map(|n| n == 1))
                }).unwrap_or(false);

                if !removable {
                    // Also check if any child partition is mounted on /
                    if has_root_mount(dev) {
                        debug!("skipping {} (has root mount)", name);
                        continue;
                    }
                    debug!("skipping {} (not removable)", name);
                    continue;
                }

                let size_bytes = dev
                    .get("size")
                    .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                    .unwrap_or(0);

                let model = dev
                    .get("model")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());

                let device_path = format!("/dev/{}", name);
                let short_name = name.to_string();

                result.push(DiskInfo {
                    device_path,
                    short_name,
                    size_bytes,
                    model,
                    is_removable: true,
                    size_warning: false,
                });
            }
        }

        Ok(apply_safety_filters(result))
    }
}

/// Find the disk device that contains the root filesystem `/`.
fn find_system_disk() -> Result<String, YumiError> {
    let output = Command::new("findmnt")
        .arg("-n")
        .arg("-o")
        .arg("SOURCE")
        .arg("/")
        .output()
        .map_err(|e| YumiError::Io(e))?;

    if !output.status.success() {
        // Fallback: try lsblk to find root mount
        return find_system_disk_fallback();
    }

    let source = String::from_utf8_lossy(&output.stdout).trim().to_string();
    // e.g. /dev/sda2 -> sda
    if let Some(name) = source.strip_prefix("/dev/") {
        let whole = strip_partition(name);
        return Ok(whole);
    }

    Ok(String::new())
}

/// Fallback to find system disk via lsblk.
fn find_system_disk_fallback() -> Result<String, YumiError> {
    let output = Command::new("lsblk")
        .arg("-n")
        .arg("-o")
        .arg("NAME,MOUNTPOINT")
        .output()
        .map_err(|e| YumiError::Io(e))?;

    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 2 && parts[1] == "/" {
            let name = parts[0].trim_start_matches('├').trim_start_matches('└').trim_start_matches('─');
            return Ok(strip_partition(name));
        }
    }

    warn!("could not identify system disk, defaulting to sda");
    Ok("sda".to_string())
}

/// Strip partition number from device name (e.g. "sda2" -> "sda").
fn strip_partition(name: &str) -> String {
    let trimmed = name.trim_end_matches(|c: char| c.is_ascii_digit());
    // Handle cases like "nvme0n1p2" -> "nvme0n1"
    let trimmed = trimmed.trim_end_matches('p');
    if trimmed.is_empty() {
        name.to_string()
    } else {
        trimmed.to_string()
    }
}

/// Check if any child partition of a device is mounted on `/`.
fn has_root_mount(dev: &serde_json::Value) -> bool {
    if let Some(mount) = dev.get("mountpoint").and_then(|v| v.as_str()) {
        if mount == "/" {
            return true;
        }
    }
    if let Some(children) = dev.get("children").and_then(|v| v.as_array()) {
        for child in children {
            if has_root_mount(child) {
                return true;
            }
        }
    }
    false
}
