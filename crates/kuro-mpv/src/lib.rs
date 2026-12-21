//! `kuro-mpv`: Dynamic `libmpv` v0.40+ engine, hardware-adaptive HDR/DV/VSR auto-quality
//! pipeline, and high-level [`MpvController`] for KuroPlay.
//!
//! Zero static `.lib` dependency: dynamically loads `libmpv-2.dll` via [`libloading`]
//! and degrades gracefully into [`BackendMode::Unavailable`] when the runtime DLL is
//! absent (for example in headless CI or web preview environments).

pub mod ffi;
pub mod hardware;
pub mod quality;
pub mod stats;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};

pub use ffi::{
    candidate_dll_paths, discover_libmpv_path, event_id, mpv_error, LibMpv, MpvError, MpvEvent,
    MpvHandle, MpvInstance, Result,
};
pub use hardware::{detect_hardware_profile, GpuVendor, HardwareProfile};
pub use quality::{
    build_quality_plan, AutoQualityEngine, MediaProbe, OledShieldConfig, QualityMode, QualityPlan,
};
pub use stats::{AbLoop, BackendMode, MediaTrack, PlaybackState, PlaybackStats};

/// Configuration passed when constructing [`MpvController`].
#[derive(Debug, Clone, Default)]
pub struct MpvConfig {
    /// Explicit path to `libmpv-2.dll`. When `None`, [`LibMpv::load_auto`] searches candidate paths.
    pub dll_path: Option<PathBuf>,
    /// Optional native Win32 `HWND` (or X11/Cocoa window ID) to embed libmpv into via `--wid`.
    pub wid: Option<i64>,
    /// OLED panel protection & pure-black canvas settings.
    pub oled_shield: OledShieldConfig,
    /// Optional GLSL shader paths (Anime4K / ArtCNN) for [`QualityMode::AnimeShader`].
    pub anime_shaders: Vec<String>,
    /// Optional `vo` override (defaults to `gpu-next`; tests may set `null` when headless).
    pub vo_override: Option<String>,
    /// Enable WASAPI exclusive audio output (`audio-exclusive=yes`).
    pub audio_exclusive: bool,
    /// Optional explicit [`HardwareProfile`]. When `None`, [`detect_hardware_profile`] runs automatically.
    pub hardware: Option<HardwareProfile>,
}

/// High-level playback controller wrapping either a live `libmpv-2.dll` instance
/// or a graceful [`BackendMode::Unavailable`] fallback state.
pub struct MpvController {
    instance: Option<MpvInstance>,
    engine: AutoQualityEngine,
    state: PlaybackState,
    attached_wid: Option<i64>,
    unavailable_reason: Option<String>,
    last_load_at: Option<Instant>,
}

impl MpvController {
    /// Create a controller using [`MpvConfig`], falling back gracefully to
    /// [`BackendMode::Unavailable`] if `libmpv-2.dll` cannot be located or initialized.
    pub fn new(config: MpvConfig) -> Self {
        let hardware = config.hardware.clone().unwrap_or_else(detect_hardware_profile);
        match Self::try_new_live(config.clone()) {
            Ok(ctrl) => ctrl,
            Err(err) => {
                warn!(error = %err, "libmpv unavailable; starting MpvController in fallback mode");
                let mut ctrl = Self::new_unavailable(err.to_string());
                ctrl.engine = AutoQualityEngine::new()
                    .with_oled_shield(config.oled_shield.clone())
                    .with_anime_shaders(config.anime_shaders)
                    .with_hardware(hardware);
                ctrl.state.oled_shield = config.oled_shield;
                ctrl.attached_wid = config.wid;
                ctrl
            }
        }
    }

