use crate::state::ThemeMode;
use egui::{
    Color32, Context, CornerRadius, FontId, Margin, Painter, Pos2, Rect, Shadow, Stroke,
    StrokeKind, Style, TextStyle, Vec2, Visuals,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogoStatus {
    #[default]
    Idle,
    Recording,
    Paused,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_canvas: Color32,
    pub bg_surface: Color32,
    pub bg_elevated: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub amber: Color32,
    pub amber_soft: Color32,
    pub success: Color32,
    pub success_soft: Color32,
}

impl Palette {
    #[must_use]
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    #[must_use]
    pub fn dark() -> Self {
        Self {
            bg_canvas: Color32::from_rgb(0x0C, 0x0D, 0x10),
            bg_surface: Color32::from_rgb(0x13, 0x15, 0x1A),
            bg_elevated: Color32::from_rgb(0x1A, 0x1D, 0x24),
            bg_hover: Color32::from_rgb(0x23, 0x27, 0x31),
            border: Color32::from_rgb(0x26, 0x2A, 0x34),
            border_strong: Color32::from_rgb(0x36, 0x3C, 0x4A),
            text_primary: Color32::from_rgb(0xF4, 0xF6, 0xFA),
            text_secondary: Color32::from_rgb(0xA1, 0xA8, 0xB8),
            text_muted: Color32::from_rgb(0x6E, 0x76, 0x87),
            accent: Color32::from_rgb(0xE5, 0x48, 0x4D),
            accent_hover: Color32::from_rgb(0xF2, 0x55, 0x5A),
            accent_soft: Color32::from_rgba_unmultiplied(0xE5, 0x48, 0x4D, 40),
            amber: Color32::from_rgb(0xF5, 0x9E, 0x0B),
            amber_soft: Color32::from_rgba_unmultiplied(0xF5, 0x9E, 0x0B, 42),
            success: Color32::from_rgb(0x22, 0xC5, 0x5E),
            success_soft: Color32::from_rgba_unmultiplied(0x22, 0xC5, 0x5E, 36),
        }
    }

    #[must_use]
    pub fn light() -> Self {
        Self {
            bg_canvas: Color32::from_rgb(0xF4, 0xF5, 0xF7),
            bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            bg_elevated: Color32::from_rgb(0xEC, 0xEE, 0xF3),
            bg_hover: Color32::from_rgb(0xE2, 0xE5, 0xEC),
            border: Color32::from_rgb(0xD8, 0xDC, 0xE5),
            border_strong: Color32::from_rgb(0xB8, 0xBF, 0xCC),
            text_primary: Color32::from_rgb(0x11, 0x13, 0x18),
            text_secondary: Color32::from_rgb(0x4B, 0x52, 0x62),
            text_muted: Color32::from_rgb(0x6B, 0x72, 0x80),
            accent: Color32::from_rgb(0xDC, 0x35, 0x3B),
            accent_hover: Color32::from_rgb(0xC6, 0x28, 0x2E),
            accent_soft: Color32::from_rgba_unmultiplied(0xDC, 0x35, 0x3B, 28),
            amber: Color32::from_rgb(0xD9, 0x77, 0x06),
            amber_soft: Color32::from_rgba_unmultiplied(0xD9, 0x77, 0x06, 30),
            success: Color32::from_rgb(0x16, 0xA3, 0x4A),
            success_soft: Color32::from_rgba_unmultiplied(0x16, 0xA3, 0x4A, 28),
        }
    }
}

pub fn apply_theme(ctx: &Context, mode: ThemeMode) {
    let palette = Palette::for_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Dark => Visuals::dark(),
        ThemeMode::Light => Visuals::light(),
    };

    visuals.panel_fill = palette.bg_canvas;
    visuals.window_fill = palette.bg_surface;
    visuals.faint_bg_color = palette.bg_surface;
    visuals.extreme_bg_color = palette.bg_elevated;
    visuals.override_text_color = Some(palette.text_primary);
    visuals.weak_text_color = Some(palette.text_muted);
    visuals.hyperlink_color = palette.accent;
    visuals.warn_fg_color = palette.amber;
    visuals.error_fg_color = palette.accent;
    visuals.window_stroke = Stroke::new(1.0, palette.border);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(90),
    };
    visuals.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(70),
    };
    visuals.selection.bg_fill = palette.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);

    let radius_sm = CornerRadius::same(7);
    visuals.widgets.noninteractive.bg_fill = palette.bg_surface;
    visuals.widgets.noninteractive.weak_bg_fill = palette.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_secondary);
    visuals.widgets.noninteractive.corner_radius = radius_sm;

    visuals.widgets.inactive.bg_fill = palette.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = palette.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.inactive.corner_radius = radius_sm;

    visuals.widgets.hovered.bg_fill = palette.bg_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.bg_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.hovered.corner_radius = radius_sm;
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.active.corner_radius = radius_sm;
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = palette.bg_hover;
    visuals.widgets.open.weak_bg_fill = palette.bg_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, palette.border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, palette.text_primary);
    visuals.widgets.open.corner_radius = radius_sm;

    let mut style = Style {
        visuals,
        ..Style::default()
    };
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(11.0, 6.0);
    style.spacing.window_margin = Margin::same(14);
    style.spacing.interact_size = Vec2::new(32.0, 28.0);
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(16.0));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(13.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(12.5));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.0));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(12.0));

    let egui_theme = match mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };
    ctx.set_theme(egui_theme);
    ctx.set_style_of(egui_theme, style);
}

