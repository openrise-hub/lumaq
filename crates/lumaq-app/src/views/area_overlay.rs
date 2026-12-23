use crate::theme::Palette;
use crossbeam_channel::{bounded, Receiver};
use egui::{
    Align2, Area, Button, Color32, ColorImage, Context, CornerRadius, CursorIcon, FontId, Frame,
    Id, Key, Margin, Order, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions,
    Ui, Vec2, ViewportBuilder, ViewportId, WindowLevel,
};
use image::RgbaImage;
use lumaq_capture::{capture_monitor_raw_rgba, CaptureResult, MonitorInfo};
use lumaq_core::AreaRegion;
use std::time::Duration;

const MIN_SELECTION_PX: f32 = 16.0;
const HANDLE_RADIUS: f32 = 6.0;
const CAPTURE_SETTLE_MS: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AspectPreset {
    #[default]
    Free,
    Wide16x9,
    Tall9x16,
    Square1x1,
}

impl AspectPreset {
    pub const ALL: [Self; 4] = [Self::Free, Self::Wide16x9, Self::Tall9x16, Self::Square1x1];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Wide16x9 => "16:9",
            Self::Tall9x16 => "9:16",
            Self::Square1x1 => "1:1",
        }
    }

    #[must_use]
    pub const fn ratio(self) -> Option<f32> {
        match self {
            Self::Free => None,
            Self::Wide16x9 => Some(16.0 / 9.0),
            Self::Tall9x16 => Some(9.0 / 16.0),
            Self::Square1x1 => Some(1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerHandle {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl CornerHandle {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomRight,
        Self::BottomLeft,
    ];

    const fn cursor(self) -> CursorIcon {
        match self {
            Self::TopLeft | Self::BottomRight => CursorIcon::ResizeNwSe,
            Self::TopRight | Self::BottomLeft => CursorIcon::ResizeNeSw,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlayRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl OverlayRect {
    #[must_use]
    pub fn to_egui(self) -> Rect {
        Rect::from_min_size(
            Pos2::new(self.x, self.y),
            Vec2::new(self.width, self.height),
        )
    }

    #[must_use]
    pub fn default_centered(bounds: Vec2) -> Self {
        let w = (bounds.x * 0.55).clamp(MIN_SELECTION_PX, bounds.x);
        let h = (bounds.y * 0.55).clamp(MIN_SELECTION_PX, bounds.y);
        Self {
            x: (bounds.x - w) * 0.5,
            y: (bounds.y - h) * 0.5,
            width: w,
            height: h,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum DragMode {
    None,
    Draw {
        anchor: Pos2,
    },
    Move {
        grab_offset: Vec2,
    },
    Resize {
        handle: CornerHandle,
        origin: OverlayRect,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayOutcome {
    Open,
    Cancelled,
    UseArea(AreaRegion),
    RecordArea(AreaRegion),
}

pub struct ActiveOverlay {
    monitor: MonitorInfo,
    logical_size: Vec2,
    texture: TextureHandle,
    region: OverlayRect,
    aspect: AspectPreset,
    drag: DragMode,
}

impl ActiveOverlay {
    fn scale(&self) -> f32 {
        safe_scale(self.monitor.scale_factor)
    }
}

impl std::fmt::Debug for ActiveOverlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActiveOverlay")
            .field("monitor_id", &self.monitor.id)
            .field("region", &self.region)
            .field("aspect", &self.aspect)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum AreaOverlaySession {
    Capturing {
        rx: Receiver<CaptureResult<(MonitorInfo, RgbaImage)>>,
    },
    Active(ActiveOverlay),
}

impl AreaOverlaySession {
    #[must_use]
    pub fn start(ctx: &Context, monitor_index: usize) -> Self {
        let (tx, rx) = bounded(1);
        let wakeup = ctx.clone();
        let _worker = std::thread::Builder::new()
            .name("lumaq-area-snapshot".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_millis(CAPTURE_SETTLE_MS));
                let result = capture_monitor_raw_rgba(monitor_index);
                let _ = tx.send(result);
                wakeup.request_repaint();
            });
        Self::Capturing { rx }
    }

    pub fn poll_capture(&mut self, ctx: &Context) -> Option<String> {
        let Self::Capturing { rx } = self else {
            return None;
        };
        let Ok(result) = rx.try_recv() else {
            ctx.request_repaint_after(Duration::from_millis(30));
            return None;
        };
        let (monitor, rgba) = match result {
            Ok(pair) => pair,
            Err(err) => return Some(err.to_string()),
        };
        let scale = safe_scale(monitor.scale_factor);
        let size = [rgba.width() as usize, rgba.height() as usize];
        let logical_size = Vec2::new(
            u32_to_f32(rgba.width()) / scale,
            u32_to_f32(rgba.height()) / scale,
        );
        let color_img = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let texture = ctx.load_texture("lumaq_area_backdrop", color_img, TextureOptions::LINEAR);
        let region = OverlayRect::default_centered(logical_size);
        *self = Self::Active(ActiveOverlay {
            monitor,
            logical_size,
            texture,
            region,
            aspect: AspectPreset::Free,
            drag: DragMode::None,
        });
        None
    }

    pub fn show(&mut self, ctx: &Context, palette: &Palette) -> OverlayOutcome {
        let Self::Active(active) = self else {
            return OverlayOutcome::Open;
        };

        let scale = active.scale();
        let pos = Pos2::new(
            i32_to_f32(active.monitor.x) / scale,
            i32_to_f32(active.monitor.y) / scale,
        );
        let builder = ViewportBuilder::default()
            .with_title("Lumaq Area Selector")
            .with_position(pos)
            .with_inner_size(active.logical_size)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_window_level(WindowLevel::AlwaysOnTop);

        let mut outcome = OverlayOutcome::Open;
        let tex_id = active.texture.id();

        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("lumaq_area_overlay"),
            builder,
            |ui, _class| {
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    outcome = OverlayOutcome::Cancelled;
                    return;
                }
                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    outcome = OverlayOutcome::UseArea(to_area_region(active.region, scale));
                    return;
                }

                let full_rect = ui.max_rect();
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                ui.painter().image(tex_id, full_rect, uv, Color32::WHITE);

                let response = ui.interact(
                    full_rect,
                    Id::unique("lumaq_area_canvas"),
                    Sense::click_and_drag(),
                );
                update_drag_interaction(ui, &response, active);
                paint_overlay_chrome(ui, full_rect, active, palette);

                let toolbar_outcome = render_toolbar(ui.ctx(), active, palette);
                if toolbar_outcome != OverlayOutcome::Open {
                    outcome = toolbar_outcome;
                }
            },
        );

        outcome
    }
}

fn update_drag_interaction(ui: &Ui, response: &egui::Response, active: &mut ActiveOverlay) {
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let hover = ui.input(|i| i.pointer.hover_pos());
    let sel_rect = active.region.to_egui();

    if let Some(pos) = hover {
        if let Some(handle) = hit_corner_handle(sel_rect, pos) {
            ui.ctx().set_cursor_icon(handle.cursor());
        } else if sel_rect.contains(pos) {
            ui.ctx().set_cursor_icon(CursorIcon::Move);
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    if response.drag_started() {
        if let Some(pos) = pointer {
            active.drag = hit_corner_handle(sel_rect, pos).map_or_else(
                || {
                    if sel_rect.contains(pos) {
                        DragMode::Move {
                            grab_offset: pos - sel_rect.min,
                        }
                    } else {
                        DragMode::Draw { anchor: pos }
                    }
                },
                |handle| DragMode::Resize {
                    handle,
                    origin: active.region,
                },
            );
        }
    }

    if response.dragged() {
        if let Some(pos) = pointer {
            apply_active_drag(active, pos);
        }
    }

    if response.drag_stopped() {
        active.drag = DragMode::None;
    }
}

fn apply_active_drag(active: &mut ActiveOverlay, pos: Pos2) {
    let bounds = active.logical_size;
    match active.drag {
        DragMode::None => {}
        DragMode::Draw { anchor } => {
            active.region = compute_aspect_region(anchor, pos, active.aspect, bounds);
        }
        DragMode::Move { grab_offset } => {
            let moved = OverlayRect {
                x: pos.x - grab_offset.x,
                y: pos.y - grab_offset.y,
                width: active.region.width,
                height: active.region.height,
            };
            active.region = clamp_region(moved, bounds.x, bounds.y);
        }
        DragMode::Resize { handle, origin } => {
            let anchor = opposite_corner(origin.to_egui(), handle);
            active.region = resize_region(origin, handle, pos - anchor, active.aspect, bounds);
        }
    }
}

fn opposite_corner(orig_rect: Rect, handle: CornerHandle) -> Pos2 {
    match handle {
        CornerHandle::TopLeft => orig_rect.right_bottom(),
        CornerHandle::TopRight => orig_rect.left_bottom(),
        CornerHandle::BottomRight => orig_rect.left_top(),
        CornerHandle::BottomLeft => orig_rect.right_top(),
    }
}

fn paint_overlay_chrome(ui: &Ui, full: Rect, active: &ActiveOverlay, palette: &Palette) {
    let painter = ui.painter();
    let sel = active.region.to_egui();
    let dim = Color32::from_black_alpha(148);
    let dragging = !matches!(active.drag, DragMode::None);

    painter.rect_filled(
        Rect::from_min_max(full.min, Pos2::new(full.right(), sel.top())),
        0.0,
        dim,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(full.left(), sel.bottom()), full.max),
        0.0,
        dim,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(full.left(), sel.top()),
            Pos2::new(sel.left(), sel.bottom()),
        ),
        0.0,
        dim,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(sel.right(), sel.top()),
            Pos2::new(full.right(), sel.bottom()),
        ),
        0.0,
        dim,
    );

    painter.rect_stroke(
        sel,
        CornerRadius::ZERO,
        Stroke::new(2.0, palette.accent),
        StrokeKind::Outside,
    );

    if dragging {
        let guide = Stroke::new(1.0, Color32::from_white_alpha(95));
        for frac in [1.0_f32 / 3.0, 2.0 / 3.0] {
            let x = sel.width().mul_add(frac, sel.left());
            let y = sel.height().mul_add(frac, sel.top());
            painter.line_segment([Pos2::new(x, sel.top()), Pos2::new(x, sel.bottom())], guide);
            painter.line_segment([Pos2::new(sel.left(), y), Pos2::new(sel.right(), y)], guide);
        }
    }

    for pos in corner_positions(sel) {
        painter.circle_filled(pos, HANDLE_RADIUS, Color32::WHITE);
        painter.circle_stroke(pos, HANDLE_RADIUS, Stroke::new(2.0, palette.accent));
    }

    let phys = to_area_region(active.region, active.scale());
    let badge_pos = Pos2::new(sel.left(), (sel.top() - 26.0).max(8.0));
    let badge_text = format!("{} x {}", phys.width, phys.height);
    let badge_rect = Rect::from_min_size(badge_pos, Vec2::new(88.0, 20.0));
    painter.rect_filled(
        badge_rect,
        CornerRadius::same(5),
        Color32::from_black_alpha(205),
    );
    painter.text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        badge_text,
        FontId::monospace(11.0),
        Color32::WHITE,
    );
}

fn render_toolbar(ctx: &Context, active: &mut ActiveOverlay, palette: &Palette) -> OverlayOutcome {
    let mut outcome = OverlayOutcome::Open;
    let sel = active.region.to_egui();
    let bounds = active.logical_size;
    let scale = active.scale();
    let toolbar_y = if sel.bottom() + 56.0 < bounds.y {
        sel.bottom() + 10.0
    } else {
        (sel.top() - 52.0).max(10.0)
    };
    let toolbar_x = (sel.center().x - 210.0).clamp(12.0, (bounds.x - 432.0).max(12.0));

    Area::new(Id::unique("lumaq_area_toolbar"))
        .order(Order::Foreground)
        .fixed_pos(Pos2::new(toolbar_x, toolbar_y))
        .show(ctx, |ui| {
            Frame::new()
                .fill(palette.bg_surface)
                .stroke(Stroke::new(1.0, palette.border_strong))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for preset in AspectPreset::ALL {
                            if ui
                                .selectable_label(active.aspect == preset, preset.label())
                                .clicked()
                            {
                                active.aspect = preset;
                            }
                        }
                        ui.separator();
                        let rec = Button::new(
                            egui::RichText::new("Record Area")
                                .color(Color32::WHITE)
                                .strong(),
                        )
                        .fill(palette.accent)
                        .stroke(Stroke::NONE);
                        if ui.add(rec).clicked() {
                            outcome =
                                OverlayOutcome::RecordArea(to_area_region(active.region, scale));
                        }
                        if ui.button("Use Area").clicked() {
                            outcome = OverlayOutcome::UseArea(to_area_region(active.region, scale));
                        }
                        if ui.button("Cancel").clicked() {
                            outcome = OverlayOutcome::Cancelled;
                        }
                    });
                });
        });

    outcome
}

