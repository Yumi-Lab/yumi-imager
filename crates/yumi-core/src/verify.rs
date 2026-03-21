use std::path::Path;

use sha2::{Digest, Sha256};
use tokio::fs::File;
use tokio::io::AsyncReadExt;

use crate::error::YumiError;

const BUF_SIZE: usize = 4 * 1024 * 1024; // 4 MiB

/// Callback for verification progress: (bytes_processed, total_bytes).
pub type VerifyProgressCallback = Box<dyn Fn(u64, u64) + Send + Sync>;

/// Compute the SHA256 hash of a file via streaming reads.
pub async fn sha256_file(
    path: &Path,
    progress: Option<VerifyProgressCallback>,
) -> Result<String, YumiError> {
    let mut file = File::open(path).await?;
    let total = file.metadata().await?.len();

    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; BUF_SIZE];
    let mut processed: u64 = 0;

    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }

        hasher.update(&buf[..n]);
        processed += n as u64;

        if let Some(ref cb) = progress {
            cb(processed, total);
        }
    }

    let hash = hasher.finalize();
    let hex = format!("{:x}", hash);

    tracing::info!("sha256({}) = {}", path.display(), hex);
    Ok(hex)
}

/// Verify that a file matches an expected SHA256 hash.
pub async fn verify_sha256(
    path: &Path,
    expected: &str,
    progress: Option<VerifyProgressCallback>,
) -> Result<bool, YumiError> {
    let actual = sha256_file(path, progress).await?;
    let expected_lower = expected.to_lowercase();

    if actual != expected_lower {
        tracing::warn!(
            "checksum mismatch for {}: expected {}, got {}",
            path.display(),
            expected_lower,
            actual
        );
        return Err(YumiError::ChecksumMismatch {
            expected: expected_lower,
            actual,
        });
    }

    tracing::info!("checksum verified: {}", path.display());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[tokio::test]
    async fn test_sha256_known_value() {
        // SHA256 of empty file is well-known
        let tmp = NamedTempFile::new().unwrap();
        let hash = sha256_file(tmp.path(), None).await.unwrap();
        assert_eq!(
            hash,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[tokio::test]
    async fn test_sha256_hello() {
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(b"hello").unwrap();
        tmp.flush().unwrap();
        let hash = sha256_file(tmp.path(), None).await.unwrap();
        assert_eq!(
            hash,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[tokio::test]
    async fn test_verify_match() {
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(b"hello").unwrap();
        tmp.flush().unwrap();
        let result = verify_sha256(
            tmp.path(),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
            None,
        )
        .await;
        assert!(result.is_ok());
    }

    #[tokio::test]
    async fn test_verify_mismatch() {
        let mut tmp = NamedTempFile::new().unwrap();
        tmp.write_all(b"hello").unwrap();
        tmp.flush().unwrap();
        let result = verify_sha256(tmp.path(), "0000000000000000", None).await;
        assert!(result.is_err());
    }
}
