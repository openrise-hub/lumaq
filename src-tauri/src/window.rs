#![allow(clippy::needless_pass_by_value)]

use crate::commands::AppState;
use lumaq_core::{AppConfig, AreaRegion, CaptureMode};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State, WebviewUrl, WebviewWindowBuilder};

const AREA_OVERLAY_LABEL: &str = "area-selector";
const MAIN_WINDOW_LABEL: &str = "main";
const COMPACT_WIDTH: f64 = 460.0;
const COMPACT_HEIGHT: f64 = 84.0;
const STUDIO_MIN_WIDTH: f64 = 960.0;
const STUDIO_MIN_HEIGHT: f64 = 680.0;
const STUDIO_WIDTH: f64 = 1240.0;
const STUDIO_HEIGHT: f64 = 820.0;

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn open_area_selector_window(app: &AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window(AREA_OVERLAY_LABEL) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let _overlay = WebviewWindowBuilder::new(
        app,
        AREA_OVERLAY_LABEL,
        WebviewUrl::App("index.html?overlay=area".into()),
    )
    .title("Select Capture Area")
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .fullscreen(true)
    .resizable(false)
    .skip_taskbar(true)
    .build()
    .map_err(|err| err.to_string())?;

    Ok(())
}

#[tauri::command]
pub fn open_area_selector(app: AppHandle) -> Result<(), String> {
    open_area_selector_window(&app)
}

#[tauri::command]
pub fn complete_area_selection(
    app: AppHandle,
    state: State<'_, AppState>,
    region: AreaRegion,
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

    if let Some(overlay) = app.get_webview_window(AREA_OVERLAY_LABEL) {
        let _ = overlay.close();
    }
    show_main_window(&app);
    let _ = app.emit("lumaq://area-selected", &updated);
    Ok(updated)
}

#[tauri::command]
pub fn cancel_area_selection(app: AppHandle) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window(AREA_OVERLAY_LABEL) {
        let _ = overlay.close();
    }
    show_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn set_compact_mode(app: AppHandle, compact: bool) -> Result<(), String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;

    if compact {
        window
            .set_min_size(Some(LogicalSize::new(420.0, 76.0)))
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
