use crate::config::{sanitize_filename_prefix, AppConfig};
use crate::error::{CoreError, CoreResult};
use crate::events::CoreEvent;
use crate::state::RecordingState;
use crate::telemetry::RecordingStats;
use chrono::Utc;
use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};
use parking_lot::{Mutex, RwLock};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use sysinfo::Disks;
use tracing::{debug, info, warn};

pub const DEFAULT_EVENT_CHANNEL_CAPACITY: usize = 256;

#[derive(Debug)]
pub struct CoreController {
    config: Arc<RwLock<AppConfig>>,
    state: Arc<RwLock<RecordingState>>,
    stats: Arc<RwLock<RecordingStats>>,
    reserved_paths: Arc<Mutex<HashSet<PathBuf>>>,
    event_tx: Sender<CoreEvent>,
    event_rx: Receiver<CoreEvent>,
}

impl CoreController {
    #[must_use]
    pub fn new(initial_config: Option<AppConfig>) -> Self {
        Self::with_event_capacity(initial_config, DEFAULT_EVENT_CHANNEL_CAPACITY)
    }

    #[must_use]
    pub fn with_event_capacity(initial_config: Option<AppConfig>, capacity: usize) -> Self {
        let (event_tx, event_rx) = bounded(capacity.max(1));
        let config = initial_config.unwrap_or_default();

        Self {
            config: Arc::new(RwLock::new(config)),
            state: Arc::new(RwLock::new(RecordingState::Idle)),
            stats: Arc::new(RwLock::new(RecordingStats::new())),
            reserved_paths: Arc::new(Mutex::new(HashSet::new())),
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

    pub fn update_config_validated<F>(&self, update_fn: F) -> CoreResult<AppConfig>
    where
        F: FnOnce(&mut AppConfig),
    {
        let mut cfg = self.config.write();
        let mut candidate = cfg.clone();
        update_fn(&mut candidate);
        candidate.validate()?;
        *cfg = candidate.clone();
        drop(cfg);
        Ok(candidate)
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
        if let Err(TrySendError::Full(_)) = self.event_tx.try_send(event) {
            debug!("Dropping core event because bounded channel is full");
        }
    }

    pub fn set_state(&self, new_state: RecordingState) {
        {
            let mut state = self.state.write();
            *state = new_state.clone();
        }
        self.emit_event(CoreEvent::StateChanged(new_state));
    }

    pub fn prepare_output_path(&self) -> CoreResult<PathBuf> {
        let (dir, format, raw_prefix) = {
            let config = self.config.read();
            (
                config.output.output_dir.clone(),
                config.output.format,
                config.output.filename_prefix.clone(),
            )
        };

        if dir.as_os_str().is_empty() {
            return Err(CoreError::InvalidConfig {
                field: "output.output_dir",
                reason: "output_dir must not be empty".to_string(),
            });
        }

        let prefix = sanitize_filename_prefix(&raw_prefix)?;
        if !dir.exists() {
            std::fs::create_dir_all(&dir)?;
        }

        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let ext = format.extension();
        let mut reserved = self.reserved_paths.lock();

        for suffix in 0u64..10_000 {
            let filename = if suffix == 0 {
                format!("{prefix}_{timestamp}.{ext}")
            } else {
                format!("{prefix}_{timestamp}_{suffix}.{ext}")
            };
            let candidate = dir.join(&filename);
            if candidate.parent() != Some(dir.as_path()) {
                return Err(CoreError::InvalidConfig {
                    field: "output.filename_prefix",
                    reason: "resolved output path escaped output_dir".to_string(),
                });
            }
            if !candidate.exists() && !reserved.contains(&candidate) {
                let _inserted = reserved.insert(candidate.clone());
                drop(reserved);
                return Ok(candidate);
            }
        }

        Err(CoreError::InvalidConfig {
            field: "output.filename_prefix",
            reason: "exhausted unique output filename attempts".to_string(),
        })
    }

    pub fn check_disk_space(&self, path: &Path) -> CoreResult<u64> {
        let _ = &self.config;
        let canonical = resolve_existing_canonical_path(path)?;
        let normalized_target = strip_windows_verbatim_prefix(&canonical);

        let disks =
            Disks::new_with_refreshed_list().map_err(|_| CoreError::DiskSpaceUnavailable {
                path: path.to_path_buf(),
            })?;

        let mounts: Vec<(&Path, u64)> = disks
            .iter()
            .map(|disk| (disk.mount_point(), disk.available_space()))
            .collect();

        select_longest_mount_available_mb(&normalized_target, &mounts).ok_or_else(|| {
            CoreError::DiskSpaceUnavailable {
                path: path.to_path_buf(),
            }
        })
    }

    pub fn transition_to_armed(&self) -> CoreResult<()> {
        let new_state = {
            let mut state = self.state.write();
            if !state.can_arm() {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot arm recorder from current state".to_string(),
                });
            }
            *state = RecordingState::Armed;
            state.clone()
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(())
    }

    pub fn transition_to_countdown(&self, seconds: u32) -> CoreResult<()> {
        let new_state = {
            let mut state = self.state.write();
            if !state.can_start() {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot start countdown".to_string(),
                });
            }
            *state = RecordingState::Countdown {
                remaining_seconds: seconds,
            };
            state.clone()
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(())
    }

