use crate::state::{format_bytes, format_duration, ToastKind, ToastNotice};
use crate::theme::{paint_lumaq_logo, LogoStatus, Palette};
use egui::{
    Align, Align2, Area, Button, Color32, CornerRadius, Frame, Id, Layout, Margin, Order, RichText,
    Sense, Stroke, Ui, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HudAction {
    None,
    StartRecording,
    CancelCountdown,
    TogglePause,
    StopRecording,
    TakeScreenshot,
    ExpandFromMini,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastAction {
    None,
    OpenFolder,
    ViewLibrary,
    Dismiss,
}

#[derive(Debug, Clone, Copy)]
pub struct RecordingHudState {
    pub elapsed_secs: f64,
    pub fps: f32,
    pub bytes_written: u64,
    pub paused: bool,
    pub is_recording: bool,
}

pub fn render_countdown(ui: &mut Ui, remaining_secs: u32, palette: &Palette) -> HudAction {
    let mut action = HudAction::None;
    ui.vertical_centered(|ui| {
        ui.add_space(76.0);
        ui.label(
            RichText::new(remaining_secs.to_string())
                .size(64.0)
                .strong()
                .color(palette.accent),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("Recording starts in {remaining_secs}..."))
                .size(14.0)
                .color(palette.text_secondary),
        );
        ui.add_space(18.0);
        if ui
            .add(Button::new(RichText::new("Cancel").size(13.0)).min_size(Vec2::new(110.0, 34.0)))
            .clicked()
        {
            action = HudAction::CancelCountdown;
        }
    });
    action
}

pub fn render_active_recording_bar(
    ui: &mut Ui,
    hud: RecordingHudState,
    palette: &Palette,
) -> HudAction {
    let mut action = HudAction::None;
    ui.vertical_centered(|ui| {
        ui.add_space(94.0);
        Frame::new()
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0, palette.border_strong))
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_max_width(480.0);
                ui.horizontal(|ui| {
                    let dot_color = if hud.paused {
                        palette.amber
                    } else {
                        palette.accent
                    };
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    ui.painter()
                        .circle_filled(dot_rect.center(), 5.0, dot_color);
                    ui.label(
                        RichText::new(format_duration(hud.elapsed_secs))
                            .monospace()
                            .size(18.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(10.0);
                    let stats = format!("{:.0} fps  {}", hud.fps, format_bytes(hud.bytes_written));
                    ui.label(
                        RichText::new(stats)
                            .monospace()
                            .size(12.0)
                            .color(palette.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let stop_btn = Button::new(
                            RichText::new("Stop")
                                .size(12.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(palette.accent)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(72.0, 32.0));
                        if ui.add(stop_btn).clicked() {
                            action = HudAction::StopRecording;
                        }
                        let pause_label = if hud.paused { "Resume" } else { "Pause" };
                        if ui
                            .add(Button::new(pause_label).min_size(Vec2::new(74.0, 32.0)))
                            .clicked()
                        {
                            action = HudAction::TogglePause;
                        }
                    });
                });
            });
    });
    action
}

pub fn render_mini_bar(ui: &mut Ui, hud: RecordingHudState, palette: &Palette) -> HudAction {
    let mut action = HudAction::None;
    let logo_status = if hud.paused {
        LogoStatus::Paused
    } else if hud.is_recording {
        LogoStatus::Recording
    } else {
        LogoStatus::Idle
    };

    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border_strong))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                paint_lumaq_logo(ui.painter(), rect.center(), 22.0, logo_status);
                ui.add_space(4.0);
                if hud.is_recording {
                    ui.label(
                        RichText::new(format_duration(hud.elapsed_secs))
                            .monospace()
                            .size(14.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    let pause_label = if hud.paused { "Resume" } else { "Pause" };
                    if ui.button(pause_label).clicked() {
                        action = HudAction::TogglePause;
                    }
                    let stop_btn = Button::new(RichText::new("Stop").color(Color32::WHITE))
                        .fill(palette.accent);
                    if ui.add(stop_btn).clicked() {
                        action = HudAction::StopRecording;
                    }
                } else {
                    let rec_btn = Button::new(RichText::new("Record").color(Color32::WHITE))
                        .fill(palette.accent);
                    if ui.add(rec_btn).clicked() {
                        action = HudAction::StartRecording;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Expand").clicked() {
                        action = HudAction::ExpandFromMini;
                    }
                    if ui
                        .add_enabled(!hud.is_recording, Button::new("Shot"))
                        .clicked()
                    {
                        action = HudAction::TakeScreenshot;
                    }
                });
            });
        });

    action
}

#[must_use]
pub fn render_toast(ctx: &egui::Context, toast: &ToastNotice, palette: &Palette) -> ToastAction {
    let mut action = ToastAction::None;
    let accent = match toast.kind {
        ToastKind::Success => palette.success,
        ToastKind::Error => palette.accent,
        ToastKind::Info => palette.border_strong,
    };

    Area::new(Id::unique("lumaq_toast"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-14.0, -14.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.bg_elevated)
                .stroke(Stroke::new(1.0, accent))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&toast.message)
                                .size(12.0)
                                .color(palette.text_primary),
                        );
                        if toast.file_path.is_some() && ui.small_button("Open Folder").clicked() {
                            action = ToastAction::OpenFolder;
                        }
                        if toast.open_library && ui.small_button("Library").clicked() {
                            action = ToastAction::ViewLibrary;
                        }
                        if ui.small_button("x").clicked() {
                            action = ToastAction::Dismiss;
                        }
                    });
                });
        });

    action
}