fn corner_positions(rect: Rect) -> [Pos2; 4] {
    [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ]
}

fn hit_corner_handle(rect: Rect, pos: Pos2) -> Option<CornerHandle> {
    let corners = corner_positions(rect);
    for (handle, corner) in CornerHandle::ALL.into_iter().zip(corners) {
        if corner.distance(pos) <= HANDLE_RADIUS + 6.0 {
            return Some(handle);
        }
    }
    None
}

#[must_use]
pub fn clamp_region(rect: OverlayRect, max_w: f32, max_h: f32) -> OverlayRect {
    let w = rect
        .width
        .clamp(MIN_SELECTION_PX.min(max_w), max_w.max(1.0));
    let h = rect
        .height
        .clamp(MIN_SELECTION_PX.min(max_h), max_h.max(1.0));
    let x = rect.x.clamp(0.0, (max_w - w).max(0.0));
    let y = rect.y.clamp(0.0, (max_h - h).max(0.0));
    OverlayRect {
        x,
        y,
        width: w,
        height: h,
    }
}

#[must_use]
pub fn compute_aspect_region(
    anchor: Pos2,
    current: Pos2,
    aspect: AspectPreset,
    bounds: Vec2,
) -> OverlayRect {
    let cx = current.x.clamp(0.0, bounds.x);
    let cy = current.y.clamp(0.0, bounds.y);
    let mut w = (cx - anchor.x).abs().max(MIN_SELECTION_PX);
    let mut h = (cy - anchor.y).abs().max(MIN_SELECTION_PX);

    if let Some(ratio) = aspect.ratio() {
        if w / h > ratio {
            w = h * ratio;
        } else {
            h = w / ratio;
        }
        w = w.min(bounds.x);
        h = h.min(bounds.y);
    }

    let x = if cx >= anchor.x {
        anchor.x
    } else {
        anchor.x - w
    };
    let y = if cy >= anchor.y {
        anchor.y
    } else {
        anchor.y - h
    };
    clamp_region(
        OverlayRect {
            x,
            y,
            width: w,
            height: h,
        },
        bounds.x,
        bounds.y,
    )
}

