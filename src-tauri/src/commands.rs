#![allow(clippy::needless_pass_by_value)]

use chrono::Utc;
use lumaq_audio::{
    list_input_devices, list_output_devices, system_audio_capability, AudioDeviceInfo,
    SystemAudioCapability,
};
use lumaq_capture::{list_monitors, list_windows, MonitorInfo, WindowInfo};
use lumaq_core::{AppConfig, AreaRegion, ConfigStore, RecordingState, RecordingStats};
use lumaq_encoder::{
    trim_recording, EncodingSummary, HardwareEncoderCapabilities, RecordingSession,
};
use lumaq_overlay::GlobalHotkeyBindings;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use tracing::warn;

const HOTKEYS_FILE_NAME: &str = "hotkeys.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaOverlayContext {
    pub monitor_index: usize,
    pub monitor_width: u32,
    pub monitor_height: u32,
    pub backdrop_path: Option<String>,
    pub initial_region: Option<AreaRegion>,
}

#[derive(Debug)]
pub struct AppState {
    pub session: Mutex<RecordingSession>,
    pub hotkeys: Mutex<GlobalHotkeyBindings>,
    pub store: ConfigStore,
    pub area_overlay: Mutex<Option<AreaOverlayContext>>,
    monitoring_audio: AtomicBool,
}

impl AppState {
    #[must_use]
    pub fn new() -> Self {
        Self::with_store(ConfigStore::default_location())
    }

    #[must_use]
    pub fn with_store(store: ConfigStore) -> Self {
        let persisted_config = store.load_config();
        let persisted_hotkeys = store
            .load_json::<GlobalHotkeyBindings>(HOTKEYS_FILE_NAME)
            .filter(|bindings| bindings.validate().is_ok())
            .unwrap_or_default();

        Self {
            session: Mutex::new(RecordingSession::new(Some(persisted_config))),
            hotkeys: Mutex::new(persisted_hotkeys),
            store,
            area_overlay: Mutex::new(None),
            monitoring_audio: AtomicBool::new(false),
        }
    }

