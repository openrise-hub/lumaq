use crate::state::SettingsTab;
use crate::theme::Palette;
use egui::{
    Align2, Button, Color32, ComboBox, Context, CornerRadius, Frame, Grid, Margin, RichText,
    Slider, Stroke, Ui, Vec2, Window,
};
use lumaq_audio::{AudioDeviceInfo, SystemAudioCapability};
use lumaq_core::{sanitize_filename_prefix, AppConfig, HardwareEncoderMode};
use lumaq_encoder::HardwareEncoderCapabilities;
use lumaq_overlay::GlobalHotkeyBindings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    None,
    Close,
    PickFolder,
    OpenFolder,
    ConfigChanged,
    SaveShortcuts,
    ResetShortcuts,
    ReprobeEncoders,
}

#[derive(Debug, Clone)]
pub struct SettingsState {
    pub tab: SettingsTab,
    pub prefix_draft: String,
    pub prefix_error: Option<String>,
    pub hotkeys_draft: GlobalHotkeyBindings,
    pub hotkeys_error: Option<String>,
    pub input_devices: Vec<AudioDeviceInfo>,
    pub output_devices: Vec<AudioDeviceInfo>,
    pub system_audio_cap: SystemAudioCapability,
}

impl SettingsState {
    #[must_use]
    pub fn from_app(
        config: &AppConfig,
        hotkeys: &GlobalHotkeyBindings,
        input_devices: Vec<AudioDeviceInfo>,
        output_devices: Vec<AudioDeviceInfo>,
        system_audio_cap: SystemAudioCapability,
    ) -> Self {
        Self {
            tab: SettingsTab::OutputAudio,
            prefix_draft: config.output.filename_prefix.clone(),
            prefix_error: None,
            hotkeys_draft: hotkeys.clone(),
            hotkeys_error: None,
            input_devices,
            output_devices,
            system_audio_cap,
        }
    }

    pub fn sync_from_config(&mut self, config: &AppConfig, hotkeys: &GlobalHotkeyBindings) {
        self.prefix_draft.clone_from(&config.output.filename_prefix);
        self.prefix_error = None;
        self.hotkeys_draft = hotkeys.clone();
        self.hotkeys_error = None;
    }
}

pub fn render_settings_window(
    ctx: &Context,
    config: &mut AppConfig,
    caps: &HardwareEncoderCapabilities,
    state: &mut SettingsState,
    palette: &Palette,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    let mut is_open = true;

    Window::new("Settings")
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(560.0, 340.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (SettingsTab::OutputAudio, "Output & Audio"),
                    (SettingsTab::Shortcuts, "Shortcuts"),
                    (SettingsTab::Encoders, "Encoders"),
                ] {
                    if ui.selectable_label(state.tab == tab, label).clicked() {
                        state.tab = tab;
                    }
                }
            });
            ui.separator();
            ui.add_space(6.0);

            match state.tab {
                SettingsTab::OutputAudio => {
                    merge_action(
                        &mut action,
                        render_output_audio_tab(ui, config, state, palette),
                    );
                }
                SettingsTab::Shortcuts => {
                    merge_action(&mut action, render_shortcuts_tab(ui, state, palette));
                }
                SettingsTab::Encoders => {
                    merge_action(&mut action, render_encoders_tab(ui, config, caps, palette));
                }
            }
        });

    if !is_open && matches!(action, SettingsAction::None) {
        return SettingsAction::Close;
    }
    action
}

