use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

use eframe::egui;

use crate::compositor::{ActiveTransition, Transition};
use crate::display::{list_monitors, MonitorInfo};
use crate::overlay::{
    format_rgb, parse_rgb, LogoConfig, LogoPosition, TickerConfig, TickerDirection, TickerFont,
    TickerPosition, TickerPreset,
};
use crate::playback::{PlaybackState, VideoPlayer};
use crate::slides::SlideDeck;
use crate::store::{
    default_database_path, is_supported_media, MediaKind, Playlist, PlaylistItem, Store,
};
use crate::ui::{
    apply_theme, draw_delete_playlist_dialog, draw_editor, draw_overlays_window, paint_blank,
    paint_overlays, paint_stage, EditorModel,
};

enum PreloadedMedia {
    Image(egui::ColorImage),
    Slides(SlideDeck),
    Failed,
}

pub struct ShellApp {
    decks: [Option<VideoPlayer>; 2],
    active_deck: usize,
    outgoing_deck_active: bool,
    player_error: Option<String>,
    store: Option<Store>,
    store_error: Option<String>,
    playlists: Vec<Playlist>,
    items: Vec<PlaylistItem>,
    selected_playlist: Option<i64>,
    selected_item: Option<i64>,
    rename_buffer: String,
    renaming: bool,
    pending_delete_playlist: Option<(i64, String)>,
    status: String,
    texture: Option<egui::TextureHandle>,
    outgoing_texture: Option<egui::TextureHandle>,
    active_transition: Option<ActiveTransition>,
    preview_kind: PreviewKind,
    outgoing_kind: PreviewKind,
    volume: f32,
    seek_drag: Option<f32>,
    pending_open: Option<PathBuf>,
    loaded_video: Option<PathBuf>,
    slide_deck: Option<SlideDeck>,
    slide_deck_path: Option<PathBuf>,
    slide_index: usize,
    engine: crate::engine::RundownEngine,
    last_tick: Option<std::time::Instant>,
    last_frame_time: Option<std::time::Instant>,
    preload_images: HashMap<PathBuf, egui::ColorImage>,
    preload_decks: HashMap<PathBuf, SlideDeck>,
    preload_in_flight: HashSet<PathBuf>,
    preload_tx: mpsc::Sender<(PathBuf, PreloadedMedia)>,
    preload_rx: mpsc::Receiver<(PathBuf, PreloadedMedia)>,
    logo_texture: Option<egui::TextureHandle>,
    logo_path: Option<PathBuf>,
    logo_config: LogoConfig,
    ticker_config: TickerConfig,
    ticker_offset: f32,
    ticker_presets: Vec<TickerPreset>,
    preset_name_buffer: String,
    overlays_open: bool,
    program_open: bool,
    program_closed_flag: Arc<AtomicBool>,
    program_fullscreen: bool,
    program_needs_placement: bool,
    monitors: Vec<MonitorInfo>,
    selected_monitor: usize,
    standby: bool,
    /// Transport Stop was pressed: output shows the black / standby screen until
    /// the operator plays, cues, or selects something again.
    stopped: bool,
    standby_image_path: Option<PathBuf>,
    standby_texture: Option<egui::TextureHandle>,
    auto_air: bool,
    open_overlays_on_start: bool,
    open_program_on_start: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PreviewKind {
    None,
    Video,
    Image,
    Unavailable,
    Slides,
}

#[derive(Default)]
pub struct LaunchOptions {
    pub open: Option<PathBuf>,
    pub auto_air: bool,
    pub open_overlays: bool,
    pub open_program: bool,
}

impl ShellApp {
    pub fn new(open: Option<PathBuf>) -> Self {
        Self::new_with_options(LaunchOptions {
            open,
            ..Default::default()
        })
    }

    pub fn new_with_options(opts: LaunchOptions) -> Self {
        let (deck0, player_error) = match VideoPlayer::new() {
            Ok(player) => (Some(player), None),
            Err(err) => (None, Some(err)),
        };
        let deck1 = if deck0.is_some() {
            VideoPlayer::new().ok()
        } else {
            None
        };
        let db = default_database_path();
        let (store, store_error) = match Store::open(&db) {
            Ok(store) => (Some(store), None),
            Err(err) => (
                None,
                Some(format!("Could not open the playlist database: {err}")),
            ),
        };
        let monitors = list_monitors();
        // Prefer an external (non-primary) monitor by default when connected.
        let default_monitor = monitors
            .iter()
            .position(|m| !m.primary)
            .unwrap_or(0);
        let (preload_tx, preload_rx) = mpsc::channel();
        let mut app = Self {
            decks: [deck0, deck1],
            active_deck: 0,
            outgoing_deck_active: false,
            player_error,
            store,
            store_error,
            playlists: Vec::new(),
            items: Vec::new(),
            selected_playlist: None,
            selected_item: None,
            rename_buffer: String::new(),
            renaming: false,
            pending_delete_playlist: None,
            status: "Create a playlist, then add local videos, images, or PDFs."
                .into(),
            texture: None,
            outgoing_texture: None,
            active_transition: None,
            preview_kind: PreviewKind::None,
            outgoing_kind: PreviewKind::None,
            volume: 80.0,
            seek_drag: None,
            pending_open: opts.open,
            loaded_video: None,
            slide_deck: None,
            slide_deck_path: None,
            slide_index: 0,
            engine: crate::engine::RundownEngine::new(Vec::new()),
            last_tick: None,
            last_frame_time: None,
            preload_images: HashMap::new(),
            preload_decks: HashMap::new(),
            preload_in_flight: HashSet::new(),
            preload_tx,
            preload_rx,
            logo_texture: None,
            logo_path: None,
            logo_config: LogoConfig::default(),
            ticker_config: TickerConfig::default(),
            ticker_offset: 0.0,
            ticker_presets: Vec::new(),
            preset_name_buffer: String::new(),
            overlays_open: opts.open_overlays,
            program_open: false,
            program_closed_flag: Arc::new(AtomicBool::new(false)),
            program_fullscreen: false,
            program_needs_placement: false,
            monitors,
            selected_monitor: default_monitor,
            standby: false,
            stopped: false,
            standby_image_path: None,
            standby_texture: None,
            auto_air: opts.auto_air,
            open_overlays_on_start: opts.open_overlays,
            open_program_on_start: opts.open_program,
        };
        app.load_preferences();
        app.reload_playlists();
        app.reload_ticker_presets();
        if let Some(id) = app
            .store
            .as_ref()
            .and_then(|s| s.preference("selected_playlist").ok().flatten())
            .and_then(|v| v.parse::<i64>().ok())
        {
            if app.playlists.iter().any(|p| p.id == id) {
                app.selected_playlist = Some(id);
                app.reload_items();
            }
        }
        app
    }

