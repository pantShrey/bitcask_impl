use thiserror::Error;
/// Result type for kvs.
pub type Result<T> = std::result::Result<T, KvError>;
/// Error type for kvs.
#[derive(Debug, Error)]
pub enum KvError {
    /// IO error.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Serialization or Deserialization error.
    #[error(transparent)]
    Serde(#[from] serde_json::Error),
    /// Removing a non-existent key.
    #[error("key not found")]
    KeyNotFound,
}
