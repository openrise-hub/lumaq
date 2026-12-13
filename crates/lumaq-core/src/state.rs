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
        #[serde(default)]
        paused_duration_ms: u64,
    },
    Paused {
        started_at: DateTime<Utc>,
        paused_at: DateTime<Utc>,
        output_path: PathBuf,
        #[serde(default)]
        paused_duration_ms: u64,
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
    pub const fn can_arm(&self) -> bool {
        matches!(
            self,
            Self::Idle | Self::Completed { .. } | Self::Failed { .. }
        )
    }

    #[must_use]
    pub const fn can_start(&self) -> bool {
        matches!(
            self,
            Self::Idle | Self::Armed | Self::Completed { .. } | Self::Failed { .. }
        )
    }

    #[must_use]
    pub const fn can_enter_recording(&self) -> bool {
        matches!(
            self,
            Self::Idle
                | Self::Armed
                | Self::Countdown { .. }
                | Self::Completed { .. }
                | Self::Failed { .. }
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

    #[must_use]
    pub fn active_elapsed_seconds(&self, now: DateTime<Utc>) -> Option<f64> {
        let (started_at, effective_end, paused_ms) = match self {
            Self::Recording {
                started_at,
                paused_duration_ms,
                ..
            } => (*started_at, now, *paused_duration_ms),
            Self::Paused {
                started_at,
                paused_at,
                paused_duration_ms,
                ..
            } => (*started_at, *paused_at, *paused_duration_ms),
            Self::Idle
            | Self::Armed
            | Self::Countdown { .. }
            | Self::Finalizing { .. }
            | Self::Completed { .. }
            | Self::Failed { .. } => return None,
        };

        let total_ms = effective_end
            .signed_duration_since(started_at)
            .num_milliseconds();
        let non_negative_ms = u64::try_from(total_ms).unwrap_or(0);
        let active_ms = non_negative_ms.saturating_sub(paused_ms);
        let whole_secs = active_ms / 1_000;
        let rem_ms = active_ms % 1_000;
        let whole_u32 = u32::try_from(whole_secs).unwrap_or(u32::MAX);
        let rem_u32 = u32::try_from(rem_ms).unwrap_or(0);

        Some(f64::from(whole_u32) + (f64::from(rem_u32) / 1_000.0))
    }
}

#[cfg(test)]
mod tests {
    use super::RecordingState;
    use chrono::{Duration, Utc};
    use std::path::PathBuf;

    #[test]
    fn active_elapsed_subtracts_paused_duration() {
        let started_at = Utc::now() - Duration::seconds(10);
        let now = started_at + Duration::seconds(10);
        let state = RecordingState::Recording {
            started_at,
            output_path: PathBuf::from("clip.mp4"),
            paused_duration_ms: 3_500,
        };

        let elapsed = state.active_elapsed_seconds(now);
        assert_eq!(elapsed, Some(6.5));
    }

    #[test]
    fn paused_elapsed_freezes_at_paused_timestamp() {
        let started_at = Utc::now() - Duration::seconds(20);
        let paused_at = started_at + Duration::seconds(8);
        let now = started_at + Duration::seconds(20);
        let state = RecordingState::Paused {
            started_at,
            paused_at,
            output_path: PathBuf::from("clip.mp4"),
            paused_duration_ms: 2_000,
        };

        let elapsed = state.active_elapsed_seconds(now);
        assert_eq!(elapsed, Some(6.0));
    }
}
