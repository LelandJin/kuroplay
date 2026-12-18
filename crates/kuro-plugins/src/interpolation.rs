use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Frame interpolation strategy for smooth high-refresh playback on OLED displays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
#[derive(Default)]
pub enum InterpolationMode {
    /// Native cadence without frame interpolation (e.g. 24p pulldown-free).
    #[default]
    Off,
    /// Built-in libmpv temporal interpolation (`interpolation=yes`, `tscale=oversample`, `video-sync=display-resample`).
    MpvSmooth,
    /// Real-time AI optical-flow interpolation via VapourSynth + RIFE (TensorRT / NCNN).
    VapourSynthRife {
        target_fps: u32,
        model: String,
        #[serde(default = "default_true")]
        use_tensorrt: bool,
        #[serde(default)]
        vspipe_path: Option<PathBuf>,
    },
}

/// Persisted configuration for the Frame Interpolation plugin slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterpolationConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub mode: InterpolationMode,
}

impl Default for InterpolationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: InterpolationMode::Off,
        }
    }
}

/// Result of probing the local VapourSynth (`vspipe`) runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VapourSynthRuntime {
    pub available: bool,
    pub vspipe_path: Option<PathBuf>,
    pub version: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Detect whether VapourSynth (`vspipe`) is available on `PATH` or common installation directories.
pub fn detect_vapoursynth_runtime() -> VapourSynthRuntime {
    detect_vapoursynth_runtime_with_hint(None)
}

/// Detect VapourSynth runtime, prioritizing an optional user-specified `vspipe` path.
pub fn detect_vapoursynth_runtime_with_hint(custom_vspipe: Option<&Path>) -> VapourSynthRuntime {
    if let Some(custom) = custom_vspipe {
        if custom.is_file() {
            let version = probe_vspipe_version(custom);
            return VapourSynthRuntime {
                available: true,
                vspipe_path: Some(custom.to_path_buf()),
                version,
            };
        }
    }

    for candidate in candidate_vspipe_paths() {
        if candidate.is_file() {
            let version = probe_vspipe_version(&candidate);
            return VapourSynthRuntime {
                available: true,
                vspipe_path: Some(candidate),
                version,
            };
        }
    }

    VapourSynthRuntime {
        available: false,
        vspipe_path: None,
        version: None,
    }
}

fn candidate_vspipe_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let exe_names: &[&str] = if cfg!(windows) {
        &["vspipe.exe", "vspipe"]
    } else {
        &["vspipe"]
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in exe_names {
                candidates.push(dir.join(name));
            }
        }
    }

    if cfg!(windows) {
        if let Ok(program_files) = std::env::var("ProgramFiles") {
            candidates.push(
                PathBuf::from(&program_files)
                    .join("VapourSynth")
                    .join("core")
                    .join("vspipe.exe"),
            );
        }
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            candidates.push(
                PathBuf::from(&local_app_data)
                    .join("Programs")
                    .join("VapourSynth")
                    .join("core")
                    .join("vspipe.exe"),
            );
            candidates.push(
                PathBuf::from(&local_app_data)
                    .join("VapourSynth")
                    .join("core")
                    .join("vspipe.exe"),
            );
        }
        candidates.push(PathBuf::from(r"C:\VapourSynth\core\vspipe.exe"));
    } else {
        candidates.push(PathBuf::from("/usr/bin/vspipe"));
        candidates.push(PathBuf::from("/usr/local/bin/vspipe"));
        candidates.push(PathBuf::from("/opt/homebrew/bin/vspipe"));
    }

    candidates
}

fn probe_vspipe_version(vspipe_path: &Path) -> Option<String> {
    let output = Command::new(vspipe_path).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(ToString::to_string)
}

/// Generate a clean VapourSynth `.vpy` script for mpv's `vapoursynth` filter using `vsrife`.
///
/// Supports TensorRT (`trt=True`) on NVIDIA GPUs as well as NCNN/PyTorch fallback when `use_tensorrt` is `false`.
pub fn generate_rife_vpy_script(target_fps: u32, model: &str, use_tensorrt: bool) -> String {
    let clamped_fps = target_fps.clamp(24, 480);
    let safe_model = sanitize_python_str(if model.trim().is_empty() {
        "4.22"
    } else {
        model.trim()
    });
    let backend_comment = if use_tensorrt {
        "TensorRT FP16 acceleration (recommended for NVIDIA RTX GPUs)"
    } else {
        "NCNN / PyTorch fallback backend"
    };

    let backend_block = if use_tensorrt {
        format!(
            r#"    clip = rife(
        clip,
        model="{safe_model}",
        fps_num={clamped_fps},
        fps_den=1,
        trt=True,
        trt_optimization_level=3,
        sc=True,
    )"#
        )
    } else {
        format!(
            r#"    if hasattr(core, "rife"):
        # rife-ncnn-vulkan VapourSynth plugin fallback
        clip = core.rife.RIFE(clip, fps_num={clamped_fps}, fps_den=1, sc=True)
    else:
        clip = rife(
            clip,
            model="{safe_model}",
            fps_num={clamped_fps},
            fps_den=1,
            trt=False,
            sc=True,
        )"#
        )
    };

    format!(
        r#"# Generated by KuroPlay — VapourSynth RIFE Frame Interpolation
# Backend: {backend_comment}
import vapoursynth as vs
from vsrife import rife

core = vs.core
clip = video_in

src_format = clip.format.id
src_fps = container_fps if "container_fps" in globals() and container_fps > 0 else 23.976

if src_fps < {clamped_fps}:
    clip = core.resize.Bicubic(clip, format=vs.RGBS, matrix_in_s="709")
{backend_block}
    clip = core.resize.Bicubic(clip, format=src_format, matrix_s="709")

clip.set_output()
"#
    )
}

fn sanitize_python_str(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], "")
}

/// Write the generated VapourSynth RIFE `.vpy` script to disk.
pub fn write_rife_vpy_script(
    path: &Path,
    target_fps: u32,
    model: &str,
    use_tensorrt: bool,
) -> std::io::Result<PathBuf> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let script = generate_rife_vpy_script(target_fps, model, use_tensorrt);
    std::fs::write(path, script)?;
    Ok(path.to_path_buf())
}

/// Build the mpv option key/value pairs required for the chosen [`InterpolationMode`].
pub fn mpv_options_for_interpolation(
    mode: &InterpolationMode,
    vpy_script_path: Option<&Path>,
) -> Vec<(String, String)> {
    match mode {
        InterpolationMode::Off => vec![("interpolation".to_string(), "no".to_string())],
        InterpolationMode::MpvSmooth => vec![
            ("interpolation".to_string(), "yes".to_string()),
            ("tscale".to_string(), "oversample".to_string()),
            ("video-sync".to_string(), "display-resample".to_string()),
        ],
        InterpolationMode::VapourSynthRife { .. } => {
            let script_path = vpy_script_path
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|| "kuroplay_rife.vpy".to_string());
            let escaped = escape_mpv_filter_arg(&script_path);
            vec![
                ("interpolation".to_string(), "no".to_string()),
                ("hwdec".to_string(), "auto-copy".to_string()),
                ("video-sync".to_string(), "display-resample".to_string()),
                (
                    "vf".to_string(),
                    format!("vapoursynth={escaped}:buffered-frames=4:concurrent-frames=4"),
                ),
            ]
        }
    }
}

fn escape_mpv_filter_arg(value: &str) -> String {
    value.replace(':', r"\:")
}
