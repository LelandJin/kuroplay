//! KuroPlay Tauri v2 desktop shell wiring UI IPC commands to headless [`kuro_core::KuroCore`].

pub mod commands;
pub mod win_embed;

use std::path::Path;
use std::sync::Arc;

use kuro_core::{KuroCore, KuroCoreConfig};
use tauri::{Manager, WindowEvent};
use tracing::{info, warn};

use crate::commands::ShellState;

/// Resolves an optional initial media file path passed via CLI argument (`kuroplay.exe <video>`).
pub fn resolve_cli_open_path<I, S>(args: I) -> Option<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let candidate = args.into_iter().nth(1)?;
    let trimmed = candidate.as_ref().trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    if path.is_file() {
        let canonical = std::fs::canonicalize(path)
            .ok()
            .map(|p| {
                let s = p.display().to_string();
                s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
            })
            .unwrap_or_else(|| trimmed.to_string());
        Some(canonical)
    } else {
        None
    }
}

/// Launches the KuroPlay Tauri v2 desktop application.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let initial_open_path = resolve_cli_open_path(std::env::args());
    if let Some(ref path) = initial_open_path {
        info!(path = %path, "initial CLI media file detected");
    }

    let core = match KuroCore::new(KuroCoreConfig::default()) {
        Ok(c) => Arc::new(c),
        Err(err) => {
            warn!(error = %err, "falling back to in-memory KuroCore");
            Arc::new(KuroCore::in_memory().expect("in-memory KuroCore must initialize"))
        }
    };

    let shutdown_core = Arc::clone(&core);
    let shell_state = ShellState::with_initial_open_path(core, initial_open_path);

    let app = tauri::Builder::default()
        .manage(shell_state)
        .setup(|app| {
            if let Some(main_window) = app.get_webview_window("main") {
                win_embed::configure_transparent_webview(&main_window);
                match win_embed::extract_window_hwnd(&main_window) {
                    Ok(info) => {
                        info!(
                            platform = %info.platform,
                            supported = info.supported,
                            wid = ?info.wid,
                            dark_mode = info.dark_mode_applied,
                            "{}",
                            info.message
                        );
                    }
                    Err(err) => {
                        warn!(error = %err, "initial HWND probe skipped");
                    }
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Resized(_) = event {
                let state = window.state::<ShellState>();
                if let Some(wid) = state.attached_wid() {
                    win_embed::sync_mpv_child_surface(wid);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_bootstrap,
            commands::mpv_load_file,
            commands::mpv_command,
            commands::mpv_set_quality,
            commands::mpv_get_stats,
            commands::mpv_get_state,
            commands::pick_local_media_file,
            commands::library_list_sources,
            commands::library_add_source,
            commands::library_scan_source,
            commands::library_query_wall,
            commands::library_save_progress,
            commands::plugins_list,
            commands::plugins_update_config,
            commands::plugins_generate_ai_sub,
            commands::window_attach_mpv,
        ])
        .build(tauri::generate_context!())
        .expect("error while building KuroPlay Tauri application");

    app.run(move |_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            shutdown_core.shutdown();
        }
    });
}
