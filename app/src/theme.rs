use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AccentTheme {
    Pink = 0,
    Blue = 1,
    Purple = 2,
    BlueGreen = 3,
    Orange = 4,
}

impl AccentTheme {
    pub const ALL: [AccentTheme; 5] = [
        AccentTheme::Pink,
        AccentTheme::Blue,
        AccentTheme::Purple,
        AccentTheme::BlueGreen,
        AccentTheme::Orange,
    ];

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Pink,
            1 => Self::Blue,
            2 => Self::Purple,
            3 => Self::BlueGreen,
            4 => Self::Orange,
            _ => Self::Pink,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pink => "Pink",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
            Self::BlueGreen => "Blue and green",
            Self::Orange => "Orange",
        }
    }

    pub fn accent(self) -> Color32 {
        match self {
            Self::Pink => Color32::from_rgb(0xE9, 0x1E, 0x63),
            Self::Blue => Color32::from_rgb(0x19, 0x76, 0xD2),
            Self::Purple => Color32::from_rgb(0x7B, 0x1F, 0xA2),
            Self::BlueGreen => Color32::from_rgb(0x00, 0x96, 0x88),
            Self::Orange => Color32::from_rgb(0xFF, 0x57, 0x22),
        }
    }

    pub fn accent_light(self) -> Color32 {
        match self {
            Self::Pink => Color32::from_rgb(0xF0, 0x62, 0x92),
            Self::Blue => Color32::from_rgb(0x42, 0xA5, 0xF5),
            Self::Purple => Color32::from_rgb(0x9C, 0x27, 0xB0),
            Self::BlueGreen => Color32::from_rgb(0x26, 0xA6, 0x9A),
            Self::Orange => Color32::from_rgb(0xFF, 0x8A, 0x65),
        }
    }

    pub fn accent_dark(self) -> Color32 {
        match self {
            Self::Pink => Color32::from_rgb(0xC2, 0x18, 0x5B),
            Self::Blue => Color32::from_rgb(0x0D, 0x47, 0xA1),
            Self::Purple => Color32::from_rgb(0x6A, 0x1B, 0x9A),
            Self::BlueGreen => Color32::from_rgb(0x00, 0x69, 0x5C),
            Self::Orange => Color32::from_rgb(0xE6, 0x4A, 0x19),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub window_bg: Color32,
    pub page_bg: Color32,
    pub surface: Color32,
    pub card: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub text_faint: Color32,
    pub divider: Color32,
    pub hover_bg: Color32,
    pub highlight_bg: Color32,
    pub selection_bg: Color32,
    pub toggle_off_bg: Color32,
    pub control_border: Color32,
    pub progress_track: Color32,
    pub accent: Color32,
    pub accent_light: Color32,
    pub accent_dark: Color32,
    pub module_converter: Color32,
    pub module_recorder: Color32,
    pub module_audio: Color32,
    pub module_device: Color32,
    pub module_cast: Color32,
    pub module_library: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
}

impl Palette {
    pub fn build(dark: bool, theme: AccentTheme) -> Self {
        let accent = theme.accent();
        let accent_light = theme.accent_light();
        let accent_dark = theme.accent_dark();
        if dark {
            Self {
                dark: true,
                window_bg: Color32::from_rgb(0x14, 0x13, 0x20),
                page_bg: Color32::from_rgb(0x1C, 0x1B, 0x2A),
                surface: Color32::from_rgb(0x25, 0x23, 0x36),
                card: Color32::from_rgb(0x2D, 0x2B, 0x3E),
                text: Color32::WHITE,
                text_2: Color32::from_rgba_unmultiplied(255, 255, 255, 176),
                text_faint: Color32::from_rgba_unmultiplied(255, 255, 255, 95),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                highlight_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 31),
                selection_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 48),
                toggle_off_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 56),
                control_border: Color32::from_rgba_unmultiplied(255, 255, 255, 31),
                progress_track: Color32::from_rgba_unmultiplied(255, 255, 255, 31),
                accent,
                accent_light,
                accent_dark,
                module_converter: Color32::from_rgb(0xFF, 0x57, 0x22),
                module_recorder: Color32::from_rgb(0x4C, 0xAF, 0x50),
                module_audio: Color32::from_rgb(0xFF, 0x98, 0x00),
                module_device: Color32::from_rgb(0x00, 0x96, 0x88),
                module_cast: Color32::from_rgb(0x3F, 0x51, 0xB5),
                module_library: Color32::from_rgb(0xFF, 0x57, 0x22),
                danger: Color32::from_rgb(0xEF, 0x53, 0x50),
                success: Color32::from_rgb(0x4C, 0xAF, 0x50),
                warning: Color32::from_rgb(0xFF, 0xA7, 0x26),
            }
        } else {
            Self {
                dark: false,
                window_bg: Color32::from_rgb(0xF5, 0xF5, 0xFA),
                page_bg: Color32::WHITE,
                surface: Color32::from_rgb(0xF0, 0xEF, 0xF5),
                card: Color32::WHITE,
                text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
                text_2: Color32::from_rgba_unmultiplied(0, 0, 0, 153),
                text_faint: Color32::from_rgba_unmultiplied(0, 0, 0, 92),
                divider: Color32::from_rgba_unmultiplied(0, 0, 0, 22),
                hover_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 14),
                highlight_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 22),
                selection_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 32),
                toggle_off_bg: Color32::from_rgba_unmultiplied(0, 0, 0, 72),
                control_border: Color32::from_rgba_unmultiplied(0, 0, 0, 56),
                progress_track: Color32::from_rgba_unmultiplied(0, 0, 0, 31),
                accent,
                accent_light,
                accent_dark,
                module_converter: Color32::from_rgb(0xFF, 0x57, 0x22),
                module_recorder: Color32::from_rgb(0x4C, 0xAF, 0x50),
                module_audio: Color32::from_rgb(0xFF, 0x98, 0x00),
                module_device: Color32::from_rgb(0x00, 0x96, 0x88),
                module_cast: Color32::from_rgb(0x3F, 0x51, 0xB5),
                module_library: Color32::from_rgb(0xFF, 0x57, 0x22),
                danger: Color32::from_rgb(0xE5, 0x39, 0x35),
                success: Color32::from_rgb(0x38, 0x8E, 0x3C),
                warning: Color32::from_rgb(0xFB, 0x8C, 0x00),
            }
        }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let mut visuals = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };

        visuals.panel_fill = self.window_bg;
        visuals.window_fill = self.card;
        visuals.extreme_bg_color = self.card;
        visuals.faint_bg_color = self.surface;
        visuals.override_text_color = Some(self.text);
        visuals.selection.bg_fill = with_alpha(self.accent, 110);
        visuals.selection.stroke = Stroke::new(1.0_f32, self.accent_light);
        visuals.widgets.noninteractive.bg_fill = self.card;
        visuals.widgets.noninteractive.weak_bg_fill = self.card;
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.divider);
        visuals.widgets.inactive.bg_fill = self.card;
        visuals.widgets.inactive.weak_bg_fill = self.card;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.control_border);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        let hovered_fill = if self.dark {
            Color32::from_rgb(0x38, 0x35, 0x4D)
        } else {
            Color32::from_rgb(0xE8, 0xE7, 0xF0)
        };
        visuals.widgets.hovered.bg_fill = hovered_fill;
        visuals.widgets.hovered.weak_bg_fill = hovered_fill;
        visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent_light);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        visuals.widgets.active.bg_fill = self.accent;
        visuals.widgets.active.weak_bg_fill = self.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
        visuals.widgets.active.corner_radius = CornerRadius::same(6);
        visuals.widgets.open.bg_fill = self.card;
        visuals.widgets.open.weak_bg_fill = self.card;
        visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text);
        visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent);
        visuals.widgets.open.corner_radius = CornerRadius::same(6);
        visuals.window_corner_radius = CornerRadius::same(12);

        ctx.set_visuals(visuals);
    }
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn brighten(c: Color32, amount: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r().saturating_add(amount),
        c.g().saturating_add(amount),
        c.b().saturating_add(amount),
        c.a(),
    )
}