pub fn paint_lumaq_logo(painter: &Painter, center: Pos2, size: f32, status: LogoStatus) {
    let half = size * 0.5;
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let scale = size / 64.0;
    let corner = u8_clamped(15.0 * scale);

    painter.rect(
        rect,
        CornerRadius::same(corner),
        Color32::from_rgb(0x16, 0x19, 0x22),
        Stroke::new((1.4 * scale).max(0.8), Color32::from_white_alpha(36)),
        StrokeKind::Inside,
    );

    paint_viewfinder_brackets(painter, center, half, scale);

    let (core_color, ring_alpha) = match status {
        LogoStatus::Idle => (Color32::from_rgb(0xE5, 0x48, 0x4D), 88),
        LogoStatus::Recording => (Color32::from_rgb(0xF2, 0x55, 0x5A), 165),
        LogoStatus::Paused => (Color32::from_rgb(0xF5, 0x9E, 0x0B), 130),
    };

    let ring_color =
        Color32::from_rgba_unmultiplied(core_color.r(), core_color.g(), core_color.b(), ring_alpha);
    painter.circle_stroke(
        center,
        14.2 * scale,
        Stroke::new((1.6 * scale).max(0.9), ring_color),
    );
    painter.circle_filled(center, 9.8 * scale, core_color);
    painter.circle_stroke(
        center,
        9.2 * scale,
        Stroke::new((1.0 * scale).max(0.6), Color32::from_white_alpha(42)),
    );
}

fn paint_viewfinder_brackets(painter: &Painter, center: Pos2, half: f32, scale: f32) {
    let outer = 14.5_f32.mul_add(-scale, half);
    let arm = 8.0 * scale;
    let stroke = Stroke::new((2.6 * scale).max(1.2), Color32::from_rgb(0xF4, 0xF6, 0xFA));

    let corners = [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for (sx, sy) in corners {
        let tip = Pos2::new(sx.mul_add(outer, center.x), sy.mul_add(outer, center.y));
        let horiz = Pos2::new(sx.mul_add(-arm, tip.x), tip.y);
        let vert = Pos2::new(tip.x, sy.mul_add(-arm, tip.y));
        painter.line_segment([tip, horiz], stroke);
        painter.line_segment([tip, vert], stroke);
    }
}

fn u8_clamped(value: f32) -> u8 {
    let rounded = value.round().clamp(0.0, 255.0);
    format!("{rounded:.0}").parse::<u8>().unwrap_or(6)
}
