//! # kuro-core
//!
//! UI-agnostic headless facade for **KuroPlay**.
//!
//! Orchestrates:
//! - [`kuro_mpv`] — Dynamic `libmpv-2.dll` v0.40+ controller, Auto-Quality Engine (Native HDR/DV,
//!   RTX VSR + True HDR, Anime4K/ArtCNN), OLED Burn-in Shield, and `Shift+I` telemetry.
//! - [`kuro_library`] — Bilingual filename parser, multi-source VFS (Local/SMB/WebDAV/OpenList/
//!   Emby/Jellyfin/Plex), SQLite WAL poster-wall store, and TMDB zh-CN metadata scraper.
//! - [`kuro_plugins`] — Local AI Subtitle slot (Whisper + OpenAI-compatible local LLM -> bilingual
//!   OLED `.ass`), Frame Interpolation slot (`mpv` smooth / VapourSynth RIFE), and GLSL Shader Rack.
//!
//! Zero UI / Tauri dependencies — can be embedded in Tauri, CLI tools, or headless daemons.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::{debug, warn};

pub use kuro_library as library;
pub use kuro_mpv as mpv;
pub use kuro_plugins as plugins;

pub use kuro_library::{
    ItemPlaybackOverrides, LibraryManager, MediaItem, MediaKind, MediaSource, ParsedMedia,
    PosterWallQuery, ResumeRecord, ScanReport, SourceKind, TmdbMetadata,
};
pub use kuro_mpv::{
    detect_hardware_profile, AutoQualityEngine, BackendMode, GpuVendor, HardwareProfile,
    MediaProbe, MpvConfig, MpvController, OledShieldConfig, PlaybackState, PlaybackStats,
    QualityMode, QualityPlan,
};
pub use kuro_plugins::{
    AiSubtitleConfig, AiSubtitleResult, InterpolationConfig, InterpolationMode, PluginCategory,
    PluginRegistry, PluginSlotInfo, PluginStatus, RuntimeTools, ShaderPreset, ShaderRackConfig,
    SLOT_AI_SUBTITLE, SLOT_FRAME_INTERPOLATION, SLOT_GLSL_SHADERS,
};

