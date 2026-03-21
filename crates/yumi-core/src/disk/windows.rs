use std::process::Command;

use crate::error::YumiError;

use super::{apply_safety_filters, DiskBackend, DiskInfo};

pub struct WindowsDiskBackend;

impl DiskBackend for WindowsDiskBackend {
    fn list_removable(&self) -> Result<Vec<DiskInfo>, YumiError> {
        let system_disk = find_system_disk()?;

        let output = Command::new("powershell")
            .arg("-NoProfile")
            .arg("-NonInteractive")
            .arg("-Command")
            .arg(
                r#"Get-CimInstance Win32_DiskDrive | Select-Object DeviceID,Index,Size,Model,MediaType,InterfaceType,PNPDeviceID | ConvertTo-Json -Compress"#,
            )
            .output()
            .map_err(|e| YumiError::DiskNotFound(format!("failed to run powershell: {e}")))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(YumiError::DiskNotFound(format!(
                "WMI query failed: {stderr}"
            )));
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stdout_trimmed = stdout.trim();

        if stdout_trimmed.is_empty() || stdout_trimmed == "null" {
            return Ok(Vec::new());
        }

        let disks = parse_wmi_output(stdout_trimmed, &system_disk)?;
        Ok(apply_safety_filters(disks))
    }
}

/// Find the physical disk index that hosts the system drive (C:\).
fn find_system_disk() -> Result<String, YumiError> {
    // Query: C: drive → partition → physical disk
    let output = Command::new("powershell")
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-Command")
        .arg(
            r#"$part = Get-CimAssociatedInstance -InputObject (Get-CimInstance -ClassName Win32_LogicalDisk -Filter "DeviceID='C:'") -ResultClassName Win32_DiskPartition; $disk = Get-CimAssociatedInstance -InputObject $part -ResultClassName Win32_DiskDrive; $disk.DeviceID"#,
        )
        .output()
        .map_err(|e| YumiError::DiskNotFound(format!("failed to resolve system disk: {e}")))?;

    let device_id = String::from_utf8_lossy(&output.stdout).trim().to_string();

    if device_id.is_empty() {
        // Fallback: assume PhysicalDrive0
        Ok(r"\\.\PhysicalDrive0".to_string())
    } else {
        Ok(device_id)
    }
}

/// Parse the JSON output from Get-CimInstance Win32_DiskDrive.
fn parse_wmi_output(json_str: &str, system_disk: &str) -> Result<Vec<DiskInfo>, YumiError> {
    // PowerShell returns a single object (not array) when only one disk
    let entries: Vec<serde_json::Value> = if json_str.starts_with('[') {
        serde_json::from_str(json_str)
            .map_err(|e| YumiError::DiskNotFound(format!("failed to parse WMI JSON: {e}")))?
    } else {
        let single: serde_json::Value = serde_json::from_str(json_str)
            .map_err(|e| YumiError::DiskNotFound(format!("failed to parse WMI JSON: {e}")))?;
        vec![single]
    };

    let mut disks = Vec::new();

    for entry in &entries {
        let device_id = entry["DeviceID"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let index = entry["Index"].as_u64().unwrap_or(0);
        let size = entry["Size"].as_u64().unwrap_or(0);
        let model = entry["Model"].as_str().map(|s| s.to_string());
        let media_type = entry["MediaType"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase();
        let interface_type = entry["InterfaceType"]
            .as_str()
            .unwrap_or_default()
            .to_lowercase();
        let pnp_device_id = entry["PNPDeviceID"]
            .as_str()
            .unwrap_or_default()
            .to_uppercase();

        // Skip the system disk
        if device_id == system_disk {
            continue;
        }

        // Exclude NVMe drives
        if interface_type.contains("nvme") || pnp_device_id.contains("NVME") {
            continue;
        }

        // Only include removable media or USB-connected drives
        let is_removable = media_type.contains("removable")
            || interface_type == "usb"
            || pnp_device_id.contains("USBSTOR")
            || pnp_device_id.contains("USB");

        if !is_removable {
            continue;
        }

        let short_name = format!("PhysicalDrive{index}");

        disks.push(DiskInfo {
            device_path: device_id,
            short_name,
            size_bytes: size,
            model,
            is_removable: true,
            size_warning: false,
        });
    }

    Ok(disks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_wmi_single_disk() {
        let json = r#"{"DeviceID":"\\\\.\\PhysicalDrive1","Index":1,"Size":31914983424,"Model":"SD Card Reader","MediaType":"Removable Media","InterfaceType":"USB","PNPDeviceID":"USBSTOR\\DISK"}"#;
        let disks = parse_wmi_output(json, r"\\.\PhysicalDrive0").unwrap();
        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].short_name, "PhysicalDrive1");
        assert_eq!(disks[0].size_bytes, 31914983424);
        assert!(disks[0].is_removable);
    }

    #[test]
    fn test_parse_wmi_excludes_system() {
        let json = r#"{"DeviceID":"\\\\.\\PhysicalDrive0","Index":0,"Size":512110190592,"Model":"NVMe SSD","MediaType":"Fixed hard disk media","InterfaceType":"SCSI","PNPDeviceID":"SCSI\\DISK"}"#;
        let disks = parse_wmi_output(json, r"\\.\PhysicalDrive0").unwrap();
        assert!(disks.is_empty());
    }

    #[test]
    fn test_parse_wmi_excludes_nvme() {
        let json = r#"{"DeviceID":"\\\\.\\PhysicalDrive1","Index":1,"Size":512110190592,"Model":"NVMe SSD","MediaType":"Fixed hard disk media","InterfaceType":"NVMe","PNPDeviceID":"NVME\\DISK"}"#;
        let disks = parse_wmi_output(json, r"\\.\PhysicalDrive0").unwrap();
        assert!(disks.is_empty());
    }

    #[test]
    fn test_parse_wmi_array() {
        let json = r#"[{"DeviceID":"\\\\.\\PhysicalDrive0","Index":0,"Size":512110190592,"Model":"System SSD","MediaType":"Fixed hard disk media","InterfaceType":"NVMe","PNPDeviceID":"NVME\\DISK"},{"DeviceID":"\\\\.\\PhysicalDrive2","Index":2,"Size":15728640000,"Model":"USB Flash Drive","MediaType":"Removable Media","InterfaceType":"USB","PNPDeviceID":"USBSTOR\\DISK"}]"#;
        let disks = parse_wmi_output(json, r"\\.\PhysicalDrive0").unwrap();
        assert_eq!(disks.len(), 1);
        assert_eq!(disks[0].short_name, "PhysicalDrive2");
    }
}
