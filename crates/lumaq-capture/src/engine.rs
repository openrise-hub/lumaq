use crate::error::{CaptureError, CaptureResult};
use crossbeam_channel::Sender;
use image::RgbaImage;
use lumaq_core::config::{CaptureMode, TargetSelection};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};
use xcap::{Monitor, Window};

#[derive(Debug, Clone)]
pub struct RawVideoFrame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
    pub timestamp_ns: u64,
}

#[derive(Debug)]
pub struct CaptureEngine {
    is_running: Arc<AtomicBool>,
}

impl CaptureEngine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
    }

    pub fn start_capture(
        &self,
        target: TargetSelection,
        target_fps: u32,
        frame_tx: Sender<RawVideoFrame>,
    ) -> CaptureResult<()> {
        let running_flag = Arc::clone(&self.is_running);
        running_flag.store(true, Ordering::SeqCst);

        let fps = target_fps.clamp(15, 120);
        let frame_duration = Duration::from_secs_f64(1.0 / f64::from(fps));

        let _handle = std::thread::Builder::new()
            .name("lumaq-capture-loop".into())
            .spawn(move || {
                run_capture_loop(&running_flag, &target, fps, frame_duration, &frame_tx);
            })?;

        Ok(())
    }
}

impl Default for CaptureEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn run_capture_loop(
    running_flag: &AtomicBool,
    target: &TargetSelection,
    fps: u32,
    frame_duration: Duration,
    frame_tx: &Sender<RawVideoFrame>,
) {
    info!("Capture thread started at {fps} FPS");
    let start_time = Instant::now();

    let monitors = Monitor::all().unwrap_or_default();
    let selected_monitor = monitors.get(target.monitor_index).cloned();

    let mut next_frame_instant = Instant::now();

    while running_flag.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now < next_frame_instant {
            let remaining = next_frame_instant.saturating_duration_since(now);
            if remaining > Duration::from_millis(1) {
                std::thread::sleep(remaining);
            }
        }
        next_frame_instant += frame_duration;

        match capture_target_frame(target, selected_monitor.as_ref()) {
            Ok(img) => {
                let width = img.width();
                let height = img.height();
                let timestamp_ns =
                    u64::try_from(start_time.elapsed().as_nanos()).unwrap_or(u64::MAX);
                let frame = RawVideoFrame {
                    width,
                    height,
                    data: img.into_raw(),
                    timestamp_ns,
                };
                if let Err(err) = frame_tx.try_send(frame) {
                    debug!("Dropping captured frame due to full queue: {err:?}");
                }
            }
            Err(err) => {
                warn!("Frame capture failed: {err}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    info!("Capture thread ended cleanly");
}

fn capture_target_frame(
    target: &TargetSelection,
    selected_monitor: Option<&Monitor>,
) -> CaptureResult<RgbaImage> {
    match target.mode {
        CaptureMode::FullScreen => capture_fullscreen(target.monitor_index, selected_monitor),
        CaptureMode::Window => capture_window(target),
        CaptureMode::Area => capture_area(target, selected_monitor),
    }
}

fn capture_fullscreen(
    monitor_index: usize,
    selected_monitor: Option<&Monitor>,
) -> CaptureResult<RgbaImage> {
    let monitor = selected_monitor.ok_or(CaptureError::MonitorNotFound {
        index: monitor_index,
    })?;
    monitor
        .capture_image()
        .map_err(|err| CaptureError::CaptureFailed(err.to_string()))
}

fn capture_window(target: &TargetSelection) -> CaptureResult<RgbaImage> {
    let win_id = target
        .window_id
        .as_ref()
        .ok_or(CaptureError::MissingWindowId)?;
    let windows = Window::all().unwrap_or_default();
    let target_win = windows.into_iter().find(|window| {
        let id_matches = window.id().is_ok_and(|id| id.to_string() == *win_id);
        let title_matches = target
            .window_title
            .as_deref()
            .is_some_and(|expected| window.title().is_ok_and(|t| t == expected));
        id_matches || title_matches
    });

    let window = target_win.ok_or(CaptureError::WindowNotFound)?;
    window
        .capture_image()
        .map_err(|err| CaptureError::CaptureFailed(err.to_string()))
}

fn capture_area(
    target: &TargetSelection,
    selected_monitor: Option<&Monitor>,
) -> CaptureResult<RgbaImage> {
    let monitor = selected_monitor.ok_or(CaptureError::MonitorNotFound {
        index: target.monitor_index,
    })?;
    let full_img = monitor
        .capture_image()
        .map_err(|err| CaptureError::CaptureFailed(err.to_string()))?;

    let Some(ref reg) = target.region else {
        return Ok(full_img);
    };

    let full_w = full_img.width();
    let full_h = full_img.height();
    let crop_x = u32::try_from(reg.x.max(0))
        .unwrap_or(0)
        .min(full_w.saturating_sub(1));
    let crop_y = u32::try_from(reg.y.max(0))
        .unwrap_or(0)
        .min(full_h.saturating_sub(1));
    let crop_w = reg.width.min(full_w.saturating_sub(crop_x)).max(2);
    let crop_h = reg.height.min(full_h.saturating_sub(crop_y)).max(2);

    Ok(image::imageops::crop_imm(&full_img, crop_x, crop_y, crop_w, crop_h).to_image())
}
