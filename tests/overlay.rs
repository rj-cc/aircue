use ceremony::compositor::Frame;
use ceremony::overlay::{apply_logo, apply_ticker, Logo, Ticker};

#[test]
fn logo_respects_transparency_and_leaves_source_elsewhere() {
    let mut base = Frame::solid(8, 8, [10, 20, 30, 255]);
    let mut logo_img = Frame::solid(2, 2, [200, 0, 0, 255]);
    logo_img.rgba[3] = 0; // first pixel transparent
    let logo = Logo { image: logo_img, x: 1, y: 1, width: 2, height: 2 };
    apply_logo(&mut base, &logo);
    let first = ((1 * 8 + 1) * 4) as usize;
    assert_eq!(&base.rgba[first..first + 3], &[10, 20, 30]);
    let second = ((1 * 8 + 2) * 4) as usize;
    assert_eq!(&base.rgba[second..second + 3], &[200, 0, 0]);
    assert_eq!(&base.rgba[0..3], &[10, 20, 30]);
}

#[test]
fn ticker_draws_band_and_text_pixels() {
    let mut base = Frame::solid(80, 40, [0, 0, 0, 255]);
    apply_ticker(&mut base, &Ticker {
        text: "AIRCUE".into(),
        y: 28,
        height: 12,
        offset: 70,
        background: [0, 40, 90, 220],
        foreground: [230, 240, 255, 255],
    });
    let band = ((30 * 80 + 2) * 4) as usize;
    assert!(base.rgba[band + 2] > 40, "ticker band should be blue");
    let bright = base.rgba.chunks(4).filter(|px| px[0] > 180 && px[1] > 180).count();
    assert!(bright > 5, "ticker text should paint bright pixels, got {bright}");
    assert_eq!(&base.rgba[0..3], &[0, 0, 0]);
}


#[test]
fn logo_opacity_and_placement_work() {
    use ceremony::overlay::{apply_logo_with_opacity, LogoConfig, LogoPosition};
    let mut base = Frame::solid(8, 8, [0, 0, 0, 255]);
    let logo_img = Frame::solid(2, 2, [200, 100, 0, 255]);
    let logo = Logo { image: logo_img, x: 0, y: 0, width: 2, height: 2 };
    apply_logo_with_opacity(&mut base, &logo, 0.5);
    assert!((base.rgba[0] as i32 - 100).abs() <= 1);
    assert!((base.rgba[1] as i32 - 50).abs() <= 1);

    let cfg = LogoConfig { position: LogoPosition::BottomLeft, size_pct: 20.0, opacity: 0.8, margin: 10.0 };
    let (x, y, w, h) = cfg.placement(1000.0, 500.0, 200.0, 100.0);
    assert!((x - 10.0).abs() < 0.1);
    assert!((w - 200.0).abs() < 0.1);
    assert!((h - 100.0).abs() < 0.1);
    assert!((y - 390.0).abs() < 0.1);
}

#[test]
fn ticker_direction_and_presets_persist_in_sqlite() {
    use ceremony::overlay::{TickerConfig, TickerDirection, TickerFont, TickerPosition};
    use ceremony::store::Store;

    let cfg = TickerConfig {
        text: "Breaking News".into(),
        position: TickerPosition::Top,
        direction: TickerDirection::Right,
        speed: 110.0,
        font: TickerFont::Monospace,
        font_size: 24.0,
        bg_rgb: [120, 20, 30],
        bg_opacity: 0.9,
        fg_rgb: [255, 255, 255],
    };
    let x0 = cfg.scroll_x(0.0, 600.0, 100.0, 0.0);
    let x1 = cfg.scroll_x(0.0, 600.0, 100.0, 50.0);
    assert!(x1 > x0, "Right direction should move text rightward: {x0} -> {x1}");

    let store = Store::open_in_memory().expect("db");
    let id = store.save_ticker_preset("News Crawl", &cfg).expect("save preset");
    let presets = store.ticker_presets().expect("list presets");
    assert_eq!(presets.len(), 1);
    assert_eq!(presets[0].id, id);
    assert_eq!(presets[0].name, "News Crawl");
    assert_eq!(presets[0].config, cfg);

    store.delete_ticker_preset(id).expect("delete preset");
    assert!(store.ticker_presets().expect("list").is_empty());
}
