use std::io::Read;
use std::path::{Path, PathBuf};

use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use super::ProgressCallback;
use crate::error::YumiError;

const BUF_SIZE: usize = 4 * 1024 * 1024; // 4 MiB

/// Extract a .zip archive — finds the first .img file inside.
///
/// ZIP is not streamable from HTTP, so this expects a local file.
/// Uses blocking I/O in spawn_blocking to avoid blocking the async runtime.
pub async fn extract_zip(
    src: &Path,
    dst_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<PathBuf, YumiError> {
    let src_path = src.to_path_buf();
    let dst_dir_path = dst_dir.to_path_buf();

    // Find the .img entry and extract it
    let (img_name, img_data) = tokio::task::spawn_blocking(move || -> Result<(String, Vec<u8>), YumiError> {
        let file = std::fs::File::open(&src_path)
            .map_err(|e| YumiError::ExtractionFailed(format!("open zip: {e}")))?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| YumiError::ExtractionFailed(format!("parse zip: {e}")))?;

        // Find the first .img file in the archive
        let mut img_index = None;
        for i in 0..archive.len() {
            let entry = archive
                .by_index(i)
                .map_err(|e| YumiError::ExtractionFailed(format!("zip entry: {e}")))?;
            let name = entry.name().to_lowercase();
            if name.ends_with(".img") && !entry.is_dir() {
                img_index = Some(i);
                break;
            }
        }

        let idx = img_index
            .ok_or_else(|| YumiError::ExtractionFailed("no .img file found in zip".into()))?;

        let mut entry = archive
            .by_index(idx)
            .map_err(|e| YumiError::ExtractionFailed(format!("zip entry: {e}")))?;

        let img_name = Path::new(entry.name())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("image.img")
            .to_string();

        let total_size = entry.size();
        let mut data = Vec::with_capacity(total_size as usize);
        let mut buf = vec![0u8; BUF_SIZE];
        let mut total_read: u64 = 0;

        loop {
            let n = entry
                .read(&mut buf)
                .map_err(|e| YumiError::ExtractionFailed(format!("zip read: {e}")))?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
            total_read += n as u64;

            if let Some(ref cb) = progress {
                cb(total_read, total_size);
            }
        }

        Ok((img_name, data))
    })
    .await
    .map_err(|e| YumiError::ExtractionFailed(format!("task join: {e}")))?
    ?;

    let dst_path = dst_dir_path.join(&img_name);
    let mut out = File::create(&dst_path).await?;
    out.write_all(&img_data).await?;
    out.flush().await?;

    tracing::info!(
        "extracted zip {} -> {} ({} bytes)",
        src.display(),
        dst_path.display(),
        img_data.len()
    );

    Ok(dst_path)
}
