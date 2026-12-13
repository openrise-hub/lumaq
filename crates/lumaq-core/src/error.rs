use std::io;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("invalid configuration for '{field}': {reason}")]
    InvalidConfig { field: &'static str, reason: String },
    #[error("invalid state transition from {from}: {reason}")]
    InvalidStateTransition { from: String, reason: String },
    #[error("unable to determine available disk space for {path}")]
    DiskSpaceUnavailable { path: PathBuf },
    #[error("insufficient disk space: available {available_mb} MB, required {required_mb} MB")]
    InsufficientDiskSpace { available_mb: u64, required_mb: u64 },
}

pub type CoreResult<T> = Result<T, CoreError>;

#[cfg(test)]
mod tests {
    use super::CoreError;

    #[test]
    fn formats_disk_space_error() {
        let err = CoreError::InsufficientDiskSpace {
            available_mb: 120,
            required_mb: 500,
        };
        assert_eq!(
            err.to_string(),
            "insufficient disk space: available 120 MB, required 500 MB"
        );
    }
}
