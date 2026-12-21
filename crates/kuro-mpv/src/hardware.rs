//! Runtime GPU and primary display detection for adaptive playback pipelines.
//!
//! Uses lightweight Win32 display APIs (`EnumDisplayDevicesW`, `EnumDisplaySettingsW`,
//! and `DisplayConfigGetDeviceInfo`) on Windows with zero COM/subprocess overhead,
//! and falls back safely to a generic SDR 1080p60 profile on other platforms or if
//! detection fails.

use serde::{Deserialize, Serialize};

/// Detected GPU vendor used to gate vendor-specific filters (such as NVIDIA RTX VSR / CUDA).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum GpuVendor {
    Nvidia,
    Intel,
    Amd,
    #[default]
    Unknown,
}

impl GpuVendor {
    /// Classify a GPU vendor from a Win32 PnP `DeviceID` (e.g. `PCI\VEN_8086&...`) or adapter name.
    pub fn from_device_id_or_name(device_id: &str, name: &str) -> Self {
        let id_upper = device_id.to_ascii_uppercase();
        if id_upper.contains("VEN_10DE") {
            return Self::Nvidia;
        }
        if id_upper.contains("VEN_8086") {
            return Self::Intel;
        }
        if id_upper.contains("VEN_1002") || id_upper.contains("VEN_1022") {
            return Self::Amd;
        }

        let name_lower = name.to_ascii_lowercase();
        if name_lower.contains("nvidia")
            || name_lower.contains("geforce")
            || name_lower.contains("rtx")
            || name_lower.contains("gtx")
        {
            Self::Nvidia
        } else if name_lower.contains("intel") || name_lower.contains("iris") {
            Self::Intel
        } else if name_lower.contains("amd") || name_lower.contains("radeon") {
            Self::Amd
        } else {
            Self::Unknown
        }
    }
}

/// Detected host GPU and primary display capabilities.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub gpu_name: String,
    pub gpu_vendor: GpuVendor,
    pub display_width: u32,
    pub display_height: u32,
    pub refresh_hz: f64,
    pub hdr_enabled: bool,
    pub supports_rtx_vsr: bool,
    pub supports_cuda: bool,
}

impl Default for HardwareProfile {
    /// Safe conservative baseline suited for generic SDR 1080p60 laptops/desktops.
    fn default() -> Self {
        Self {
            gpu_name: "D3D11 Hardware Adapter".to_string(),
            gpu_vendor: GpuVendor::Unknown,
            display_width: 1920,
            display_height: 1080,
            refresh_hz: 60.0,
            hdr_enabled: false,
            supports_rtx_vsr: false,
            supports_cuda: false,
        }
    }
}

impl HardwareProfile {
    /// Explicit reference preset for NVIDIA RTX + 4K 240Hz OLED HDR workstations (used in tests).
    pub fn nvidia_rtx_oled_preset() -> Self {
        Self {
            gpu_name: "NVIDIA GeForce RTX 5090".to_string(),
            gpu_vendor: GpuVendor::Nvidia,
            display_width: 3840,
            display_height: 2160,
            refresh_hz: 240.0,
            hdr_enabled: true,
            supports_rtx_vsr: true,
            supports_cuda: true,
        }
    }

    /// Recommended mpv `dither-depth` (`"10"` for HDR displays, `"auto"` for SDR displays).
    pub fn recommended_dither_depth(&self) -> &'static str {
        if self.hdr_enabled {
            "10"
        } else {
            "auto"
        }
    }

    /// Whether the adapter is likely an integrated / lower-power GPU where heavy shaders should be avoided by default.
    pub fn is_low_power_gpu(&self) -> bool {
        matches!(self.gpu_vendor, GpuVendor::Intel | GpuVendor::Unknown)
    }

    /// Human-readable GPU summary for bootstrap & UI chrome.
    pub fn gpu_adapter_label(&self) -> String {
        if self.supports_rtx_vsr {
            format!("{} (RTX VSR / TrueHDR Ready)", self.gpu_name)
        } else {
            format!("{} (D3D11VA)", self.gpu_name)
        }
    }

    /// Human-readable display summary for bootstrap & status headers.
    pub fn display_profile_label(&self) -> String {
        let hz = self.refresh_hz.round() as u32;
        let dyn_range = if self.hdr_enabled { "HDR" } else { "SDR" };
        format!(
            "{}×{} {}Hz {} · Pure #000000",
            self.display_width, self.display_height, hz, dyn_range
        )
    }
}

