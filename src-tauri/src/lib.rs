pub mod commands;
pub mod tray;
pub mod window;

use commands::{
    delete_recording_file, get_area_overlay_context, get_audio_levels, get_config,
    get_encoder_capabilities, get_hotkeys, get_input_devices, get_monitors, get_output_devices,
    get_state, get_stats, get_system_audio_capability, get_windows, list_recordings,
    pause_recording, pick_output_folder, register_global_hotkeys, resume_recording,
    reveal_in_folder, start_audio_monitor, start_recording, stop_audio_monitor, stop_recording,
    take_screenshot, trim_recording_file, update_config, update_hotkeys, AppState,
    AudioLevelPayload,
};
use std::time::Duration;
use tauri::{Emitter, Manager};
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;
use tray::setup_system_tray;
use window::{
    cancel_area_selection, complete_area_selection, open_area_selector, set_compact_mode,
};

fn log_app_warn(msg: &str) {
    warn!("{msg}");
}

fn log_app_error(msg: &str) {
    error!("{msg}");
}

pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let app_state = AppState::new();
    let controller = app_state.session.lock().controller();
    let initial_hotkeys = app_state.hotkeys.lock().clone();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Err(err) = register_global_hotkeys(&handle, &initial_hotkeys) {
                log_app_warn(&format!(
                    "Initial global hotkey registration skipped: {err}"
                ));
            }
            if let Err(err) = setup_system_tray(&handle) {
                log_app_warn(&format!("System tray initialization skipped: {err}"));
            }

            spawn_event_bridge(&handle, &controller);
            spawn_telemetry_ticker(&handle);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_area_overlay_context,
            get_config,
            update_config,
            get_state,
            get_stats,
            get_monitors,
            get_windows,
            get_input_devices,
            get_output_devices,
            get_system_audio_capability,
            get_encoder_capabilities,
            start_audio_monitor,
            stop_audio_monitor,
            get_audio_levels,
            start_recording,
            pause_recording,
            resume_recording,
            stop_recording,
            take_screenshot,
            pick_output_folder,
            reveal_in_folder,
            open_area_selector,
            complete_area_selection,
            cancel_area_selection,
            set_compact_mode,
            list_recordings,
            trim_recording_file,
            delete_recording_file,
            get_hotkeys,
            update_hotkeys,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        log_app_error(&format!("Tauri runtime exited with error: {err}"));
    }
}

fn spawn_event_bridge(handle: &tauri::AppHandle, controller: &lumaq_core::CoreController) {
    let event_rx = controller.event_receiver();
    let event_handle = handle.clone();
    let _bridge = std::thread::Builder::new()
        .name("lumaq-tauri-event-bridge".into())
        .spawn(move || {
            while let Ok(event) = event_rx.recv() {
                let _ = event_handle.emit("lumaq://core-event", &event);
            }
        });
}

fn spawn_telemetry_ticker(handle: &tauri::AppHandle) {
    let stats_handle = handle.clone();
    let _ticker = std::thread::Builder::new()
        .name("lumaq-tauri-stats-ticker".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_millis(160));
            let state = stats_handle.state::<AppState>();
            let session = state.session.lock();
            if session.controller().get_state().is_recording() {
                let _ = session.refresh_stats();
            } else if state.is_monitoring_audio() {
                let (mic_db, system_db) = session.audio_meter_levels();
                drop(session);
                let payload = AudioLevelPayload { mic_db, system_db };
                let _ = stats_handle.emit("lumaq://audio-levels", &payload);
            }
        });
}
