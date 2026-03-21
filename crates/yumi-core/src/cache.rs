use std::path::{Path, PathBuf};

use tokio::sync::Mutex;

use crate::download::{self, DownloadProgress, DownloadProgressCallback};
use crate::error::YumiError;
use crate::extract::ArchiveFormat;
use crate::verify;

/// Global download lock to prevent concurrent downloads of the same file.
static DOWNLOAD_LOCK: Mutex<()> = Mutex::const_new(());

/// Get the cache directory for Yumi Imager.
///
/// Uses the OS-standard cache directory:
/// - macOS: ~/Library/Caches/yumi-imager
/// - Linux: ~/.cache/yumi-imager
/// - Windows: %LOCALAPPDATA%/yumi-imager/cache
pub fn cache_dir() -> Result<PathBuf, YumiError> {
    let base = dirs::cache_dir().ok_or_else(|| {
        YumiError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "cannot determine cache directory",
        ))
    })?;
    Ok(base.join("yumi-imager"))
}

/// Ensure the cache directory exists.
pub async fn ensure_cache_dir() -> Result<PathBuf, YumiError> {
    let dir = cache_dir()?;
    tokio::fs::create_dir_all(&dir).await?;
    Ok(dir)
}

/// Get the cached file path for a given URL.
///
/// Uses a sanitized filename derived from the URL.
fn cached_path_for_url(url: &str) -> Result<PathBuf, YumiError> {
    let dir = cache_dir()?;

    // Use the last path segment of the URL as filename
    let filename = url
        .rsplit('/')
        .next()
        .unwrap_or("download")
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect::<String>();

    Ok(dir.join(filename))
}

/// Download an image with cache support.
///
/// If the file already exists in cache and its SHA256 matches, skip the download.
/// Otherwise, download and verify.
///
/// Returns the path to the cached file (archive or raw .img).
pub async fn download_cached(
    url: &str,
    expected_sha256: Option<&str>,
    progress: Option<DownloadProgressCallback>,
) -> Result<PathBuf, YumiError> {
    ensure_cache_dir().await?;
    let cached = cached_path_for_url(url)?;

    // Check if already cached and valid
    if cached.exists() {
        if let Some(expected) = expected_sha256 {
            tracing::info!("cache hit: {}, verifying SHA256...", cached.display());
            match verify::verify_sha256(&cached, expected, None).await {
                Ok(_) => {
                    tracing::info!("cache valid: {}", cached.display());
                    return Ok(cached);
                }
                Err(_) => {
                    tracing::warn!("cache corrupted, re-downloading: {}", cached.display());
                    let _ = tokio::fs::remove_file(&cached).await;
                }
            }
        } else {
            // No SHA256 to verify — trust the cached file
            tracing::info!("cache hit (no sha256): {}", cached.display());
            return Ok(cached);
        }
    }

    // Acquire download lock to prevent concurrent downloads
    let _lock = DOWNLOAD_LOCK.lock().await;

    // Double-check after acquiring lock (another task may have completed the download)
    if cached.exists() {
        if let Some(expected) = expected_sha256 {
            if verify::verify_sha256(&cached, expected, None).await.is_ok() {
                return Ok(cached);
            }
        } else {
            return Ok(cached);
        }
    }

    // Download
    download::download(url, &cached, progress).await?;

    // Verify if SHA256 provided
    if let Some(expected) = expected_sha256 {
        verify::verify_sha256(&cached, expected, None).await?;
    }

    Ok(cached)
}

/// Download and extract an image with cache support.
///
/// For streamable formats (.gz/.xz): pipes HTTP → decompress → .img file directly.
/// For .zip: downloads first, then extracts.
/// For .img: direct download.
///
/// Returns the path to the final .img file in cache.
#[cfg(test)]
fn cached_path_for_url_test(url: &str) -> Result<PathBuf, YumiError> {
    cached_path_for_url(url)
}

pub async fn download_and_prepare(
    url: &str,
    expected_sha256: Option<&str>,
    progress: Option<Box<dyn Fn(DownloadProgress) + Send + Sync>>,
) -> Result<PathBuf, YumiError> {
    let cache = ensure_cache_dir().await?;
    let format = ArchiveFormat::from_path(Path::new(url))?;

    match format {
        ArchiveFormat::Gzip | ArchiveFormat::Xz => {
            // Streaming: download + extract in one pass
            let img_name = url
                .rsplit('/')
                .next()
                .unwrap_or("image.img")
                .trim_end_matches(".gz")
                .trim_end_matches(".xz");
            let img_path = cache.join(img_name);

            if img_path.exists() {
                if let Some(sha) = expected_sha256 {
                    if verify::verify_sha256(&img_path, sha, None).await.is_ok() {
                        tracing::info!("cached extracted image valid: {}", img_path.display());
                        return Ok(img_path);
                    }
                } else {
                    return Ok(img_path);
                }
            }

            download::download_and_extract_stream(url, &img_path, format, progress).await?;

            if let Some(sha) = expected_sha256 {
                verify::verify_sha256(&img_path, sha, None).await?;
            }

            Ok(img_path)
        }
        ArchiveFormat::Zip => {
            // Download archive first, then extract
            let archive_path = download_cached(url, None, progress).await?;
            let img_path =
                crate::extract::extract(&archive_path, &cache, None).await?;

            if let Some(sha) = expected_sha256 {
                verify::verify_sha256(&img_path, sha, None).await?;
            }

            Ok(img_path)
        }
        ArchiveFormat::RawImg => {
            // Direct download
            let path = download_cached(url, expected_sha256, progress).await?;
            Ok(path)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cached_path_sanitizes_url() {
        let path = cached_path_for_url_test(
            "https://github.com/user/repo/releases/download/v1.0/image.img.xz",
        )
        .unwrap();
        let filename = path.file_name().unwrap().to_str().unwrap();
        assert_eq!(filename, "image.img.xz");
    }

    #[test]
    fn test_cached_path_special_chars() {
        let path = cached_path_for_url_test("https://example.com/my image (v2).img.gz").unwrap();
        let filename = path.file_name().unwrap().to_str().unwrap();
        // Spaces and parens should be replaced with _
        assert!(!filename.contains(' '));
        assert!(!filename.contains('('));
        assert!(filename.contains("my_image"));
    }

    #[test]
    fn test_cache_dir_is_yumi_imager() {
        let dir = cache_dir().unwrap();
        assert!(dir.ends_with("yumi-imager"));
    }
}
