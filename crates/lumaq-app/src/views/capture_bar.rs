use crate::state::{db_to_meter_unit, CaptureProfile};
use crate::theme::Palette;
use crate::views::top_bar::paint_card_frame;
use egui::{
    Align, Align2, Button, Color32, ComboBox, CornerRadius, FontId, Frame, Layout, Margin,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use lumaq_capture::{MonitorInfo, WindowInfo};
use lumaq_core::{AppConfig, CaptureMode, VideoFormat};

#[derive(Debug, Clone)]
pub enum CaptureBarAction {
    None,
    SetMode(CaptureMode),
    SelectMonitor(usize),
    SelectWindow(String, String),
    RefreshSources,
    OpenAreaOverlay,
    ToggleMic,
    ToggleSystemAudio,
    ApplyProfile(CaptureProfile),
    StartRecording,
    DismissError,
}

#[derive(Debug)]
pub struct CaptureBarView<'a> {
    pub config: &'a AppConfig,
    pub monitors: &'a [MonitorInfo],
    pub windows: &'a [WindowInfo],
    pub ffmpeg_available: bool,
    pub mic_db: f32,
    pub system_db: f32,
    pub error_banner: Option<&'a str>,
}

pub fn render_capture_bar(
    ui: &mut Ui,
    view: &CaptureBarView<'_>,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;

    if let Some(err) = view.error_banner {
        action = merge(action, render_error_banner(ui, err, palette));
        ui.add_space(10.0);
    }

    if !view.ffmpeg_available && view.config.output.format != VideoFormat::Gif {
        render_ffmpeg_warning(ui, palette);
        ui.add_space(10.0);
    }

    action = merge(
        action,
        render_mode_cards(ui, &view.config.target.mode, palette),
    );
    ui.add_space(12.0);
    action = merge(action, render_target_strip(ui, view, palette));
    ui.add_space(14.0);
    action = merge(action, render_bottom_dock(ui, view, palette));
    action
}

fn render_error_banner(ui: &mut Ui, err: &str, palette: &Palette) -> CaptureBarAction {
    let mut dismissed = false;
    Frame::new()
        .fill(palette.accent_soft)
        .stroke(Stroke::new(1.0, palette.accent))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(err).size(12.0).color(palette.text_primary));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.small_button("Dismiss").clicked() {
                        dismissed = true;
                    }
                });
            });
        });
    if dismissed {
        CaptureBarAction::DismissError
    } else {
        CaptureBarAction::None
    }
}

fn render_ffmpeg_warning(ui: &mut Ui, palette: &Palette) {
    Frame::new()
        .fill(palette.amber_soft)
        .stroke(Stroke::new(1.0, palette.amber))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.label(
                RichText::new(
                    "FFmpeg was not found on PATH. Install FFmpeg for MP4/MKV/WebM or pick GIF.",
                )
                .size(12.0)
                .color(palette.text_primary),
            );
        });
}

fn render_mode_cards(
    ui: &mut Ui,
    active_mode: &CaptureMode,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;
    let cards = [
        (CaptureMode::FullScreen, "Full Screen", "Entire display"),
        (CaptureMode::Window, "Window", "Single app window"),
        (CaptureMode::Area, "Select Area", "Drag region on screen"),
    ];

    ui.columns(3, |cols| {
        for (idx, (mode, title, subtitle)) in cards.into_iter().enumerate() {
            let Some(col) = cols.get_mut(idx) else {
                continue;
            };
            let is_active = *active_mode == mode;
            let width = col.available_width();
            let (rect, response) = col.allocate_exact_size(Vec2::new(width, 92.0), Sense::click());
            paint_card_frame(col, rect, is_active, palette);

            let badge_color = if is_active {
                palette.accent
            } else {
                palette.text_secondary
            };
            let badge_center = egui::pos2(rect.left() + 26.0, rect.top() + 30.0);
            paint_mode_glyph(col, badge_center, &mode, badge_color);

            col.painter().text(
                egui::pos2(rect.left() + 18.0, rect.top() + 52.0),
                Align2::LEFT_TOP,
                title,
                FontId::proportional(14.0),
                palette.text_primary,
            );
            col.painter().text(
                egui::pos2(rect.left() + 18.0, rect.top() + 70.0),
                Align2::LEFT_TOP,
                subtitle,
                FontId::proportional(11.5),
                palette.text_muted,
            );

            if response.clicked() {
                action = CaptureBarAction::SetMode(mode);
            }
        }
    });

    action
}

fn paint_mode_glyph(ui: &Ui, center: egui::Pos2, mode: &CaptureMode, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let r = egui::Rect::from_center_size(center, Vec2::new(20.0, 14.0));
    match mode {
        CaptureMode::FullScreen => {
            ui.painter()
                .rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        CaptureMode::Window => {
            ui.painter()
                .rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Inside);
            ui.painter().line_segment(
                [
                    egui::pos2(r.left(), r.top() + 4.5),
                    egui::pos2(r.right(), r.top() + 4.5),
                ],
                stroke,
            );
        }
        CaptureMode::Area => {
            let corner = 5.0;
            let pts = [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            for (sx, sy) in pts {
                let p = egui::pos2(sx.mul_add(9.0, center.x), sy.mul_add(6.5, center.y));
                ui.painter()
                    .line_segment([p, egui::pos2(sx.mul_add(-corner, p.x), p.y)], stroke);
                ui.painter()
                    .line_segment([p, egui::pos2(p.x, sy.mul_add(-corner, p.y))], stroke);
            }
        }
    }
}

fn render_target_strip(
    ui: &mut Ui,
    view: &CaptureBarView<'_>,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;
    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                action = match view.config.target.mode {
                    CaptureMode::FullScreen => render_monitor_strip(ui, view, palette),
                    CaptureMode::Window => render_window_strip(ui, view, palette),
                    CaptureMode::Area => render_area_strip(ui, view, palette),
                };
            });
        });
    action
}

