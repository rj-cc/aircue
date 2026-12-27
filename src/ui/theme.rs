use egui::{Color32, Context, Visuals};

pub const BACKGROUND: Color32 = Color32::from_rgb(11, 16, 28);
pub const HEADER: Color32 = Color32::from_rgb(14, 22, 40);
pub const PANEL: Color32 = Color32::from_rgb(18, 28, 48);
pub const BORDER: Color32 = Color32::from_rgb(42, 64, 102);
pub const TEXT: Color32 = Color32::from_rgb(232, 240, 252);
pub const MUTED: Color32 = Color32::from_rgb(156, 176, 206);
pub const ACCENT: Color32 = Color32::from_rgb(64, 156, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(28, 58, 102);
pub const SELECTED: Color32 = Color32::from_rgb(24, 72, 132);
pub const ON_AIR: Color32 = Color32::from_rgb(46, 196, 182);
pub const NEXT: Color32 = Color32::from_rgb(96, 176, 255);

pub fn apply_theme(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = BACKGROUND;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = SELECTED;
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 42, 70);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(36, 62, 104);
    visuals.widgets.active.bg_fill = SELECTED;
    ctx.set_visuals(visuals);
}
