pub mod ai_subtitle;
pub mod interpolation;
pub mod shaders;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use ai_subtitle::{
    build_whisper_cli_args, extract_audio_cmd, extract_audio_cmd_with_stream, format_ass_timestamp,
    generate_bilingual_subtitle_file, parse_srt, render_bilingual_ass, run_ffmpeg_extract_audio,
    transcribe_with_whisper, translate_cues_with_llm, AiSubtitleConfig, AiSubtitleError,
    AiSubtitleResult, LlmTranslatorConfig, SubtitleCue, WhisperBackend,
};
pub use interpolation::{
    detect_vapoursynth_runtime, detect_vapoursynth_runtime_with_hint, generate_rife_vpy_script,
    mpv_options_for_interpolation, write_rife_vpy_script, InterpolationConfig, InterpolationMode,
    VapourSynthRuntime,
};
pub use shaders::{
    all_builtin_presets, build_glsl_shaders_value, build_mpv_glsl_shaders_option,
    default_shader_dir, discover_shader_dir, join_shader_paths_for_platform, missing_shader_files,
    preset_metadata, resolve_shader_paths, ShaderDirectoryStatus, ShaderPreset, ShaderPresetInfo,
    ShaderRackConfig,
};

/// Stable slot ID for the Local AI Subtitle plugin.
pub const SLOT_AI_SUBTITLE: &str = "ai_subtitle";
/// Stable slot ID for the AI Frame Interpolation plugin.
pub const SLOT_FRAME_INTERPOLATION: &str = "frame_interpolation";
/// Stable slot ID for the GLSL Shader Rack plugin.
pub const SLOT_GLSL_SHADERS: &str = "glsl_shaders";

/// Errors returned by [`PluginRegistry`] operations.
#[derive(Debug, Error)]
pub enum PluginError {
    #[error("unknown plugin slot `{0}`")]
    UnknownSlot(String),

    #[error("invalid configuration for plugin slot `{slot}`: {source}")]
    InvalidConfig {
        slot: String,
        #[source]
        source: serde_json::Error,
    },

    #[error(transparent)]
    AiSubtitle(#[from] AiSubtitleError),
}

/// Functional category for a KuroPlay plugin slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginCategory {
    AiSubtitle,
    FrameInterpolation,
    GlslShader,
}

/// Runtime readiness status for a plugin slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginStatus {
    Ready,
    MissingDependency,
    Disabled,
}

/// Unified descriptor for a plugin slot exposed to `kuro-core` and the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSlotInfo {
    pub id: String,
    pub name: String,
    pub category: PluginCategory,
    pub status: PluginStatus,
    pub description: String,
    pub missing_dependencies: Vec<String>,
    pub config: serde_json::Value,
}

/// Detected external runtime binaries on the host machine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeTools {
    pub ffmpeg: Option<PathBuf>,
    pub whisper_cli: Option<PathBuf>,
    pub vspipe: Option<PathBuf>,
}

impl RuntimeTools {
    /// Detect `ffmpeg`, `whisper-cli`, and `vspipe` on `PATH` and common system directories.
    pub fn detect() -> Self {
        let ffmpeg = if cfg!(windows) {
            find_executable_on_path(&["ffmpeg.exe", "ffmpeg"])
        } else {
            find_executable_on_path(&["ffmpeg"])
        };

        let whisper_cli = if cfg!(windows) {
            find_executable_on_path(&["whisper-cli.exe", "whisper-cli", "whisper.exe", "main.exe"])
        } else {
            find_executable_on_path(&["whisper-cli", "whisper"])
        };

        let vspipe = detect_vapoursynth_runtime().vspipe_path;

        Self {
            ffmpeg,
            whisper_cli,
            vspipe,
        }
    }
}

