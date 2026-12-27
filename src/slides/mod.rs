//! Static PDF page rendering.
//!
//! PDF pages are rasterized by the pure-Rust hayro renderer. PowerPoint
//! (.pptx) files are not supported; export them to PDF first.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::{render, RenderCache, RenderSettings};

#[derive(Clone, Debug)]
pub struct SlideImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct SlideDeck {
    pub slides: Vec<SlideImage>,
    pub source: PathBuf,
}

pub fn render_media(path: &Path) -> Result<SlideDeck, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => render_pdf_file(path),
        "pptx" | "ppt" => Err(format!(
            "PowerPoint files are not supported. Export {} to PDF and add the PDF instead.",
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string())
        )),
        _ => Err(format!("Not a PDF: {}", path.display())),
    }
}

fn render_pdf_file(path: &Path) -> Result<SlideDeck, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Could not read PDF: {e}"))?;
    let pdf = Pdf::new(Arc::new(bytes)).map_err(|e| format!("Could not open PDF: {e:?}"))?;
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let mut slides = Vec::new();
    for page in pdf.pages().iter() {
        let pixmap = render(
            page,
            &cache,
            &interpreter,
            &settings,
            &hayro::PixmapSettings {
                x_scale: 1.4,
                y_scale: 1.4,
                bg_color: hayro::vello_cpu::color::palette::css::WHITE,
            },
        );
        let width = pixmap.width() as u32;
        let height = pixmap.height() as u32;
        let rgba = pixmap.data_as_u8_slice().to_vec();
        slides.push(SlideImage {
            width,
            height,
            rgba,
        });
    }
    if slides.is_empty() {
        return Err("The document has no pages".into());
    }
    Ok(SlideDeck {
        slides,
        source: path.to_path_buf(),
    })
}
