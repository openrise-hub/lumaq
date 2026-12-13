#![allow(clippy::needless_pass_by_value)]

use chrono::Utc;
use lumaq_audio::{
    list_input_devices, list_output_devices, system_audio_capability, AudioDeviceInfo,
    SystemAudioCapability,
};
use lumaq_capture::{list_monitors, list_windows, MonitorInfo, WindowInfo};
use lumaq_core::{AppConfig, RecordingState, RecordingStats};
use lumaq_encoder::{
    trim_recording, EncodingSummary, HardwareEncoderCapabilities, RecordingSession,
};
use lumaq_overlay::GlobalHotkeyBindings;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tracing::warn;

#[derive(Debug)]
pub struct AppState {
    pub session: Mutex<RecordingSession>,
    pub hotkeys: Mutex<GlobalHotkeyBindings>,
}

impl AppState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            session: Mutex::new(RecordingSession::new(None)),
            hotkeys: Mutex::new(GlobalHotkeyBindings::default()),
        }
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

#[tauri::command]
#[must_use]
pub fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.session.lock().controller().get_config()
}

#[tauri::command]
pub fn update_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    config.validate().map_err(|err| err.to_string())?;
    let controller = state.session.lock().controller();
    controller
        .update_config_validated(|current| {
            *current = config;
        })
        .map_err(|err| err.to_string())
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
    state.session.lock().stop().map_err(|err| err.to_string())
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
    let canonical_dir = std::fs::canonicalize(output_dir).map_err(|err| err.to_string())?;
    let canonical_file = std::fs::canonicalize(candidate).map_err(|err| err.to_string())?;
    if !canonical_file.starts_with(&canonical_dir) {
        return Err("file path must reside inside the configured output directory".to_string());
    }

    let is_media = canonical_file
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp4" | "mkv" | "webm" | "gif"
            )
        });
    if !is_media {
        return Err("unsupported recording file extension".to_string());
    }

    Ok(canonical_file)
}
