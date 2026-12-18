use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Curated GLSL shader presets for mpv `gpu-next`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "preset", content = "files", rename_all = "snake_case")]
#[derive(Default)]
pub enum ShaderPreset {
    /// No external GLSL shaders (native HDR/DV or RTX VSR pipeline).
    #[default]
    None,
    /// ArtCNN high-precision CNN luma doubler (sharp detail, minimal ringing).
    ArtCnn,
    /// FSRCNNX x2 neural upscaler for live-action and animation.
    Fsrcnnx,
    /// Anime4K Mode A (HQ): Restoration-first pipeline for noisy/compressed anime.
    Anime4kModeA,
    /// Anime4K Mode B (HQ): Balanced soft restoration + line-art sharpening.
    Anime4kModeB,
    /// Anime4K Mode C (HQ): Pure upscaling + light denoise for clean Blu-ray anime.
    Anime4kModeC,
    /// User-supplied ordered list of GLSL shader paths or filenames.
    Custom(Vec<String>),
}

/// Human-readable metadata for a GLSL shader preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderPresetInfo {
    pub preset: ShaderPreset,
    pub id: String,
    pub name: String,
    pub description: String,
    pub shader_files: Vec<String>,
    pub recommended_for: String,
}

/// Discovered shader directory and installed `.glsl`/`.hook` files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderDirectoryStatus {
    pub directory: PathBuf,
    pub exists: bool,
    pub available_shaders: Vec<String>,
}

/// Persisted configuration for the GLSL Shader Rack plugin slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderRackConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub preset: ShaderPreset,
    #[serde(default)]
    pub shader_dir: Option<PathBuf>,
}

impl Default for ShaderRackConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: ShaderPreset::None,
            shader_dir: None,
        }
    }
}

/// Return the default per-user shader directory (`%LOCALAPPDATA%\KuroPlay\shaders` on Windows).
pub fn default_shader_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            if !local_app_data.trim().is_empty() {
                return PathBuf::from(local_app_data)
                    .join("KuroPlay")
                    .join("shaders");
            }
        }
        PathBuf::from("KuroPlay").join("shaders")
    }

    #[cfg(not(windows))]
    {
        if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
            if !xdg_data.trim().is_empty() {
                return PathBuf::from(xdg_data).join("kuroplay").join("shaders");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("kuroplay")
                    .join("shaders");
            }
        }
        PathBuf::from("shaders")
    }
}

/// Discover shader directory status and list installed `.glsl` / `.hook` filenames.
pub fn discover_shader_dir(custom_dir: Option<&Path>) -> ShaderDirectoryStatus {
    let directory = custom_dir
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(default_shader_dir);

    if !directory.is_dir() {
        return ShaderDirectoryStatus {
            directory,
            exists: false,
            available_shaders: Vec::new(),
        };
    }

    let mut available_shaders = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let is_shader = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("glsl") || ext.eq_ignore_ascii_case("hook"))
                    .unwrap_or(false);
                if is_shader {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        available_shaders.push(name.to_string());
                    }
                }
            }
        }
    }
    available_shaders.sort();

    ShaderDirectoryStatus {
        directory,
        exists: true,
        available_shaders,
    }
}