#[must_use]
pub fn resize_region(
    origin: OverlayRect,
    handle: CornerHandle,
    delta: Vec2,
    aspect: AspectPreset,
    bounds: Vec2,
) -> OverlayRect {
    let anchor = opposite_corner(origin.to_egui(), handle);
    compute_aspect_region(anchor, anchor + delta, aspect, bounds)
}

#[must_use]
pub fn to_area_region(rect: OverlayRect, scale_factor: f32) -> AreaRegion {
    let scale = safe_scale(scale_factor);
    let x = f32_to_i32((rect.x * scale).round().max(0.0));
    let y = f32_to_i32((rect.y * scale).round().max(0.0));
    let raw_w = f32_to_u32((rect.width * scale).round().max(2.0));
    let raw_h = f32_to_u32((rect.height * scale).round().max(2.0));
    AreaRegion {
        x,
        y,
        width: raw_w & !1,
        height: raw_h & !1,
    }
}

fn safe_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.25 {
        scale
    } else {
        1.0
    }
}

fn u32_to_f32(value: u32) -> f32 {
    let high = u16::try_from(value >> 16).unwrap_or(u16::MAX);
    let low = u16::try_from(value & 0xFFFF).unwrap_or(0);
    f32::from(high).mul_add(65_536.0, f32::from(low))
}

