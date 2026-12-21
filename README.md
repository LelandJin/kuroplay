# KuroPlay

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

<p align="center">
  <strong>Headless Rust Core + Tauri v2 Pure OLED Media Player</strong><br />
  Built for 4K 240Hz OLED HDR displays &amp; RTX 50-series GPUs — libmpv v0.40+ Auto HDR/DV, RTX VSR &amp; True HDR, Multi-Source VFS, and Local AI Subtitle / RIFE Interpolation Slots.
</p>

<p align="center">
  <a href="./README.zh-CN.md">简体中文</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#features">Features</a> ·
  <a href="#building-from-source">Build</a> ·
  <a href="./LICENSE">MITNC-1.0 License</a>
</p>

---

## Overview

**KuroPlay** is an open-source, high-craft desktop media player engineered around a strict **Headless Rust Core** and a **pure `#000000` OLED Tauri v2 UI**. Instead of coupling playback, media indexing, and AI pipelines to a frontend framework, every core capability lives in independent, UI-agnostic Rust crates orchestrated by `kuro-core`.

On Windows, KuroPlay embeds native `libmpv-2.dll` (v0.40+, dynamically loaded via `libloading`) directly into a native Win32 `HWND` (`--wid`) for zero-copy 10-bit D3D11/HDR hardware passthrough (`vo=gpu-next`, `gpu-api=d3d11`, `hwdec=d3d11va`), while rendering a crisp, floating pure-black OLED OSD and poster wall above it.

## Features

- **Dynamic `libmpv` v0.40+ Engine (`kuro-mpv`)**:
  - Zero static `.lib` dependency — dynamically loads `libmpv-2.dll` at runtime (`libloading`) with graceful fallback when absent.
  - **Auto-Quality Pipeline** (`Auto` / `NativeHdrDv` / `RtxVsrHdr` / `AnimeShader` / `Balanced`):
    - **Native 4K HDR10 / Dolby Vision**: `vo=gpu-next`, `target-colorspace-hint=yes`, `tone-mapping=bt.2446a`, `hdr-compute-peak=yes`.
    - **SDR 720p/1080p Upscaling**: Automatic **NVIDIA RTX Video Super Resolution (VSR)** + **RTX Video HDR** (`d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr`).
    - **Anime Pipeline**: One-click **Anime4K / ArtCNN / FSRCNNX** GLSL shader presets.
  - **OLED Burn-in Shield**: True `#000000` canvas, auto-hiding cursor & OSD, and configurable pause dim timer.
  - **Pro Controls & Telemetry**: PotPlayer-inspired keyboard shortcuts (`Space`, `ArrowLeft/Right`, `[`/`]`, `.`/`,`, `Shift+I`, `F`, `Esc`), A-B loop, frame stepping, and real-time `Shift+I` technical HUD.

- **Unified VFS & Poster Wall (`kuro-library`)**:
  - **Multi-Source Virtual Filesystem**: Local folders, SMB/UNC shares, **WebDAV** (`PROPFIND` XML — works out-of-the-box with **OpenList / AList / CloudDrive2 / NAS**), **Emby**, **Jellyfin**, and **Plex**.
  - **Bilingual Smart Parser**: Parses English & Chinese movie/TV/anime filenames (`S01E02`, `EP03`, `第04集`, `[SubGroup] Title - 05 [1080p]`) into clean titles, resolution (`4K`/`1080p`), HDR badges (`DV`, `HDR10+`, `HDR10`, `HLG`), audio badges (`Atmos`, `TrueHD`, `DTS-HD`, `FLAC`), and source tags (`Remux`, `BluRay`, `WEB-DL`).
  - **SQLite WAL Store + TMDB zh-CN Scraper**: Instant poster wall search/filtering, continue-watching resume positions, and per-item playback overrides.