/// 38 x 20 pill switch matching `.switch` in index-VivF5nj-.css.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, pal: &Palette) -> Response {
    let desired_size = Vec2::new(38.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired_size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let bg = if *on { pal.accent } else { pal.toggle_off_bg };
        ui.painter().rect_filled(rect, CornerRadius::same(10), bg);
        let knob_x = if *on {
            rect.right() - 10.0
        } else {
            rect.left() + 10.0
        };
        let center = Pos2::new(knob_x, rect.center().y);
        ui.painter().circle_filled(
            center + Vec2::new(0.0, 1.0),
            8.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 70),
        );
        ui.painter().circle_filled(center, 8.0, Color32::WHITE);
    }
    response
}

/// 4px rounded progress bar matching `.progress` in index-VivF5nj-.css.
pub fn progress_bar_4px(ui: &mut Ui, fraction: f32, fill_color: Color32, pal: &Palette) {
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 4.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(2), pal.progress_track);
        let clamped = fraction.clamp(0.0, 1.0);
        if clamped > 0.0 {
            let fill_rect =
                Rect::from_min_size(rect.min, Vec2::new((rect.width() * clamped).max(4.0), 4.0));
            ui.painter()
                .rect_filled(fill_rect, CornerRadius::same(2), fill_color);
        }
    }
}