    pub fn transition_to_recording(&self, output_path: PathBuf) -> CoreResult<()> {
        let min_mb = self.config.read().output.min_disk_space_mb;
        let disk_check = if min_mb > 0 {
            Some(self.check_disk_space(&output_path))
        } else {
            None
        };

        let transition_result = {
            let mut state = self.state.write();
            if !state.can_enter_recording() {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot start recording from current state".to_string(),
                });
            }

            let result = if let Some(check) = disk_check {
                match check {
                    Ok(free_mb) if free_mb < min_mb => {
                        let err = CoreError::InsufficientDiskSpace {
                            available_mb: free_mb,
                            required_mb: min_mb,
                        };
                        warn!("{err}");
                        let failed = RecordingState::Failed {
                            error: err.to_string(),
                        };
                        *state = failed.clone();
                        Err((err, failed))
                    }
                    Err(err) => {
                        warn!("{err}");
                        let failed = RecordingState::Failed {
                            error: err.to_string(),
                        };
                        *state = failed.clone();
                        Err((err, failed))
                    }
                    Ok(_) => {
                        info!("Starting recording -> output: {output_path:?}");
                        let next = RecordingState::Recording {
                            started_at: Utc::now(),
                            output_path,
                            paused_duration_ms: 0,
                        };
                        *state = next.clone();
                        Ok(next)
                    }
                }
            } else {
                info!("Starting recording -> output: {output_path:?}");
                let next = RecordingState::Recording {
                    started_at: Utc::now(),
                    output_path,
                    paused_duration_ms: 0,
                };
                *state = next.clone();
                Ok(next)
            };
            drop(state);
            result
        };

        match transition_result {
            Ok(next) => {
                self.emit_event(CoreEvent::StateChanged(next));
                Ok(())
            }
            Err((err, failed)) => {
                self.emit_event(CoreEvent::StateChanged(failed));
                Err(err)
            }
        }
    }

    pub fn transition_to_paused(&self) -> CoreResult<()> {
        let new_state = {
            let mut state = self.state.write();
            let RecordingState::Recording {
                started_at,
                ref output_path,
                paused_duration_ms,
            } = *state
            else {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot pause when not actively recording".to_string(),
                });
            };
            let next = RecordingState::Paused {
                started_at,
                paused_at: Utc::now(),
                output_path: output_path.clone(),
                paused_duration_ms,
            };
            *state = next.clone();
            next
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(())
    }

    pub fn transition_to_resumed(&self) -> CoreResult<()> {
        let new_state = {
            let mut state = self.state.write();
            let RecordingState::Paused {
                started_at,
                paused_at,
                ref output_path,
                paused_duration_ms,
            } = *state
            else {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot resume when not paused".to_string(),
                });
            };
            let delta_ms = Utc::now()
                .signed_duration_since(paused_at)
                .num_milliseconds();
            let added_ms = u64::try_from(delta_ms).unwrap_or(0);
            let next = RecordingState::Recording {
                started_at,
                output_path: output_path.clone(),
                paused_duration_ms: paused_duration_ms.saturating_add(added_ms),
            };
            *state = next.clone();
            next
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(())
    }

    pub fn transition_to_finalizing(&self) -> CoreResult<PathBuf> {
        let (output_path, new_state) = {
            let mut state = self.state.write();
            let output_path = match *state {
                RecordingState::Recording {
                    ref output_path, ..
                }
                | RecordingState::Paused {
                    ref output_path, ..
                } => output_path.clone(),
                RecordingState::Idle
                | RecordingState::Armed
                | RecordingState::Countdown { .. }
                | RecordingState::Finalizing { .. }
                | RecordingState::Completed { .. }
                | RecordingState::Failed { .. } => {
                    return Err(CoreError::InvalidStateTransition {
                        from: format!("{:?}", *state),
                        reason: "cannot finalize when not recording or paused".to_string(),
                    });
                }
            };
            let next = RecordingState::Finalizing {
                output_path: output_path.clone(),
            };
            *state = next.clone();
            drop(state);
            (output_path, next)
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(output_path)
    }

    pub fn transition_to_completed(
        &self,
        output_path: PathBuf,
        duration_seconds: f64,
        file_size_bytes: u64,
    ) -> CoreResult<()> {
        let new_state = {
            let mut state = self.state.write();
            let allowed = matches!(
                *state,
                RecordingState::Finalizing { .. }
                    | RecordingState::Recording { .. }
                    | RecordingState::Paused { .. }
            );
            if !allowed {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot complete from current state".to_string(),
                });
            }
            let next = RecordingState::Completed {
                output_path,
                duration_seconds,
                file_size_bytes,
            };
            *state = next.clone();
            next
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(())
    }

    pub fn transition_to_failed(&self, error: String) {
        self.set_state(RecordingState::Failed { error });
    }

    pub fn transition_to_idle(&self) -> CoreResult<()> {
        let new_state = {
            let mut state = self.state.write();
            let allowed = matches!(
                *state,
                RecordingState::Idle
                    | RecordingState::Armed
                    | RecordingState::Countdown { .. }
                    | RecordingState::Completed { .. }
                    | RecordingState::Failed { .. }
            );
            if !allowed {
                return Err(CoreError::InvalidStateTransition {
                    from: format!("{:?}", *state),
                    reason: "cannot reset to idle while recording or finalizing".to_string(),
                });
            }
            *state = RecordingState::Idle;
            RecordingState::Idle
        };
        self.emit_event(CoreEvent::StateChanged(new_state));
        Ok(())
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

fn resolve_existing_canonical_path(path: &Path) -> CoreResult<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };

    let mut current = absolute.as_path();
    loop {
        if current.exists() {
            return Ok(std::fs::canonicalize(current)?);
        }
        let Some(parent) = current.parent() else {
            return Err(CoreError::DiskSpaceUnavailable {
                path: path.to_path_buf(),
            });
        };
        current = parent;
    }
}

fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{stripped}"));
    }
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(stripped);
    }
    path.to_path_buf()
}

#[must_use]
pub fn select_longest_mount_available_mb(target: &Path, mounts: &[(&Path, u64)]) -> Option<u64> {
    mounts
        .iter()
        .filter(|(mount, _)| path_matches_mount(target, mount))
        .max_by_key(|(mount, _)| (mount.components().count(), mount.as_os_str().len()))
        .map(|(_, available_bytes)| available_bytes / (1024 * 1024))
}

fn path_matches_mount(target: &Path, mount: &Path) -> bool {
    if cfg!(windows) {
        let target_lower = target.to_string_lossy().to_ascii_lowercase();
        let mount_lower = mount.to_string_lossy().to_ascii_lowercase();
        Path::new(&target_lower).starts_with(Path::new(&mount_lower))
    } else {
        target.starts_with(mount)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{select_longest_mount_available_mb, CoreController};
    use crate::config::AppConfig;
    use crate::events::CoreEvent;
    use crate::state::RecordingState;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn rejects_path_traversal_in_filename_prefix() {
        let mut config = AppConfig::default();
        config.output.output_dir = std::env::temp_dir().join("lumaq_test_traversal");
        config.output.filename_prefix = "../../escape".to_string();
        let controller = CoreController::new(Some(config));
        assert!(controller.prepare_output_path().is_err());
    }

    #[test]
    fn rejects_leading_dash_in_filename_prefix() {
        let mut config = AppConfig::default();
        config.output.output_dir = std::env::temp_dir().join("lumaq_test_dash");
        config.output.filename_prefix = "-i_inject".to_string();
        let controller = CoreController::new(Some(config));
        assert!(controller.prepare_output_path().is_err());
    }

    #[test]
    fn prevents_same_second_output_path_collision() {
        let mut config = AppConfig::default();
        config.output.output_dir = std::env::temp_dir().join("lumaq_test_collision");
        config.output.filename_prefix = "clip".to_string();
        let controller = CoreController::new(Some(config));
        let first = controller.prepare_output_path().unwrap();
        let second = controller.prepare_output_path().unwrap();
        assert_ne!(first, second);
    }

    #[test]
    fn rejects_recording_when_already_recording() {
        let mut config = AppConfig::default();
        config.output.min_disk_space_mb = 0;
        let controller = CoreController::new(Some(config));
        let path = std::env::temp_dir().join("first.mp4");
        controller.transition_to_recording(path).unwrap();
        let second = controller.transition_to_recording(PathBuf::from("second.mp4"));
        assert!(second.is_err());
    }

    #[test]
    fn selects_longest_mount_prefix() {
        let mb = 1024 * 1024;
        let mounts = [
            (Path::new("/"), 500 * mb),
            (Path::new("/home"), 2_000 * mb),
            (Path::new("/home/user/videos"), 8_000 * mb),
        ];
        let matched =
            select_longest_mount_available_mb(Path::new("/home/user/videos/clip.mp4"), &mounts);
        assert_eq!(matched, Some(8_000));
    }

    #[test]
    fn checks_disk_space_for_relative_path() {
        let controller = CoreController::new(None);
        let available = controller.check_disk_space(Path::new("./nonexistent_subdir/clip.mp4"));
        assert!(available.is_ok());
    }

    #[test]
    fn full_state_lifecycle_and_pause_duration_tracking() {
        let mut config = AppConfig::default();
        config.output.min_disk_space_mb = 0;
        let controller = CoreController::new(Some(config));

        controller.transition_to_armed().unwrap();
        assert_eq!(controller.get_state(), RecordingState::Armed);

        controller.transition_to_countdown(3).unwrap();
        assert!(controller.get_state().is_counting_down());

        let out = std::env::temp_dir().join("lifecycle.mp4");
        controller.transition_to_recording(out.clone()).unwrap();
        controller.transition_to_paused().unwrap();
        thread::sleep(Duration::from_millis(25));
        controller.transition_to_resumed().unwrap();

        let is_resumed_with_pause = matches!(
            controller.get_state(),
            RecordingState::Recording {
                paused_duration_ms, ..
            } if paused_duration_ms >= 10
        );
        assert!(is_resumed_with_pause);

        let finalizing_path = controller.transition_to_finalizing().unwrap();
        assert_eq!(finalizing_path, out);
        assert!(controller.transition_to_idle().is_err());

        controller.transition_to_completed(out, 1.5, 4096).unwrap();
        controller.transition_to_idle().unwrap();
        assert_eq!(controller.get_state(), RecordingState::Idle);
    }

    #[test]
    fn atomic_recording_transition_allows_only_one_winner() {
        let mut config = AppConfig::default();
        config.output.min_disk_space_mb = 0;
        let controller = Arc::new(CoreController::new(Some(config)));
        let barrier = Arc::new(std::sync::Barrier::new(12));

        let mut handles = Vec::with_capacity(12);
        for idx in 0..12 {
            let ctrl = Arc::clone(&controller);
            let gate = Arc::clone(&barrier);
            handles.push(thread::spawn(move || {
                let _ = gate.wait();
                ctrl.transition_to_recording(PathBuf::from(format!("race_{idx}.mp4")))
                    .is_ok()
            }));
        }

        let mut winners = 0usize;
        for handle in handles {
            if handle.join().unwrap() {
                winners += 1;
            }
        }
        assert_eq!(winners, 1);
    }

    #[test]
    fn bounded_event_channel_never_blocks_or_grows_unboundedly() {
        let controller = CoreController::with_event_capacity(None, 4);
        for idx in 0..50 {
            controller.emit_event(CoreEvent::Warning(format!("warn {idx}")));
        }

        let rx = controller.event_receiver();
        let mut received = 0usize;
        while rx.try_recv().is_ok() {
            received += 1;
        }
        assert_eq!(received, 4);
    }
}