fn render_output_audio_tab(
    ui: &mut Ui,
    config: &mut AppConfig,
    state: &mut SettingsState,
    palette: &Palette,
) -> SettingsAction {
    let mut action = SettingsAction::None;

    Grid::new("settings_output_grid")
        .num_columns(2)
        .spacing([14.0, 10.0])
        .show(ui, |ui| {
            ui.label("Save Folder");
            ui.horizontal(|ui| {
                let folder_text = config.output.output_dir.display().to_string();
                ui.label(
                    RichText::new(folder_text)
                        .size(11.5)
                        .monospace()
                        .color(palette.text_secondary),
                );
                if ui.small_button("Change").clicked() {
                    action = SettingsAction::PickFolder;
                }
                if ui.small_button("Open").clicked() {
                    action = SettingsAction::OpenFolder;
                }
            });
            ui.end_row();

            ui.label("Filename Prefix");
            ui.vertical(|ui| {
                let resp = ui.text_edit_singleline(&mut state.prefix_draft);
                if resp.changed() {
                    match sanitize_filename_prefix(&state.prefix_draft) {
                        Ok(valid) => {
                            state.prefix_error = None;
                            config.output.filename_prefix = valid;
                            action = SettingsAction::ConfigChanged;
                        }
                        Err(err) => {
                            state.prefix_error = Some(err.to_string());
                        }
                    }
                }
                if let Some(err) = &state.prefix_error {
                    ui.label(RichText::new(err).size(11.0).color(palette.accent));
                }
            });
            ui.end_row();

            ui.label("Countdown");
            ui.horizontal(|ui| {
                for secs in [0_u32, 3, 5, 10] {
                    let lbl = if secs == 0 {
                        "Off".to_string()
                    } else {
                        format!("{secs}s")
                    };
                    if ui
                        .selectable_label(config.output.countdown_seconds == secs, lbl)
                        .clicked()
                    {
                        config.output.countdown_seconds = secs;
                        action = SettingsAction::ConfigChanged;
                    }
                }
            });
            ui.end_row();

            ui.label("Video Scale");
            ui.horizontal(|ui| {
                for (scale, lbl) in [(1.0_f32, "100%"), (0.75, "75%"), (0.5, "50%")] {
                    let active = (config.video.scale_factor - scale).abs() < 0.01;
                    if ui.selectable_label(active, lbl).clicked() {
                        config.video.scale_factor = scale;
                        action = SettingsAction::ConfigChanged;
                    }
                }
                if ui
                    .checkbox(&mut config.video.show_cursor, "Show cursor")
                    .changed()
                {
                    action = SettingsAction::ConfigChanged;
                }
            });
            ui.end_row();
        });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);
    merge_action(
        &mut action,
        render_audio_controls(ui, config, state, palette),
    );
    action
}

fn render_audio_controls(
    ui: &mut Ui,
    config: &mut AppConfig,
    state: &SettingsState,
    palette: &Palette,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    Grid::new("settings_audio_grid")
        .num_columns(2)
        .spacing([14.0, 10.0])
        .show(ui, |ui| {
            ui.label("Microphone");
            ui.horizontal(|ui| {
                if device_picker(
                    ui,
                    "mic_device_picker",
                    &mut config.audio.mic_device_id,
                    &state.input_devices,
                ) {
                    action = SettingsAction::ConfigChanged;
                }
                if ui
                    .add(Slider::new(&mut config.audio.mic_volume, 0.0..=2.0).text("Vol"))
                    .drag_stopped()
                {
                    action = SettingsAction::ConfigChanged;
                }
            });
            ui.end_row();

            ui.label("System Audio");
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if device_picker(
                        ui,
                        "sys_device_picker",
                        &mut config.audio.system_device_id,
                        &state.output_devices,
                    ) {
                        action = SettingsAction::ConfigChanged;
                    }
                    if ui
                        .add(Slider::new(&mut config.audio.system_volume, 0.0..=2.0).text("Vol"))
                        .drag_stopped()
                    {
                        action = SettingsAction::ConfigChanged;
                    }
                });
                let note = if state.system_audio_cap.supported {
                    format!("Loopback backend: {}", state.system_audio_cap.backend)
                } else {
                    state
                        .system_audio_cap
                        .reason
                        .clone()
                        .unwrap_or_else(|| "System audio unavailable".to_string())
                };
                ui.label(RichText::new(note).size(11.0).color(palette.text_muted));
            });
            ui.end_row();
        });
    action
}

fn device_picker(
    ui: &mut Ui,
    id: &str,
    selected_id: &mut Option<String>,
    devices: &[AudioDeviceInfo],
) -> bool {
    let mut changed = false;
    let label = selected_id.as_deref().unwrap_or("System Default");
    ComboBox::from_id_salt(id)
        .width(210.0)
        .selected_text(label)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(selected_id.is_none(), "System Default")
                .clicked()
            {
                *selected_id = None;
                changed = true;
            }
            for dev in devices {
                let is_sel = selected_id.as_deref() == Some(dev.id.as_str());
                if ui.selectable_label(is_sel, &dev.name).clicked() {
                    *selected_id = Some(dev.id.clone());
                    changed = true;
                }
            }
        });
    changed
}