/// Detect the active GPU adapter and primary monitor mode on the current host.
pub fn detect_hardware_profile() -> HardwareProfile {
    #[cfg(target_os = "windows")]
    {
        detect_windows_hardware().unwrap_or_default()
    }
    #[cfg(not(target_os = "windows"))]
    {
        HardwareProfile::default()
    }
}

#[cfg(target_os = "windows")]
fn utf16_cstr_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

#[cfg(target_os = "windows")]
fn detect_windows_hardware() -> Option<HardwareProfile> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW,
        DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
    };

    let mut chosen: Option<(String, String, String)> = None;
    let mut fallback: Option<(String, String, String)> = None;

    for idx in 0..16u32 {
        let mut dev: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dev.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;

        // SAFETY: `dev` is zero-initialized with `cb` set to its exact struct size.
        let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), idx, &mut dev, 0) };
        if ok == 0 {
            break;
        }

        let flags = dev.StateFlags;
        if flags & DISPLAY_DEVICE_ACTIVE == 0 {
            continue;
        }

        let dev_name = utf16_cstr_to_string(&dev.DeviceName);
        let gpu_name = utf16_cstr_to_string(&dev.DeviceString);
        let dev_id = utf16_cstr_to_string(&dev.DeviceID);

        if flags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
            chosen = Some((dev_name, gpu_name, dev_id));
            break;
        }

        if fallback.is_none() {
            fallback = Some((dev_name, gpu_name, dev_id));
        }
    }

    let (dev_name, gpu_name, dev_id) = chosen.or(fallback)?;
    let gpu_vendor = GpuVendor::from_device_id_or_name(&dev_id, &gpu_name);

    let mut width = 1920u32;
    let mut height = 1080u32;
    let mut refresh_hz = 60.0f64;

    let dev_name_wide: Vec<u16> = dev_name.encode_utf16().chain(std::iter::once(0)).collect();
    let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;

    // SAFETY: `dev_name_wide` is NUL-terminated UTF-16 and `mode.dmSize` is properly initialized.
    if unsafe { EnumDisplaySettingsW(dev_name_wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode) }
        != 0
    {
        if mode.dmPelsWidth > 0 && mode.dmPelsHeight > 0 {
            width = mode.dmPelsWidth;
            height = mode.dmPelsHeight;
        }
        if mode.dmDisplayFrequency > 1 {
            refresh_hz = mode.dmDisplayFrequency as f64;
        }
    }

    let hdr_enabled = detect_windows_hdr_enabled(&dev_name).unwrap_or(false);
    let is_nvidia = gpu_vendor == GpuVendor::Nvidia;

    Some(HardwareProfile {
        gpu_name: if gpu_name.is_empty() {
            "D3D11 Hardware Adapter".to_string()
        } else {
            gpu_name
        },
        gpu_vendor,
        display_width: width,
        display_height: height,
        refresh_hz,
        hdr_enabled,
        supports_rtx_vsr: is_nvidia,
        supports_cuda: is_nvidia,
    })
}