    fn load_preferences(&mut self) {
        let Some(store) = &self.store else { return };
        if let Ok(Some(path)) = store.preference("standby_image_path") {
            if !path.is_empty() {
                self.standby_image_path = Some(PathBuf::from(path));
            }
        }
        if let Ok(Some(path)) = store.preference("logo_path") {
            if !path.is_empty() {
                self.logo_path = Some(PathBuf::from(path));
            }
        }
        if let Ok(Some(v)) = store.preference("logo_pos") {
            self.logo_config.position = LogoPosition::parse(&v);
        }
        if let Ok(Some(v)) = store.preference("logo_size") {
            if let Ok(n) = v.parse::<f32>() {
                self.logo_config.size_pct = n.clamp(5.0, 35.0);
            }
        }
        if let Ok(Some(v)) = store.preference("logo_opacity") {
            if let Ok(n) = v.parse::<f32>() {
                self.logo_config.opacity = n.clamp(0.0, 1.0);
            }
        }
        if let Ok(Some(v)) = store.preference("logo_margin") {
            if let Ok(n) = v.parse::<f32>() {
                self.logo_config.margin = n.clamp(0.0, 80.0);
            }
        }
        if let Ok(Some(text)) = store.preference("ticker_text") {
            self.ticker_config.text = text;
        }
        if let Ok(Some(v)) = store.preference("ticker_pos") {
            self.ticker_config.position = TickerPosition::parse(&v);
        }
        if let Ok(Some(v)) = store.preference("ticker_dir") {
            self.ticker_config.direction = TickerDirection::parse(&v);
        }
        if let Ok(Some(v)) = store.preference("ticker_speed") {
            if let Ok(n) = v.parse::<f32>() {
                self.ticker_config.speed = n.clamp(20.0, 240.0);
            }
        }
        if let Ok(Some(v)) = store.preference("ticker_font") {
            self.ticker_config.font = TickerFont::parse(&v);
        }
        if let Ok(Some(v)) = store.preference("ticker_font_size") {
            if let Ok(n) = v.parse::<f32>() {
                self.ticker_config.font_size = n.clamp(14.0, 44.0);
            }
        }
        if let Ok(Some(v)) = store.preference("ticker_bg_rgb") {
            self.ticker_config.bg_rgb = parse_rgb(&v, [8, 28, 64]);
        }
        if let Ok(Some(v)) = store.preference("ticker_bg_opacity") {
            if let Ok(n) = v.parse::<f32>() {
                self.ticker_config.bg_opacity = n.clamp(0.0, 1.0);
            }
        }
        if let Ok(Some(v)) = store.preference("ticker_fg_rgb") {
            self.ticker_config.fg_rgb = parse_rgb(&v, [226, 238, 255]);
        }
    }

    fn save_logo_preferences(&self) {
        let Some(store) = &self.store else { return };
        let _ = store.set_preference("logo_pos", self.logo_config.position.as_str());
        let _ = store.set_preference("logo_size", &format!("{:.1}", self.logo_config.size_pct));
        let _ = store.set_preference("logo_opacity", &format!("{:.3}", self.logo_config.opacity));
        let _ = store.set_preference("logo_margin", &format!("{:.1}", self.logo_config.margin));
    }

    fn save_ticker_preferences(&self) {
        let Some(store) = &self.store else { return };
        let _ = store.set_preference("ticker_text", &self.ticker_config.text);
        let _ = store.set_preference("ticker_pos", self.ticker_config.position.as_str());
        let _ = store.set_preference("ticker_dir", self.ticker_config.direction.as_str());
        let _ = store.set_preference("ticker_speed", &format!("{:.1}", self.ticker_config.speed));
        let _ = store.set_preference("ticker_font", self.ticker_config.font.as_str());
        let _ = store.set_preference(
            "ticker_font_size",
            &format!("{:.1}", self.ticker_config.font_size),
        );
        let _ = store.set_preference("ticker_bg_rgb", &format_rgb(self.ticker_config.bg_rgb));
        let _ = store.set_preference(
            "ticker_bg_opacity",
            &format!("{:.3}", self.ticker_config.bg_opacity),
        );
        let _ = store.set_preference("ticker_fg_rgb", &format_rgb(self.ticker_config.fg_rgb));
    }

    fn reload_ticker_presets(&mut self) {
        if let Some(store) = &self.store {
            if let Ok(presets) = store.ticker_presets() {
                self.ticker_presets = presets;
            }
        }
    }

    fn active_player(&self) -> Option<&VideoPlayer> {
        self.decks[self.active_deck].as_ref()
    }

    fn active_player_mut(&mut self) -> Option<&mut VideoPlayer> {
        self.decks[self.active_deck].as_mut()
    }

    fn outgoing_deck_index(&self) -> usize {
        1 - self.active_deck
    }

    fn stop_outgoing_deck(&mut self) {
        if self.outgoing_deck_active {
            let idx = self.outgoing_deck_index();
            if let Some(player) = self.decks[idx].as_mut() {
                let _ = player.stop();
            }
            self.outgoing_deck_active = false;
        }
    }

    fn reload_playlists(&mut self) {
        if let Some(store) = &self.store {
            match store.playlists() {
                Ok(list) => self.playlists = list,
                Err(err) => self.status = err,
            }
        }
    }

    fn reload_items(&mut self) {
        let Some(id) = self.selected_playlist else {
            self.items.clear();
            return;
        };
        if let Some(store) = &self.store {
            match store.items(id) {
                Ok(items) => {
                    self.items = items.clone();
                    if !self.engine.on_air {
                        let looping = self.engine.looping;
                        self.engine = crate::engine::RundownEngine::new(items);
                        self.engine.looping = looping;
                    }
                    self.preload_next_candidates();
                }
                Err(err) => self.status = err,
            }
        }
    }

    fn remember_selection(&self) {
        if let (Some(store), Some(id)) = (&self.store, self.selected_playlist) {
            let _ = store.set_preference("selected_playlist", &id.to_string());
        }
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let Some(playlist_id) = self.selected_playlist else {
            if paths.len() == 1 && crate::playback::is_video_path(&paths[0]) {
                self.preview_video(paths[0].clone(), false);
                return;
            }
            self.status = "Create or select a playlist before adding files.".into();
            return;
        };
        let Some(store) = &self.store else {
            self.status = "Playlist database is unavailable.".into();
            return;
        };
        let mut added = 0;
        let mut last_error = None;
        for path in paths {
            if !is_supported_media(&path) {
                last_error = Some(format!("Unsupported file: {}", path.display()));
                continue;
            }
            match store.add_item(playlist_id, &path) {
                Ok(_) => added += 1,
                Err(err) => last_error = Some(err),
            }
        }
        self.reload_items();
        if added > 0 {
            self.status = format!("Added {added} file(s). Original files were not copied.");
        } else if let Some(err) = last_error {
            self.status = err;
        }
    }

    fn poll_preloads(&mut self) {
        while let Ok((path, media)) = self.preload_rx.try_recv() {
            self.preload_in_flight.remove(&path);
            match media {
                PreloadedMedia::Image(img) => {
                    self.preload_images.insert(path, img);
                }
                PreloadedMedia::Slides(deck) => {
                    self.preload_decks.insert(path, deck);
                }
                PreloadedMedia::Failed => {}
            }
        }
    }

