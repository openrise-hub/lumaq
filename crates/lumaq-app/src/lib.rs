#![allow(unused_results)]

pub mod state;
pub mod theme;
pub mod views;

use crate::state::ThemeMode;
use crate::theme::{apply_theme, paint_lumaq_logo, LogoStatus, Palette};
use eframe::{App, Frame};
use egui::{Align2, CentralPanel, Color32, Margin, RichText, Sense, Ui, Vec2};

#[derive(Debug)]
pub struct LumaqShell {
    theme_mode: ThemeMode,
}

impl Default for LumaqShell {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
        }
    }
}

impl App for LumaqShell {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut Frame) {
        apply_theme(ui.ctx(), self.theme_mode);
        let palette = Palette::for_mode(self.theme_mode);

        CentralPanel::no_frame()
            .frame(
                egui::Frame::new()
                    .fill(palette.bg_canvas)
                    .inner_margin(Margin::same(24)),
            )
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(120.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                    paint_lumaq_logo(ui.painter(), rect.center(), 56.0, LogoStatus::Idle);
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Lumaq")
                            .size(22.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new("Native desktop screen recorder")
                            .size(13.0)
                            .color(palette.text_secondary),
                    );
                    ui.add_space(16.0);
                    let label = match self.theme_mode {
                        ThemeMode::Dark => "Switch to Light",
                        ThemeMode::Light => "Switch to Dark",
                    };
                    if ui.button(label).clicked() {
                        self.theme_mode = self.theme_mode.toggled();
                    }
                    let _ = ui.painter().text(
                        ui.max_rect().center_bottom() - Vec2::new(0.0, 4.0),
                        Align2::CENTER_BOTTOM,
                        "OpenGL native renderer",
                        egui::FontId::proportional(11.0),
                        Color32::from_rgba_unmultiplied(
                            palette.text_muted.r(),
                            palette.text_muted.g(),
                            palette.text_muted.b(),
                            180,
                        ),
                    );
                });
            });
    }
}
