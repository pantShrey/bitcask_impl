use thiserror::Error;
pub type Result<T> = std::result::Result<T, KvError>;
#[derive(Debug, Error)]
pub enum KvError {
    #[error(transparent)]
    Io(#[from] std::io::Error),

    #[error(transparent)]
    Serde(#[from] serde_json::Error),

    #[error("key not found")]
    KeyNotFound,

    #[error("unexpected command type")]
    UnexpectedCommandType,
}