    fn preload_item(&mut self, item: &PlaylistItem) {
        if item.missing() {
            return;
        }
        let path = item.path.clone();
        match item.kind {
            MediaKind::Image => {
                if self.preload_images.contains_key(&path)
                    || self.preload_in_flight.contains(&path)
                {
                    return;
                }
                self.preload_in_flight.insert(path.clone());
                let tx = self.preload_tx.clone();
                std::thread::spawn(move || {
                    let msg = match load_image(&path) {
                        Ok(img) => PreloadedMedia::Image(img),
                        Err(_) => PreloadedMedia::Failed,
                    };
                    let _ = tx.send((path, msg));
                });
            }
            MediaKind::Pdf => {
                if self.preload_decks.contains_key(&path)
                    || self.preload_in_flight.contains(&path)
                {
                    return;
                }
                self.preload_in_flight.insert(path.clone());
                let tx = self.preload_tx.clone();
                std::thread::spawn(move || {
                    let msg = match crate::slides::render_media(&path) {
                        Ok(deck) => PreloadedMedia::Slides(deck),
                        Err(_) => PreloadedMedia::Failed,
                    };
                    let _ = tx.send((path, msg));
                });
            }
            _ => {}
        }
    }

    fn preload_next_candidates(&mut self) {
        if let Some(next) = self.engine.next_item().cloned() {
            self.preload_item(&next);
        }
        if let Some(selected) = self.selected_item {
            if let Some(idx) = self.items.iter().position(|i| i.id == selected) {
                if let Some(next) = self.items.get(idx + 1).cloned() {
                    self.preload_item(&next);
                }
            }
        } else if let Some(first) = self.items.first().cloned() {
            self.preload_item(&first);
        }
    }

    fn begin_transition(
        &mut self,
        transition: Transition,
        duration: f64,
        incoming_is_video: bool,
    ) {
        self.stop_outgoing_deck();
        let has_outgoing = self.texture.is_some();
        let animate = has_outgoing && transition != Transition::Cut && duration > 0.01;
        if animate {
            self.outgoing_texture = self.texture.clone();
            self.outgoing_kind = self.preview_kind;
            if self.preview_kind == PreviewKind::Video && self.decks[1].is_some() {
                self.outgoing_deck_active = true;
                self.active_deck = 1 - self.active_deck;
            }
            self.active_transition = Some(ActiveTransition::new(
                transition,
                duration,
                incoming_is_video,
            ));
        } else {
            self.outgoing_texture = None;
            self.outgoing_kind = PreviewKind::None;
            self.active_transition = None;
        }
    }

    fn preview_video(&mut self, path: PathBuf, start_muted_for_transition: bool) {
        let initial_vol = if start_muted_for_transition {
            0.0
        } else {
            self.volume as f64
        };
        let Some(player) = self.active_player_mut() else {
            self.status = self
                .player_error
                .clone()
                .unwrap_or_else(|| "Video playback is unavailable".into());
            return;
        };
        match player.load(&path) {
            Ok(()) => {
                let _ = player.set_volume(initial_vol);
                self.loaded_video = Some(path.clone());
                self.preview_kind = PreviewKind::Video;
                self.texture = None;
                self.status = format!("Playing {}", file_name(&path));
            }
            Err(err) => self.status = err,
        }
    }

    fn preview_item(&mut self, ctx: &egui::Context, item: &PlaylistItem) {
        let tr = Transition::parse(&item.transition);
        self.transition_to_item(ctx, item, tr, item.transition_secs);
    }

