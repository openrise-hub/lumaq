use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("capture engine is already running")]
    AlreadyRunning,
    #[error("monitor {index} not found")]
    MonitorNotFound { index: usize },
    #[error("target window not found")]
    WindowNotFound,
    #[error("window ID not specified")]
    MissingWindowId,
    #[error("screen capture failed: {0}")]
    CaptureFailed(String),
    #[error("failed to spawn capture thread: {0}")]
    ThreadSpawn(#[from] io::Error),
}

pub type CaptureResult<T> = Result<T, CaptureError>;

#[cfg(test)]
mod tests {
    use super::CaptureError;

    #[test]
    fn formats_monitor_not_found_error() {
        let err = CaptureError::MonitorNotFound { index: 2 };
        assert_eq!(err.to_string(), "monitor 2 not found");
    }
}
