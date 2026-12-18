use crate::error::{LibraryError, Result};
use chrono::{DateTime, Utc};
use quick_xml::events::Event;
use quick_xml::Reader;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;
use url::Url;
use walkdir::WalkDir;

pub const MEDIA_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "avi", "mov", "ts", "m2ts", "webm", "iso", "bdmv",
];

pub const SUBTITLE_EXTENSIONS: &[&str] = &["ass", "srt", "sup", "vtt"];

/// Supported virtual filesystem / media server source protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceKind {
    Local,
    Smb,
    WebDav,
    Emby,
    Jellyfin,
    Plex,
    OpenList,
}

impl SourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::Smb => "Smb",
            Self::WebDav => "WebDav",
            Self::Emby => "Emby",
            Self::Jellyfin => "Jellyfin",
            Self::Plex => "Plex",
            Self::OpenList => "OpenList",
        }
    }
}

impl fmt::Display for SourceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SourceKind {
    type Err = LibraryError;

    fn from_str(s: &str) -> Result<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "local" => Ok(Self::Local),
            "smb" | "cifs" | "unc" => Ok(Self::Smb),
            "webdav" | "dav" => Ok(Self::WebDav),
            "emby" => Ok(Self::Emby),
            "jellyfin" => Ok(Self::Jellyfin),
            "plex" => Ok(Self::Plex),
            "openlist" | "alist" => Ok(Self::OpenList),
            other => Err(LibraryError::InvalidConfig(format!(
                "unknown source kind: {other}"
            ))),
        }
    }
}

/// Configuration for a media source stored in the library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaSource {
    pub id: String,
    pub name: String,
    pub kind: SourceKind,
    /// Local directory path, UNC path (`\\server\share`), or HTTP(S) endpoint URL.
    pub uri: String,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Bearer token (WebDAV/OpenList) or API key (Emby/Jellyfin/Plex).
    pub token: Option<String>,
    /// Optional server library ID (Emby/Jellyfin ParentId, Plex section ID) or OpenList subpath.
    pub library_id: Option<String>,
    pub enabled: bool,
    pub created_at: String,
    pub last_scanned_at: Option<String>,
}

impl MediaSource {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: SourceKind,
        uri: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            uri: uri.into(),
            username: None,
            password: None,
            token: None,
            library_id: None,
            enabled: true,
            created_at: Utc::now().to_rfc3339(),
            last_scanned_at: None,
        }
    }
}

/// A discovered file or directory entry from any VFS backend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VfsEntry {
    pub source_id: String,
    pub name: String,
    pub path: String,
    pub playback_url: String,
    pub size_bytes: u64,
    pub is_dir: bool,
    pub modified_at: Option<String>,
    pub mime_type: Option<String>,
    pub subtitles: Vec<String>,
    pub external_id: Option<String>,
    pub duration_secs: Option<f64>,
}

/// Returns true if the filename has a supported video/media container extension.
pub fn is_media_file(name: &str) -> bool {
    extension_lower(name)
        .map(|ext| MEDIA_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false)
}

/// Returns true if the filename has a supported external subtitle extension.
pub fn is_subtitle_file(name: &str) -> bool {
    extension_lower(name)
        .map(|ext| SUBTITLE_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false)
}

fn extension_lower(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let (_, ext) = base.rsplit_once('.')?;
    Some(ext.to_ascii_lowercase())
}

fn file_stem_lower(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_ascii_lowercase(),
        _ => base.to_ascii_lowercase(),
    }
}

/// Normalize `smb://host/share/path` into Windows UNC `\\host\share\path` if needed.
pub fn normalize_smb_path(uri: &str) -> PathBuf {
    let trimmed = uri.trim();
    if let Some(rest) = trimmed
        .strip_prefix("smb://")
        .or_else(|| trimmed.strip_prefix("SMB://"))
    {
        let normalized = rest.trim_start_matches('/').replace('/', "\\");
        return PathBuf::from(format!(r"\\{normalized}"));
    }
    PathBuf::from(trimmed)
}