    #[must_use]
    pub fn is_monitoring_audio(&self) -> bool {
        self.monitoring_audio.load(Ordering::Relaxed)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingFileInfo {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: u64,
    pub format: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioLevelPayload {
    pub mic_db: f32,
    pub system_db: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotResult {
    pub path: String,
    pub copied_to_clipboard: bool,
}

#[tauri::command]
#[must_use]
pub fn get_area_overlay_context(state: State<'_, AppState>) -> Option<AreaOverlayContext> {
    state.area_overlay.lock().clone()
}

#[tauri::command]
#[must_use]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.session.lock().controller().get_config()
}

#[tauri::command]
pub fn update_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    config.validate().map_err(|err| err.to_string())?;
    let session = state.session.lock();
    let updated = session
        .controller()
        .update_config_validated(|current| {
            *current = config;
        })
        .map_err(|err| err.to_string())?;

    state
        .store
        .save_config(&updated)
        .map_err(|err| err.to_string())?;

    if state.is_monitoring_audio() && !session.controller().get_state().is_recording() {
        if let Err(err) = session.start_audio_monitor() {
            warn!("Idle audio monitor reload skipped: {err}");
        }
    }

    Ok(updated)
}

#[tauri::command]
#[must_use]
pub fn get_state(state: State<'_, AppState>) -> RecordingState {
    state.session.lock().controller().get_state()
}

#[tauri::command]
#[must_use]
pub fn get_stats(state: State<'_, AppState>) -> RecordingStats {
    state.session.lock().refresh_stats()
}

#[tauri::command]
#[must_use]
pub fn get_monitors() -> Vec<MonitorInfo> {
    list_monitors()
}

#[tauri::command]
#[must_use]
pub fn get_windows() -> Vec<WindowInfo> {
    list_windows()
}

#[tauri::command]
#[must_use]
pub fn get_input_devices() -> Vec<AudioDeviceInfo> {
    list_input_devices()
}

#[tauri::command]
#[must_use]
pub fn get_output_devices() -> Vec<AudioDeviceInfo> {
    list_output_devices()
}

#[tauri::command]
#[must_use]
pub fn get_system_audio_capability() -> SystemAudioCapability {
    system_audio_capability()
}

#[tauri::command]
#[must_use]
pub fn get_encoder_capabilities(state: State<'_, AppState>) -> HardwareEncoderCapabilities {
    state.session.lock().refresh_capabilities().clone()
}

#[tauri::command]
pub fn start_audio_monitor(state: State<'_, AppState>) -> Result<(), String> {
    state.monitoring_audio.store(true, Ordering::SeqCst);
    state
        .session
        .lock()
        .start_audio_monitor()
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn stop_audio_monitor(state: State<'_, AppState>) {
    state.monitoring_audio.store(false, Ordering::SeqCst);
    state.session.lock().stop_audio_monitor();
}

#[tauri::command]
#[must_use]
pub fn get_audio_levels(state: State<'_, AppState>) -> AudioLevelPayload {
    let (mic_db, system_db) = state.session.lock().audio_meter_levels();
    AudioLevelPayload { mic_db, system_db }
}

#[tauri::command]
pub fn start_recording(state: State<'_, AppState>) -> Result<String, String> {
    let path = state
        .session
        .lock()
        .start()
        .map_err(|err| err.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn pause_recording(state: State<'_, AppState>) -> Result<(), String> {
    state.session.lock().pause().map_err(|err| err.to_string())
}

#[tauri::command]
pub fn resume_recording(state: State<'_, AppState>) -> Result<(), String> {
    state.session.lock().resume().map_err(|err| err.to_string())
}

#[tauri::command]
pub fn stop_recording(state: State<'_, AppState>) -> Result<EncodingSummary, String> {
    let session = state.session.lock();
    let summary = session.stop().map_err(|err| err.to_string())?;
    if state.is_monitoring_audio() {
        if let Err(err) = session.start_audio_monitor() {
            warn!("Idle audio monitor restart skipped: {err}");
        }
    }
    Ok(summary)
}

#[tauri::command]
pub fn take_screenshot(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ScreenshotResult, String> {
    let path = state
        .session
        .lock()
        .take_screenshot()
        .map_err(|err| err.to_string())?;

    let copied_to_clipboard = copy_png_to_clipboard(&app, &path);
    let result = ScreenshotResult {
        path: path.to_string_lossy().to_string(),
        copied_to_clipboard,
    };
    let _ = app.emit("lumaq://screenshot-saved", &result);
    Ok(result)
}

#[tauri::command]
pub async fn pick_output_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let current_dir = state
        .session
        .lock()
        .controller()
        .get_config()
        .output
        .output_dir;

    let (tx, rx) = mpsc::channel();
    let mut dialog = app.dialog().file().set_title("Choose Recordings Folder");
    if current_dir.exists() {
        dialog = dialog.set_directory(&current_dir);
    }
    dialog.pick_folder(move |selected| {
        let _ = tx.send(selected);
    });

    let selected = tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten())
        .await
        .map_err(|err| err.to_string())?;

    let Some(file_path) = selected else {
        return Ok(None);
    };

    let chosen_dir = file_path.into_path().map_err(|err| err.to_string())?;
    let updated = state
        .session
        .lock()
        .controller()
        .update_config_validated(|current| {
            current.output.output_dir.clone_from(&chosen_dir);
        })
        .map_err(|err| err.to_string())?;

    state
        .store
        .save_config(&updated)
        .map_err(|err| err.to_string())?;

    Ok(Some(chosen_dir.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn reveal_in_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    file_path: Option<String>,
) -> Result<(), String> {
    let output_dir = state
        .session
        .lock()
        .controller()
        .get_config()
        .output
        .output_dir;

    if let Some(candidate) = file_path {
        let target = resolve_allowed_reveal_path(&output_dir, Path::new(&candidate))?;
        return app
            .opener()
            .reveal_item_in_dir(&target)
            .map_err(|err| err.to_string());
    }

    if !output_dir.exists() {
        std::fs::create_dir_all(&output_dir).map_err(|err| err.to_string())?;
    }

    app.opener()
        .open_path(output_dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn list_recordings(state: State<'_, AppState>) -> Result<Vec<RecordingFileInfo>, String> {
    let output_dir = state
        .session
        .lock()
        .controller()
        .get_config()
        .output
        .output_dir;
    if !output_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = std::fs::read_dir(&output_dir).map_err(|err| err.to_string())?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(info) = recording_file_info(&path) {
            files.push(info);
        }
    }

    files.sort_by_key(|info| std::cmp::Reverse(info.modified_ms));
    Ok(files)
}

#[tauri::command]
pub fn trim_recording_file(
    state: State<'_, AppState>,
    input_path: String,
    start_seconds: f64,
    end_seconds: f64,
) -> Result<RecordingFileInfo, String> {
    let output_dir = state
        .session
        .lock()
        .controller()
        .get_config()
        .output
        .output_dir;
    let source = resolve_allowed_recording_path(&output_dir, Path::new(&input_path))?;
    let ext = source.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("recording");
    let stamp = Utc::now().format("%Y%m%d_%H%M%S");
    let destination = output_dir.join(format!("{stem}_trim_{stamp}.{ext}"));

    let _bytes = trim_recording(&source, &destination, start_seconds, end_seconds)
        .map_err(|err| err.to_string())?;

    recording_file_info(&destination).ok_or_else(|| "trimmed output file was not found".to_string())
}

#[tauri::command]
pub fn delete_recording_file(state: State<'_, AppState>, file_path: String) -> Result<(), String> {
    let output_dir = state
        .session
        .lock()
        .controller()
        .get_config()
        .output
        .output_dir;
    let target = resolve_allowed_recording_path(&output_dir, Path::new(&file_path))?;
    std::fs::remove_file(target).map_err(|err| err.to_string())
}

#[tauri::command]
#[must_use]
pub fn get_hotkeys(state: State<'_, AppState>) -> GlobalHotkeyBindings {
    state.hotkeys.lock().clone()
}

#[tauri::command]
pub fn update_hotkeys(
    app: AppHandle,
    state: State<'_, AppState>,
    bindings: GlobalHotkeyBindings,
) -> Result<GlobalHotkeyBindings, String> {
    bindings.validate().map_err(|err| err.to_string())?;
    register_global_hotkeys(&app, &bindings)?;
    state
        .store
        .save_json(HOTKEYS_FILE_NAME, &bindings)
        .map_err(|err| err.to_string())?;
    let mut stored = state.hotkeys.lock();
    *stored = bindings.clone();
    drop(stored);
    Ok(bindings)
}

pub fn register_global_hotkeys(
    app: &AppHandle,
    bindings: &GlobalHotkeyBindings,
) -> Result<(), String> {
    let manager = app.global_shortcut();
    if let Err(err) = manager.unregister_all() {
        warn!("Failed to clear prior global shortcuts: {err}");
    }

    let entries = [
        (bindings.toggle_record.as_str(), "toggleRecord"),
        (bindings.toggle_pause.as_str(), "togglePause"),
        (bindings.toggle_webcam.as_str(), "toggleWebcam"),
        (bindings.take_screenshot.as_str(), "takeScreenshot"),
    ];

    for (shortcut_text, action_name) in entries {
        let action = action_name.to_string();
        manager
            .on_shortcut(shortcut_text, move |handle, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    let _ = handle.emit("lumaq://hotkey", &action);
                }
            })
            .map_err(|err| format!("failed to register shortcut '{shortcut_text}': {err}"))?;
    }

    Ok(())
}

fn log_cmd_warn(msg: &str) {
    warn!("{msg}");
}

fn copy_png_to_clipboard(app: &AppHandle, path: &Path) -> bool {
    match tauri::image::Image::from_path(path) {
        Ok(image) => match app.clipboard().write_image(&image) {
            Ok(()) => true,
            Err(err) => {
                log_cmd_warn(&format!("Clipboard image write skipped: {err}"));
                false
            }
        },
        Err(err) => {
            log_cmd_warn(&format!("Failed to decode screenshot for clipboard: {err}"));
            false
        }
    }
}

fn recording_file_info(path: &Path) -> Option<RecordingFileInfo> {
    if !path.is_file() {
        return None;
    }
    let name = path.file_name()?.to_str()?.to_string();
    if name.starts_with('.') {
        return None;
    }
    let format = path.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(format.as_str(), "mp4" | "mkv" | "webm" | "gif") {
        return None;
    }

    let meta = std::fs::metadata(path).ok()?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|dur| u64::try_from(dur.as_millis()).ok())
        .unwrap_or(0);

    Some(RecordingFileInfo {
        name,
        path: path.to_string_lossy().to_string(),
        size_bytes: meta.len(),
        modified_ms,
        format,
    })
}

fn resolve_allowed_recording_path(output_dir: &Path, candidate: &Path) -> Result<PathBuf, String> {
    resolve_allowed_path(output_dir, candidate, &["mp4", "mkv", "webm", "gif"])
}

fn resolve_allowed_reveal_path(output_dir: &Path, candidate: &Path) -> Result<PathBuf, String> {
    resolve_allowed_path(output_dir, candidate, &["mp4", "mkv", "webm", "gif", "png"])
}

fn resolve_allowed_path(
    output_dir: &Path,
    candidate: &Path,
    allowed_extensions: &[&str],
) -> Result<PathBuf, String> {
    let canonical_dir = std::fs::canonicalize(output_dir).map_err(|err| err.to_string())?;
    let canonical_file = std::fs::canonicalize(candidate).map_err(|err| err.to_string())?;
    if !canonical_file.starts_with(&canonical_dir) {
        return Err("file path must reside inside the configured output directory".to_string());
    }

    let is_allowed = canonical_file
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            let lower = ext.to_ascii_lowercase();
            allowed_extensions.contains(&lower.as_str())
        });
    if !is_allowed {
        return Err("unsupported file extension".to_string());
    }

    Ok(canonical_file)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::{resolve_allowed_reveal_path, AppState, HOTKEYS_FILE_NAME};
    use lumaq_core::{ConfigStore, VideoFormat};
    use lumaq_overlay::GlobalHotkeyBindings;

    #[test]
    fn app_state_reloads_persisted_config_and_hotkeys() {
        let dir = std::env::temp_dir().join("lumaq_desktop_state_persist");
        let _ = std::fs::remove_dir_all(&dir);
        let store = ConfigStore::with_dir(dir.clone());

        let mut cfg = lumaq_core::AppConfig::default();
        cfg.output.format = VideoFormat::Webm;
        cfg.video.fps = 30;
        store.save_config(&cfg).unwrap();

        let bindings = GlobalHotkeyBindings {
            toggle_record: "Ctrl+Alt+R".to_string(),
            toggle_pause: "Ctrl+Alt+P".to_string(),
            toggle_webcam: "Ctrl+Alt+C".to_string(),
            take_screenshot: "Ctrl+Alt+S".to_string(),
        };
        store.save_json(HOTKEYS_FILE_NAME, &bindings).unwrap();

        let state = AppState::with_store(store);
        let loaded_cfg = state.session.lock().controller().get_config();
        let loaded_keys = state.hotkeys.lock().clone();

        assert_eq!(loaded_cfg.output.format, VideoFormat::Webm);
        assert_eq!(loaded_cfg.video.fps, 30);
        assert_eq!(loaded_keys.toggle_record, "Ctrl+Alt+R");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reveal_path_allows_media_and_screenshots_inside_output_dir() {
        let dir = std::env::temp_dir().join("lumaq_reveal_path_check");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let png = dir.join("shot.png");
        let bad = dir.join("script.sh");
        std::fs::write(&png, b"png").unwrap();
        std::fs::write(&bad, b"sh").unwrap();

        assert!(resolve_allowed_reveal_path(&dir, &png).is_ok());
        assert!(resolve_allowed_reveal_path(&dir, &bad).is_err());

        let outside = std::env::temp_dir().join("lumaq_outside.png");
        std::fs::write(&outside, b"png").unwrap();
        assert!(resolve_allowed_reveal_path(&dir, &outside).is_err());

        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
