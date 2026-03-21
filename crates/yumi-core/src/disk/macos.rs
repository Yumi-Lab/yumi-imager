use std::process::Command;

use plist::Value;
use tracing::{debug, warn};

use crate::error::YumiError;

use super::{apply_safety_filters, DiskBackend, DiskInfo};

pub struct MacOsDiskBackend;

impl DiskBackend for MacOsDiskBackend {
    fn list_removable(&self) -> Result<Vec<DiskInfo>, YumiError> {
        let system_disk = find_system_disk()?;
        debug!("system disk identified: {}", system_disk);

        let output = Command::new("diskutil")
            .arg("list")
            .arg("-plist")
            .output()
            .map_err(YumiError::Io)?;

        if !output.status.success() {
            return Err(YumiError::DiskNotFound(
                "diskutil list failed".to_string(),
            ));
        }

        let plist_value: Value =
            plist::from_bytes(&output.stdout).map_err(|e| {
                YumiError::DiskNotFound(format!("failed to parse diskutil plist: {e}"))
            })?;

        let all_disks = extract_whole_disks(&plist_value);
        let mut result = Vec::new();

        for disk_id in &all_disks {
            // Always skip disk0 (internal system disk)
            if disk_id == "disk0" {
                debug!("skipping disk0 (always system)");
                continue;
            }

            // Skip the disk that contains the root filesystem
            if *disk_id == system_disk {
                debug!("skipping {} (system disk)", disk_id);
                continue;
            }

            // Get detailed info for this disk
            match get_disk_info(disk_id) {
                Ok(Some(info)) => {
                    if info.is_removable {
                        result.push(info);
                    } else {
                        debug!("skipping {} (not removable)", disk_id);
                    }
                }
                Ok(None) => {
                    debug!("skipping {} (no info available)", disk_id);
                }
                Err(e) => {
                    warn!("failed to get info for {}: {}", disk_id, e);
                }
            }
        }

        Ok(apply_safety_filters(result))
    }
}

/// Find the disk device that contains the root filesystem `/`.
/// Uses `diskutil info -plist /` to resolve dynamically.
fn find_system_disk() -> Result<String, YumiError> {
    let output = Command::new("diskutil")
        .arg("info")
        .arg("-plist")
        .arg("/")
        .output()
        .map_err(YumiError::Io)?;

    if !output.status.success() {
        return Err(YumiError::SystemDiskTargeted(
            "cannot identify system disk".to_string(),
        ));
    }

    let plist_value: Value =
        plist::from_bytes(&output.stdout).map_err(|e| {
            YumiError::SystemDiskTargeted(format!("failed to parse system disk plist: {e}"))
        })?;

    // Extract the parent whole disk identifier (e.g. "disk0" from "disk0s1")
    if let Some(dict) = plist_value.as_dictionary() {
        if let Some(parent) = dict.get("ParentWholeDisk").and_then(|v| v.as_string()) {
            return Ok(parent.to_string());
        }
        // Fallback: use DeviceIdentifier and strip partition suffix
        if let Some(dev_id) = dict.get("DeviceIdentifier").and_then(|v| v.as_string()) {
            let whole = strip_partition_suffix(dev_id);
            return Ok(whole);
        }
    }

    // Ultimate fallback — assume disk0 is system
    Ok("disk0".to_string())
}

/// Strip partition suffix from a disk identifier (e.g. "disk0s2" -> "disk0").
/// macOS partition format: diskNsM where N is the disk number and M is the partition.
fn strip_partition_suffix(dev_id: &str) -> String {
    // Find the last 's' followed by digits — that's the partition separator
    if let Some(pos) = dev_id.rfind('s') {
        if pos > 0
            && pos + 1 < dev_id.len()
            && dev_id[pos + 1..].chars().all(|c| c.is_ascii_digit())
            && dev_id[..pos].ends_with(|c: char| c.is_ascii_digit())
        {
            return dev_id[..pos].to_string();
        }
    }
    dev_id.to_string()
}

/// Extract the list of whole disk identifiers from diskutil list -plist output.
fn extract_whole_disks(plist_value: &Value) -> Vec<String> {
    let mut disks = Vec::new();

    if let Some(dict) = plist_value.as_dictionary() {
        if let Some(whole_disks) = dict.get("WholeDisks").and_then(|v| v.as_array()) {
            for disk in whole_disks {
                if let Some(name) = disk.as_string() {
                    disks.push(name.to_string());
                }
            }
        }
    }

    disks
}

/// Get detailed info for a specific disk using `diskutil info -plist diskN`.
fn get_disk_info(disk_id: &str) -> Result<Option<DiskInfo>, YumiError> {
    let output = Command::new("diskutil")
        .arg("info")
        .arg("-plist")
        .arg(disk_id)
        .output()
        .map_err(YumiError::Io)?;

    if !output.status.success() {
        return Ok(None);
    }

    let plist_value: Value = plist::from_bytes(&output.stdout)
        .map_err(|e| YumiError::DiskNotFound(format!("failed to parse disk info plist: {e}")))?;

    let dict = match plist_value.as_dictionary() {
        Some(d) => d,
        None => return Ok(None),
    };

    // Check removability: RemovableMedia OR USB/SD protocol
    let removable_media = dict
        .get("RemovableMedia")
        .and_then(|v| v.as_boolean())
        .unwrap_or(false);

    let protocol = dict
        .get("DeviceProtocol")
        .and_then(|v| v.as_string())
        .unwrap_or("");

    let is_usb_or_sd = protocol.eq_ignore_ascii_case("USB")
        || protocol.eq_ignore_ascii_case("Secure Digital");

    let is_removable = removable_media || is_usb_or_sd;

    // Size in bytes
    let size_bytes = dict
        .get("TotalSize")
        .and_then(|v| v.as_unsigned_integer())
        .or_else(|| dict.get("Size").and_then(|v| v.as_unsigned_integer()))
        .unwrap_or(0);

    // Model
    let model = dict
        .get("MediaName")
        .and_then(|v| v.as_string())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let device_path = format!("/dev/{}", disk_id);
    let short_name = disk_id.to_string();

    Ok(Some(DiskInfo {
        device_path,
        short_name,
        size_bytes,
        model,
        is_removable,
        size_warning: false, // Set by apply_safety_filters
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_partition_suffix() {
        assert_eq!(strip_partition_suffix("disk0s2"), "disk0");
        assert_eq!(strip_partition_suffix("disk1s1"), "disk1");
        assert_eq!(strip_partition_suffix("disk2"), "disk2");
        assert_eq!(strip_partition_suffix("disk0"), "disk0");
    }
}