/// Build the OpenList / AList WebDAV endpoint URL from a base URL and optional subpath.
pub fn openlist_webdav_url(base_url: &str, subpath: Option<&str>) -> Result<String> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(LibraryError::InvalidConfig(
            "OpenList base URL cannot be empty".to_string(),
        ));
    }
    let mut url = Url::parse(trimmed)?;
    let existing_path = url.path().trim_end_matches('/').to_string();
    let dav_base = if existing_path.ends_with("/dav") || existing_path.contains("/dav/") {
        existing_path
    } else if existing_path.is_empty() || existing_path == "/" {
        "/dav".to_string()
    } else {
        format!("{existing_path}/dav")
    };

    let full_path = match subpath.map(|s| s.trim().trim_matches('/')) {
        Some(sub) if !sub.is_empty() => format!("{dav_base}/{sub}/"),
        _ => format!("{dav_base}/"),
    };
    url.set_path(&full_path);
    Ok(url.to_string())
}

/// Discover sibling subtitle files (`.ass`, `.srt`, `.sup`, `.vtt`) next to a local video file.
pub fn discover_sibling_subtitles(video_path: &Path) -> Vec<String> {
    let Some(parent) = video_path.parent() else {
        return Vec::new();
    };
    let Some(video_name) = video_path.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };
    let video_stem = file_stem_lower(video_name);

    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };

    let mut video_count = 0usize;
    let mut all_subs: Vec<(String, PathBuf)> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if is_media_file(name) {
            video_count += 1;
        } else if is_subtitle_file(name) {
            all_subs.push((name.to_string(), path));
        }
    }

    let mut matched = match_subtitles_for_video(&video_stem, video_count, &all_subs);
    matched.sort();
    matched
}

fn match_subtitles_for_video(
    video_stem_lower: &str,
    videos_in_dir: usize,
    subs_in_dir: &[(String, PathBuf)],
) -> Vec<String> {
    let mut out = Vec::new();
    for (sub_name, sub_path) in subs_in_dir {
        let sub_stem = file_stem_lower(sub_name);
        let prefix_match = sub_stem == video_stem_lower
            || sub_stem.starts_with(&format!("{video_stem_lower}."))
            || sub_stem.starts_with(&format!("{video_stem_lower}_"))
            || sub_stem.starts_with(&format!("{video_stem_lower}-"))
            || sub_stem.starts_with(&format!("{video_stem_lower} "));
        if prefix_match || videos_in_dir == 1 {
            out.push(sub_path.to_string_lossy().to_string());
        }
    }
    out
}

/// Synchronously scan a local or SMB (UNC) directory recursively for media files and sibling subtitles.
pub fn scan_local_dir(root: &Path, source_id: &str) -> Result<Vec<VfsEntry>> {
    if !root.exists() {
        return Err(LibraryError::NotFound(format!(
            "media directory does not exist: {}",
            root.display()
        )));
    }

    // Group discovered media files and subtitles by parent directory for sibling subtitle matching
    type ScannedVideo = (String, PathBuf, u64, Option<String>);
    let mut dir_videos: HashMap<PathBuf, Vec<ScannedVideo>> = HashMap::new();
    let mut dir_subs: HashMap<PathBuf, Vec<(String, PathBuf)>> = HashMap::new();

    for entry in WalkDir::new(root).follow_links(false).into_iter().flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        let Some(name) = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let parent = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| root.to_path_buf());

        if is_media_file(&name) {
            let meta = std::fs::metadata(&path).ok();
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified_at = meta
                .and_then(|m| m.modified().ok())
                .map(|t| DateTime::<Utc>::from(t).to_rfc3339());
            dir_videos
                .entry(parent)
                .or_default()
                .push((name, path, size, modified_at));
        } else if is_subtitle_file(&name) {
            dir_subs.entry(parent).or_default().push((name, path));
        }
    }

    let mut results = Vec::new();
    for (dir, videos) in dir_videos {
        let video_count = videos.len();
        let subs = dir_subs.get(&dir).map(Vec::as_slice).unwrap_or(&[]);

        for (name, path, size_bytes, modified_at) in videos {
            let video_stem = file_stem_lower(&name);
            let mut matched_subs = match_subtitles_for_video(&video_stem, video_count, subs);
            matched_subs.sort();
            let path_str = path.to_string_lossy().to_string();

            results.push(VfsEntry {
                source_id: source_id.to_string(),
                name,
                path: path_str.clone(),
                playback_url: path_str,
                size_bytes,
                is_dir: false,
                modified_at,
                mime_type: None,
                subtitles: matched_subs,
                external_id: None,
                duration_secs: None,
            });
        }
    }

    results.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(results)
}