    fn transition_to_item(
        &mut self,
        ctx: &egui::Context,
        item: &PlaylistItem,
        transition: Transition,
        transition_secs: f64,
    ) {
        if item.unsupported() {
            self.stop_outgoing_deck();
            self.active_transition = None;
            self.outgoing_texture = None;
            self.slide_deck = None;
            self.slide_deck_path = None;
            self.preview_kind = PreviewKind::Unavailable;
            self.texture = None;
            self.status = format!("Unsupported PPTX: {} — export it to PDF", item.title);
            return;
        }
        if item.missing() {
            self.stop_outgoing_deck();
            self.active_transition = None;
            self.outgoing_texture = None;
            self.preview_kind = PreviewKind::Unavailable;
            self.texture = None;
            self.status = format!("Missing file: {}", item.path.display());
            return;
        }

        let incoming_is_video = item.kind == MediaKind::Video;
        self.begin_transition(transition, transition_secs, incoming_is_video);
        let in_transition = self.active_transition.is_some();

        match item.kind {
            MediaKind::Video => {
                let start_muted = in_transition
                    && self
                        .active_transition
                        .as_ref()
                        .map(|t| t.audio_gains().1 <= 0.01)
                        .unwrap_or(false);
                self.preview_video(item.path.clone(), start_muted);
            }
            MediaKind::Image => {
                if !self.outgoing_deck_active {
                    if let Some(player) = self.active_player_mut() {
                        let _ = player.stop();
                    }
                }
                let loaded = self
                    .preload_images
                    .get(&item.path)
                    .cloned()
                    .map(Ok)
                    .unwrap_or_else(|| load_image(&item.path));
                match loaded {
                    Ok(image) => {
                        self.preload_images.insert(item.path.clone(), image.clone());
                        let name = format!("preview-img-{}", item.id);
                        self.texture =
                            Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR));
                        self.preview_kind = PreviewKind::Image;
                        self.status = format!("Previewing {}", item.title);
                    }
                    Err(err) => {
                        self.active_transition = None;
                        self.preview_kind = PreviewKind::Unavailable;
                        self.status = err;
                    }
                }
            }
            MediaKind::Pdf => {
                if !self.outgoing_deck_active {
                    if let Some(player) = self.active_player_mut() {
                        let _ = player.stop();
                    }
                }
                let deck_res = if let Some(cached) = self.preload_decks.get(&item.path).cloned() {
                    Ok(cached)
                } else {
                    self.status = format!("Rendering {}…", item.title);
                    crate::slides::render_media(&item.path)
                };
                match deck_res {
                    Ok(deck) => {
                        self.preload_decks.insert(item.path.clone(), deck.clone());
                        self.slide_index = 0;
                        self.slide_deck_path = Some(item.path.clone());
                        self.slide_deck = Some(deck);
                        self.preview_kind = PreviewKind::Slides;
                        self.show_slide(ctx);
                        let count = self.slide_deck.as_ref().map(|d| d.slides.len()).unwrap_or(0);
                        self.status = format!("{} — page 1 of {}", item.title, count);
                    }
                    Err(err) => {
                        self.active_transition = None;
                        self.slide_deck = None;
                        self.slide_deck_path = None;
                        self.texture = None;
                        self.preview_kind = PreviewKind::Unavailable;
                        self.status = err;
                    }
                }
            }
            MediaKind::Pptx | MediaKind::Other => {
                self.active_transition = None;
                self.preview_kind = PreviewKind::Unavailable;
                self.status = "Unsupported file".into();
            }
        }
        self.preload_next_candidates();
    }

    fn show_slide(&mut self, ctx: &egui::Context) {
        let Some(deck) = &self.slide_deck else { return };
        let Some(slide) = deck.slides.get(self.slide_index) else {
            return;
        };
        let image = egui::ColorImage::from_rgba_unmultiplied(
            [slide.width as usize, slide.height as usize],
            &slide.rgba,
        );
        let tex_name = format!("preview-slide-{}", self.slide_index);
        self.texture = Some(ctx.load_texture(tex_name, image, egui::TextureOptions::LINEAR));
    }

    fn step_slide(&mut self, ctx: &egui::Context, delta: isize) {
        let Some(deck) = &self.slide_deck else { return };
        let count = deck.slides.len();
        if count == 0 {
            return;
        }
        let next = self.slide_index as isize + delta;
        if next < 0 || next >= count as isize {
            return;
        }
        let (tr, secs) = self
            .selected_item
            .and_then(|id| self.items.iter().find(|i| i.id == id))
            .map(|i| (Transition::parse(&i.transition), i.transition_secs))
            .unwrap_or((Transition::Cut, 0.0));
        self.begin_transition(tr, secs, false);
        self.slide_index = next as usize;
        self.engine.slide_index = self.slide_index;
        self.show_slide(ctx);
        self.status = format!("Page {} of {}", self.slide_index + 1, count);
    }

    fn go_on_air(&mut self, ctx: &egui::Context) {
        if self.engine.on_air {
            self.engine.stop();
            self.stop_outgoing_deck();
            self.active_transition = None;
            self.outgoing_texture = None;
            self.status = "Off air".into();
            return;
        }
        if self.items.is_empty() {
            self.status = "Add items to the rundown before going on air.".into();
            return;
        }
        let looping = self.engine.looping;
        self.engine = crate::engine::RundownEngine::new(self.items.clone());
        self.engine.looping = looping;
        if let Some(selected) = self.selected_item {
            if let Some(index) = self.items.iter().position(|item| item.id == selected) {
                self.engine.index = index;
            }
        }
        self.engine.start();
        self.stopped = false;
        self.last_tick = Some(std::time::Instant::now());
        // Keep the page the operator rehearsed when the selected item is the PDF
        // currently shown in Preview. Later items still start on their first page,
        // because show_engine_item renders each newly loaded deck from page 1.
        let rehearsed_page = self.selected_pdf_pages().map(|_| self.slide_index);
        self.show_engine_item(ctx);
        if let Some(page) = rehearsed_page {
            let count = self.slide_deck.as_ref().map(|d| d.slides.len()).unwrap_or(0);
            if self.preview_kind == PreviewKind::Slides && page > 0 && page < count {
                self.slide_index = page;
                self.engine.slide_index = page;
                self.show_slide(ctx);
                let next = self
                    .engine
                    .next_item()
                    .map(|item| item.title.clone())
                    .unwrap_or_else(|| "End".into());
                if let Some(item) = self.engine.current() {
                    self.status = format!(
                        "On air: {} — page {} of {}    Next: {}",
                        item.title,
                        page + 1,
                        count,
                        next
                    );
                }
            }
        }
    }

    /// True when the selected item is a rendered PDF whose pages can be stepped.
    fn selected_pdf_pages(&self) -> Option<usize> {
        let selected = self.selected_item?;
        let item = self.items.iter().find(|i| i.id == selected)?;
        if item.kind != MediaKind::Pdf || self.preview_kind != PreviewKind::Slides {
            return None;
        }
        if self.slide_deck_path.as_deref() != Some(item.path.as_path()) {
            return None;
        }
        self.slide_deck.as_ref().map(|d| d.slides.len())
    }

    fn cue(&mut self, ctx: &egui::Context, direction: i32) {
        self.stopped = false;
        if !self.engine.on_air {
            if self.items.is_empty() {
                self.status = "Add items to the rundown first.".into();
                return;
            }
            let cur = self
                .selected_item
                .and_then(|id| self.items.iter().position(|i| i.id == id))
                .unwrap_or(0);
            // A selected PDF steps through its pages first, even when not on air.
            if self.selected_item.is_some() {
                if let Some(count) = self.selected_pdf_pages() {
                    if direction > 0 && self.slide_index + 1 < count {
                        self.step_slide(ctx, 1);
                        return;
                    }
                    if direction < 0 && self.slide_index > 0 {
                        self.step_slide(ctx, -1);
                        return;
                    }
                }
            }
            let next_idx = if direction > 0 {
                (cur + 1).min(self.items.len() - 1)
            } else {
                cur.saturating_sub(1)
            };
            if next_idx == cur && self.selected_item.is_some() {
                if let Some(count) = self.selected_pdf_pages() {
                    self.status = format!(
                        "Page {} of {} — {} of the rundown",
                        self.slide_index + 1,
                        count,
                        if direction > 0 { "end" } else { "start" }
                    );
                }
                return;
            }
            let item = self.items[next_idx].clone();
            self.selected_item = Some(item.id);
            self.preview_item(ctx, &item);
            // Stepping back into a PDF lands on its last page.
            if direction < 0 && item.kind == MediaKind::Pdf {
                if let Some(deck) = &self.slide_deck {
                    let last = deck.slides.len().saturating_sub(1);
                    if self.slide_deck_path.as_deref() == Some(item.path.as_path()) && last > 0 {
                        self.slide_index = last;
                        self.show_slide(ctx);
                        self.status = format!("{} — page {} of {}", item.title, last + 1, last + 1);
                    }
                }
            }
            return;
        }
        let prev_idx = self.engine.index;
        let prev_slide = self.engine.slide_index;
        let adv = if direction > 0 {
            self.engine.next()
        } else {
            self.engine.previous()
        };
        if matches!(adv, crate::engine::Advance::Finished) {
            self.status = "Rundown finished".into();
            return;
        }
        if self.engine.index == prev_idx && self.engine.slide_index != prev_slide {
            let (tr, secs) = self
                .engine
                .current()
                .map(|i| (Transition::parse(&i.transition), i.transition_secs))
                .unwrap_or((Transition::Cut, 0.0));
            self.begin_transition(tr, secs, false);
            self.slide_index = self.engine.slide_index;
            self.show_slide(ctx);
            let count = self.slide_deck.as_ref().map(|d| d.slides.len()).unwrap_or(1);
            self.status = format!("On air: Page {} of {}", self.slide_index + 1, count);
        } else if self.engine.index == prev_idx && self.engine.index == 0 && direction < 0 {
            self.status = "Start of the rundown".into();
        } else if self.engine.index != prev_idx {
            self.show_engine_item(ctx);
        } else {
            self.show_engine_item(ctx);
        }
    }

    fn show_engine_item(&mut self, ctx: &egui::Context) {
        let Some(item) = self.engine.current().cloned() else {
            self.status = "Rundown finished".into();
            return;
        };
        self.selected_item = Some(item.id);
        self.preview_item(ctx, &item);
        if item.kind == MediaKind::Pdf {
            if let Some(deck) = &self.slide_deck {
                self.engine.set_slide_count(deck.slides.len());
                self.slide_index = self
                    .engine
                    .slide_index
                    .min(deck.slides.len().saturating_sub(1));
                self.show_slide(ctx);
            }
        }
        self.preload_next_candidates();
        let next = self
            .engine
            .next_item()
            .map(|item| item.title.clone())
            .unwrap_or_else(|| "End".into());
        self.status = format!("On air: {}    Next: {}", item.title, next);
    }

    fn tick_engine(&mut self, ctx: &egui::Context) {
        if !self.engine.on_air || !self.engine.playing {
            self.last_tick = None;
            return;
        }
        let now = std::time::Instant::now();
        let dt = self
            .last_tick
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);
        self.last_tick = Some(now);
        let prev_slide = self.engine.slide_index;
        let mut advance = self.engine.tick(dt);
        if self.preview_kind == PreviewKind::Video {
            if let Some(player) = self.active_player_mut() {
                if player.take_ended() {
                    advance = self.engine.video_ended();
                }
            }
        }
        if matches!(advance, crate::engine::Advance::Next) {
            self.show_engine_item(ctx);
        } else if matches!(advance, crate::engine::Advance::Finished) {
            self.status = "Rundown finished".into();
        } else if self.engine.slide_index != prev_slide {
            let (tr, secs) = self
                .engine
                .current()
                .map(|i| (Transition::parse(&i.transition), i.transition_secs))
                .unwrap_or((Transition::Cut, 0.0));
            self.begin_transition(tr, secs, false);
            self.slide_index = self.engine.slide_index;
            self.show_slide(ctx);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    fn update_decks_and_transition(&mut self, ctx: &egui::Context, dt: f64) {
        if self.outgoing_deck_active {
            let out_idx = self.outgoing_deck_index();
            if let Some(out_player) = self.decks[out_idx].as_mut() {
                out_player.poll();
                if out_player.path().is_some() && out_player.state() != PlaybackState::Stopped {
                    if let Ok(frame) = out_player.render_frame(640, 360) {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &frame.rgba,
                        );
                        match self.outgoing_texture.as_mut() {
                            Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                            None => {
                                self.outgoing_texture = Some(ctx.load_texture(
                                    "outgoing-video",
                                    image,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                    }
                }
            }
        }

        let active_idx = self.active_deck;
        let mut incoming_ready = self.preview_kind != PreviewKind::Video;
        let mut active_playing = false;
        if let Some(player) = self.decks[active_idx].as_mut() {
            player.poll();
            if let Some(err) = player.last_error() {
                self.status = format!("Playback error: {err}");
            }
            if player.state() == PlaybackState::Ended && self.preview_kind == PreviewKind::Video {
                self.status = "Video finished".into();
            }
            if self.preview_kind == PreviewKind::Video
                && player.path().is_some()
                && player.state() != PlaybackState::Stopped
            {
                if player.has_video_frame() {
                    incoming_ready = true;
                    if let Ok(frame) = player.render_frame(640, 360) {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [frame.width as usize, frame.height as usize],
                            &frame.rgba,
                        );
                        match self.texture.as_mut() {
                            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                            None => {
                                self.texture = Some(ctx.load_texture(
                                    format!("preview-deck-{active_idx}"),
                                    image,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                    }
                }
            }
            active_playing = player.state() == PlaybackState::Playing;
        }

        let mut finished = false;
        if let Some(tr) = self.active_transition.as_mut() {
            if incoming_ready {
                tr.mark_incoming_ready();
            }
            tr.advance(dt);
            let (out_gain, in_gain) = tr.audio_gains();
            if self.outgoing_deck_active {
                let out_idx = 1 - active_idx;
                if let Some(out_player) = self.decks[out_idx].as_mut() {
                    let _ = out_player.set_volume(self.volume as f64 * out_gain as f64);
                }
            }
            if self.preview_kind == PreviewKind::Video {
                if let Some(in_player) = self.decks[active_idx].as_mut() {
                    let _ = in_player.set_volume(self.volume as f64 * in_gain as f64);
                }
            }
            finished = tr.is_done();
            ctx.request_repaint();
        }

        if finished {
            self.stop_outgoing_deck();
            if self.preview_kind == PreviewKind::Video {
                if let Some(in_player) = self.decks[active_idx].as_mut() {
                    let _ = in_player.set_volume(self.volume as f64);
                }
            }
            self.outgoing_texture = None;
            self.outgoing_kind = PreviewKind::None;
            self.active_transition = None;
        }

        if active_playing {
            ctx.request_repaint();
        }
    }

    fn handle_keyboard_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.pending_delete_playlist.is_some() {
                self.pending_delete_playlist = None;
                return;
            }
            if self.renaming {
                self.renaming = false;
                return;
            }
            if self.overlays_open {
                self.overlays_open = false;
                return;
            }
        }
        if ctx.egui_wants_keyboard_input() || self.renaming || self.pending_delete_playlist.is_some() {
            return;
        }
        let (space, next, prev, f5, b, l, f11, esc) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowRight)
                    || i.key_pressed(egui::Key::PageDown)
                    || i.key_pressed(egui::Key::N),
                i.key_pressed(egui::Key::ArrowLeft)
                    || i.key_pressed(egui::Key::PageUp)
                    || i.key_pressed(egui::Key::P),
                i.key_pressed(egui::Key::F5),
                i.key_pressed(egui::Key::B),
                i.key_pressed(egui::Key::L),
                i.key_pressed(egui::Key::F11),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if space && self.preview_kind == PreviewKind::Video {
            if let Some(player) = self.active_player_mut() {
                if player.path().is_some() {
                    let _ = player.toggle_pause();
                }
            }
        }
        if next {
            self.cue(ctx, 1);
        }
        if prev {
            self.cue(ctx, -1);
        }
        if f5 {
            self.go_on_air(ctx);
        }
        if b {
            self.standby = !self.standby;
            if !self.standby {
                self.stopped = false;
            }
            self.status = if self.standby {
                self.blank_status("Standby").into()
            } else {
                "Standby cleared".into()
            };
        }
        if l {
            self.engine.looping = !self.engine.looping;
            self.status = if self.engine.looping {
                "Loop on".into()
            } else {
                "Loop off".into()
            };
        }
        if f11 {
            self.toggle_fullscreen(ctx);
        }
        if esc {
            if self.standby || self.stopped {
                self.standby = false;
                self.stopped = false;
                self.status = "Standby cleared".into();
            } else if self.program_fullscreen {
                self.toggle_fullscreen(ctx);
            }
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &egui::Context) {
        if !self.program_open {
            self.program_open = true;
            self.program_closed_flag.store(false, Ordering::Relaxed);
            self.program_fullscreen = true;
            self.program_needs_placement = true;
            self.status = "Program window opened in fullscreen".into();
        } else {
            self.program_fullscreen = !self.program_fullscreen;
            let vp_id = egui::ViewportId::from_hash_of("aircue-program");
            ctx.send_viewport_cmd_to(
                vp_id,
                egui::ViewportCommand::Fullscreen(self.program_fullscreen),
            );
            self.status = if self.program_fullscreen {
                "Program output: Fullscreen".into()
            } else {
                "Program output: Windowed".into()
            };
        }
    }

    fn blank_status(&self, what: &str) -> String {
        if self.standby_texture.is_some() || self.standby_image_path.is_some() {
            format!("{what}: output shows the standby image")
        } else {
            format!("{what}: output is a black screen")
        }
    }

    fn output_blank(&self) -> bool {
        self.standby || self.stopped
    }

    fn ensure_standby_image(&mut self, ctx: &egui::Context) {
        if self.standby_texture.is_some() {
            return;
        }
        let Some(path) = self.standby_image_path.clone() else {
            return;
        };
        match load_image(&path) {
            Ok(image) => {
                self.standby_texture =
                    Some(ctx.load_texture("standby-image", image, egui::TextureOptions::LINEAR));
            }
            Err(_) => {
                self.standby_image_path = None;
                self.status = format!(
                    "Standby image could not be read: {}. Using a black screen.",
                    file_name(&path)
                );
            }
        }
    }

    fn pick_standby_image(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Choose the Stop / Standby image")
            .add_filter("Image", &["png", "jpg", "jpeg"])
            .pick_file()
        else {
            return;
        };
        match load_image(&path) {
            Ok(image) => {
                self.standby_texture = Some(ctx.load_texture(
                    "standby-image",
                    image,
                    egui::TextureOptions::LINEAR,
                ));
                self.standby_image_path = Some(path.clone());
                if let Some(store) = &self.store {
                    let _ = store.set_preference("standby_image_path", &path.to_string_lossy());
                }
                self.status = format!("Stop / Standby image set: {}", file_name(&path));
            }
            Err(err) => self.status = err,
        }
    }

    fn pick_logo(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Choose a logo image")
            .add_filter("Image", &["png", "jpg", "jpeg", "bmp", "gif", "webp"])
            .pick_file()
        else {
            return;
        };
        match load_image(&path) {
            Ok(image) => {
                self.logo_texture =
                    Some(ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
                self.logo_path = Some(path.clone());
                if let Some(store) = &self.store {
                    let _ = store.set_preference("logo_path", &path.to_string_lossy());
                }
                self.status = format!("Logo loaded: {}", file_name(&path));
            }
            Err(err) => self.status = err,
        }
    }

    fn show_ticker_active(&self) -> bool {
        self.selected_item
            .and_then(|id| self.items.iter().find(|item| item.id == id))
            .map(|item| item.show_ticker)
            .unwrap_or(false)
    }

    fn ensure_logo(&mut self, ctx: &egui::Context) {
        if self.logo_texture.is_some() {
            return;
        }
        let Some(path) = self.logo_path.clone() else {
            return;
        };
        if let Ok(image) = load_image(&path) {
            self.logo_texture = Some(ctx.load_texture("logo", image, egui::TextureOptions::LINEAR));
        }
    }

    fn pick_media(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .set_title("Add local media")
            .add_filter(
                "Media",
                &[
                    "mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv", "mpg", "mpeg", "ts", "png",
                    "jpg", "jpeg", "bmp", "gif", "webp", "pdf",
                ],
            )
            .pick_files()
        {
            self.add_paths(paths);
        }
    }
}

impl eframe::App for ShellApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        let now = std::time::Instant::now();
        let frame_dt = self
            .last_frame_time
            .map(|t| now.duration_since(t).as_secs_f64().min(0.1))
            .unwrap_or(0.016);
        self.last_frame_time = Some(now);

        if self.program_closed_flag.swap(false, Ordering::Relaxed) {
            self.program_open = false;
            self.program_fullscreen = false;
        }

        self.poll_preloads();
        self.ensure_logo(ctx);
        self.ensure_standby_image(ctx);
        self.ticker_offset += frame_dt as f32 * self.ticker_config.speed;
        if self.ticker_offset > 100_000.0 {
            self.ticker_offset = 0.0;
        }
        if self.show_ticker_active() {
            ctx.request_repaint();
        }

        if self.auto_air {
            self.auto_air = false;
            self.go_on_air(ctx);
        }
        if self.open_overlays_on_start {
            self.open_overlays_on_start = false;
            self.overlays_open = true;
        }
        if self.open_program_on_start {
            self.open_program_on_start = false;
            self.program_open = true;
            self.program_needs_placement = true;
        }

        self.tick_engine(ctx);

        if let Some(path) = self.pending_open.take() {
            if self.selected_playlist.is_some() {
                self.add_paths(vec![path]);
            } else {
                self.preview_video(path, false);
            }
        }

        let (dropped, hovering_files) = ctx.input(|i| {
            let dropped: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect();
            let hovering = !i.raw.hovered_files.is_empty();
            (dropped, hovering)
        });
        if !dropped.is_empty() {
            self.add_paths(dropped);
        }

        self.handle_keyboard_shortcuts(ctx);
        self.update_decks_and_transition(ctx, frame_dt);

        let selected_item = self
            .selected_item
            .and_then(|id| self.items.iter().find(|item| item.id == id).cloned());
        let transition_draw = self
            .active_transition
            .as_ref()
            .map(|t| (t.transition, t.progress()));

        let on_air_item_id = if self.engine.on_air {
            self.engine.current().map(|i| i.id)
        } else {
            None
        };
        let next_item_id = if self.engine.on_air {
            self.engine.next_item().map(|i| i.id)
        } else {
            None
        };

        let mut model = EditorModel {
            status: self.status.clone(),
            player_error: self
                .player_error
                .clone()
                .or_else(|| self.store_error.clone()),
            loaded_name: self.loaded_video.as_deref().map(file_name),
            state: self
                .active_player()
                .map(|p| p.state())
                .unwrap_or(PlaybackState::Empty),
            position: self.active_player().map(|p| p.position()).unwrap_or(0.0),
            duration: self.active_player().map(|p| p.duration()).unwrap_or(0.0),
            volume: self.volume,
            texture: self.texture.clone(),
            outgoing_texture: self.outgoing_texture.clone(),
            transition_draw,
            seek_drag: self.seek_drag,
            playlists: self.playlists.clone(),
            items: self.items.clone(),
            selected_playlist: self.selected_playlist,
            selected_item: self.selected_item,
            on_air: self.engine.on_air,
            on_air_item_id,
            next_item_id,
            looping: self.engine.looping,
            rename_buffer: self.rename_buffer.clone(),
            renaming: self.renaming,
            preview_kind: self.preview_kind,
            selected_settings: selected_item,
            video_controls: self.preview_kind == PreviewKind::Video,
            logo_texture: self.logo_texture.clone(),
            logo_name: self.logo_path.as_deref().map(file_name),
            logo_config: self.logo_config.clone(),
            ticker_config: self.ticker_config.clone(),
            ticker_offset: self.ticker_offset,
            ticker_presets: self.ticker_presets.clone(),
            preset_name_buffer: self.preset_name_buffer.clone(),
            overlays_open: self.overlays_open,
            show_logo: self
                .selected_item
                .and_then(|id| self.items.iter().find(|i| i.id == id))
                .map(|i| i.show_logo)
                .unwrap_or(false),
            show_ticker: self
                .selected_item
                .and_then(|id| self.items.iter().find(|i| i.id == id))
                .map(|i| i.show_ticker)
                .unwrap_or(false),
            program_open: self.program_open,
            program_fullscreen: self.program_fullscreen,
            monitors: self.monitors.clone(),
            selected_monitor: self.selected_monitor,
            standby: self.standby,
            stopped: self.stopped,
            standby_texture: self.standby_texture.clone(),
            standby_image_name: self.standby_image_path.as_deref().map(file_name),
            slide_page: if self.preview_kind == PreviewKind::Slides {
                self.slide_deck
                    .as_ref()
                    .map(|d| (self.slide_index + 1, d.slides.len()))
            } else {
                None
            },
            hovering_files,
        };

        let mut actions = Vec::new();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                actions = draw_editor(ui, &mut model);
            });
        draw_overlays_window(ctx, &mut model, &mut actions);
        if let Some((del_id, del_name)) = self.pending_delete_playlist.clone() {
            match draw_delete_playlist_dialog(ctx, &del_name) {
                Some(true) => {
                    self.pending_delete_playlist = None;
                    actions.push(UiAction::ConfirmDeletePlaylist(del_id));
                }
                Some(false) => {
                    self.pending_delete_playlist = None;
                }
                None => {}
            }
        }

        self.seek_drag = model.seek_drag;
        self.volume = model.volume;
        self.rename_buffer = model.rename_buffer;
        self.renaming = model.renaming;
        self.overlays_open = model.overlays_open;
        self.preset_name_buffer = model.preset_name_buffer;

        if self.logo_config != model.logo_config {
            self.logo_config = model.logo_config;
            self.save_logo_preferences();
        }
        if self.ticker_config != model.ticker_config {
            self.ticker_config = model.ticker_config;
            self.save_ticker_preferences();
        }

        for action in actions {
            self.handle(ctx, action);
        }

        if self.program_open {
            let vp_id = egui::ViewportId::from_hash_of("aircue-program");
            let mon = self
                .monitors
                .get(self.selected_monitor)
                .cloned()
                .unwrap_or(MonitorInfo {
                    index: 0,
                    name: "Primary".into(),
                    x: 0.0,
                    y: 0.0,
                    width: 960.0,
                    height: 540.0,
                    primary: true,
                });
            let win_size = if self.program_fullscreen {
                [mon.width.max(640.0), mon.height.max(360.0)]
            } else {
                [
                    (mon.width * 0.75).clamp(640.0, 1280.0),
                    (mon.height * 0.75).clamp(360.0, 720.0),
                ]
            };
            let pos = if self.program_fullscreen {
                [mon.x, mon.y]
            } else {
                [mon.x + 40.0, mon.y + 40.0]
            };

            let texture = self.texture.clone();
            let outgoing = self.outgoing_texture.clone();
            let tr_draw = transition_draw;
            let logo = self.logo_texture.clone();
            let logo_cfg = self.logo_config.clone();
            let ticker_cfg = self.ticker_config.clone();
            let offset = self.ticker_offset;
            // Off air, the Program output stays black (or the standby image).
            // The editor Preview still shows the selected item for rehearsal.
            let standby = self.output_blank() || !self.engine.on_air;
            let standby_image = self.standby_texture.clone();
            let item = self
                .selected_item
                .and_then(|id| self.items.iter().find(|i| i.id == id).cloned());
            let show_logo = item.as_ref().map(|i| i.show_logo).unwrap_or(false);
            let show_ticker = item.as_ref().map(|i| i.show_ticker).unwrap_or(false);
            let closed_flag = self.program_closed_flag.clone();
            let fs = self.program_fullscreen;
            let needs_place = self.program_needs_placement;
            self.program_needs_placement = false;

            ctx.show_viewport_immediate(
                vp_id,
                egui::ViewportBuilder::default()
                    .with_title(if self.engine.on_air {
                        "Aircue Program — ON AIR"
                    } else {
                        "Aircue Program — Off air"
                    })
                    .with_position(pos)
                    .with_inner_size(win_size)
                    .with_fullscreen(fs)
                    .with_icon(app_icon()),
                move |vp_ui, _class| {
                    let ctx = vp_ui.ctx().clone();
                    if needs_place {
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::Pos2::new(
                            pos[0], pos[1],
                        )));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fs));
                    }
                    egui::CentralPanel::default()
                        .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
                        .show(vp_ui, |ui| {
                            let rect = ui.max_rect();
                            ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
                            if standby {
                                paint_blank(ui.painter(), rect, standby_image.as_ref());
                                return;
                            }
                            paint_stage(
                                ui.painter(),
                                rect,
                                texture.as_ref(),
                                outgoing.as_ref(),
                                tr_draw,
                            );
                            paint_overlays(
                                ui.painter(),
                                rect,
                                logo.as_ref(),
                                &logo_cfg,
                                show_logo,
                                &ticker_cfg,
                                offset,
                                show_ticker,
                            );
                        });
                    if ctx.input(|i| i.viewport().close_requested()) {
                        closed_flag.store(true, Ordering::Relaxed);
                    }
                },
            );
        }
    }
}

