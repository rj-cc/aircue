//! Logo and ticker overlays. They are drawn on top of a frame and never
//! modify the source media.

use crate::compositor::Frame;

#[derive(Debug, Clone)]
pub struct Logo {
    pub image: Frame,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub fn apply_logo(base: &mut Frame, logo: &Logo) {
    if logo.width == 0 || logo.height == 0 || logo.image.width == 0 || logo.image.height == 0 {
        return;
    }
    for y in 0..logo.height {
        for x in 0..logo.width {
            let dx = logo.x + x;
            let dy = logo.y + y;
            if dx >= base.width || dy >= base.height {
                continue;
            }
            let sx = x * logo.image.width / logo.width;
            let sy = y * logo.image.height / logo.height;
            let si = ((sy * logo.image.width + sx) * 4) as usize;
            let di = ((dy * base.width + dx) * 4) as usize;
            if si + 3 >= logo.image.rgba.len() || di + 3 >= base.rgba.len() {
                continue;
            }
            let alpha = logo.image.rgba[si + 3] as f32 / 255.0;
            for c in 0..3 {
                let src = logo.image.rgba[si + c] as f32;
                let dst = base.rgba[di + c] as f32;
                base.rgba[di + c] = (src * alpha + dst * (1.0 - alpha)).round() as u8;
            }
            base.rgba[di + 3] = 255;
        }
    }
}

#[derive(Debug, Clone)]
pub struct Ticker {
    pub text: String,
    pub y: u32,
    pub height: u32,
    pub offset: i32,
    pub background: [u8; 4],
    pub foreground: [u8; 4],
}

pub fn apply_ticker(base: &mut Frame, ticker: &Ticker) {
    if ticker.height == 0 || base.width == 0 {
        return;
    }
    let y0 = ticker.y.min(base.height);
    let y1 = (ticker.y + ticker.height).min(base.height);
    for y in y0..y1 {
        for x in 0..base.width {
            let i = ((y * base.width + x) * 4) as usize;
            let alpha = ticker.background[3] as f32 / 255.0;
            for c in 0..3 {
                let src = ticker.background[c] as f32;
                let dst = base.rgba[i + c] as f32;
                base.rgba[i + c] = (src * alpha + dst * (1.0 - alpha)).round() as u8;
            }
        }
    }
    // Block letters: each character is a 5x7 cell scaled into the ticker band.
    let scale = (ticker.height / 10).max(1);
    let cell_w = 6 * scale;
    let mut cursor = base.width as i32 - ticker.offset;
    for ch in ticker.text.chars() {
        draw_char(base, ch, cursor, y0 + scale, scale, ticker.foreground);
        cursor += cell_w as i32;
    }
}

fn draw_char(base: &mut Frame, ch: char, x: i32, y: u32, scale: u32, color: [u8; 4]) {
    let glyph = glyph(ch);
    for row in 0..7 {
        for col in 0..5 {
            if glyph[row] & (1 << (4 - col)) == 0 {
                continue;
            }
            for oy in 0..scale {
                for ox in 0..scale {
                    let dx = x + (col * scale + ox) as i32;
                    let dy = y + row as u32 * scale + oy;
                    if dx < 0 || dy >= base.height || dx as u32 >= base.width {
                        continue;
                    }
                    let i = ((dy * base.width + dx as u32) * 4) as usize;
                    base.rgba[i] = color[0];
                    base.rgba[i + 1] = color[1];
                    base.rgba[i + 2] = color[2];
                    base.rgba[i + 3] = 255;
                }
            }
        }
    }
}

fn glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x01, 0x01, 0x01, 0x01, 0x11, 0x11, 0x0E],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ' ' => [0x00; 7],
        _ => [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F],
    }
}


