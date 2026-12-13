use crate::detect::{detect_capabilities, HardwareEncoderCapabilities};
use crate::error::EncoderResult;
use crate::pipeline::{EncoderSession, EncoderStartRequest, EncodingSummary};
use chrono::Utc;
use crossbeam_channel::bounded;
use lumaq_audio::AudioEngine;
use lumaq_capture::{capture_single_frame, save_screenshot_png, CaptureEngine};
use lumaq_core::config::AppConfig;
use lumaq_core::controller::CoreController;
use lumaq_core::telemetry::RecordingStats;
use std::path::PathBuf;
use std::sync::Arc;

const VIDEO_CHANNEL_CAPACITY: usize = 32;
const AUDIO_CHANNEL_CAPACITY: usize = 128;

#[derive(Debug)]
pub struct RecordingSession {
    controller: Arc<CoreController>,
    capture: CaptureEngine,
    audio: AudioEngine,
    encoder: EncoderSession,
    capabilities: HardwareEncoderCapabilities,
}

impl RecordingSession {
    #[must_use]
    pub fn new(initial_config: Option<AppConfig>) -> Self {
        Self {
            controller: Arc::new(CoreController::new(initial_config)),
            capture: CaptureEngine::new(),
            audio: AudioEngine::new(),
            encoder: EncoderSession::new(),
            capabilities: detect_capabilities(),
        }
    }

    #[must_use]
    pub fn controller(&self) -> Arc<CoreController> {
        Arc::clone(&self.controller)
    }

    #[must_use]
    pub const fn capabilities(&self) -> &HardwareEncoderCapabilities {
        &self.capabilities
    }

    pub fn refresh_capabilities(&mut self) -> &HardwareEncoderCapabilities {
        self.capabilities = detect_capabilities();
        &self.capabilities
    }

    pub fn start_audio_monitor(&self) -> EncoderResult<()> {
        if self.controller.get_state().is_recording() {
            return Ok(());
        }
        let audio_cfg = self.controller.get_config().audio;
        self.audio.start_monitoring(audio_cfg)?;
        Ok(())
    }

    pub fn stop_audio_monitor(&self) {
        if !self.controller.get_state().is_recording() {
            self.audio.stop();
        }
    }

    #[must_use]
    pub fn audio_meter_levels(&self) -> (f32, f32) {
        self.audio.get_meter_levels()
    }

    pub fn take_screenshot(&self) -> EncoderResult<PathBuf> {
        let config = self.controller.get_config();
        config.validate()?;
        let frame = capture_single_frame(&config.target)?;
        let path = save_screenshot_png(
            &frame,
            &config.output.output_dir,
            &config.output.filename_prefix,
        )?;
        Ok(path)
    }

    pub fn start(&self) -> EncoderResult<PathBuf> {
        let config = self.controller.get_config();
        config.validate()?;
        self.audio.stop();
        let output_path = self.controller.prepare_output_path()?;
        self.controller
            .transition_to_recording(output_path.clone())?;

        let (video_tx, video_rx) = bounded(VIDEO_CHANNEL_CAPACITY);
        let (audio_tx, audio_rx) = bounded(AUDIO_CHANNEL_CAPACITY);

        if let Err(err) = self.encoder.start_encoding_with_caps(EncoderStartRequest {
            config: config.clone(),
            output_path: output_path.clone(),
            video_rx,
            audio_rx,
            caps: self.capabilities.clone(),
        }) {
            self.controller.transition_to_failed(err.to_string());
            return Err(err);
        }

        if let Err(err) =
            self.capture
                .start_capture(config.target.clone(), config.video.fps, video_tx)
        {
            self.encoder.stop();
            self.controller.transition_to_failed(err.to_string());
            return Err(err.into());
        }

        if let Err(err) = self.audio.start_audio_capture(config.audio, audio_tx) {
            self.capture.stop();
            self.encoder.stop();
            self.controller.transition_to_failed(err.to_string());
            return Err(err.into());
        }

        Ok(output_path)
    }

    pub fn pause(&self) -> EncoderResult<()> {
        self.controller.transition_to_paused()?;
        self.capture.pause();
        self.audio.pause();
        self.encoder.pause();
        Ok(())
    }

    pub fn resume(&self) -> EncoderResult<()> {
        self.controller.transition_to_resumed()?;
        self.capture.resume();
        self.audio.resume();
        self.encoder.resume();
        Ok(())
    }

    pub fn stop(&self) -> EncoderResult<EncodingSummary> {
        let elapsed = self
            .controller
            .get_state()
            .active_elapsed_seconds(Utc::now())
            .unwrap_or(0.0);
        let _output_path = self.controller.transition_to_finalizing()?;

        self.capture.stop();
        self.audio.stop();

        match self.encoder.finish() {
            Ok(summary) => {
                self.controller.transition_to_completed(
                    summary.output_path.clone(),
                    elapsed,
                    summary.bytes_written,
                )?;
                Ok(summary)
            }
            Err(err) => {
                self.controller.transition_to_failed(err.to_string());
                Err(err)
            }
        }
    }

    #[must_use]
    pub fn refresh_stats(&self) -> RecordingStats {
        let state = self.controller.get_state();
        let elapsed = state.active_elapsed_seconds(Utc::now()).unwrap_or(0.0);
        let frames_captured = self.encoder.frames_written();
        let frames_dropped = self.capture.frames_dropped();
        let file_size_bytes = self.encoder.bytes_written();
        let (mic_db, system_db) = self.audio.get_meter_levels();
        let current_fps = compute_fps(frames_captured, elapsed);
        let output_dir = self.controller.get_config().output.output_dir;
        let disk_free_mb = self.controller.check_disk_space(&output_dir).unwrap_or(0);

        self.controller.update_stats(|stats| {
            stats.elapsed_seconds = elapsed;
            stats.frames_captured = frames_captured;
            stats.frames_dropped = frames_dropped;
            stats.current_fps = current_fps;
            stats.file_size_bytes = file_size_bytes;
            stats.mic_db = mic_db;
            stats.system_db = system_db;
            stats.disk_free_mb = disk_free_mb;
        });

        self.controller.get_stats()
    }
}

fn compute_fps(frames: u64, elapsed_seconds: f64) -> f32 {
    if elapsed_seconds <= 0.05 {
        return 0.0;
    }
    let frames_u32 = u32::try_from(frames).unwrap_or(u32::MAX);
    let fps = (f64::from(frames_u32) / elapsed_seconds).clamp(0.0, 999.0);
    #[allow(clippy::cast_possible_truncation)]
    let out = fps as f32;
    out
}