/// Return metadata and ordered shader filenames for a given [`ShaderPreset`].
pub fn preset_metadata(preset: &ShaderPreset) -> ShaderPresetInfo {
    match preset {
        ShaderPreset::None => ShaderPresetInfo {
            preset: ShaderPreset::None,
            id: "none".to_string(),
            name: "None (Native)".to_string(),
            description: "Disable external GLSL shaders; rely on native mpv scaling or RTX VSR."
                .to_string(),
            shader_files: Vec::new(),
            recommended_for: "Native 4K HDR/DV content and RTX VSR+HDR mode".to_string(),
        },
        ShaderPreset::ArtCnn => ShaderPresetInfo {
            preset: ShaderPreset::ArtCnn,
            id: "art_cnn".to_string(),
            name: "ArtCNN C4F32".to_string(),
            description:
                "High-precision convolutional luma doubler with crisp textures and minimal ringing."
                    .to_string(),
            shader_files: vec!["ArtCNN_C4F32.glsl".to_string()],
            recommended_for: "High-end GPUs (RTX 40/50 series) upscaling 1080p film & anime to 4K"
                .to_string(),
        },
        ShaderPreset::Fsrcnnx => ShaderPresetInfo {
            preset: ShaderPreset::Fsrcnnx,
            id: "fsrcnnx".to_string(),
            name: "FSRCNNX x2 16-0-4-1".to_string(),
            description:
                "Fast Super-Resolution CNN x2 preserving natural film grain and sharp edges."
                    .to_string(),
            shader_files: vec!["FSRCNNX_x2_16-0-4-1.glsl".to_string()],
            recommended_for: "General 720p/1080p live-action and mixed media".to_string(),
        },
        ShaderPreset::Anime4kModeA => ShaderPresetInfo {
            preset: ShaderPreset::Anime4kModeA,
            id: "anime4k_mode_a".to_string(),
            name: "Anime4K Mode A (HQ)".to_string(),
            description:
                "Restoration-first Anime4K v4.x HQ chain removing compression artifacts and blur."
                    .to_string(),
            shader_files: vec![
                "Anime4K_Clamp_Highlights.glsl".to_string(),
                "Anime4K_Restore_CNN_VL.glsl".to_string(),
                "Anime4K_Upscale_CNN_x2_VL.glsl".to_string(),
                "Anime4K_AutoDownscalePre_x2.glsl".to_string(),
                "Anime4K_AutoDownscalePre_x4.glsl".to_string(),
                "Anime4K_Upscale_CNN_x2_M.glsl".to_string(),
            ],
            recommended_for: "1080p/720p streaming anime with visible compression or softness"
                .to_string(),
        },
        ShaderPreset::Anime4kModeB => ShaderPresetInfo {
            preset: ShaderPreset::Anime4kModeB,
            id: "anime4k_mode_b".to_string(),
            name: "Anime4K Mode B (HQ)".to_string(),
            description:
                "Balanced soft restoration and perceptual upscaling preserving delicate line art."
                    .to_string(),
            shader_files: vec![
                "Anime4K_Clamp_Highlights.glsl".to_string(),
                "Anime4K_Restore_CNN_Soft_VL.glsl".to_string(),
                "Anime4K_Upscale_CNN_x2_VL.glsl".to_string(),
                "Anime4K_AutoDownscalePre_x2.glsl".to_string(),
                "Anime4K_AutoDownscalePre_x4.glsl".to_string(),
                "Anime4K_Upscale_CNN_x2_M.glsl".to_string(),
            ],
            recommended_for: "Modern 1080p anime (balanced sharpness without oversharpening)"
                .to_string(),
        },
        ShaderPreset::Anime4kModeC => ShaderPresetInfo {
            preset: ShaderPreset::Anime4kModeC,
            id: "anime4k_mode_c".to_string(),
            name: "Anime4K Mode C (HQ)".to_string(),
            description:
                "Pure CNN upscaling with subtle denoising for clean high-bitrate anime masters."
                    .to_string(),
            shader_files: vec![
                "Anime4K_Clamp_Highlights.glsl".to_string(),
                "Anime4K_Upscale_Denoise_CNN_x2_VL.glsl".to_string(),
                "Anime4K_AutoDownscalePre_x2.glsl".to_string(),
                "Anime4K_AutoDownscalePre_x4.glsl".to_string(),
                "Anime4K_Upscale_CNN_x2_M.glsl".to_string(),
            ],
            recommended_for: "Clean 1080p Blu-ray / Remux anime sources".to_string(),
        },
        ShaderPreset::Custom(files) => ShaderPresetInfo {
            preset: ShaderPreset::Custom(files.clone()),
            id: "custom".to_string(),
            name: "Custom GLSL Chain".to_string(),
            description: "User-defined ordered GLSL shader chain.".to_string(),
            shader_files: files.clone(),
            recommended_for: "Advanced custom mpv shader pipelines".to_string(),
        },
    }
}

/// List all built-in shader presets with metadata.
pub fn all_builtin_presets() -> Vec<ShaderPresetInfo> {
    [
        ShaderPreset::None,
        ShaderPreset::ArtCnn,
        ShaderPreset::Fsrcnnx,
        ShaderPreset::Anime4kModeA,
        ShaderPreset::Anime4kModeB,
        ShaderPreset::Anime4kModeC,
    ]
    .iter()
    .map(preset_metadata)
    .collect()
}

/// Resolve preset shader filenames against the shader directory (preserving absolute paths).
pub fn resolve_shader_paths(preset: &ShaderPreset, shader_dir: Option<&Path>) -> Vec<PathBuf> {
    let base_dir = shader_dir
        .filter(|p| !p.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(default_shader_dir);

    preset_metadata(preset)
        .shader_files
        .into_iter()
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| {
            let candidate = PathBuf::from(&entry);
            if candidate.is_absolute() {
                candidate
            } else {
                base_dir.join(candidate)
            }
        })
        .collect()
}

/// Return any shader filenames required by `preset` that do not exist on disk.
pub fn missing_shader_files(preset: &ShaderPreset, shader_dir: Option<&Path>) -> Vec<String> {
    resolve_shader_paths(preset, shader_dir)
        .into_iter()
        .filter(|path| !path.is_file())
        .map(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| path.to_string_lossy().into_owned())
        })
        .collect()
}

/// Join shader paths using mpv's platform-specific list separator (`;` on Windows, `:` on Unix).
pub fn join_shader_paths_for_platform(paths: &[PathBuf], is_windows: bool) -> String {
    let sep = if is_windows { ";" } else { ":" };
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

/// Build the raw `glsl-shaders` option value for a target platform.
pub fn build_glsl_shaders_value(
    preset: &ShaderPreset,
    shader_dir: Option<&Path>,
    is_windows: bool,
) -> Option<String> {
    let paths = resolve_shader_paths(preset, shader_dir);
    if paths.is_empty() {
        return None;
    }
    let joined = join_shader_paths_for_platform(&paths, is_windows);
    if joined.is_empty() {
        None
    } else {
        Some(joined)
    }
}

/// Build the mpv `("glsl-shaders", value)` option pair for the current host OS.
pub fn build_mpv_glsl_shaders_option(
    preset: &ShaderPreset,
    shader_dir: Option<&Path>,
) -> Option<(String, String)> {
    let value = build_glsl_shaders_value(preset, shader_dir, cfg!(windows))?;
    Some(("glsl-shaders".to_string(), value))
}
