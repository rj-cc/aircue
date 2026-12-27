//! Mixed-media rundown engine.
//!
//! Decides which item is current and when to advance. It does not decode media.

use crate::store::{MediaKind, PlaylistItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advance {
    Stay,
    Next,
    Finished,
}

#[derive(Debug, Clone)]
pub struct RundownEngine {
    pub items: Vec<PlaylistItem>,
    pub index: usize,
    pub slide_index: usize,
    pub slide_count: usize,
    pub elapsed: f64,
    pub playing: bool,
    pub looping: bool,
    pub on_air: bool,
}

impl RundownEngine {
    pub fn new(items: Vec<PlaylistItem>) -> Self {
        Self {
            items,
            index: 0,
            slide_index: 0,
            slide_count: 1,
            elapsed: 0.0,
            playing: false,
            looping: false,
            on_air: false,
        }
    }

    pub fn current(&self) -> Option<&PlaylistItem> {
        self.items.get(self.index)
    }

    pub fn next_item(&self) -> Option<&PlaylistItem> {
        self.items.get(self.index + 1).or_else(|| {
            if self.looping {
                self.items.first()
            } else {
                None
            }
        })
    }

    pub fn start(&mut self) {
        if !self.items.is_empty() {
            self.playing = true;
            self.on_air = true;
            self.elapsed = 0.0;
        }
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.on_air = false;
        self.elapsed = 0.0;
        self.slide_index = 0;
    }

    pub fn set_slide_count(&mut self, count: usize) {
        self.slide_count = count.max(1);
        if self.slide_index >= self.slide_count {
            self.slide_index = self.slide_count - 1;
        }
    }

    pub fn next(&mut self) -> Advance {
        if self.items.is_empty() {
            return Advance::Finished;
        }
        if self.is_slide_item() && self.slide_index + 1 < self.slide_count {
            self.slide_index += 1;
            self.elapsed = 0.0;
            return Advance::Stay;
        }
        if self.index + 1 < self.items.len() {
            self.index += 1;
            self.slide_index = 0;
            self.slide_count = 1;
            self.elapsed = 0.0;
            Advance::Next
        } else if self.looping {
            self.index = 0;
            self.slide_index = 0;
            self.slide_count = 1;
            self.elapsed = 0.0;
            Advance::Next
        } else {
            self.playing = false;
            Advance::Finished
        }
    }

    pub fn previous(&mut self) -> Advance {
        if self.items.is_empty() {
            return Advance::Stay;
        }
        if self.is_slide_item() && self.slide_index > 0 {
            self.slide_index -= 1;
            self.elapsed = 0.0;
            return Advance::Stay;
        }
        if self.elapsed > 3.0 && self.current().map(|i| i.kind == MediaKind::Video).unwrap_or(false) {
            self.elapsed = 0.0;
            return Advance::Stay;
        }
        if self.index > 0 {
            self.index -= 1;
            self.slide_index = 0;
            self.elapsed = 0.0;
            Advance::Next
        } else {
            self.elapsed = 0.0;
            Advance::Stay
        }
    }

    pub fn video_ended(&mut self) -> Advance {
        let auto = self
            .current()
            .map(|item| item.advance != "manual")
            .unwrap_or(false);
        if auto && self.playing {
            self.next()
        } else {
            Advance::Stay
        }
    }

    pub fn tick(&mut self, dt: f64) -> Advance {
        if !self.playing {
            return Advance::Stay;
        }
        let Some(item) = self.current().cloned() else {
            return Advance::Stay;
        };
        if item.kind == MediaKind::Video {
            self.elapsed += dt;
            return Advance::Stay;
        }
        if item.advance == "manual" {
            return Advance::Stay;
        }
        self.elapsed += dt;
        if self.elapsed >= item.duration_secs.max(0.5) {
            self.next()
        } else {
            Advance::Stay
        }
    }

    fn is_slide_item(&self) -> bool {
        self.current()
            .map(|item| item.kind == MediaKind::Pdf)
            .unwrap_or(false)
    }
}
