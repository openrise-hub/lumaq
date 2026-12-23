use crate::state::{format_bytes, RecordingFileInfo};
use crate::theme::Palette;
use egui::{
    Align, Button, Color32, CornerRadius, DragValue, Frame, Layout, Margin, RichText, ScrollArea,
    Stroke, Ui, Vec2,
};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum LibraryAction {
    None,
    Select(usize),
    Refresh,
    OpenFolder,
    OpenFile(PathBuf),
    RevealFile(PathBuf),
    Trim {
        path: PathBuf,
        start_secs: f64,
        end_secs: f64,
    },
    RequestDelete(PathBuf),
    CancelDelete,
    ConfirmDelete(PathBuf),
}

#[derive(Debug)]
pub struct LibraryViewState {
    pub selected_idx: Option<usize>,
    pub trim_start_secs: f64,
    pub trim_end_secs: f64,
    pub delete_confirm: Option<PathBuf>,
}

impl Default for LibraryViewState {
    fn default() -> Self {
        Self {
            selected_idx: None,
            trim_start_secs: 0.0,
            trim_end_secs: 10.0,
            delete_confirm: None,
        }
    }
}

pub fn render_library(
    ui: &mut Ui,
    recordings: &[RecordingFileInfo],
    state: &mut LibraryViewState,
    palette: &Palette,
) -> LibraryAction {
    let mut action = LibraryAction::None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} clip(s)", recordings.len()))
                .size(13.0)
                .strong()
                .color(palette.text_primary),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Open Folder").clicked() {
                action = LibraryAction::OpenFolder;
            }
            if ui.button("Refresh").clicked() {
                action = LibraryAction::Refresh;
            }
        });
    });
    ui.add_space(10.0);

    if recordings.is_empty() {
        render_empty_state(ui, palette);
        return action;
    }

    let valid_idx = state
        .selected_idx
        .filter(|&idx| idx < recordings.len())
        .unwrap_or(0);
    state.selected_idx = Some(valid_idx);

    ui.columns(2, |cols| {
        if let Some(left) = cols.get_mut(0) {
            merge_action(
                &mut action,
                render_clip_list(left, recordings, valid_idx, palette),
            );
        }
        if let (Some(right), Some(selected)) = (cols.get_mut(1), recordings.get(valid_idx)) {
            merge_action(
                &mut action,
                render_inspector(right, selected, state, palette),
            );
        }
    });

    action
}

fn render_empty_state(ui: &mut Ui, palette: &Palette) {
    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(28))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No recordings yet")
                        .size(14.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Record a clip from the Record tab and it will appear here.")
                        .size(12.0)
                        .color(palette.text_muted),
                );
            });
        });
}

fn render_clip_list(
    ui: &mut Ui,
    recordings: &[RecordingFileInfo],
    selected_idx: usize,
    palette: &Palette,
) -> LibraryAction {
    let mut action = LibraryAction::None;
    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ScrollArea::vertical().max_height(265.0).show(ui, |ui| {
                for (idx, clip) in recordings.iter().enumerate() {
                    let is_sel = idx == selected_idx;
                    let fill = if is_sel {
                        palette.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    };
                    let stroke = if is_sel {
                        Stroke::new(1.0, palette.accent)
                    } else {
                        Stroke::NONE
                    };
                    let resp = Frame::new()
                        .fill(fill)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::same(7))
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&clip.name)
                                        .size(12.0)
                                        .color(palette.text_primary),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(clip.format.to_ascii_uppercase())
                                        .size(10.5)
                                        .color(palette.text_muted),
                                );
                                ui.label(
                                    RichText::new(format_bytes(clip.size_bytes))
                                        .size(10.5)
                                        .monospace()
                                        .color(palette.text_secondary),
                                );
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        action = LibraryAction::Select(idx);
                    }
                    ui.add_space(3.0);
                }
            });
        });
    action
}

fn render_inspector(
    ui: &mut Ui,
    clip: &RecordingFileInfo,
    state: &mut LibraryViewState,
    palette: &Palette,
) -> LibraryAction {
    let mut action = LibraryAction::None;
    Frame::new()
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0, palette.border))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_height(265.0);
            ui.label(
                RichText::new(&clip.name)
                    .size(13.5)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(4.0);
            let meta = format!(
                "{}  |  {}",
                clip.format.to_ascii_uppercase(),
                format_bytes(clip.size_bytes)
            );
            ui.label(
                RichText::new(meta)
                    .monospace()
                    .size(11.5)
                    .color(palette.text_muted),
            );
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                let open_btn = Button::new(RichText::new("Open in Player").color(Color32::WHITE))
                    .fill(palette.accent)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(112.0, 30.0));
                if ui.add(open_btn).clicked() {
                    action = LibraryAction::OpenFile(clip.path.clone());
                }
                if ui.button("Reveal in Folder").clicked() {
                    action = LibraryAction::RevealFile(clip.path.clone());
                }
            });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);
            merge_action(
                &mut action,
                render_trim_controls(ui, &clip.path, state, palette),
            );

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);
            merge_action(
                &mut action,
                render_delete_controls(ui, &clip.path, state, palette),
            );
        });
    action
}

fn render_trim_controls(
    ui: &mut Ui,
    path: &Path,
    state: &mut LibraryViewState,
    palette: &Palette,
) -> LibraryAction {
    let mut action = LibraryAction::None;
    ui.label(
        RichText::new("Lossless Trim (seconds)")
            .size(12.0)
            .color(palette.text_secondary),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Start").size(11.5).color(palette.text_muted));
        ui.add(
            DragValue::new(&mut state.trim_start_secs)
                .range(0.0..=86_400.0)
                .speed(0.5),
        );
        ui.label(RichText::new("End").size(11.5).color(palette.text_muted));
        ui.add(
            DragValue::new(&mut state.trim_end_secs)
                .range(0.1..=86_400.0)
                .speed(0.5),
        );
        let valid = state.trim_end_secs > state.trim_start_secs;
        if ui.add_enabled(valid, Button::new("Trim Copy")).clicked() {
            action = LibraryAction::Trim {
                path: path.to_path_buf(),
                start_secs: state.trim_start_secs,
                end_secs: state.trim_end_secs,
            };
        }
    });
    action
}

fn render_delete_controls(
    ui: &mut Ui,
    path: &Path,
    state: &LibraryViewState,
    palette: &Palette,
) -> LibraryAction {
    let mut action = LibraryAction::None;
    let confirming = state.delete_confirm.as_deref() == Some(path);
    ui.horizontal(|ui| {
        if confirming {
            let confirm_btn = Button::new(RichText::new("Confirm Delete").color(Color32::WHITE))
                .fill(palette.accent)
                .stroke(Stroke::NONE);
            if ui.add(confirm_btn).clicked() {
                action = LibraryAction::ConfirmDelete(path.to_path_buf());
            }
            if ui.button("Cancel").clicked() {
                action = LibraryAction::CancelDelete;
            }
        } else if ui.button("Delete Clip").clicked() {
            action = LibraryAction::RequestDelete(path.to_path_buf());
        }
    });
    action
}

fn merge_action(current: &mut LibraryAction, next: LibraryAction) {
    if !matches!(next, LibraryAction::None) {
        *current = next;
    }
}