#[cfg(target_os = "windows")]
fn detect_windows_hdr_enabled(primary_gdi_name: &str) -> Option<bool> {
    use windows_sys::Win32::Devices::Display::{
        DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QueryDisplayConfig,
        DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
        DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, QDC_ONLY_ACTIVE_PATHS,
    };

    let mut path_count = 0u32;
    let mut mode_count = 0u32;

    // SAFETY: Out pointers refer to valid stack variables.
    if unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) }
        != 0
        || path_count == 0
    {
        return None;
    }

    let mut paths: Vec<DISPLAYCONFIG_PATH_INFO> = vec![unsafe { std::mem::zeroed() }; path_count as usize];
    let mut modes: Vec<DISPLAYCONFIG_MODE_INFO> = vec![unsafe { std::mem::zeroed() }; mode_count as usize];

    // SAFETY: Buffers have capacity matching `path_count` and `mode_count`.
    if unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            std::ptr::null_mut(),
        )
    } != 0
    {
        return None;
    }

    let mut any_hdr = false;
    let mut matched_primary: Option<bool> = None;

    for path in paths.iter().take(path_count as usize) {
        let mut src_name: DISPLAYCONFIG_SOURCE_DEVICE_NAME = unsafe { std::mem::zeroed() };
        src_name.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: std::mem::size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        };

        let is_primary = if unsafe { DisplayConfigGetDeviceInfo(&mut src_name.header) } == 0 {
            utf16_cstr_to_string(&src_name.viewGdiDeviceName)
                .eq_ignore_ascii_case(primary_gdi_name)
        } else {
            false
        };

        let mut color_info: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = unsafe { std::mem::zeroed() };
        color_info.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
            size: std::mem::size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32,
            adapterId: path.targetInfo.adapterId,
            id: path.targetInfo.id,
        };

        if unsafe { DisplayConfigGetDeviceInfo(&mut color_info.header) } == 0 {
            // Bit 0: advancedColorSupported, Bit 1: advancedColorEnabled.
            let bits = unsafe { color_info.Anonymous.value };
            let enabled = (bits & 0x2) != 0;
            if is_primary {
                matched_primary = Some(enabled);
                break;
            }
            if enabled {
                any_hdr = true;
            }
        }
    }

    matched_primary.or(Some(any_hdr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendor_detection_parses_pci_ids_and_names() {
        assert_eq!(
            GpuVendor::from_device_id_or_name(r"PCI\VEN_10DE&DEV_2B85", "Generic"),
            GpuVendor::Nvidia
        );
        assert_eq!(
            GpuVendor::from_device_id_or_name(r"PCI\VEN_8086&DEV_8A56", "Intel(R) UHD Graphics"),
            GpuVendor::Intel
        );
        assert_eq!(
            GpuVendor::from_device_id_or_name(r"PCI\VEN_1002&DEV_744C", "Radeon RX 7900 XTX"),
            GpuVendor::Amd
        );
        assert_eq!(
            GpuVendor::from_device_id_or_name("", "NVIDIA GeForce RTX 4090"),
            GpuVendor::Nvidia
        );
        assert_eq!(GpuVendor::from_device_id_or_name("", "Unknown Adapter"), GpuVendor::Unknown);
    }

    #[test]
    fn labels_and_dither_depth_reflect_capabilities() {
        let sdr = HardwareProfile {
            gpu_name: "Intel(R) UHD Graphics".to_string(),
            gpu_vendor: GpuVendor::Intel,
            display_width: 1920,
            display_height: 1080,
            refresh_hz: 60.0,
            hdr_enabled: false,
            supports_rtx_vsr: false,
            supports_cuda: false,
        };
        assert_eq!(sdr.recommended_dither_depth(), "auto");
        assert!(sdr.is_low_power_gpu());
        assert!(sdr.display_profile_label().contains("1920×1080 60Hz SDR"));

        let rtx = HardwareProfile::nvidia_rtx_oled_preset();
        assert_eq!(rtx.recommended_dither_depth(), "10");
        assert!(!rtx.is_low_power_gpu());
        assert!(rtx.display_profile_label().contains("3840×2160 240Hz HDR"));
    }
}