/// Async VFS client unifying Local, SMB, WebDAV, OpenList, Emby, Jellyfin, and Plex sources.
#[derive(Debug, Clone)]
pub struct VfsClient {
    http: reqwest::Client,
    max_webdav_depth: usize,
}

impl Default for VfsClient {
    fn default() -> Self {
        Self::new()
    }
}

impl VfsClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent("KuroPlay/0.1 (kuro-library)")
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest client");
        Self {
            http,
            max_webdav_depth: 5,
        }
    }

    pub fn with_max_webdav_depth(mut self, depth: usize) -> Self {
        self.max_webdav_depth = depth;
        self
    }

    /// Scan all media entries for a configured `MediaSource`.
    pub async fn scan_source(&self, source: &MediaSource) -> Result<Vec<VfsEntry>> {
        match source.kind {
            SourceKind::Local => {
                let root = PathBuf::from(source.uri.trim());
                let sid = source.id.clone();
                tokio::task::spawn_blocking(move || scan_local_dir(&root, &sid))
                    .await
                    .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))?
            }
            SourceKind::Smb => {
                let root = normalize_smb_path(&source.uri);
                let sid = source.id.clone();
                tokio::task::spawn_blocking(move || scan_local_dir(&root, &sid))
                    .await
                    .map_err(|e| LibraryError::Io(std::io::Error::other(e.to_string())))?
            }
            SourceKind::WebDav => {
                self.scan_webdav_recursive(source, &source.uri, self.max_webdav_depth)
                    .await
            }
            SourceKind::OpenList => {
                let dav_url = openlist_webdav_url(&source.uri, source.library_id.as_deref())?;
                self.scan_webdav_recursive(source, &dav_url, self.max_webdav_depth)
                    .await
            }
            SourceKind::Emby | SourceKind::Jellyfin => self.scan_emby_or_jellyfin(source).await,
            SourceKind::Plex => self.scan_plex(source).await,
        }
    }

    /// Perform a WebDAV `PROPFIND` (Depth: 1) listing of a single directory URL.
    pub async fn list_webdav_dir(
        &self,
        source: &MediaSource,
        dir_url: &str,
    ) -> Result<Vec<VfsEntry>> {
        const PROPFIND_BODY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<D:propfind xmlns:D="DAV:">
  <D:prop>
    <D:displayname/>
    <D:getcontentlength/>
    <D:getcontenttype/>
    <D:getlastmodified/>
    <D:resourcetype/>
  </D:prop>
</D:propfind>"#;

        let method = Method::from_bytes(b"PROPFIND")
            .map_err(|e| LibraryError::InvalidConfig(e.to_string()))?;

        let mut req = self
            .http
            .request(method, dir_url)
            .header("Depth", "1")
            .header("Content-Type", "application/xml; charset=utf-8")
            .body(PROPFIND_BODY);

        if let Some(token) = source.token.as_deref().filter(|t| !t.trim().is_empty()) {
            req = req.bearer_auth(token.trim());
        } else if let Some(user) = source.username.as_deref().filter(|u| !u.is_empty()) {
            req = req.basic_auth(user, source.password.as_deref());
        }

        let resp = req.send().await?.error_for_status()?;
        let body = resp.text().await?;
        parse_webdav_propfind_xml(&body, dir_url, &source.id)
    }

    async fn scan_webdav_recursive(
        &self,
        source: &MediaSource,
        root_url: &str,
        max_depth: usize,
    ) -> Result<Vec<VfsEntry>> {
        let mut queue: Vec<(String, usize)> = vec![(root_url.to_string(), 0)];
        let mut visited: HashSet<String> = HashSet::new();
        let mut media_entries = Vec::new();

        while let Some((dir_url, depth)) = queue.pop() {
            let norm = dir_url.trim_end_matches('/').to_string();
            if !visited.insert(norm) {
                continue;
            }
            let listing = self.list_webdav_dir(source, &dir_url).await?;
            for entry in listing {
                if entry.is_dir {
                    if depth < max_depth {
                        queue.push((entry.playback_url, depth + 1));
                    }
                } else if is_media_file(&entry.name) {
                    media_entries.push(entry);
                }
            }
        }

        media_entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(media_entries)
    }

    /// Query Emby or Jellyfin `/Items` REST API and build direct stream playback URLs.
    pub async fn scan_emby_or_jellyfin(&self, source: &MediaSource) -> Result<Vec<VfsEntry>> {
        let base = source.uri.trim().trim_end_matches('/');
        if base.is_empty() {
            return Err(LibraryError::InvalidConfig(
                "Emby/Jellyfin server URL cannot be empty".to_string(),
            ));
        }

        let mut url = Url::parse(&format!("{base}/Items"))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("Recursive", "true");
            pairs.append_pair("IncludeItemTypes", "Movie,Episode");
            pairs.append_pair("Fields", "Path,MediaSources,Overview,RunTimeTicks");
            if let Some(lib_id) = source
                .library_id
                .as_deref()
                .filter(|s| !s.trim().is_empty())
            {
                pairs.append_pair("ParentId", lib_id.trim());
            }
            if let Some(token) = source.token.as_deref().filter(|s| !s.trim().is_empty()) {
                pairs.append_pair("api_key", token.trim());
            }
        }

        let mut req = self.http.get(url);
        if let Some(token) = source.token.as_deref().filter(|s| !s.trim().is_empty()) {
            req = req.header("X-Emby-Token", token.trim());
        }

        let resp = req.send().await?.error_for_status()?;
        let body = resp.text().await?;
        parse_emby_items_json(&body, base, source.token.as_deref(), &source.id)
    }

    /// Query Plex library items and construct direct stream URLs.
    pub async fn scan_plex(&self, source: &MediaSource) -> Result<Vec<VfsEntry>> {
        let base = source.uri.trim().trim_end_matches('/');
        if base.is_empty() {
            return Err(LibraryError::InvalidConfig(
                "Plex server URL cannot be empty".to_string(),
            ));
        }
        let endpoint = match source
            .library_id
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            Some(section) => format!("{base}/library/sections/{}/all", section.trim()),
            None => format!("{base}/library/recentlyAdded"),
        };

        let mut req = self
            .http
            .get(&endpoint)
            .header("Accept", "application/json");
        if let Some(token) = source.token.as_deref().filter(|s| !s.trim().is_empty()) {
            req = req.header("X-Plex-Token", token.trim());
        }

        let resp = req.send().await?.error_for_status()?;
        let body = resp.text().await?;
        parse_plex_items_json(&body, base, source.token.as_deref(), &source.id)
    }
}

