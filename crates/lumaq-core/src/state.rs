use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum RecordingState {
    #[default]
    Idle,
    Armed,
    Countdown {
        remaining_seconds: u32,
    },
    Recording {
        started_at: DateTime<Utc>,
        output_path: PathBuf,
    },
    Paused {
        started_at: DateTime<Utc>,
        paused_at: DateTime<Utc>,
        output_path: PathBuf,
    },
    Finalizing {
        output_path: PathBuf,
    },
    Completed {
        output_path: PathBuf,
        duration_seconds: f64,
        file_size_bytes: u64,
    },
    Failed {
        error: String,
    },
}

impl RecordingState {
    #[must_use]
    pub const fn is_recording(&self) -> bool {
        matches!(self, Self::Recording { .. } | Self::Paused { .. })
    }

    #[must_use]
    pub const fn is_paused(&self) -> bool {
        matches!(self, Self::Paused { .. })
    }

    #[must_use]
    pub const fn is_counting_down(&self) -> bool {
        matches!(self, Self::Countdown { .. })
    }

    #[must_use]
    pub const fn can_start(&self) -> bool {
        matches!(
            self,
            Self::Idle | Self::Completed { .. } | Self::Failed { .. }
        )
    }

    #[must_use]
    pub const fn can_pause(&self) -> bool {
        matches!(self, Self::Recording { .. })
    }

    #[must_use]
    pub const fn can_resume(&self) -> bool {
        matches!(self, Self::Paused { .. })
    }

    #[must_use]
    pub const fn can_stop(&self) -> bool {
        matches!(
            self,
            Self::Recording { .. } | Self::Paused { .. } | Self::Countdown { .. }
        )
    }
}
