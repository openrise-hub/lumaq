use crate::desktop_hooks::{DesktopAction, DesktopHooks};
use crate::platform::{
    copy_png_to_clipboard, open_media_file, pick_output_folder, reveal_in_folder,
};
use crate::state::{
    list_recordings_in_dir, resolve_allowed_path, AppTab, CaptureProfile, RecordingFileInfo,
    ToastNotice, UiPreferences, HOTKEYS_FILE_NAME, RECORDING_EXTENSIONS, UI_PREFS_FILE_NAME,
};
use crate::theme::{apply_theme, LogoStatus, Palette};
use crate::views::area_overlay::{AreaOverlaySession, OverlayOutcome};
use crate::views::capture_bar::{render_capture_bar, CaptureBarAction, CaptureBarView};
use crate::views::hud::{
    render_active_recording_bar, render_countdown, render_mini_bar, render_toast, HudAction,
    RecordingHudState, ToastAction,
};
use crate::views::library::{render_library, LibraryAction, LibraryViewState};
use crate::views::settings::{render_settings_window, SettingsAction, SettingsState};
use crate::views::top_bar::{render_top_bar, TopBarAction, TopBarState};
use chrono::Utc;
use eframe::{App, Frame};
use egui::{CentralPanel, Context, Margin, Ui, Vec2, ViewportCommand, WindowLevel};
use lumaq_audio::{list_input_devices, list_output_devices, system_audio_capability};
use lumaq_capture::{list_monitors, list_windows, MonitorInfo, WindowInfo};
use lumaq_core::{AppConfig, CaptureMode, ConfigStore, RecordingState, RecordingStats};
use lumaq_encoder::{trim_recording, RecordingSession};
use lumaq_overlay::GlobalHotkeyBindings;
use std::path::Path;
use std::time::{Duration, Instant};
use tracing::warn;

const MAIN_WINDOW_SIZE: Vec2 = Vec2::new(760.0, 430.0);
const MINI_WINDOW_SIZE: Vec2 = Vec2::new(440.0, 76.0);
const METER_POLL_INTERVAL: Duration = Duration::from_millis(66);
const STATS_POLL_INTERVAL: Duration = Duration::from_millis(200);
const TOAST_TTL: Duration = Duration::from_secs(6);

fn log_app_warn(msg: &str) {
    warn!("{msg}");
}

#[derive(Debug)]
pub struct LumaqApp {
    pub store: ConfigStore,
    pub session: RecordingSession,
    pub config: AppConfig,
    pub hotkeys: GlobalHotkeyBindings,
    pub ui_prefs: UiPreferences,
    pub tab: AppTab,
    pub mini_mode: bool,
    pub monitors: Vec<MonitorInfo>,
    pub windows: Vec<WindowInfo>,
    pub recordings: Vec<RecordingFileInfo>,
    pub mic_db: f32,
    pub system_db: f32,
    pub stats: RecordingStats,
    countdown_ends_at: Option<Instant>,
    last_meter_poll: Instant,
    last_stats_poll: Instant,
    pub toast: Option<ToastNotice>,
    pub error_banner: Option<String>,
    audio_monitoring: bool,
    area_overlay: Option<AreaOverlaySession>,
    library_state: LibraryViewState,
    settings_open: bool,
    settings_state: SettingsState,
    desktop_hooks: Option<DesktopHooks>,
}

impl LumaqApp {
    #[must_use]
    pub fn new() -> Self {
        let store = ConfigStore::default_location();
        let config = store.load_config();
        let hotkeys = store
            .load_json::<GlobalHotkeyBindings>(HOTKEYS_FILE_NAME)
            .filter(|b| b.validate().is_ok())
            .unwrap_or_default();
        let ui_prefs = store
            .load_json::<UiPreferences>(UI_PREFS_FILE_NAME)
            .unwrap_or_default();
        let recordings = list_recordings_in_dir(&config.output.output_dir);
        let session = RecordingSession::new(Some(config.clone()));
        let monitors = list_monitors();
        let windows = list_windows();
        let now = Instant::now();

        let settings_state = SettingsState::from_app(
            &config,
            &hotkeys,
            Vec::new(),
            Vec::new(),
            system_audio_capability(),
        );
        let mut app = Self {
            store,
            session,
            config,
            hotkeys,
            ui_prefs,
            tab: AppTab::Record,
            mini_mode: false,
            monitors,
            windows,
            recordings,
            mic_db: -60.0,
            system_db: -60.0,
            stats: RecordingStats::default(),
            countdown_ends_at: None,
            last_meter_poll: now,
            last_stats_poll: now,
            toast: None,
            error_banner: None,
            audio_monitoring: false,
            area_overlay: None,
            library_state: LibraryViewState::default(),
            settings_open: false,
            settings_state,
            desktop_hooks: None,
        };
        app.ensure_audio_monitor();
        app
    }

