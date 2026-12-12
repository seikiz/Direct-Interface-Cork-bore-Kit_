use thiserror::Error;

#[derive(Debug, Error)]
pub enum KernelError {
    #[error("service not found: {0}")]
    ServiceNotFound(String),
    #[error("service '{0}' already registered")]
    DuplicateService(String),
    #[error("module '{0}' failed to register: {1}")]
    ModuleInit(String, String),
    #[error("invalid service payload: {0}")]
    InvalidPayload(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, KernelError>;