fn render_monitor_strip(
    ui: &mut Ui,
    view: &CaptureBarView<'_>,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;
    ui.label(
        RichText::new("Display")
            .size(12.0)
            .color(palette.text_muted),
    );
    for monitor in view.monitors {
        let selected = view.config.target.monitor_index == monitor.id;
        let label = format!("{}  {}x{}", monitor.id + 1, monitor.width, monitor.height);
        let fill = if selected {
            palette.accent_soft
        } else {
            palette.bg_elevated
        };
        let stroke = if selected {
            Stroke::new(1.0, palette.accent)
        } else {
            Stroke::new(1.0, palette.border)
        };
        let btn = Button::new(RichText::new(label).size(12.0).color(palette.text_primary))
            .fill(fill)
            .stroke(stroke);
        if ui.add(btn).clicked() {
            action = CaptureBarAction::SelectMonitor(monitor.id);
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if ui.button("Refresh").clicked() {
            action = CaptureBarAction::RefreshSources;
        }
    });
    action
}

fn render_window_strip(
    ui: &mut Ui,
    view: &CaptureBarView<'_>,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;
    ui.label(RichText::new("Window").size(12.0).color(palette.text_muted));
    let current_label = view
        .config
        .target
        .window_title
        .as_deref()
        .unwrap_or("Choose a window");
    ComboBox::from_id_salt("window_picker")
        .width((ui.available_width() - 90.0).max(160.0))
        .selected_text(current_label)
        .show_ui(ui, |ui| {
            for win in view.windows {
                let is_sel = view.config.target.window_id.as_deref() == Some(win.id.as_str());
                let text = format!("{}  ({}x{})", win.title, win.width, win.height);
                if ui.selectable_label(is_sel, text).clicked() {
                    action = CaptureBarAction::SelectWindow(win.id.clone(), win.title.clone());
                }
            }
        });
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if ui.button("Refresh").clicked() {
            action = CaptureBarAction::RefreshSources;
        }
    });
    action
}

fn render_area_strip(
    ui: &mut Ui,
    view: &CaptureBarView<'_>,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;
    let summary = view.config.target.region.as_ref().map_or_else(
        || "No region selected yet".to_string(),
        |region| format!("On-screen region {} x {}", region.width, region.height),
    );
    ui.label(
        RichText::new(summary)
            .size(12.5)
            .color(palette.text_primary),
    );
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let btn = Button::new(
            RichText::new("Select on Screen")
                .size(12.0)
                .color(palette.text_primary),
        )
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0, palette.border_strong));
        if ui.add(btn).clicked() {
            action = CaptureBarAction::OpenAreaOverlay;
        }
    });
    action
}

fn render_bottom_dock(
    ui: &mut Ui,
    view: &CaptureBarView<'_>,
    palette: &Palette,
) -> CaptureBarAction {
    let mut action = CaptureBarAction::None;
    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if render_audio_pill(
                    ui,
                    "Mic",
                    view.config.audio.mic_enabled,
                    view.mic_db,
                    palette,
                ) {
                    action = CaptureBarAction::ToggleMic;
                }
                if render_audio_pill(
                    ui,
                    "System",
                    view.config.audio.system_audio_enabled,
                    view.system_db,
                    palette,
                ) {
                    action = CaptureBarAction::ToggleSystemAudio;
                }
                ui.add_space(4.0);
                let active_profile = CaptureProfile::from_config(view.config);
                ComboBox::from_id_salt("capture_profile")
                    .width(138.0)
                    .selected_text(active_profile.label())
                    .show_ui(ui, |ui| {
                        for profile in CaptureProfile::ALL {
                            if ui
                                .selectable_label(profile == active_profile, profile.label())
                                .clicked()
                            {
                                action = CaptureBarAction::ApplyProfile(profile);
                            }
                        }
                    });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let cta = Button::new(
                        RichText::new("Start Recording")
                            .size(13.0)
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(palette.accent)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(8))
                    .min_size(Vec2::new(136.0, 34.0));
                    if ui.add(cta).clicked() {
                        action = CaptureBarAction::StartRecording;
                    }
                });
            });
        });
    action
}

fn render_audio_pill(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    level_db: f32,
    palette: &Palette,
) -> bool {
    let fill = if enabled {
        palette.bg_elevated
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if enabled {
        Stroke::new(1.0, palette.border_strong)
    } else {
        Stroke::new(1.0, palette.border)
    };
    let mut clicked = false;
    Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let text_color = if enabled {
                    palette.text_primary
                } else {
                    palette.text_muted
                };
                if ui
                    .add(
                        Button::new(RichText::new(label).size(12.0).color(text_color)).frame(false),
                    )
                    .clicked()
                {
                    clicked = true;
                }
                let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 5.0), Sense::hover());
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::same(3), palette.bg_canvas);
                if enabled {
                    let frac = db_to_meter_unit(level_db);
                    let active_w = (bar_rect.width() * frac).max(0.0);
                    let fill_rect = egui::Rect::from_min_size(
                        bar_rect.min,
                        Vec2::new(active_w, bar_rect.height()),
                    );
                    let bar_color = if frac > 0.85 {
                        palette.accent
                    } else {
                        palette.success
                    };
                    ui.painter()
                        .rect_filled(fill_rect, CornerRadius::same(3), bar_color);
                }
            });
        });
    clicked
}

fn merge(current: CaptureBarAction, next: CaptureBarAction) -> CaptureBarAction {
    if matches!(next, CaptureBarAction::None) {
        current
    } else {
        next
    }
}
