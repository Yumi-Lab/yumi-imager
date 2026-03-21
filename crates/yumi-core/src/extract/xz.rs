use std::path::{Path, PathBuf};

use async_compression::tokio::bufread::XzDecoder;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};

use super::{img_name_from_archive, ProgressCallback};
use crate::error::YumiError;

const BUF_SIZE: usize = 4 * 1024 * 1024; // 4 MiB

/// Extract a .xz archive via streaming decompression.
pub async fn extract_xz(
    src: &Path,
    dst_dir: &Path,
    progress: Option<ProgressCallback>,
) -> Result<PathBuf, YumiError> {
    let dst_name = img_name_from_archive(src);
    let dst_path = dst_dir.join(&dst_name);

    let src_file = File::open(src).await?;
    let src_size = src_file.metadata().await?.len();
    let reader = BufReader::new(src_file);
    let mut decoder = XzDecoder::new(reader);

    let mut out = File::create(&dst_path).await?;
    let mut buf = vec![0u8; BUF_SIZE];
    let mut total_written: u64 = 0;

    loop {
        let n = decoder
            .read(&mut buf)
            .await
            .map_err(|e| YumiError::ExtractionFailed(format!("xz decode: {e}")))?;

        if n == 0 {
            break;
        }

        out.write_all(&buf[..n])
            .await
            .map_err(|e| YumiError::ExtractionFailed(format!("write: {e}")))?;

        total_written += n as u64;

        if let Some(ref cb) = progress {
            cb(total_written, src_size);
        }
    }

    out.flush().await?;
    tracing::info!(
        "extracted xz {} -> {} ({} bytes)",
        src.display(),
        dst_path.display(),
        total_written
    );

    Ok(dst_path)
}
