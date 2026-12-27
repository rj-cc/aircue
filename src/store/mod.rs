//! SQLite persistence for playlists.
//!
//! Playlist items store the original media path. Missing files stay in the
//! playlist and are reported as missing; they are never deleted automatically.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Video,
    Image,
    Pptx,
    Pdf,
    Other,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MediaKind::Video => "video",
            MediaKind::Image => "image",
            MediaKind::Pptx => "pptx",
            MediaKind::Pdf => "pdf",
            MediaKind::Other => "other",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "video" => MediaKind::Video,
            "image" => MediaKind::Image,
            "pptx" => MediaKind::Pptx,
            "pdf" => MediaKind::Pdf,
            _ => MediaKind::Other,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            MediaKind::Video => "Video",
            MediaKind::Image => "Image",
            MediaKind::Pptx => "PPTX (unsupported)",
            MediaKind::Pdf => "PDF",
            MediaKind::Other => "File",
        }
    }
}

pub fn kind_for_path(path: &Path) -> MediaKind {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "mpg" | "mpeg" | "ts") => {
            MediaKind::Video
        }
        Some("png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp") => MediaKind::Image,
        // PPTX is no longer supported; PowerPoint decks should be exported to PDF.
        Some("pdf") => MediaKind::Pdf,
        _ => MediaKind::Other,
    }
}

pub fn is_supported_media(path: &Path) -> bool {
    kind_for_path(path) != MediaKind::Other
}

#[derive(Debug, Clone, PartialEq)]
pub struct Playlist {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItem {
    pub id: i64,
    pub playlist_id: i64,
    pub position: i64,
    pub path: PathBuf,
    pub kind: MediaKind,
    pub title: String,
    pub advance: String,
    pub duration_secs: f64,
    pub transition: String,
    pub transition_secs: f64,
    pub show_logo: bool,
    pub show_ticker: bool,
}

impl PlaylistItem {
    pub fn missing(&self) -> bool {
        !self.path.is_file()
    }

