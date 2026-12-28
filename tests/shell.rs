use ceremony::ui::{layout_shell, REGIONS};
use egui::{pos2, Rect};

#[test]
fn four_regions_are_labeled() {
    let titles: Vec<_> = REGIONS.iter().map(|r| r.title).collect();
    assert_eq!(
        titles,
        ["Playlists", "Playlist items", "Preview", "Controls"]
    );
}

#[test]
fn empty_states_are_honest() {
    let messages: Vec<_> = REGIONS.iter().map(|r| r.empty_message).collect();
    assert!(messages.contains(&"No playlist yet"));
    assert!(messages.contains(&"No items yet"));
    assert!(messages.contains(&"Nothing to preview"));
}

#[test]
fn regions_stay_inside_the_body_and_do_not_overlap() {
    let body = Rect::from_min_max(pos2(0.0, 0.0), pos2(1100.0, 640.0));
    let layout = layout_shell(body);
    let rects = layout.regions();

    for rect in rects {
        assert!(rect.width() > 40.0, "region too narrow: {rect:?}");
        assert!(rect.height() > 40.0, "region too short: {rect:?}");
        assert!(body.contains_rect(rect), "region outside body: {rect:?}");
    }

    for i in 0..rects.len() {
        for j in (i + 1)..rects.len() {
            let overlap = rects[i].intersect(rects[j]);
            assert!(
                overlap.width() <= 0.0 || overlap.height() <= 0.0,
                "regions {i} and {j} overlap: {overlap:?}"
            );
        }
    }

    assert!(layout.playlists.right() < layout.items.left());
    assert!(layout.items.right() < layout.preview.left());
    assert!(layout.controls.top() > layout.preview.bottom());
    assert!((layout.controls.left() - body.left()).abs() < 0.5);
    assert!((layout.controls.right() - body.right()).abs() < 0.5);
}

#[test]
fn drawn_shell_contains_region_labels_and_open_video() {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1180.0, 740.0))),
        ..Default::default()
    };
    ceremony::ui::apply_theme(&ctx);
    let mut output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| ceremony::ui::draw_shell(ui));
    });
    output.textures_delta.clear();

    let mut text = String::new();
    for clipped in &output.shapes {
        collect_text(&clipped.shape, &mut text);
    }
    for label in [
        "Aircue",
        "Add media",
        "Playlists",
        "Playlist items",
        "Preview",
        "Controls",
        "No playlist yet",
        "Select a playlist",
        "Nothing to preview",
    ] {
        assert!(text.contains(label), "missing label {label:?} in {text:?}");
    }
}

fn collect_text(shape: &egui::Shape, out: &mut String) {
    match shape {
        egui::Shape::Text(text) => {
            out.push_str(&text.galley.text());
            out.push('\n');
        }
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text(shape, out);
            }
        }
        _ => {}
    }
}


#[test]
fn hovering_files_renders_drop_zone_prompt() {
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(1280.0, 800.0))),
        ..Default::default()
    };
    ceremony::ui::apply_theme(&ctx);
    let mut output = ctx.run_ui(input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let mut model = ceremony::ui::EditorModel {
                    status: String::new(),
                    player_error: None,
                    loaded_name: None,
                    state: ceremony::playback::PlaybackState::Empty,
                    position: 0.0,
                    duration: 0.0,
                    volume: 80.0,
                    texture: None,
                    outgoing_texture: None,
                    transition_draw: None,
                    seek_drag: None,
                    playlists: vec![ceremony::store::Playlist { id: 1, name: "Ceremony".into() }],
                    items: Vec::new(),
                    selected_playlist: Some(1),
                    selected_item: None,
                    on_air: false,
                    on_air_item_id: None,
                    next_item_id: None,
                    looping: false,
                    rename_buffer: String::new(),
                    renaming: false,
                    preview_kind: ceremony::app::PreviewKind::None,
                    selected_settings: None,
                    video_controls: false,
                    logo_texture: None,
                    logo_name: None,
                    logo_config: Default::default(),
                    ticker_config: Default::default(),
                    ticker_offset: 0.0,
                    ticker_presets: Vec::new(),
                    preset_name_buffer: String::new(),
                    overlays_open: false,
                    show_logo: false,
                    show_ticker: false,
                    program_open: false,
                    program_fullscreen: false,
                    monitors: ceremony::display::list_monitors(),
                    selected_monitor: 0,
                    standby: false,
                    stopped: false,
                    standby_texture: None,
                    standby_image_name: None,
                    slide_page: None,
                    hovering_files: true,
                };
                let _ = ceremony::ui::draw_editor(ui, &mut model);
            });
    });
    output.textures_delta.clear();

    let mut text = String::new();
    for clipped in &output.shapes {
        collect_text(&clipped.shape, &mut text);
    }
    assert!(
        text.contains("Drop media files to add to playlist"),
        "expected drop zone prompt in {text:?}"
    );
}