pub fn apply_logo_with_opacity(base: &mut Frame, logo: &Logo, opacity: f32) {
    let opacity = opacity.clamp(0.0, 1.0);
    if opacity <= 0.0 || logo.width == 0 || logo.height == 0 || logo.image.width == 0 || logo.image.height == 0 {
        return;
    }
    for y in 0..logo.height {
        for x in 0..logo.width {
            let dx = logo.x + x;
            let dy = logo.y + y;
            if dx >= base.width || dy >= base.height {
                continue;
            }
            let sx = x * logo.image.width / logo.width;
            let sy = y * logo.image.height / logo.height;
            let si = ((sy * logo.image.width + sx) * 4) as usize;
            let di = ((dy * base.width + dx) * 4) as usize;
            if si + 3 >= logo.image.rgba.len() || di + 3 >= base.rgba.len() {
                continue;
            }
            let alpha = (logo.image.rgba[si + 3] as f32 / 255.0) * opacity;
            for c in 0..3 {
                let src = logo.image.rgba[si + c] as f32;
                let dst = base.rgba[di + c] as f32;
                base.rgba[di + c] = (src * alpha + dst * (1.0 - alpha)).round() as u8;
            }
            base.rgba[di + 3] = 255;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl LogoPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            LogoPosition::TopLeft => "top-left",
            LogoPosition::TopRight => "top-right",
            LogoPosition::BottomLeft => "bottom-left",
            LogoPosition::BottomRight => "bottom-right",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "top-left" => LogoPosition::TopLeft,
            "bottom-left" => LogoPosition::BottomLeft,
            "bottom-right" => LogoPosition::BottomRight,
            _ => LogoPosition::TopRight,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LogoPosition::TopLeft => "Top left",
            LogoPosition::TopRight => "Top right",
            LogoPosition::BottomLeft => "Bottom left",
            LogoPosition::BottomRight => "Bottom right",
        }
    }

    pub const ALL: [LogoPosition; 4] = [
        LogoPosition::TopLeft,
        LogoPosition::TopRight,
        LogoPosition::BottomLeft,
        LogoPosition::BottomRight,
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogoConfig {
    pub position: LogoPosition,
    pub size_pct: f32,
    pub opacity: f32,
    pub margin: f32,
}

impl Default for LogoConfig {
    fn default() -> Self {
        Self {
            position: LogoPosition::TopRight,
            size_pct: 14.0,
            opacity: 1.0,
            margin: 18.0,
        }
    }
}

impl LogoConfig {
    pub fn placement(&self, stage_w: f32, stage_h: f32, img_w: f32, img_h: f32) -> (f32, f32, f32, f32) {
        let pct = (self.size_pct / 100.0).clamp(0.04, 0.45);
        let w = (stage_w * pct).clamp(32.0, stage_w * 0.5);
        let h = (img_h * (w / img_w.max(1.0))).min(stage_h * 0.5);
        let m = self.margin.clamp(0.0, 120.0);
        let (x, y) = match self.position {
            LogoPosition::TopLeft => (m, m),
            LogoPosition::TopRight => ((stage_w - w - m).max(0.0), m),
            LogoPosition::BottomLeft => (m, (stage_h - h - m).max(0.0)),
            LogoPosition::BottomRight => ((stage_w - w - m).max(0.0), (stage_h - h - m).max(0.0)),
        };
        (x, y, w, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickerPosition {
    Bottom,
    Top,
}

impl TickerPosition {
    pub fn as_str(self) -> &'static str {
        match self {
            TickerPosition::Bottom => "bottom",
            TickerPosition::Top => "top",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "top" => TickerPosition::Top,
            _ => TickerPosition::Bottom,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TickerPosition::Bottom => "Bottom",
            TickerPosition::Top => "Top",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickerDirection {
    Left,
    Right,
}

impl TickerDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            TickerDirection::Left => "left",
            TickerDirection::Right => "right",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "right" => TickerDirection::Right,
            _ => TickerDirection::Left,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TickerDirection::Left => "Right to left",
            TickerDirection::Right => "Left to right",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TickerFont {
    Proportional,
    Monospace,
}

impl TickerFont {
    pub fn as_str(self) -> &'static str {
        match self {
            TickerFont::Proportional => "sans",
            TickerFont::Monospace => "mono",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "mono" => TickerFont::Monospace,
            _ => TickerFont::Proportional,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TickerFont::Proportional => "Sans-serif",
            TickerFont::Monospace => "Monospace",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TickerConfig {
    pub text: String,
    pub position: TickerPosition,
    pub direction: TickerDirection,
    pub speed: f32,
    pub font: TickerFont,
    pub font_size: f32,
    pub bg_rgb: [u8; 3],
    pub bg_opacity: f32,
    pub fg_rgb: [u8; 3],
}

impl Default for TickerConfig {
    fn default() -> Self {
        Self {
            text: "Welcome to Aircue — Live Playout".into(),
            position: TickerPosition::Bottom,
            direction: TickerDirection::Left,
            speed: 70.0,
            font: TickerFont::Proportional,
            font_size: 20.0,
            bg_rgb: [8, 28, 64],
            bg_opacity: 0.86,
            fg_rgb: [226, 238, 255],
        }
    }
}

impl TickerConfig {
    pub fn scroll_x(&self, band_left: f32, band_width: f32, text_width: f32, offset: f32) -> f32 {
        let span = (band_width + text_width + 48.0).max(1.0);
        let pos = offset.rem_euclid(span);
        match self.direction {
            TickerDirection::Left => band_left + band_width - pos,
            TickerDirection::Right => band_left - text_width + pos,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TickerPreset {
    pub id: i64,
    pub name: String,
    pub config: TickerConfig,
}

pub fn format_rgb(rgb: [u8; 3]) -> String {
    format!("{},{},{}", rgb[0], rgb[1], rgb[2])
}

pub fn parse_rgb(s: &str, default: [u8; 3]) -> [u8; 3] {
    let parts: Vec<u8> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    if parts.len() == 3 {
        [parts[0], parts[1], parts[2]]
    } else {
        default
    }
}