    /// Create a live controller backed by dynamically loaded `libmpv-2.dll`.
    ///
    /// Returns an error if the DLL cannot be found, loaded, or initialized.
    pub fn try_new_live(config: MpvConfig) -> Result<Self> {
        let hardware = config.hardware.clone().unwrap_or_else(detect_hardware_profile);
        let lib = match &config.dll_path {
            Some(path) => LibMpv::load_from_path(path)?,
            None => LibMpv::load_auto()?,
        };

        let mut instance = lib.create_instance()?;

        // Baseline KuroPlay options adapted to the detected GPU and display profile.
        let vo = config.vo_override.as_deref().unwrap_or("gpu-next");
        let dither = hardware.recommended_dither_depth();
        let base_options: &[(&str, &str)] = &[
            ("idle", "yes"),
            ("keep-open", "yes"),
            ("osc", "no"),
            ("osd-level", "0"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("vo", vo),
            ("gpu-api", "d3d11"),
            ("hwdec", "d3d11va"),
            ("dither-depth", dither),
            (
                "audio-exclusive",
                if config.audio_exclusive { "yes" } else { "no" },
            ),
        ];

        for (k, v) in base_options {
            if let Err(err) = instance.set_option_string(k, v) {
                debug!(option = *k, value = *v, error = %err, "Skipping unsupported baseline mpv option");
            }
        }

        for (k, v) in config.oled_shield.to_mpv_options() {
            if let Err(err) = instance.set_option_string(&k, &v) {
                debug!(option = %k, value = %v, error = %err, "Skipping unsupported OLED option");
            }
        }

        if let Some(wid) = config.wid {
            let wid_str = wid.to_string();
            instance.set_option_string("wid", &wid_str)?;
        }

        instance.initialize()?;

        let engine = AutoQualityEngine::new()
            .with_oled_shield(config.oled_shield.clone())
            .with_anime_shaders(config.anime_shaders)
            .with_hardware(hardware.clone());

        let state = PlaybackState {
            backend_mode: BackendMode::Live,
            oled_shield: config.oled_shield,
            ..PlaybackState::default()
        };

        info!(
            dll = %lib.loaded_path().display(),
            api = ?lib.api_version_parts(),
            gpu = %hardware.gpu_name,
            display = %hardware.display_profile_label(),
            wid = ?config.wid,
            "Initialized live MpvController"
        );

        Ok(Self {
            instance: Some(instance),
            engine,
            state,
            attached_wid: config.wid,
            unavailable_reason: None,
            last_load_at: None,
        })
    }

    /// Construct a controller explicitly in [`BackendMode::Unavailable`] / mock mode.
    pub fn new_unavailable(reason: impl Into<String>) -> Self {
        Self {
            instance: None,
            engine: AutoQualityEngine::default(),
            state: PlaybackState::default(),
            attached_wid: None,
            unavailable_reason: Some(reason.into()),
            last_load_at: None,
        }
    }

    /// Returns `true` when backed by a live `libmpv` instance.
    pub fn is_live(&self) -> bool {
        self.instance.is_some()
    }

    /// Current backend mode (`Live` or `Unavailable`).
    pub fn backend_mode(&self) -> BackendMode {
        self.state.backend_mode
    }

    /// Reason why `libmpv` is unavailable, if in fallback mode.
    pub fn unavailable_reason(&self) -> Option<&str> {
        self.unavailable_reason.as_deref()
    }

    /// Loaded `(major, minor)` libmpv client API version, if live.
    pub fn api_version(&self) -> Option<(u16, u16)> {
        self.instance.as_ref().map(|i| i.lib().api_version_parts())
    }

    /// Loaded DLL path, if live.
    pub fn dll_path(&self) -> Option<&Path> {
        self.instance.as_ref().map(|i| i.lib().loaded_path())
    }

    /// Currently attached native window ID (`HWND` on Windows), if any.
    pub fn attached_wid(&self) -> Option<i64> {
        self.attached_wid
    }

    /// Access the internal [`AutoQualityEngine`].
    pub fn quality_engine(&self) -> &AutoQualityEngine {
        &self.engine
    }

    /// Mutable access to the [`AutoQualityEngine`] (e.g. to update Anime4K/ArtCNN shader paths).
    pub fn quality_engine_mut(&mut self) -> &mut AutoQualityEngine {
        &mut self.engine
    }

    /// Detected or configured host [`HardwareProfile`].
    pub fn hardware(&self) -> &HardwareProfile {
        &self.engine.hardware
    }

    /// Attach a Win32 `HWND` (or native window handle) via libmpv's `wid` property.
    pub fn attach_wid(&mut self, wid: i64) -> Result<()> {
        self.attached_wid = Some(wid);
        if let Some(inst) = &self.instance {
            let wid_str = wid.to_string();
            if inst.is_initialized() {
                inst.set_property_string("wid", &wid_str)?;
            } else {
                inst.set_option_string("wid", &wid_str)?;
            }
        }
        Ok(())
    }

    /// Load a local file path or network stream URL (`loadfile <target> replace`).
    pub fn load_file(&mut self, path_or_url: &str) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.command(&["loadfile", path_or_url, "replace"])?;
            inst.set_property_string("pause", "no")?;
        }
        self.last_load_at = Some(Instant::now());
        self.state.path = Some(path_or_url.to_string());
        self.state.media_title = Path::new(path_or_url)
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToOwned::to_owned)
            .or_else(|| Some(path_or_url.to_string()));
        self.state.idle = false;
        self.state.playing = true;
        self.state.paused = false;
        self.state.position = 0.0;
        self.state.ab_loop = AbLoop::default();
        self.state.tracks.clear();
        Ok(())
    }

    /// Toggle play/pause and return the resulting `paused` state.
    pub fn toggle_pause(&mut self) -> Result<bool> {
        let next_paused = !self.state.paused;
        self.set_pause(next_paused)?;
        Ok(next_paused)
    }

    /// Explicitly set paused state.
    pub fn set_pause(&mut self, paused: bool) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.set_property_string("pause", if paused { "yes" } else { "no" })?;
        }
        self.state.paused = paused;
        self.state.playing = !paused && !self.state.idle;
        Ok(())
    }

    /// Seek to an absolute timestamp (seconds) or by a relative offset (seconds).
    pub fn seek(&mut self, seconds: f64, relative: bool) -> Result<()> {
        if let Some(inst) = &self.instance {
            let target = format!("{seconds:.3}");
            let mode = if relative { "relative" } else { "absolute" };
            inst.command(&["seek", &target, mode])?;
        }
        let next_pos = if relative {
            self.state.position + seconds
        } else {
            seconds
        };
        let clamped = if self.state.duration > 0.0 {
            next_pos.clamp(0.0, self.state.duration)
        } else {
            next_pos.max(0.0)
        };
        self.state.position = clamped;
        Ok(())
    }

    /// Set playback volume (`0.0` to `150.0`, clamped).
    pub fn set_volume(&mut self, volume: f64) -> Result<()> {
        let clamped = volume.clamp(0.0, 150.0);
        if let Some(inst) = &self.instance {
            inst.set_property_string("volume", &format!("{clamped:.1}"))?;
        }
        self.state.volume = clamped;
        Ok(())
    }

    /// Set mute state.
    pub fn set_mute(&mut self, muted: bool) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.set_property_string("mute", if muted { "yes" } else { "no" })?;
        }
        self.state.muted = muted;
        Ok(())
    }

    /// Set playback speed (`0.25` to `4.0`, clamped).
    pub fn set_speed(&mut self, speed: f64) -> Result<()> {
        let clamped = speed.clamp(0.25, 4.0);
        if let Some(inst) = &self.instance {
            inst.set_property_string("speed", &format!("{clamped:.3}"))?;
        }
        self.state.speed = clamped;
        Ok(())
    }

    /// Step one video frame forward (`frame-step`) or backward (`frame-back-step`).
    pub fn frame_step(&mut self, forward: bool) -> Result<()> {
        if let Some(inst) = &self.instance {
            let cmd = if forward {
                "frame-step"
            } else {
                "frame-back-step"
            };
            inst.command(&[cmd])?;
        }
        self.state.paused = true;
        self.state.playing = false;
        Ok(())
    }

    /// Set or clear A-B repeat loop timestamps (in seconds).
    pub fn set_ab_loop(&mut self, a_secs: Option<f64>, b_secs: Option<f64>) -> Result<()> {
        if let Some(inst) = &self.instance {
            let a_val = a_secs
                .map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "no".to_string());
            let b_val = b_secs
                .map(|v| format!("{v:.3}"))
                .unwrap_or_else(|| "no".to_string());
            inst.set_property_string("ab-loop-a", &a_val)?;
            inst.set_property_string("ab-loop-b", &b_val)?;
        }
        self.state.ab_loop = AbLoop { a_secs, b_secs };
        Ok(())
    }

    /// Clear both A and B loop points.
    pub fn clear_ab_loop(&mut self) -> Result<()> {
        self.set_ab_loop(None, None)
    }

    /// Select an audio track by numeric ID, or `None` to disable audio (`aid=no`).
    pub fn set_audio_track(&mut self, track_id: Option<i64>) -> Result<()> {
        if let Some(inst) = &self.instance {
            let val = track_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "no".to_string());
            inst.set_property_string("aid", &val)?;
        }
        Ok(())
    }

    /// Select a subtitle track by numeric ID, or `None` to hide subtitles (`sid=no`).
    pub fn set_subtitle_track(&mut self, track_id: Option<i64>) -> Result<()> {
        if let Some(inst) = &self.instance {
            let val = track_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "no".to_string());
            inst.set_property_string("sid", &val)?;
        }
        Ok(())
    }

    /// Attach an external `.ass`/`.srt`/`.vtt`/`.sup` subtitle file and select it.
    pub fn add_external_subtitle(&mut self, path: &str) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.command(&["sub-add", path, "select"])?;
        }
        Ok(())
    }

    /// Set an arbitrary mpv property string on the live instance.
    pub fn set_property(&mut self, name: &str, value: &str) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.set_property_string(name, value)?;
        }
        Ok(())
    }

    /// Query an arbitrary mpv property string from the live instance.
    pub fn get_property(&self, name: &str) -> Result<Option<String>> {
        match &self.instance {
            Some(inst) => inst.get_property_string(name),
            None => Ok(None),
        }
    }

    /// Execute a structured mpv command (`mpv_command`).
    pub fn command(&mut self, args: &[&str]) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.command(args)?;
        }
        if args.first().copied() == Some("stop") {
            self.last_load_at = None;
            self.state.playing = false;
            self.state.idle = true;
            self.state.tracks.clear();
        }
        Ok(())
    }

    /// Execute a raw mpv command string (`mpv_command_string`).
    pub fn command_string(&mut self, cmd: &str) -> Result<()> {
        if let Some(inst) = &self.instance {
            inst.command_string(cmd)?;
        }
        if cmd.trim() == "stop" {
            self.last_load_at = None;
            self.state.playing = false;
            self.state.idle = true;
            self.state.tracks.clear();
        }
        Ok(())
    }

    /// Apply a precomputed [`QualityPlan`] to the controller and live `libmpv` instance.
    pub fn apply_quality_plan(&mut self, plan: &QualityPlan) -> Result<()> {
        if let Some(inst) = &self.instance {
            for (key, value) in &plan.mpv_options {
                let res = if inst.is_initialized() {
                    inst.set_property_string(key, value)
                } else {
                    inst.set_option_string(key, value)
                };
                if let Err(err) = res {
                    // Some options (e.g. `vo` or `gpu-api` post-init, or `d3d11vpp` on non-NVIDIA)
                    // may be rejected at runtime; log and continue applying the remaining options.
                    warn!(
                        option = %key,
                        value = %value,
                        error = %err,
                        "mpv rejected runtime quality option; continuing plan"
                    );
                }
            }
        }
        self.state.active_quality = plan.requested_mode;
        self.state.resolved_quality = plan.resolved_mode;
        self.state.quality_explanation = plan.explanation.clone();
        self.state.oled_shield = plan.oled_shield.clone();
        Ok(())
    }

    /// Compute and apply a [`QualityPlan`] from `(mode, probe)` using [`AutoQualityEngine`].
    pub fn apply_quality_mode(
        &mut self,
        mode: QualityMode,
        probe: &MediaProbe,
    ) -> Result<QualityPlan> {
        let plan = self.engine.build_plan(mode, probe);
        self.apply_quality_plan(&plan)?;
        Ok(plan)
    }

    /// Update OLED burn-in shield settings and push them to live `libmpv`.
    pub fn set_oled_shield(&mut self, config: OledShieldConfig) -> Result<()> {
        self.engine.oled_shield = config.clone();
        if let Some(inst) = &self.instance {
            for (key, value) in config.to_mpv_options() {
                if let Err(err) = inst.set_property_string(&key, &value) {
                    debug!(option = %key, value = %value, error = %err, "Skipping OLED runtime option");
                }
            }
        }
        self.state.oled_shield = config;
        Ok(())
    }

    /// Drain pending libmpv events non-blockingly and return their `event_id` values.
    pub fn poll_events(&mut self, timeout_secs: f64) -> Vec<i32> {
        let mut events = Vec::new();
        let Some(inst) = &self.instance else {
            return events;
        };

        let mut timeout = timeout_secs.max(0.0);
        for _ in 0..64 {
            match inst.wait_event(timeout) {
                Ok(ev) => {
                    timeout = 0.0;
                    if ev.event_id == event_id::NONE {
                        break;
                    }
                    events.push(ev.event_id);
                    if ev.event_id == event_id::SHUTDOWN {
                        self.state.playing = false;
                        self.state.idle = true;
                        break;
                    }
                    if ev.event_id == event_id::IDLE || ev.event_id == event_id::END_FILE {
                        self.state.playing = false;
                        self.state.idle = true;
                    }
                }
                Err(_) => break,
            }
        }
        events
    }

    /// Read live technical telemetry (`Shift+I` HUD) from `libmpv`, or return safe defaults when unavailable.
    pub fn get_stats(&self) -> PlaybackStats {
        let Some(inst) = &self.instance else {
            return PlaybackStats::default();
        };

        let get_str = |name: &str| inst.get_property_string(name).ok().flatten();
        let get_f64 = |name: &str| get_str(name).and_then(|s| s.parse::<f64>().ok());
        let get_u32 = |name: &str| {
            get_str(name).and_then(|s| {
                s.parse::<u32>()
                    .ok()
                    .or_else(|| s.parse::<f64>().ok().map(|v| v as u32))
            })
        };
        let get_u64 = |name: &str| get_str(name).and_then(|s| s.parse::<u64>().ok());

        let (maj, min) = inst.lib().api_version_parts();

        PlaybackStats {
            video_codec: get_str("video-codec"),
            audio_codec: get_str("audio-codec"),
            hwdec_current: get_str("hwdec-current"),
            vo_configured: get_str("current-vo").or_else(|| get_str("vo")),
            width: get_u32("video-params/w")
                .or_else(|| get_u32("width"))
                .unwrap_or(0),
            height: get_u32("video-params/h")
                .or_else(|| get_u32("height"))
                .unwrap_or(0),
            container_fps: get_f64("container-fps").unwrap_or(0.0),
            estimated_vf_fps: get_f64("estimated-vf-fps").unwrap_or(0.0),
            display_fps: get_f64("display-fps").unwrap_or(0.0),
            dropped_frames: get_u64("frame-drop-count").unwrap_or(0),
            video_bitrate_kbps: get_f64("video-bitrate").unwrap_or(0.0) / 1000.0,
            audio_bitrate_kbps: get_f64("audio-bitrate").unwrap_or(0.0) / 1000.0,
            colormatrix: get_str("video-params/colormatrix"),
            primaries: get_str("video-params/primaries"),
            gamma: get_str("video-params/gamma"),
            sig_peak: get_f64("video-params/sig-peak"),
            active_vf: get_str("vf"),
            active_shaders: get_str("glsl-shaders"),
            cache_buffering_pct: get_f64("cache-buffering-state"),
            av_sync_ms: get_f64("avsync").unwrap_or(0.0) * 1000.0,
            is_live_mpv: true,
            mpv_api_version: Some(format!("{maj}.{min}")),
        }
    }

    /// Return a synchronized snapshot of [`PlaybackState`], refreshing live transport properties when active.
    pub fn get_state(&self) -> PlaybackState {
        let mut snapshot = self.state.clone();
        let Some(inst) = &self.instance else {
            return snapshot;
        };

        let get_str = |name: &str| inst.get_property_string(name).ok().flatten();
        let get_f64 = |name: &str| get_str(name).and_then(|s| s.parse::<f64>().ok());
        let get_u64 = |name: &str| get_str(name).and_then(|s| s.parse::<u64>().ok());
        let get_i64 = |name: &str| get_str(name).and_then(|s| s.parse::<i64>().ok());
        let get_bool = |name: &str| get_str(name).map(|s| s == "yes" || s == "true" || s == "1");

        if let Some(pos) = get_f64("time-pos") {
            snapshot.position = pos;
        }
        if let Some(dur) = get_f64("duration") {
            snapshot.duration = dur;
        }
        if let Some(vol) = get_f64("volume") {
            snapshot.volume = vol;
        }
        if let Some(spd) = get_f64("speed") {
            snapshot.speed = spd;
        }
        if let Some(paused) = get_bool("pause") {
            snapshot.paused = paused;
        }
        if let Some(muted) = get_bool("mute") {
            snapshot.muted = muted;
        }
        if let Some(title) = get_str("media-title") {
            if !title.is_empty() {
                snapshot.media_title = Some(title);
            }
        }
        let live_path = get_str("path").filter(|s| !s.is_empty());
        if let Some(path) = &live_path {
            snapshot.path = Some(path.clone());
        }

        let playlist_count = get_u64("playlist-count").unwrap_or(0);
        let eof_reached = get_bool("eof-reached").unwrap_or(false);
        let within_load_grace = self
            .last_load_at
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
            && !self.state.idle
            && self.state.path.is_some();

        if playlist_count > 0
            || (live_path.is_some() && !eof_reached)
            || (within_load_grace && !eof_reached)
        {
            snapshot.idle = false;
            snapshot.playing = !snapshot.paused && !eof_reached;
        } else if let Some(idle) = get_bool("idle-active") {
            snapshot.idle = idle;
            snapshot.playing = !idle && !snapshot.paused && !eof_reached;
        }

        if let Some(count) = get_u64("track-list/count") {
            let track_count = (count as usize).min(128);
            let mut tracks = Vec::with_capacity(track_count);
            for i in 0..track_count {
                let prefix = format!("track-list/{i}");
                let id = get_i64(&format!("{prefix}/id")).unwrap_or((i + 1) as i64);
                let track_type = get_str(&format!("{prefix}/type")).unwrap_or_default();
                let title = get_str(&format!("{prefix}/title")).filter(|s| !s.is_empty());
                let lang = get_str(&format!("{prefix}/lang")).filter(|s| !s.is_empty());
                let codec = get_str(&format!("{prefix}/codec")).filter(|s| !s.is_empty());
                let selected = get_bool(&format!("{prefix}/selected")).unwrap_or(false);
                let default = get_bool(&format!("{prefix}/default")).unwrap_or(false);
                let external = get_bool(&format!("{prefix}/external")).unwrap_or(false);
                tracks.push(MediaTrack {
                    id,
                    track_type,
                    title,
                    lang,
                    codec,
                    selected,
                    default,
                    external,
                });
            }
            snapshot.tracks = tracks;
        }

        snapshot
    }

    /// Cleanly terminate the live `libmpv` instance (idempotent).
    pub fn shutdown(&mut self) {
        if let Some(mut inst) = self.instance.take() {
            inst.shutdown();
        }
        self.last_load_at = None;
        self.state.playing = false;
        self.state.paused = false;
        self.state.idle = true;
        self.state.backend_mode = BackendMode::Unavailable;
    }
}