/// Unified error type for headless [`KuroCore`] operations.
#[derive(Debug, Error)]
pub enum KuroCoreError {
    #[error("mpv engine error: {0}")]
    Mpv(#[from] kuro_mpv::MpvError),

    #[error("library error: {0}")]
    Library(#[from] kuro_library::LibraryError),

    #[error("plugin error: {0}")]
    Plugin(#[from] kuro_plugins::PluginError),

    #[error("ai subtitle error: {0}")]
    AiSubtitle(#[from] kuro_plugins::AiSubtitleError),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    #[error("internal lock poisoned: {0}")]
    LockPoisoned(&'static str),
}

/// Convenience result alias for [`KuroCore`].
pub type Result<T> = std::result::Result<T, KuroCoreError>;

/// Initialization options for [`KuroCore`].
#[derive(Debug, Clone)]
pub struct KuroCoreConfig {
    /// Directory for persistent database, generated VapourSynth scripts, and shader cache.
    pub data_dir: PathBuf,
    /// Optional explicit SQLite database path. `None` runs an in-memory database.
    pub db_path: Option<PathBuf>,
    /// Optional TMDB API key for zh-CN metadata scraping.
    pub tmdb_api_key: Option<String>,
    /// `libmpv` initialization options (DLL search override, initial HWND, OLED shield).
    pub mpv: MpvConfig,
}

impl Default for KuroCoreConfig {
    fn default() -> Self {
        let data_dir = default_data_dir();
        let db_path = Some(data_dir.join("library.db"));
        let tmdb_api_key = std::env::var("TMDB_API_KEY")
            .ok()
            .filter(|v| !v.trim().is_empty());
        Self {
            data_dir,
            db_path,
            tmdb_api_key,
            mpv: MpvConfig::default(),
        }
    }
}

impl KuroCoreConfig {
    /// Creates an ephemeral in-memory configuration suited for unit/integration tests.
    pub fn in_memory() -> Self {
        Self {
            data_dir: std::env::temp_dir().join("kuroplay-test"),
            db_path: None,
            tmdb_api_key: None,
            mpv: MpvConfig::default(),
        }
    }
}

/// Outcome returned after loading a media path or URL into `libmpv`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoadMediaOutcome {
    pub parsed: ParsedMedia,
    pub probe: MediaProbe,
    pub quality_plan: QualityPlan,
    pub state: PlaybackState,
    pub stats: PlaybackStats,
}

/// Snapshot of overall headless core capabilities and runtime state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreBootstrap {
    pub app_name: String,
    pub version: String,
    pub mpv_live: bool,
    pub mpv_backend_mode: BackendMode,
    pub mpv_api_version: Option<String>,
    pub mpv_dll_path: Option<String>,
    pub mpv_unavailable_reason: Option<String>,
    pub tmdb_configured: bool,
    pub hardware: HardwareProfile,
    pub state: PlaybackState,
    pub stats: PlaybackStats,
    pub sources: Vec<MediaSource>,
    pub plugins: Vec<PluginSlotInfo>,
}

/// UI-agnostic headless orchestrator for KuroPlay.
pub struct KuroCore {
    data_dir: PathBuf,
    mpv: Mutex<MpvController>,
    library: LibraryManager,
    plugins: RwLock<PluginRegistry>,
    last_probe: RwLock<MediaProbe>,
}

impl KuroCore {
    /// Initializes `KuroCore` with persistent SQLite WAL storage (or in-memory if `db_path` is `None`).
    pub fn new(config: KuroCoreConfig) -> Result<Self> {
        if config.db_path.is_some() {
            std::fs::create_dir_all(&config.data_dir)?;
        }

        let library = match &config.db_path {
            Some(path) => LibraryManager::open(path, config.tmdb_api_key.clone())?,
            None => LibraryManager::in_memory(config.tmdb_api_key.clone())?,
        };

        let mpv = MpvController::new(config.mpv);
        let plugins = PluginRegistry::new();

        Ok(Self {
            data_dir: config.data_dir,
            mpv: Mutex::new(mpv),
            library,
            plugins: RwLock::new(plugins),
            last_probe: RwLock::new(default_media_probe()),
        })
    }

    /// Creates a self-contained in-memory [`KuroCore`] instance (ideal for tests and previews).
    pub fn in_memory() -> Result<Self> {
        Self::new(KuroCoreConfig::in_memory())
    }

    /// Returns the resolved application data directory.
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Direct reference to the thread-safe [`LibraryManager`].
    pub fn library(&self) -> &LibraryManager {
        &self.library
    }

    /// Collects a full bootstrap snapshot for UI/CLI startup.
    pub fn bootstrap(&self) -> Result<CoreBootstrap> {
        let (
            mpv_live,
            mpv_backend_mode,
            mpv_api_version,
            mpv_dll_path,
            mpv_unavailable_reason,
            hardware,
            state,
            stats,
        ) = {
            let mpv = self.lock_mpv()?;
            (
                mpv.is_live(),
                mpv.backend_mode(),
                mpv.api_version().map(|(maj, min)| format!("{maj}.{min}")),
                mpv.dll_path().map(|p| p.display().to_string()),
                mpv.unavailable_reason().map(str::to_string),
                mpv.hardware().clone(),
                mpv.get_state(),
                mpv.get_stats(),
            )
        };

        let sources = self.library.list_sources()?;
        let plugins = self.list_plugins()?;

        Ok(CoreBootstrap {
            app_name: "KuroPlay".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            mpv_live,
            mpv_backend_mode,
            mpv_api_version,
            mpv_dll_path,
            mpv_unavailable_reason,
            tmdb_configured: self.library.is_tmdb_configured(),
            hardware,
            state,
            stats,
            sources,
            plugins,
        })
    }

    /// Attaches a native window handle (`HWND` on Windows) to `libmpv` via `--wid`.
    pub fn attach_wid(&self, wid: i64) -> Result<()> {
        let mut mpv = self.lock_mpv()?;
        mpv.attach_wid(wid)?;
        Ok(())
    }

    /// Loads a local file path or streaming URL (WebDAV/Emby/Jellyfin/HTTP) into `libmpv`,
    /// automatically applying the Auto-Quality pipeline and active plugin options.
    pub fn load_file(
        &self,
        path: &str,
        quality_mode: Option<QualityMode>,
        probe_override: Option<MediaProbe>,
    ) -> Result<LoadMediaOutcome> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return Err(KuroCoreError::InvalidArgument(
                "media path cannot be empty".to_string(),
            ));
        }

        let parsed = kuro_library::parse_media_filename(trimmed);
        let probe = probe_override.unwrap_or_else(|| probe_from_parsed(&parsed));
        if let Ok(mut guard) = self.last_probe.write() {
            *guard = probe.clone();
        }

        let plugin_options = self.collect_plugin_mpv_options()?;

        let mut mpv = self.lock_mpv()?;
        let requested_mode = quality_mode.unwrap_or_else(|| mpv.get_state().active_quality);
        let quality_plan = mpv.apply_quality_mode(requested_mode, &probe)?;

        for (key, value) in &plugin_options {
            if let Err(err) = mpv.set_property(key, value) {
                debug!(option = %key, error = %err, "deferred/optional plugin mpv property skipped");
            }
        }

        mpv.load_file(trimmed)?;
        let state = mpv.get_state();
        let stats = mpv.get_stats();

        Ok(LoadMediaOutcome {
            parsed,
            probe,
            quality_plan,
            state,
            stats,
        })
    }

    /// Executes a structured playback command against `MpvController`.
    pub fn mpv_command(
        &self,
        action: &str,
        args: Option<&serde_json::Value>,
    ) -> Result<PlaybackState> {
        let mut mpv = self.lock_mpv()?;
        let normalized = action.trim().to_ascii_lowercase();

        match normalized.as_str() {
            "toggle_pause" | "toggle-pause" | "play_pause" => {
                mpv.toggle_pause()?;
            }
            "play" | "resume" => {
                mpv.set_pause(false)?;
            }
            "pause" => {
                mpv.set_pause(true)?;
            }
            "seek" => {
                let seconds =
                    extract_f64(args, &["seconds", "position", "value"]).ok_or_else(|| {
                        KuroCoreError::InvalidArgument("seek requires numeric seconds".into())
                    })?;
                let relative = extract_bool(args, &["relative"]).unwrap_or(false);
                mpv.seek(seconds, relative)?;
            }
            "seek_relative" | "seek-relative" => {
                let seconds =
                    extract_f64(args, &["seconds", "delta", "value"]).ok_or_else(|| {
                        KuroCoreError::InvalidArgument(
                            "seek_relative requires numeric seconds".into(),
                        )
                    })?;
                mpv.seek(seconds, true)?;
            }
            "set_volume" | "volume" => {
                let volume = extract_f64(args, &["volume", "value"]).ok_or_else(|| {
                    KuroCoreError::InvalidArgument("set_volume requires numeric volume".into())
                })?;
                mpv.set_volume(volume)?;
            }
            "set_mute" | "mute" => {
                let muted = extract_bool(args, &["muted", "value"])
                    .unwrap_or_else(|| !mpv.get_state().muted);
                mpv.set_mute(muted)?;
            }
            "set_speed" | "speed" => {
                let speed = extract_f64(args, &["speed", "value"]).ok_or_else(|| {
                    KuroCoreError::InvalidArgument("set_speed requires numeric speed".into())
                })?;
                mpv.set_speed(speed)?;
            }
            "frame_step" | "frame-step" => {
                let backwards = extract_bool(args, &["backwards", "back"]).unwrap_or(false);
                mpv.frame_step(backwards)?;
            }
            "frame_back_step" | "frame-back-step" => {
                mpv.frame_step(true)?;
            }
            "set_ab_loop" | "ab_loop" => {
                let a = extract_f64(args, &["a", "a_secs"]);
                let b = extract_f64(args, &["b", "b_secs"]);
                mpv.set_ab_loop(a, b)?;
            }
            "clear_ab_loop" => {
                mpv.clear_ab_loop()?;
            }
            "set_audio_track" | "audio_track" => {
                let id = extract_i64(args, &["id", "track_id", "value"]);
                mpv.set_audio_track(id)?;
            }
            "set_subtitle_track" | "subtitle_track" => {
                let id = extract_i64(args, &["id", "track_id", "value"]);
                mpv.set_subtitle_track(id)?;
            }
            "add_external_subtitle" | "add_subtitle" => {
                let sub_path = extract_str(args, &["path", "value"]).ok_or_else(|| {
                    KuroCoreError::InvalidArgument("add_subtitle requires string path".into())
                })?;
                mpv.add_external_subtitle(&sub_path)?;
            }
            "set_oled_shield" => {
                let value = args.cloned().unwrap_or(serde_json::Value::Null);
                let cfg: OledShieldConfig = serde_json::from_value(value).map_err(|e| {
                    KuroCoreError::InvalidArgument(format!("invalid OledShieldConfig: {e}"))
                })?;
                mpv.set_oled_shield(cfg)?;
            }
            "stop" => {
                mpv.command(&["stop"])?;
            }
            "raw" => {
                if let Some(cmd_str) = extract_str(args, &["command", "raw", "value"]) {
                    mpv.command_string(&cmd_str)?;
                } else if let Some(arr) = args.and_then(|v| v.as_array()) {
                    let strings: Vec<String> = arr
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect();
                    if strings.is_empty() {
                        return Err(KuroCoreError::InvalidArgument(
                            "raw command array cannot be empty".into(),
                        ));
                    }
                    let refs: Vec<&str> = strings.iter().map(String::as_str).collect();
                    mpv.command(&refs)?;
                } else {
                    return Err(KuroCoreError::InvalidArgument(
                        "raw command requires string or array payload".into(),
                    ));
                }
            }
            other => {
                return Err(KuroCoreError::InvalidArgument(format!(
                    "unsupported mpv command action: {other}"
                )));
            }
        }

        Ok(mpv.get_state())
    }

    /// Switches the active RTX 5090 / OLED quality mode and applies the computed [`QualityPlan`].
    pub fn set_quality_mode(
        &self,
        mode: QualityMode,
        probe: Option<MediaProbe>,
    ) -> Result<QualityPlan> {
        let effective_probe = match probe {
            Some(p) => {
                if let Ok(mut guard) = self.last_probe.write() {
                    *guard = p.clone();
                }
                p
            }
            None => self
                .last_probe
                .read()
                .map(|g| g.clone())
                .unwrap_or_else(|_| default_media_probe()),
        };

        let mut mpv = self.lock_mpv()?;
        let plan = mpv.apply_quality_mode(mode, &effective_probe)?;
        Ok(plan)
    }

    /// Updates OLED burn-in shield parameters in `MpvController`.
    pub fn set_oled_shield(&self, config: OledShieldConfig) -> Result<PlaybackState> {
        let mut mpv = self.lock_mpv()?;
        mpv.set_oled_shield(config)?;
        Ok(mpv.get_state())
    }

    /// Returns live `Shift+I` playback telemetry from `libmpv`.
    pub fn get_stats(&self) -> Result<PlaybackStats> {
        let mpv = self.lock_mpv()?;
        Ok(mpv.get_stats())
    }

    /// Returns the current [`PlaybackState`] snapshot.
    pub fn get_state(&self) -> Result<PlaybackState> {
        let mpv = self.lock_mpv()?;
        Ok(mpv.get_state())
    }

    /// Lists all configured VFS media sources.
    pub fn list_sources(&self) -> Result<Vec<MediaSource>> {
        Ok(self.library.list_sources()?)
    }

    /// Adds or updates a media source in SQLite WAL storage.
    pub fn add_source(&self, source: MediaSource) -> Result<MediaSource> {
        Ok(self.library.add_source(source)?)
    }

    /// Removes a media source by ID.
    pub fn remove_source(&self, source_id: &str) -> Result<bool> {
        Ok(self.library.remove_source(source_id)?)
    }

    /// Scans a configured media source (Local / SMB / WebDAV / OpenList / Emby / Jellyfin / Plex).
    pub async fn scan_source(&self, source_id: &str) -> Result<ScanReport> {
        Ok(self.library.scan_source(source_id).await?)
    }

    /// Queries the poster wall with search, HDR/audio badge, source, anime, or continue-watching filters.
    pub fn query_poster_wall(&self, query: &PosterWallQuery) -> Result<Vec<MediaItem>> {
        Ok(self.library.query_poster_wall(query)?)
    }

    /// Persists playback resume progress for a media item.
    pub fn save_progress(
        &self,
        media_id: &str,
        position_secs: f64,
        duration_secs: f64,
    ) -> Result<ResumeRecord> {
        Ok(self
            .library
            .save_progress(media_id, position_secs, duration_secs)?)
    }

    /// Updates or clears the TMDB API key used for zh-CN poster/metadata scraping.
    pub fn set_tmdb_api_key(&self, api_key: Option<String>) {
        self.library.set_tmdb_api_key(api_key);
    }

    /// Lists all registered plugin slots (`ai_subtitle`, `frame_interpolation`, `glsl_shaders`).
    pub fn list_plugins(&self) -> Result<Vec<PluginSlotInfo>> {
        let registry = self
            .plugins
            .read()
            .map_err(|_| KuroCoreError::LockPoisoned("plugins"))?;
        Ok(registry.list_slots())
    }

    /// Updates a plugin slot's JSON configuration and applies any resulting `mpv` options.
    pub fn update_plugin_config(
        &self,
        slot_id: &str,
        config: serde_json::Value,
    ) -> Result<PluginSlotInfo> {
        let updated = {
            let mut registry = self
                .plugins
                .write()
                .map_err(|_| KuroCoreError::LockPoisoned("plugins"))?;
            registry.update_slot_config(slot_id, config)?
        };

        // Best-effort sync of interpolation/shader options to the active mpv instance.
        if let Ok(options) = self.collect_plugin_mpv_options() {
            if let Ok(mut mpv) = self.mpv.lock() {
                for (key, value) in &options {
                    if let Err(err) = mpv.set_property(key, value) {
                        warn!(option = %key, error = %err, "failed applying plugin mpv option");
                    }
                }
            }
        }

        Ok(updated)
    }

    /// Runs the Local AI Subtitle pipeline (ffmpeg audio extract -> Whisper -> local LLM -> bilingual OLED `.ass`).
    pub async fn generate_ai_subtitle(
        &self,
        media_path: &Path,
        output_ass_path: Option<&Path>,
        attach_to_player: bool,
    ) -> Result<AiSubtitleResult> {
        let ai_config = {
            let registry = self
                .plugins
                .read()
                .map_err(|_| KuroCoreError::LockPoisoned("plugins"))?;
            registry.ai_subtitle.clone()
        };

        let resolved_output = match output_ass_path {
            Some(path) => path.to_path_buf(),
            None => default_bilingual_ass_path(media_path),
        };

        let result = kuro_plugins::generate_bilingual_subtitle_file(
            media_path,
            &resolved_output,
            &ai_config,
        )
        .await?;

        if attach_to_player {
            if let Ok(mut mpv) = self.mpv.lock() {
                let output_str = result.output_path.to_string_lossy().to_string();
                let _ = mpv.add_external_subtitle(&output_str);
            }
        }

        Ok(result)
    }

    /// Cleanly terminates `libmpv` before application exit.
    pub fn shutdown(&self) {
        if let Ok(mut mpv) = self.mpv.lock() {
            mpv.shutdown();
        }
    }

    fn lock_mpv(&self) -> Result<std::sync::MutexGuard<'_, MpvController>> {
        self.mpv
            .lock()
            .map_err(|_| KuroCoreError::LockPoisoned("mpv"))
    }

