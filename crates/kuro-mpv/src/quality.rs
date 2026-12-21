//! Hardware-adaptive Auto-Quality Pipeline for `libmpv` v0.40+.
//!
//! Resolves optimal rendering, HDR/Dolby Vision passthrough or SDR tone-mapping,
//! optional NVIDIA RTX Video Super Resolution / True HDR, Anime4K/ArtCNN shaders,
//! and pure-black presentation options based on both media characteristics and the
//! detected [`HardwareProfile`].

use serde::{Deserialize, Serialize};

use crate::hardware::HardwareProfile;

/// High-level video quality pipeline mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum QualityMode {
    /// Automatically choose the best pipeline from [`MediaProbe`] metadata.
    #[default]
    Auto,
    /// Native HDR10 / Dolby Vision passthrough (`vo=gpu-next`, D3D11 10-bit,
    /// `target-colorspace-hint=yes`, `tone-mapping=bt.2446a`, `hdr-compute-peak=yes`).
    NativeHdrDv,
    /// RTX 5090 hardware upscaling + True HDR synthesis for 720p/1080p SDR live-action
    /// (`d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr`).
    RtxVsrHdr,
    /// Dedicated anime pipeline using GLSL shaders (Anime4K / ArtCNN) with clean line-art
    /// scaling and debanding instead of live-action VSR sharpening.
    AnimeShader,
    /// Clean, low-overhead `gpu-next` D3D11 playback (e.g. 4K SDR non-anime or power-saving).
    Balanced,
}

impl QualityMode {
    /// Human-readable display label for UI & telemetry.
    pub fn label(self) -> &'static str {
        match self {
            QualityMode::Auto => "Auto (Hardware Adaptive)",
            QualityMode::NativeHdrDv => "Native HDR10 / Dolby Vision",
            QualityMode::RtxVsrHdr => "RTX VSR + True HDR",
            QualityMode::AnimeShader => "Anime4K / ArtCNN Shader",
            QualityMode::Balanced => "Balanced GPU-Next",
        }
    }
}

/// Probed media stream metadata used by [`AutoQualityEngine`] to select a pipeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaProbe {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub bit_depth: u8,
    pub is_hdr10: bool,
    pub is_dolby_vision: bool,
    pub dv_profile: Option<u8>,
    pub is_anime: bool,
}

impl Default for MediaProbe {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fps: 23.976,
            bit_depth: 8,
            is_hdr10: false,
            is_dolby_vision: false,
            dv_profile: None,
            is_anime: false,
        }
    }
}

impl MediaProbe {
    /// Returns `true` if the stream carries native HDR10 or Dolby Vision metadata.
    pub fn is_native_hdr(&self) -> bool {
        self.is_dolby_vision || self.is_hdr10
    }

    /// Returns `true` for 4K / UHD class resolutions (`>= 3840x2160` or height `>= 2000`).
    pub fn is_4k(&self) -> bool {
        self.width >= 3840 || self.height >= 2000
    }

    /// Returns `true` for sub-4K SDR content (e.g. 480p / 720p / 1080p / 1440p) eligible for RTX VSR + True HDR.
    pub fn is_sdr_upscale_candidate(&self) -> bool {
        !self.is_native_hdr() && !self.is_4k()
    }
}

/// OLED panel protection & pure-black presentation settings (targeted at 4K OLED monitors).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OledShieldConfig {
    /// Enforce `#000000` pure-black background and transparent OSD/subtitle boxes
    /// so OLED pixels turn completely off in letterbox bars.
    pub pure_black_bg: bool,
    /// Hide mouse cursor after this many milliseconds of inactivity (`cursor-autohide`).
    pub cursor_autohide_ms: u32,
    /// Seconds spent paused before the frontend/OLED shield should dim or blank static frames.
    pub pause_dim_secs: u32,
}

impl Default for OledShieldConfig {
    fn default() -> Self {
        Self {
            pure_black_bg: true,
            cursor_autohide_ms: 1500,
            pause_dim_secs: 60,
        }
    }
}

impl OledShieldConfig {
    /// Generate mpv option pairs implementing this OLED shield configuration.
    pub fn to_mpv_options(&self) -> Vec<(String, String)> {
        let mut opts = Vec::with_capacity(5);
        if self.pure_black_bg {
            opts.push(("background-color".to_string(), "#000000".to_string()));
            opts.push(("osd-back-color".to_string(), "#00000000".to_string()));
            opts.push(("sub-back-color".to_string(), "#00000000".to_string()));
        }
        opts.push((
            "cursor-autohide".to_string(),
            self.cursor_autohide_ms.to_string(),
        ));
        opts.push(("cursor-autohide-fs-only".to_string(), "no".to_string()));
        opts
    }
}