    /// Rows saved by earlier versions that point at a PowerPoint file.
    /// They stay in the playlist and are shown as unsupported.
    pub fn unsupported(&self) -> bool {
        self.kind == MediaKind::Pptx
            || self
                .path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("pptx") || e.eq_ignore_ascii_case("ppt"))
                .unwrap_or(false)
            || self.kind == MediaKind::Other
    }
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "
                PRAGMA foreign_keys = ON;
                CREATE TABLE IF NOT EXISTS playlists (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    name TEXT NOT NULL,
                    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
                    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
                );
                CREATE TABLE IF NOT EXISTS playlist_items (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                    position INTEGER NOT NULL,
                    path TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    title TEXT NOT NULL,
                    advance TEXT NOT NULL DEFAULT 'auto',
                    duration_secs REAL NOT NULL DEFAULT 8.0,
                    transition TEXT NOT NULL DEFAULT 'cut',
                    transition_secs REAL NOT NULL DEFAULT 0.6,
                    show_logo INTEGER NOT NULL DEFAULT 1,
                    show_ticker INTEGER NOT NULL DEFAULT 0
                );
                CREATE TABLE IF NOT EXISTS preferences (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS ticker_presets (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                text TEXT NOT NULL,
                position TEXT NOT NULL DEFAULT 'bottom',
                direction TEXT NOT NULL DEFAULT 'left',
                speed REAL NOT NULL DEFAULT 70.0,
                font TEXT NOT NULL DEFAULT 'sans',
                font_size REAL NOT NULL DEFAULT 20.0,
                bg_rgb TEXT NOT NULL DEFAULT '8,28,64',
                bg_opacity REAL NOT NULL DEFAULT 0.86,
                fg_rgb TEXT NOT NULL DEFAULT '226,238,255'
            );
                ",
            )
            .map_err(|e| e.to_string())
    }

    pub fn create_playlist(&self, name: &str) -> Result<i64, String> {
        let name = clean_name(name)?;
        self.conn
            .execute("INSERT INTO playlists (name) VALUES (?1)", params![name])
            .map_err(|e| e.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<(), String> {
        let name = clean_name(name)?;
        let changed = self
            .conn
            .execute(
                "UPDATE playlists SET name = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
                params![name, id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            Err("Playlist not found".into())
        } else {
            Ok(())
        }
    }

    pub fn delete_playlist(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn duplicate_playlist(&self, id: i64) -> Result<i64, String> {
        let source = self
            .playlist(id)?
            .ok_or_else(|| "Playlist not found".to_string())?;
        let new_id = self.create_playlist(&format!("{} copy", source.name))?;
        let items = self.items(id)?;
        for item in items {
            let added = self.add_item(new_id, &item.path)?;
            self.conn
                .execute(
                    "UPDATE playlist_items SET advance = ?1, duration_secs = ?2, transition = ?3,
                     transition_secs = ?4, show_logo = ?5, show_ticker = ?6, title = ?7 WHERE id = ?8",
                    params![
                        item.advance,
                        item.duration_secs,
                        item.transition,
                        item.transition_secs,
                        item.show_logo as i64,
                        item.show_ticker as i64,
                        item.title,
                        added
                    ],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(new_id)
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM playlists ORDER BY name COLLATE NOCASE, id")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Playlist {
                    id: row.get(0)?,
                    name: row.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn playlist(&self, id: i64) -> Result<Option<Playlist>, String> {
        self.conn
            .query_row(
                "SELECT id, name FROM playlists WHERE id = ?1",
                params![id],
                |row| {
                    Ok(Playlist {
                        id: row.get(0)?,
                        name: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn add_item(&self, playlist_id: i64, path: &Path) -> Result<i64, String> {
        if self.playlist(playlist_id)?.is_none() {
            return Err("Playlist not found".into());
        }
        let kind = kind_for_path(path);
        if kind == MediaKind::Other {
            return Err(format!(
                "Unsupported file type: {}",
                path.display()
            ));
        }
        let title = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let next: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_items WHERE playlist_id = ?1",
                params![playlist_id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        let stored = path.to_string_lossy().into_owned();
        self.conn
            .execute(
                "INSERT INTO playlist_items (playlist_id, position, path, kind, title)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![playlist_id, next, stored, kind.as_str(), title],
            )
            .map_err(|e| e.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn items(&self, playlist_id: i64) -> Result<Vec<PlaylistItem>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, playlist_id, position, path, kind, title, advance, duration_secs,
                        transition, transition_secs, show_logo, show_ticker
                 FROM playlist_items WHERE playlist_id = ?1 ORDER BY position, id",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![playlist_id], |row| {
                let path: String = row.get(3)?;
                let kind: String = row.get(4)?;
                Ok(PlaylistItem {
                    id: row.get(0)?,
                    playlist_id: row.get(1)?,
                    position: row.get(2)?,
                    path: PathBuf::from(path),
                    kind: MediaKind::parse(&kind),
                    title: row.get(5)?,
                    advance: row.get(6)?,
                    duration_secs: row.get(7)?,
                    transition: row.get(8)?,
                    transition_secs: row.get(9)?,
                    show_logo: row.get::<_, i64>(10)? != 0,
                    show_ticker: row.get::<_, i64>(11)? != 0,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn remove_item(&self, item_id: i64) -> Result<(), String> {
        let playlist_id: Option<i64> = self
            .conn
            .query_row(
                "SELECT playlist_id FROM playlist_items WHERE id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        self.conn
            .execute("DELETE FROM playlist_items WHERE id = ?1", params![item_id])
            .map_err(|e| e.to_string())?;
        if let Some(playlist_id) = playlist_id {
            self.reindex(playlist_id)?;
        }
        Ok(())
    }

    pub fn move_item(&self, item_id: i64, direction: i64) -> Result<(), String> {
        let items_playlist: i64 = self
            .conn
            .query_row(
                "SELECT playlist_id FROM playlist_items WHERE id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        let mut items = self.items(items_playlist)?;
        let Some(index) = items.iter().position(|item| item.id == item_id) else {
            return Err("Item not found".into());
        };
        let target = index as i64 + direction;
        if target < 0 || target >= items.len() as i64 {
            return Ok(());
        }
        items.swap(index, target as usize);
        self.write_order(&items)
    }

    pub fn reorder_item(&self, playlist_id: i64, from: usize, to: usize) -> Result<(), String> {
        let mut items = self.items(playlist_id)?;
        if from >= items.len() || to >= items.len() || from == to {
            return Ok(());
        }
        let item = items.remove(from);
        items.insert(to, item);
        self.write_order(&items)
    }

    fn write_order(&self, items: &[PlaylistItem]) -> Result<(), String> {
        for (position, item) in items.iter().enumerate() {
            self.conn
                .execute(
                    "UPDATE playlist_items SET position = ?1 WHERE id = ?2",
                    params![position as i64, item.id],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn reindex(&self, playlist_id: i64) -> Result<(), String> {
        let items = self.items(playlist_id)?;
        self.write_order(&items)
    }

    pub fn update_item_settings(
        &self,
        item_id: i64,
        advance: &str,
        duration_secs: f64,
        transition: &str,
        transition_secs: f64,
        show_logo: bool,
        show_ticker: bool,
    ) -> Result<(), String> {
        let advance = if advance == "manual" { "manual" } else { "auto" };
        let transition = match transition {
            "fade" | "crossfade" | "cut" => transition,
            _ => "cut",
        };
        self.conn
            .execute(
                "UPDATE playlist_items SET advance = ?1, duration_secs = ?2, transition = ?3,
                 transition_secs = ?4, show_logo = ?5, show_ticker = ?6 WHERE id = ?7",
                params![
                    advance,
                    duration_secs.max(0.5),
                    transition,
                    transition_secs.max(0.0),
                    show_logo as i64,
                    show_ticker as i64,
                    item_id
                ],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_preference(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO preferences (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn preference(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM preferences WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn save_ticker_preset(
        &self,
        name: &str,
        config: &crate::overlay::TickerConfig,
    ) -> Result<i64, String> {
        let name = clean_name(name)?;
        self.conn
            .execute(
                "INSERT INTO ticker_presets (name, text, position, direction, speed, font, font_size, bg_rgb, bg_opacity, fg_rgb)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(name) DO UPDATE SET
                   text = excluded.text,
                   position = excluded.position,
                   direction = excluded.direction,
                   speed = excluded.speed,
                   font = excluded.font,
                   font_size = excluded.font_size,
                   bg_rgb = excluded.bg_rgb,
                   bg_opacity = excluded.bg_opacity,
                   fg_rgb = excluded.fg_rgb",
                params![
                    name,
                    config.text,
                    config.position.as_str(),
                    config.direction.as_str(),
                    config.speed as f64,
                    config.font.as_str(),
                    config.font_size as f64,
                    crate::overlay::format_rgb(config.bg_rgb),
                    config.bg_opacity as f64,
                    crate::overlay::format_rgb(config.fg_rgb),
                ],
            )
            .map_err(|e| e.to_string())?;
        let id: i64 = self
            .conn
            .query_row(
                "SELECT id FROM ticker_presets WHERE name = ?1",
                params![name],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(id)
    }

    pub fn ticker_presets(&self) -> Result<Vec<crate::overlay::TickerPreset>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, name, text, position, direction, speed, font, font_size, bg_rgb, bg_opacity, fg_rgb
                 FROM ticker_presets ORDER BY name COLLATE NOCASE",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let pos: String = row.get(3)?;
                let dir: String = row.get(4)?;
                let font: String = row.get(6)?;
                let bg: String = row.get(8)?;
                let fg: String = row.get(10)?;
                Ok(crate::overlay::TickerPreset {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    config: crate::overlay::TickerConfig {
                        text: row.get(2)?,
                        position: crate::overlay::TickerPosition::parse(&pos),
                        direction: crate::overlay::TickerDirection::parse(&dir),
                        speed: row.get::<_, f64>(5)? as f32,
                        font: crate::overlay::TickerFont::parse(&font),
                        font_size: row.get::<_, f64>(7)? as f32,
                        bg_rgb: crate::overlay::parse_rgb(&bg, [8, 28, 64]),
                        bg_opacity: row.get::<_, f64>(9)? as f32,
                        fg_rgb: crate::overlay::parse_rgb(&fg, [226, 238, 255]),
                    },
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    pub fn delete_ticker_preset(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM ticker_presets WHERE id = ?1", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

}

fn clean_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        Err("Playlist name cannot be empty".into())
    } else {
        Ok(name.to_string())
    }
}

pub fn default_database_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("data");
            if portable.exists() || dir.join("portable.txt").exists() {
                return portable.join("aircue.sqlite");
            }
            // Prefer a data folder beside the executable when it can be created.
            if std::fs::create_dir_all(&portable).is_ok() {
                let probe = portable.join(".write-test");
                if std::fs::write(&probe, b"ok").is_ok() {
                    let _ = std::fs::remove_file(probe);
                    return portable.join("aircue.sqlite");
                }
            }
        }
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Aircue").join("aircue.sqlite")
}
