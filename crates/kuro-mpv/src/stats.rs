//! Telemetry (`Shift+I` technical HUD) and playback state data structures.

use serde::{Deserialize, Serialize};

use crate::quality::{OledShieldConfig, QualityMode};

/// Runtime mode of [`crate::MpvController`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackendMode {
    /// Connected to a live dynamically loaded `libmpv-2.dll` instance.
    Live,
    /// Running in graceful fallback/mock mode because `libmpv` was not found or failed to load.
    Unavailable,
}

/// A-B repeat loop markers in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct AbLoop {
    pub a_secs: Option<f64>,
    pub b_secs: Option<f64>,
}

/// Audio, video, or subtitle track exposed by mpv.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaTrack {
    pub id: i64,
    pub track_type: String,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub codec: Option<String>,
    pub selected: bool,
    pub default: bool,
    pub external: bool,
}

/// Technical playback telemetry for the `Shift+I` OLED HUD overlay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackStats {
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub hwdec_current: Option<String>,
    pub vo_configured: Option<String>,
    pub width: u32,
    pub height: u32,
    pub container_fps: f64,
    pub estimated_vf_fps: f64,
    pub display_fps: f64,
    pub dropped_frames: u64,
    pub video_bitrate_kbps: f64,
    pub audio_bitrate_kbps: f64,
    pub colormatrix: Option<String>,
    pub primaries: Option<String>,
    pub gamma: Option<String>,
    pub sig_peak: Option<f64>,
    pub active_vf: Option<String>,
    pub active_shaders: Option<String>,
    pub cache_buffering_pct: Option<f64>,
    pub av_sync_ms: f64,
    pub is_live_mpv: bool,
    pub mpv_api_version: Option<String>,
}

impl Default for PlaybackStats {
    fn default() -> Self {
        Self {
            video_codec: None,
            audio_codec: None,
            hwdec_current: None,
            vo_configured: None,
            width: 0,
            height: 0,
            container_fps: 0.0,
            estimated_vf_fps: 0.0,
            display_fps: 0.0,
            dropped_frames: 0,
            video_bitrate_kbps: 0.0,
            audio_bitrate_kbps: 0.0,
            colormatrix: None,
            primaries: None,
            gamma: None,
            sig_peak: None,
            active_vf: None,
            active_shaders: None,
            cache_buffering_pct: None,
            av_sync_ms: 0.0,
            is_live_mpv: false,
            mpv_api_version: None,
        }
    }
}

/// Complete player transport & pipeline snapshot synced to the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaybackState {
    pub playing: bool,
    pub paused: bool,
    pub idle: bool,
    pub path: Option<String>,
    pub media_title: Option<String>,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub ab_loop: AbLoop,
    pub tracks: Vec<MediaTrack>,
    pub active_quality: QualityMode,
    pub resolved_quality: QualityMode,
    pub quality_explanation: String,
    pub oled_shield: OledShieldConfig,
    pub backend_mode: BackendMode,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            playing: false,
            paused: false,
            idle: true,
            path: None,
            media_title: None,
            position: 0.0,
            duration: 0.0,
            volume: 100.0,
            muted: false,
            speed: 1.0,
            ab_loop: AbLoop::default(),
            tracks: Vec::new(),
            active_quality: QualityMode::Auto,
            resolved_quality: QualityMode::Balanced,
            quality_explanation: String::new(),
            oled_shield: OledShieldConfig::default(),
            backend_mode: BackendMode::Unavailable,
        }
    }
}
