//! Tauri v2 IPC command handlers matching `src/types/kuro.ts` (`KuroIpcCommands`) 1:1.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use kuro_core::{
    AiSubtitleConfig, HardwareProfile, InterpolationConfig, InterpolationMode, KuroCore,
    MediaItem, MediaProbe, MediaSource, OledShieldConfig, PlaybackState, PlaybackStats,
    PluginCategory, PluginSlotInfo, PluginStatus, PosterWallQuery, QualityMode, QualityPlan,
    RuntimeTools, ShaderPreset, ShaderRackConfig, SourceKind, SLOT_AI_SUBTITLE,
    SLOT_FRAME_INTERPOLATION, SLOT_GLSL_SHADERS,
};
use serde::{Deserialize, Serialize};
use tauri::{State, WebviewWindow};

use crate::win_embed;

/// Shared shell state managed by Tauri, wrapping the headless [`KuroCore`].
pub struct ShellState {
    pub core: Arc<KuroCore>,
    meta: RwLock<ShellMeta>,
}

#[derive(Debug, Default)]
struct ShellMeta {
    initial_open_path: Option<String>,
    current_item_id: Option<String>,
    current_title: Option<String>,
    mpv_attached: bool,
    attached_wid: Option<i64>,
    attached_hwnd: Option<String>,
    last_plan: Option<QualityPlan>,
    last_probe: Option<MediaProbe>,
    item_counts_by_source: HashMap<String, usize>,
}

impl ShellState {
    pub fn new(core: Arc<KuroCore>) -> Self {
        Self::with_initial_open_path(core, None)
    }

    pub fn with_initial_open_path(core: Arc<KuroCore>, initial_open_path: Option<String>) -> Self {
        Self {
            core,
            meta: RwLock::new(ShellMeta {
                initial_open_path,
                ..ShellMeta::default()
            }),
        }
    }

    pub fn attached_wid(&self) -> Option<i64> {
        self.read_meta().attached_wid
    }

    fn read_meta(&self) -> std::sync::RwLockReadGuard<'_, ShellMeta> {
        self.meta.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write_meta(&self) -> std::sync::RwLockWriteGuard<'_, ShellMeta> {
        self.meta.write().unwrap_or_else(|e| e.into_inner())
    }
}