fn render_shortcuts_tab(
    ui: &mut Ui,
    state: &mut SettingsState,
    palette: &Palette,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    Grid::new("settings_shortcuts_grid")
        .num_columns(2)
        .spacing([14.0, 10.0])
        .show(ui, |ui| {
            ui.label("Toggle Record");
            ui.text_edit_singleline(&mut state.hotkeys_draft.toggle_record);
            ui.end_row();

            ui.label("Pause / Resume");
            ui.text_edit_singleline(&mut state.hotkeys_draft.toggle_pause);
            ui.end_row();

            ui.label("Toggle Webcam");
            ui.text_edit_singleline(&mut state.hotkeys_draft.toggle_webcam);
            ui.end_row();

            ui.label("Take Screenshot");
            ui.text_edit_singleline(&mut state.hotkeys_draft.take_screenshot);
            ui.end_row();
        });

    if let Some(err) = &state.hotkeys_error {
        ui.add_space(6.0);
        ui.label(RichText::new(err).size(11.5).color(palette.accent));
    }

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let save_btn = Button::new(RichText::new("Save Shortcuts").color(Color32::WHITE))
            .fill(palette.accent)
            .stroke(Stroke::NONE);
        if ui.add(save_btn).clicked() {
            action = SettingsAction::SaveShortcuts;
        }
        if ui.button("Reset Defaults").clicked() {
            action = SettingsAction::ResetShortcuts;
        }
    });
    action
}

fn render_encoders_tab(
    ui: &mut Ui,
    config: &mut AppConfig,
    caps: &HardwareEncoderCapabilities,
    palette: &Palette,
) -> SettingsAction {
    let mut action = SettingsAction::None;
    ui.horizontal(|ui| {
        ui.label("Encoder Mode");
        let modes = [
            (HardwareEncoderMode::Auto, "Auto"),
            (HardwareEncoderMode::Nvenc, "NVENC"),
            (HardwareEncoderMode::QuickSync, "QuickSync"),
            (HardwareEncoderMode::Amf, "AMF"),
            (HardwareEncoderMode::Vaapi, "VAAPI"),
            (HardwareEncoderMode::VideoToolbox, "VideoToolbox"),
            (HardwareEncoderMode::SoftwareCpu, "Software CPU"),
        ];
        let active_label = modes
            .iter()
            .find(|(m, _)| *m == config.video.encoder)
            .map_or("Auto", |(_, l)| *l);
        ComboBox::from_id_salt("encoder_mode_picker")
            .selected_text(active_label)
            .show_ui(ui, |ui| {
                for (mode, label) in modes {
                    if ui
                        .selectable_label(config.video.encoder == mode, label)
                        .clicked()
                    {
                        config.video.encoder = mode;
                        action = SettingsAction::ConfigChanged;
                    }
                }
            });
        if ui.button("Re-probe FFmpeg").clicked() {
            action = SettingsAction::ReprobeEncoders;
        }
    });

    ui.add_space(10.0);
    let path_text = caps
        .ffmpeg_path
        .as_deref()
        .unwrap_or("FFmpeg not detected on PATH");
    ui.label(
        RichText::new(path_text)
            .monospace()
            .size(11.5)
            .color(palette.text_secondary),
    );
    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        let badges = [
            ("NVENC", caps.has_nvenc),
            ("QuickSync", caps.has_quicksync),
            ("AMF", caps.has_amf),
            ("VAAPI", caps.has_vaapi),
            ("VideoToolbox", caps.has_videotoolbox),
            ("libx264", caps.has_libx264),
            ("VP9", caps.has_vp9),
        ];
        for (name, avail) in badges {
            let (fill, stroke, text_color) = if avail {
                (
                    palette.success_soft,
                    Stroke::new(1.0, palette.success),
                    palette.text_primary,
                )
            } else {
                (
                    palette.bg_elevated,
                    Stroke::new(1.0, palette.border),
                    palette.text_muted,
                )
            };
            Frame::new()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.label(RichText::new(name).size(11.5).color(text_color));
                });
        }
    });

    action
}

const fn merge_action(current: &mut SettingsAction, next: SettingsAction) {
    if !matches!(next, SettingsAction::None) {
        *current = next;
    }
}
