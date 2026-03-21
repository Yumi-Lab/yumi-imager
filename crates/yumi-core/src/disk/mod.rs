use serde::{Deserialize, Serialize};

use crate::error::YumiError;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

/// Maximum disk size allowed for flashing (512 GB).
const MAX_DISK_SIZE_BYTES: u64 = 512 * 1024 * 1024 * 1024;

/// Threshold above which a warning is emitted (128 GB).
const WARN_DISK_SIZE_BYTES: u64 = 128 * 1024 * 1024 * 1024;

/// Information about a detected removable disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    /// Full device path (e.g. /dev/disk2, /dev/sdb, \\.\PhysicalDrive1).
    pub device_path: String,
    /// Short display name (e.g. "disk2", "sdb", "PhysicalDrive1").
    pub short_name: String,
    /// Total size in bytes.
    pub size_bytes: u64,
    /// Disk model string, if available.
    pub model: Option<String>,
    /// Whether the disk is removable media.
    pub is_removable: bool,
    /// Whether a size warning should be shown (> 128 GB).
    pub size_warning: bool,
}

/// Trait for platform-specific disk detection.
pub trait DiskBackend {
    /// List all removable disks suitable for flashing.
    ///
    /// Must exclude:
    /// - The system disk (containing `/` or `C:\`)
    /// - NVMe drives
    /// - Disks larger than 512 GB
    fn list_removable(&self) -> Result<Vec<DiskInfo>, YumiError>;
}

/// Create the platform-specific disk backend.
pub fn create_backend() -> Box<dyn DiskBackend + Send + Sync> {
    #[cfg(target_os = "macos")]
    {
        Box::new(macos::MacOsDiskBackend)
    }
    #[cfg(target_os = "linux")]
    {
        Box::new(linux::LinuxDiskBackend)
    }
    #[cfg(target_os = "windows")]
    {
        Box::new(windows::WindowsDiskBackend)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        compile_error!("Unsupported platform for disk detection");
    }
}

/// Apply common safety filters to a list of detected disks.
///
/// - Rejects disks > 512 GB
/// - Excludes NVMe devices
/// - Sets size_warning flag for disks > 128 GB
pub fn apply_safety_filters(disks: Vec<DiskInfo>) -> Vec<DiskInfo> {
    disks
        .into_iter()
        // Exclude NVMe drives
        .filter(|d| !d.device_path.contains("nvme"))
        // Exclude disks > 512 GB
        .filter(|d| d.size_bytes <= MAX_DISK_SIZE_BYTES)
        .map(|mut d| {
            d.size_warning = d.size_bytes > WARN_DISK_SIZE_BYTES;
            d
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rejects_disk_over_512gb() {
        let disks = vec![DiskInfo {
            device_path: "/dev/sdb".into(),
            short_name: "sdb".into(),
            size_bytes: 600 * 1024 * 1024 * 1024, // 600 GB
            model: Some("Big Drive".into()),
            is_removable: true,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert!(filtered.is_empty(), "Disk > 512 GB must be rejected");
    }

    #[test]
    fn test_accepts_disk_under_512gb() {
        let disks = vec![DiskInfo {
            device_path: "/dev/sdb".into(),
            short_name: "sdb".into(),
            size_bytes: 32 * 1024 * 1024 * 1024, // 32 GB
            model: Some("SD Card".into()),
            is_removable: true,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert_eq!(filtered.len(), 1);
        assert!(!filtered[0].size_warning);
    }

    #[test]
    fn test_warns_disk_over_128gb() {
        let disks = vec![DiskInfo {
            device_path: "/dev/sdb".into(),
            short_name: "sdb".into(),
            size_bytes: 256 * 1024 * 1024 * 1024, // 256 GB
            model: Some("Large SD".into()),
            is_removable: true,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert_eq!(filtered.len(), 1);
        assert!(filtered[0].size_warning, "Disk > 128 GB must have warning");
    }

    #[test]
    fn test_excludes_nvme() {
        let disks = vec![DiskInfo {
            device_path: "/dev/nvme0n1".into(),
            short_name: "nvme0n1".into(),
            size_bytes: 256 * 1024 * 1024 * 1024,
            model: Some("NVMe SSD".into()),
            is_removable: false,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert!(filtered.is_empty(), "NVMe drives must be excluded");
    }

    #[test]
    fn test_exact_512gb_boundary_accepted() {
        let disks = vec![DiskInfo {
            device_path: "/dev/sdc".into(),
            short_name: "sdc".into(),
            size_bytes: 512 * 1024 * 1024 * 1024, // exactly 512 GB
            model: Some("USB HDD".into()),
            is_removable: true,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert_eq!(filtered.len(), 1, "exactly 512 GB should be accepted");
        assert!(filtered[0].size_warning);
    }

    #[test]
    fn test_exact_128gb_boundary_no_warning() {
        let disks = vec![DiskInfo {
            device_path: "/dev/sdc".into(),
            short_name: "sdc".into(),
            size_bytes: 128 * 1024 * 1024 * 1024, // exactly 128 GB
            model: Some("SD Card".into()),
            is_removable: true,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert_eq!(filtered.len(), 1);
        assert!(!filtered[0].size_warning, "exactly 128 GB should NOT warn");
    }

    #[test]
    fn test_windows_nvme_path_excluded() {
        let disks = vec![DiskInfo {
            device_path: r"\\.\nvme0".into(),
            short_name: "nvme0".into(),
            size_bytes: 256 * 1024 * 1024 * 1024,
            model: Some("NVMe Drive".into()),
            is_removable: false,
            size_warning: false,
        }];
        let filtered = apply_safety_filters(disks);
        assert!(filtered.is_empty());
    }

    #[test]
    fn test_multiple_disks_mixed() {
        let disks = vec![
            DiskInfo {
                device_path: "/dev/sda".into(),
                short_name: "sda".into(),
                size_bytes: 16 * 1024 * 1024 * 1024,
                model: Some("USB SD".into()),
                is_removable: true,
                size_warning: false,
            },
            DiskInfo {
                device_path: "/dev/nvme0n1".into(),
                short_name: "nvme0n1".into(),
                size_bytes: 500 * 1024 * 1024 * 1024,
                model: Some("System SSD".into()),
                is_removable: false,
                size_warning: false,
            },
            DiskInfo {
                device_path: "/dev/sdb".into(),
                short_name: "sdb".into(),
                size_bytes: 1024 * 1024 * 1024 * 1024, // 1 TB
                model: Some("External HDD".into()),
                is_removable: true,
                size_warning: false,
            },
        ];
        let filtered = apply_safety_filters(disks);
        // Only the 16 GB USB SD should pass (NVMe excluded, 1TB too large)
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].short_name, "sda");
    }
}
