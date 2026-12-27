//! Aircue desktop shell (Phase 1).
//!
//! Later modules — playback, playlist storage, slide rendering, compositor —
//! are intentionally absent. See docs/architecture.md.

pub mod app;
pub mod overlay;
pub mod compositor;
pub mod display;
pub mod engine;
pub mod playback;
pub mod slides;
pub mod store;
pub mod ui;

pub use app::ShellApp;
pub use ui::{Region, ShellLayout, REGIONS};
