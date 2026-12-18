use crate::error::{LibraryError, Result};
use crate::parser::MediaKind;
use crate::tmdb::TmdbMetadata;
use crate::vfs::{MediaSource, SourceKind};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;

/// Per-item quality/audio/subtitle overrides remembered in SQLite.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemPlaybackOverrides {
    pub quality_mode: Option<String>,
    pub audio_track: Option<String>,
    pub subtitle_track: Option<String>,
}

/// Persisted media item powering KuroPlay's OLED poster wall and resume playback.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: String,
    pub source_id: String,
    pub path: String,
    pub playback_url: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub title: String,
    pub kind: MediaKind,
    pub year: Option<u16>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub resolution: Option<String>,
    pub hdr_badges: Vec<String>,
    pub audio_badges: Vec<String>,
    pub source_tag: Option<String>,
    pub badges: Vec<String>,
    pub subtitles: Vec<String>,
    pub is_anime: bool,
    pub tmdb_id: Option<u64>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub overview: Option<String>,
    pub rating: Option<f64>,
    pub duration_secs: f64,
    pub resume_pos_secs: f64,
    pub last_played_at: Option<String>,
    pub overrides: ItemPlaybackOverrides,
    pub created_at: String,
    pub updated_at: String,
}

/// Filter parameters for querying the poster wall.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PosterWallQuery {
    pub search: Option<String>,
    pub badge: Option<String>,
    pub source_id: Option<String>,
    pub source_kind: Option<SourceKind>,
    pub anime_only: Option<bool>,
    pub continue_watching: Option<bool>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

/// Resume playback snapshot for a media item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeRecord {
    pub media_id: String,
    pub resume_pos_secs: f64,
    pub duration_secs: f64,
    pub progress_ratio: f64,
    pub last_played_at: Option<String>,
}

/// Thread-safe SQLite WAL library store.
pub struct LibraryDb {
    conn: Mutex<Connection>,
}

impl LibraryDb {
    /// Open (or create) a file-backed SQLite database in WAL mode.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    /// Open an in-memory SQLite database (ideal for unit tests).
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    /// Query the active SQLite journal mode (e.g. `"wal"` for file-backed DBs).
    pub fn journal_mode(&self) -> Result<String> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let mode: String = conn.query_row("PRAGMA journal_mode;", [], |row| row.get(0))?;
        Ok(mode)
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS sources (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                uri TEXT NOT NULL,
                username TEXT,
                password TEXT,
                token TEXT,
                library_id TEXT,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                last_scanned_at TEXT
            );

            CREATE TABLE IF NOT EXISTS media_items (
                id TEXT PRIMARY KEY,
                source_id TEXT NOT NULL REFERENCES sources(id) ON DELETE CASCADE,
                path TEXT NOT NULL,
                playback_url TEXT NOT NULL,
                file_name TEXT NOT NULL,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                title TEXT NOT NULL,
                kind TEXT NOT NULL,
                year INTEGER,
                season INTEGER,
                episode INTEGER,
                resolution TEXT,
                hdr_badges_json TEXT NOT NULL DEFAULT '[]',
                audio_badges_json TEXT NOT NULL DEFAULT '[]',
                source_tag TEXT,
                badges_json TEXT NOT NULL DEFAULT '[]',
                subtitles_json TEXT NOT NULL DEFAULT '[]',
                is_anime INTEGER NOT NULL DEFAULT 0,
                tmdb_id INTEGER,
                poster_url TEXT,
                backdrop_url TEXT,
                overview TEXT,
                rating REAL,
                duration_secs REAL NOT NULL DEFAULT 0.0,
                resume_pos_secs REAL NOT NULL DEFAULT 0.0,
                last_played_at TEXT,
                quality_override TEXT,
                audio_track_override TEXT,
                subtitle_track_override TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                UNIQUE(source_id, path)
            );

