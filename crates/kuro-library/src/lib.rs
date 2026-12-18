pub mod db;
pub mod error;
pub mod parser;
pub mod tmdb;
pub mod vfs;

pub use db::{ItemPlaybackOverrides, LibraryDb, MediaItem, PosterWallQuery, ResumeRecord};
pub use error::{LibraryError, Result};
pub use parser::{parse_media_filename, MediaKind, ParsedMedia};
pub use tmdb::{parse_tmdb_search_response, TmdbClient, TmdbMetadata};
pub use vfs::{
    build_emby_direct_stream_url, discover_sibling_subtitles, is_media_file, is_subtitle_file,
    normalize_smb_path, openlist_webdav_url, parse_emby_items_json, parse_plex_items_json,
    parse_webdav_propfind_xml, scan_local_dir, MediaSource, SourceKind, VfsClient, VfsEntry,
    MEDIA_EXTENSIONS, SUBTITLE_EXTENSIONS,
};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::RwLock;

/// Summary returned after scanning a media source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanReport {
    pub source_id: String,
    pub scanned_files: usize,
    pub added_or_updated: usize,
    pub enriched_with_tmdb: usize,
    pub errors: Vec<String>,
}

/// High-level facade combining SQLite WAL storage, VFS scanning, filename parsing,
/// and optional TMDB `zh-CN` metadata enrichment.
pub struct LibraryManager {
    db: LibraryDb,
    vfs: VfsClient,
    tmdb: RwLock<TmdbClient>,
}

impl LibraryManager {
    /// Open a persistent file-backed library database in WAL mode.
    pub fn open(db_path: impl AsRef<Path>, tmdb_api_key: Option<String>) -> Result<Self> {
        let db = LibraryDb::open(db_path)?;
        Ok(Self {
            db,
            vfs: VfsClient::new(),
            tmdb: RwLock::new(TmdbClient::new(tmdb_api_key)),
        })
    }

    /// Create an in-memory library manager (useful for tests or ephemeral sessions).
    pub fn in_memory(tmdb_api_key: Option<String>) -> Result<Self> {
        let db = LibraryDb::open_in_memory()?;
        Ok(Self {
            db,
            vfs: VfsClient::new(),
            tmdb: RwLock::new(TmdbClient::new(tmdb_api_key)),
        })
    }

    /// Direct access to the underlying SQLite WAL store.
    pub fn db(&self) -> &LibraryDb {
        &self.db
    }

    /// Direct access to the VFS client.
    pub fn vfs(&self) -> &VfsClient {
        &self.vfs
    }

    /// Update the TMDB API key at runtime (`None` disables online scraping cleanly).
    pub fn set_tmdb_api_key(&self, api_key: Option<String>) {
        let mut guard = self.tmdb.write().expect("tmdb lock poisoned");
        *guard = TmdbClient::new(api_key);
    }

    pub fn is_tmdb_configured(&self) -> bool {
        self.tmdb
            .read()
            .expect("tmdb lock poisoned")
            .is_configured()
    }

    /// Add or update a media source configuration.
    pub fn add_source(&self, mut source: MediaSource) -> Result<MediaSource> {
        if source.uri.trim().is_empty() {
            return Err(LibraryError::InvalidConfig(
                "source uri cannot be empty".to_string(),
            ));
        }
        if source.id.trim().is_empty() {
            source.id = deterministic_id("src", &[source.kind.as_str(), source.uri.trim()]);
        }
        if source.created_at.trim().is_empty() {
            source.created_at = Utc::now().to_rfc3339();
        }
        self.db.upsert_source(&source)?;
        Ok(source)
    }

    pub fn list_sources(&self) -> Result<Vec<MediaSource>> {
        self.db.list_sources()
    }

    pub fn get_source(&self, source_id: &str) -> Result<Option<MediaSource>> {
        self.db.get_source(source_id)
    }

    pub fn remove_source(&self, source_id: &str) -> Result<bool> {
        self.db.delete_source(source_id)
    }