    fn collect_plugin_mpv_options(&self) -> Result<Vec<(String, String)>> {
        let registry = self
            .plugins
            .read()
            .map_err(|_| KuroCoreError::LockPoisoned("plugins"))?;

        let vpy_path = match &registry.interpolation.mode {
            InterpolationMode::VapourSynthRife {
                target_fps,
                model,
                use_tensorrt,
                ..
            } if registry.interpolation.enabled => {
                let script_path = self.data_dir.join("scripts").join("kuro_rife.vpy");
                if let Some(parent) = script_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match kuro_plugins::write_rife_vpy_script(
                    &script_path,
                    *target_fps,
                    model,
                    *use_tensorrt,
                ) {
                    Ok(written) => Some(written),
                    Err(err) => {
                        warn!(error = %err, "could not write VapourSynth RIFE script");
                        None
                    }
                }
            }
            _ => None,
        };

        Ok(registry.active_mpv_options(vpy_path.as_deref()))
    }
}

/// Converts parsed media filename metadata into a [`MediaProbe`] for [`AutoQualityEngine`].
pub fn probe_from_parsed(parsed: &ParsedMedia) -> MediaProbe {
    let (width, height) = match parsed.resolution.as_deref() {
        Some("4K") | Some("2160p") => (3840, 2160),
        Some("1440p") => (2560, 1440),
        Some("1080p") => (1920, 1080),
        Some("720p") => (1280, 720),
        Some("480p") => (854, 480),
        _ => (1920, 1080),
    };

    let is_dolby_vision = parsed
        .hdr_badges
        .iter()
        .any(|b| b.eq_ignore_ascii_case("DV") || b.eq_ignore_ascii_case("Dolby Vision"));
    let is_hdr10 = parsed.hdr_badges.iter().any(|b| {
        b.eq_ignore_ascii_case("HDR10")
            || b.eq_ignore_ascii_case("HDR10+")
            || b.eq_ignore_ascii_case("HLG")
    });
    let bit_depth = if is_dolby_vision || is_hdr10 || height >= 2160 {
        10
    } else {
        8
    };

    MediaProbe {
        width,
        height,
        fps: 23.976,
        bit_depth,
        is_hdr10,
        is_dolby_vision,
        dv_profile: if is_dolby_vision { Some(8) } else { None },
        is_anime: parsed.is_anime,
    }
}

