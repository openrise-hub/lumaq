use std::io;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum EncoderError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("failed to spawn encoder thread: {0}")]
    ThreadSpawn(io::Error),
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