/// Search `PATH` for the first existing executable matching any candidate filename.
pub fn find_executable_on_path(candidates: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in candidates {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Central registry unifying AI Subtitle, Frame Interpolation, and GLSL Shader plugin slots.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginRegistry {
    pub ai_subtitle: AiSubtitleConfig,
    pub interpolation: InterpolationConfig,
    pub shaders: ShaderRackConfig,
    pub tools: RuntimeTools,
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PluginRegistry {
    /// Create a registry with default plugin configurations and live runtime tool detection.
    pub fn new() -> Self {
        Self::with_tools(RuntimeTools::detect())
    }

    /// Create a registry using an explicit [`RuntimeTools`] snapshot (useful for testing or custom paths).
    pub fn with_tools(tools: RuntimeTools) -> Self {
        let mut ai_subtitle = AiSubtitleConfig::default();
        if ai_subtitle.ffmpeg_path.is_none() {
            ai_subtitle.ffmpeg_path = tools.ffmpeg.clone();
        }
        if let WhisperBackend::WhisperCppCli {
            ref mut bin_path, ..
        } = ai_subtitle.whisper
        {
            if let Some(detected) = &tools.whisper_cli {
                *bin_path = detected.clone();
            }
        }

        Self {
            ai_subtitle,
            interpolation: InterpolationConfig::default(),
            shaders: ShaderRackConfig::default(),
            tools,
        }
    }

    /// Re-run host tool detection (`ffmpeg`, `whisper-cli`, `vspipe`).
    pub fn refresh_tools(&mut self) {
        self.tools = RuntimeTools::detect();
    }

    /// List all three plugin slots with live status, missing dependencies, and serialized config JSON.
    pub fn list_slots(&self) -> Vec<PluginSlotInfo> {
        vec![
            self.ai_subtitle_slot_info(),
            self.interpolation_slot_info(),
            self.shaders_slot_info(),
        ]
    }

    /// Look up a single plugin slot by its stable ID.
    pub fn get_slot(&self, id: &str) -> Option<PluginSlotInfo> {
        match id {
            SLOT_AI_SUBTITLE => Some(self.ai_subtitle_slot_info()),
            SLOT_FRAME_INTERPOLATION => Some(self.interpolation_slot_info()),
            SLOT_GLSL_SHADERS => Some(self.shaders_slot_info()),
            _ => None,
        }
    }

    /// Update a plugin slot's configuration from JSON and return the refreshed [`PluginSlotInfo`].
    pub fn update_slot_config(
        &mut self,
        id: &str,
        config: serde_json::Value,
    ) -> Result<PluginSlotInfo, PluginError> {
        match id {
            SLOT_AI_SUBTITLE => {
                let parsed: AiSubtitleConfig =
                    serde_json::from_value(config).map_err(|source| {
                        PluginError::InvalidConfig {
                            slot: id.to_string(),
                            source,
                        }
                    })?;
                self.ai_subtitle = parsed;
                Ok(self.ai_subtitle_slot_info())
            }
            SLOT_FRAME_INTERPOLATION => {
                let parsed: InterpolationConfig =
                    serde_json::from_value(config).map_err(|source| {
                        PluginError::InvalidConfig {
                            slot: id.to_string(),
                            source,
                        }
                    })?;
                self.interpolation = parsed;
                Ok(self.interpolation_slot_info())
            }
            SLOT_GLSL_SHADERS => {
                let parsed: ShaderRackConfig =
                    serde_json::from_value(config).map_err(|source| {
                        PluginError::InvalidConfig {
                            slot: id.to_string(),
                            source,
                        }
                    })?;
                self.shaders = parsed;
                Ok(self.shaders_slot_info())
            }
            _ => Err(PluginError::UnknownSlot(id.to_string())),
        }
    }

    /// Compute combined mpv option key/value pairs from active interpolation & GLSL shader slots.
    pub fn active_mpv_options(&self, vpy_script_path: Option<&Path>) -> Vec<(String, String)> {
        let mut options = Vec::new();

        if self.interpolation.enabled {
            options.extend(mpv_options_for_interpolation(
                &self.interpolation.mode,
                vpy_script_path,
            ));
        }

        if self.shaders.enabled {
            if let Some(opt) = build_mpv_glsl_shaders_option(
                &self.shaders.preset,
                self.shaders.shader_dir.as_deref(),
            ) {
                options.push(opt);
            }
        }

        options
    }

    fn ai_subtitle_slot_info(&self) -> PluginSlotInfo {
        let mut missing = Vec::new();

        let status = if !self.ai_subtitle.enabled {
            PluginStatus::Disabled
        } else {
            let has_ffmpeg = self
                .ai_subtitle
                .ffmpeg_path
                .as_deref()
                .is_some_and(Path::is_file)
                || self.tools.ffmpeg.is_some();
            if !has_ffmpeg {
                missing.push("ffmpeg".to_string());
            }

            match &self.ai_subtitle.whisper {
                WhisperBackend::WhisperCppCli {
                    bin_path,
                    model_path,
                    ..
                } => {
                    let has_bin = bin_path.is_file() || self.tools.whisper_cli.is_some();
                    if !has_bin {
                        missing.push("whisper-cli".to_string());
                    }
                    if !model_path.is_file() {
                        missing.push(format!("whisper-model:{}", model_path.display()));
                    }
                }
                WhisperBackend::WhisperHttpServer { endpoint } => {
                    if endpoint.trim().is_empty() {
                        missing.push("whisper-http-endpoint".to_string());
                    }
                }
            }

            if missing.is_empty() {
                PluginStatus::Ready
            } else {
                PluginStatus::MissingDependency
            }
        };

        PluginSlotInfo {
            id: SLOT_AI_SUBTITLE.to_string(),
            name: "Local AI Bilingual Subtitles".to_string(),
            category: PluginCategory::AiSubtitle,
            status,
            description:
                "Extract audio via ffmpeg, transcribe locally with Whisper (CUDA/HTTP), translate via OpenAI-compatible LLM, and render OLED bilingual ASS subtitles."
                    .to_string(),
            missing_dependencies: missing,
            config: serde_json::to_value(&self.ai_subtitle).unwrap_or(serde_json::Value::Null),
        }
    }

    fn interpolation_slot_info(&self) -> PluginSlotInfo {
        let mut missing = Vec::new();

        let status = if !self.interpolation.enabled
            || matches!(self.interpolation.mode, InterpolationMode::Off)
        {
            PluginStatus::Disabled
        } else {
            match &self.interpolation.mode {
                InterpolationMode::Off => PluginStatus::Disabled,
                InterpolationMode::MpvSmooth => PluginStatus::Ready,
                InterpolationMode::VapourSynthRife { vspipe_path, .. } => {
                    let has_vspipe = vspipe_path.as_deref().is_some_and(Path::is_file)
                        || self.tools.vspipe.is_some();
                    if has_vspipe {
                        PluginStatus::Ready
                    } else {
                        missing.push("vspipe".to_string());
                        PluginStatus::MissingDependency
                    }
                }
            }
        };

        PluginSlotInfo {
            id: SLOT_FRAME_INTERPOLATION.to_string(),
            name: "AI Frame Interpolation".to_string(),
            category: PluginCategory::FrameInterpolation,
            status,
            description:
                "Smooth 120Hz/240Hz motion via built-in mpv display-resample or VapourSynth RIFE (TensorRT / NCNN)."
                    .to_string(),
            missing_dependencies: missing,
            config: serde_json::to_value(&self.interpolation).unwrap_or(serde_json::Value::Null),
        }
    }

    fn shaders_slot_info(&self) -> PluginSlotInfo {
        let mut missing = Vec::new();

        let status = if !self.shaders.enabled || matches!(self.shaders.preset, ShaderPreset::None) {
            PluginStatus::Disabled
        } else {
            missing =
                missing_shader_files(&self.shaders.preset, self.shaders.shader_dir.as_deref());
            if missing.is_empty() {
                PluginStatus::Ready
            } else {
                PluginStatus::MissingDependency
            }
        };

        PluginSlotInfo {
            id: SLOT_GLSL_SHADERS.to_string(),
            name: "GLSL Shader Preset Rack".to_string(),
            category: PluginCategory::GlslShader,
            status,
            description:
                "Real-time gpu-next GLSL upscaling rack supporting ArtCNN, FSRCNNX, Anime4K (Mode A/B/C), and custom shader chains."
                    .to_string(),
            missing_dependencies: missing,
            config: serde_json::to_value(&self.shaders).unwrap_or(serde_json::Value::Null),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "kuro_plugins_test_{label}_{}_{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_extract_audio_cmd_16khz_mono_wav() {
        let args = extract_audio_cmd(Path::new("movie.mkv"), Path::new("out.wav"));
        assert!(args.contains(&"-ar".to_string()));
        assert!(args.contains(&"16000".to_string()));
        assert!(args.contains(&"-ac".to_string()));
        assert!(args.contains(&"1".to_string()));
        assert!(args.contains(&"pcm_s16le".to_string()));
        assert_eq!(args.last().map(String::as_str), Some("out.wav"));

        let args_stream =
            extract_audio_cmd_with_stream(Path::new("anime.mkv"), Path::new("jp.wav"), Some(1));
        let map_pos = args_stream.iter().position(|a| a == "-map").unwrap();
        assert_eq!(args_stream[map_pos + 1], "0:a:1");
    }

    #[test]
    fn test_parse_srt_multiline_bom_and_crlf() {
        let srt = "\u{feff}1\r\n00:00:01,250 --> 00:00:04,500\r\nHello, world!\r\nSecond line.\r\n\r\n2\r\n01:02:03.456 --> 01:02:05.789 X1:100\r\nOnly one line.\r\n";
        let cues = parse_srt(srt).expect("valid SRT must parse");
        assert_eq!(cues.len(), 2);

        assert_eq!(cues[0].start_ms, 1_250);
        assert_eq!(cues[0].end_ms, 4_500);
        assert_eq!(cues[0].original, "Hello, world!\nSecond line.");
        assert_eq!(cues[0].translated, None);

        assert_eq!(cues[1].start_ms, 3_723_456);
        assert_eq!(cues[1].end_ms, 3_725_789);
        assert_eq!(cues[1].original, "Only one line.");
    }

    #[test]
    fn test_parse_srt_rejects_inverted_timestamps() {
        let bad_srt = "1\n00:00:10,000 --> 00:00:05,000\nOops\n";
        let err = parse_srt(bad_srt).unwrap_err();
        assert!(err.to_string().contains("precedes start timestamp"));
    }

    #[test]
    fn test_ass_timestamp_and_bilingual_rendering() {
        assert_eq!(format_ass_timestamp(0), "0:00:00.00");
        assert_eq!(format_ass_timestamp(950), "0:00:00.95");
        assert_eq!(format_ass_timestamp(3_723_459), "1:02:03.45");
        assert_eq!(format_ass_timestamp(36_000_000), "10:00:00.00");

        let cues = vec![
            SubtitleCue {
                start_ms: 1_250,
                end_ms: 4_500,
                original: "Welcome to KuroPlay.\nPure OLED black.".to_string(),
                translated: Some("欢迎使用 KuroPlay。\n纯粹 OLED 漆黑。".to_string()),
            },
            SubtitleCue {
                start_ms: 5_000,
                end_ms: 7_250,
                original: "Untranslated fallback line.".to_string(),
                translated: None,
            },
        ];

        let ass = render_bilingual_ass(&cues, Some("Demo Film"));
        assert!(ass.contains("Title: Demo Film"));
        assert!(ass.contains("ScriptType: v4.00+"));
        assert!(ass.contains(
            "Style: Primary,Microsoft YaHei UI,60,&H00F2F2F2,&H000000FF,&H00000000,&H90000000"
        ));
        assert!(ass
            .contains("Style: Secondary,Segoe UI,38,&H00B8C0CC,&H000000FF,&H00000000,&H90000000"));
        assert!(ass.contains(
            r"Dialogue: 0,0:00:01.25,0:00:04.50,Primary,,0,0,0,,欢迎使用 KuroPlay。\N纯粹 OLED 漆黑。\N{\rSecondary}Welcome to KuroPlay.\NPure OLED black."
        ));
        assert!(ass.contains(
            "Dialogue: 0,0:00:05.00,0:00:07.25,Primary,,0,0,0,,Untranslated fallback line."
        ));
    }

    #[tokio::test]
    async fn test_translate_cues_with_llm_batching_and_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            for batch_idx in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 8192];
                let _ = socket.read(&mut buf).await.unwrap();

                let body = if batch_idx == 0 {
                    r#"{"choices":[{"message":{"role":"assistant","content":"[\"你好世界\",\"第二句\"]"}}]}"#
                } else {
                    r#"{"choices":[{"message":{"role":"assistant","content":"```json\n[\"第三句\"]\n```"}}]}"#
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });

        let cues = vec![
            SubtitleCue {
                start_ms: 0,
                end_ms: 1000,
                original: "Hello world".to_string(),
                translated: None,
            },
            SubtitleCue {
                start_ms: 1000,
                end_ms: 2000,
                original: "Second line".to_string(),
                translated: None,
            },
            SubtitleCue {
                start_ms: 2000,
                end_ms: 3000,
                original: "Third line".to_string(),
                translated: None,
            },
        ];

        let cfg = LlmTranslatorConfig {
            endpoint: format!("http://{addr}/v1/chat/completions"),
            model: "qwen3-14b".to_string(),
            api_key: Some("test-token".to_string()),
            target_lang: "zh-CN".to_string(),
            context_window_lines: 2,
            batch_size: 2,
            timeout_secs: 10,
            enabled: true,
        };

        let translated = translate_cues_with_llm(&cues, &cfg).await.unwrap();
        server.await.unwrap();

        assert_eq!(translated[0].translated.as_deref(), Some("你好世界"));
        assert_eq!(translated[1].translated.as_deref(), Some("第二句"));
        assert_eq!(translated[2].translated.as_deref(), Some("第三句"));
    }

    #[tokio::test]
    async fn test_translate_cues_with_llm_graceful_fallback_on_error() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = socket.read(&mut buf).await.unwrap();
            let body = r#"{"error":"model unavailable"}"#;
            let response = format!(
                "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });

        let cues = vec![SubtitleCue {
            start_ms: 100,
            end_ms: 2000,
            original: "Keep me intact".to_string(),
            translated: None,
        }];
        let cfg = LlmTranslatorConfig {
            endpoint: format!("http://{addr}/v1/chat/completions"),
            batch_size: 4,
            timeout_secs: 5,
            ..LlmTranslatorConfig::default()
        };

        let result = translate_cues_with_llm(&cues, &cfg).await.unwrap();
        server.await.unwrap();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].original, "Keep me intact");
        assert_eq!(result[0].translated, None);
    }

    #[test]
    fn test_generate_rife_vpy_script_tensorrt_and_ncnn() {
        let trt_script = generate_rife_vpy_script(120, "4.22", true);
        assert!(trt_script.contains("from vsrife import rife"));
        assert!(trt_script.contains("clip = video_in"));
        assert!(trt_script.contains("fps_num=120"));
        assert!(trt_script.contains("model=\"4.22\""));
        assert!(trt_script.contains("trt=True"));
        assert!(trt_script.contains("clip.set_output()"));

        let ncnn_script = generate_rife_vpy_script(240, "4.15", false);
        assert!(ncnn_script.contains("core.rife.RIFE"));
        assert!(ncnn_script.contains("fps_num=240"));
        assert!(ncnn_script.contains("trt=False"));
    }

    #[test]
    fn test_interpolation_mpv_options() {
        let smooth = mpv_options_for_interpolation(&InterpolationMode::MpvSmooth, None);
        assert!(smooth.contains(&("interpolation".to_string(), "yes".to_string())));
        assert!(smooth.contains(&("tscale".to_string(), "oversample".to_string())));
        assert!(smooth.contains(&("video-sync".to_string(), "display-resample".to_string())));

        let rife = mpv_options_for_interpolation(
            &InterpolationMode::VapourSynthRife {
                target_fps: 120,
                model: "4.22".to_string(),
                use_tensorrt: true,
                vspipe_path: None,
            },
            Some(Path::new(r"C:\KuroPlay\rife_120.vpy")),
        );
        let vf = rife.iter().find(|(k, _)| k == "vf").unwrap();
        assert!(vf.1.starts_with(r"vapoursynth=C\:/KuroPlay/rife_120.vpy:"));
        assert!(rife.contains(&("hwdec".to_string(), "auto-copy".to_string())));
    }

    #[test]
    fn test_shader_path_joining_windows_vs_unix() {
        let paths = vec![
            PathBuf::from("shaders/Anime4K_Clamp_Highlights.glsl"),
            PathBuf::from("shaders/Anime4K_Upscale_CNN_x2_VL.glsl"),
        ];
        let win = join_shader_paths_for_platform(&paths, true);
        let unix = join_shader_paths_for_platform(&paths, false);

        assert_eq!(
            win,
            "shaders/Anime4K_Clamp_Highlights.glsl;shaders/Anime4K_Upscale_CNN_x2_VL.glsl"
        );
        assert_eq!(
            unix,
            "shaders/Anime4K_Clamp_Highlights.glsl:shaders/Anime4K_Upscale_CNN_x2_VL.glsl"
        );

        let dir = Path::new("/opt/kuroplay/shaders");
        let anime_win = build_glsl_shaders_value(&ShaderPreset::Anime4kModeA, Some(dir), true)
            .expect("Anime4kModeA must produce shaders");
        let anime_unix = build_glsl_shaders_value(&ShaderPreset::Anime4kModeA, Some(dir), false)
            .expect("Anime4kModeA must produce shaders");
        assert_eq!(anime_win.split(';').count(), 6);
        assert_eq!(anime_unix.split(':').count(), 6);
        assert!(build_glsl_shaders_value(&ShaderPreset::None, Some(dir), true).is_none());
    }

    #[test]
    fn test_plugin_registry_status_reporting_and_config_updates() {
        let tmp = unique_temp_dir("registry");
        let fake_ffmpeg = tmp.join("ffmpeg.exe");
        let fake_whisper = tmp.join("whisper-cli.exe");
        let fake_model = tmp.join("ggml-large-v3-turbo.bin");
        let fake_vspipe = tmp.join("vspipe.exe");
        let shader_dir = tmp.join("shaders");
        fs::create_dir_all(&shader_dir).unwrap();
        let artcnn_file = shader_dir.join("ArtCNN_C4F32.glsl");

        fs::write(&fake_ffmpeg, b"stub").unwrap();
        fs::write(&fake_whisper, b"stub").unwrap();
        fs::write(&fake_model, b"stub").unwrap();
        fs::write(&fake_vspipe, b"stub").unwrap();
        fs::write(&artcnn_file, b"//!HOOK LUMA").unwrap();

        // 1. Missing tools -> MissingDependency for AI subtitle, Disabled for interpolation & shaders.
        let mut reg = PluginRegistry::with_tools(RuntimeTools::default());
        let slots = reg.list_slots();
        assert_eq!(slots.len(), 3);
        assert_eq!(slots[0].id, SLOT_AI_SUBTITLE);
        assert_eq!(slots[0].status, PluginStatus::MissingDependency);
        assert!(slots[0]
            .missing_dependencies
            .contains(&"ffmpeg".to_string()));
        assert_eq!(slots[1].status, PluginStatus::Disabled);
        assert_eq!(slots[2].status, PluginStatus::Disabled);

        // 2. Configure AI subtitle with valid files -> Ready.
        let ai_cfg = AiSubtitleConfig {
            enabled: true,
            ffmpeg_path: Some(fake_ffmpeg.clone()),
            whisper: WhisperBackend::WhisperCppCli {
                bin_path: fake_whisper.clone(),
                model_path: fake_model.clone(),
                use_cuda: true,
            },
            ..AiSubtitleConfig::default()
        };
        let ai_slot = reg
            .update_slot_config(SLOT_AI_SUBTITLE, serde_json::to_value(ai_cfg).unwrap())
            .unwrap();
        assert_eq!(ai_slot.status, PluginStatus::Ready);
        assert!(ai_slot.missing_dependencies.is_empty());

        // 3. Configure RIFE without vspipe -> MissingDependency; then with vspipe -> Ready.
        let rife_missing = InterpolationConfig {
            enabled: true,
            mode: InterpolationMode::VapourSynthRife {
                target_fps: 120,
                model: "4.22".to_string(),
                use_tensorrt: true,
                vspipe_path: None,
            },
        };
        let interp_slot = reg
            .update_slot_config(
                SLOT_FRAME_INTERPOLATION,
                serde_json::to_value(rife_missing).unwrap(),
            )
            .unwrap();
        assert_eq!(interp_slot.status, PluginStatus::MissingDependency);
        assert_eq!(interp_slot.missing_dependencies, vec!["vspipe".to_string()]);

        let rife_ready = InterpolationConfig {
            enabled: true,
            mode: InterpolationMode::VapourSynthRife {
                target_fps: 120,
                model: "4.22".to_string(),
                use_tensorrt: true,
                vspipe_path: Some(fake_vspipe.clone()),
            },
        };
        let interp_slot = reg
            .update_slot_config(
                SLOT_FRAME_INTERPOLATION,
                serde_json::to_value(rife_ready).unwrap(),
            )
            .unwrap();
        assert_eq!(interp_slot.status, PluginStatus::Ready);

        // 4. Configure ArtCNN shader with existing shader file -> Ready; Anime4kModeA -> MissingDependency.
        let shader_ready = ShaderRackConfig {
            enabled: true,
            preset: ShaderPreset::ArtCnn,
            shader_dir: Some(shader_dir.clone()),
        };
        let shader_slot = reg
            .update_slot_config(
                SLOT_GLSL_SHADERS,
                serde_json::to_value(shader_ready).unwrap(),
            )
            .unwrap();
        assert_eq!(shader_slot.status, PluginStatus::Ready);

        let mpv_opts = reg.active_mpv_options(Some(Path::new("rife.vpy")));
        assert!(mpv_opts.iter().any(|(k, _)| k == "vf"));
        assert!(mpv_opts.iter().any(|(k, _)| k == "glsl-shaders"));

        let shader_missing = ShaderRackConfig {
            enabled: true,
            preset: ShaderPreset::Anime4kModeA,
            shader_dir: Some(shader_dir.clone()),
        };
        let shader_slot = reg
            .update_slot_config(
                SLOT_GLSL_SHADERS,
                serde_json::to_value(shader_missing).unwrap(),
            )
            .unwrap();
        assert_eq!(shader_slot.status, PluginStatus::MissingDependency);
        assert_eq!(shader_slot.missing_dependencies.len(), 6);

        // 5. Unknown slot ID returns PluginError::UnknownSlot.
        let err = reg
            .update_slot_config("does_not_exist", serde_json::json!({}))
            .unwrap_err();
        assert!(matches!(err, PluginError::UnknownSlot(_)));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_build_whisper_cli_args_cuda_and_cpu() {
        let cuda_backend = WhisperBackend::WhisperCppCli {
            bin_path: PathBuf::from("whisper-cli"),
            model_path: PathBuf::from("models/ggml-large-v3-turbo.bin"),
            use_cuda: true,
        };
        let cuda_args = build_whisper_cli_args(
            &cuda_backend,
            Path::new("audio.wav"),
            Path::new("out_prefix"),
            Some("ja"),
        )
        .unwrap();
        assert!(cuda_args.contains(&"-osrt".to_string()));
        assert!(cuda_args.contains(&"ja".to_string()));
        assert!(!cuda_args.contains(&"-ng".to_string()));

        let cpu_backend = WhisperBackend::WhisperCppCli {
            bin_path: PathBuf::from("whisper-cli"),
            model_path: PathBuf::from("models/ggml-base.bin"),
            use_cuda: false,
        };
        let cpu_args = build_whisper_cli_args(
            &cpu_backend,
            Path::new("audio.wav"),
            Path::new("out_prefix"),
            None,
        )
        .unwrap();
        assert!(cpu_args.contains(&"-ng".to_string()));

        let http_backend = WhisperBackend::WhisperHttpServer {
            endpoint: "http://127.0.0.1:8178/inference".to_string(),
        };
        assert!(build_whisper_cli_args(
            &http_backend,
            Path::new("audio.wav"),
            Path::new("out_prefix"),
            None,
        )
        .is_none());
    }

    #[tokio::test]
    async fn test_transcribe_with_whisper_http_server_mock() {
        let tmp = unique_temp_dir("whisper_http");
        let wav_path = tmp.join("sample.wav");
        fs::write(&wav_path, b"RIFF0000WAVE").unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = vec![0u8; 4096];
            let _ = socket.read(&mut buf).await.unwrap();
            let srt_body = "1\n00:00:00,500 --> 00:00:02,000\nHTTP Whisper cue\n";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{srt_body}",
                srt_body.len()
            );
            socket.write_all(response.as_bytes()).await.unwrap();
        });

        let backend = WhisperBackend::WhisperHttpServer {
            endpoint: format!("http://{addr}/inference"),
        };
        let cues = transcribe_with_whisper(&backend, &wav_path, &tmp, Some("en"))
            .await
            .unwrap();
        server.await.unwrap();

        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].start_ms, 500);
        assert_eq!(cues[0].end_ms, 2000);
        assert_eq!(cues[0].original, "HTTP Whisper cue");

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_shader_directory_discovery_and_builtin_presets() {
        let tmp = unique_temp_dir("shaders_dir");
        fs::write(tmp.join("ArtCNN_C4F32.glsl"), b"//!HOOK LUMA").unwrap();
        fs::write(tmp.join("CustomSharpen.hook"), b"//!HOOK MAIN").unwrap();
        fs::write(tmp.join("README.txt"), b"ignore me").unwrap();

        let status = discover_shader_dir(Some(&tmp));
        assert!(status.exists);
        assert_eq!(
            status.available_shaders,
            vec![
                "ArtCNN_C4F32.glsl".to_string(),
                "CustomSharpen.hook".to_string()
            ]
        );

        let presets = all_builtin_presets();
        assert_eq!(presets.len(), 6);
        assert!(presets.iter().any(|p| p.id == "art_cnn"));
        assert!(presets.iter().any(|p| p.id == "fsrcnnx"));
        assert!(presets.iter().any(|p| p.id == "anime4k_mode_c"));

        let custom = ShaderPreset::Custom(vec!["CustomSharpen.hook".to_string()]);
        assert!(missing_shader_files(&custom, Some(&tmp)).is_empty());
        assert!(!default_shader_dir().as_os_str().is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_detect_vapoursynth_hint_write_vpy_and_mpv_smooth_ready() {
        let tmp = unique_temp_dir("vspipe_hint");
        let fake_vspipe = tmp.join("vspipe.exe");
        fs::write(&fake_vspipe, b"stub").unwrap();

        let runtime = detect_vapoursynth_runtime_with_hint(Some(&fake_vspipe));
        assert!(runtime.available);
        assert_eq!(runtime.vspipe_path.as_deref(), Some(fake_vspipe.as_path()));

        let vpy_out = tmp.join("rife_120.vpy");
        write_rife_vpy_script(&vpy_out, 120, "4.22", true).unwrap();
        let written = fs::read_to_string(&vpy_out).unwrap();
        assert!(written.contains("fps_num=120"));

        let mut reg = PluginRegistry::with_tools(RuntimeTools::default());
        let smooth_cfg = InterpolationConfig {
            enabled: true,
            mode: InterpolationMode::MpvSmooth,
        };
        let slot = reg
            .update_slot_config(
                SLOT_FRAME_INTERPOLATION,
                serde_json::to_value(smooth_cfg).unwrap(),
            )
            .unwrap();
        assert_eq!(slot.status, PluginStatus::Ready);
        assert!(slot.missing_dependencies.is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }
}