            CREATE INDEX IF NOT EXISTS idx_media_items_source_id ON media_items(source_id);
            CREATE INDEX IF NOT EXISTS idx_media_items_last_played ON media_items(last_played_at DESC);
            CREATE INDEX IF NOT EXISTS idx_media_items_title ON media_items(title);
            CREATE INDEX IF NOT EXISTS idx_media_items_anime ON media_items(is_anime);",
        )?;
        Ok(())
    }

    // ---- Source CRUD ----

    pub fn upsert_source(&self, source: &MediaSource) -> Result<()> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        conn.execute(
            "INSERT INTO sources (
                id, name, kind, uri, username, password, token, library_id,
                enabled, created_at, last_scanned_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                uri = excluded.uri,
                username = excluded.username,
                password = excluded.password,
                token = excluded.token,
                library_id = excluded.library_id,
                enabled = excluded.enabled,
                last_scanned_at = COALESCE(excluded.last_scanned_at, sources.last_scanned_at)",
            params![
                source.id,
                source.name,
                source.kind.as_str(),
                source.uri,
                source.username,
                source.password,
                source.token,
                source.library_id,
                if source.enabled { 1i64 } else { 0i64 },
                source.created_at,
                source.last_scanned_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_sources(&self) -> Result<Vec<MediaSource>> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, kind, uri, username, password, token, library_id,
                    enabled, created_at, last_scanned_at
             FROM sources
             ORDER BY created_at ASC, name ASC",
        )?;
        let rows = stmt.query_map([], map_source_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_source(&self, id: &str) -> Result<Option<MediaSource>> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let mut stmt = conn.prepare(
            "SELECT id, name, kind, uri, username, password, token, library_id,
                    enabled, created_at, last_scanned_at
             FROM sources WHERE id = ?1",
        )?;
        Ok(stmt.query_row(params![id], map_source_row).optional()?)
    }

    pub fn delete_source(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let affected = conn.execute("DELETE FROM sources WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    pub fn touch_source_scanned(&self, id: &str, scanned_at: &str) -> Result<()> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        conn.execute(
            "UPDATE sources SET last_scanned_at = ?2 WHERE id = ?1",
            params![id, scanned_at],
        )?;
        Ok(())
    }

    // ---- Media Item CRUD & Queries ----

    /// Insert or update a media item keyed by `(source_id, path)`.
    ///
    /// Preserves existing playback progress, overrides, and TMDB enrichment when
    /// re-scanning a source unless new non-null values are explicitly supplied.
    pub fn upsert_media_item(&self, item: &MediaItem) -> Result<MediaItem> {
        let hdr_json = serde_json::to_string(&item.hdr_badges)?;
        let audio_json = serde_json::to_string(&item.audio_badges)?;
        let badges_json = serde_json::to_string(&item.badges)?;
        let subs_json = serde_json::to_string(&item.subtitles)?;
        let now = Utc::now().to_rfc3339();

        let conn = self.conn.lock().expect("library db mutex poisoned");
        conn.execute(
            "INSERT INTO media_items (
                id, source_id, path, playback_url, file_name, size_bytes,
                title, kind, year, season, episode, resolution,
                hdr_badges_json, audio_badges_json, source_tag, badges_json, subtitles_json,
                is_anime, tmdb_id, poster_url, backdrop_url, overview, rating,
                duration_secs, resume_pos_secs, last_played_at,
                quality_override, audio_track_override, subtitle_track_override,
                created_at, updated_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6,
                ?7, ?8, ?9, ?10, ?11, ?12,
                ?13, ?14, ?15, ?16, ?17,
                ?18, ?19, ?20, ?21, ?22, ?23,
                ?24, ?25, ?26,
                ?27, ?28, ?29,
                ?30, ?31
            )
            ON CONFLICT(source_id, path) DO UPDATE SET
                playback_url = excluded.playback_url,
                file_name = excluded.file_name,
                size_bytes = excluded.size_bytes,
                title = excluded.title,
                kind = excluded.kind,
                year = excluded.year,
                season = excluded.season,
                episode = excluded.episode,
                resolution = excluded.resolution,
                hdr_badges_json = excluded.hdr_badges_json,
                audio_badges_json = excluded.audio_badges_json,
                source_tag = excluded.source_tag,
                badges_json = excluded.badges_json,
                subtitles_json = excluded.subtitles_json,
                is_anime = excluded.is_anime,
                tmdb_id = COALESCE(excluded.tmdb_id, media_items.tmdb_id),
                poster_url = COALESCE(excluded.poster_url, media_items.poster_url),
                backdrop_url = COALESCE(excluded.backdrop_url, media_items.backdrop_url),
                overview = COALESCE(excluded.overview, media_items.overview),
                rating = COALESCE(excluded.rating, media_items.rating),
                duration_secs = CASE WHEN excluded.duration_secs > 0 THEN excluded.duration_secs ELSE media_items.duration_secs END,
                quality_override = COALESCE(excluded.quality_override, media_items.quality_override),
                audio_track_override = COALESCE(excluded.audio_track_override, media_items.audio_track_override),
                subtitle_track_override = COALESCE(excluded.subtitle_track_override, media_items.subtitle_track_override),
                updated_at = excluded.updated_at",
            params![
                item.id,
                item.source_id,
                item.path,
                item.playback_url,
                item.file_name,
                item.size_bytes as i64,
                item.title,
                item.kind.as_str(),
                item.year.map(|v| v as i64),
                item.season.map(|v| v as i64),
                item.episode.map(|v| v as i64),
                item.resolution,
                hdr_json,
                audio_json,
                item.source_tag,
                badges_json,
                subs_json,
                if item.is_anime { 1i64 } else { 0i64 },
                item.tmdb_id.map(|v| v as i64),
                item.poster_url,
                item.backdrop_url,
                item.overview,
                item.rating,
                item.duration_secs,
                item.resume_pos_secs,
                item.last_played_at,
                item.overrides.quality_mode,
                item.overrides.audio_track,
                item.overrides.subtitle_track,
                item.created_at,
                now,
            ],
        )?;

        let mut stmt = conn.prepare(&format!(
            "SELECT {MEDIA_SELECT_COLS} FROM media_items WHERE source_id = ?1 AND path = ?2"
        ))?;
        let persisted = stmt.query_row(params![item.source_id, item.path], map_media_row)?;
        Ok(persisted)
    }

    pub fn get_media_item(&self, id: &str) -> Result<Option<MediaItem>> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let mut stmt = conn.prepare(&format!(
            "SELECT {MEDIA_SELECT_COLS} FROM media_items WHERE id = ?1"
        ))?;
        Ok(stmt.query_row(params![id], map_media_row).optional()?)
    }

    pub fn get_media_item_by_path(&self, source_id: &str, path: &str) -> Result<Option<MediaItem>> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let mut stmt = conn.prepare(&format!(
            "SELECT {MEDIA_SELECT_COLS} FROM media_items WHERE source_id = ?1 AND path = ?2"
        ))?;
        Ok(stmt
            .query_row(params![source_id, path], map_media_row)
            .optional()?)
    }

    pub fn delete_media_item(&self, id: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let affected = conn.execute("DELETE FROM media_items WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    /// Query the poster wall with optional search, badge, source, anime, and continue-watching filters.
    pub fn list_poster_wall(&self, query: &PosterWallQuery) -> Result<Vec<MediaItem>> {
        let conn = self.conn.lock().expect("library db mutex poisoned");

        let mut sql = format!(
            "SELECT {MEDIA_SELECT_COLS_PREFIXED}
             FROM media_items m
             INNER JOIN sources s ON s.id = m.source_id
             WHERE 1 = 1"
        );
        let mut bind_values: Vec<rusqlite::types::Value> = Vec::new();

        if let Some(ref sid) = query.source_id {
            if !sid.trim().is_empty() {
                sql.push_str(" AND m.source_id = ?");
                bind_values.push(sid.trim().to_string().into());
            }
        }

        if let Some(kind) = query.source_kind {
            sql.push_str(" AND s.kind = ?");
            bind_values.push(kind.as_str().to_string().into());
        }

        if let Some(true) = query.anime_only {
            sql.push_str(" AND m.is_anime = 1");
        }

        if let Some(true) = query.continue_watching {
            sql.push_str(" AND m.resume_pos_secs > 0");
        }

        if let Some(ref search) = query.search {
            let trimmed = search.trim();
            if !trimmed.is_empty() {
                let pattern = format!("%{trimmed}%");
                sql.push_str(
                    " AND (LOWER(m.title) LIKE LOWER(?) OR LOWER(m.file_name) LIKE LOWER(?) OR LOWER(COALESCE(m.overview, '')) LIKE LOWER(?))",
                );
                bind_values.push(pattern.clone().into());
                bind_values.push(pattern.clone().into());
                bind_values.push(pattern.into());
            }
        }

        if let Some(ref badge) = query.badge {
            let trimmed = badge.trim();
            if !trimmed.is_empty() {
                let pattern = format!("%\"{trimmed}\"%");
                sql.push_str(" AND LOWER(m.badges_json) LIKE LOWER(?)");
                bind_values.push(pattern.into());
            }
        }

        if query.continue_watching == Some(true) {
            sql.push_str(" ORDER BY m.last_played_at DESC, m.updated_at DESC");
        } else {
            sql.push_str(
                " ORDER BY COALESCE(m.last_played_at, '') DESC, m.updated_at DESC, m.title ASC",
            );
        }

        if let Some(limit) = query.limit {
            sql.push_str(&format!(" LIMIT {limit}"));
            if let Some(offset) = query.offset {
                sql.push_str(&format!(" OFFSET {offset}"));
            }
        }

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind_values), map_media_row)?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    /// Save playback progress and timestamp for a media item.
    pub fn save_progress(
        &self,
        media_id: &str,
        position_secs: f64,
        duration_secs: f64,
    ) -> Result<ResumeRecord> {
        let pos = position_secs.max(0.0);
        let dur = duration_secs.max(0.0);
        let now = Utc::now().to_rfc3339();

        let conn = self.conn.lock().expect("library db mutex poisoned");
        let affected = conn.execute(
            "UPDATE media_items
             SET resume_pos_secs = ?2,
                 duration_secs = CASE WHEN ?3 > 0 THEN ?3 ELSE duration_secs END,
                 last_played_at = ?4,
                 updated_at = ?4
             WHERE id = ?1",
            params![media_id, pos, dur, now],
        )?;
        if affected == 0 {
            return Err(LibraryError::NotFound(format!(
                "media item not found: {media_id}"
            )));
        }

        let (stored_pos, stored_dur, last_played): (f64, f64, Option<String>) = conn.query_row(
            "SELECT resume_pos_secs, duration_secs, last_played_at FROM media_items WHERE id = ?1",
            params![media_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;

        let ratio = if stored_dur > 0.0 {
            (stored_pos / stored_dur).clamp(0.0, 1.0)
        } else {
            0.0
        };

        Ok(ResumeRecord {
            media_id: media_id.to_string(),
            resume_pos_secs: stored_pos,
            duration_secs: stored_dur,
            progress_ratio: ratio,
            last_played_at: last_played,
        })
    }

    /// Retrieve the saved resume position for a media item.
    pub fn get_resume_position(&self, media_id: &str) -> Result<Option<ResumeRecord>> {
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let row: Option<(f64, f64, Option<String>)> = conn
            .query_row(
                "SELECT resume_pos_secs, duration_secs, last_played_at FROM media_items WHERE id = ?1",
                params![media_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        Ok(row.map(|(pos, dur, last_played_at)| {
            let ratio = if dur > 0.0 {
                (pos / dur).clamp(0.0, 1.0)
            } else {
                0.0
            };
            ResumeRecord {
                media_id: media_id.to_string(),
                resume_pos_secs: pos,
                duration_secs: dur,
                progress_ratio: ratio,
                last_played_at,
            }
        }))
    }

    /// Persist per-item quality, audio track, and subtitle track overrides.
    pub fn set_item_overrides(
        &self,
        media_id: &str,
        overrides: &ItemPlaybackOverrides,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let affected = conn.execute(
            "UPDATE media_items
             SET quality_override = ?2,
                 audio_track_override = ?3,
                 subtitle_track_override = ?4,
                 updated_at = ?5
             WHERE id = ?1",
            params![
                media_id,
                overrides.quality_mode,
                overrides.audio_track,
                overrides.subtitle_track,
                now
            ],
        )?;
        if affected == 0 {
            return Err(LibraryError::NotFound(format!(
                "media item not found: {media_id}"
            )));
        }
        Ok(())
    }

    /// Update TMDB metadata columns for an existing media item.
    pub fn update_tmdb_metadata(&self, media_id: &str, tmdb: &TmdbMetadata) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let conn = self.conn.lock().expect("library db mutex poisoned");
        let affected = conn.execute(
            "UPDATE media_items
             SET tmdb_id = ?2,
                 title = CASE WHEN ?3 <> '' THEN ?3 ELSE title END,
                 poster_url = COALESCE(?4, poster_url),
                 backdrop_url = COALESCE(?5, backdrop_url),
                 overview = COALESCE(?6, overview),
                 rating = COALESCE(?7, rating),
                 updated_at = ?8
             WHERE id = ?1",
            params![
                media_id,
                tmdb.tmdb_id as i64,
                tmdb.title,
                tmdb.poster_url,
                tmdb.backdrop_url,
                tmdb.overview,
                tmdb.rating,
                now,
            ],
        )?;
        if affected == 0 {
            return Err(LibraryError::NotFound(format!(
                "media item not found: {media_id}"
            )));
        }
        Ok(())
    }
}

const MEDIA_SELECT_COLS: &str = "id, source_id, path, playback_url, file_name, size_bytes,
    title, kind, year, season, episode, resolution,
    hdr_badges_json, audio_badges_json, source_tag, badges_json, subtitles_json,
    is_anime, tmdb_id, poster_url, backdrop_url, overview, rating,
    duration_secs, resume_pos_secs, last_played_at,
    quality_override, audio_track_override, subtitle_track_override,
    created_at, updated_at";

const MEDIA_SELECT_COLS_PREFIXED: &str =
    "m.id, m.source_id, m.path, m.playback_url, m.file_name, m.size_bytes,
    m.title, m.kind, m.year, m.season, m.episode, m.resolution,
    m.hdr_badges_json, m.audio_badges_json, m.source_tag, m.badges_json, m.subtitles_json,
    m.is_anime, m.tmdb_id, m.poster_url, m.backdrop_url, m.overview, m.rating,
    m.duration_secs, m.resume_pos_secs, m.last_played_at,
    m.quality_override, m.audio_track_override, m.subtitle_track_override,
    m.created_at, m.updated_at";

fn map_source_row(row: &Row<'_>) -> rusqlite::Result<MediaSource> {
    let kind_str: String = row.get(2)?;
    let kind = SourceKind::from_str(&kind_str).unwrap_or(SourceKind::Local);
    let enabled_int: i64 = row.get(8)?;
    Ok(MediaSource {
        id: row.get(0)?,
        name: row.get(1)?,
        kind,
        uri: row.get(3)?,
        username: row.get(4)?,
        password: row.get(5)?,
        token: row.get(6)?,
        library_id: row.get(7)?,
        enabled: enabled_int != 0,
        created_at: row.get(9)?,
        last_scanned_at: row.get(10)?,
    })
}

fn map_media_row(row: &Row<'_>) -> rusqlite::Result<MediaItem> {
    let kind_str: String = row.get(7)?;
    let hdr_json: String = row.get(12)?;
    let audio_json: String = row.get(13)?;
    let badges_json: String = row.get(15)?;
    let subs_json: String = row.get(16)?;
    let is_anime_int: i64 = row.get(17)?;

    Ok(MediaItem {
        id: row.get(0)?,
        source_id: row.get(1)?,
        path: row.get(2)?,
        playback_url: row.get(3)?,
        file_name: row.get(4)?,
        size_bytes: row.get::<_, i64>(5)?.max(0) as u64,
        title: row.get(6)?,
        kind: MediaKind::from_db_str(&kind_str),
        year: row.get::<_, Option<i64>>(8)?.map(|v| v as u16),
        season: row.get::<_, Option<i64>>(9)?.map(|v| v as u32),
        episode: row.get::<_, Option<i64>>(10)?.map(|v| v as u32),
        resolution: row.get(11)?,
        hdr_badges: serde_json::from_str(&hdr_json).unwrap_or_default(),
        audio_badges: serde_json::from_str(&audio_json).unwrap_or_default(),
        source_tag: row.get(14)?,
        badges: serde_json::from_str(&badges_json).unwrap_or_default(),
        subtitles: serde_json::from_str(&subs_json).unwrap_or_default(),
        is_anime: is_anime_int != 0,
        tmdb_id: row.get::<_, Option<i64>>(18)?.map(|v| v as u64),
        poster_url: row.get(19)?,
        backdrop_url: row.get(20)?,
        overview: row.get(21)?,
        rating: row.get(22)?,
        duration_secs: row.get(23)?,
        resume_pos_secs: row.get(24)?,
        last_played_at: row.get(25)?,
        overrides: ItemPlaybackOverrides {
            quality_mode: row.get(26)?,
            audio_track: row.get(27)?,
            subtitle_track: row.get(28)?,
        },
        created_at: row.get(29)?,
        updated_at: row.get(30)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_item(
        id: &str,
        source_id: &str,
        title: &str,
        badges: &[&str],
        is_anime: bool,
    ) -> MediaItem {
        let now = Utc::now().to_rfc3339();
        MediaItem {
            id: id.to_string(),
            source_id: source_id.to_string(),
            path: format!("/media/{id}.mkv"),
            playback_url: format!("/media/{id}.mkv"),
            file_name: format!("{id}.mkv"),
            size_bytes: 1_000_000,
            title: title.to_string(),
            kind: if is_anime {
                MediaKind::Anime
            } else {
                MediaKind::Movie
            },
            year: Some(2024),
            season: None,
            episode: None,
            resolution: Some("4K".to_string()),
            hdr_badges: vec!["DV".to_string()],
            audio_badges: vec!["Atmos".to_string()],
            source_tag: Some("Remux".to_string()),
            badges: badges.iter().map(|s| s.to_string()).collect(),
            subtitles: vec![],
            is_anime,
            tmdb_id: None,
            poster_url: None,
            backdrop_url: None,
            overview: Some("OLED reference test".to_string()),
            rating: Some(8.7),
            duration_secs: 7200.0,
            resume_pos_secs: 0.0,
            last_played_at: None,
            overrides: ItemPlaybackOverrides::default(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    #[test]
    fn sqlite_wal_file_mode_enabled() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let db_path =
            std::env::temp_dir().join(format!("kuro_wal_test_{}_{}.db", std::process::id(), nanos));
        {
            let db = LibraryDb::open(&db_path).unwrap();
            assert_eq!(db.journal_mode().unwrap().to_ascii_lowercase(), "wal");
        }
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_file(db_path.with_extension("db-wal"));
        let _ = std::fs::remove_file(db_path.with_extension("db-shm"));
    }

    #[test]
    fn in_memory_crud_resume_overrides_and_poster_wall_filters() {
        let db = LibraryDb::open_in_memory().unwrap();

        let local_src = MediaSource::new("src-local", "Local SSD", SourceKind::Local, "D:\\Movies");
        let dav_src = MediaSource::new(
            "src-dav",
            "NAS OpenList",
            SourceKind::OpenList,
            "http://192.168.50.2:5244",
        );
        db.upsert_source(&local_src).unwrap();
        db.upsert_source(&dav_src).unwrap();
        assert_eq!(db.list_sources().unwrap().len(), 2);

        let dune = sample_item(
            "item-dune",
            "src-local",
            "Dune Part Two",
            &["4K", "DV", "Atmos", "Remux"],
            false,
        );
        let frieren = sample_item(
            "item-frieren",
            "src-dav",
            "葬送的芙莉莲",
            &["1080p", "FLAC"],
            true,
        );
        db.upsert_media_item(&dune).unwrap();
        db.upsert_media_item(&frieren).unwrap();

        // Save resume progress & verify
        let rec = db.save_progress("item-dune", 1800.0, 7200.0).unwrap();
        assert!((rec.progress_ratio - 0.25).abs() < 1e-6);
        let loaded = db.get_resume_position("item-dune").unwrap().unwrap();
        assert_eq!(loaded.resume_pos_secs, 1800.0);
        assert!(loaded.last_played_at.is_some());

        // Set per-item overrides & verify re-upsert preserves progress + overrides
        db.set_item_overrides(
            "item-dune",
            &ItemPlaybackOverrides {
                quality_mode: Some("NativeHdrDv".to_string()),
                audio_track: Some("aid=1".to_string()),
                subtitle_track: Some("sid=2".to_string()),
            },
        )
        .unwrap();
        let updated = db.upsert_media_item(&dune).unwrap();
        assert_eq!(updated.resume_pos_secs, 1800.0);
        assert_eq!(
            updated.overrides.quality_mode.as_deref(),
            Some("NativeHdrDv")
        );

        // Filter by DV badge
        let dv_only = db
            .list_poster_wall(&PosterWallQuery {
                badge: Some("DV".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(dv_only.len(), 1);
        assert_eq!(dv_only[0].id, "item-dune");

        // Filter by anime_only
        let anime_only = db
            .list_poster_wall(&PosterWallQuery {
                anime_only: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(anime_only.len(), 1);
        assert_eq!(anime_only[0].id, "item-frieren");

        // Filter by source_kind = OpenList
        let dav_items = db
            .list_poster_wall(&PosterWallQuery {
                source_kind: Some(SourceKind::OpenList),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(dav_items.len(), 1);
        assert_eq!(dav_items[0].id, "item-frieren");

        // Filter by continue_watching
        let cw = db
            .list_poster_wall(&PosterWallQuery {
                continue_watching: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(cw.len(), 1);
        assert_eq!(cw[0].id, "item-dune");

        // Filter by Chinese search keyword
        let search_cn = db
            .list_poster_wall(&PosterWallQuery {
                search: Some("芙莉莲".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(search_cn.len(), 1);
        assert_eq!(search_cn[0].id, "item-frieren");

        // Cascade delete on source removal
        assert!(db.delete_source("src-local").unwrap());
        assert!(db.get_media_item("item-dune").unwrap().is_none());
    }
}
