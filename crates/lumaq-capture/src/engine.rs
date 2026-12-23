use crate::error::{CaptureError, CaptureResult};
use crate::targets::{window_id_matches, MonitorInfo};
use chrono::Utc;
use crossbeam_channel::{Sender, TrySendError};
use image::{DynamicImage, ImageFormat, RgbaImage};
use lumaq_core::config::{sanitize_filename_prefix, AreaRegion, CaptureMode, TargetSelection};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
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
    is_paused: Arc<AtomicBool>,
    frames_dropped: Arc<AtomicU64>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl CaptureEngine {
    #[must_use]
    pub fn new() -> Self {
        Self {
            is_running: Arc::new(AtomicBool::new(false)),
            is_paused: Arc::new(AtomicBool::new(false)),
            frames_dropped: Arc::new(AtomicU64::new(0)),
            worker: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.is_paused.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn frames_dropped(&self) -> u64 {
        self.frames_dropped.load(Ordering::Relaxed)
    }

    pub fn pause(&self) {
        self.is_paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.is_paused.store(false, Ordering::SeqCst);
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_paused.store(false, Ordering::SeqCst);
        let handle = self.worker.lock().take();
        if let Some(worker) = handle {
            let _ = worker.join();
        }
    }

    pub fn start_capture(
        &self,
        target: TargetSelection,
        target_fps: u32,
        frame_tx: Sender<RawVideoFrame>,
    ) -> CaptureResult<()> {
        if self
            .is_running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(CaptureError::AlreadyRunning);
        }

        self.is_paused.store(false, Ordering::SeqCst);
        self.frames_dropped.store(0, Ordering::Relaxed);

        let fps = target_fps.clamp(1, 240);
        let ctx = CaptureLoopContext {
            running_flag: Arc::clone(&self.is_running),
            paused_flag: Arc::clone(&self.is_paused),
            frames_dropped: Arc::clone(&self.frames_dropped),
            target,
            fps,
            frame_duration: Duration::from_secs_f64(1.0 / f64::from(fps)),
            frame_tx,
        };

        let spawn_result = std::thread::Builder::new()
            .name("lumaq-capture-loop".into())
            .spawn(move || {
                run_capture_loop(&ctx);
            });

        match spawn_result {
            Ok(handle) => {
                *self.worker.lock() = Some(handle);
                Ok(())
            }
            Err(err) => {
                self.is_running.store(false, Ordering::SeqCst);
                Err(CaptureError::ThreadSpawn(err))
            }
        }
    }
}

impl Default for CaptureEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CaptureEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

struct CaptureLoopContext {
    running_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    frames_dropped: Arc<AtomicU64>,
    target: TargetSelection,
    fps: u32,
    frame_duration: Duration,
    frame_tx: Sender<RawVideoFrame>,
}

#[must_use]
pub fn compute_safe_crop_bounds(
    region: &AreaRegion,
    full_w: u32,
    full_h: u32,
) -> Option<(u32, u32, u32, u32)> {
    if full_w == 0 || full_h == 0 {
        return None;
    }

    let min_w = full_w.min(2);
    let min_h = full_h.min(2);
    let crop_w = region.width.clamp(min_w, full_w);
    let crop_h = region.height.clamp(min_h, full_h);
    let max_x = full_w.saturating_sub(crop_w);
    let max_y = full_h.saturating_sub(crop_h);
    let crop_x = u32::try_from(region.x.max(0)).unwrap_or(0).min(max_x);
    let crop_y = u32::try_from(region.y.max(0)).unwrap_or(0).min(max_y);

    Some((crop_x, crop_y, crop_w, crop_h))
}

#[must_use]
pub fn advance_frame_deadline(
    next_deadline: Instant,
    now: Instant,
    frame_duration: Duration,
) -> Instant {
    let lag_limit = next_deadline + frame_duration;
    if now >= lag_limit {
        now + frame_duration
    } else {
        lag_limit
    }
}

pub fn capture_single_frame(target: &TargetSelection) -> CaptureResult<RgbaImage> {
    let monitors = Monitor::all().unwrap_or_default();
    let selected_monitor = monitors.get(target.monitor_index);
    let mut cached_window = None;
    capture_target_frame(target, selected_monitor, &mut cached_window)
}

pub fn save_screenshot_png(
    image: &RgbaImage,
    output_dir: &Path,
    filename_prefix: &str,
) -> CaptureResult<PathBuf> {
    let prefix = sanitize_filename_prefix(filename_prefix)
        .map_err(|err| CaptureError::CaptureFailed(err.to_string()))?;
    if !output_dir.exists() {
        std::fs::create_dir_all(output_dir)?;
    }

    let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
    for suffix in 0u64..10_000 {
        let name = if suffix == 0 {
            format!("{prefix}_shot_{timestamp}.png")
        } else {
            format!("{prefix}_shot_{timestamp}_{suffix}.png")
        };
        let candidate = output_dir.join(name);
        if !candidate.exists() {
            image
                .save_with_format(&candidate, ImageFormat::Png)
                .map_err(|err| CaptureError::CaptureFailed(err.to_string()))?;
            return Ok(candidate);
        }
    }

    Err(CaptureError::CaptureFailed(
        "exhausted unique screenshot filename attempts".to_string(),
    ))
}

fn log_capture_info(msg: &str) {
    info!("{msg}");
}

fn log_capture_warn(msg: &str) {
    warn!("{msg}");
}

fn run_capture_loop(ctx: &CaptureLoopContext) {
    log_capture_info(&format!("Capture thread started at {} FPS", ctx.fps));
    let start_time = Instant::now();
    let monitors = Monitor::all().unwrap_or_default();
    let selected_monitor = monitors.get(ctx.target.monitor_index).cloned();
    let mut cached_window = if ctx.target.mode == CaptureMode::Window {
        find_target_window(&ctx.target)
    } else {
        None
    };

    let mut next_frame_instant = Instant::now();
    let mut was_paused = false;

    while ctx.running_flag.load(Ordering::Relaxed) {
        if ctx.paused_flag.load(Ordering::Relaxed) {
            was_paused = true;
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }

        if was_paused {
            was_paused = false;
            next_frame_instant = Instant::now();
        }

        let now = Instant::now();
        if now < next_frame_instant {
            let remaining = next_frame_instant.saturating_duration_since(now);
            if remaining > Duration::from_millis(1) {
                std::thread::sleep(remaining);
            }
        }
        next_frame_instant =
            advance_frame_deadline(next_frame_instant, Instant::now(), ctx.frame_duration);

        match capture_target_frame(&ctx.target, selected_monitor.as_ref(), &mut cached_window) {
            Ok(img) => emit_captured_frame(ctx, img, start_time),
            Err(err) => {
                log_capture_warn(&format!("Frame capture failed: {err}"));
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    log_capture_info("Capture thread ended cleanly");
}

fn emit_captured_frame(ctx: &CaptureLoopContext, img: RgbaImage, start_time: Instant) {
    let width = img.width();
    let height = img.height();
    let timestamp_ns = u64::try_from(start_time.elapsed().as_nanos()).unwrap_or(u64::MAX);
    let frame = RawVideoFrame {
        width,
        height,
        data: img.into_raw(),
        timestamp_ns,
    };

    match ctx.frame_tx.try_send(frame) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            let _ = ctx.frames_dropped.fetch_add(1, Ordering::Relaxed);
            debug!("Dropping captured frame due to full queue");
        }
        Err(TrySendError::Disconnected(_)) => {
            ctx.running_flag.store(false, Ordering::SeqCst);
        }
    }
}

fn capture_target_frame(
    target: &TargetSelection,
    selected_monitor: Option<&Monitor>,
    cached_window: &mut Option<Window>,
) -> CaptureResult<RgbaImage> {
    match target.mode {
        CaptureMode::FullScreen => capture_fullscreen(target.monitor_index, selected_monitor),
        CaptureMode::Window => capture_window(target, cached_window),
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

fn find_target_window(target: &TargetSelection) -> Option<Window> {
    let win_id = target.window_id.as_deref()?;
    let windows = Window::all().ok()?;

    let mut title_fallback = None;
    for window in windows {
        let app_name = window.app_name().unwrap_or_default();
        if window
            .id()
            .is_ok_and(|id| window_id_matches(id, &app_name, win_id))
        {
            return Some(window);
        }
        if title_fallback.is_none()
            && target
                .window_title
                .as_deref()
                .is_some_and(|expected| window.title().is_ok_and(|t| t == expected))
        {
            title_fallback = Some(window);
        }
    }

    title_fallback
}

fn capture_window(
    target: &TargetSelection,
    cached_window: &mut Option<Window>,
) -> CaptureResult<RgbaImage> {
    if target.window_id.is_none() {
        return Err(CaptureError::MissingWindowId);
    }

    if let Some(ref window) = *cached_window {
        if let Ok(image) = window.capture_image() {
            return Ok(image);
        }
    }

    *cached_window = find_target_window(target);
    let window = cached_window.as_ref().ok_or(CaptureError::WindowNotFound)?;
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

    let Some((crop_x, crop_y, crop_w, crop_h)) =
        compute_safe_crop_bounds(reg, full_img.width(), full_img.height())
    else {
        return Err(CaptureError::CaptureFailed(
            "monitor returned empty image".to_string(),
        ));
    };

    Ok(image::imageops::crop_imm(&full_img, crop_x, crop_y, crop_w, crop_h).to_image())
}

pub fn save_backdrop_jpeg(image: &RgbaImage, destination: &Path) -> CaptureResult<()> {
    if let Some(parent) = destination.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|err| CaptureError::CaptureFailed(err.to_string()))?;
        }
    }
    let rgb = DynamicImage::ImageRgba8(image.clone()).to_rgb8();
    rgb.save_with_format(destination, ImageFormat::Jpeg)
        .map_err(|err| CaptureError::CaptureFailed(err.to_string()))
}

pub fn capture_monitor_raw_rgba(monitor_index: usize) -> CaptureResult<(MonitorInfo, RgbaImage)> {
    let monitors = Monitor::all().map_err(|err| CaptureError::CaptureFailed(err.to_string()))?;
    let monitor = monitors
        .get(monitor_index)
        .or_else(|| monitors.first())
        .ok_or(CaptureError::MonitorNotFound {
            index: monitor_index,
        })?;
    let image = monitor
        .capture_image()
        .map_err(|err| CaptureError::CaptureFailed(err.to_string()))?;
    let info = MonitorInfo {
        id: monitor_index,
        name: monitor
            .name()
            .unwrap_or_else(|_| "Primary Display".to_string()),
        x: monitor.x().unwrap_or(0),
        y: monitor.y().unwrap_or(0),
        width: image.width(),
        height: image.height(),
        is_primary: monitor.is_primary().unwrap_or(false),
        scale_factor: monitor.scale_factor().unwrap_or(1.0),
    };
    Ok((info, image))
}

pub fn capture_monitor_backdrop_jpeg(
    monitor_index: usize,
    destination: &Path,
) -> CaptureResult<MonitorInfo> {
    let (info, image) = capture_monitor_raw_rgba(monitor_index)?;
    save_backdrop_jpeg(&image, destination)?;
    Ok(info)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{
        advance_frame_deadline, compute_safe_crop_bounds, save_backdrop_jpeg, save_screenshot_png,
        CaptureEngine,
    };
    use crossbeam_channel::bounded;
    use image::RgbaImage;
    use lumaq_core::config::{AreaRegion, CaptureMode, TargetSelection};
    use std::time::{Duration, Instant};

    #[test]
    fn saves_valid_png_screenshot_without_collisions() {
        let dir = std::env::temp_dir().join("lumaq_screenshot_test");
        let _ = std::fs::remove_dir_all(&dir);
        let img = RgbaImage::from_raw(4, 4, vec![255u8; 4 * 4 * 4]).unwrap();

        let first = save_screenshot_png(&img, &dir, "Capture").unwrap();
        let second = save_screenshot_png(&img, &dir, "Capture").unwrap();
        assert_ne!(first, second);

        let bytes = std::fs::read(&first).unwrap();
        assert_eq!(
            bytes.get(0..8),
            Some([137, 80, 78, 71, 13, 10, 26, 10].as_slice())
        );
        assert!(save_screenshot_png(&img, &dir, "../bad").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saves_valid_jpeg_backdrop_from_rgba_frame() {
        let path = std::env::temp_dir().join("lumaq_backdrop_test.jpg");
        let _ = std::fs::remove_file(&path);
        let img = RgbaImage::from_raw(8, 8, vec![120u8; 8 * 8 * 4]).unwrap();
        save_backdrop_jpeg(&img, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes.get(0..2), Some([0xFF, 0xD8].as_slice()));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn crop_bounds_stay_within_image_edges() {
        let edge = AreaRegion {
            x: 1919,
            y: 1079,
            width: 100,
            height: 100,
        };
        let (x, y, w, h) = compute_safe_crop_bounds(&edge, 1920, 1080).unwrap();
        assert!(x + w <= 1920);
        assert!(y + h <= 1080);
        assert_eq!(w, 100);
        assert_eq!(h, 100);
        assert_eq!(x, 1820);
        assert_eq!(y, 980);
    }

    #[test]
    fn crop_bounds_handle_tiny_and_zero_images() {
        let region = AreaRegion {
            x: -50,
            y: -10,
            width: 500,
            height: 500,
        };
        assert!(compute_safe_crop_bounds(&region, 0, 1080).is_none());
        assert_eq!(compute_safe_crop_bounds(&region, 1, 1), Some((0, 0, 1, 1)));
    }

    #[test]
    fn clamps_frame_pacing_drift_after_lag() {
        let frame_duration = Duration::from_millis(16);
        let old_deadline = Instant::now();
        let after_lag = old_deadline + Duration::from_secs(2);
        let next = advance_frame_deadline(old_deadline, after_lag, frame_duration);
        assert_eq!(next, after_lag + frame_duration);
    }

    #[test]
    fn rejects_duplicate_concurrent_start_and_joins_cleanly() {
        let engine = CaptureEngine::new();
        let (tx, _rx) = bounded(4);
        let target = TargetSelection {
            mode: CaptureMode::Window,
            monitor_index: 0,
            window_id: None,
            window_title: None,
            region: None,
        };
        engine
            .start_capture(target.clone(), 30, tx.clone())
            .unwrap();
        assert!(engine.is_active());
        engine.pause();
        assert!(engine.is_paused());
        engine.resume();
        assert!(!engine.is_paused());

        let second = engine.start_capture(target, 30, tx);
        assert!(second.is_err());

        engine.stop();
        assert!(!engine.is_active());
        assert!(!engine.is_paused());
    }
}
