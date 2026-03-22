use std::path::{Path, PathBuf};
use std::time::Instant;

use futures_util::StreamExt;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

use crate::error::YumiError;

/// Download progress information.
#[derive(Debug, Clone)]
pub struct DownloadProgress {
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
}

/// Callback for download progress updates.
pub type DownloadProgressCallback = Box<dyn Fn(DownloadProgress) + Send + Sync>;

/// Connection timeout in seconds.
const CONNECT_TIMEOUT_SECS: u64 = 30;

/// Per-chunk read timeout in seconds.
const READ_TIMEOUT_SECS: u64 = 60;

/// User-Agent header.
const USER_AGENT: &str = "Yumi-Imager/1.0";

/// Build a configured HTTP client.
fn build_client() -> Result<reqwest::Client, YumiError> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(std::time::Duration::from_secs(CONNECT_TIMEOUT_SECS))
        .read_timeout(std::time::Duration::from_secs(READ_TIMEOUT_SECS))
        .https_only(true)
        .build()
        .map_err(|e| YumiError::DownloadFailed(format!("http client: {e}")))
}

/// Download a file from a URL to a local path with streaming.
///
/// - Uses rustls-tls (no native-tls)
/// - Streams to disk — never buffers the entire file in memory
/// - Reports progress via callback
/// - HTTPS only
pub async fn download(
    url: &str,
    dst: &Path,
    progress: Option<DownloadProgressCallback>,
) -> Result<PathBuf, YumiError> {
    let client = build_client()?;

    tracing::info!("downloading {} -> {}", url, dst.display());

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| YumiError::DownloadFailed(format!("request: {e}")))?;

    if !response.status().is_success() {
        return Err(YumiError::DownloadFailed(format!(
            "HTTP {}",
            response.status()
        )));
    }

    let total = response.content_length().unwrap_or(0);
    let mut stream = response.bytes_stream();

    let mut file = File::create(dst).await?;
    let mut downloaded: u64 = 0;
    let start = Instant::now();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| YumiError::DownloadFailed(format!("stream: {e}")))?;

        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;

        if let Some(ref cb) = progress {
            let elapsed = start.elapsed().as_secs_f64();
            let speed = if elapsed > 0.0 {
                (downloaded as f64 / elapsed) as u64
            } else {
                0
            };
            let eta = if speed > 0 && total > 0 {
                Some((total.saturating_sub(downloaded)) / speed)
            } else {
                None
            };

            cb(DownloadProgress {
                bytes_done: downloaded,
                bytes_total: total,
                speed_bps: speed,
                eta_secs: eta,
            });
        }
    }

    file.flush().await?;

    tracing::info!(
        "download complete: {} ({} bytes)",
        dst.display(),
        downloaded
    );

    Ok(dst.to_path_buf())
}

/// Download a file and pipe it through a streaming decompressor (.gz/.xz).
///
/// For streamable formats, this avoids writing the compressed archive to disk.
/// The HTTP response body is piped directly through the decompressor to the output file.
pub async fn download_and_extract_stream(
    url: &str,
    dst: &Path,
    format: crate::extract::ArchiveFormat,
    progress: Option<DownloadProgressCallback>,
) -> Result<PathBuf, YumiError> {
    use async_compression::tokio::bufread::{GzipDecoder, XzDecoder};
    use tokio::io::{AsyncReadExt, BufReader};
    use tokio_util::io::StreamReader;

    // Only .gz and .xz are streamable
    if format != crate::extract::ArchiveFormat::Gzip
        && format != crate::extract::ArchiveFormat::Xz
    {
        return Err(YumiError::UnsupportedFormat(
            "only .gz/.xz support streaming download+extract".into(),
        ));
    }

    let client = build_client()?;

    tracing::info!("streaming download+extract {} -> {}", url, dst.display());

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| YumiError::DownloadFailed(format!("request: {e}")))?;

    if !response.status().is_success() {
        return Err(YumiError::DownloadFailed(format!(
            "HTTP {}",
            response.status()
        )));
    }

    let total = response.content_length().unwrap_or(0);

    // Convert the response body stream into an AsyncRead, counting network bytes
    let network_bytes = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    let net_counter = network_bytes.clone();
    let byte_stream = response
        .bytes_stream()
        .map(move |result| {
            result.map(|bytes| {
                net_counter.fetch_add(bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
                bytes
            })
            .map_err(std::io::Error::other)
        });
    let stream_reader = StreamReader::new(byte_stream);
    let buf_reader = BufReader::new(stream_reader);

    let mut file = File::create(dst).await?;
    let mut buf = vec![0u8; 4 * 1024 * 1024]; // 4 MiB
    let start = Instant::now();

    match format {
        crate::extract::ArchiveFormat::Gzip => {
            let mut decoder = GzipDecoder::new(buf_reader);
            loop {
                let n = decoder
                    .read(&mut buf)
                    .await
                    .map_err(|e| YumiError::ExtractionFailed(format!("gzip stream: {e}")))?;
                if n == 0 { break; }
                file.write_all(&buf[..n]).await?;

                if let Some(ref cb) = progress {
                    let downloaded = network_bytes.load(std::sync::atomic::Ordering::Relaxed);
                    let elapsed = start.elapsed().as_secs_f64();
                    let speed = if elapsed > 0.0 { (downloaded as f64 / elapsed) as u64 } else { 0 };
                    let eta = if speed > 0 && total > downloaded {
                        Some((total - downloaded) / speed)
                    } else { None };
                    cb(DownloadProgress {
                        bytes_done: downloaded,
                        bytes_total: total,
                        speed_bps: speed,
                        eta_secs: eta,
                    });
                }
            }
        }
        crate::extract::ArchiveFormat::Xz => {
            let mut decoder = XzDecoder::new(buf_reader);
            loop {
                let n = decoder
                    .read(&mut buf)
                    .await
                    .map_err(|e| YumiError::ExtractionFailed(format!("xz stream: {e}")))?;
                if n == 0 { break; }
                file.write_all(&buf[..n]).await?;

                if let Some(ref cb) = progress {
                    let downloaded = network_bytes.load(std::sync::atomic::Ordering::Relaxed);
                    let elapsed = start.elapsed().as_secs_f64();
                    let speed = if elapsed > 0.0 { (downloaded as f64 / elapsed) as u64 } else { 0 };
                    let eta = if speed > 0 && total > downloaded {
                        Some((total - downloaded) / speed)
                    } else { None };
                    cb(DownloadProgress {
                        bytes_done: downloaded,
                        bytes_total: total,
                        speed_bps: speed,
                        eta_secs: eta,
                    });
                }
            }
        }
        _ => unreachable!(),
    }

    file.flush().await?;

    let final_downloaded = network_bytes.load(std::sync::atomic::Ordering::Relaxed);
    tracing::info!(
        "streaming extract complete: {} ({} bytes downloaded)",
        dst.display(),
        final_downloaded
    );

    Ok(dst.to_path_buf())
}