    fn ensure_audio_monitor(&mut self) {
        if self.session.controller().get_state().is_recording() || self.audio_monitoring {
            return;
        }
        if let Err(err) = self.session.start_audio_monitor() {
            log_app_warn(&format!("Idle audio monitor skipped: {err}"));
        } else {
            self.audio_monitoring = true;
        }
    }

    fn stop_audio_monitor(&mut self) {
        if self.audio_monitoring {
            self.session.stop_audio_monitor();
            self.audio_monitoring = false;
        }
    }

    fn save_and_apply_config(&mut self) {
        if let Err(err) = self.config.validate() {
            self.error_banner = Some(err.to_string());
            return;
        }
        let next = self.config.clone();
        let result = self
            .session
            .controller()
            .update_config_validated(|current| *current = next);
        match result {
            Ok(updated) => {
                if let Err(err) = self.store.save_config(&updated) {
                    self.error_banner = Some(err.to_string());
                }
                self.error_banner = None;
                self.stop_audio_monitor();
                self.ensure_audio_monitor();
            }
            Err(err) => {
                self.error_banner = Some(err.to_string());
            }
        }
    }

    fn refresh_sources(&mut self) {
        self.monitors = list_monitors();
        self.windows = list_windows();
        self.recordings = list_recordings_in_dir(&self.config.output.output_dir);
    }

    fn begin_recording_flow(&mut self) {
        if let Err(err) = self.config.validate() {
            self.error_banner = Some(err.to_string());
            return;
        }
        self.error_banner = None;
        let delay = self.config.output.countdown_seconds;
        if delay > 0 && !self.mini_mode {
            let _ = self.session.controller().transition_to_countdown(delay);
            self.countdown_ends_at = Some(Instant::now() + Duration::from_secs(u64::from(delay)));
        } else {
            self.start_recording_now();
        }
    }

    fn start_recording_now(&mut self) {
        self.countdown_ends_at = None;
        self.stop_audio_monitor();
        if let Err(err) = self.session.start() {
            self.error_banner = Some(err.to_string());
            self.toast = Some(ToastNotice::error(err.to_string()));
            self.ensure_audio_monitor();
            return;
        }
        self.stats = self.session.refresh_stats();
        self.last_stats_poll = Instant::now();
    }

    fn cancel_countdown(&mut self) {
        self.countdown_ends_at = None;
        let _ = self.session.controller().transition_to_idle();
        self.ensure_audio_monitor();
    }

    fn toggle_pause(&mut self) {
        let paused = self.session.controller().get_state().is_paused();
        let res = if paused {
            self.session.resume()
        } else {
            self.session.pause()
        };
        if let Err(err) = res {
            self.error_banner = Some(err.to_string());
        }
    }

    fn stop_recording(&mut self) {
        match self.session.stop() {
            Ok(summary) => {
                self.recordings = list_recordings_in_dir(&self.config.output.output_dir);
                self.toast = Some(ToastNotice::success(
                    "Recording saved",
                    Some(summary.output_path),
                    true,
                ));
            }
            Err(err) => {
                self.error_banner = Some(err.to_string());
                self.toast = Some(ToastNotice::error(err.to_string()));
            }
        }
        self.ensure_audio_monitor();
    }

    fn take_screenshot(&mut self) {
        match self.session.take_screenshot() {
            Ok(path) => {
                let copied = copy_png_to_clipboard(&path);
                let msg = if copied {
                    "Screenshot saved and copied"
                } else {
                    "Screenshot saved"
                };
                self.toast = Some(ToastNotice::success(msg, Some(path), false));
            }
            Err(err) => {
                self.error_banner = Some(err.to_string());
                self.toast = Some(ToastNotice::error(err.to_string()));
            }
        }
    }

