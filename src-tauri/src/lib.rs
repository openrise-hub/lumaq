pub mod commands;

use commands::{
    delete_recording_file, get_config, get_encoder_capabilities, get_hotkeys, get_input_devices,
    get_monitors, get_output_devices, get_state, get_stats, get_system_audio_capability,
    get_windows, list_recordings, pause_recording, register_global_hotkeys, resume_recording,
    start_recording, stop_recording, trim_recording_file, update_config, update_hotkeys, AppState,
};
use std::time::Duration;
use tauri::{Emitter, Manager};
use tracing::{error, warn};
use tracing_subscriber::EnvFilter;

pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let app_state = AppState::new();
    let controller = app_state.session.lock().controller();
    let initial_hotkeys = app_state.hotkeys.lock().clone();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Err(err) = register_global_hotkeys(&handle, &initial_hotkeys) {
                warn!("Initial global hotkey registration skipped: {err}");
            }

            let event_rx = controller.event_receiver();
            let event_handle = app.handle().clone();
            let _bridge = std::thread::Builder::new()
                .name("lumaq-tauri-event-bridge".into())
                .spawn(move || {
                    while let Ok(event) = event_rx.recv() {
                        let _ = event_handle.emit("lumaq://core-event", &event);
                    }
                });

            let stats_handle = app.handle().clone();
            let _ticker = std::thread::Builder::new()
                .name("lumaq-tauri-stats-ticker".into())
                .spawn(move || loop {
                    std::thread::sleep(Duration::from_millis(250));
                    let state = stats_handle.state::<AppState>();
                    let is_active = state.session.lock().controller().get_state().is_recording();
                    if is_active {
                        let _ = state.session.lock().refresh_stats();
                    }
                });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
            start_recording,
            pause_recording,
            resume_recording,
            stop_recording,
            list_recordings,
            trim_recording_file,
            delete_recording_file,
            get_hotkeys,
            update_hotkeys,
        ]);

    if let Err(err) = builder.run(tauri::generate_context!()) {
        error!("Tauri runtime exited with error: {err}");
    }
}
