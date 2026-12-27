use std::path::PathBuf;

use ceremony::slides::render_media;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("testdata").join(name)
}

#[test]
fn renders_widescreen_pdf_pages() {
    let deck = render_media(&fixture("compatibility_widescreen.pdf")).expect("render pdf");
    assert_eq!(deck.slides.len(), 3, "expected 3 pages");
    let first = &deck.slides[0];
    assert!(first.width > first.height, "widescreen page should be wider than tall: {}x{}", first.width, first.height);
    let dark = first.rgba.chunks(4).filter(|px| px[0] < 80 && px[2] > 60).count();
    assert!(dark > 200, "expected visible page content, dark-blue pixels {dark}");
}

#[test]
fn renders_portrait_pdf_with_different_dimensions() {
    let deck = render_media(&fixture("compatibility_portrait.pdf")).expect("render portrait");
    assert_eq!(deck.slides.len(), 1);
    let slide = &deck.slides[0];
    assert!(slide.height > slide.width, "portrait page should be taller: {}x{}", slide.width, slide.height);
}

#[test]
fn pptx_is_reported_as_unsupported() {
    let err = render_media(&fixture("compatibility_widescreen.pptx")).unwrap_err();
    assert!(err.contains("not supported") && err.contains("PDF"), "{err}");
}

#[test]
fn missing_pdf_is_an_error() {
    let err = render_media(PathBuf::from("/tmp/aircue-missing.pdf").as_path()).unwrap_err();
    assert!(err.contains("Could not read PDF"), "{err}");
}
