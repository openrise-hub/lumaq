use crate::config::AppConfig;
use crate::error::{CoreError, CoreResult};
use crate::events::CoreEvent;
use crate::state::RecordingState;
use crate::telemetry::RecordingStats;
use chrono::Utc;
use crossbeam_channel::{Receiver, Sender};
use parking_lot::RwLock;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sysinfo::Disks;
use tracing::{info, warn};

#[derive(Debug)]
pub struct CoreController {
    config: Arc<RwLock<AppConfig>>,
    state: Arc<RwLock<RecordingState>>,
    stats: Arc<RwLock<RecordingStats>>,
    event_tx: Sender<CoreEvent>,
    event_rx: Receiver<CoreEvent>,
}

impl CoreController {
    #[must_use]
    pub fn new(initial_config: Option<AppConfig>) -> Self {
        let (event_tx, event_rx) = crossbeam_channel::unbounded();
        let config = initial_config.unwrap_or_default();

        Self {
            config: Arc::new(RwLock::new(config)),
            state: Arc::new(RwLock::new(RecordingState::Idle)),
            stats: Arc::new(RwLock::new(RecordingStats::new())),
            event_tx,
            event_rx,
        }
    }

    #[must_use]
    pub fn event_receiver(&self) -> Receiver<CoreEvent> {
        self.event_rx.clone()
    }

    #[must_use]
    pub fn get_config(&self) -> AppConfig {
        self.config.read().clone()
    }

    pub fn update_config<F>(&self, update_fn: F)
    where
        F: FnOnce(&mut AppConfig),
    {
        let mut cfg = self.config.write();
        update_fn(&mut cfg);
    }

    #[must_use]
    pub fn get_state(&self) -> RecordingState {
        self.state.read().clone()
    }

    #[must_use]
    pub fn get_stats(&self) -> RecordingStats {
        self.stats.read().clone()
    }

    pub fn emit_event(&self, event: CoreEvent) {
        let _ = self.event_tx.send(event);
    }

    pub fn set_state(&self, new_state: RecordingState) {
        {
            let mut state = self.state.write();
            *state = new_state.clone();
        }
        self.emit_event(CoreEvent::StateChanged(new_state));
    }

    pub fn prepare_output_path(&self) -> CoreResult<PathBuf> {
        let config = self.config.read();
        let dir = config.output.output_dir.clone();
        let format = config.output.format;
        let prefix = config.output.filename_prefix.clone();
        drop(config);

        if !dir.exists() {
            std::fs::create_dir_all(&dir)?;
        }

        let now = Utc::now();
        let timestamp = now.format("%Y%m%d_%H%M%S");
        let ext = format.extension();
        let filename = format!("{prefix}_{timestamp}.{ext}");

        Ok(dir.join(filename))
    }

    #[must_use]
    pub fn check_disk_space(&self, path: &Path) -> u64 {
        let _ = &self.config;
        if let Ok(disks) = Disks::new_with_refreshed_list() {
            for disk in &disks {
                if path.starts_with(disk.mount_point()) {
                    return disk.available_space() / (1024 * 1024);
                }
            }
        }
        10_000
    }

    pub fn transition_to_countdown(&self, seconds: u32) -> CoreResult<()> {
        let current = self.get_state();
        if !current.can_start() {
            return Err(CoreError::InvalidStateTransition {
                from: format!("{current:?}"),
                reason: "cannot start countdown".to_string(),
            });
        }

        self.set_state(RecordingState::Countdown {
            remaining_seconds: seconds,
        });
        Ok(())
    }

    pub fn transition_to_recording(&self, output_path: PathBuf) -> CoreResult<()> {
        let free_mb = self.check_disk_space(&output_path);
        let min_mb = self.config.read().output.min_disk_space_mb;

        if free_mb < min_mb {
            let err = CoreError::InsufficientDiskSpace {
                available_mb: free_mb,
                required_mb: min_mb,
            };
            warn!("{err}");
            self.set_state(RecordingState::Failed {
                error: err.to_string(),
            });
            return Err(err);
        }

        info!("Starting recording -> output: {output_path:?}");
        self.set_state(RecordingState::Recording {
            started_at: Utc::now(),
            output_path,
        });
        Ok(())
    }

    pub fn transition_to_paused(&self) -> CoreResult<()> {
        let current = self.get_state();
        if let RecordingState::Recording {
            started_at,
            output_path,
        } = current
        {
            self.set_state(RecordingState::Paused {
                started_at,
                paused_at: Utc::now(),
                output_path,
            });
            Ok(())
        } else {
            Err(CoreError::InvalidStateTransition {
                from: format!("{current:?}"),
                reason: "cannot pause when not actively recording".to_string(),
            })
        }
    }

    pub fn transition_to_resumed(&self) -> CoreResult<()> {
        let current = self.get_state();
        if let RecordingState::Paused {
            started_at,
            output_path,
            ..
        } = current
        {
            self.set_state(RecordingState::Recording {
                started_at,
                output_path,
            });
            Ok(())
        } else {
            Err(CoreError::InvalidStateTransition {
                from: format!("{current:?}"),
                reason: "cannot resume when not paused".to_string(),
            })
        }
    }

    pub fn transition_to_completed(
        &self,
        output_path: PathBuf,
        duration_seconds: f64,
        file_size_bytes: u64,
    ) {
        self.set_state(RecordingState::Completed {
            output_path,
            duration_seconds,
            file_size_bytes,
        });
    }

    pub fn update_stats<F>(&self, updater: F)
    where
        F: FnOnce(&mut RecordingStats),
    {
        let snapshot = {
            let mut stats = self.stats.write();
            updater(&mut stats);
            stats.clone()
        };
        self.emit_event(CoreEvent::StatsUpdated(snapshot));
    }
}
