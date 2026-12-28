//! Editor layout, TV studio rundown UI, overlays configuration, and stage rendering.

mod icons;
mod theme;

pub use theme::apply_theme;

use egui::{Align, Align2, Color32, FontId, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use shadcn_egui::components::button::{Button as ShadButton, ButtonSize, ButtonVariant};
use shadcn_egui::components::dialog::{self as shadcn_dialog, Dialog};
use shadcn_egui::components::input::Input as ShadInput;
use shadcn_egui::components::separator::Separator;
use shadcn_egui::components::switch::Switch;
use shadcn_egui::icons::phosphor;

use crate::app::UiAction;
use crate::compositor::Transition;
use crate::display::MonitorInfo;
use crate::overlay::{
    LogoConfig, LogoPosition, TickerConfig, TickerDirection, TickerFont, TickerPosition,
    TickerPreset,
};
use crate::playback::PlaybackState;
use crate::store::MediaKind;
use icons::Icon;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub id: &'static str,
    pub title: &'static str,
    pub empty_message: &'static str,
}

pub const REGIONS: [Region; 4] = [
    Region {
        id: "playlists",
        title: "Playlists",
        empty_message: "No playlist yet",
    },
    Region {
        id: "items",
        title: "Playlist items",
        empty_message: "No items yet",
    },
    Region {
        id: "preview",
        title: "Preview",
        empty_message: "Nothing to preview",
    },
    Region {
        id: "controls",
        title: "Controls",
        empty_message: "Open a video to use playback controls",
    },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShellLayout {
    pub playlists: Rect,
    pub items: Rect,
    pub preview: Rect,
    pub controls: Rect,
}

impl ShellLayout {
    pub fn regions(&self) -> [Rect; 4] {
        [self.playlists, self.items, self.preview, self.controls]
    }
}

const GAP: f32 = 10.0;
const CONTROLS_HEIGHT: f32 = 118.0;
const PLAYLISTS_FRACTION: f32 = 0.21;
const ITEMS_FRACTION: f32 = 0.31;

pub fn layout_shell(body: Rect) -> ShellLayout {
    let controls_top = (body.bottom() - CONTROLS_HEIGHT).max(body.top() + 80.0);
    let upper_bottom = (controls_top - GAP).max(body.top());
    let upper = Rect::from_min_max(body.min, Pos2::new(body.right(), upper_bottom));

    let inner_width = (upper.width() - GAP * 2.0).max(0.0);
    let playlists_w = inner_width * PLAYLISTS_FRACTION;
    let items_w = inner_width * ITEMS_FRACTION;

    let playlists = Rect::from_min_size(upper.min, Vec2::new(playlists_w, upper.height()));
    let items = Rect::from_min_size(
        Pos2::new(playlists.right() + GAP, upper.top()),
        Vec2::new(items_w, upper.height()),
    );
    let preview = Rect::from_min_max(Pos2::new(items.right() + GAP, upper.top()), upper.max);
    let controls = Rect::from_min_max(Pos2::new(body.left(), controls_top), body.max);

    ShellLayout {
        playlists,
        items,
        preview,
        controls,
    }
}

pub fn layout_shell_with_fractions(body: Rect, pl_frac: f32, items_frac: f32) -> ShellLayout {
    let controls_top = (body.bottom() - CONTROLS_HEIGHT).max(body.top() + 80.0);
    let upper_bottom = (controls_top - GAP).max(body.top());
    let upper = Rect::from_min_max(body.min, Pos2::new(body.right(), upper_bottom));

    let inner_width = (upper.width() - GAP * 2.0).max(0.0);
    let playlists_w = (inner_width * pl_frac).clamp(150.0, (inner_width * 0.36).max(150.0));
    let items_w = (inner_width * items_frac)
        .clamp(210.0, (inner_width - playlists_w - 220.0).max(210.0));

    let playlists = Rect::from_min_size(upper.min, Vec2::new(playlists_w, upper.height()));
    let items = Rect::from_min_size(
        Pos2::new(playlists.right() + GAP, upper.top()),
        Vec2::new(items_w, upper.height()),
    );
    let preview = Rect::from_min_max(Pos2::new(items.right() + GAP, upper.top()), upper.max);
    let controls = Rect::from_min_max(Pos2::new(body.left(), controls_top), body.max);

    ShellLayout {
        playlists,
        items,
        preview,
        controls,
    }
}

pub struct EditorModel {
    pub status: String,
    pub player_error: Option<String>,
    pub loaded_name: Option<String>,
    pub state: PlaybackState,
    pub position: f64,
    pub duration: f64,
    pub volume: f32,
    pub texture: Option<egui::TextureHandle>,
    pub outgoing_texture: Option<egui::TextureHandle>,
    pub transition_draw: Option<(Transition, f32)>,
    pub seek_drag: Option<f32>,
    pub playlists: Vec<crate::store::Playlist>,
    pub items: Vec<crate::store::PlaylistItem>,
    pub selected_playlist: Option<i64>,
    pub selected_item: Option<i64>,
    pub on_air: bool,
    pub on_air_item_id: Option<i64>,
    pub next_item_id: Option<i64>,
    pub looping: bool,
    pub rename_buffer: String,
    pub renaming: bool,
    pub preview_kind: crate::app::PreviewKind,
    pub selected_settings: Option<crate::store::PlaylistItem>,
    pub video_controls: bool,
    pub logo_texture: Option<egui::TextureHandle>,
    pub logo_name: Option<String>,
    pub logo_config: LogoConfig,
    pub ticker_config: TickerConfig,
    pub ticker_offset: f32,
    pub ticker_presets: Vec<TickerPreset>,
    pub preset_name_buffer: String,
    pub overlays_open: bool,
    pub show_logo: bool,
    pub show_ticker: bool,
    pub program_open: bool,
    pub program_fullscreen: bool,
    pub monitors: Vec<MonitorInfo>,
    pub selected_monitor: usize,
    pub standby: bool,
    pub stopped: bool,
    pub standby_texture: Option<egui::TextureHandle>,
    pub standby_image_name: Option<String>,
    /// Current PDF page and page count when a PDF is previewed.
    pub slide_page: Option<(usize, usize)>,
    pub hovering_files: bool,
}

impl EditorModel {
    /// Stop and Standby both blank the output.
    pub fn output_blank(&self) -> bool {
        self.standby || self.stopped
    }
}

/// Paints the Stop / Standby screen: the chosen image fitted on black, or plain black.
pub fn paint_blank(painter: &egui::Painter, rect: Rect, image: Option<&egui::TextureHandle>) {
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    if let Some(image) = image {
        let fitted = fit_rect(rect, image.resolution_vec2());
        painter.image(
            image.id(),
            fitted,
            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

pub fn draw_shell(ui: &mut Ui) {
    let mut model = EditorModel {
        status: String::new(),
        player_error: None,
        loaded_name: None,
        state: PlaybackState::Empty,
        position: 0.0,
        duration: 0.0,
        volume: 80.0,
        texture: None,
        outgoing_texture: None,
        transition_draw: None,
        seek_drag: None,
        playlists: Vec::new(),
        items: Vec::new(),
        selected_playlist: None,
        selected_item: None,
        on_air: false,
        on_air_item_id: None,
        next_item_id: None,
        looping: false,
        rename_buffer: String::new(),
        renaming: false,
        preview_kind: crate::app::PreviewKind::None,
        selected_settings: None,
        video_controls: false,
        logo_texture: None,
        logo_name: None,
        logo_config: LogoConfig::default(),
        ticker_config: TickerConfig::default(),
        ticker_offset: 0.0,
        ticker_presets: Vec::new(),
        preset_name_buffer: String::new(),
        overlays_open: false,
        show_logo: false,
        show_ticker: false,
        program_open: false,
        program_fullscreen: false,
        monitors: Vec::new(),
        selected_monitor: 0,
        standby: false,
        stopped: false,
        standby_texture: None,
        standby_image_name: None,
        slide_page: None,
        hovering_files: false,
    };
    let _ = draw_editor(ui, &mut model);
}

pub fn draw_editor(ui: &mut Ui, model: &mut EditorModel) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, theme::BACKGROUND);

    let header_h = 56.0;
    let header = Rect::from_min_size(full.min, Vec2::new(full.width(), header_h));
    ui.painter().rect_filled(header, 0.0, theme::HEADER);
    ui.painter().line_segment(
        [
            Pos2::new(header.left(), header.bottom()),
            Pos2::new(header.right(), header.bottom()),
        ],
        egui::Stroke::new(1.0_f32, theme::BORDER),
    );

    // Brand mark on left: the Aircue logo.
    let brand_icon = Rect::from_center_size(
        Pos2::new(header.left() + 28.0, header.center().y),
        Vec2::splat(34.0),
    );
    let logo_id = egui::Id::new("aircue-brand-logo");
    let brand_tex = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(logo_id));
    let brand_tex = brand_tex.unwrap_or_else(|| {
        let tex = match image::load_from_memory(include_bytes!("../../assets/aircue-icon-128.png")) {
            Ok(img) => {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                ui.ctx().load_texture("aircue-brand-logo", color, egui::TextureOptions::LINEAR)
            }
            Err(_) => ui.ctx().load_texture(
                "aircue-brand-logo",
                egui::ColorImage::new([1, 1], vec![Color32::TRANSPARENT]),
                egui::TextureOptions::LINEAR,
            ),
        };
        ui.ctx().data_mut(|d| d.insert_temp(logo_id, tex.clone()));
        tex
    });
    ui.painter().image(
        brand_tex.id(),
        brand_icon,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    ui.painter().text(
        Pos2::new(header.left() + 52.0, header.center().y),
        Align2::LEFT_CENTER,
        "Aircue",
        FontId::proportional(22.0),
        theme::ACCENT,
    );
    let (badge_text, badge_fill, badge_stroke, badge_fg) = if model.on_air && model.stopped {
        (
            "ON AIR · BLACKOUT",
            Color32::from_rgb(76, 44, 18),
            Color32::from_rgb(235, 148, 68),
            Color32::from_rgb(255, 204, 140),
        )
    } else if model.on_air && model.standby {
        (
            "ON AIR · STANDBY",
            Color32::from_rgb(76, 44, 18),
            Color32::from_rgb(235, 148, 68),
            Color32::from_rgb(255, 204, 140),
        )
    } else if model.on_air {
        (
            "ON AIR · LIVE",
            Color32::from_rgb(16, 76, 74),
            theme::ON_AIR,
            theme::ON_AIR,
        )
    } else {
        (
            "OFF AIR",
            Color32::from_rgb(24, 34, 54),
            theme::BORDER,
            theme::MUTED,
        )
    };
    let galley = ui
        .painter()
        .layout_no_wrap(badge_text.to_owned(), FontId::proportional(11.0), badge_fg);
    let live_pill = Rect::from_min_size(
        Pos2::new(header.left() + 130.0, header.center().y - 11.0),
        Vec2::new(galley.size().x + 18.0, 22.0),
    );
    ui.painter().rect_filled(live_pill, 999.0, badge_fill);
    ui.painter().rect_stroke(
        live_pill,
        999.0,
        Stroke::new(1.0_f32, badge_stroke),
        egui::StrokeKind::Inside,
    );
    ui.painter().galley(live_pill.center() - galley.size() * 0.5, galley, badge_fg);

    // Header right controls built with shadcn-egui Buttons + Phosphor icons
    let header_right_rect = Rect::from_min_max(
        Pos2::new(live_pill.right() + 12.0, header.top() + 8.0),
        Pos2::new(header.right() - 14.0, header.bottom() - 8.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(header_right_rect)
            .layout(Layout::right_to_left(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = theme::SPACE_SM;

            if ui
                .add(
                    ShadButton::new("Add media")
                        .icon(phosphor::PLUS)
                        .variant(ButtonVariant::Default)
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("Add local videos, images, or PDF files")
                .clicked()
            {
                actions.push(UiAction::Open);
            }

            if ui
                .add(
                    ShadButton::new("Overlays")
                        .icon(phosphor::STACK)
                        .variant(if model.overlays_open {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("Configure Logo and Ticker overlays")
                .clicked()
            {
                actions.push(UiAction::ToggleOverlays);
            }

            if ui
                .add(
                    ShadButton::new("Standby")
                        .icon(phosphor::POWER)
                        .variant(if model.standby {
                            ButtonVariant::Destructive
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("Standby: show a black screen or the standby image (B)")
                .clicked()
            {
                actions.push(UiAction::ToggleStandby);
            }

            if ui
                .add(
                    ShadButton::new("Program")
                        .icon(phosphor::MONITOR_PLAY)
                        .variant(if model.program_open {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("Open or close the audience Program output window")
                .clicked()
            {
                actions.push(UiAction::OpenProgram);
            }

            if ui
                .add(
                    ShadButton::new("Fullscreen")
                        .icon(if model.program_fullscreen {
                            phosphor::ARROWS_IN
                        } else {
                            phosphor::ARROWS_OUT
                        })
                        .variant(if model.program_fullscreen {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("Toggle fullscreen on the Program display (F11)")
                .clicked()
            {
                actions.push(UiAction::ToggleFullscreen);
            }

            if !model.monitors.is_empty() && ui.available_width() > 160.0 {
                let mon_w = ui.available_width().min(200.0);
                let current_label = model
                    .monitors
                    .get(model.selected_monitor)
                    .map(|m| m.label())
                    .unwrap_or_else(|| "Primary display".into());
                egui::ComboBox::from_id_salt("monitor-select")
                    .width(mon_w - 6.0)
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for (idx, mon) in model.monitors.iter().enumerate() {
                            if ui
                                .selectable_label(model.selected_monitor == idx, mon.label())
                                .clicked()
                            {
                                actions.push(UiAction::SelectMonitor(idx));
                            }
                        }
                        ui.separator();
                        if ui.button("Refresh displays").clicked() {
                            actions.push(UiAction::RefreshMonitors);
                        }
                    });
            }
        },
    );
    let body = Rect::from_min_max(
        Pos2::new(full.left() + 14.0, header.bottom() + 12.0),
        Pos2::new(full.right() - 14.0, full.bottom() - 14.0),
    );
    let split_id = ui.scope_id().with("aircue-column-splits");
    let (mut pl_frac, mut items_frac) = ui
        .ctx()
        .data(|d| d.get_temp::<(f32, f32)>(split_id))
        .unwrap_or((PLAYLISTS_FRACTION, ITEMS_FRACTION));
    let layout = layout_shell_with_fractions(body, pl_frac, items_frac);

    // Interactive column resize splitters
    let usable_w = (body.width() - GAP * 2.0).max(120.0);
    let split1 = Rect::from_min_max(
        Pos2::new(layout.playlists.right(), layout.playlists.top()),
        Pos2::new(layout.items.left(), layout.playlists.bottom()),
    );
    let s1_resp = ui.interact(split1, ui.scope_id().with("split_pl_items"), Sense::drag());
    if s1_resp.hovered() || s1_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        ui.painter().line_segment(
            [Pos2::new(split1.center().x, split1.top() + 12.0), Pos2::new(split1.center().x, split1.bottom() - 12.0)],
            Stroke::new(2.0, theme::ACCENT),
        );
    }
    if s1_resp.dragged() {
        pl_frac = (pl_frac + s1_resp.drag_delta().x / usable_w).clamp(0.14, 0.34);
    }

    let split2 = Rect::from_min_max(
        Pos2::new(layout.items.right(), layout.items.top()),
        Pos2::new(layout.preview.left(), layout.items.bottom()),
    );
    let s2_resp = ui.interact(split2, ui.scope_id().with("split_items_preview"), Sense::drag());
    if s2_resp.hovered() || s2_resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        ui.painter().line_segment(
            [Pos2::new(split2.center().x, split2.top() + 12.0), Pos2::new(split2.center().x, split2.bottom() - 12.0)],
            Stroke::new(2.0, theme::ACCENT),
        );
    }
    if s2_resp.dragged() {
        items_frac = (items_frac + s2_resp.drag_delta().x / usable_w).clamp(0.20, 0.48);
    }
    ui.ctx().data_mut(|d| d.insert_temp(split_id, (pl_frac, items_frac)));

    draw_panel(ui, layout.playlists, "Playlists");
    draw_playlists(ui, layout.playlists, model, &mut actions);

    draw_panel(ui, layout.items, "Playlist items");
    draw_items(ui, layout.items, model, &mut actions);

    draw_panel(
        ui,
        layout.preview,
        if model.on_air {
            "Preview"
        } else {
            "Preview (rehearsal)"
        },
    );
    let preview_inner = Rect::from_min_max(
        Pos2::new(layout.preview.left() + 12.0, layout.preview.top() + 44.0),
        Pos2::new(layout.preview.right() - 12.0, layout.preview.bottom() - 12.0),
    );
    ui.painter().rect_filled(preview_inner, 6.0, Color32::BLACK);
    if model.texture.is_some() || model.outgoing_texture.is_some() {
        paint_stage(
            ui.painter(),
            preview_inner,
            model.texture.as_ref(),
            model.outgoing_texture.as_ref(),
            model.transition_draw,
        );
    } else {
        let message = if model.preview_kind == crate::app::PreviewKind::Unavailable {
            if model.status.starts_with("Unsupported PPTX") {
                "Unsupported PowerPoint file — export it to PDF"
            } else if model.status.starts_with("Missing file") {
                "Missing file"
            } else {
                "Cannot preview this file"
            }
        } else {
            model.player_error.as_deref().unwrap_or("Nothing to preview")
        };
        ui.painter().text(
            preview_inner.center(),
            Align2::CENTER_CENTER,
            message,
            FontId::proportional(15.0),
            theme::MUTED,
        );
    }

    if model.output_blank() {
        paint_blank(ui.painter(), preview_inner, model.standby_texture.as_ref());
    } else {
        paint_overlays(
            ui.painter(),
            preview_inner,
            model.logo_texture.as_ref(),
            &model.logo_config,
            model.show_logo,
            &model.ticker_config,
            model.ticker_offset,
            model.show_ticker,
        );
    }

    if let Some((tr, progress)) = model.transition_draw {
        let badge = format!("{} {:.0}%", tr.label(), progress * 100.0);
        let pill = Rect::from_min_size(
            Pos2::new(preview_inner.left() + 10.0, preview_inner.top() + 10.0),
            Vec2::new(136.0, 24.0),
        );
        ui.painter()
            .rect_filled(pill, 4.0, Color32::from_rgba_unmultiplied(14, 34, 68, 220));
        ui.painter().text(
            pill.center(),
            Align2::CENTER_CENTER,
            badge,
            FontId::proportional(12.0),
            theme::ACCENT,
        );
    }

    if model.preview_kind == crate::app::PreviewKind::Slides {
        let prev = Rect::from_min_size(
            Pos2::new(layout.preview.right() - 214.0, layout.preview.top() + 6.0),
            Vec2::new(92.0, 24.0),
        );
        let next = Rect::from_min_size(
            Pos2::new(layout.preview.right() - 114.0, layout.preview.top() + 6.0),
            Vec2::new(92.0, 24.0),
        );
        if text_button(ui, prev, "Prev page", true, false) {
            actions.push(UiAction::PrevSlide);
        }
        if text_button(ui, next, "Next page", true, false) {
            actions.push(UiAction::NextSlide);
        }
        if let Some((page, count)) = model.slide_page {
            let pill = Rect::from_min_size(
                Pos2::new(prev.left() - 104.0, layout.preview.top() + 6.0),
                Vec2::new(96.0, 24.0),
            );
            ui.painter()
                .rect_filled(pill, 4.0, Color32::from_rgb(16, 26, 44));
            ui.painter().text(
                pill.center(),
                Align2::CENTER_CENTER,
                format!("Page {page} / {count}"),
                FontId::proportional(12.0),
                theme::TEXT,
            );
        }
    }

    draw_panel(ui, layout.controls, "Controls");
    draw_controls(ui, layout.controls, model, &mut actions);

    ui.allocate_rect(full, Sense::hover());
    actions
}

pub fn draw_overlays_window(
    ctx: &egui::Context,
    model: &mut EditorModel,
    actions: &mut Vec<UiAction>,
) {
    if !model.overlays_open {
        return;
    }
    let mut open = model.overlays_open;
    // Open centered over the editor so the whole dialog, including its left edge,
    // is always on screen. The operator can still drag it afterwards.
    let screen = ctx.content_rect();
    let win_w = 390.0;
    let start_pos = egui::pos2(
        (screen.right() - win_w - 20.0).max(screen.left() + 12.0),
        screen.top() + 66.0,
    );
    egui::Window::new("Overlays — Logo & Ticker")
        .open(&mut open)
        .default_width(win_w)
        .default_pos(start_pos)
        .constrain(true)
        .resizable(true)
        .collapsible(false)
        .frame(
            egui::Frame::window(&ctx.global_style())
                .fill(theme::PANEL)
                .stroke(Stroke::new(1.0, theme::BORDER))
                .corner_radius(egui::CornerRadius::same(theme::RADIUS_DEFAULT as u8))
                .inner_margin(egui::Margin::symmetric(16, 14)),
        )
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .max_height((screen.height() - 140.0).max(320.0))
                .show(ui, |ui| {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin {
                            left: 4,
                            right: 12,
                            top: 4,
                            bottom: 8,
                        })
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            ui.label(
                egui::RichText::new("Independent layers — source files are never modified.")
                    .small()
                    .color(theme::MUTED),
            );
            ui.add_space(6.0);

            // --- LOGO ---
            ui.heading(egui::RichText::new("Logo").color(theme::ACCENT).size(15.0));
            ui.horizontal(|ui| {
                if ui
                    .add(ShadButton::new("Choose image…").icon(phosphor::IMAGE).variant(ButtonVariant::Outline).size(ButtonSize::Sm))
                    .clicked()
                {
                    actions.push(UiAction::PickLogo);
                }
                if model.logo_texture.is_some()
                    && ui
                        .add(ShadButton::new("Clear logo").icon(phosphor::TRASH).variant(ButtonVariant::Ghost).size(ButtonSize::Sm))
                        .clicked()
                {
                    actions.push(UiAction::ClearLogo);
                }
                if let Some(name) = &model.logo_name {
                    ui.label(egui::RichText::new(name).color(theme::MUTED).small());
                } else {
                    ui.label(egui::RichText::new("No logo loaded").color(theme::MUTED).small());
                }
            });
            ui.horizontal(|ui| {
                ui.label("Position");
                egui::ComboBox::from_id_salt("logo-pos")
                    .selected_text(model.logo_config.position.label())
                    .show_ui(ui, |ui| {
                        for pos in LogoPosition::ALL {
                            ui.selectable_value(&mut model.logo_config.position, pos, pos.label());
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Size");
                ui.add(
                    egui::Slider::new(&mut model.logo_config.size_pct, 5.0..=35.0)
                        .suffix("%")
                        .fixed_decimals(0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Opacity");
                let mut pct = model.logo_config.opacity * 100.0;
                if ui
                    .add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%").fixed_decimals(0))
                    .changed()
                {
                    model.logo_config.opacity = (pct / 100.0).clamp(0.0, 1.0);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Margin");
                ui.add(
                    egui::Slider::new(&mut model.logo_config.margin, 0.0..=80.0)
                        .suffix(" px")
                        .fixed_decimals(0),
                );
            });

            ui.separator();

            // --- STOP / STANDBY SCREEN ---
            ui.heading(
                egui::RichText::new("Stop / Standby screen")
                    .color(theme::ACCENT)
                    .size(15.0),
            );
            ui.label(
                egui::RichText::new(
                    "Stop and Standby show a plain black screen. Choose a PNG or JPG to show instead.",
                )
                .small()
                .color(theme::MUTED),
            );
            ui.horizontal(|ui| {
                if ui
                    .add(ShadButton::new("Choose image…").icon(phosphor::IMAGE).variant(ButtonVariant::Outline).size(ButtonSize::Sm))
                    .clicked()
                {
                    actions.push(UiAction::PickStandbyImage);
                }
                if model.standby_image_name.is_some()
                    && ui
                        .add(ShadButton::new("Use plain black").icon(phosphor::X).variant(ButtonVariant::Ghost).size(ButtonSize::Sm))
                        .clicked()
                {
                    actions.push(UiAction::ClearStandbyImage);
                }
                match &model.standby_image_name {
                    Some(name) => {
                        ui.label(egui::RichText::new(name).color(theme::MUTED).small());
                    }
                    None => {
                        ui.label(
                            egui::RichText::new("Plain black")
                                .color(theme::MUTED)
                                .small(),
                        );
                    }
                }
            });

            ui.separator();

            // --- TICKER ---
            ui.heading(
                egui::RichText::new("Ticker / Crawler")
                    .color(theme::ACCENT)
                    .size(15.0),
            );
            ui.horizontal(|ui| {
                ui.label("Text");
                ui.add(
                    egui::TextEdit::singleline(&mut model.ticker_config.text)
                        .desired_width(280.0)
                        .hint_text("Enter scrolling announcement…"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Position");
                egui::ComboBox::from_id_salt("ticker-pos")
                    .selected_text(model.ticker_config.position.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut model.ticker_config.position,
                            TickerPosition::Bottom,
                            "Bottom",
                        );
                        ui.selectable_value(
                            &mut model.ticker_config.position,
                            TickerPosition::Top,
                            "Top",
                        );
                    });
                ui.label("Direction");
                egui::ComboBox::from_id_salt("ticker-dir")
                    .selected_text(model.ticker_config.direction.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut model.ticker_config.direction,
                            TickerDirection::Left,
                            "Right to left",
                        );
                        ui.selectable_value(
                            &mut model.ticker_config.direction,
                            TickerDirection::Right,
                            "Left to right",
                        );
                    });
            });
            ui.horizontal(|ui| {
                ui.label("Speed");
                ui.add(
                    egui::Slider::new(&mut model.ticker_config.speed, 20.0..=240.0)
                        .suffix(" px/s")
                        .fixed_decimals(0),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Font");
                egui::ComboBox::from_id_salt("ticker-font")
                    .selected_text(model.ticker_config.font.label())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut model.ticker_config.font,
                            TickerFont::Proportional,
                            "Sans-serif",
                        );
                        ui.selectable_value(
                            &mut model.ticker_config.font,
                            TickerFont::Monospace,
                            "Monospace",
                        );
                    });
                ui.label("Size");
                ui.add(
                    egui::DragValue::new(&mut model.ticker_config.font_size)
                        .range(14.0..=44.0)
                        .speed(0.5)
                        .suffix(" px"),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Background");
                for (name, rgb) in [
                    ("Navy", [8u8, 28, 64]),
                    ("Slate", [24, 34, 52]),
                    ("Black", [10, 12, 16]),
                    ("Crimson", [110, 20, 30]),
                    ("Teal", [12, 68, 72]),
                ] {
                    let selected = model.ticker_config.bg_rgb == rgb;
                    let btn = egui::Button::new(name)
                        .fill(Color32::from_rgb(rgb[0], rgb[1], rgb[2]))
                        .stroke(egui::Stroke::new(
                            if selected { 2.0_f32 } else { 1.0_f32 },
                            if selected { theme::ACCENT } else { theme::BORDER },
                        ));
                    if ui.add(btn).clicked() {
                        model.ticker_config.bg_rgb = rgb;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("BG opacity");
                let mut pct = model.ticker_config.bg_opacity * 100.0;
                if ui
                    .add(egui::Slider::new(&mut pct, 0.0..=100.0).suffix("%").fixed_decimals(0))
                    .changed()
                {
                    model.ticker_config.bg_opacity = (pct / 100.0).clamp(0.0, 1.0);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Text color");
                for (name, rgb) in [
                    ("Ice", [226u8, 238, 255]),
                    ("White", [255, 255, 255]),
                    ("Gold", [255, 224, 130]),
                ] {
                    let selected = model.ticker_config.fg_rgb == rgb;
                    if ui.selectable_label(selected, name).clicked() {
                        model.ticker_config.fg_rgb = rgb;
                    }
                }
            });

            ui.separator();

            // --- REUSABLE TICKER PRESETS ---
            ui.heading(
                egui::RichText::new("Reusable Ticker Presets")
                    .color(theme::ACCENT)
                    .size(14.0),
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut model.preset_name_buffer)
                        .desired_width(210.0)
                        .hint_text("Preset name…"),
                );
                let can_save = !model.preset_name_buffer.trim().is_empty();
                if ui
                    .add_enabled(can_save, egui::Button::new("Save preset"))
                    .clicked()
                {
                    actions.push(UiAction::SaveTickerPreset(
                        model.preset_name_buffer.trim().to_string(),
                    ));
                }
            });
            if model.ticker_presets.is_empty() {
                ui.label(
                    egui::RichText::new("No saved ticker presets yet.")
                        .small()
                        .color(theme::MUTED),
                );
            } else {
                for preset in &model.ticker_presets {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&preset.name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Delete").clicked() {
                                actions.push(UiAction::DeleteTickerPreset(preset.id));
                            }
                            if ui.small_button("Load").clicked() {
                                actions.push(UiAction::LoadTickerPreset(preset.id));
                            }
                        });
                    });
                }
            }
                        });
                });
        });
    model.overlays_open = open;
}

pub fn paint_overlays(
    painter: &egui::Painter,
    rect: Rect,
    logo: Option<&egui::TextureHandle>,
    logo_cfg: &LogoConfig,
    show_logo: bool,
    ticker_cfg: &TickerConfig,
    ticker_offset: f32,
    show_ticker: bool,
) {
    if show_logo {
        if let Some(logo) = logo {
            let size = logo.resolution_vec2();
            let (x, y, w, h) = logo_cfg.placement(rect.width(), rect.height(), size.x, size.y);
            let logo_rect = Rect::from_min_size(
                Pos2::new(rect.left() + x, rect.top() + y),
                Vec2::new(w, h),
            );
            let alpha = (logo_cfg.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
            if alpha > 0 {
                painter.image(
                    logo.id(),
                    logo_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_white_alpha(alpha),
                );
            }
        }
    }

    if show_ticker && !ticker_cfg.text.is_empty() {
        let scale = (rect.height() / 540.0).clamp(0.7, 2.2);
        let font_size = (ticker_cfg.font_size * scale).clamp(12.0, 72.0);
        let band_h = (font_size * 1.9).clamp(28.0, 96.0);
        let band = match ticker_cfg.position {
            TickerPosition::Bottom => Rect::from_min_max(
                Pos2::new(rect.left(), rect.bottom() - band_h),
                rect.max,
            ),
            TickerPosition::Top => Rect::from_min_max(
                rect.min,
                Pos2::new(rect.right(), rect.top() + band_h),
            ),
        };
        let bg_alpha = (ticker_cfg.bg_opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let bg = Color32::from_rgba_unmultiplied(
            ticker_cfg.bg_rgb[0],
            ticker_cfg.bg_rgb[1],
            ticker_cfg.bg_rgb[2],
            bg_alpha,
        );
        let fg = Color32::from_rgb(
            ticker_cfg.fg_rgb[0],
            ticker_cfg.fg_rgb[1],
            ticker_cfg.fg_rgb[2],
        );
        let font = match ticker_cfg.font {
            TickerFont::Proportional => FontId::proportional(font_size),
            TickerFont::Monospace => FontId::monospace(font_size),
        };
        let galley = painter.layout_no_wrap(ticker_cfg.text.clone(), font, fg);
        let text_w = galley.size().x;
        let text_x = ticker_cfg.scroll_x(band.left(), band.width(), text_w, ticker_offset);
        let clipped = painter.with_clip_rect(band);
        clipped.rect_filled(band, 0.0, bg);
        clipped.galley(
            Pos2::new(text_x, band.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
}

fn draw_controls(ui: &mut Ui, rect: Rect, model: &mut EditorModel, actions: &mut Vec<UiAction>) {
    let loaded = model.video_controls;
    let cy = rect.top() + 62.0;

    let transport_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 14.0, cy - 18.0),
        Vec2::new(386.0, 36.0),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(transport_rect)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let playing = model.state == PlaybackState::Playing;
            if ui
                .add_enabled(
                    loaded,
                    ShadButton::new(if playing { "Pause" } else { "Play" })
                        .icon(if playing { phosphor::PAUSE } else { phosphor::PLAY })
                        .variant(ButtonVariant::Default)
                        .size(ButtonSize::Icon),
                )
                .on_hover_text(if playing { "Pause (Space)" } else { "Play (Space)" })
                .clicked()
            {
                actions.push(UiAction::TogglePause);
            }

            if ui
                .add(
                    ShadButton::new("Stop")
                        .icon(phosphor::STOP)
                        .variant(if model.stopped {
                            ButtonVariant::Destructive
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ButtonSize::IconSm),
                )
                .on_hover_text("Stop: blank the output to black or the standby image")
                .clicked()
            {
                actions.push(UiAction::Stop);
            }

            if ui
                .add(
                    ShadButton::new("Previous")
                        .icon(phosphor::SKIP_BACK)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::IconSm),
                )
                .on_hover_text("Previous page or item (Left)")
                .clicked()
            {
                actions.push(UiAction::PrevCue);
            }

            if ui
                .add(
                    ShadButton::new("Next")
                        .icon(phosphor::SKIP_FORWARD)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::IconSm),
                )
                .on_hover_text("Next page or item (Right)")
                .clicked()
            {
                actions.push(UiAction::NextCue);
            }

            ui.add_space(4.0);
            if ui
                .add(
                    ShadButton::new(if model.on_air { "End on air" } else { "Go on air" })
                        .icon(phosphor::BROADCAST)
                        .variant(if model.on_air {
                            ButtonVariant::Destructive
                        } else {
                            ButtonVariant::Default
                        })
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("On air: the rundown is live on the Program output and advances by itself (F5). Press again to end.")
                .clicked()
            {
                actions.push(UiAction::GoOnAir);
            }

            if ui
                .add(
                    ShadButton::new("Loop")
                        .icon(phosphor::REPEAT)
                        .variant(if model.looping {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Outline
                        })
                        .size(ButtonSize::Sm),
                )
                .on_hover_text("Loop playlist continuously (L)")
                .clicked()
            {
                actions.push(UiAction::ToggleLoop);
            }
        },
    );

    let time = format!("{} / {}", clock(model.position), clock(model.duration));
    let time_left = rect.left() + 408.0;
    ui.painter().text(
        Pos2::new(time_left, cy),
        Align2::LEFT_CENTER,
        &time,
        FontId::monospace(13.0),
        theme::TEXT,
    );

    let volume_block = 210.0;
    let seek_left = time_left + 116.0;
    let seek_right = rect.right() - volume_block;
    let seek_rect = Rect::from_min_max(
        Pos2::new(seek_left, cy - 12.0),
        Pos2::new(seek_right.max(seek_left + 60.0), cy + 12.0),
    );
    let duration = model.duration.max(0.1) as f32;
    let mut seek = model
        .seek_drag
        .unwrap_or(model.position as f32)
        .clamp(0.0, duration);
    let seek_changed = bar_slider(ui, seek_rect, &mut seek, 0.0, duration, loaded);
    if seek_changed.dragging {
        model.seek_drag = Some(seek);
    }
    if seek_changed.committed && loaded {
        model.seek_drag = None;
        actions.push(UiAction::Seek(seek as f64));
    }

    let vol_icon_rect = Rect::from_center_size(
        Pos2::new(seek_rect.right() + 24.0, cy),
        Vec2::splat(20.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(vol_icon_rect), |ui| {
        theme::icon(
            ui,
            if model.volume <= 0.5 {
                phosphor::SPEAKER_SLASH
            } else {
                phosphor::SPEAKER_HIGH
            },
            16.0,
            theme::ACCENT,
        );
    });
    let vol_rect = Rect::from_min_max(
        Pos2::new(vol_icon_rect.right() + 8.0, cy - 12.0),
        Pos2::new(rect.right() - 48.0, cy + 12.0),
    );
    let mut volume = model.volume;
    let vol_changed = bar_slider(ui, vol_rect, &mut volume, 0.0, 100.0, true);
    if vol_changed.changed {
        model.volume = volume;
        actions.push(UiAction::Volume(volume));
    }
    ui.painter().text(
        Pos2::new(rect.right() - 14.0, cy),
        Align2::RIGHT_CENTER,
        format!("{:.0}", model.volume),
        FontId::monospace(13.0),
        theme::TEXT,
    );

    let has_standby_image = model.standby_texture.is_some() || model.standby_image_name.is_some();
    let status_text = if model.standby || model.stopped {
        let what = if model.standby { "STANDBY" } else { "STOPPED" };
        if has_standby_image {
            format!("{what} — output shows the standby image")
        } else {
            format!("{what} — output is a black screen")
        }
    } else if model.on_air {
        format!("ON AIR  ·  {}", model.status)
    } else {
        format!("Not on air (preview only)  ·  {}", model.status)
    };
    ui.painter().text(
        Pos2::new(rect.left() + 14.0, rect.bottom() - 16.0),
        Align2::LEFT_CENTER,
        &status_text,
        FontId::proportional(theme::FONT_CAPTION),
        theme::MUTED,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 14.0, rect.bottom() - 16.0),
        Align2::RIGHT_CENTER,
        "Left/Right: Page/Cue · F5 On air · B Standby · L Loop · F11 Fullscreen",
        FontId::proportional(theme::FONT_CAPTION),
        Color32::from_rgb(180, 198, 224),
    );
}
fn place_icon_button(
    ui: &mut Ui,
    rect: Rect,
    icon: Icon,
    tooltip: &str,
    enabled: bool,
    active: bool,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(tooltip), sense);
    let fill = if !enabled {
        Color32::from_rgb(28, 34, 48)
    } else if active {
        theme::SELECTED
    } else if response.is_pointer_button_down_on() {
        Color32::from_rgb(28, 78, 140)
    } else if response.hovered() {
        Color32::from_rgb(32, 68, 118)
    } else {
        Color32::from_rgb(30, 44, 72)
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    if active {
        ui.painter().rect_stroke(
            rect,
            8.0,
            egui::Stroke::new(1.0_f32, theme::ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    let color = if !enabled {
        Color32::from_rgb(100, 108, 124)
    } else if active {
        theme::ACCENT
    } else {
        Color32::from_rgb(186, 220, 255)
    };
    icons::paint_icon(ui.painter(), rect.shrink(6.0), icon, color);
    response.on_hover_text(tooltip).clicked()
}

fn icon_label_button(
    ui: &mut Ui,
    rect: Rect,
    icon: Icon,
    label: &str,
    tooltip: &str,
    enabled: bool,
    active: bool,
    accent: Color32,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(label).with(rect.left() as i32), sense);
    let fill = if !enabled {
        Color32::from_rgb(28, 34, 48)
    } else if active {
        theme::ACCENT_SOFT
    } else if response.hovered() {
        Color32::from_rgb(32, 62, 104)
    } else {
        Color32::from_rgb(26, 40, 68)
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0_f32, if active { accent } else { theme::BORDER }),
        egui::StrokeKind::Inside,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 18.0, rect.center().y),
        Vec2::splat(18.0),
    );
    icons::paint_icon(
        ui.painter(),
        icon_rect,
        icon,
        if active { accent } else { Color32::from_rgb(176, 210, 252) },
    );
    ui.painter().text(
        Pos2::new(rect.left() + 33.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        if enabled { theme::TEXT } else { theme::MUTED },
    );
    enabled && response.on_hover_text(tooltip).clicked()
}

struct BarChange {
    changed: bool,
    dragging: bool,
    committed: bool,
}

fn bar_slider(
    ui: &mut Ui,
    rect: Rect,
    value: &mut f32,
    min: f32,
    max: f32,
    enabled: bool,
) -> BarChange {
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let response = ui.interact(
        rect,
        ui.scope_id().with(("bar", rect.left() as i32, rect.top() as i32)),
        sense,
    );
    let mut changed = false;
    if enabled && (response.dragged() || response.clicked()) {
        if let Some(pos) = response.interact_pointer_pos() {
            let t = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
            let next = min + t * (max - min);
            if (next - *value).abs() > f32::EPSILON {
                *value = next;
                changed = true;
            }
        }
    }
    let track = Rect::from_center_size(rect.center(), Vec2::new(rect.width(), 8.0));
    ui.painter()
        .rect_filled(track, 4.0, Color32::from_rgb(44, 58, 86));
    let t = if max > min {
        ((*value - min) / (max - min)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill_w = track.width() * t;
    if fill_w > 0.5 {
        let fill = Rect::from_min_size(track.min, Vec2::new(fill_w, track.height()));
        ui.painter().rect_filled(fill, 4.0, theme::ACCENT);
    }
    let handle = Pos2::new(track.left() + fill_w, track.center().y);
    ui.painter()
        .circle_filled(handle, 8.0, Color32::from_rgb(186, 220, 255));
    ui.painter().circle_stroke(
        handle,
        8.0,
        egui::Stroke::new(1.5_f32, Color32::from_rgb(30, 80, 140)),
    );
    BarChange {
        changed,
        dragging: response.dragged(),
        committed: response.drag_stopped() || response.clicked(),
    }
}

fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn fit_rect(bounds: Rect, size: Vec2) -> Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return bounds;
    }
    let scale = (bounds.width() / size.x).min(bounds.height() / size.y);
    let fitted = size * scale;
    Rect::from_center_size(bounds.center(), fitted)
}

fn draw_panel(ui: &mut Ui, rect: Rect, title: &str) {
    ui.painter().rect_filled(rect, 8.0, theme::PANEL);
    ui.painter().rect_stroke(
        rect,
        8.0,
        egui::Stroke::new(1.0_f32, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.top() + 18.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(16.0),
        theme::TEXT,
    );
    ui.painter().line_segment(
        [
            Pos2::new(rect.left() + 16.0, rect.top() + 34.0),
            Pos2::new(rect.right() - 16.0, rect.top() + 34.0),
        ],
        egui::Stroke::new(1.0_f32, theme::BORDER),
    );
}

fn text_button(ui: &mut Ui, rect: Rect, label: &str, enabled: bool, active: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, ui.scope_id().with(label).with(rect.left() as i32), sense);
    let fill = if !enabled {
        Color32::from_rgb(26, 32, 46)
    } else if active {
        theme::ACCENT_SOFT
    } else if response.hovered() {
        Color32::from_rgb(32, 68, 118)
    } else {
        Color32::from_rgb(30, 44, 72)
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(
            1.0_f32,
            if active {
                theme::ACCENT
            } else if enabled {
                theme::BORDER
            } else {
                Color32::from_rgb(36, 44, 60)
            },
        ),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.0),
        if enabled {
            theme::TEXT
        } else {
            Color32::from_rgb(104, 114, 132)
        },
    );
    enabled && response.clicked()
}

fn draw_playlists(ui: &mut Ui, rect: Rect, model: &mut EditorModel, actions: &mut Vec<UiAction>) {
    let pad = 10.0;
    let content = Rect::from_min_max(
        Pos2::new(rect.left() + pad, rect.top() + 40.0),
        Pos2::new(rect.right() - pad, rect.bottom() - 10.0),
    );
    let has = model.selected_playlist.is_some();

    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.horizontal(|ui| {
                let half = ((ui.available_width() - 6.0) * 0.5).max(60.0);
                ui.allocate_ui_with_layout(Vec2::new(half, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    if ui
                        .add(
                            ShadButton::new("New")
                                .icon(phosphor::PLUS)
                                .variant(ButtonVariant::Outline)
                                .size(ButtonSize::Xs)
                                .expanded(true),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::NewPlaylist);
                    }
                });
                ui.allocate_ui_with_layout(Vec2::new(half, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            has,
                            ShadButton::new("Rename")
                                .icon(phosphor::PENCIL_SIMPLE)
                                .variant(if model.renaming {
                                    ButtonVariant::Secondary
                                } else {
                                    ButtonVariant::Outline
                                })
                                .size(ButtonSize::Xs)
                                .expanded(true),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::StartRename);
                    }
                });
            });
            ui.horizontal(|ui| {
                let half = ((ui.available_width() - 6.0) * 0.5).max(60.0);
                ui.allocate_ui_with_layout(Vec2::new(half, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            has,
                            ShadButton::new("Duplicate")
                                .icon(phosphor::COPY)
                                .variant(ButtonVariant::Outline)
                                .size(ButtonSize::Xs)
                                .expanded(true),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::DuplicatePlaylist);
                    }
                });
                ui.allocate_ui_with_layout(Vec2::new(half, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            has,
                            ShadButton::new("Delete")
                                .icon(phosphor::TRASH)
                                .variant(ButtonVariant::Destructive)
                                .size(ButtonSize::Xs)
                                .expanded(true),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::DeletePlaylist);
                    }
                });
            });

            if model.renaming {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let resp = ui.add(
                        ShadInput::new(&mut model.rename_buffer)
                            .hint("Playlist name")
                            .max_width((ui.available_width() - 68.0).max(80.0))
                            .id_salt("aircue-rename-playlist"),
                    );
                    if (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        || ui
                            .add(
                                ShadButton::new("Save")
                                    .icon(phosphor::CHECK)
                                    .variant(ButtonVariant::Default)
                                    .size(ButtonSize::Xs),
                            )
                            .clicked()
                    {
                        actions.push(UiAction::CommitRename);
                    }
                });
            }

            ui.add_space(4.0);
            ui.add(Separator::new());
            ui.add_space(4.0);

            if model.playlists.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No playlist yet")
                            .size(theme::FONT_BODY)
                            .color(theme::MUTED),
                    );
                });
                return;
            }

            ScrollArea::vertical()
                .id_salt("aircue_playlists_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for playlist in &model.playlists {
                        let selected = model.selected_playlist == Some(playlist.id);
                        let (row, response) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 34.0),
                            Sense::click(),
                        );
                        let fill = if selected {
                            theme::SELECTED
                        } else if response.hovered() {
                            Color32::from_rgb(28, 44, 74)
                        } else {
                            Color32::from_rgb(21, 32, 54)
                        };
                        ui.painter().rect_filled(row, theme::RADIUS_DEFAULT, fill);
                        if selected || response.has_focus() {
                            ui.painter().rect_stroke(
                                row,
                                theme::RADIUS_DEFAULT,
                                Stroke::new(1.0, theme::ACCENT),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let inner = row.shrink2(Vec2::new(10.0, 0.0));
                        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                            ui.horizontal_centered(|ui| {
                                theme::icon(
                                    ui,
                                    phosphor::PLAYLIST,
                                    15.0,
                                    if selected { theme::ACCENT } else { theme::MUTED },
                                );
                                ui.add_space(6.0);
                                let mut rt = RichText::new(&playlist.name)
                                    .size(theme::FONT_BODY)
                                    .color(theme::TEXT);
                                if selected {
                                    rt = rt.strong();
                                }
                                ui.label(rt);
                            });
                        });
                        if response.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if response.clicked() {
                            actions.push(UiAction::SelectPlaylist(playlist.id));
                        }
                    }
                });
        });
    });
}
fn draw_items(ui: &mut Ui, rect: Rect, model: &mut EditorModel, actions: &mut Vec<UiAction>) {
    let pad = 10.0;
    let has_playlist = model.selected_playlist.is_some();
    let has_item = model.selected_item.is_some();
    let settings_h = if model.selected_settings.is_some() {
        146.0
    } else {
        0.0
    };

    let content = Rect::from_min_max(
        Pos2::new(rect.left() + pad, rect.top() + 40.0),
        Pos2::new(rect.right() - pad, rect.bottom() - 8.0 - settings_h),
    );

    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let half = ((ui.available_width() - 6.0) * 0.5).max(60.0);
                ui.allocate_ui_with_layout(Vec2::new(half, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            has_playlist,
                            ShadButton::new("Add")
                                .icon(phosphor::PLUS)
                                .variant(ButtonVariant::Outline)
                                .size(ButtonSize::Xs)
                                .expanded(true),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::AddMedia);
                    }
                });
                ui.allocate_ui_with_layout(Vec2::new(half, 28.0), Layout::left_to_right(Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            has_item,
                            ShadButton::new("Remove")
                                .icon(phosphor::TRASH)
                                .variant(ButtonVariant::Outline)
                                .size(ButtonSize::Xs)
                                .expanded(true),
                        )
                        .clicked()
                    {
                        actions.push(UiAction::RemoveItem);
                    }
                });
            });

            ui.add_space(6.0);
            ui.add(Separator::new());
            ui.add_space(6.0);

            if !has_playlist {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("Select a playlist")
                            .size(theme::FONT_BODY)
                            .color(theme::MUTED),
                    );
                });
                return;
            }

            let supported_indices: Vec<usize> = model
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.kind != MediaKind::Pptx && item.kind != MediaKind::Other)
                .map(|(i, _)| i)
                .collect();
            let hidden_pptx_count = model.items.len().saturating_sub(supported_indices.len());

            if supported_indices.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No items yet")
                            .size(theme::FONT_BODY)
                            .color(theme::MUTED),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Drop files here or use Add")
                            .size(theme::FONT_CAPTION)
                            .color(theme::MUTED),
                    );
                });
            } else {
                ScrollArea::vertical()
                    .id_salt("aircue_items_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for (display_num, &index) in supported_indices.iter().enumerate() {
                            let item = &model.items[index];
                            let (row, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 42.0),
                                Sense::click_and_drag(),
                            );
                            if response.drag_started() {
                                response.dnd_set_drag_payload(index);
                            }
                            if let Some(from) = response.dnd_release_payload::<usize>() {
                                actions.push(UiAction::Reorder {
                                    from: *from,
                                    to: index,
                                });
                            }
                            let selected = model.selected_item == Some(item.id);
                            let is_live = model.on_air && model.on_air_item_id == Some(item.id);
                            let is_next = model.on_air && model.next_item_id == Some(item.id) && !is_live;
                            let hovered_drop = response.dnd_hover_payload::<usize>().is_some();

                            let fill = if is_live {
                                Color32::from_rgb(16, 68, 86)
                            } else if selected {
                                theme::SELECTED
                            } else if hovered_drop || response.hovered() {
                                Color32::from_rgb(28, 44, 74)
                            } else {
                                Color32::from_rgb(21, 32, 54)
                            };
                            ui.painter().rect_filled(row, theme::RADIUS_DEFAULT, fill);
                            if is_live {
                                ui.painter().rect_stroke(
                                    row,
                                    theme::RADIUS_DEFAULT,
                                    Stroke::new(1.2_f32, theme::ON_AIR),
                                    egui::StrokeKind::Inside,
                                );
                            } else if hovered_drop {
                                ui.painter().rect_stroke(
                                    row,
                                    theme::RADIUS_DEFAULT,
                                    Stroke::new(2.0_f32, theme::ACCENT),
                                    egui::StrokeKind::Inside,
                                );
                            } else if selected || response.has_focus() {
                                ui.painter().rect_stroke(
                                    row,
                                    theme::RADIUS_DEFAULT,
                                    Stroke::new(1.0_f32, theme::ACCENT),
                                    egui::StrokeKind::Inside,
                                );
                            }

                            if response.hovered() && !response.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            if response.dragged() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            }

                            let kind_icon = match item.kind {
                                MediaKind::Video => phosphor::FILM_STRIP,
                                MediaKind::Pdf => phosphor::FILE_PDF,
                                MediaKind::Image => phosphor::IMAGE,
                                MediaKind::Pptx | MediaKind::Other => phosphor::WARNING,
                            };

                            let inner = row.shrink2(Vec2::new(8.0, 2.0));
                            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                                ui.horizontal_centered(|ui| {
                                    theme::icon(
                                        ui,
                                        phosphor::DOTS_SIX_VERTICAL,
                                        14.0,
                                        if response.dragged() { theme::ACCENT } else { theme::MUTED },
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(format!("{}", display_num + 1))
                                            .size(theme::FONT_CAPTION)
                                            .color(if is_live { theme::ON_AIR } else { theme::MUTED }),
                                    );
                                    ui.add_space(4.0);
                                    theme::icon(ui, kind_icon, 15.0, theme::ACCENT);
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        let name_chars = ((inner.width() - 120.0) / 7.2).max(10.0) as usize;
                                        let label = if item.title.chars().count() > name_chars {
                                            let mut t: String = item.title.chars().take(name_chars.saturating_sub(1)).collect();
                                            t.push('…');
                                            t
                                        } else {
                                            item.title.clone()
                                        };
                                        ui.label(
                                            RichText::new(label)
                                                .size(13.0)
                                                .strong()
                                                .color(theme::TEXT),
                                        );
                                        let sub = format!(
                                            "{} · {} · {:.0}s",
                                            item.kind.as_str(),
                                            item.advance,
                                            item.duration_secs
                                        );
                                        ui.label(
                                            RichText::new(sub)
                                                .size(11.0)
                                                .color(theme::MUTED),
                                        );
                                    });
                                    if is_live || is_next {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            let (lbl, col) = if is_live {
                                                ("LIVE", theme::ON_AIR)
                                            } else {
                                                ("NEXT", theme::NEXT)
                                            };
                                            ui.label(RichText::new(lbl).size(10.5).strong().color(col));
                                        });
                                    }
                                });
                            });

                            if response.clicked() {
                                actions.push(UiAction::SelectItem(item.id));
                            }
                        }

                        if hidden_pptx_count > 0 {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "{hidden_pptx_count} unsupported PPTX file(s) hidden — export to PDF"
                                ))
                                .size(11.0)
                                .color(theme::MUTED),
                            );
                        }
                    });
            }
        });
    });

    if model.hovering_files {
        let drop_zone = Rect::from_min_max(
            Pos2::new(rect.left() + 8.0, rect.top() + 78.0),
            Pos2::new(rect.right() - 8.0, (rect.bottom() - 8.0 - settings_h).max(rect.top() + 138.0)),
        );
        ui.painter().rect_filled(
            drop_zone,
            theme::RADIUS_DEFAULT,
            Color32::from_rgba_unmultiplied(24, 72, 132, 180),
        );
        ui.painter().rect_stroke(
            drop_zone,
            theme::RADIUS_DEFAULT,
            Stroke::new(2.0_f32, theme::ACCENT),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            drop_zone.center(),
            Align2::CENTER_CENTER,
            "Drop media files to add to playlist",
            FontId::proportional(theme::FONT_BODY),
            theme::TEXT,
        );
    }

    if let Some(item) = model.selected_settings.clone() {
        let settings_rect = Rect::from_min_max(
            Pos2::new(rect.left() + pad, rect.bottom() - settings_h),
            Pos2::new(rect.right() - pad, rect.bottom() - 8.0),
        );
        draw_item_settings(ui, settings_rect, &item, actions);
    }
}
fn draw_item_settings(
    ui: &mut Ui,
    panel: Rect,
    item: &crate::store::PlaylistItem,
    actions: &mut Vec<UiAction>,
) {
    let area = panel;
    ui.painter()
        .rect_filled(area, theme::RADIUS_DEFAULT, Color32::from_rgb(16, 26, 44));
    ui.painter().rect_stroke(
        area,
        theme::RADIUS_DEFAULT,
        egui::Stroke::new(1.0_f32, theme::BORDER),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        Pos2::new(area.left() + 12.0, area.top() + 14.0),
        Align2::LEFT_CENTER,
        "Item settings",
        FontId::proportional(theme::FONT_CAPTION),
        theme::ACCENT,
    );

    let id = egui::Id::new(("item-settings", item.id));
    let mut advance = ui.data_mut(|d| {
        d.get_temp::<String>(id.with("advance"))
            .unwrap_or_else(|| item.advance.clone())
    });
    let mut duration = ui.data_mut(|d| {
        d.get_temp::<f64>(id.with("duration"))
            .unwrap_or(item.duration_secs)
    });
    let mut transition = ui.data_mut(|d| {
        d.get_temp::<String>(id.with("transition"))
            .unwrap_or_else(|| item.transition.clone())
    });
    let mut transition_secs = ui.data_mut(|d| {
        d.get_temp::<f64>(id.with("transition_secs"))
            .unwrap_or(item.transition_secs)
    });
    let mut show_logo = ui.data_mut(|d| {
        d.get_temp::<bool>(id.with("logo"))
            .unwrap_or(item.show_logo)
    });
    let mut show_ticker = ui.data_mut(|d| {
        d.get_temp::<bool>(id.with("ticker"))
            .unwrap_or(item.show_ticker)
    });

    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_min_max(
                Pos2::new(area.left() + 6.0, area.top() + 22.0),
                Pos2::new(area.right() - 6.0, area.bottom() - 4.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    inner.horizontal(|ui| {
        ui.label("On air advance")
            .on_hover_text("Used while the rundown is on air. Manual waits for Next instead of advancing by itself.");
        egui::ComboBox::from_id_salt(id.with("adv"))
            .selected_text(if advance == "manual" {
                "Wait for Next"
            } else {
                "Automatic"
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut advance, "auto".to_string(), "Automatic")
                    .on_hover_text("Advances by itself while on air");
                ui.selectable_value(&mut advance, "manual".to_string(), "Wait for Next")
                    .on_hover_text("Manual: stays until you press Next");
            });
        ui.label("Sec");
        ui.add(
            egui::DragValue::new(&mut duration)
                .range(0.5..=3600.0)
                .speed(0.5),
        );
    });
    inner.horizontal(|ui| {
        ui.label("Transition");
        let label = match transition.as_str() {
            "fade" => "Fade to black",
            "crossfade" => "Crossfade",
            _ => "Cut",
        };
        egui::ComboBox::from_id_salt(id.with("tr"))
            .selected_text(label)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut transition, "cut".to_string(), "Cut");
                ui.selectable_value(&mut transition, "fade".to_string(), "Fade to black");
                ui.selectable_value(&mut transition, "crossfade".to_string(), "Crossfade");
            });
        ui.add(
            egui::DragValue::new(&mut transition_secs)
                .range(0.0..=10.0)
                .speed(0.1)
                .suffix(" s"),
        );
    });
    inner.add_space(4.0);
    inner.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add(Switch::new(&mut show_logo));
        ui.label(RichText::new("Logo").size(theme::FONT_CAPTION).color(theme::TEXT));
        ui.add_space(4.0);
        ui.add(Switch::new(&mut show_ticker));
        ui.label(RichText::new("Ticker").size(theme::FONT_CAPTION).color(theme::TEXT));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add(
                    ShadButton::new("Save")
                        .icon(phosphor::CHECK)
                        .variant(ButtonVariant::Default)
                        .size(ButtonSize::Xs),
                )
                .clicked()
            {
            actions.push(UiAction::SaveSettings {
                item_id: item.id,
                advance: advance.clone(),
                duration_secs: duration,
                transition: transition.clone(),
                transition_secs,
                show_logo,
                show_ticker,
            });
            }
        });
    });

    ui.data_mut(|d| {
        d.insert_temp(id.with("advance"), advance);
        d.insert_temp(id.with("duration"), duration);
        d.insert_temp(id.with("transition"), transition);
        d.insert_temp(id.with("transition_secs"), transition_secs);
        d.insert_temp(id.with("logo"), show_logo);
        d.insert_temp(id.with("ticker"), show_ticker);
    });
}