/// Build an Emby/Jellyfin static direct-play stream URL (zero transcoding).
pub fn build_emby_direct_stream_url(
    base_url: &str,
    item_id: &str,
    api_key: Option<&str>,
) -> String {
    let base = base_url.trim().trim_end_matches('/');
    match api_key.map(str::trim).filter(|k| !k.is_empty()) {
        Some(key) => format!("{base}/Videos/{item_id}/stream?static=true&api_key={key}"),
        None => format!("{base}/Videos/{item_id}/stream?static=true"),
    }
}

/// Parse an Emby or Jellyfin `/Items` JSON payload into `VfsEntry` items.
pub fn parse_emby_items_json(
    json: &str,
    base_url: &str,
    api_key: Option<&str>,
    source_id: &str,
) -> Result<Vec<VfsEntry>> {
    #[derive(Deserialize)]
    struct EmbyMediaSource {
        #[serde(rename = "Size")]
        size: Option<u64>,
        #[serde(rename = "Path")]
        path: Option<String>,
    }

    #[derive(Deserialize)]
    struct EmbyItem {
        #[serde(rename = "Id")]
        id: String,
        #[serde(rename = "Name")]
        name: Option<String>,
        #[serde(rename = "Path")]
        path: Option<String>,
        #[serde(rename = "RunTimeTicks")]
        runtime_ticks: Option<u64>,
        #[serde(rename = "DateCreated")]
        date_created: Option<String>,
        #[serde(rename = "MediaSources")]
        media_sources: Option<Vec<EmbyMediaSource>>,
    }

    #[derive(Deserialize)]
    struct EmbyResponse {
        #[serde(rename = "Items", default)]
        items: Vec<EmbyItem>,
    }

    let parsed: EmbyResponse = serde_json::from_str(json)?;
    let mut entries = Vec::with_capacity(parsed.items.len());

    for item in parsed.items {
        let first_src = item.media_sources.as_ref().and_then(|v| v.first());
        let raw_path = item
            .path
            .clone()
            .or_else(|| first_src.and_then(|s| s.path.clone()))
            .unwrap_or_else(|| format!("/emby/{}", item.id));
        let display_name = raw_path
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(item.name.clone())
            .unwrap_or_else(|| item.id.clone());

        let size_bytes = first_src.and_then(|s| s.size).unwrap_or(0);
        let duration_secs = item.runtime_ticks.map(|ticks| ticks as f64 / 10_000_000.0);
        let playback_url = build_emby_direct_stream_url(base_url, &item.id, api_key);

        entries.push(VfsEntry {
            source_id: source_id.to_string(),
            name: display_name,
            path: raw_path,
            playback_url,
            size_bytes,
            is_dir: false,
            modified_at: item.date_created,
            mime_type: Some("video/*".to_string()),
            subtitles: Vec::new(),
            external_id: Some(item.id),
            duration_secs,
        });
    }

    Ok(entries)
}