/// Circular icon button (`icon-btn`: transparent idle, `hover_bg` on hover).
pub fn icon_button(
    ui: &mut Ui,
    size: f32,
    icon: crate::icons::Icon,
    icon_size: f32,
    icon_color: Color32,
    tooltip: &str,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same((size * 0.5) as u8),
                pal.hover_bg,
            );
        }
        crate::icons::paint_icon(ui.painter(), rect, icon, icon_size, icon_color);
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// Small tool pill button (`.btn-tool`).
pub fn tool_button(
    ui: &mut Ui,
    icon: Option<crate::icons::Icon>,
    label: &str,
    active: bool,
    pal: &Palette,
) -> Response {
    let font = egui::FontId::proportional(12.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, pal.text);
    let icon_space = if icon.is_some() { 18.0 } else { 0.0 };
    let size = Vec2::new(galley.size().x + icon_space + 20.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if active || resp.hovered() {
            pal.highlight_bg
        } else {
            pal.hover_bg
        };
        ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
        let mut x = rect.left() + 10.0;
        if let Some(ic) = icon {
            let ic_rect = Rect::from_center_size(Pos2::new(x + 6.0, rect.center().y), Vec2::splat(13.0));
            crate::icons::paint_icon(ui.painter(), ic_rect, ic, 13.0, pal.text);
            x += 18.0;
        }
        ui.painter().galley(
            Pos2::new(x, rect.center().y - galley.size().y * 0.5),
            galley,
            pal.text,
        );
    }
    resp
}

/// Card container with 12px corner radius and subtle border matching `.dl-card` / `.vc-card`.
pub fn card_frame(pal: &Palette, padding: i8) -> egui::Frame {
    egui::Frame::NONE
        .fill(pal.card)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(padding))
        .stroke(Stroke::new(
            1.0_f32,
            if pal.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 11)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 18)
            },
        ))
}

/// Standard module header matching `Sn` (38x38 colored circle icon + 18px title + optional children).
pub fn module_header(
    ui: &mut Ui,
    icon: crate::icons::Icon,
    title: &str,
    accent: Color32,
    pal: &Palette,
    extra: impl FnOnce(&mut Ui),
) {
    egui::Frame::NONE
        .fill(pal.surface)
        .corner_radius(CornerRadius {
            nw: 12,
            ne: 12,
            sw: 0,
            se: 0,
        })
        .inner_margin(egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (badge_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                ui.painter()
                    .circle_filled(badge_rect.center(), 19.0, accent);
                crate::icons::paint_icon(ui.painter(), badge_rect, icon, 20.0, Color32::WHITE);
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(title)
                        .size(18.0)
                        .strong()
                        .color(pal.text),
                );
            });
            extra(ui);
        });
}

pub fn draw_outlined_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: u8,
    fill: Color32,
    stroke: Stroke,
) {
    painter.rect_filled(rect, CornerRadius::same(radius), fill);
    painter.rect_stroke(rect, CornerRadius::same(radius), stroke, StrokeKind::Inside);
}