    /// Scan a registered media source, parse filenames, optionally enrich via TMDB,
    /// and persist all discovered items into SQLite.
    pub async fn scan_source(&self, source_id: &str) -> Result<ScanReport> {
        let source = self
            .db
            .get_source(source_id)?
            .ok_or_else(|| LibraryError::NotFound(format!("source not found: {source_id}")))?;

        let entries = self.vfs.scan_source(&source).await?;
        let tmdb_client = self.tmdb.read().expect("tmdb lock poisoned").clone();

        // Deduplicate TMDB lookups within the same scan (e.g. multi-episode series/anime)
        let mut tmdb_cache: HashMap<(String, Option<u16>, &'static str), Option<TmdbMetadata>> =
            HashMap::new();

        let mut added_or_updated = 0usize;
        let mut enriched_with_tmdb = 0usize;
        let mut errors = Vec::new();
        let now = Utc::now().to_rfc3339();

        for entry in &entries {
            if entry.is_dir {
                continue;
            }
            let parsed = parse_media_filename(&entry.name);
            let tmdb_meta = if tmdb_client.is_configured() {
                let cache_key = (
                    parsed.title.to_ascii_lowercase(),
                    parsed.year,
                    parsed.kind.as_str(),
                );
                if let Some(cached) = tmdb_cache.get(&cache_key) {
                    cached.clone()
                } else {
                    let fetched = tmdb_client.scrape_media_best_effort(&parsed).await;
                    tmdb_cache.insert(cache_key, fetched.clone());
                    fetched
                }
            } else {
                None
            };

            if tmdb_meta.is_some() {
                enriched_with_tmdb += 1;
            }

            let item = build_media_item(entry, &parsed, tmdb_meta.as_ref(), &now);
            match self.db.upsert_media_item(&item) {
                Ok(_) => added_or_updated += 1,
                Err(err) => errors.push(format!("{}: {err}", entry.path)),
            }
        }

        self.db.touch_source_scanned(source_id, &now)?;

        Ok(ScanReport {
            source_id: source_id.to_string(),
            scanned_files: entries.len(),
            added_or_updated,
            enriched_with_tmdb,
            errors,
        })
    }

    /// Register a single local file (e.g. from drag-and-drop or File Open dialog),
    /// discovering sibling subtitles and persisting it so resume progress works immediately.
    pub fn register_local_file(&self, file_path: &Path) -> Result<MediaItem> {
        const AD_HOC_SOURCE_ID: &str = "src-local-direct";
        if self.db.get_source(AD_HOC_SOURCE_ID)?.is_none() {
            let ad_hoc = MediaSource::new(
                AD_HOC_SOURCE_ID,
                "本地打开文件",
                SourceKind::Local,
                "local://direct",
            );
            self.db.upsert_source(&ad_hoc)?;
        }

        let name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| LibraryError::InvalidConfig("invalid file path".to_string()))?
            .to_string();
        let path_str = file_path.to_string_lossy().to_string();
        let size_bytes = std::fs::metadata(file_path).map(|m| m.len()).unwrap_or(0);
        let subtitles = discover_sibling_subtitles(file_path);

        let entry = VfsEntry {
            source_id: AD_HOC_SOURCE_ID.to_string(),
            name: name.clone(),
            path: path_str.clone(),
            playback_url: path_str,
            size_bytes,
            is_dir: false,
            modified_at: None,
            mime_type: None,
            subtitles,
            external_id: None,
            duration_secs: None,
        };
        let parsed = parse_media_filename(&name);
        let now = Utc::now().to_rfc3339();
        let item = build_media_item(&entry, &parsed, None, &now);
        self.db.upsert_media_item(&item)
    }

    pub fn query_poster_wall(&self, query: &PosterWallQuery) -> Result<Vec<MediaItem>> {
        self.db.list_poster_wall(query)
    }

    pub fn get_media_item(&self, media_id: &str) -> Result<Option<MediaItem>> {
        self.db.get_media_item(media_id)
    }

    pub fn save_progress(
        &self,
        media_id: &str,
        position_secs: f64,
        duration_secs: f64,
    ) -> Result<ResumeRecord> {
        self.db
            .save_progress(media_id, position_secs, duration_secs)
    }

    pub fn get_resume_position(&self, media_id: &str) -> Result<Option<ResumeRecord>> {
        self.db.get_resume_position(media_id)
    }

    pub fn set_item_overrides(
        &self,
        media_id: &str,
        overrides: &ItemPlaybackOverrides,
    ) -> Result<()> {
        self.db.set_item_overrides(media_id, overrides)
    }

    /// Manually trigger TMDB enrichment for a single persisted media item.
    pub async fn enrich_item_tmdb(&self, media_id: &str) -> Result<Option<TmdbMetadata>> {
        let item = self
            .db
            .get_media_item(media_id)?
            .ok_or_else(|| LibraryError::NotFound(format!("media item not found: {media_id}")))?;
        let parsed = parse_media_filename(&item.file_name);
        let client = self.tmdb.read().expect("tmdb lock poisoned").clone();
        let meta = client.scrape_media(&parsed).await?;
        if let Some(ref m) = meta {
            self.db.update_tmdb_metadata(media_id, m)?;
        }
        Ok(meta)
    }
}