impl ShellApp {
    fn handle(&mut self, ctx: &egui::Context, action: UiAction) {
        match action {
            UiAction::Open | UiAction::AddMedia => self.pick_media(),
            UiAction::TogglePause => {
                if self.stopped {
                    self.stopped = false;
                    if self.engine.on_air {
                        self.engine.playing = true;
                        self.last_tick = Some(std::time::Instant::now());
                    }
                }
                if let Some(player) = self.active_player_mut() {
                    if let Err(err) = player.toggle_pause() {
                        self.status = err;
                    }
                }
            }
            UiAction::Stop => {
                self.stop_outgoing_deck();
                self.active_transition = None;
                self.outgoing_texture = None;
                if let Some(player) = self.active_player_mut() {
                    let _ = player.stop();
                }
                if self.engine.on_air {
                    // Hold the rundown so it does not advance while the output is blank.
                    self.engine.playing = false;
                }
                self.stopped = true;
                self.status = self.blank_status("Stopped");
            }
            UiAction::Seek(seconds) => {
                if let Some(player) = self.active_player_mut() {
                    let _ = player.seek(seconds);
                }
            }
            UiAction::Volume(volume) => {
                self.volume = volume;
                if self.active_transition.is_none() {
                    if let Some(player) = self.active_player_mut() {
                        let _ = player.set_volume(volume as f64);
                    }
                }
            }
            UiAction::NewPlaylist => {
                let Some(store) = &self.store else { return };
                let name = format!("Playlist {}", self.playlists.len() + 1);
                match store.create_playlist(&name) {
                    Ok(id) => {
                        self.selected_playlist = Some(id);
                        self.selected_item = None;
                        self.reload_playlists();
                        self.reload_items();
                        self.remember_selection();
                        self.status = format!("Created {name}");
                    }
                    Err(err) => self.status = err,
                }
            }
            UiAction::SelectPlaylist(id) => {
                self.selected_playlist = Some(id);
                self.selected_item = None;
                self.renaming = false;
                self.reload_items();
                self.remember_selection();
            }
            UiAction::StartRename => {
                if let Some(id) = self.selected_playlist {
                    if let Some(playlist) = self.playlists.iter().find(|p| p.id == id) {
                        self.rename_buffer = playlist.name.clone();
                        self.renaming = true;
                    }
                }
            }
            UiAction::CommitRename => {
                if let (Some(store), Some(id)) = (&self.store, self.selected_playlist) {
                    match store.rename_playlist(id, &self.rename_buffer) {
                        Ok(()) => {
                            self.renaming = false;
                            self.reload_playlists();
                            self.status = "Playlist renamed".into();
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            UiAction::DuplicatePlaylist => {
                if let (Some(store), Some(id)) = (&self.store, self.selected_playlist) {
                    match store.duplicate_playlist(id) {
                        Ok(new_id) => {
                            self.selected_playlist = Some(new_id);
                            self.reload_playlists();
                            self.reload_items();
                            self.remember_selection();
                            self.status = "Playlist duplicated".into();
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            UiAction::DeletePlaylist => {
                if let Some(id) = self.selected_playlist {
                    let name = self
                        .playlists
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "this playlist".into());
                    self.pending_delete_playlist = Some((id, name));
                }
            }
            UiAction::ConfirmDeletePlaylist(id) => {
                if let Some(store) = &self.store {
                    match store.delete_playlist(id) {
                        Ok(()) => {
                            self.selected_playlist = None;
                            self.selected_item = None;
                            self.reload_playlists();
                            self.items.clear();
                            self.status =
                                "Playlist deleted. Media files were left in place.".into();
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            UiAction::SelectItem(id) => {
                self.stopped = false;
                self.selected_item = Some(id);
                if let Some(item) = self.items.iter().find(|item| item.id == id).cloned() {
                    self.preview_item(ctx, &item);
                }
            }
            UiAction::RemoveItem => {
                if let (Some(store), Some(id)) = (&self.store, self.selected_item) {
                    match store.remove_item(id) {
                        Ok(()) => {
                            self.selected_item = None;
                            self.reload_items();
                            self.status = "Item removed from the playlist".into();
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            UiAction::Reorder { from, to } => {
                if let (Some(store), Some(playlist_id)) = (&self.store, self.selected_playlist) {
                    if let Err(err) = store.reorder_item(playlist_id, from, to) {
                        self.status = err;
                    } else {
                        self.reload_items();
                    }
                }
            }
            UiAction::ToggleOverlays => self.overlays_open = !self.overlays_open,
            UiAction::PickLogo => self.pick_logo(ctx),
            UiAction::PickStandbyImage => self.pick_standby_image(ctx),
            UiAction::ClearStandbyImage => {
                self.standby_texture = None;
                self.standby_image_path = None;
                if let Some(store) = &self.store {
                    let _ = store.set_preference("standby_image_path", "");
                }
                self.status = "Stop / Standby screen set back to plain black".into();
            }
            UiAction::ClearLogo => {
                self.logo_texture = None;
                self.logo_path = None;
                if let Some(store) = &self.store {
                    let _ = store.set_preference("logo_path", "");
                }
                self.status = "Logo cleared".into();
            }
            UiAction::SaveTickerPreset(name) => {
                if let Some(store) = &self.store {
                    match store.save_ticker_preset(&name, &self.ticker_config) {
                        Ok(_) => {
                            self.preset_name_buffer.clear();
                            self.reload_ticker_presets();
                            self.status = format!("Saved ticker preset: {name}");
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
            UiAction::LoadTickerPreset(id) => {
                if let Some(preset) = self.ticker_presets.iter().find(|p| p.id == id).cloned() {
                    self.ticker_config = preset.config;
                    self.save_ticker_preferences();
                    self.status = format!("Loaded ticker preset: {}", preset.name);
                }
            }
            UiAction::DeleteTickerPreset(id) => {
                if let Some(store) = &self.store {
                    if let Err(err) = store.delete_ticker_preset(id) {
                        self.status = err;
                    } else {
                        self.reload_ticker_presets();
                        self.status = "Deleted ticker preset".into();
                    }
                }
            }
            UiAction::OpenProgram => {
                self.program_open = !self.program_open;
                self.program_closed_flag.store(false, Ordering::Relaxed);
                if self.program_open {
                    self.program_needs_placement = true;
                    let mon_name = self
                        .monitors
                        .get(self.selected_monitor)
                        .map(|m| m.label())
                        .unwrap_or_else(|| "Primary display".into());
                    self.status = format!("Program output opened on {mon_name}");
                } else {
                    self.program_fullscreen = false;
                    self.status = "Program output closed".into();
                }
            }
            UiAction::ToggleFullscreen => self.toggle_fullscreen(ctx),
            UiAction::SelectMonitor(idx) => {
                if idx < self.monitors.len() {
                    self.selected_monitor = idx;
                    self.program_needs_placement = true;
                    self.status = format!("Program display set to {}", self.monitors[idx].label());
                }
            }
            UiAction::RefreshMonitors => {
                self.monitors = list_monitors();
                if self.selected_monitor >= self.monitors.len() {
                    self.selected_monitor = 0;
                }
                self.status = format!("Detected {} display(s)", self.monitors.len());
            }
            UiAction::ToggleStandby => {
                self.standby = !self.standby;
                if !self.standby {
                    self.stopped = false;
                }
                self.status = if self.standby {
                    self.blank_status("Standby").into()
                } else {
                    "Standby cleared".into()
                };
            }
            UiAction::GoOnAir => self.go_on_air(ctx),
            UiAction::NextCue => self.cue(ctx, 1),
            UiAction::PrevCue => self.cue(ctx, -1),
            UiAction::ToggleLoop => {
                self.engine.looping = !self.engine.looping;
                self.status = if self.engine.looping {
                    "Loop on".into()
                } else {
                    "Loop off".into()
                };
            }
            UiAction::PrevSlide => self.cue(ctx, -1),
            UiAction::NextSlide => self.cue(ctx, 1),
            UiAction::SaveSettings {
                item_id,
                advance,
                duration_secs,
                transition,
                transition_secs,
                show_logo,
                show_ticker,
            } => {
                if let Some(store) = &self.store {
                    match store.update_item_settings(
                        item_id,
                        &advance,
                        duration_secs,
                        &transition,
                        transition_secs,
                        show_logo,
                        show_ticker,
                    ) {
                        Ok(()) => {
                            self.reload_items();
                            self.status = "Item settings saved".into();
                        }
                        Err(err) => self.status = err,
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum UiAction {
    Open,
    AddMedia,
    TogglePause,
    Stop,
    Seek(f64),
    Volume(f32),
    PrevSlide,
    NextSlide,
    GoOnAir,
    NextCue,
    PrevCue,
    ToggleLoop,
    ToggleOverlays,
    PickLogo,
    ClearLogo,
    PickStandbyImage,
    ClearStandbyImage,
    SaveTickerPreset(String),
    LoadTickerPreset(i64),
    DeleteTickerPreset(i64),
    OpenProgram,
    ToggleFullscreen,
    SelectMonitor(usize),
    RefreshMonitors,
    ToggleStandby,
    NewPlaylist,
    SelectPlaylist(i64),
    StartRename,
    CommitRename,
    DuplicatePlaylist,
    DeletePlaylist,
    ConfirmDeletePlaylist(i64),
    SelectItem(i64),
    RemoveItem,
    Reorder { from: usize, to: usize },
    SaveSettings {
        item_id: i64,
        advance: String,
        duration_secs: f64,
        transition: String,
        transition_secs: f64,
        show_logo: bool,
        show_ticker: bool,
    },
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn load_image(path: &Path) -> Result<egui::ColorImage, String> {
    let image = image::open(path).map_err(|e| format!("Could not read image: {e}"))?;
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

/// Aircue logo used as the window / taskbar icon.
pub fn app_icon() -> egui::IconData {
    let bytes: &[u8] = include_bytes!("../assets/aircue-icon-256.png");
    match image::load_from_memory(bytes) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            egui::IconData {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            }
        }
        Err(_) => egui::IconData::default(),
    }
}

pub fn run() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let auto_air = args.iter().any(|a| a == "--auto-air");
    let open_overlays = args.iter().any(|a| a == "--open-overlays");
    let open_program = args.iter().any(|a| a == "--open-program");
    let open = args.get(1).and_then(|arg| {
        if arg == "--open" {
            args.get(2).map(PathBuf::from)
        } else if !arg.starts_with('-') {
            Some(PathBuf::from(arg))
        } else {
            None
        }
    });
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([980.0, 640.0])
            .with_title("Aircue")
            .with_drag_and_drop(true)
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Aircue",
        options,
        Box::new(move |cc| {
            apply_theme(&cc.egui_ctx);
            Ok(Box::new(ShellApp::new_with_options(LaunchOptions {
                open,
                auto_air,
                open_overlays,
                open_program,
            })))
        }),
    )
}
