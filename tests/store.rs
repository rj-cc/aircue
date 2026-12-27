use std::fs;
use std::path::PathBuf;

use ceremony::store::{kind_for_path, MediaKind, Store};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

#[test]
fn classifies_supported_media() {
    assert_eq!(kind_for_path(PathBuf::from("a.mp4").as_path()), MediaKind::Video);
    assert_eq!(kind_for_path(PathBuf::from("a.PNG").as_path()), MediaKind::Image);
    // PPTX is no longer supported.
    assert_eq!(kind_for_path(PathBuf::from("a.pptx").as_path()), MediaKind::Other);
    assert!(!ceremony::store::is_supported_media(PathBuf::from("a.pptx").as_path()));
    assert_eq!(kind_for_path(PathBuf::from("a.pdf").as_path()), MediaKind::Pdf);
}

#[test]
fn playlist_crud_duplicate_and_order_survive_reopen() {
    let dir = std::env::temp_dir().join(format!("ceremony-store-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let db = dir.join("procession.sqlite");
    let video = fixture("sample.mp4");
    let image = dir.join("slide.png");
    fs::write(&image, b"not-an-image-but-a-file").unwrap();

    let playlist_id;
    {
        let store = Store::open(&db).unwrap();
        playlist_id = store.create_playlist("Ceremony").unwrap();
        store.rename_playlist(playlist_id, "Opening").unwrap();
        store.add_item(playlist_id, &video).unwrap();
        let image_id = store.add_item(playlist_id, &image).unwrap();
        store.add_item(playlist_id, &video).unwrap();
        store.move_item(image_id, 1).unwrap();
        let items = store.items(playlist_id).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].kind, MediaKind::Video);
        assert_eq!(items[2].kind, MediaKind::Image);

        let copy = store.duplicate_playlist(playlist_id).unwrap();
        let copied = store.playlist(copy).unwrap().unwrap();
        assert_eq!(copied.name, "Opening copy");
        assert_eq!(store.items(copy).unwrap().len(), 3);

        let doomed = store.create_playlist("Temp").unwrap();
        store.delete_playlist(doomed).unwrap();
        assert!(store.playlist(doomed).unwrap().is_none());
    }

    let store = Store::open(&db).unwrap();
    let playlists = store.playlists().unwrap();
    assert!(playlists.iter().any(|p| p.name == "Opening"));
    assert!(playlists.iter().any(|p| p.name == "Opening copy"));
    assert!(!playlists.iter().any(|p| p.name == "Temp"));
    let items = store.items(playlist_id).unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[2].path, image);
    assert_eq!(items[0].path, video, "media path must stay the original file");

    fs::remove_file(&image).unwrap();
    let items = store.items(playlist_id).unwrap();
    assert_eq!(items.len(), 3, "missing media must not delete the playlist entry");
    assert!(items[2].missing());
    assert!(!items[0].missing());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_unsupported_files_and_empty_names() {
    let store = Store::open_in_memory().unwrap();
    assert!(store.create_playlist("   ").is_err());
    let id = store.create_playlist("Show").unwrap();
    let err = store.add_item(id, PathBuf::from("notes.txt").as_path()).unwrap_err();
    assert!(err.contains("Unsupported"), "{err}");
}

#[test]
fn legacy_pptx_rows_stay_and_are_marked_unsupported() {
    let dir = std::env::temp_dir().join(format!("ceremony-legacy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let db = dir.join("legacy.sqlite");
    let deck = dir.join("Opening Prayer.pptx");
    fs::write(&deck, b"legacy pptx").unwrap();
    let playlist_id;
    {
        let store = Store::open(&db).unwrap();
        playlist_id = store.create_playlist("Legacy").unwrap();
        assert!(store.add_item(playlist_id, &deck).is_err(), "new PPTX files must be rejected");
    }
    {
        // Simulate a row saved by an earlier version that supported PPTX.
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute(
            "INSERT INTO playlist_items (playlist_id, position, path, kind, title) VALUES (?1, 0, ?2, 'pptx', 'Opening Prayer')",
            rusqlite::params![playlist_id, deck.to_string_lossy()],
        ).unwrap();
    }
    let store = Store::open(&db).unwrap();
    let items = store.items(playlist_id).unwrap();
    assert_eq!(items.len(), 1, "legacy row must not be deleted");
    assert_eq!(items[0].kind, MediaKind::Pptx);
    assert!(items[0].unsupported());
    assert!(!items[0].missing());
}

#[test]
fn reorder_by_drag_persists_after_reopen() {
    let dir = std::env::temp_dir().join(format!("ceremony-reorder-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let db = dir.join("reorder.sqlite");
    let video = fixture("sample.mp4");
    let playlist_id;
    let mut ids = Vec::new();
    {
        let store = Store::open(&db).unwrap();
        playlist_id = store.create_playlist("Order").unwrap();
        for _ in 0..4 {
            ids.push(store.add_item(playlist_id, &video).unwrap());
        }
        // Drag the last row to the top.
        store.reorder_item(playlist_id, 3, 0).unwrap();
        let order: Vec<i64> = store.items(playlist_id).unwrap().iter().map(|i| i.id).collect();
        assert_eq!(order, vec![ids[3], ids[0], ids[1], ids[2]]);
        // Drag the first row down to the third slot.
        store.reorder_item(playlist_id, 0, 2).unwrap();
    }
    let store = Store::open(&db).unwrap();
    let order: Vec<i64> = store.items(playlist_id).unwrap().iter().map(|i| i.id).collect();
    assert_eq!(order, vec![ids[0], ids[1], ids[3], ids[2]]);
}