/// Parse a Plex MediaContainer JSON payload into `VfsEntry` items.
pub fn parse_plex_items_json(
    json: &str,
    base_url: &str,
    token: Option<&str>,
    source_id: &str,
) -> Result<Vec<VfsEntry>> {
    #[derive(Deserialize)]
    struct PlexPart {
        key: Option<String>,
        file: Option<String>,
        size: Option<u64>,
    }
    #[derive(Deserialize)]
    struct PlexMedia {
        #[serde(rename = "Part", default)]
        part: Vec<PlexPart>,
    }
    #[derive(Deserialize)]
    struct PlexMetadata {
        #[serde(rename = "ratingKey")]
        rating_key: Option<String>,
        title: Option<String>,
        duration: Option<u64>,
        #[serde(rename = "Media", default)]
        media: Vec<PlexMedia>,
    }
    #[derive(Deserialize)]
    struct PlexContainer {
        #[serde(rename = "Metadata", default)]
        metadata: Vec<PlexMetadata>,
    }
    #[derive(Deserialize)]
    struct PlexRoot {
        #[serde(rename = "MediaContainer")]
        container: PlexContainer,
    }

    let root: PlexRoot = serde_json::from_str(json)?;
    let base = base_url.trim().trim_end_matches('/');
    let mut entries = Vec::new();

    for meta in root.container.metadata {
        let Some(part) = meta.media.first().and_then(|m| m.part.first()) else {
            continue;
        };
        let Some(part_key) = part.key.as_deref() else {
            continue;
        };
        let playback_url = match token.map(str::trim).filter(|t| !t.is_empty()) {
            Some(tok) => format!("{base}{part_key}?X-Plex-Token={tok}"),
            None => format!("{base}{part_key}"),
        };
        let path = part.file.clone().unwrap_or_else(|| part_key.to_string());
        let name = path
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(meta.title)
            .unwrap_or_else(|| "plex-item".to_string());

        entries.push(VfsEntry {
            source_id: source_id.to_string(),
            name,
            path,
            playback_url,
            size_bytes: part.size.unwrap_or(0),
            is_dir: false,
            modified_at: None,
            mime_type: Some("video/*".to_string()),
            subtitles: Vec::new(),
            external_id: meta.rating_key,
            duration_secs: meta.duration.map(|ms| ms as f64 / 1000.0),
        });
    }

    Ok(entries)
}

#[derive(Default)]
struct RawDavResponse {
    href: String,
    displayname: Option<String>,
    content_length: u64,
    content_type: Option<String>,
    last_modified: Option<String>,
    is_collection: bool,
}

