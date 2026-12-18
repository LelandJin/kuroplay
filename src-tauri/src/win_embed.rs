//! Native Win32 `HWND` extraction and OLED surface preparation for `libmpv` `--wid` embedding.
//!
//! On Windows, extracts the real native `HWND` from a Tauri v2 `WebviewWindow` via
//! `raw-window-handle` so `libmpv-2.dll` can render directly through D3D11 (`vo=gpu-next`,
//! `gpu-api=d3d11`, `hwdec=d3d11va`) with true 10-bit HDR/Dolby Vision hardware passthrough.
//! On non-Windows platforms, provides a clean no-op fallback.

use serde::{Deserialize, Serialize};
use tauri::WebviewWindow;

/// Describes the native window handle attachment state for the video engine.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowEmbedInfo {
    /// Platform identifier (`"windows"`, `"linux"`, `"macos"`, etc.).
    pub platform: String,
    /// Whether native HWND embedding is supported on this platform.
    pub supported: bool,
    /// Native window handle value suitable for `libmpv` `--wid` (`Some(hwnd)` on Windows).
    pub wid: Option<i64>,
    /// Whether Win32 immersive dark mode / OLED window attributes were applied.
    pub dark_mode_applied: bool,
    /// Human-readable status or fallback diagnostic.
    pub message: String,
}

/// Extracts the native window ID (`HWND` on Windows) from a Tauri `WebviewWindow`.
///
/// Returns `Ok(WindowEmbedInfo)` containing `wid: Some(hwnd)` on Windows when a valid
/// Win32 handle is available, or `wid: None` with `supported: false` on non-Windows targets.
#[cfg(target_os = "windows")]
pub fn extract_window_hwnd(window: &WebviewWindow) -> Result<WindowEmbedInfo, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

    let handle = window
        .window_handle()
        .map_err(|e| format!("Failed to acquire window handle: {e}"))?;

    match handle.as_raw() {
        RawWindowHandle::Win32(win32) => {
            let raw_isize = win32.hwnd.get();
            let hwnd = raw_isize as HWND;

            // SAFETY: `IsWindow` safely validates whether an arbitrary HWND points to an existing window.
            let is_valid = unsafe { IsWindow(hwnd) != 0 };
            if !is_valid {
                return Err(format!(
                    "Extracted Win32 HWND (0x{raw_isize:x}) is no longer a valid window"
                ));
            }

            let dark_mode_applied = apply_oled_window_attributes(hwnd);

            Ok(WindowEmbedInfo {
                platform: "windows".to_string(),
                supported: true,
                wid: Some(raw_isize as i64),
                dark_mode_applied,
                message: format!(
                    "Native Win32 HWND 0x{raw_isize:x} ready for libmpv D3D11/HDR passthrough"
                ),
            })
        }
        other => Err(format!(
            "Expected Win32 RawWindowHandle on Windows, got {other:?}"
        )),
    }
}

/// Non-Windows no-op fallback so workspace builds and CI remain completely cross-platform.
#[cfg(not(target_os = "windows"))]
pub fn extract_window_hwnd(_window: &WebviewWindow) -> Result<WindowEmbedInfo, String> {
    Ok(WindowEmbedInfo {
        platform: std::env::consts::OS.to_string(),
        supported: false,
        wid: None,
        dark_mode_applied: false,
        message: format!(
            "Win32 HWND --wid embedding is Windows-only (current platform: {}); running in non-embedded fallback mode",
            std::env::consts::OS
        ),
    })
}

/// Best-effort Win32 DWM dark titlebar & OLED pure-black border/caption configuration.
#[cfg(target_os = "windows")]
fn apply_oled_window_attributes(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use std::ffi::c_void;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    };

    let use_dark: i32 = 1;
    // COLORREF for pure #000000 OLED black is 0x00000000.
    let pure_black: u32 = 0x0000_0000;

    // SAFETY: `hwnd` was validated by `IsWindow`, and pointers/sizes match Win32 DWM expectations.
    unsafe {
        let dark_hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const use_dark).cast::<c_void>(),
            std::mem::size_of::<i32>() as u32,
        );
        let _caption_hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR as u32,
            (&raw const pure_black).cast::<c_void>(),
            std::mem::size_of::<u32>() as u32,
        );
        dark_hr == 0
    }
}

/// Formats a `wid` integer into the string representation expected by `libmpv`'s `wid` option.
pub fn format_mpv_wid(wid: i64) -> String {
    wid.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_mpv_wid_produces_decimal_handle() {
        assert_eq!(format_mpv_wid(0x1234), "4660");
        assert_eq!(format_mpv_wid(1_048_576), "1048576");
    }

    #[test]
    fn window_embed_info_serializes_cleanly() {
        let info = WindowEmbedInfo {
            platform: "windows".to_string(),
            supported: true,
            wid: Some(424242),
            dark_mode_applied: true,
            message: "ok".to_string(),
        };
        let json = serde_json::to_string(&info).expect("serialize WindowEmbedInfo");
        assert!(json.contains("\"wid\":424242"));
        assert!(json.contains("\"supported\":true"));
    }
}