fn i32_to_f32(value: i32) -> f32 {
    if value >= 0 {
        u32_to_f32(value.unsigned_abs())
    } else {
        -u32_to_f32(value.unsigned_abs())
    }
}

fn f32_to_u32(value: f32) -> u32 {
    let rounded = value.round().clamp(0.0, 100_000.0);
    format!("{rounded:.0}").parse::<u32>().unwrap_or(2)
}

fn f32_to_i32(value: f32) -> i32 {
    let rounded = value.round().clamp(-100_000.0, 100_000.0);
    format!("{rounded:.0}").parse::<i32>().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{
        clamp_region, compute_aspect_region, resize_region, to_area_region, AspectPreset,
        CornerHandle, OverlayRect,
    };
    use egui::{Pos2, Vec2};

    #[test]
    fn clamp_region_stays_inside_monitor_bounds() {
        let rect = OverlayRect {
            x: 1800.0,
            y: -40.0,
            width: 400.0,
            height: 300.0,
        };
        let clamped = clamp_region(rect, 1920.0, 1080.0);
        assert_eq!(clamped.x, 1520.0);
        assert_eq!(clamped.y, 0.0);
        assert_eq!(clamped.width, 400.0);
        assert_eq!(clamped.height, 300.0);
    }

    #[test]
    fn compute_aspect_region_locks_ratio() {
        let bounds = Vec2::new(1920.0, 1080.0);
        let rect = compute_aspect_region(
            Pos2::new(100.0, 100.0),
            Pos2::new(900.0, 900.0),
            AspectPreset::Wide16x9,
            bounds,
        );
        let ratio = rect.width / rect.height;
        assert!((ratio - (16.0 / 9.0)).abs() < 0.01);

        let square = compute_aspect_region(
            Pos2::new(500.0, 500.0),
            Pos2::new(200.0, 100.0),
            AspectPreset::Square1x1,
            bounds,
        );
        assert!((square.width - square.height).abs() < 0.01);
        assert!(square.x <= 500.0);
        assert!(square.y <= 500.0);
    }

    #[test]
    fn resize_region_preserves_opposite_corner() {
        let bounds = Vec2::new(1920.0, 1080.0);
        let orig = OverlayRect {
            x: 100.0,
            y: 200.0,
            width: 400.0,
            height: 300.0,
        };
        let resized = resize_region(
            orig,
            CornerHandle::BottomRight,
            Vec2::new(500.0, 400.0),
            AspectPreset::Free,
            bounds,
        );
        assert_eq!(resized.x, 100.0);
        assert_eq!(resized.y, 200.0);
        assert_eq!(resized.width, 500.0);
        assert_eq!(resized.height, 400.0);
    }

    #[test]
    fn to_area_region_scales_and_forces_even_dimensions() {
        let rect = OverlayRect {
            x: 10.0,
            y: 20.0,
            width: 100.5,
            height: 50.5,
        };
        let phys = to_area_region(rect, 2.0);
        assert_eq!(phys.x, 20);
        assert_eq!(phys.y, 40);
        assert_eq!(phys.width % 2, 0);
        assert_eq!(phys.height % 2, 0);
    }
}