/// Resolves the default per-user KuroPlay data directory without needing Tauri.
pub fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            if !local_app_data.trim().is_empty() {
                return PathBuf::from(local_app_data).join("KuroPlay");
            }
        }
    }
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("kuroplay");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("kuroplay");
        }
    }
    std::env::temp_dir().join("KuroPlay")
}

fn default_media_probe() -> MediaProbe {
    MediaProbe {
        width: 3840,
        height: 2160,
        fps: 23.976,
        bit_depth: 10,
        is_hdr10: false,
        is_dolby_vision: false,
        dv_profile: None,
        is_anime: false,
    }
}

fn default_bilingual_ass_path(media_path: &Path) -> PathBuf {
    let stem = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("kuroplay_sub");
    let parent = media_path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{stem}.kuro-bilingual.ass"))
}

fn extract_f64(args: Option<&serde_json::Value>, keys: &[&str]) -> Option<f64> {
    let value = args?;
    if let Some(n) = value.as_f64() {
        return Some(n);
    }
    let obj = value.as_object()?;
    for key in keys {
        if let Some(n) = obj.get(*key).and_then(|v| v.as_f64()) {
            return Some(n);
        }
    }
    None
}

fn extract_i64(args: Option<&serde_json::Value>, keys: &[&str]) -> Option<i64> {
    let value = args?;
    if let Some(n) = value.as_i64() {
        return Some(n);
    }
    let obj = value.as_object()?;
    for key in keys {
        if let Some(n) = obj.get(*key).and_then(|v| v.as_i64()) {
            return Some(n);
        }
    }
    None
}