impl Drop for MpvController {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_matrix_4k_dolby_vision_selects_native_hdr_dv() {
        let engine = AutoQualityEngine::new().with_hardware(HardwareProfile::nvidia_rtx_oled_preset());
        let probe = MediaProbe {
            width: 3840,
            height: 2160,
            fps: 23.976,
            bit_depth: 10,
            is_hdr10: true,
            is_dolby_vision: true,
            dv_profile: Some(7),
            is_anime: false,
        };

        let plan = engine.build_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.requested_mode, QualityMode::Auto);
        assert_eq!(plan.resolved_mode, QualityMode::NativeHdrDv);
        assert_eq!(plan.option_value("vo"), Some("gpu-next"));
        assert_eq!(plan.option_value("gpu-api"), Some("d3d11"));
        assert_eq!(plan.option_value("hwdec"), Some("d3d11va"));
        assert_eq!(plan.option_value("target-colorspace-hint"), Some("yes"));
        assert_eq!(plan.option_value("tone-mapping"), Some("bt.2446a"));
        assert_eq!(plan.option_value("hdr-compute-peak"), Some("yes"));
        assert_eq!(plan.option_value("vf"), Some(""));
        assert_eq!(plan.option_value("background-color"), Some("#000000"));
        assert!(plan.explanation.contains("Dolby Vision Profile 7"));
    }

    #[test]
    fn quality_matrix_1080p_sdr_selects_rtx_vsr_hdr_on_nvidia() {
        let engine = AutoQualityEngine::new().with_hardware(HardwareProfile::nvidia_rtx_oled_preset());
        let probe = MediaProbe {
            width: 1920,
            height: 1080,
            fps: 23.976,
            bit_depth: 8,
            is_hdr10: false,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: false,
        };

        let plan = engine.build_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.resolved_mode, QualityMode::RtxVsrHdr);
        assert_eq!(
            plan.option_value("vf"),
            Some("d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr")
        );
        assert_eq!(plan.option_value("vo"), Some("gpu-next"));
        assert_eq!(plan.option_value("gpu-api"), Some("d3d11"));
        assert_eq!(plan.option_value("hwdec"), Some("d3d11va"));
        assert_eq!(plan.option_value("target-colorspace-hint"), Some("yes"));
        assert!(plan.explanation.contains("RTX 5090"));
    }

    #[test]
    fn quality_matrix_1080p_sdr_selects_balanced_on_intel_uhd() {
        let intel = HardwareProfile {
            gpu_name: "Intel(R) UHD Graphics".to_string(),
            gpu_vendor: GpuVendor::Intel,
            display_width: 1920,
            display_height: 1080,
            refresh_hz: 60.0,
            hdr_enabled: false,
            supports_rtx_vsr: false,
            supports_cuda: false,
        };
        let engine = AutoQualityEngine::new().with_hardware(intel);
        let probe = MediaProbe::default();

        let plan = engine.build_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.resolved_mode, QualityMode::Balanced);
        assert_eq!(plan.option_value("dither-depth"), Some("auto"));
        assert_eq!(plan.option_value("vf"), Some(""));
        assert_eq!(plan.option_value("target-colorspace-hint"), Some("no"));

        let hdr_probe = MediaProbe {
            width: 3840,
            height: 2160,
            fps: 23.976,
            bit_depth: 10,
            is_hdr10: true,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: false,
        };
        let hdr_plan = engine.build_plan(QualityMode::Auto, &hdr_probe);
        assert_eq!(hdr_plan.resolved_mode, QualityMode::NativeHdrDv);
        assert_eq!(hdr_plan.option_value("target-colorspace-hint"), Some("no"));
        assert_eq!(hdr_plan.option_value("tone-mapping"), Some("bt.2446a"));
    }

    #[test]
    fn quality_matrix_720p_sdr_selects_rtx_vsr_hdr_on_nvidia() {
        let engine = AutoQualityEngine::new().with_hardware(HardwareProfile::nvidia_rtx_oled_preset());
        let probe = MediaProbe {
            width: 1280,
            height: 720,
            fps: 29.97,
            bit_depth: 8,
            is_hdr10: false,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: false,
        };

        let plan = engine.build_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.resolved_mode, QualityMode::RtxVsrHdr);
        assert!(plan
            .option_value("vf")
            .unwrap()
            .contains("d3d11vpp=nvidia-true-hdr"));
    }

    #[test]
    fn quality_matrix_1080p_anime_selects_anime_shader() {
        let engine = AutoQualityEngine::new()
            .with_hardware(HardwareProfile::nvidia_rtx_oled_preset())
            .with_anime_shaders(vec![
                "C:\\Shaders\\Anime4K_Restore_CNN_VL.glsl".to_string(),
                "C:\\Shaders\\ArtCNN_C4F32.glsl".to_string(),
            ]);

        let probe = MediaProbe {
            width: 1920,
            height: 1080,
            fps: 23.976,
            bit_depth: 10,
            is_hdr10: false,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: true,
        };

        let plan = engine.build_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.resolved_mode, QualityMode::AnimeShader);
        assert_eq!(plan.option_value("vf"), Some(""));
        assert_eq!(plan.option_value("scale"), Some("ewa_lanczossharp"));
        assert_eq!(plan.option_value("deband"), Some("yes"));
        let shaders = plan.option_value("glsl-shaders").unwrap();
        assert!(shaders.contains("Anime4K_Restore_CNN_VL.glsl"));
        assert!(shaders.contains("ArtCNN_C4F32.glsl"));
        #[cfg(windows)]
        assert!(shaders.contains(';'));
        #[cfg(not(windows))]
        assert!(shaders.contains(':'));
    }

    #[test]
    fn quality_matrix_4k_hdr_anime_preserves_native_hdr_over_anime_shader() {
        let probe = MediaProbe {
            width: 3840,
            height: 2160,
            fps: 23.976,
            bit_depth: 10,
            is_hdr10: true,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: true,
        };

        let plan = build_quality_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.resolved_mode, QualityMode::NativeHdrDv);
        assert_eq!(plan.option_value("hdr-compute-peak"), Some("yes"));
    }

    #[test]
    fn quality_matrix_4k_sdr_live_action_selects_balanced() {
        let probe = MediaProbe {
            width: 3840,
            height: 2160,
            fps: 24.0,
            bit_depth: 8,
            is_hdr10: false,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: false,
        };

        let plan = build_quality_plan(QualityMode::Auto, &probe);
        assert_eq!(plan.resolved_mode, QualityMode::Balanced);
        assert_eq!(plan.option_value("scale"), Some("spline36"));
        assert_eq!(plan.option_value("vf"), Some(""));
    }

    #[test]
    fn manual_quality_override_respects_user_choice() {
        let probe = MediaProbe {
            width: 3840,
            height: 2160,
            fps: 23.976,
            bit_depth: 10,
            is_hdr10: true,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: false,
        };

        let plan = build_quality_plan(QualityMode::Balanced, &probe);
        assert_eq!(plan.requested_mode, QualityMode::Balanced);
        assert_eq!(plan.resolved_mode, QualityMode::Balanced);
        assert!(plan.explanation.starts_with("Manually locked to"));
    }

    #[test]
    fn oled_shield_options_configure_pure_black_and_cursor_autohide() {
        let shield = OledShieldConfig {
            pure_black_bg: true,
            cursor_autohide_ms: 900,
            pause_dim_secs: 45,
        };
        let opts = shield.to_mpv_options();
        assert!(opts.contains(&("background-color".to_string(), "#000000".to_string())));
        assert!(opts.contains(&("cursor-autohide".to_string(), "900".to_string())));

        let disabled = OledShieldConfig {
            pure_black_bg: false,
            cursor_autohide_ms: 2000,
            pause_dim_secs: 0,
        };
        let disabled_opts = disabled.to_mpv_options();
        assert!(!disabled_opts.iter().any(|(k, _)| k == "background-color"));
        assert!(disabled_opts.contains(&("cursor-autohide".to_string(), "2000".to_string())));
    }

    #[test]
    fn candidate_paths_include_platform_lib_and_bin_fallback() {
        let candidates = candidate_dll_paths();
        assert!(!candidates.is_empty());
        let expected_name = ffi::platform_libmpv_filename();
        assert!(candidates
            .iter()
            .any(|p| p.file_name().and_then(|n| n.to_str()) == Some(expected_name)));
        assert!(candidates.iter().any(|p| p == Path::new(expected_name)));
    }

    #[test]
    fn unavailable_controller_handles_all_transport_operations_gracefully() {
        let mut ctrl = MpvController::new_unavailable("test mock mode");
        assert!(!ctrl.is_live());
        assert_eq!(ctrl.backend_mode(), BackendMode::Unavailable);
        assert_eq!(ctrl.unavailable_reason(), Some("test mock mode"));

        ctrl.attach_wid(0x0012_3456).unwrap();
        assert_eq!(ctrl.attached_wid(), Some(0x0012_3456));

        ctrl.load_file("X:\\Movies\\Dune.2160p.DV.mkv").unwrap();
        assert!(ctrl.get_state().playing);
        assert!(!ctrl.get_state().paused);

        assert!(ctrl.toggle_pause().unwrap());
        assert!(ctrl.get_state().paused);
        assert!(!ctrl.toggle_pause().unwrap());

        ctrl.seek(120.5, false).unwrap();
        assert!((ctrl.get_state().position - 120.5).abs() < 1e-6);
        ctrl.seek(10.0, true).unwrap();
        assert!((ctrl.get_state().position - 130.5).abs() < 1e-6);

        ctrl.set_speed(1.5).unwrap();
        assert!((ctrl.get_state().speed - 1.5).abs() < 1e-6);
        ctrl.set_speed(99.0).unwrap();
        assert!((ctrl.get_state().speed - 4.0).abs() < 1e-6);

        ctrl.set_volume(85.0).unwrap();
        assert!((ctrl.get_state().volume - 85.0).abs() < 1e-6);

        ctrl.frame_step(true).unwrap();
        assert!(ctrl.get_state().paused);

        ctrl.set_ab_loop(Some(10.0), Some(25.0)).unwrap();
        assert_eq!(
            ctrl.get_state().ab_loop,
            AbLoop {
                a_secs: Some(10.0),
                b_secs: Some(25.0)
            }
        );

        let plan = ctrl
            .apply_quality_mode(
                QualityMode::Auto,
                &MediaProbe {
                    width: 1920,
                    height: 1080,
                    fps: 23.976,
                    bit_depth: 8,
                    is_hdr10: false,
                    is_dolby_vision: false,
                    dv_profile: None,
                    is_anime: false,
                },
            )
            .unwrap();
        assert_eq!(plan.resolved_mode, QualityMode::Balanced);
        assert_eq!(ctrl.get_state().resolved_quality, QualityMode::Balanced);

        let stats = ctrl.get_stats();
        assert!(!stats.is_live_mpv);
        assert!(ctrl.poll_events(0.0).is_empty());

        ctrl.shutdown();
        assert!(ctrl.get_state().idle);
    }

    #[test]
    fn live_libmpv_load_create_api_version_and_quality_smoke_test() {
        let Some(dll_path) = discover_libmpv_path() else {
            // Gracefully skip on CI runners where libmpv-2.dll is not bundled.
            eprintln!("SKIPPING live_libmpv smoke test: libmpv shared library not found");
            return;
        };

        let lib = LibMpv::load_from_path(&dll_path).expect("failed to load discovered libmpv");
        let (major, minor) = lib.api_version_parts();
        eprintln!(
            "Loaded live libmpv from {} (API {major}.{minor})",
            dll_path.display()
        );
        assert!(
            major >= 2,
            "expected libmpv ABI major >= 2 (v0.40+), got {major}.{minor}"
        );
        assert!(
            !lib.error_string(0).is_empty(),
            "mpv_error_string(0) should be non-empty"
        );

        let mut ctrl = MpvController::try_new_live(MpvConfig {
            dll_path: Some(dll_path),
            vo_override: Some("gpu-next".to_string()),
            ..MpvConfig::default()
        })
        .expect("MpvController::try_new_live should initialize cleanly");

        assert!(ctrl.is_live());
        assert_eq!(ctrl.backend_mode(), BackendMode::Live);
        assert_eq!(ctrl.api_version(), Some((major, minor)));

        // Verify applying Native HDR/DV quality plan on live instance works cleanly.
        let hdr_probe = MediaProbe {
            width: 3840,
            height: 2160,
            fps: 23.976,
            bit_depth: 10,
            is_hdr10: true,
            is_dolby_vision: true,
            dv_profile: Some(8),
            is_anime: false,
        };
        let plan = ctrl
            .apply_quality_mode(QualityMode::Auto, &hdr_probe)
            .expect("apply_quality_mode should succeed on live libmpv");
        assert_eq!(plan.resolved_mode, QualityMode::NativeHdrDv);

        // Verify property round-trip on live libmpv.
        ctrl.set_speed(1.25).expect("set_speed should succeed");
        ctrl.set_volume(75.0).expect("set_volume should succeed");
        let state = ctrl.get_state();
        assert!((state.speed - 1.25).abs() < 0.01);
        assert!((state.volume - 75.0).abs() < 0.5);

        let stats = ctrl.get_stats();
        assert!(stats.is_live_mpv);
        assert_eq!(stats.mpv_api_version, Some(format!("{major}.{minor}")));

        let _ = ctrl.poll_events(0.0);
        ctrl.shutdown();
        assert!(!ctrl.is_live());
    }

    #[test]
    fn live_libmpv_load_file_immediate_state_and_tracks() {
        let Some(dll_path) = discover_libmpv_path() else {
            return;
        };
        let Some(sample_path) = dll_path
            .parent()
            .map(|dir| dir.join("test-sample.mp4"))
            .filter(|p| p.is_file())
        else {
            return;
        };

        let mut ctrl = MpvController::try_new_live(MpvConfig {
            dll_path: Some(dll_path),
            vo_override: Some("null".to_string()),
            ..MpvConfig::default()
        })
        .expect("MpvController::try_new_live should initialize cleanly");
        let _ = ctrl.set_property("ao", "null");
        ctrl.set_pause(true)
            .expect("set_pause(true) should succeed");

        let sample_str = sample_path.to_string_lossy().into_owned();
        ctrl.load_file(&sample_str)
            .expect("load_file should succeed");

        // Immediately after load_file (before async demux completes), state must be active & unpaused.
        let immediate = ctrl.get_state();
        assert!(
            immediate.playing && !immediate.idle && !immediate.paused,
            "expected immediate playing=true, idle=false, paused=false after load_file, got {immediate:?}"
        );

        // Wait up to 3s for FILE_LOADED so track-list is populated.
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut loaded = false;
        while Instant::now() < deadline {
            let events = ctrl.poll_events(0.05);
            if events.contains(&event_id::FILE_LOADED) {
                loaded = true;
                break;
            }
        }
        assert!(loaded, "expected MPV_EVENT_FILE_LOADED for test-sample.mp4");

        let live_state = ctrl.get_state();
        assert!(live_state.playing && !live_state.idle && !live_state.paused);
        assert!(
            !live_state.tracks.is_empty(),
            "expected live track-list to be populated, got empty tracks"
        );
        assert!(
            live_state.tracks.iter().any(|t| t.track_type == "video"),
            "expected at least one video track in {:?}",
            live_state.tracks
        );
        eprintln!(
            "Verified immediate load_file state + {} live tracks ({:?})",
            live_state.tracks.len(),
            live_state
                .tracks
                .iter()
                .map(|t| (&t.track_type, t.id, &t.codec, t.selected))
                .collect::<Vec<_>>()
        );

        ctrl.shutdown();
    }
}