pub fn paint_stage(
    painter: &egui::Painter,
    rect: Rect,
    active: Option<&egui::TextureHandle>,
    outgoing: Option<&egui::TextureHandle>,
    transition: Option<(Transition, f32)>,
) {
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    match transition {
        Some((Transition::Crossfade, p)) if outgoing.is_some() => {
            let p = p.clamp(0.0, 1.0);
            if let Some(out) = outgoing {
                let fitted = fit_rect(rect, out.resolution_vec2());
                painter.image(out.id(), fitted, uv, Color32::WHITE);
            }
            if let Some(inc) = active {
                let alpha = (p * 255.0).round() as u8;
                if alpha > 0 {
                    let fitted = fit_rect(rect, inc.resolution_vec2());
                    painter.image(inc.id(), fitted, uv, Color32::from_white_alpha(alpha));
                }
            }
        }
        Some((Transition::FadeBlack, p)) if outgoing.is_some() => {
            let p = p.clamp(0.0, 1.0);
            if p < 0.5 {
                if let Some(out) = outgoing {
                    let fitted = fit_rect(rect, out.resolution_vec2());
                    painter.image(out.id(), fitted, uv, Color32::WHITE);
                }
                let black_alpha = (p * 2.0 * 255.0).round() as u8;
                painter.rect_filled(rect, 0.0, Color32::from_black_alpha(black_alpha));
            } else {
                if let Some(inc) = active {
                    let fitted = fit_rect(rect, inc.resolution_vec2());
                    painter.image(inc.id(), fitted, uv, Color32::WHITE);
                }
                let black_alpha = ((1.0 - p) * 2.0 * 255.0).round() as u8;
                painter.rect_filled(rect, 0.0, Color32::from_black_alpha(black_alpha));
            }
        }
        Some((Transition::Cut, p)) if p < 1.0 && outgoing.is_some() => {
            if let Some(out) = outgoing {
                let fitted = fit_rect(rect, out.resolution_vec2());
                painter.image(out.id(), fitted, uv, Color32::WHITE);
            }
        }
        _ => {
            if let Some(inc) = active.or(outgoing) {
                let fitted = fit_rect(rect, inc.resolution_vec2());
                painter.image(inc.id(), fitted, uv, Color32::WHITE);
            }
        }
    }
}

/// Renders a modal confirmation dialog before deleting a playlist.
/// Returns Some(true) if confirmed, Some(false) if canceled/dismissed, None while still open.
pub fn draw_delete_playlist_dialog(ctx: &egui::Context, playlist_name: &str) -> Option<bool> {
    let mut open = true;
    let mut result: Option<bool> = None;
    let desc = format!(
        "Delete \"{playlist_name}\"? Your local media files will be left in place."
    );
    Dialog::new("aircue-confirm-delete-playlist", "Delete playlist?")
        .description(&desc)
        .width(380.0)
        .show(ctx, &mut open, |ui| {
            shadcn_dialog::footer(ui, |ui| {
                if ui
                    .add(
                        ShadButton::new("Cancel")
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Sm),
                    )
                    .clicked()
                {
                    result = Some(false);
                }
                if ui
                    .add(
                        ShadButton::new("Delete")
                            .icon(phosphor::TRASH)
                            .variant(ButtonVariant::Destructive)
                            .size(ButtonSize::Sm),
                    )
                    .clicked()
                {
                    result = Some(true);
                }
            });
        });
    if result.is_some() {
        result
    } else if !open {
        Some(false)
    } else {
        None
    }
}