fn extract_bool(args: Option<&serde_json::Value>, keys: &[&str]) -> Option<bool> {
    let value = args?;
    if let Some(b) = value.as_bool() {
        return Some(b);
    }
    let obj = value.as_object()?;
    for key in keys {
        if let Some(b) = obj.get(*key).and_then(|v| v.as_bool()) {
            return Some(b);
        }
    }
    None
}

fn extract_str(args: Option<&serde_json::Value>, keys: &[&str]) -> Option<String> {
    let value = args?;
    if let Some(s) = value.as_str() {
        return Some(s.to_string());
    }
    let obj = value.as_object()?;
    for key in keys {
        if let Some(s) = obj.get(*key).and_then(|v| v.as_str()) {
            return Some(s.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_from_parsed_detects_4k_dv_and_1080p_anime() {
        let dv = kuro_library::parse_media_filename(
            "Dune.Part.Two.2024.2160p.UHD.BluRay.Remux.DV.HDR10.TrueHD.Atmos.mkv",
        );
        let dv_probe = probe_from_parsed(&dv);
        assert_eq!(dv_probe.width, 3840);
        assert_eq!(dv_probe.height, 2160);
        assert!(dv_probe.is_dolby_vision);
        assert!(dv_probe.is_hdr10);
        assert_eq!(dv_probe.bit_depth, 10);

        let anime = kuro_library::parse_media_filename(
            "[ANi] Frieren Beyond Journeys End - 01 [1080P][Baha][WEB-DL].mp4",
        );
        let anime_probe = probe_from_parsed(&anime);
        assert_eq!(anime_probe.width, 1920);
        assert_eq!(anime_probe.height, 1080);
        assert!(anime_probe.is_anime);
        assert!(!anime_probe.is_hdr10);
    }

    #[test]
    fn headless_core_bootstrap_sources_plugins_and_quality_work() {
        let core = KuroCore::in_memory().expect("create in-memory KuroCore");

        let boot = core.bootstrap().expect("bootstrap snapshot");
        assert_eq!(boot.app_name, "KuroPlay");
        assert_eq!(boot.plugins.len(), 3);

        let source = MediaSource::new(
            "src-local-1",
            "Local Movies",
            SourceKind::Local,
            "D:/Movies",
        );
        core.add_source(source).expect("add source");
        assert_eq!(core.list_sources().expect("list sources").len(), 1);

        let plan = core
            .set_quality_mode(
                QualityMode::Auto,
                Some(MediaProbe {
                    width: 1920,
                    height: 1080,
                    fps: 23.976,
                    bit_depth: 8,
                    is_hdr10: false,
                    is_dolby_vision: false,
                    dv_profile: None,
                    is_anime: false,
                }),
            )
            .expect("apply quality mode");
        let expected = if boot.hardware.supports_rtx_vsr {
            QualityMode::RtxVsrHdr
        } else {
            QualityMode::Balanced
        };
        assert_eq!(plan.resolved_mode, expected);

        let updated_state = core
            .mpv_command("set_speed", Some(&serde_json::json!({ "speed": 1.5 })))
            .expect("set speed");
        assert!((updated_state.speed - 1.5).abs() < 0.01);

        let updated_slot = core
            .update_plugin_config(
                SLOT_FRAME_INTERPOLATION,
                serde_json::json!({ "enabled": true, "mode": { "mode": "mpv_smooth" } }),
            )
            .expect("update interpolation slot");
        assert_eq!(updated_slot.id, SLOT_FRAME_INTERPOLATION);

        core.shutdown();
    }
}