    fn toggle_mini_mode(&mut self, ctx: &Context) {
        self.mini_mode = !self.mini_mode;
        if self.mini_mode {
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(MINI_WINDOW_SIZE));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(MINI_WINDOW_SIZE));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
        } else {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::Normal));
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(Vec2::new(640.0, 360.0)));
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(MAIN_WINDOW_SIZE));
        }
    }

    fn tick_timers(&mut self, ctx: &Context) {
        let now = Instant::now();
        if self
            .toast
            .as_ref()
            .is_some_and(|t| now.saturating_duration_since(t.created_at) >= TOAST_TTL)
        {
            self.toast = None;
        }

        if let Some(deadline) = self.countdown_ends_at {
            if now >= deadline {
                self.start_recording_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            return;
        }

        let state = self.session.controller().get_state();
        if state.is_recording() {
            if now.saturating_duration_since(self.last_stats_poll) >= STATS_POLL_INTERVAL {
                self.stats = self.session.refresh_stats();
                self.last_stats_poll = now;
            }
            ctx.request_repaint_after(STATS_POLL_INTERVAL);
        } else if self.audio_monitoring && !self.mini_mode {
            if now.saturating_duration_since(self.last_meter_poll) >= METER_POLL_INTERVAL {
                let (mic, sys) = self.session.audio_meter_levels();
                self.mic_db = mic;
                self.system_db = sys;
                self.last_meter_poll = now;
            }
            ctx.request_repaint_after(METER_POLL_INTERVAL);
        }
    }

    fn hud_state(&self) -> RecordingHudState {
        let state = self.session.controller().get_state();
        let elapsed_secs = state.active_elapsed_seconds(Utc::now()).unwrap_or(0.0);
        RecordingHudState {
            elapsed_secs,
            fps: self.stats.current_fps,
            bytes_written: self.stats.file_size_bytes,
            paused: state.is_paused(),
            is_recording: state.is_recording(),
        }
    }

    fn logo_status(&self) -> LogoStatus {
        let state = self.session.controller().get_state();
        if state.is_paused() {
            LogoStatus::Paused
        } else if state.is_recording() {
            LogoStatus::Recording
        } else {
            LogoStatus::Idle
        }
    }

    fn handle_top_bar_action(&mut self, action: TopBarAction, ctx: &Context) {
        match action {
            TopBarAction::None => {}
            TopBarAction::SelectTab(tab) => {
                self.tab = tab;
                if tab == AppTab::Library {
                    self.recordings = list_recordings_in_dir(&self.config.output.output_dir);
                }
            }
            TopBarAction::TakeScreenshot => self.take_screenshot(),
            TopBarAction::ToggleMini => self.toggle_mini_mode(ctx),
            TopBarAction::OpenSettings => {
                self.settings_state
                    .sync_from_config(&self.config, &self.hotkeys);
                self.settings_state.input_devices = list_input_devices();
                self.settings_state.output_devices = list_output_devices();
                self.settings_state.system_audio_cap = system_audio_capability();
                self.settings_open = true;
            }
            TopBarAction::ToggleTheme => {
                self.ui_prefs.theme = self.ui_prefs.theme.toggled();
                if let Err(err) = self.store.save_json(UI_PREFS_FILE_NAME, &self.ui_prefs) {
                    log_app_warn(&format!("Failed to save theme preference: {err}"));
                }
            }
        }
    }

    fn open_area_overlay(&mut self, ctx: &Context) {
        self.stop_audio_monitor();
        self.config.target.mode = CaptureMode::Area;
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        self.area_overlay = Some(AreaOverlaySession::start(
            ctx,
            self.config.target.monitor_index,
        ));
    }

    fn finish_area_overlay(&mut self, ctx: &Context, outcome: OverlayOutcome) {
        self.area_overlay = None;
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        match outcome {
            OverlayOutcome::Open | OverlayOutcome::Cancelled => {
                self.ensure_audio_monitor();
            }
            OverlayOutcome::UseArea(region) => {
                self.config.target.mode = CaptureMode::Area;
                self.config.target.region = Some(region);
                self.save_and_apply_config();
            }
            OverlayOutcome::RecordArea(region) => {
                self.config.target.mode = CaptureMode::Area;
                self.config.target.region = Some(region);
                self.save_and_apply_config();
                if !self.mini_mode {
                    self.toggle_mini_mode(ctx);
                }
                self.start_recording_now();
            }
        }
    }

    fn handle_capture_action(&mut self, action: CaptureBarAction, ctx: &Context) {
        match action {
            CaptureBarAction::None => {}
            CaptureBarAction::SetMode(mode) => {
                self.config.target.mode = mode;
                self.save_and_apply_config();
            }
            CaptureBarAction::SelectMonitor(id) => {
                self.config.target.monitor_index = id;
                self.save_and_apply_config();
            }
            CaptureBarAction::SelectWindow(id, title) => {
                self.config.target.window_id = Some(id);
                self.config.target.window_title = Some(title);
                self.save_and_apply_config();
            }
            CaptureBarAction::RefreshSources => self.refresh_sources(),
            CaptureBarAction::OpenAreaOverlay => self.open_area_overlay(ctx),
            CaptureBarAction::ToggleMic => {
                self.config.audio.mic_enabled = !self.config.audio.mic_enabled;
                self.save_and_apply_config();
            }
            CaptureBarAction::ToggleSystemAudio => {
                self.config.audio.system_audio_enabled = !self.config.audio.system_audio_enabled;
                self.save_and_apply_config();
            }
            CaptureBarAction::ApplyProfile(profile) => {
                self.apply_profile(profile);
            }
            CaptureBarAction::StartRecording => self.begin_recording_flow(),
            CaptureBarAction::DismissError => self.error_banner = None,
        }
    }

    fn apply_profile(&mut self, profile: CaptureProfile) {
        profile.apply_to(&mut self.config);
        self.save_and_apply_config();
    }

    fn handle_hud_action(&mut self, action: HudAction, ctx: &Context) {
        match action {
            HudAction::None => {}
            HudAction::StartRecording => self.begin_recording_flow(),
            HudAction::CancelCountdown => self.cancel_countdown(),
            HudAction::TogglePause => self.toggle_pause(),
            HudAction::StopRecording => self.stop_recording(),
            HudAction::TakeScreenshot => self.take_screenshot(),
            HudAction::ExpandFromMini => self.toggle_mini_mode(ctx),
        }
    }

    fn handle_settings_action(&mut self, action: SettingsAction) {
        match action {
            SettingsAction::None => {}
            SettingsAction::Close => self.settings_open = false,
            SettingsAction::PickFolder => {
                if let Some(folder) = pick_output_folder(&self.config.output.output_dir) {
                    self.config.output.output_dir = folder;
                    self.save_and_apply_config();
                    self.recordings = list_recordings_in_dir(&self.config.output.output_dir);
                }
            }
            SettingsAction::OpenFolder => {
                let output_dir = self.config.output.output_dir.clone();
                self.run_reveal(&output_dir, None);
            }
            SettingsAction::ConfigChanged => self.save_and_apply_config(),
            SettingsAction::SaveShortcuts => {
                let draft = self.settings_state.hotkeys_draft.clone();
                match draft.validate() {
                    Ok(()) => {
                        if let Err(err) = self.store.save_json(HOTKEYS_FILE_NAME, &draft) {
                            self.settings_state.hotkeys_error = Some(err.to_string());
                            return;
                        }
                        self.hotkeys = draft.clone();
                        self.settings_state.hotkeys_error = None;
                        self.reload_desktop_hotkeys(&draft);
                        self.toast = Some(ToastNotice::info("Shortcuts saved"));
                    }
                    Err(err) => {
                        self.settings_state.hotkeys_error = Some(err.to_string());
                    }
                }
            }
            SettingsAction::ResetShortcuts => {
                let defaults = GlobalHotkeyBindings::default();
                self.settings_state.hotkeys_draft = defaults.clone();
                self.settings_state.hotkeys_error = None;
                self.hotkeys = defaults.clone();
                self.reload_desktop_hotkeys(&defaults);
                if let Err(err) = self.store.save_json(HOTKEYS_FILE_NAME, &defaults) {
                    self.settings_state.hotkeys_error = Some(err.to_string());
                }
            }
            SettingsAction::ReprobeEncoders => {
                let _caps = self.session.refresh_capabilities();
                self.toast = Some(ToastNotice::info("Encoders refreshed"));
            }
        }
    }

    fn reload_desktop_hotkeys(&mut self, bindings: &GlobalHotkeyBindings) {
        if let Some(hooks) = self.desktop_hooks.as_mut() {
            if let Err(err) = hooks.reload_hotkeys(bindings) {
                self.settings_state.hotkeys_error = Some(err);
            }
        }
    }

    fn drain_desktop_actions(&mut self, ctx: &Context) {
        let Some(actions) = self.desktop_hooks.as_ref().map(DesktopHooks::drain_actions) else {
            return;
        };
        for action in actions {
            match action {
                DesktopAction::ToggleRecord => {
                    if self.session.controller().get_state().is_recording() {
                        self.stop_recording();
                    } else {
                        self.begin_recording_flow();
                    }
                }
                DesktopAction::TogglePause => {
                    if self.session.controller().get_state().is_recording() {
                        self.toggle_pause();
                    }
                }
                DesktopAction::TakeScreenshot => self.take_screenshot(),
                DesktopAction::SelectArea => self.open_area_overlay(ctx),
                DesktopAction::ToggleMini => self.toggle_mini_mode(ctx),
                DesktopAction::ShowWindow => {
                    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.ensure_audio_monitor();
                }
                DesktopAction::Quit => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    fn sync_idle_audio_with_visibility(&mut self, ctx: &Context) {
        if self.area_overlay.is_some() || self.session.controller().get_state().is_recording() {
            return;
        }
        let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if minimized {
            self.stop_audio_monitor();
        } else {
            self.ensure_audio_monitor();
        }
    }

    fn handle_library_action(&mut self, action: LibraryAction) {
        let output_dir = self.config.output.output_dir.clone();
        match action {
            LibraryAction::None => {}
            LibraryAction::Select(idx) => {
                self.library_state.selected_idx = Some(idx);
                self.library_state.delete_confirm = None;
            }
            LibraryAction::Refresh => {
                self.recordings = list_recordings_in_dir(&output_dir);
            }
            LibraryAction::OpenFolder => self.run_reveal(&output_dir, None),
            LibraryAction::OpenFile(path) => {
                if let Err(err) = open_media_file(&output_dir, &path) {
                    self.toast = Some(ToastNotice::error(err));
                }
            }
            LibraryAction::RevealFile(path) => self.run_reveal(&output_dir, Some(&path)),
            LibraryAction::Trim {
                path,
                start_secs,
                end_secs,
            } => self.trim_clip(&output_dir, &path, start_secs, end_secs),
            LibraryAction::RequestDelete(path) => {
                self.library_state.delete_confirm = Some(path);
            }
            LibraryAction::CancelDelete => {
                self.library_state.delete_confirm = None;
            }
            LibraryAction::ConfirmDelete(path) => self.delete_clip(&output_dir, &path),
        }
    }

    fn run_reveal(&mut self, output_dir: &Path, target: Option<&Path>) {
        if let Err(err) = reveal_in_folder(output_dir, target) {
            self.toast = Some(ToastNotice::error(err));
        }
    }

    fn trim_clip(&mut self, output_dir: &Path, path: &Path, start_secs: f64, end_secs: f64) {
        let source = match resolve_allowed_path(output_dir, path, RECORDING_EXTENSIONS) {
            Ok(p) => p,
            Err(err) => {
                self.toast = Some(ToastNotice::error(err));
                return;
            }
        };
        let ext = source.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
        let stem = source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("recording");
        let stamp = Utc::now().format("%Y%m%d_%H%M%S");
        let dest = output_dir.join(format!("{stem}_trim_{stamp}.{ext}"));
        match trim_recording(&source, &dest, start_secs, end_secs) {
            Ok(_) => {
                self.recordings = list_recordings_in_dir(output_dir);
                self.toast = Some(ToastNotice::success("Trimmed copy saved", Some(dest), true));
            }
            Err(err) => {
                self.toast = Some(ToastNotice::error(err.to_string()));
            }
        }
    }

    fn delete_clip(&mut self, output_dir: &Path, path: &Path) {
        self.library_state.delete_confirm = None;
        let target = match resolve_allowed_path(output_dir, path, RECORDING_EXTENSIONS) {
            Ok(p) => p,
            Err(err) => {
                self.toast = Some(ToastNotice::error(err));
                return;
            }
        };
        match std::fs::remove_file(target) {
            Ok(()) => {
                self.recordings = list_recordings_in_dir(output_dir);
                self.toast = Some(ToastNotice::info("Recording deleted"));
            }
            Err(err) => {
                self.toast = Some(ToastNotice::error(err.to_string()));
            }
        }
    }

    fn render_main_content(&mut self, ui: &mut Ui, palette: &Palette) {
        if let Some(deadline) = self.countdown_ends_at {
            let rem = deadline
                .saturating_duration_since(Instant::now())
                .as_secs_f32()
                .ceil();
            let rem_secs = format!("{rem:.0}").parse::<u32>().unwrap_or(1).max(1);
            let act = render_countdown(ui, rem_secs, palette);
            self.handle_hud_action(act, ui.ctx());
            return;
        }

        let state = self.session.controller().get_state();
        if matches!(
            state,
            RecordingState::Recording { .. } | RecordingState::Paused { .. }
        ) {
            let act = render_active_recording_bar(ui, self.hud_state(), palette);
            self.handle_hud_action(act, ui.ctx());
            return;
        }

        match self.tab {
            AppTab::Record => {
                let view = CaptureBarView {
                    config: &self.config,
                    monitors: &self.monitors,
                    windows: &self.windows,
                    ffmpeg_available: self.session.capabilities().ffmpeg_installed,
                    mic_db: self.mic_db,
                    system_db: self.system_db,
                    error_banner: self.error_banner.as_deref(),
                };
                let act = render_capture_bar(ui, &view, palette);
                let ctx = ui.ctx().clone();
                self.handle_capture_action(act, &ctx);
            }
            AppTab::Library => {
                let act = render_library(ui, &self.recordings, &mut self.library_state, palette);
                self.handle_library_action(act);
            }
        }
    }
}

impl Default for LumaqApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for LumaqApp {
    fn logic(&mut self, ctx: &Context, _frame: &mut Frame) {
        if self.desktop_hooks.is_none() {
            self.desktop_hooks = Some(DesktopHooks::init(ctx, &self.hotkeys));
        }
        self.drain_desktop_actions(ctx);
        self.sync_idle_audio_with_visibility(ctx);

        if let Some(overlay) = self.area_overlay.as_mut() {
            if let Some(err) = overlay.poll_capture(ctx) {
                self.error_banner = Some(err.clone());
                self.toast = Some(ToastNotice::error(err));
                self.finish_area_overlay(ctx, OverlayOutcome::Cancelled);
                return;
            }
            if matches!(overlay, AreaOverlaySession::Active(_)) {
                ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        let ctx = ui.ctx().clone();
        apply_theme(&ctx, self.ui_prefs.theme);
        let palette = Palette::for_mode(self.ui_prefs.theme);

        if let Some(mut overlay) = self.area_overlay.take() {
            let outcome = overlay.show(&ctx, &palette);
            if outcome == OverlayOutcome::Open {
                self.area_overlay = Some(overlay);
            } else {
                self.finish_area_overlay(&ctx, outcome);
            }
            return;
        }

        self.tick_timers(&ctx);

        if self.mini_mode {
            CentralPanel::no_frame()
                .frame(
                    egui::Frame::new()
                        .fill(palette.bg_canvas)
                        .inner_margin(Margin::same(8)),
                )
                .show(ui, |ui| {
                    let act = render_mini_bar(ui, self.hud_state(), &palette);
                    self.handle_hud_action(act, &ctx);
                });
            return;
        }

        egui::Panel::top("lumaq_top_bar")
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let top_state = TopBarState {
                    active_tab: self.tab,
                    library_count: self.recordings.len(),
                    logo_status: self.logo_status(),
                    theme_mode: self.ui_prefs.theme,
                    is_busy: self.session.controller().get_state().is_recording(),
                };
                let act = render_top_bar(ui, top_state, &palette);
                self.handle_top_bar_action(act, &ctx);
            });

        CentralPanel::no_frame()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_canvas)
                    .inner_margin(Margin::same(18)),
            )
            .show(ui, |ui| {
                self.render_main_content(ui, &palette);
            });

        if self.settings_open {
            let caps = self.session.capabilities().clone();
            let act = render_settings_window(
                &ctx,
                &mut self.config,
                &caps,
                &mut self.settings_state,
                &palette,
            );
            self.handle_settings_action(act);
        }

        if let Some(toast) = self.toast.clone() {
            match render_toast(&ctx, &toast, &palette) {
                ToastAction::None => {}
                ToastAction::OpenFolder => {
                    let output_dir = self.config.output.output_dir.clone();
                    self.run_reveal(&output_dir, toast.file_path.as_deref());
                }
                ToastAction::ViewLibrary => {
                    self.tab = AppTab::Library;
                    self.toast = None;
                }
                ToastAction::Dismiss => self.toast = None,
            }
        }
    }
}