/// Concrete `libmpv` option plan produced by [`AutoQualityEngine`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QualityPlan {
    /// Mode requested by the user (`Auto` or an explicit manual override).
    pub requested_mode: QualityMode,
    /// Resolved concrete mode actually applied (never [`QualityMode::Auto`]).
    pub resolved_mode: QualityMode,
    /// Exact `(option_name, value)` pairs to apply to `libmpv`.
    pub mpv_options: Vec<(String, String)>,
    /// Human-readable rationale explaining why this pipeline was chosen.
    pub explanation: String,
    /// OLED shield settings folded into `mpv_options`.
    pub oled_shield: OledShieldConfig,
}

impl QualityPlan {
    /// Look up the value for a given mpv option key in this plan.
    pub fn option_value(&self, key: &str) -> Option<&str> {
        self.mpv_options
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// Decision engine converting `(QualityMode, MediaProbe)` into an exact [`QualityPlan`].
#[derive(Debug, Clone, Default)]
pub struct AutoQualityEngine {
    pub oled_shield: OledShieldConfig,
    /// Optional list of GLSL shader file paths (Anime4K / ArtCNN) used for [`QualityMode::AnimeShader`].
    pub anime_shaders: Vec<String>,
    /// Detected or overridden GPU and primary display profile.
    pub hardware: HardwareProfile,
}

impl AutoQualityEngine {
    /// Create a new engine with conservative default settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Override OLED shield settings.
    pub fn with_oled_shield(mut self, oled_shield: OledShieldConfig) -> Self {
        self.oled_shield = oled_shield;
        self
    }

    /// Configure GLSL shader paths (e.g. Anime4K / ArtCNN `.glsl` files) for [`QualityMode::AnimeShader`].
    pub fn with_anime_shaders(mut self, shaders: Vec<String>) -> Self {
        self.anime_shaders = shaders;
        self
    }

    /// Configure the host [`HardwareProfile`] used for adaptive pipeline selection.
    pub fn with_hardware(mut self, hardware: HardwareProfile) -> Self {
        self.hardware = hardware;
        self
    }

    /// Resolve [`QualityMode::Auto`] into a concrete mode based on [`MediaProbe`] and [`HardwareProfile`].
    ///
    /// Priority matrix:
    /// 1. Native Dolby Vision or HDR10 -> [`QualityMode::NativeHdrDv`] (passthrough on HDR panels, tone-map on SDR).
    /// 2. Anime content (SDR) -> [`QualityMode::AnimeShader`] (preserve cel line-art without live-action VSR halos).
    /// 3. Sub-4K SDR live-action (<= 1440p) on NVIDIA RTX GPUs -> [`QualityMode::RtxVsrHdr`].
    /// 4. Non-NVIDIA sub-4K SDR or 4K SDR live-action -> [`QualityMode::Balanced`].
    pub fn resolve_mode(&self, requested: QualityMode, probe: &MediaProbe) -> QualityMode {
        if requested != QualityMode::Auto {
            return requested;
        }

        if probe.is_native_hdr() {
            QualityMode::NativeHdrDv
        } else if probe.is_anime {
            QualityMode::AnimeShader
        } else if probe.is_sdr_upscale_candidate() && self.hardware.supports_rtx_vsr {
            QualityMode::RtxVsrHdr
        } else {
            QualityMode::Balanced
        }
    }

    /// Build a complete [`QualityPlan`] with exact `libmpv` options and a clear explanation.
    pub fn build_plan(&self, requested: QualityMode, probe: &MediaProbe) -> QualityPlan {
        let resolved = self.resolve_mode(requested, probe);
        let manual_prefix = if requested == QualityMode::Auto {
            "Auto-selected"
        } else {
            "Manually locked to"
        };

        let dither = self.hardware.recommended_dither_depth();
        let mut opts: Vec<(String, String)> = vec![
            ("vo".to_string(), "gpu-next".to_string()),
            ("gpu-api".to_string(), "d3d11".to_string()),
            ("hwdec".to_string(), "d3d11va".to_string()),
            ("dither-depth".to_string(), dither.to_string()),
        ];

        let explanation = match resolved {
            QualityMode::NativeHdrDv => {
                let colorspace_hint = if self.hardware.hdr_enabled { "yes" } else { "no" };
                opts.push(("target-colorspace-hint".to_string(), colorspace_hint.to_string()));
                opts.push(("tone-mapping".to_string(), "bt.2446a".to_string()));
                opts.push(("hdr-compute-peak".to_string(), "yes".to_string()));
                opts.push(("vf".to_string(), String::new()));
                opts.push(("glsl-shaders".to_string(), String::new()));

                let hdr_tag = if probe.is_dolby_vision {
                    match probe.dv_profile {
                        Some(p) => format!("Dolby Vision Profile {p}"),
                        None => "Dolby Vision".to_string(),
                    }
                } else if probe.is_hdr10 {
                    "HDR10".to_string()
                } else {
                    "HDR".to_string()
                };

                if self.hardware.hdr_enabled {
                    format!(
                        "{manual_prefix} Native HDR/DV for {}x{} {}-bit {} ({:.3} fps): \
                         uses libmpv gpu-next + D3D11 10-bit passthrough (`target-colorspace-hint=yes`, \
                         `tone-mapping=bt.2446a`, `hdr-compute-peak=yes`) with SDR filters bypassed to preserve mastering metadata.",
                        probe.width, probe.height, probe.bit_depth, hdr_tag, probe.fps
                    )
                } else {
                    format!(
                        "{manual_prefix} HDR->SDR Tone-Mapping for {}x{} {}-bit {} ({:.3} fps): \
                         current display ({}x{} SDR) uses `target-colorspace-hint=no`, `tone-mapping=bt.2446a`, \
                         and `hdr-compute-peak=yes` on {} for natural SDR output.",
                        probe.width, probe.height, probe.bit_depth, hdr_tag, probe.fps,
                        self.hardware.display_width, self.hardware.display_height, self.hardware.gpu_name
                    )
                }
            }
            QualityMode::RtxVsrHdr => {
                let colorspace_hint = if self.hardware.hdr_enabled { "yes" } else { "no" };
                opts.push((
                    "vf".to_string(),
                    "d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr".to_string(),
                ));
                opts.push(("target-colorspace-hint".to_string(), colorspace_hint.to_string()));
                opts.push(("glsl-shaders".to_string(), String::new()));

                if self.hardware.supports_rtx_vsr {
                    format!(
                        "{manual_prefix} RTX VSR + True HDR for {}x{} {}-bit SDR ({:.3} fps): \
                         engages {} D3D11 Video Processor (`d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr`).",
                        probe.width, probe.height, probe.bit_depth, probe.fps, self.hardware.gpu_name
                    )
                } else {
                    format!(
                        "{manual_prefix} RTX VSR + True HDR requested on non-NVIDIA adapter ({}): \
                         `d3d11vpp` NVIDIA filters will likely be skipped by libmpv; switch to Balanced for native D3D11VA playback.",
                        self.hardware.gpu_name
                    )
                }
            }
            QualityMode::AnimeShader => {
                let shader_sep = if cfg!(windows) { ";" } else { ":" };
                let joined_shaders = self.anime_shaders.join(shader_sep);
                let scaler = if self.hardware.is_low_power_gpu() {
                    "ewa_lanczos"
                } else {
                    "ewa_lanczossharp"
                };

                opts.push(("vf".to_string(), String::new()));
                opts.push(("scale".to_string(), scaler.to_string()));
                opts.push(("cscale".to_string(), scaler.to_string()));
                opts.push(("deband".to_string(), "yes".to_string()));
                opts.push(("target-colorspace-hint".to_string(), "no".to_string()));
                opts.push(("glsl-shaders".to_string(), joined_shaders.clone()));

                if joined_shaders.is_empty() {
                    format!(
                        "{manual_prefix} Anime pipeline for {}x{} {}-bit anime ({:.3} fps): \
                         uses `{scaler}` scaling and debanding on {} (no local GLSL shaders configured).",
                        probe.width, probe.height, probe.bit_depth, probe.fps, self.hardware.gpu_name
                    )
                } else {
                    format!(
                        "{manual_prefix} Anime Shader pipeline for {}x{} {}-bit anime ({:.3} fps): \
                         applies GLSL super-resolution (`glsl-shaders={joined_shaders}`), `{scaler}`, \
                         and debanding to keep cel line-art crisp without live-action VSR halos.",
                        probe.width, probe.height, probe.bit_depth, probe.fps
                    )
                }
            }
            QualityMode::Balanced | QualityMode::Auto => {
                opts.push(("vf".to_string(), String::new()));
                opts.push(("glsl-shaders".to_string(), String::new()));
                opts.push(("scale".to_string(), "spline36".to_string()));
                opts.push(("target-colorspace-hint".to_string(), "no".to_string()));

                format!(
                    "{manual_prefix} Balanced GPU-Next pipeline for {}x{} {}-bit SDR ({:.3} fps): \
                     renders natively on {} via `gpu-next` + D3D11VA hardware decode with clean spline36 scaling and low power draw.",
                    probe.width, probe.height, probe.bit_depth, probe.fps, self.hardware.gpu_name
                )
            }
        };

        opts.extend(self.oled_shield.to_mpv_options());

        QualityPlan {
            requested_mode: requested,
            resolved_mode: resolved,
            mpv_options: opts,
            explanation,
            oled_shield: self.oled_shield.clone(),
        }
    }
}

/// Convenience helper using default [`AutoQualityEngine`] settings.
pub fn build_quality_plan(requested: QualityMode, probe: &MediaProbe) -> QualityPlan {
    AutoQualityEngine::default().build_plan(requested, probe)
}
