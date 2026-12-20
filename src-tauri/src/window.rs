#![allow(clippy::needless_pass_by_value)]

use crate::commands::{AppState, AreaOverlayContext};
use chrono::Utc;
use lumaq_capture::capture_monitor_backdrop_jpeg;
use lumaq_core::{AppConfig, AreaRegion, CaptureMode};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};

const AREA_OVERLAY_LABEL: &str = "area-selector";
const MAIN_WINDOW_LABEL: &str = "main";
const COMPACT_WIDTH: f64 = 440.0;
const COMPACT_HEIGHT: f64 = 76.0;
const STUDIO_MIN_WIDTH: f64 = 640.0;
const STUDIO_MIN_HEIGHT: f64 = 360.0;
const STUDIO_WIDTH: f64 = 760.0;
const STUDIO_HEIGHT: f64 = 430.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaSelectionPayload {
    pub config: AppConfig,
    pub start_immediately: bool,
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub async fn open_area_selector_window(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(AREA_OVERLAY_LABEL) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let (monitor_index, initial_region, previous_backdrop) = {
        let state = app.state::<AppState>();
        let cfg = state.session.lock().controller().get_config();
        let prev = state
            .area_overlay
            .lock()
            .as_ref()
            .and_then(|ctx| ctx.backdrop_path.clone());
        (cfg.target.monitor_index, cfg.target.region, prev)
    };

    if let Some(prev_path) = previous_backdrop {
        let _ = std::fs::remove_file(prev_path);
    }

    if let Some(main_window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = main_window.hide();
    }

    let backdrop_path: PathBuf = std::env::temp_dir().join(format!(
        "lumaq_area_backdrop_{}.jpg",
        Utc::now().timestamp_millis()
    ));
    let capture_path = backdrop_path.clone();

    let capture_result = tauri::async_runtime::spawn_blocking(move || {
        std::thread::sleep(Duration::from_millis(140));
        capture_monitor_backdrop_jpeg(monitor_index, &capture_path)
    })
    .await
    .map_err(|err| err.to_string())?;

    let monitor = match capture_result {
        Ok(info) => info,
        Err(err) => {
            show_main_window(&app);
            return Err(err.to_string());
        }
    };

    {
        let state = app.state::<AppState>();
        *state.area_overlay.lock() = Some(AreaOverlayContext {
            monitor_index,
            monitor_width: monitor.width,
            monitor_height: monitor.height,
            backdrop_path: Some(backdrop_path.to_string_lossy().to_string()),
            initial_region,
        });
    }

    build_overlay_window(&app, &monitor)
}

fn build_overlay_window(
    app: &AppHandle,
    monitor: &lumaq_capture::MonitorInfo,
) -> Result<(), String> {
    let overlay = WebviewWindowBuilder::new(
        app,
        AREA_OVERLAY_LABEL,
        WebviewUrl::App("index.html?overlay=area".into()),
    )
    .title("Select Capture Area")
    .decorations(false)
    .always_on_top(true)
    .resizable(false)
    .skip_taskbar(true)
    .shadow(false)
    .visible(false)
    .build()
    .map_err(|err| {
        show_main_window(app);
        err.to_string()
    })?;

    let _ = overlay.set_position(PhysicalPosition::new(monitor.x, monitor.y));
    let _ = overlay.set_size(PhysicalSize::new(monitor.width, monitor.height));
    let _ = overlay.show();
    let _ = overlay.set_focus();

    let restore_handle = app.clone();
    overlay.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            cleanup_backdrop(&restore_handle);
            show_main_window(&restore_handle);
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn open_area_selector(app: AppHandle) -> Result<(), String> {
    open_area_selector_window(app).await
}

#[tauri::command]
pub fn complete_area_selection(
    app: AppHandle,
    state: State<'_, AppState>,
    region: AreaRegion,
    start_immediately: Option<bool>,
) -> Result<AppConfig, String> {
    if region.width < 2 || region.height < 2 {
        return Err("selected area must be at least 2x2 pixels".to_string());
    }

    let updated = state
        .session
        .lock()
        .controller()
        .update_config_validated(|current| {
            current.target.mode = CaptureMode::Area;
            current.target.region = Some(region);
        })
        .map_err(|err| err.to_string())?;

    state
        .store
        .save_config(&updated)
        .map_err(|err| err.to_string())?;

    let launch_now = start_immediately.unwrap_or(false);
    if launch_now {
        let _ = apply_compact_window(&app, true);
    }

    if let Some(overlay) = app.get_webview_window(AREA_OVERLAY_LABEL) {
        let _ = overlay.close();
    }
    cleanup_backdrop(&app);
    show_main_window(&app);

    let payload = AreaSelectionPayload {
        config: updated.clone(),
        start_immediately: launch_now,
    };
    let _ = app.emit("lumaq://area-selected", &payload);
    Ok(updated)
}

#[tauri::command]
pub fn cancel_area_selection(app: AppHandle) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window(AREA_OVERLAY_LABEL) {
        let _ = overlay.close();
    }
    cleanup_backdrop(&app);
    show_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn set_compact_mode(app: AppHandle, compact: bool) -> Result<(), String> {
    apply_compact_window(&app, compact)
}

fn apply_compact_window(app: &AppHandle, compact: bool) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;

    if compact {
        window
            .set_min_size(Some(LogicalSize::new(400.0, 68.0)))
            .map_err(|err| err.to_string())?;
        window
            .set_size(LogicalSize::new(COMPACT_WIDTH, COMPACT_HEIGHT))
            .map_err(|err| err.to_string())?;
        window
            .set_always_on_top(true)
            .map_err(|err| err.to_string())?;
    } else {
        window
            .set_always_on_top(false)
            .map_err(|err| err.to_string())?;
        window
            .set_min_size(Some(LogicalSize::new(STUDIO_MIN_WIDTH, STUDIO_MIN_HEIGHT)))
            .map_err(|err| err.to_string())?;
        window
            .set_size(LogicalSize::new(STUDIO_WIDTH, STUDIO_HEIGHT))
            .map_err(|err| err.to_string())?;
    }

    Ok(())
}

fn cleanup_backdrop(app: &AppHandle) {
    let state = app.state::<AppState>();
    let backdrop = state
        .area_overlay
        .lock()
        .take()
        .and_then(|ctx| ctx.backdrop_path);
    if let Some(path) = backdrop {
        let _ = std::fs::remove_file(path);
    }
}
