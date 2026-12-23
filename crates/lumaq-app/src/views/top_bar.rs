use crate::state::{AppTab, ThemeMode};
use crate::theme::{paint_lumaq_logo, LogoStatus, Palette};
use egui::{
    Align, Button, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopBarAction {
    None,
    SelectTab(AppTab),
    TakeScreenshot,
    ToggleMini,
    OpenSettings,
    ToggleTheme,
}

#[derive(Debug, Clone, Copy)]
pub struct TopBarState {
    pub active_tab: AppTab,
    pub library_count: usize,
    pub logo_status: LogoStatus,
    pub theme_mode: ThemeMode,
    pub is_busy: bool,
}

pub fn render_top_bar(ui: &mut Ui, state: TopBarState, palette: &Palette) -> TopBarAction {
    let mut action = TopBarAction::None;

    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border))
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_min_height(28.0);
            ui.horizontal(|ui| {
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                paint_lumaq_logo(ui.painter(), logo_rect.center(), 22.0, state.logo_status);
                ui.add_space(2.0);
                ui.label(
                    RichText::new("Lumaq")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(16.0);
                action = merge_action(action, render_tab_pills(ui, state, palette));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let theme_label = match state.theme_mode {
                        ThemeMode::Dark => "Light",
                        ThemeMode::Light => "Dark",
                    };
                    if ui.add(quiet_button(theme_label, palette)).clicked() {
                        action = TopBarAction::ToggleTheme;
                    }
                    if ui.add(quiet_button("Settings", palette)).clicked() {
                        action = TopBarAction::OpenSettings;
                    }
                    if ui.add(quiet_button("Mini", palette)).clicked() {
                        action = TopBarAction::ToggleMini;
                    }
                    if ui
                        .add_enabled(!state.is_busy, quiet_button("Shot", palette))
                        .on_hover_text("Capture screenshot")
                        .clicked()
                    {
                        action = TopBarAction::TakeScreenshot;
                    }
                });
            });
        });

    action
}

fn render_tab_pills(ui: &mut Ui, state: TopBarState, palette: &Palette) -> TopBarAction {
    let mut action = TopBarAction::None;
    let group_frame = Frame::new()
        .fill(palette.bg_elevated)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(2));

    group_frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let rec_selected = state.active_tab == AppTab::Record;
        if ui
            .add(tab_button("Record", rec_selected, palette))
            .clicked()
        {
            action = TopBarAction::SelectTab(AppTab::Record);
        }
        let lib_label = format!("Library ({})", state.library_count);
        let lib_selected = state.active_tab == AppTab::Library;
        if ui
            .add(tab_button(&lib_label, lib_selected, palette))
            .clicked()
        {
            action = TopBarAction::SelectTab(AppTab::Library);
        }
    });

    action
}

fn tab_button(label: &str, selected: bool, palette: &Palette) -> Button<'static> {
    let fill = if selected {
        palette.bg_surface
    } else {
        Color32::TRANSPARENT
    };
    let text_color = if selected {
        palette.text_primary
    } else {
        palette.text_secondary
    };
    let stroke = if selected {
        Stroke::new(1.0, palette.border_strong)
    } else {
        Stroke::NONE
    };
    Button::new(
        RichText::new(label.to_string())
            .size(12.0)
            .color(text_color),
    )
    .fill(fill)
    .stroke(stroke)
    .corner_radius(CornerRadius::same(6))
    .min_size(Vec2::new(64.0, 24.0))
}

fn quiet_button(label: &str, palette: &Palette) -> Button<'static> {
    Button::new(
        RichText::new(label.to_string())
            .size(12.0)
            .color(palette.text_secondary),
    )
    .fill(Color32::TRANSPARENT)
    .stroke(Stroke::new(1.0, palette.border))
    .corner_radius(CornerRadius::same(7))
    .min_size(Vec2::new(0.0, 26.0))
}

pub fn paint_card_frame(ui: &mut Ui, rect: egui::Rect, active: bool, palette: &Palette) {
    let (fill, stroke) = if active {
        (palette.accent_soft, Stroke::new(1.5, palette.accent))
    } else {
        (palette.bg_surface, Stroke::new(1.0, palette.border))
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(11),
        fill,
        stroke,
        StrokeKind::Inside,
    );
}

const fn merge_action(current: TopBarAction, next: TopBarAction) -> TopBarAction {
    if matches!(next, TopBarAction::None) {
        current
    } else {
        next
    }
}