fn build_media_item(
    entry: &VfsEntry,
    parsed: &ParsedMedia,
    tmdb: Option<&TmdbMetadata>,
    now: &str,
) -> MediaItem {
    let id = deterministic_id("media", &[&entry.source_id, &entry.path]);
    let title = tmdb
        .map(|m| m.title.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| parsed.title.clone());

    MediaItem {
        id,
        source_id: entry.source_id.clone(),
        path: entry.path.clone(),
        playback_url: entry.playback_url.clone(),
        file_name: entry.name.clone(),
        size_bytes: entry.size_bytes,
        title,
        kind: parsed.kind,
        year: parsed.year,
        season: parsed.season,
        episode: parsed.episode,
        resolution: parsed.resolution.clone(),
        hdr_badges: parsed.hdr_badges.clone(),
        audio_badges: parsed.audio_badges.clone(),
        source_tag: parsed.source.clone(),
        badges: parsed.badges.clone(),
        subtitles: entry.subtitles.clone(),
        is_anime: parsed.is_anime,
        tmdb_id: tmdb.map(|m| m.tmdb_id),
        poster_url: tmdb.and_then(|m| m.poster_url.clone()),
        backdrop_url: tmdb.and_then(|m| m.backdrop_url.clone()),
        overview: tmdb.and_then(|m| m.overview.clone()),
        rating: tmdb.and_then(|m| m.rating),
        duration_secs: entry.duration_secs.unwrap_or(0.0),
        resume_pos_secs: 0.0,
        last_played_at: None,
        overrides: ItemPlaybackOverrides::default(),
        created_at: now.to_string(),
        updated_at: now.to_string(),
    }
}

fn deterministic_id(prefix: &str, parts: &[&str]) -> String {
    // 64-bit FNV-1a hash
    let mut hash: u64 = 0xcbf29ce484222325;
    for part in parts {
        for b in part.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{prefix}_{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);
    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "kuro_mgr_{}_{}_{}",
                prefix,
                std::process::id(),
                nanos
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn end_to_end_local_scan_parse_db_and_resume() {
        let tmp = TempDirGuard::new("e2e");
        let movie_dir = tmp.0.join("Movies");
        let anime_dir = tmp.0.join("Anime");
        fs::create_dir_all(&movie_dir).unwrap();
        fs::create_dir_all(&anime_dir).unwrap();

        fs::write(
            movie_dir.join("Oppenheimer.2023.2160p.UHD.BluRay.REMUX.DV.TrueHD.7.1.Atmos.mkv"),
            b"movie-bytes",
        )
        .unwrap();
        fs::write(
            movie_dir.join("Oppenheimer.2023.2160p.UHD.BluRay.REMUX.DV.TrueHD.7.1.Atmos.zh-CN.ass"),
            b"ass-sub",
        )
        .unwrap();
        fs::write(
            anime_dir.join("【喵萌奶茶屋】葬送的芙莉莲 - 05 [1080p][简繁日内封].mkv"),
            b"anime-bytes",
        )
        .unwrap();

        let mgr = LibraryManager::in_memory(None).unwrap();
        let source = mgr
            .add_source(MediaSource::new(
                "src-1",
                "Local Media",
                SourceKind::Local,
                tmp.0.to_string_lossy(),
            ))
            .unwrap();

        let report = mgr.scan_source(&source.id).await.unwrap();
        assert_eq!(report.scanned_files, 2);
        assert_eq!(report.added_or_updated, 2);
        assert_eq!(report.enriched_with_tmdb, 0);
        assert!(report.errors.is_empty());

        let wall = mgr.query_poster_wall(&PosterWallQuery::default()).unwrap();
        assert_eq!(wall.len(), 2);

        let oppenheimer = wall.iter().find(|i| i.title == "Oppenheimer").unwrap();
        assert!(oppenheimer.badges.contains(&"DV".to_string()));
        assert!(oppenheimer.badges.contains(&"Atmos".to_string()));
        assert_eq!(oppenheimer.subtitles.len(), 1);

        // Save progress and verify continue-watching query
        mgr.save_progress(&oppenheimer.id, 600.0, 10800.0).unwrap();
        let cw = mgr
            .query_poster_wall(&PosterWallQuery {
                continue_watching: Some(true),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(cw.len(), 1);
        assert_eq!(cw[0].id, oppenheimer.id);
        assert_eq!(cw[0].resume_pos_secs, 600.0);

        // Re-scanning must preserve resume progress
        let report2 = mgr.scan_source(&source.id).await.unwrap();
        assert_eq!(report2.added_or_updated, 2);
        let resume = mgr.get_resume_position(&oppenheimer.id).unwrap().unwrap();
        assert_eq!(resume.resume_pos_secs, 600.0);
    }

    #[test]
    fn register_single_local_file_with_subtitles() {
        let tmp = TempDirGuard::new("single_file");
        let vid = tmp.0.join("Blade.Runner.2049.2017.2160p.HDR10.BluRay.mkv");
        let sub = tmp.0.join("Blade.Runner.2049.2017.2160p.HDR10.BluRay.srt");
        fs::write(&vid, b"video").unwrap();
        fs::write(&sub, b"sub").unwrap();

        let mgr = LibraryManager::in_memory(None).unwrap();
        let item = mgr.register_local_file(&vid).unwrap();
        assert_eq!(item.title, "Blade Runner 2049");
        assert_eq!(item.year, Some(2017));
        assert_eq!(item.subtitles.len(), 1);
        assert!(item.badges.contains(&"4K".to_string()));
        assert!(item.badges.contains(&"HDR10".to_string()));
    }
}
