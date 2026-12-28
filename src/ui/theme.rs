use egui::{Color32, Context};

pub const BACKGROUND: Color32 = Color32::from_rgb(11, 16, 28);
pub const HEADER: Color32 = Color32::from_rgb(14, 22, 40);
pub const PANEL: Color32 = Color32::from_rgb(17, 25, 42);
pub const BORDER: Color32 = Color32::from_rgb(40, 56, 86);
pub const TEXT: Color32 = Color32::from_rgb(232, 238, 248);
pub const MUTED: Color32 = Color32::from_rgb(150, 166, 192);
pub const ACCENT: Color32 = Color32::from_rgb(64, 156, 255);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(24, 46, 78);
pub const SELECTED: Color32 = Color32::from_rgb(24, 72, 132);
pub const ON_AIR: Color32 = Color32::from_rgb(46, 196, 182);
pub const NEXT: Color32 = Color32::from_rgb(96, 176, 255);

pub const FONT_CAPTION: f32 = 12.0;
pub const FONT_BODY: f32 = 14.0;
pub const FONT_SECTION: f32 = 16.0;
pub const FONT_TITLE: f32 = 24.0;

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;

pub const RADIUS_DEFAULT: f32 = 8.0;

pub fn shadcn_theme() -> shadcn_egui::Theme {
    let mut dark = shadcn_egui::Palette::dark();
    dark.background = BACKGROUND;
    dark.foreground = TEXT;
    dark.card = PANEL;
    dark.card_foreground = TEXT;
    dark.popover = Color32::from_rgb(20, 30, 50);
    dark.popover_foreground = TEXT;
    dark.primary = ACCENT;
    dark.primary_foreground = Color32::from_rgb(6, 14, 28);
    dark.secondary = Color32::from_rgb(28, 40, 64);
    dark.secondary_foreground = Color32::from_rgb(226, 234, 246);
    dark.muted = Color32::from_rgb(22, 32, 52);
    dark.muted_foreground = MUTED;
    dark.accent = ACCENT_SOFT;
    dark.accent_foreground = Color32::from_rgb(186, 214, 255);
    dark.border = BORDER;
    dark.input = Color32::from_rgb(46, 64, 96);
    dark.ring = ACCENT;

    let mut theme = shadcn_egui::Theme::new(
        shadcn_egui::style::Style::nova(),
        shadcn_egui::Palette::light(),
        dark,
        RADIUS_DEFAULT,
    );
    theme.icons = shadcn_egui::icons::phosphor::SLOTS;
    theme
}

pub fn icon(ui: &mut egui::Ui, ic: shadcn_egui::Icon, size: f32, color: Color32) {
    ui.add(shadcn_egui::components::icon::IconView::new(&ic).size(size).color(color));
}

pub fn apply_theme(ctx: &Context) {
    ctx.set_theme(egui::Theme::Dark);
    shadcn_theme().apply(ctx);
}
