use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique identifier for a flash operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FlashId(Uuid);

impl FlashId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for FlashId {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Display for FlashId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::str::FromStr for FlashId {
    type Err = uuid::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self(Uuid::parse_str(s)?))
    }
}

/// Current state of a flash operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlashState {
    Downloading,
    Extracting,
    Writing,
    Verifying,
    Completed,
    Failed,
    Cancelled,
}

/// Progress event emitted during a flash operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub flash_id: FlashId,
    pub state: FlashState,
    /// Bytes processed so far.
    pub bytes_done: u64,
    /// Total bytes (0 if unknown).
    pub bytes_total: u64,
    /// Speed in bytes per second.
    pub speed_bps: u64,
    /// Estimated seconds remaining (None if unknown).
    pub eta_secs: Option<u64>,
    /// Optional message (error description, etc.).
    pub message: Option<String>,
}

/// Command sent to the yumi-writer sidecar via stdin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WriteCommand {
    pub flash_id: FlashId,
    pub image_path: String,
    pub device_path: String,
}

/// Response from the yumi-writer sidecar via stdout.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WriteResponse {
    Progress(ProgressEvent),
    Done { flash_id: FlashId },
    Error { flash_id: FlashId, message: String },
}
