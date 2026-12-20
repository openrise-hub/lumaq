use crate::window::{open_area_selector_window, show_main_window};
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter};
use tracing::warn;

const ID_TOGGLE_RECORD: &str = "tray-toggle-record";
const ID_TOGGLE_PAUSE: &str = "tray-toggle-pause";
const ID_SCREENSHOT: &str = "tray-screenshot";
const ID_SELECT_AREA: &str = "tray-select-area";
const ID_TOGGLE_MINI: &str = "tray-toggle-mini";
const ID_SHOW_STUDIO: &str = "tray-show-studio";
const ID_QUIT: &str = "tray-quit";

pub fn setup_system_tray(app: &AppHandle) -> Result<(), String> {
    let toggle_record = MenuItemBuilder::with_id(ID_TOGGLE_RECORD, "Start / Stop Recording")
        .build(app)
        .map_err(|err| err.to_string())?;
    let toggle_pause = MenuItemBuilder::with_id(ID_TOGGLE_PAUSE, "Pause / Resume")
        .build(app)
        .map_err(|err| err.to_string())?;
    let screenshot = MenuItemBuilder::with_id(ID_SCREENSHOT, "Take Screenshot")
        .build(app)
        .map_err(|err| err.to_string())?;
    let sep_primary = PredefinedMenuItem::separator(app).map_err(|err| err.to_string())?;
    let select_area = MenuItemBuilder::with_id(ID_SELECT_AREA, "Select Screen Area")
        .build(app)
        .map_err(|err| err.to_string())?;
    let toggle_mini = MenuItemBuilder::with_id(ID_TOGGLE_MINI, "Toggle Mini Mode")
        .build(app)
        .map_err(|err| err.to_string())?;
    let show_studio = MenuItemBuilder::with_id(ID_SHOW_STUDIO, "Show Lumaq Studio")
        .build(app)
        .map_err(|err| err.to_string())?;
    let sep_footer = PredefinedMenuItem::separator(app).map_err(|err| err.to_string())?;
    let quit = MenuItemBuilder::with_id(ID_QUIT, "Quit Lumaq")
        .build(app)
        .map_err(|err| err.to_string())?;

    let menu = MenuBuilder::new(app)
        .items(&[
            &toggle_record,
            &toggle_pause,
            &screenshot,
            &sep_primary,
            &select_area,
            &toggle_mini,
            &show_studio,
            &sep_footer,
            &quit,
        ])
        .build()
        .map_err(|err| err.to_string())?;

    let mut builder = TrayIconBuilder::with_id("lumaq-tray")
        .menu(&menu)
        .tooltip("Lumaq Screen Recorder")
        .show_menu_on_left_click(false)
        .on_menu_event(|handle, event| handle_tray_menu_event(handle, event.id().as_ref()))
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let _tray = builder.build(app).map_err(|err| err.to_string())?;
    Ok(())
}

fn handle_tray_menu_event(app: &AppHandle, menu_id: &str) {
    match menu_id {
        ID_TOGGLE_RECORD => {
            let _ = app.emit("lumaq://hotkey", "toggleRecord");
        }
        ID_TOGGLE_PAUSE => {
            let _ = app.emit("lumaq://hotkey", "togglePause");
        }
        ID_SCREENSHOT => {
            let _ = app.emit("lumaq://hotkey", "takeScreenshot");
        }
        ID_SELECT_AREA => {
            let handle = app.clone();
            let _task = tauri::async_runtime::spawn(async move {
                if let Err(err) = open_area_selector_window(handle).await {
                    warn!("Failed to open area selector from tray: {err}");
                }
            });
        }
        ID_TOGGLE_MINI => {
            show_main_window(app);
            let _ = app.emit("lumaq://tray-action", "toggleMiniMode");
        }
        ID_SHOW_STUDIO => {
            show_main_window(app);
        }
        ID_QUIT => {
            app.exit(0);
        }
        _ => {}
    }
}
