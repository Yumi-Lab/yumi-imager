use thiserror::Error;

#[derive(Debug, Error)]
pub enum YumiError {
    #[error("disk not found: {0}")]
    DiskNotFound(String),

    #[error("disk is not removable: {0}")]
    DiskNotRemovable(String),

    #[error("disk too large: {size_bytes} bytes exceeds {max_bytes} limit")]
    DiskTooLarge { size_bytes: u64, max_bytes: u64 },

    #[error("system disk targeted: {0}")]
    SystemDiskTargeted(String),

    #[error("download failed: {0}")]
    DownloadFailed(String),

    #[error("checksum mismatch: expected {expected}, got {actual}")]
    ChecksumMismatch { expected: String, actual: String },

    #[error("extraction failed: {0}")]
    ExtractionFailed(String),

    #[error("write failed: {0}")]
    WriteFailed(String),

    #[error("permission denied: {0}")]
    PermissionDenied(String),

    #[error("unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("cancelled")]
    Cancelled,

    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),
}