/// Parse a WebDAV `PROPFIND` (Depth: 1) multistatus XML response into `VfsEntry` items.
///
/// Handles any XML namespace prefix (`D:`, `d:`, `dav:`, or default namespace), decodes
/// percent-encoded UTF-8 paths (such as CJK filenames on OpenList/AList/CloudDrive2/NAS),
/// skips the queried directory self-entry, and links sibling subtitle URLs to video entries.
pub fn parse_webdav_propfind_xml(
    xml: &str,
    base_url: &str,
    source_id: &str,
) -> Result<Vec<VfsEntry>> {
    let base = Url::parse(base_url)?;
    let base_norm_path = normalize_dav_path(&percent_decode(base.path()));

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut buf = Vec::new();
    let mut responses: Vec<RawDavResponse> = Vec::new();
    let mut current: Option<RawDavResponse> = None;
    let mut active_tag: Option<String> = None;
    let mut in_resourcetype = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let local = local_xml_name(e.name().as_ref());
                match local.as_str() {
                    "response" => {
                        current = Some(RawDavResponse::default());
                    }
                    "resourcetype" => {
                        in_resourcetype = true;
                    }
                    "collection" if in_resourcetype => {
                        if let Some(resp) = current.as_mut() {
                            resp.is_collection = true;
                        }
                    }
                    "href" | "displayname" | "getcontentlength" | "getcontenttype"
                    | "getlastmodified" => {
                        active_tag = Some(local);
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let local = local_xml_name(e.name().as_ref());
                if local == "collection" && in_resourcetype {
                    if let Some(resp) = current.as_mut() {
                        resp.is_collection = true;
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if let (Some(resp), Some(tag)) = (current.as_mut(), active_tag.as_deref()) {
                    let text = e
                        .unescape()
                        .map_err(|err| LibraryError::Xml(err.to_string()))?
                        .into_owned();
                    match tag {
                        "href" => resp.href.push_str(&text),
                        "displayname" if !text.is_empty() => {
                            resp.displayname = Some(text);
                        }
                        "getcontentlength" => {
                            if let Ok(len) = text.trim().parse::<u64>() {
                                resp.content_length = len;
                            }
                        }
                        "getcontenttype" if !text.is_empty() => {
                            resp.content_type = Some(text);
                        }
                        "getlastmodified" if !text.is_empty() => {
                            resp.last_modified = Some(text);
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::End(e)) => {
                let local = local_xml_name(e.name().as_ref());
                match local.as_str() {
                    "response" => {
                        if let Some(resp) = current.take() {
                            responses.push(resp);
                        }
                        active_tag = None;
                        in_resourcetype = false;
                    }
                    "resourcetype" => {
                        in_resourcetype = false;
                    }
                    "href" | "displayname" | "getcontentlength" | "getcontenttype"
                    | "getlastmodified" => {
                        active_tag = None;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => return Err(LibraryError::Xml(err.to_string())),
            _ => {}
        }
        buf.clear();
    }

    let mut entries = Vec::new();
    let mut dir_subtitles: Vec<(String, String)> = Vec::new();

    for raw in responses {
        if raw.href.trim().is_empty() {
            continue;
        }
        let resolved = base.join(raw.href.trim())?;
        let decoded_path = percent_decode(resolved.path());
        let norm_path = normalize_dav_path(&decoded_path);

        // Skip the directory itself returned by Depth: 1
        if norm_path == base_norm_path {
            continue;
        }

        let is_dir = raw.is_collection || raw.href.trim_end().ends_with('/');
        let derived_name = norm_path
            .rsplit('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or_default()
            .to_string();
        let name = raw
            .displayname
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(derived_name);

        let playback_url = resolved.to_string();

        if !is_dir && is_subtitle_file(&name) {
            dir_subtitles.push((name.clone(), playback_url.clone()));
        }

        entries.push(VfsEntry {
            source_id: source_id.to_string(),
            name,
            path: decoded_path,
            playback_url,
            size_bytes: raw.content_length,
            is_dir,
            modified_at: raw.last_modified,
            mime_type: raw.content_type,
            subtitles: Vec::new(),
            external_id: None,
            duration_secs: None,
        });
    }

    // Link sibling subtitles to video files within the same WebDAV directory listing
    let video_count = entries
        .iter()
        .filter(|e| !e.is_dir && is_media_file(&e.name))
        .count();
    if video_count > 0 && !dir_subtitles.is_empty() {
        for entry in &mut entries {
            if entry.is_dir || !is_media_file(&entry.name) {
                continue;
            }
            let vstem = file_stem_lower(&entry.name);
            let mut matched: Vec<String> = dir_subtitles
                .iter()
                .filter(|(sub_name, _)| {
                    let sstem = file_stem_lower(sub_name);
                    sstem == vstem
                        || sstem.starts_with(&format!("{vstem}."))
                        || sstem.starts_with(&format!("{vstem}_"))
                        || sstem.starts_with(&format!("{vstem}-"))
                        || sstem.starts_with(&format!("{vstem} "))
                        || video_count == 1
                })
                .map(|(_, url)| url.clone())
                .collect();
            matched.sort();
            entry.subtitles = matched;
        }
    }

    Ok(entries)
}

fn local_xml_name(raw: &[u8]) -> String {
    let s = std::str::from_utf8(raw).unwrap_or_default();
    let local = s.rsplit(':').next().unwrap_or(s);
    local.to_ascii_lowercase()
}

fn normalize_dav_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        "/".to_string()
    } else {
        trimmed.to_string()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);
    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let dir = std::env::temp_dir().join(format!(
                "kuro_vfs_{}_{}_{}",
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

    #[test]
    fn parses_webdav_propfind_xml_with_cjk_and_subtitles() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
  <D:response>
    <D:href>/dav/Anime/</D:href>
    <D:propstat>
      <D:prop>
        <D:resourcetype><D:collection/></D:resourcetype>
        <D:displayname>Anime</D:displayname>
      </D:prop>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
  <D:response>
    <D:href>/dav/Anime/S01/</D:href>
    <D:propstat>
      <D:prop>
        <D:resourcetype><D:collection/></D:resourcetype>
      </D:prop>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
  <D:response>
    <D:href>/dav/Anime/%E8%91%AC%E9%80%81%E7%9A%84%E8%8A%99%E8%8E%89%E8%8E%B2%20-%2004%20%5B1080p%5D.mkv</D:href>
    <D:propstat>
      <D:prop>
        <D:resourcetype/>
        <D:getcontentlength>1845493760</D:getcontentlength>
        <D:getcontenttype>video/x-matroska</D:getcontenttype>
        <D:getlastmodified>Thu, 18 Dec 2026 02:00:00 GMT</D:getlastmodified>
      </D:prop>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
  <D:response>
    <D:href>/dav/Anime/%E8%91%AC%E9%80%81%E7%9A%84%E8%8A%99%E8%8E%89%E8%8E%B2%20-%2004%20%5B1080p%5D.zh-CN.ass</D:href>
    <D:propstat>
      <D:prop>
        <D:resourcetype/>
        <D:getcontentlength>98304</D:getcontentlength>
      </D:prop>
      <D:status>HTTP/1.1 200 OK</D:status>
    </D:propstat>
  </D:response>
</D:multistatus>"#;

        let entries =
            parse_webdav_propfind_xml(xml, "http://192.168.50.2:5244/dav/Anime/", "src-openlist")
                .unwrap();

        // Self entry `/dav/Anime/` must be excluded -> 3 children: S01 dir, mkv, ass
        assert_eq!(entries.len(), 3);

        let dir = entries.iter().find(|e| e.is_dir).unwrap();
        assert_eq!(dir.name, "S01");
        assert_eq!(dir.playback_url, "http://192.168.50.2:5244/dav/Anime/S01/");

        let video = entries.iter().find(|e| e.name.ends_with(".mkv")).unwrap();
        assert_eq!(video.name, "葬送的芙莉莲 - 04 [1080p].mkv");
        assert_eq!(video.size_bytes, 1_845_493_760);
        assert_eq!(video.mime_type.as_deref(), Some("video/x-matroska"));
        assert_eq!(video.subtitles.len(), 1);
        assert!(video.subtitles[0].ends_with(".zh-CN.ass"));
    }

    #[test]
    fn builds_openlist_webdav_url() {
        assert_eq!(
            openlist_webdav_url("http://127.0.0.1:5244", None).unwrap(),
            "http://127.0.0.1:5244/dav/"
        );
        assert_eq!(
            openlist_webdav_url("http://127.0.0.1:5244", Some("/115/4K Movies")).unwrap(),
            "http://127.0.0.1:5244/dav/115/4K%20Movies/"
        );
        assert_eq!(
            openlist_webdav_url("https://nas.local/dav", Some("Anime")).unwrap(),
            "https://nas.local/dav/Anime/"
        );
    }

    #[test]
    fn parses_emby_items_and_builds_direct_stream_url() {
        let json = r#"{
            "Items": [
                {
                    "Id": "emby-item-42",
                    "Name": "Dune: Part Two",
                    "Path": "/media/Movies/Dune.Part.Two.2024.2160p.DV.Remux.mkv",
                    "RunTimeTicks": 99600000000,
                    "DateCreated": "2026-01-02T03:04:05Z",
                    "MediaSources": [
                        { "Size": 65432100000 }
                    ]
                }
            ]
        }"#;
        let entries = parse_emby_items_json(
            json,
            "http://192.168.50.10:8096",
            Some("secret-key"),
            "src-1",
        )
        .unwrap();
        assert_eq!(entries.len(), 1);
        let item = &entries[0];
        assert_eq!(item.name, "Dune.Part.Two.2024.2160p.DV.Remux.mkv");
        assert_eq!(item.size_bytes, 65_432_100_000);
        assert_eq!(item.duration_secs, Some(9960.0));
        assert_eq!(
            item.playback_url,
            "http://192.168.50.10:8096/Videos/emby-item-42/stream?static=true&api_key=secret-key"
        );
    }

    #[test]
    fn scans_local_temp_dir_with_sibling_subtitles() {
        let tmp = TempDirGuard::new("local_scan");
        let movie_dir = tmp.0.join("Dune.Part.Two.2024");
        let anime_dir = tmp.0.join("Frieren");
        fs::create_dir_all(&movie_dir).unwrap();
        fs::create_dir_all(&anime_dir).unwrap();

        // Single-movie folder with both matching & generic subtitle names
        fs::write(
            movie_dir.join("Dune.Part.Two.2024.2160p.DV.Remux.mkv"),
            b"fake-mkv",
        )
        .unwrap();
        fs::write(
            movie_dir.join("Dune.Part.Two.2024.2160p.DV.Remux.zh-CN.ass"),
            b"ass",
        )
        .unwrap();
        fs::write(movie_dir.join("chinese.srt"), b"srt").unwrap();
        fs::write(movie_dir.join("poster.jpg"), b"jpg").unwrap(); // ignored

        // Multi-episode folder: subtitles must match only their own episode
        fs::write(anime_dir.join("Frieren - 01.mkv"), b"ep1").unwrap();
        fs::write(anime_dir.join("Frieren - 01.chs.ass"), b"sub1").unwrap();
        fs::write(anime_dir.join("Frieren - 02.mkv"), b"ep2").unwrap();
        fs::write(anime_dir.join("Frieren - 02.vtt"), b"sub2").unwrap();

        let entries = scan_local_dir(&tmp.0, "src-local").unwrap();
        assert_eq!(entries.len(), 3);

        let dune = entries.iter().find(|e| e.name.contains("Dune")).unwrap();
        assert_eq!(dune.subtitles.len(), 2);

        let ep1 = entries
            .iter()
            .find(|e| e.name == "Frieren - 01.mkv")
            .unwrap();
        assert_eq!(ep1.subtitles.len(), 1);
        assert!(ep1.subtitles[0].ends_with("Frieren - 01.chs.ass"));

        let ep2 = entries
            .iter()
            .find(|e| e.name == "Frieren - 02.mkv")
            .unwrap();
        assert_eq!(ep2.subtitles.len(), 1);
        assert!(ep2.subtitles[0].ends_with("Frieren - 02.vtt"));
    }

    #[test]
    fn normalizes_smb_uri_to_unc() {
        let unc = normalize_smb_path("smb://192.168.50.2/Media/4K");
        assert_eq!(unc, PathBuf::from(r"\\192.168.50.2\Media\4K"));
    }
}
