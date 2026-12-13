use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum OverlayError {
    #[error("invalid hotkey binding: {0}")]
    InvalidHotkey(String),
    #[error("invalid bounds: width={width}, height={height}")]
    InvalidBounds { width: u32, height: u32 },
}

pub type OverlayResult<T> = Result<T, OverlayError>;

#[cfg(test)]
mod tests {
    use super::OverlayError;

    #[test]
    fn formats_invalid_bounds_error() {
        let err = OverlayError::InvalidBounds {
            width: 0,
            height: 10,
        };
        assert_eq!(err.to_string(), "invalid bounds: width=0, height=10");
    }
}