// ---------------------------------------------------------------------------
// DTOs matching `src/types/kuro.ts` exactly
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaTrackDto {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub lang: String,
    pub codec: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channels: Option<String>,
    pub is_default: bool,
    pub is_selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbLoopStateDto {
    pub a_secs: Option<f64>,
    pub b_secs: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackStatsDto {
    pub active_mode: QualityMode,
    pub resolved_mode: QualityMode,
    pub decision_reason: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub width: u32,
    pub height: u32,
    pub video_fps: f64,
    pub display_fps: f64,
    pub bit_depth: u8,
    pub hdr_format: String,
    pub color_primaries: String,
    pub transfer_fn: String,
    pub hwdec: String,
    pub gpu_api: String,
    pub vo: String,
    pub dropped_frames: u64,
    pub av_sync_ms: f64,
    pub bitrate_mbps: f64,
    pub vram_mb: u64,
    pub wasapi_exclusive: bool,
    pub audio_device: String,
    pub active_shaders: Vec<String>,
    pub rtx_vsr_active: bool,
    pub rtx_hdr_active: bool,
    pub rife_target_fps: Option<u32>,
    pub mpv_options: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackStateDto {
    pub is_playing: bool,
    pub is_paused: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub volume: f64,
    pub is_muted: bool,
    pub speed: f64,
    pub ab_loop: AbLoopStateDto,
    pub audio_tracks: Vec<MediaTrackDto>,
    pub subtitle_tracks: Vec<MediaTrackDto>,
    pub active_quality: QualityMode,
    pub current_item_id: Option<String>,
    pub current_path: Option<String>,
    pub current_title: Option<String>,
    pub mpv_attached: bool,
    pub mpv_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItemDto {
    pub id: String,
    pub source_id: String,
    pub source_kind: SourceKind,
    pub path: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub episode: Option<u32>,
    pub overview: String,
    pub rating: f64,
    pub poster_url: String,
    pub backdrop_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_hex: Option<String>,
    pub badges: Vec<String>,
    pub resolution: String,
    pub duration_secs: f64,
    pub resume_secs: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played_at: Option<String>,
    pub is_anime: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_size_gb: Option<f64>,
    pub probe: MediaProbe,
    pub sibling_subtitles: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_quality: Option<QualityMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaSourceDto {
    pub id: String,
    pub name: String,
    pub kind: SourceKind,
    pub endpoint: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    pub enabled: bool,
    pub item_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_scanned_at: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AddSourceRequestDto {
    pub name: String,
    pub kind: SourceKind,
    pub endpoint: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSourceResultDto {
    pub source_id: String,
    pub discovered: usize,
    pub updated: usize,
    pub subtitles_matched: usize,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueryWallRequestDto {
    pub filter: Option<String>,
    pub search: Option<String>,
    pub source_id: Option<String>,
    pub continue_watching_only: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryWallResponseDto {
    pub items: Vec<MediaItemDto>,
    pub continue_watching: Vec<MediaItemDto>,
    pub hero: Option<MediaItemDto>,
    pub total_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveProgressRequestDto {
    pub item_id: String,
    pub position_secs: f64,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveProgressResponseDto {
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSlotInfoDto {
    pub id: String,
    pub name: String,
    pub category: String,
    pub status: String,
    pub description: String,
    pub detected_tools: Vec<String>,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePluginConfigRequestDto {
    pub plugin_id: String,
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateAiSubRequestDto {
    pub media_path: String,
    pub item_id: Option<String>,
    pub target_lang: Option<String>,
    pub bilingual: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateAiSubResultDto {
    pub output_ass_path: String,
    pub cue_count: usize,
    pub elapsed_ms: u64,
    pub preview_lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TmdbSettingsDto {
    pub api_key_configured: bool,
    pub language: String,
    pub include_adult: bool,
    pub auto_scrape_on_scan: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppBootstrapDto {
    pub app_version: String,
    pub mpv_available: bool,
    pub mpv_version: String,
    pub gpu_adapter: String,
    pub display_profile: String,
    pub hardware: HardwareProfile,
    pub initial_open_path: Option<String>,
    pub oled_shield: OledShieldConfig,
    pub tmdb: TmdbSettingsDto,
    pub sources: Vec<MediaSourceDto>,
    pub wall: QueryWallResponseDto,
    pub plugins: Vec<PluginSlotInfoDto>,
    pub playback: PlaybackStateDto,
    pub stats: PlaybackStatsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MpvLoadFileRequestDto {
    pub path: String,
    pub item_id: Option<String>,
    pub title: Option<String>,
    pub resume_secs: Option<f64>,
    pub quality_mode: Option<QualityMode>,
    pub probe: Option<MediaProbe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MpvSetQualityRequestDto {
    pub mode: QualityMode,
    pub probe: Option<MediaProbe>,
    pub oled_shield: Option<OledShieldConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum MpvCommandPayloadDto {
    TogglePause,
    Seek {
        seconds: f64,
        #[serde(default)]
        absolute: Option<bool>,
    },
    SetSpeed {
        speed: f64,
    },
    FrameStep {
        direction: String,
    },
    SetVolume {
        volume: f64,
    },
    ToggleMute,
    SetAbLoop {
        point: String,
        seconds: Option<f64>,
    },
    SelectAudio {
        track_id: i64,
    },
    SelectSub {
        track_id: Option<i64>,
    },
    Stop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowAttachMpvResultDto {
    pub attached: bool,
    pub hwnd: Option<String>,
    pub mpv_available: bool,
    pub message: String,
}

// ---------------------------------------------------------------------------
// IPC Commands
// ---------------------------------------------------------------------------

#[tauri::command(rename_all = "snake_case")]
pub fn get_app_bootstrap(state: State<'_, ShellState>) -> Result<AppBootstrapDto, String> {
    build_bootstrap_dto(&state)
}

#[tauri::command(rename_all = "snake_case")]
pub fn mpv_load_file(
    window: WebviewWindow,
    state: State<'_, ShellState>,
    request: MpvLoadFileRequestDto,
) -> Result<PlaybackStateDto, String> {
    win_embed::configure_transparent_webview(&window);
    let result = handle_mpv_load_file(&state, request)?;
    if let Some(wid) = state.attached_wid() {
        win_embed::sync_mpv_child_surface(wid);
    }
    Ok(result)
}

#[tauri::command(rename_all = "snake_case")]
pub fn mpv_command(
    state: State<'_, ShellState>,
    command: MpvCommandPayloadDto,
) -> Result<PlaybackStateDto, String> {
    handle_mpv_command(&state, command)
}

#[tauri::command(rename_all = "snake_case")]
pub fn mpv_set_quality(
    state: State<'_, ShellState>,
    request: MpvSetQualityRequestDto,
) -> Result<PlaybackStatsDto, String> {
    handle_mpv_set_quality(&state, request)
}

#[tauri::command(rename_all = "snake_case")]
pub fn mpv_get_stats(state: State<'_, ShellState>) -> Result<PlaybackStatsDto, String> {
    build_stats_dto(&state)
}

#[tauri::command(rename_all = "snake_case")]
pub fn mpv_get_state(state: State<'_, ShellState>) -> Result<PlaybackStateDto, String> {
    if let Some(wid) = state.attached_wid() {
        win_embed::sync_mpv_child_surface(wid);
    }
    build_state_dto(&state)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn pick_local_media_file(window: WebviewWindow) -> Result<Option<String>, String> {
    let owner_wid = win_embed::extract_window_hwnd(&window)
        .ok()
        .and_then(|info| info.wid);
    tokio::task::spawn_blocking(move || win_embed::pick_local_media_file_dialog(owner_wid))
        .await
        .map_err(|e| format!("file picker task failed: {e}"))?
}

#[tauri::command(rename_all = "snake_case")]
pub fn library_list_sources(state: State<'_, ShellState>) -> Result<Vec<MediaSourceDto>, String> {
    build_sources_dto(&state)
}

#[tauri::command(rename_all = "snake_case")]
pub fn library_add_source(
    state: State<'_, ShellState>,
    request: AddSourceRequestDto,
) -> Result<MediaSourceDto, String> {
    handle_add_source(&state, request)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn library_scan_source(
    state: State<'_, ShellState>,
    source_id: String,
) -> Result<ScanSourceResultDto, String> {
    handle_scan_source(&state, source_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub fn library_query_wall(
    state: State<'_, ShellState>,
    request: QueryWallRequestDto,
) -> Result<QueryWallResponseDto, String> {
    build_wall_dto(&state, request)
}

#[tauri::command(rename_all = "snake_case")]
pub fn library_save_progress(
    state: State<'_, ShellState>,
    request: SaveProgressRequestDto,
) -> Result<SaveProgressResponseDto, String> {
    state
        .core
        .save_progress(
            &request.item_id,
            request.position_secs,
            request.duration_secs,
        )
        .map_err(|e| e.to_string())?;
    Ok(SaveProgressResponseDto { ok: true })
}

#[tauri::command(rename_all = "snake_case")]
pub fn plugins_list(state: State<'_, ShellState>) -> Result<Vec<PluginSlotInfoDto>, String> {
    build_plugins_dto(&state)
}

#[tauri::command(rename_all = "snake_case")]
pub fn plugins_update_config(
    state: State<'_, ShellState>,
    request: UpdatePluginConfigRequestDto,
) -> Result<PluginSlotInfoDto, String> {
    handle_update_plugin_config(&state, request)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn plugins_generate_ai_sub(
    state: State<'_, ShellState>,
    request: GenerateAiSubRequestDto,
) -> Result<GenerateAiSubResultDto, String> {
    handle_generate_ai_sub(&state, request).await
}

#[tauri::command(rename_all = "snake_case")]
pub fn window_attach_mpv(
    window: WebviewWindow,
    state: State<'_, ShellState>,
) -> Result<WindowAttachMpvResultDto, String> {
    let embed = win_embed::extract_window_hwnd(&window)?;
    let boot = state.core.bootstrap().map_err(|e| e.to_string())?;

    if let Some(wid) = embed.wid {
        let hwnd_hex = format!("0x{wid:08X}");
        match state.core.attach_wid(wid) {
            Ok(()) => {
                win_embed::sync_mpv_child_surface(wid);
                let mut meta = state.write_meta();
                meta.mpv_attached = true;
                meta.attached_wid = Some(wid);
                meta.attached_hwnd = Some(hwnd_hex.clone());
                Ok(WindowAttachMpvResultDto {
                    attached: true,
                    hwnd: Some(hwnd_hex),
                    mpv_available: boot.mpv_live,
                    message: embed.message,
                })
            }
            Err(err) => Ok(WindowAttachMpvResultDto {
                attached: false,
                hwnd: Some(hwnd_hex),
                mpv_available: boot.mpv_live,
                message: format!("HWND extracted but libmpv attach failed: {err}"),
            }),
        }
    } else {
        Ok(WindowAttachMpvResultDto {
            attached: false,
            hwnd: None,
            mpv_available: boot.mpv_live,
            message: embed.message,
        })
    }
}

// ---------------------------------------------------------------------------
// Core handler implementations (directly unit-testable without Tauri runtime)
// ---------------------------------------------------------------------------

pub fn build_bootstrap_dto(state: &ShellState) -> Result<AppBootstrapDto, String> {
    let boot = state.core.bootstrap().map_err(|e| e.to_string())?;
    let sources = build_sources_dto(state)?;
    let wall = build_wall_dto(state, QueryWallRequestDto::default())?;
    let plugins = build_plugins_dto(state)?;
    let playback = map_playback_state(state, &boot.state, boot.mpv_live);
    let hardware = boot.hardware.clone();
    let stats = map_playback_stats(state, &boot.stats, &boot.state, &hardware);

    let mpv_version = boot
        .mpv_api_version
        .map(|v| format!("libmpv C-ABI {v} (d3d11 / gpu-next)"))
        .unwrap_or_else(|| {
            boot.mpv_unavailable_reason
                .unwrap_or_else(|| "libmpv-2.dll unavailable (headless fallback)".to_string())
        });

    let initial_open_path = state.read_meta().initial_open_path.clone();

    Ok(AppBootstrapDto {
        app_version: boot.version,
        mpv_available: boot.mpv_live,
        mpv_version,
        gpu_adapter: hardware.gpu_adapter_label(),
        display_profile: hardware.display_profile_label(),
        hardware,
        initial_open_path,
        oled_shield: boot.state.oled_shield,
        tmdb: TmdbSettingsDto {
            api_key_configured: boot.tmdb_configured,
            language: "zh-CN".to_string(),
            include_adult: false,
            auto_scrape_on_scan: true,
        },
        sources,
        wall,
        plugins,
        playback,
        stats,
    })
}

pub fn handle_mpv_load_file(
    state: &ShellState,
    request: MpvLoadFileRequestDto,
) -> Result<PlaybackStateDto, String> {
    let outcome = state
        .core
        .load_file(&request.path, request.quality_mode, request.probe)
        .map_err(|e| e.to_string())?;

    if let Some(resume_secs) = request.resume_secs {
        if resume_secs > 1.0 {
            let _ = state.core.mpv_command(
                "seek",
                Some(&serde_json::json!({ "seconds": resume_secs, "relative": false })),
            );
        }
    }

    {
        let mut meta = state.write_meta();
        meta.current_item_id = request.item_id;
        meta.current_title = request.title.or_else(|| Some(outcome.parsed.title.clone()));
        meta.last_plan = Some(outcome.quality_plan);
        meta.last_probe = Some(outcome.probe);
    }

    let fresh_state = state.core.get_state().map_err(|e| e.to_string())?;
    let boot = state.core.bootstrap().map_err(|e| e.to_string())?;
    Ok(map_playback_state(state, &fresh_state, boot.mpv_live))
}

pub fn handle_mpv_command(
    state: &ShellState,
    command: MpvCommandPayloadDto,
) -> Result<PlaybackStateDto, String> {
    let next_state = match command {
        MpvCommandPayloadDto::TogglePause => state
            .core
            .mpv_command("toggle_pause", None)
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::Seek { seconds, absolute } => state
            .core
            .mpv_command(
                "seek",
                Some(&serde_json::json!({
                    "seconds": seconds,
                    "relative": !absolute.unwrap_or(false),
                })),
            )
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::SetSpeed { speed } => state
            .core
            .mpv_command("set_speed", Some(&serde_json::json!({ "speed": speed })))
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::FrameStep { direction } => state
            .core
            .mpv_command(
                "frame_step",
                Some(&serde_json::json!({
                    "backwards": direction.eq_ignore_ascii_case("backward")
                })),
            )
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::SetVolume { volume } => state
            .core
            .mpv_command("set_volume", Some(&serde_json::json!({ "volume": volume })))
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::ToggleMute => state
            .core
            .mpv_command("mute", None)
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::SetAbLoop { point, seconds } => {
            if point.eq_ignore_ascii_case("clear") {
                state
                    .core
                    .mpv_command("clear_ab_loop", None)
                    .map_err(|e| e.to_string())?
            } else {
                let current = state.core.get_state().map_err(|e| e.to_string())?;
                let pos = seconds.unwrap_or(current.position);
                let (a, b) = if point.eq_ignore_ascii_case("a") {
                    (Some(pos), current.ab_loop.b_secs)
                } else {
                    (Some(current.ab_loop.a_secs.unwrap_or(0.0)), Some(pos))
                };
                state
                    .core
                    .mpv_command("set_ab_loop", Some(&serde_json::json!({ "a": a, "b": b })))
                    .map_err(|e| e.to_string())?
            }
        }
        MpvCommandPayloadDto::SelectAudio { track_id } => state
            .core
            .mpv_command(
                "set_audio_track",
                Some(&serde_json::json!({ "id": track_id })),
            )
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::SelectSub { track_id } => state
            .core
            .mpv_command(
                "set_subtitle_track",
                Some(&serde_json::json!({ "id": track_id })),
            )
            .map_err(|e| e.to_string())?,
        MpvCommandPayloadDto::Stop => {
            {
                let mut meta = state.write_meta();
                meta.current_item_id = None;
                meta.current_title = None;
            }
            state
                .core
                .mpv_command("stop", None)
                .map_err(|e| e.to_string())?
        }
    };

    let mpv_live = state.core.bootstrap().map(|b| b.mpv_live).unwrap_or(false);
    Ok(map_playback_state(state, &next_state, mpv_live))
}

pub fn handle_mpv_set_quality(
    state: &ShellState,
    request: MpvSetQualityRequestDto,
) -> Result<PlaybackStatsDto, String> {
    if let Some(oled_shield) = request.oled_shield {
        state
            .core
            .set_oled_shield(oled_shield)
            .map_err(|e| e.to_string())?;
    }

    let plan = state
        .core
        .set_quality_mode(request.mode, request.probe.clone())
        .map_err(|e| e.to_string())?;

    {
        let mut meta = state.write_meta();
        meta.last_plan = Some(plan);
        if let Some(p) = request.probe {
            meta.last_probe = Some(p);
        }
    }

    build_stats_dto(state)
}

pub fn build_stats_dto(state: &ShellState) -> Result<PlaybackStatsDto, String> {
    let stats = state.core.get_stats().map_err(|e| e.to_string())?;
    let pb_state = state.core.get_state().map_err(|e| e.to_string())?;
    let hardware = state.core.bootstrap().map(|b| b.hardware).unwrap_or_default();
    Ok(map_playback_stats(state, &stats, &pb_state, &hardware))
}

pub fn build_state_dto(state: &ShellState) -> Result<PlaybackStateDto, String> {
    let pb_state = state.core.get_state().map_err(|e| e.to_string())?;
    let mpv_live = state.core.bootstrap().map(|b| b.mpv_live).unwrap_or(false);
    Ok(map_playback_state(state, &pb_state, mpv_live))
}

pub fn build_sources_dto(state: &ShellState) -> Result<Vec<MediaSourceDto>, String> {
    let sources = state.core.list_sources().map_err(|e| e.to_string())?;
    let all_items = state
        .core
        .query_poster_wall(&PosterWallQuery::default())
        .unwrap_or_default();

    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in &all_items {
        *counts.entry(item.source_id.clone()).or_insert(0) += 1;
    }

    {
        let mut meta = state.write_meta();
        meta.item_counts_by_source = counts.clone();
    }

    Ok(sources
        .into_iter()
        .map(|s| {
            let count = counts.get(&s.id).copied().unwrap_or(0);
            map_media_source(s, count)
        })
        .collect())
}

pub fn handle_add_source(
    state: &ShellState,
    request: AddSourceRequestDto,
) -> Result<MediaSourceDto, String> {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let id = format!("src-{now_ms}");
    let mut source = MediaSource::new(id, request.name, request.kind, request.endpoint);
    source.username = request.username.filter(|s| !s.trim().is_empty());
    source.password = request.password.filter(|s| !s.trim().is_empty());
    source.token = request.api_key.filter(|s| !s.trim().is_empty());

    let saved = state.core.add_source(source).map_err(|e| e.to_string())?;
    Ok(map_media_source(saved, 0))
}

pub async fn handle_scan_source(
    state: &ShellState,
    source_id: String,
) -> Result<ScanSourceResultDto, String> {
    let started = Instant::now();
    let report = state
        .core
        .scan_source(&source_id)
        .await
        .map_err(|e| e.to_string())?;
    let elapsed_ms = started.elapsed().as_millis() as u64;

    let items = state
        .core
        .query_poster_wall(&PosterWallQuery {
            source_id: Some(source_id.clone()),
            ..Default::default()
        })
        .unwrap_or_default();
    let subtitles_matched = items.iter().map(|i| i.subtitles.len()).sum();

    Ok(ScanSourceResultDto {
        source_id: report.source_id,
        discovered: report.scanned_files,
        updated: report.added_or_updated,
        subtitles_matched,
        elapsed_ms,
    })
}

pub fn build_wall_dto(
    state: &ShellState,
    request: QueryWallRequestDto,
) -> Result<QueryWallResponseDto, String> {
    let sources = state.core.list_sources().unwrap_or_default();
    let source_kind_map: HashMap<String, SourceKind> =
        sources.into_iter().map(|s| (s.id, s.kind)).collect();

    let raw_all = state
        .core
        .query_poster_wall(&PosterWallQuery::default())
        .map_err(|e| e.to_string())?;

    let mut mapped_all: Vec<MediaItemDto> = raw_all
        .into_iter()
        .map(|item| {
            let sk = source_kind_map
                .get(&item.source_id)
                .cloned()
                .unwrap_or(SourceKind::Local);
            map_media_item(item, sk)
        })
        .collect();

    let continue_watching: Vec<MediaItemDto> = mapped_all
        .iter()
        .filter(|m| {
            m.resume_secs > 0.0
                && (m.duration_secs <= 0.0 || m.resume_secs < m.duration_secs * 0.96)
        })
        .cloned()
        .collect();

    let filter = request.filter.as_deref().unwrap_or("all");
    let search_q = request
        .search
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    mapped_all.retain(|item| {
        if let Some(ref sid) = request.source_id {
            if &item.source_id != sid {
                return false;
            }
        }
        if request.continue_watching_only.unwrap_or(false) && item.resume_secs <= 0.0 {
            return false;
        }
        match filter {
            "4k_hdr" => {
                let has_4k = item.badges.iter().any(|b| b == "4K" || b == "2160p");
                let has_hdr = item
                    .badges
                    .iter()
                    .any(|b| b == "HDR10" || b == "HDR10+" || b == "DV");
                if !has_4k && !has_hdr {
                    return false;
                }
            }
            "dv" => {
                if !item.probe.is_dolby_vision && !item.badges.iter().any(|b| b == "DV") {
                    return false;
                }
            }
            "anime" => {
                if !item.is_anime && !item.badges.iter().any(|b| b == "Anime") {
                    return false;
                }
            }
            "local" => {
                if !matches!(item.source_kind, SourceKind::Local | SourceKind::Smb) {
                    return false;
                }
            }
            "remote" => {
                if matches!(item.source_kind, SourceKind::Local | SourceKind::Smb) {
                    return false;
                }
            }
            _ => {}
        }

        if let Some(ref q) = search_q {
            let hay = format!(
                "{} {} {} {}",
                item.title,
                item.original_title.as_deref().unwrap_or(""),
                item.path,
                item.badges.join(" ")
            )
            .to_ascii_lowercase();
            if !hay.contains(q) {
                return false;
            }
        }

        true
    });

    let total_count = mapped_all.len();
    let hero = mapped_all.first().cloned();

    Ok(QueryWallResponseDto {
        items: mapped_all,
        continue_watching,
        hero,
        total_count,
    })
}

pub fn build_plugins_dto(state: &ShellState) -> Result<Vec<PluginSlotInfoDto>, String> {
    let slots = state.core.list_plugins().map_err(|e| e.to_string())?;
    let tools = RuntimeTools::detect();
    Ok(slots
        .into_iter()
        .map(|slot| map_plugin_slot_to_ui(slot, &tools))
        .collect())
}

pub fn handle_update_plugin_config(
    state: &ShellState,
    request: UpdatePluginConfigRequestDto,
) -> Result<PluginSlotInfoDto, String> {
    let core_slot_id = normalize_plugin_slot_id(&request.plugin_id);
    let translated_cfg = translate_ui_plugin_config_to_core(core_slot_id, &request.config)?;
    let updated = state
        .core
        .update_plugin_config(core_slot_id, translated_cfg)
        .map_err(|e| e.to_string())?;
    let tools = RuntimeTools::detect();
    Ok(map_plugin_slot_to_ui(updated, &tools))
}

pub async fn handle_generate_ai_sub(
    state: &ShellState,
    request: GenerateAiSubRequestDto,
) -> Result<GenerateAiSubResultDto, String> {
    let started = Instant::now();
    let media_path = PathBuf::from(&request.media_path);

    // Apply optional target_lang / bilingual patch before running.
    if request.target_lang.is_some() || request.bilingual.is_some() {
        if let Ok(slots) = state.core.list_plugins() {
            if let Some(ai_slot) = slots.into_iter().find(|s| s.id == SLOT_AI_SUBTITLE) {
                if let Ok(mut cfg) = serde_json::from_value::<AiSubtitleConfig>(ai_slot.config) {
                    if let Some(lang) = request.target_lang {
                        cfg.translator.target_lang = lang;
                    }
                    if let Some(bi) = request.bilingual {
                        cfg.bilingual = bi;
                    }
                    if let Ok(val) = serde_json::to_value(&cfg) {
                        let _ = state.core.update_plugin_config(SLOT_AI_SUBTITLE, val);
                    }
                }
            }
        }
    }

    let result = state
        .core
        .generate_ai_subtitle(&media_path, None, true)
        .await
        .map_err(|e| e.to_string())?;

    let preview_lines: Vec<String> = std::fs::read_to_string(&result.output_path)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with("Dialogue:"))
        .take(4)
        .map(str::to_string)
        .collect();

    Ok(GenerateAiSubResultDto {
        output_ass_path: result.output_path.display().to_string(),
        cue_count: result.cue_count,
        elapsed_ms: started.elapsed().as_millis() as u64,
        preview_lines,
    })
}

// ---------------------------------------------------------------------------
// Mapping helpers between `kuro-core` types and `src/types/kuro.ts` contracts
// ---------------------------------------------------------------------------

fn map_playback_state(
    state: &ShellState,
    pb: &PlaybackState,
    mpv_available: bool,
) -> PlaybackStateDto {
    let meta = state.read_meta();
    let mut audio_tracks = Vec::new();
    let mut subtitle_tracks = Vec::new();

    for track in &pb.tracks {
        let dto = MediaTrackDto {
            id: track.id,
            kind: track.track_type.clone(),
            title: track
                .title
                .clone()
                .unwrap_or_else(|| format!("Track {}", track.id)),
            lang: track.lang.clone().unwrap_or_else(|| "und".to_string()),
            codec: track.codec.clone().unwrap_or_else(|| "unknown".to_string()),
            channels: None,
            is_default: track.default,
            is_selected: track.selected,
        };
        match track.track_type.as_str() {
            "audio" => audio_tracks.push(dto),
            "sub" => subtitle_tracks.push(dto),
            _ => {}
        }
    }

    PlaybackStateDto {
        is_playing: pb.playing,
        is_paused: pb.paused,
        position_secs: pb.position,
        duration_secs: pb.duration,
        volume: pb.volume,
        is_muted: pb.muted,
        speed: pb.speed,
        ab_loop: AbLoopStateDto {
            a_secs: pb.ab_loop.a_secs,
            b_secs: pb.ab_loop.b_secs,
        },
        audio_tracks,
        subtitle_tracks,
        active_quality: pb.active_quality,
        current_item_id: meta.current_item_id.clone(),
        current_path: pb.path.clone(),
        current_title: pb
            .media_title
            .clone()
            .or_else(|| meta.current_title.clone()),
        mpv_attached: meta.mpv_attached,
        mpv_available,
    }
}

fn map_playback_stats(
    state: &ShellState,
    stats: &PlaybackStats,
    pb: &PlaybackState,
    hw: &HardwareProfile,
) -> PlaybackStatsDto {
    let meta = state.read_meta();
    let probe = meta.last_probe.as_ref();
    let plan_options: Vec<(String, String)> = meta
        .last_plan
        .as_ref()
        .map(|p| p.mpv_options.clone())
        .unwrap_or_else(|| {
            vec![
                ("vo".into(), "gpu-next".into()),
                ("gpu-api".into(), "d3d11".into()),
                ("hwdec".into(), "d3d11va".into()),
                ("dither-depth".into(), hw.recommended_dither_depth().into()),
                ("background-color".into(), "#000000".into()),
            ]
        });

    let active_vf = stats.active_vf.as_deref().unwrap_or("");
    let rtx_vsr_active = hw.supports_rtx_vsr
        && if stats.is_live_mpv {
            active_vf.contains("scaling-mode=nvidia")
        } else {
            pb.resolved_quality == QualityMode::RtxVsrHdr
                || active_vf.contains("scaling-mode=nvidia")
        };
    let rtx_hdr_active = hw.supports_rtx_vsr
        && if stats.is_live_mpv {
            active_vf.contains("nvidia-true-hdr")
        } else {
            pb.resolved_quality == QualityMode::RtxVsrHdr
                || active_vf.contains("nvidia-true-hdr")
        };

    let width = if stats.width > 0 {
        stats.width
    } else {
        probe.map(|p| p.width).unwrap_or(hw.display_width)
    };
    let height = if stats.height > 0 {
        stats.height
    } else {
        probe.map(|p| p.height).unwrap_or(hw.display_height)
    };
    let video_fps = if stats.estimated_vf_fps > 0.0 {
        stats.estimated_vf_fps
    } else if stats.container_fps > 0.0 {
        stats.container_fps
    } else {
        probe.map(|p| p.fps).unwrap_or(23.976)
    };
    let display_fps = if stats.display_fps > 0.0 {
        stats.display_fps
    } else {
        hw.refresh_hz
    };
    let bit_depth = probe
        .map(|p| p.bit_depth)
        .unwrap_or(if hw.hdr_enabled { 10 } else { 8 });

    let hdr_format = if probe.is_some_and(|p| p.is_dolby_vision) {
        let profile = probe.and_then(|p| p.dv_profile).unwrap_or(8);
        format!("Dolby Vision P{profile}")
    } else if probe.is_some_and(|p| p.is_hdr10)
        || stats.gamma.as_deref().is_some_and(|g| g.contains("pq"))
    {
        "HDR10 (PQ / BT.2020)".to_string()
    } else if rtx_hdr_active {
        "RTX TrueHDR (SDR → PQ)".to_string()
    } else {
        "SDR (BT.709)".to_string()
    };

    let rife_target_fps = state.core.list_plugins().ok().and_then(|slots| {
        slots
            .into_iter()
            .find(|s| s.id == SLOT_FRAME_INTERPOLATION)
            .and_then(|slot| serde_json::from_value::<InterpolationConfig>(slot.config).ok())
            .and_then(|cfg| match cfg.mode {
                InterpolationMode::VapourSynthRife { target_fps, .. } if cfg.enabled => {
                    Some(target_fps)
                }
                _ => None,
            })
    });

    PlaybackStatsDto {
        active_mode: pb.active_quality,
        resolved_mode: pb.resolved_quality,
        decision_reason: pb.quality_explanation.clone(),
        video_codec: stats
            .video_codec
            .clone()
            .unwrap_or_else(|| "HEVC Main 10".to_string()),
        audio_codec: stats
            .audio_codec
            .clone()
            .unwrap_or_else(|| "TrueHD / FLAC".to_string()),
        width,
        height,
        video_fps,
        display_fps,
        bit_depth,
        hdr_format,
        color_primaries: stats
            .primaries
            .clone()
            .unwrap_or_else(|| "bt.2020".to_string()),
        transfer_fn: stats.gamma.clone().unwrap_or_else(|| "pq".to_string()),
        hwdec: stats
            .hwdec_current
            .clone()
            .unwrap_or_else(|| "d3d11va".to_string()),
        gpu_api: "d3d11 / libplacebo".to_string(),
        vo: stats
            .vo_configured
            .clone()
            .unwrap_or_else(|| "gpu-next".to_string()),
        dropped_frames: stats.dropped_frames,
        av_sync_ms: stats.av_sync_ms,
        bitrate_mbps: (stats.video_bitrate_kbps / 1000.0 * 10.0).round() / 10.0,
        vram_mb: 0,
        wasapi_exclusive: false,
        audio_device: "WASAPI Default".to_string(),
        active_shaders: stats
            .active_shaders
            .as_deref()
            .map(|raw| {
                raw.split([';', ':'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        rtx_vsr_active,
        rtx_hdr_active,
        rife_target_fps,
        mpv_options: plan_options,
    }
}

fn map_media_source(source: MediaSource, item_count: usize) -> MediaSourceDto {
    let status = if !source.enabled {
        "idle"
    } else if source.last_scanned_at.is_some() {
        "connected"
    } else {
        "idle"
    };

    MediaSourceDto {
        id: source.id,
        name: source.name,
        kind: source.kind,
        endpoint: source.uri,
        username: source.username,
        password: None,
        api_key: source.token.map(|_| "configured".to_string()),
        enabled: source.enabled,
        item_count,
        last_scanned_at: source.last_scanned_at,
        status: status.to_string(),
    }
}

fn map_media_item(item: MediaItem, source_kind: SourceKind) -> MediaItemDto {
    let parsed = kuro_core::library::parse_media_filename(&item.file_name);
    let mut probe = kuro_core::probe_from_parsed(&parsed);
    if item.is_anime {
        probe.is_anime = true;
    }

    let resolution = item
        .resolution
        .clone()
        .unwrap_or_else(|| format!("{}×{}", probe.width, probe.height));

    let preferred_quality = item
        .overrides
        .quality_mode
        .as_deref()
        .and_then(|q| match q {
            "Auto" => Some(QualityMode::Auto),
            "NativeHdrDv" => Some(QualityMode::NativeHdrDv),
            "RtxVsrHdr" => Some(QualityMode::RtxVsrHdr),
            "AnimeShader" => Some(QualityMode::AnimeShader),
            "Balanced" => Some(QualityMode::Balanced),
            _ => None,
        });

    MediaItemDto {
        id: item.id,
        source_id: item.source_id,
        source_kind,
        path: item.playback_url,
        title: item.title,
        original_title: None,
        year: item.year,
        season: item.season,
        episode: item.episode,
        overview: item.overview.unwrap_or_default(),
        rating: item.rating.unwrap_or(0.0),
        poster_url: item.poster_url.unwrap_or_default(),
        backdrop_url: item.backdrop_url.unwrap_or_default(),
        accent_hex: None,
        badges: item.badges,
        resolution,
        duration_secs: item.duration_secs,
        resume_secs: item.resume_pos_secs,
        last_played_at: item.last_played_at,
        is_anime: item.is_anime,
        file_size_gb: if item.size_bytes > 0 {
            Some(((item.size_bytes as f64) / 1_073_741_824.0 * 10.0).round() / 10.0)
        } else {
            None
        },
        probe,
        sibling_subtitles: item.subtitles,
        preferred_quality,
    }
}

fn normalize_plugin_slot_id(id: &str) -> &str {
    match id {
        "ai-subtitle" | "ai_subtitle" => SLOT_AI_SUBTITLE,
        "frame-interpolation" | "frame_interpolation" => SLOT_FRAME_INTERPOLATION,
        "glsl-shaders" | "glsl_shaders" => SLOT_GLSL_SHADERS,
        other => other,
    }
}

fn map_plugin_slot_to_ui(slot: PluginSlotInfo, tools: &RuntimeTools) -> PluginSlotInfoDto {
    let status = match slot.status {
        PluginStatus::Ready => "Ready",
        PluginStatus::MissingDependency => "MissingDependency",
        PluginStatus::Disabled => "Disabled",
    }
    .to_string();

    let (ui_id, category, detected_tools, ui_config) = match slot.category {
        PluginCategory::AiSubtitle => {
            let cfg =
                serde_json::from_value::<AiSubtitleConfig>(slot.config.clone()).unwrap_or_default();
            let mut found = Vec::new();
            if tools.ffmpeg.is_some() {
                found.push("ffmpeg".to_string());
            }
            if tools.whisper_cli.is_some() {
                found.push("whisper-cli".to_string());
            }
            let (whisper_mode, bin_path, model_path, http_endpoint, use_cuda) = match cfg.whisper {
                kuro_core::plugins::WhisperBackend::WhisperCppCli {
                    bin_path,
                    model_path,
                    use_cuda,
                } => (
                    "cuda_cli",
                    bin_path.display().to_string(),
                    model_path.display().to_string(),
                    "http://127.0.0.1:8178/inference".to_string(),
                    use_cuda,
                ),
                kuro_core::plugins::WhisperBackend::WhisperHttpServer { endpoint } => (
                    "http_server",
                    "whisper-cli.exe".to_string(),
                    "models/ggml-large-v3-turbo.bin".to_string(),
                    endpoint,
                    true,
                ),
            };
            let ui_cfg = serde_json::json!({
                "whisper_mode": whisper_mode,
                "whisper_bin_path": bin_path,
                "whisper_model_path": model_path,
                "whisper_http_endpoint": http_endpoint,
                "use_cuda": use_cuda,
                "llm_endpoint": cfg.translator.endpoint,
                "llm_model": cfg.translator.model,
                "llm_api_key": cfg.translator.api_key.unwrap_or_default(),
                "target_lang": cfg.translator.target_lang,
                "context_window_lines": cfg.translator.context_window_lines,
                "bilingual_ass": cfg.bilingual,
            });
            (
                "ai-subtitle".to_string(),
                "ai_subtitle".to_string(),
                found,
                ui_cfg,
            )
        }
        PluginCategory::FrameInterpolation => {
            let cfg = serde_json::from_value::<InterpolationConfig>(slot.config.clone())
                .unwrap_or_default();
            let mut found = vec!["mpv display-resample".to_string()];
            if tools.vspipe.is_some() {
                found.push("vspipe (VapourSynth)".to_string());
            }
            let (mode, target_fps, rife_model, use_tensorrt, vspipe_path) = match cfg.mode {
                InterpolationMode::Off => (
                    "Off",
                    120,
                    "rife4.25-lite".to_string(),
                    true,
                    "vspipe.exe".to_string(),
                ),
                InterpolationMode::MpvSmooth => (
                    "MpvSmooth",
                    120,
                    "rife4.25-lite".to_string(),
                    true,
                    "vspipe.exe".to_string(),
                ),
                InterpolationMode::VapourSynthRife {
                    target_fps,
                    model,
                    use_tensorrt,
                    vspipe_path,
                } => (
                    "VapourSynthRife",
                    target_fps,
                    model,
                    use_tensorrt,
                    vspipe_path
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "vspipe.exe".to_string()),
                ),
            };
            let ui_cfg = serde_json::json!({
                "mode": mode,
                "target_fps": target_fps,
                "rife_model": rife_model,
                "use_tensorrt": use_tensorrt,
                "vspipe_path": vspipe_path,
            });
            (
                "frame-interpolation".to_string(),
                "interpolation".to_string(),
                found,
                ui_cfg,
            )
        }
        PluginCategory::GlslShader => {
            let cfg =
                serde_json::from_value::<ShaderRackConfig>(slot.config.clone()).unwrap_or_default();
            let (preset_str, custom_shaders) = match cfg.preset {
                ShaderPreset::None => ("None", Vec::new()),
                ShaderPreset::ArtCnn => ("ArtCnn", Vec::new()),
                ShaderPreset::Fsrcnnx => ("Fsrcnnx", Vec::new()),
                ShaderPreset::Anime4kModeA => ("Anime4kModeA", Vec::new()),
                ShaderPreset::Anime4kModeB => ("Anime4kModeB", Vec::new()),
                ShaderPreset::Anime4kModeC => ("Anime4kModeC", Vec::new()),
                ShaderPreset::Custom(files) => ("Custom", files),
            };
            let shader_dir = cfg
                .shader_dir
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| {
                    kuro_core::plugins::default_shader_dir()
                        .display()
                        .to_string()
                });
            let ui_cfg = serde_json::json!({
                "preset": preset_str,
                "shader_dir": shader_dir,
                "custom_shaders": custom_shaders,
            });
            (
                "glsl-shaders".to_string(),
                "shader".to_string(),
                vec!["gpu-next (libplacebo)".to_string()],
                ui_cfg,
            )
        }
    };

    PluginSlotInfoDto {
        id: ui_id,
        name: slot.name,
        category,
        status,
        description: slot.description,
        detected_tools,
        config: ui_config,
    }
}

fn translate_ui_plugin_config_to_core(
    core_slot_id: &str,
    ui_config: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    match core_slot_id {
        SLOT_AI_SUBTITLE => {
            if ui_config.get("whisper").is_some() {
                return Ok(ui_config.clone());
            }
            let mut cfg = AiSubtitleConfig::default();
            let mode = ui_config
                .get("whisper_mode")
                .and_then(|v| v.as_str())
                .unwrap_or("cuda_cli");
            cfg.whisper = if mode == "http_server" {
                kuro_core::plugins::WhisperBackend::WhisperHttpServer {
                    endpoint: ui_config
                        .get("whisper_http_endpoint")
                        .and_then(|v| v.as_str())
                        .unwrap_or("http://127.0.0.1:8178/inference")
                        .to_string(),
                }
            } else {
                kuro_core::plugins::WhisperBackend::WhisperCppCli {
                    bin_path: PathBuf::from(
                        ui_config
                            .get("whisper_bin_path")
                            .and_then(|v| v.as_str())
                            .unwrap_or("whisper-cli.exe"),
                    ),
                    model_path: PathBuf::from(
                        ui_config
                            .get("whisper_model_path")
                            .and_then(|v| v.as_str())
                            .unwrap_or("models/ggml-large-v3-turbo.bin"),
                    ),
                    use_cuda: ui_config
                        .get("use_cuda")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(true),
                }
            };
            if let Some(ep) = ui_config.get("llm_endpoint").and_then(|v| v.as_str()) {
                cfg.translator.endpoint = ep.to_string();
            }
            if let Some(model) = ui_config.get("llm_model").and_then(|v| v.as_str()) {
                cfg.translator.model = model.to_string();
            }
            if let Some(key) = ui_config.get("llm_api_key").and_then(|v| v.as_str()) {
                cfg.translator.api_key = if key.trim().is_empty() {
                    None
                } else {
                    Some(key.to_string())
                };
            }
            if let Some(lang) = ui_config.get("target_lang").and_then(|v| v.as_str()) {
                cfg.translator.target_lang = lang.to_string();
            }
            if let Some(lines) = ui_config
                .get("context_window_lines")
                .and_then(|v| v.as_u64())
            {
                cfg.translator.context_window_lines = lines as usize;
            }
            if let Some(bi) = ui_config.get("bilingual_ass").and_then(|v| v.as_bool()) {
                cfg.bilingual = bi;
            }
            serde_json::to_value(cfg).map_err(|e| e.to_string())
        }
        SLOT_FRAME_INTERPOLATION => {
            if ui_config.get("mode").is_some_and(|v| v.is_object()) {
                return Ok(ui_config.clone());
            }
            let mode_str = ui_config
                .get("mode")
                .and_then(|v| v.as_str())
                .unwrap_or("MpvSmooth");
            let cfg = match mode_str {
                "Off" | "off" => InterpolationConfig {
                    enabled: false,
                    mode: InterpolationMode::Off,
                },
                "VapourSynthRife" | "vapour_synth_rife" => InterpolationConfig {
                    enabled: true,
                    mode: InterpolationMode::VapourSynthRife {
                        target_fps: ui_config
                            .get("target_fps")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(120) as u32,
                        model: ui_config
                            .get("rife_model")
                            .and_then(|v| v.as_str())
                            .unwrap_or("rife4.25-lite")
                            .to_string(),
                        use_tensorrt: ui_config
                            .get("use_tensorrt")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(true),
                        vspipe_path: ui_config
                            .get("vspipe_path")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.trim().is_empty())
                            .map(PathBuf::from),
                    },
                },
                _ => InterpolationConfig {
                    enabled: true,
                    mode: InterpolationMode::MpvSmooth,
                },
            };
            serde_json::to_value(cfg).map_err(|e| e.to_string())
        }
        SLOT_GLSL_SHADERS => {
            if ui_config.get("preset").is_some_and(|v| v.is_object()) {
                return Ok(ui_config.clone());
            }
            let preset_str = ui_config
                .get("preset")
                .and_then(|v| v.as_str())
                .unwrap_or("None");
            let custom_files: Vec<String> = ui_config
                .get("custom_shaders")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let preset = match preset_str {
                "ArtCnn" | "art_cnn" => ShaderPreset::ArtCnn,
                "Fsrcnnx" | "fsrcnnx" => ShaderPreset::Fsrcnnx,
                "Anime4kModeA" | "anime4k_mode_a" => ShaderPreset::Anime4kModeA,
                "Anime4kModeB" | "anime4k_mode_b" => ShaderPreset::Anime4kModeB,
                "Anime4kModeC" | "anime4k_mode_c" => ShaderPreset::Anime4kModeC,
                "Custom" | "custom" => ShaderPreset::Custom(custom_files),
                _ => ShaderPreset::None,
            };
            let shader_dir = ui_config
                .get("shader_dir")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from);
            let cfg = ShaderRackConfig {
                enabled: !matches!(preset, ShaderPreset::None),
                preset,
                shader_dir,
            };
            serde_json::to_value(cfg).map_err(|e| e.to_string())
        }
        _ => Ok(ui_config.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_shell_state() -> ShellState {
        let core = Arc::new(KuroCore::in_memory().expect("in-memory core"));
        ShellState::new(core)
    }

    #[test]
    fn bootstrap_and_sources_ipc_contracts_match_ui() {
        let state = test_shell_state();
        let boot = build_bootstrap_dto(&state).expect("bootstrap");
        assert_eq!(boot.app_version, "0.1.0");
        assert_eq!(boot.plugins.len(), 3);
        assert!(boot.plugins.iter().any(|p| p.id == "ai-subtitle"));
        assert!(boot.plugins.iter().any(|p| p.id == "frame-interpolation"));
        assert!(boot.plugins.iter().any(|p| p.id == "glsl-shaders"));

        let added = handle_add_source(
            &state,
            AddSourceRequestDto {
                name: "OpenList Cinema".to_string(),
                kind: SourceKind::OpenList,
                endpoint: "https://alist.lan:5244/dav/Cinema".to_string(),
                username: Some("admin".to_string()),
                password: None,
                api_key: None,
            },
        )
        .expect("add source");
        assert_eq!(added.kind, SourceKind::OpenList);
        assert_eq!(added.endpoint, "https://alist.lan:5244/dav/Cinema");
        assert_eq!(build_sources_dto(&state).expect("list").len(), 1);
    }

    #[test]
    fn mpv_command_and_quality_dto_round_trip() {
        let state = test_shell_state();
        let pb = handle_mpv_command(&state, MpvCommandPayloadDto::SetSpeed { speed: 1.75 })
            .expect("set speed");
        assert!((pb.speed - 1.75).abs() < 0.01);

        let stats = handle_mpv_set_quality(
            &state,
            MpvSetQualityRequestDto {
                mode: QualityMode::RtxVsrHdr,
                probe: Some(MediaProbe {
                    width: 1920,
                    height: 1080,
                    fps: 23.976,
                    bit_depth: 8,
                    is_hdr10: false,
                    is_dolby_vision: false,
                    dv_profile: None,
                    is_anime: false,
                }),
                oled_shield: Some(OledShieldConfig {
                    pure_black_bg: true,
                    cursor_autohide_ms: 1200,
                    pause_dim_secs: 90,
                }),
            },
        )
        .expect("set quality");
        assert_eq!(stats.resolved_mode, QualityMode::RtxVsrHdr);
        let boot = build_bootstrap_dto(&state).expect("bootstrap");
        if boot.hardware.supports_rtx_vsr {
            assert!(stats.rtx_vsr_active);
            assert!(stats.rtx_hdr_active);
        } else {
            assert!(!stats.rtx_vsr_active);
            assert!(!stats.rtx_hdr_active);
        }
    }

    #[test]
    fn plugin_update_accepts_ui_flat_config_and_hyphenated_ids() {
        let state = test_shell_state();
        let updated = handle_update_plugin_config(
            &state,
            UpdatePluginConfigRequestDto {
                plugin_id: "frame-interpolation".to_string(),
                config: serde_json::json!({
                    "mode": "VapourSynthRife",
                    "target_fps": 240,
                    "rife_model": "rife4.25-lite-fp16-trt",
                    "use_tensorrt": true,
                    "vspipe_path": "vspipe.exe"
                }),
            },
        )
        .expect("update interpolation");
        assert_eq!(updated.id, "frame-interpolation");
        assert_eq!(updated.category, "interpolation");
        assert_eq!(updated.config["mode"], "VapourSynthRife");
        assert_eq!(updated.config["target_fps"], 240);
    }
}
