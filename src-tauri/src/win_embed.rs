//! Native Win32 `HWND` extraction, WebView2 transparency compositing, and native file picker
//! helpers for `libmpv` `--wid` embedding.
//!
//! On Windows, extracts the real native `HWND` from a Tauri v2 `WebviewWindow` via
//! `raw-window-handle` so `libmpv-2.dll` can render directly through D3D11 (`vo=gpu-next`,
//! `gpu-api=d3d11`, `hwdec=d3d11va`) with true 10-bit HDR/Dolby Vision hardware passthrough
//! behind a transparent (`RGBA(0,0,0,0)`) WebView2 OLED OSD layer.
//! On non-Windows platforms, provides clean no-op fallbacks.

use serde::{Deserialize, Serialize};
use tauri::window::Color;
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

/// Ensures the Tauri WebView2 surface uses a fully transparent background (`RGBA(0, 0, 0, 0)`)
/// so the underlying `libmpv` D3D11/HDR child HWND renders visibly through transparent OSD areas.
pub fn configure_transparent_webview(window: &WebviewWindow) {
    let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
}

/// Extracts the native window ID (`HWND` on Windows) from a Tauri `WebviewWindow`.
///
/// Also enforces transparent WebView2 compositing (`Color(0, 0, 0, 0)`) and Win32 dark frame
/// attributes on Windows.
#[cfg(target_os = "windows")]
pub fn extract_window_hwnd(window: &WebviewWindow) -> Result<WindowEmbedInfo, String> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

    configure_transparent_webview(window);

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
            sync_mpv_child_surface(raw_isize as i64);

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
pub fn extract_window_hwnd(window: &WebviewWindow) -> Result<WindowEmbedInfo, String> {
    configure_transparent_webview(window);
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

/// Synchronizes `libmpv`'s `class='mpv'` child window geometry and Z-order behind `WRY_WEBVIEW`
/// inside the host `HWND`.
#[cfg(target_os = "windows")]
pub fn sync_mpv_child_surface(parent_wid: i64) {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetClientRect, GetWindowLongPtrW, IsWindow, SetWindowLongPtrW, SetWindowPos,
        GWL_STYLE, HWND_BOTTOM, HWND_TOP, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, WS_CLIPSIBLINGS,
    };

    let parent = parent_wid as isize as HWND;
    // SAFETY: Validate parent HWND before querying child windows.
    unsafe {
        if IsWindow(parent) == 0 {
            return;
        }

        let mpv_class: Vec<u16> = "mpv\0".encode_utf16().collect();
        let webview_class: Vec<u16> = "WRY_WEBVIEW\0".encode_utf16().collect();

        let mpv_hwnd = FindWindowExW(parent, null_mut(), mpv_class.as_ptr(), null_mut());
        let webview_hwnd = FindWindowExW(parent, null_mut(), webview_class.as_ptr(), null_mut());

        if !mpv_hwnd.is_null() {
            // Ensure `mpv` child window is NOT clipped out by sibling `WRY_WEBVIEW`.
            let style = GetWindowLongPtrW(mpv_hwnd, GWL_STYLE);
            if (style & (WS_CLIPSIBLINGS as isize)) != 0 {
                SetWindowLongPtrW(mpv_hwnd, GWL_STYLE, style & !(WS_CLIPSIBLINGS as isize));
            }

            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(parent, &raw mut rect) != 0 {
                let width = (rect.right - rect.left).max(1);
                let height = (rect.bottom - rect.top).max(1);
                SetWindowPos(
                    mpv_hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
            }
        }

        if !webview_hwnd.is_null() {
            SetWindowPos(
                webview_hwnd,
                HWND_TOP,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_ASYNCWINDOWPOS,
            );
        }
    }
}

/// Non-Windows no-op stub for child surface sync.
#[cfg(not(target_os = "windows"))]
pub fn sync_mpv_child_surface(_parent_wid: i64) {}

/// Opens the native Windows file picker (`GetOpenFileNameW`) filtered for local media files.
///
/// Must be invoked from a blocking worker thread so the UI event loop stays responsive.
#[cfg(target_os = "windows")]
pub fn pick_local_media_file_dialog(owner_wid: Option<i64>) -> Result<Option<String>, String> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST,
        OPENFILENAMEW,
    };

    let filter: Vec<u16> =
        "Video Files (*.mp4;*.mkv;*.mov;*.avi;*.webm;*.ts;*.m2ts)\0*.mp4;*.mkv;*.mov;*.avi;*.webm;*.ts;*.m2ts\0All Files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
    let title: Vec<u16> = "打开本地视频 — KuroPlay\0".encode_utf16().collect();
    let mut file_buf: Vec<u16> = vec![0u16; 4096];

    let owner: HWND = owner_wid
        .map(|w| w as isize as HWND)
        .unwrap_or_else(null_mut);

    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.nFilterIndex = 1;
    ofn.lpstrFile = file_buf.as_mut_ptr();
    ofn.nMaxFile = file_buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

    // SAFETY: `ofn` pointers refer to live UTF-16 buffers that outlive `GetOpenFileNameW`.
    let ok = unsafe { GetOpenFileNameW(&raw mut ofn) != 0 };
    if !ok {
        return Ok(None);
    }

    let end = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    let path = String::from_utf16_lossy(&file_buf[..end]);
    if path.trim().is_empty() {
        Ok(None)
    } else {
        Ok(Some(path))
    }
}

/// Non-Windows fallback for local media file picker.
#[cfg(not(target_os = "windows"))]
pub fn pick_local_media_file_dialog(_owner_wid: Option<i64>) -> Result<Option<String>, String> {
    Ok(None)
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
