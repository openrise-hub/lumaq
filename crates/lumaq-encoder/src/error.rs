use lumaq_audio::AudioError;
use lumaq_capture::CaptureError;
use lumaq_core::CoreError;
use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EncoderError {
    #[error("encoder session is already running")]
    AlreadyRunning,
    #[error("ffmpeg executable not found on PATH")]
    FfmpegMissing,
    #[error("failed to spawn ffmpeg: {0}")]
    FfmpegSpawn(io::Error),
    #[error("ffmpeg exited with status {code:?}: {stderr}")]
    FfmpegFailed { code: Option<i32>, stderr: String },
    #[error("invalid trim range: start={start}s, end={end}s")]
    InvalidTrimRange { start: f64, end: f64 },
    #[error("core error: {0}")]
    Core(#[from] CoreError),
    #[error("capture error: {0}")]
    Capture(#[from] CaptureError),
    #[error("audio error: {0}")]
    Audio(#[from] AudioError),
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("failed to spawn encoder thread: {0}")]
    ThreadSpawn(io::Error),
    #[error("encoder worker thread panicked")]
    WorkerPanicked,
    #[error("encoder failed: {0}")]
    EncodingFailed(String),
}

pub type EncoderResult<T> = Result<T, EncoderError>;

#[cfg(test)]
mod tests {
    use super::EncoderError;

    #[test]
    fn formats_encoding_failed_error() {
        let err = EncoderError::EncodingFailed("codec unavailable".to_string());
        assert_eq!(err.to_string(), "encoder failed: codec unavailable");
    }
}
