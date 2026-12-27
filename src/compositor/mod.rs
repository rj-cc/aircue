//! Presentation compositor.
//!
//! Blends RGBA frames and drives live transitions (cut, fade through black,
//! and crossfade) with synchronized audio gain curves.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    Cut,
    FadeBlack,
    Crossfade,
}

impl Transition {
    pub fn parse(value: &str) -> Self {
        match value {
            "fade" => Transition::FadeBlack,
            "crossfade" => Transition::Crossfade,
            _ => Transition::Cut,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Transition::Cut => "Cut",
            Transition::FadeBlack => "Fade to black",
            Transition::Crossfade => "Crossfade",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Frame {
    pub fn solid(width: u32, height: u32, color: [u8; 4]) -> Self {
        let mut rgba = vec![0; width as usize * height as usize * 4];
        for px in rgba.chunks_exact_mut(4) {
            px.copy_from_slice(&color);
        }
        Self { width, height, rgba }
    }
}

/// Live transition state machine used by the editor preview and program output.
#[derive(Debug, Clone)]
pub struct ActiveTransition {
    pub transition: Transition,
    pub duration: f64,
    pub elapsed: f64,
    waiting_for_incoming: bool,
    wait_elapsed: f64,
}

impl ActiveTransition {
    /// Maximum time to wait for an incoming video deck to decode its first frame
    /// before starting the visual blend anyway.
    const MAX_INCOMING_WAIT_SECS: f64 = 0.35;

    pub fn new(transition: Transition, duration: f64, wait_for_incoming: bool) -> Self {
        let duration = if transition == Transition::Cut || duration <= 0.0 {
            0.0
        } else {
            duration
        };
        Self {
            transition,
            duration,
            elapsed: 0.0,
            waiting_for_incoming: wait_for_incoming && duration > 0.0,
            wait_elapsed: 0.0,
        }
    }

    pub fn mark_incoming_ready(&mut self) {
        self.waiting_for_incoming = false;
    }

    pub fn is_waiting(&self) -> bool {
        self.waiting_for_incoming
    }

    pub fn advance(&mut self, dt: f64) -> f32 {
        let dt = dt.max(0.0);
        if self.waiting_for_incoming {
            self.wait_elapsed += dt;
            if self.wait_elapsed >= Self::MAX_INCOMING_WAIT_SECS {
                self.waiting_for_incoming = false;
            } else {
                return 0.0;
            }
        }
        if self.duration <= 0.0 {
            self.elapsed = 1.0;
            return 1.0;
        }
        self.elapsed = (self.elapsed + dt).min(self.duration);
        self.progress()
    }

    pub fn progress(&self) -> f32 {
        if self.duration <= 0.0 {
            1.0
        } else {
            (self.elapsed / self.duration).clamp(0.0, 1.0) as f32
        }
    }

    pub fn is_done(&self) -> bool {
        !self.waiting_for_incoming && (self.duration <= 0.0 || self.elapsed >= self.duration)
    }

    pub fn audio_gains(&self) -> (f32, f32) {
        audio_gains(self.transition, self.progress())
    }
}

pub fn compose(from: &Frame, to: &Frame, transition: Transition, progress: f32) -> Frame {
    let progress = progress.clamp(0.0, 1.0);
    match transition {
        Transition::Cut => {
            if progress < 1.0 {
                from.clone()
            } else {
                to.clone()
            }
        }
        Transition::Crossfade => mix(from, to, progress),
        Transition::FadeBlack => {
            if progress < 0.5 {
                let black = Frame::solid(from.width, from.height, [0, 0, 0, 255]);
                mix(from, &black, progress * 2.0)
            } else {
                let black = Frame::solid(to.width, to.height, [0, 0, 0, 255]);
                mix(&black, to, (progress - 0.5) * 2.0)
            }
        }
    }
}

fn mix(a: &Frame, b: &Frame, t: f32) -> Frame {
    let width = b.width.max(1);
    let height = b.height.max(1);
    let mut rgba = vec![0; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let pa = sample(a, x, y, width, height);
            let pb = sample(b, x, y, width, height);
            let i = ((y * width + x) * 4) as usize;
            for c in 0..4 {
                rgba[i + c] = (pa[c] as f32 * (1.0 - t) + pb[c] as f32 * t).round() as u8;
            }
        }
    }
    Frame { width, height, rgba }
}

fn sample(frame: &Frame, x: u32, y: u32, width: u32, height: u32) -> [u8; 4] {
    if frame.width == 0 || frame.height == 0 || frame.rgba.len() < 4 {
        return [0, 0, 0, 255];
    }
    let sx = (x as u64 * frame.width as u64 / width as u64) as u32;
    let sy = (y as u64 * frame.height as u64 / height as u64) as u32;
    let i = ((sy.min(frame.height - 1) * frame.width + sx.min(frame.width - 1)) * 4) as usize;
    if i + 3 >= frame.rgba.len() {
        return [0, 0, 0, 255];
    }
    [
        frame.rgba[i],
        frame.rgba[i + 1],
        frame.rgba[i + 2],
        frame.rgba[i + 3],
    ]
}

/// Audio gain for the outgoing and incoming sources during a transition.
pub fn audio_gains(transition: Transition, progress: f32) -> (f32, f32) {
    let progress = progress.clamp(0.0, 1.0);
    match transition {
        Transition::Cut => {
            if progress < 1.0 {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            }
        }
        Transition::Crossfade => (1.0 - progress, progress),
        Transition::FadeBlack => {
            if progress < 0.5 {
                (1.0 - progress * 2.0, 0.0)
            } else {
                (0.0, (progress - 0.5) * 2.0)
            }
        }
    }
}
