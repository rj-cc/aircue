use std::path::PathBuf;

use ceremony::engine::{Advance, RundownEngine};
use ceremony::store::{MediaKind, PlaylistItem};

fn item(id: i64, kind: MediaKind, advance: &str, duration: f64) -> PlaylistItem {
    PlaylistItem {
        id,
        playlist_id: 1,
        position: id,
        path: PathBuf::from(format!("/tmp/item-{id}")),
        kind,
        title: format!("Item {id}"),
        advance: advance.into(),
        duration_secs: duration,
        transition: "cut".into(),
        transition_secs: 0.5,
        show_logo: true,
        show_ticker: false,
    }
}

#[test]
fn automatic_image_advances_after_duration() {
    let mut engine = RundownEngine::new(vec![
        item(1, MediaKind::Image, "auto", 2.0),
        item(2, MediaKind::Video, "auto", 8.0),
    ]);
    engine.start();
    assert_eq!(engine.tick(1.0), Advance::Stay);
    assert_eq!(engine.tick(1.1), Advance::Next);
    assert_eq!(engine.current().unwrap().id, 2);
    assert_eq!(engine.next_item().map(|i| i.id), None);
}

#[test]
fn manual_slide_does_not_advance_on_timer() {
    let mut engine = RundownEngine::new(vec![
        item(1, MediaKind::Pdf, "manual", 1.0),
        item(2, MediaKind::Image, "auto", 1.0),
    ]);
    engine.start();
    engine.set_slide_count(2);
    assert_eq!(engine.tick(5.0), Advance::Stay);
    assert_eq!(engine.current().unwrap().id, 1);
    assert_eq!(engine.next(), Advance::Stay);
    assert_eq!(engine.slide_index, 1);
    assert_eq!(engine.next(), Advance::Next);
    assert_eq!(engine.current().unwrap().id, 2);
}

#[test]
fn video_end_advances_only_in_automatic_mode() {
    let mut engine = RundownEngine::new(vec![
        item(1, MediaKind::Video, "auto", 8.0),
        item(2, MediaKind::Pdf, "manual", 4.0),
        item(3, MediaKind::Image, "auto", 2.0),
    ]);
    engine.start();
    assert_eq!(engine.video_ended(), Advance::Next);
    assert_eq!(engine.current().unwrap().id, 2);

    let mut manual = RundownEngine::new(vec![
        item(1, MediaKind::Video, "manual", 8.0),
        item(2, MediaKind::Image, "auto", 2.0),
    ]);
    manual.start();
    assert_eq!(manual.video_ended(), Advance::Stay);
    assert_eq!(manual.current().unwrap().id, 1);
}

#[test]
fn loop_returns_to_first_item() {
    let mut engine = RundownEngine::new(vec![
        item(1, MediaKind::Image, "auto", 1.0),
        item(2, MediaKind::Image, "auto", 1.0),
    ]);
    engine.looping = true;
    engine.start();
    engine.next();
    assert_eq!(engine.next(), Advance::Next);
    assert_eq!(engine.current().unwrap().id, 1);
}