- **Local AI & Shader Plugin Slots (`kuro-plugins`)**:
  - **Local AI Subtitle Slot**: Extracts 16kHz mono audio via `ffmpeg`, transcribes via `whisper.cpp` CUDA CLI or Whisper HTTP server, translates with any OpenAI-compatible local LLM (e.g., `llama.cpp`, Ollama, vLLM), and renders OLED-styled bilingual `.ass` subtitles.
  - **AI Frame Interpolation Slot**: Switch between native `mpv` smooth resampling (`interpolation=yes`, `tscale=oversample`) and **VapourSynth + RIFE** (TensorRT / NCNN `.vpy` script generation for 120/240fps playback).
  - **GLSL Shader Preset Rack**: Discovers shaders from `%LOCALAPPDATA%\KuroPlay\shaders` with curated presets (`ArtCNN`, `FSRCNNX`, `Anime4K Mode A/B/C`, `Custom`).

## Architecture

```mermaid
flowchart TB
    subgraph UI["Tauri v2 Shell & Pure #000000 OLED UI"]
        React["React 19 + TypeScript + Tailwind v4<br/>(PosterWall / PlayerStage / QualityHud / SourceManager / PluginRack)"]
        Shell["src-tauri (Tauri v2 + win_embed.rs Win32 HWND --wid)"]
    end

    subgraph Core["Headless Rust Core (Zero Tauri Dependency)"]
        Facade["kuro-core<br/>(KuroCore Facade & Orchestration)"]
        Mpv["kuro-mpv<br/>(Dynamic libmpv-2.dll FFI + AutoQualityEngine)"]
        Lib["kuro-library<br/>(VFS: Local/SMB/WebDAV/Emby/Jellyfin/OpenList + SQLite WAL + TMDB)"]
        Plug["kuro-plugins<br/>(Whisper + Local LLM Bilingual ASS / VapourSynth RIFE / GLSL Shaders)"]
    end

    React <-->|"Tauri IPC Commands"| Shell
    Shell -->|"Native Win32 HWND"| Mpv
    Shell --> Facade
    Facade --> Mpv
    Facade --> Lib
    Facade --> Plug
```

### Workspace Layout

```text
kuroplay/
├── Cargo.toml                  # Cargo workspace root
├── crates/
│   ├── kuro-mpv/               # Dynamic libmpv v0.40+ FFI, Auto-Quality Engine, telemetry
│   ├── kuro-library/           # Media filename parser, VFS, SQLite WAL DB, TMDB scraper
│   ├── kuro-plugins/           # Local AI Subtitle (Whisper+LLM), RIFE VPY, GLSL shader rack
│   └── kuro-core/              # UI-agnostic headless facade unifying all core crates
├── src-tauri/                  # Tauri v2 desktop shell, IPC commands, Win32 HWND embed
├── src/                        # React 19 + Tailwind v4 Pure OLED UI
└── bin/                        # Local runtime DLLs (git-ignored; place libmpv-2.dll here)
```

## Screenshots

> _Pure `#000000` OLED Poster Wall, RTX VSR/HDR Quality Switcher, and floating `Shift+I` Technical HUD._
>
> _(Add rendered screenshots to `docs/screenshots/` after local launch — the frontend also supports standalone browser preview mode via `pnpm dev`.)_

## Building from Source

### Prerequisites

- **Rust** 1.85+ (`x86_64-pc-windows-gnu` with MinGW64 `gcc` or `x86_64-pc-windows-msvc` on Windows; standard toolchain on Linux/macOS)
- **Node.js** 22+ & **pnpm** 10+
- **Windows runtime (for live video playback)**: Download `libmpv-2.dll` (v0.40+ from [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases)) and place it in `bin/libmpv-2.dll` (or next to the built `kuroplay.exe`).

### 1. Install Frontend Dependencies & Build UI

```bash
pnpm install
pnpm typecheck
pnpm build
```

### 2. Run Rust Workspace Tests & Build

```bash
cargo test --workspace
cargo build --workspace
```

### 3. Development Mode (UI Preview or Full Tauri Desktop)

```bash
# Pure browser OLED UI preview (with simulated catalog & telemetry)
pnpm dev

# Full Tauri v2 desktop shell (requires Tauri CLI or `cargo run -p kuroplay`)
cargo run -p kuroplay
```

## License

KuroPlay is licensed under the **MIT + NO CLAUDE License (MITNC-1.0)** (`LicenseRef-MITNC-1.0`). See [LICENSE](./LICENSE) for full details.
