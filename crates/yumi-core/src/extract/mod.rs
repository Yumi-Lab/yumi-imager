mod gzip;
mod xz;
mod zip_extract;

use std::path::Path;

use crate::error::YumiError;

/// Callback for extraction progress: (bytes_processed, total_bytes_estimate).
/// total may be 0 if unknown.
pub type ProgressCallback = Box<dyn Fn(u64, u64) + Send + Sync>;

/// Supported archive formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Gzip,
    Xz,
    Zip,
    RawImg,
}

impl ArchiveFormat {
    /// Detect format from file extension.
    pub fn from_path(path: &Path) -> Result<Self, YumiError> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_lowercase();

        if name.ends_with(".img.gz") || name.ends_with(".gz") {
            Ok(Self::Gzip)
        } else if name.ends_with(".img.xz") || name.ends_with(".xz") {
            Ok(Self::Xz)
        } else if name.ends_with(".zip") {
            Ok(Self::Zip)
        } else if name.ends_with(".img") {
            Ok(Self::RawImg)
        } else {
            Err(YumiError::UnsupportedFormat(name))
        }
    }
}

/// Extract an archive to a destination .img file.
///
/// For .gz/.xz: streaming decompression (low memory).
/// For .zip: extract the first .img file found.
/// For .img: no-op copy.
///
/// Returns the path to the extracted .img file.
pub async fn extract(
    src: &Path,
    dst_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<std::path::PathBuf, YumiError> {
    let format = ArchiveFormat::from_path(src)?;

    match format {
        ArchiveFormat::Gzip => gzip::extract_gzip(src, dst_dir, progress).await,
        ArchiveFormat::Xz => xz::extract_xz(src, dst_dir, progress).await,
        ArchiveFormat::Zip => zip_extract::extract_zip(src, dst_dir, progress).await,
        ArchiveFormat::RawImg => {
            // Raw .img — just return the path directly, no extraction needed
            Ok(src.to_path_buf())
        }
    }
}

/// Determine the output .img filename from an archive path.
/// e.g. "retro-mi.img.gz" → "retro-mi.img"
fn img_name_from_archive(src: &Path) -> String {
    let stem = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("image");

    if stem.ends_with(".img.gz") || stem.ends_with(".img.xz") {
        stem.trim_end_matches(".gz")
            .trim_end_matches(".xz")
            .to_string()
    } else if stem.ends_with(".gz") {
        format!("{}.img", stem.trim_end_matches(".gz"))
    } else if stem.ends_with(".xz") {
        format!("{}.img", stem.trim_end_matches(".xz"))
    } else if stem.ends_with(".zip") {
        // Will be determined by contents
        stem.trim_end_matches(".zip").to_string()
    } else {
        stem.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_detection() {
        assert_eq!(
            ArchiveFormat::from_path(Path::new("retro.img.gz")).unwrap(),
            ArchiveFormat::Gzip
        );
        assert_eq!(
            ArchiveFormat::from_path(Path::new("yumios.img.xz")).unwrap(),
            ArchiveFormat::Xz
        );
        assert_eq!(
            ArchiveFormat::from_path(Path::new("armbian.zip")).unwrap(),
            ArchiveFormat::Zip
        );
        assert_eq!(
            ArchiveFormat::from_path(Path::new("custom.img")).unwrap(),
            ArchiveFormat::RawImg
        );
        assert!(ArchiveFormat::from_path(Path::new("file.tar")).is_err());
    }

    #[test]
    fn test_img_name() {
        assert_eq!(
            img_name_from_archive(Path::new("retro.img.gz")),
            "retro.img"
        );
        assert_eq!(
            img_name_from_archive(Path::new("yumios.img.xz")),
            "yumios.img"
        );
    }
}
