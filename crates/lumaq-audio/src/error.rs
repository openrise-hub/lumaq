use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("audio device not found: {0}")]
    DeviceNotFound(String),
    #[error("unsupported audio sample format: {0}")]
    UnsupportedSampleFormat(String),
    #[error("audio stream error: {0}")]
    Stream(String),
    #[error("failed to spawn audio thread: {0}")]
    ThreadSpawn(#[from] io::Error),
}

pub type AudioResult<T> = Result<T, AudioError>;

#[cfg(test)]
mod tests {
    use super::AudioError;

    #[test]
    fn formats_device_not_found_error() {
        let err = AudioError::DeviceNotFound("USB Mic".to_string());
        assert_eq!(err.to_string(), "audio device not found: USB Mic");
    }
}
