# KuroPlay

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

<p align="center">
  <strong>Headless Rust Core + Tauri v2 纯黑 OLED 桌面媒体播放器</strong><br />
  为 4K 240Hz OLED HDR 显示器与 RTX 50 系显卡打造 —— 集成 libmpv v0.40+ 智能 HDR/杜比视界直通、RTX VSR &amp; True HDR、多源 VFS 海报墙以及本地 AI 字幕 / RIFE 插帧插件槽。
</p>

<p align="center">
  <a href="./README.md">English</a> ·
  <a href="#架构设计">架构设计</a> ·
  <a href="#核心特性">核心特性</a> ·
  <a href="#从源码构建">从源码构建</a> ·
  <a href="./LICENSE">MITNC-1.0 协议</a>
</p>

---

## 项目简介

**KuroPlay** 是一款开源的高质感桌面媒体播放器，采用严格的 **Headless Rust Core（无头核心层）** 与 **纯 `#000000` OLED Tauri v2 界面** 分离架构。所有播放控制、画质策略、媒体库刮削与本地 AI 管线均位于独立的纯 Rust crate 中，由 `kuro-core` 统一编排，完全不依赖任何 UI 框架。

在 Windows 平台上，KuroPlay 通过 `libloading` 动态加载 `libmpv-2.dll`（v0.40+），并利用原生 Win32 `HWND`（`--wid`）实现真正的 10-bit D3D11/HDR 硬件直通（`vo=gpu-next`、`gpu-api=d3d11`、`hwdec=d3d11va`），同时在上层呈现零灰底、极简锐利的纯黑 OLED 悬浮 OSD 与海报墙。

## 核心特性

- **动态加载 `libmpv` v0.40+ 渲染引擎（`kuro-mpv`）**：
  - 零静态 `.lib` 链接依赖，运行时动态加载 `libmpv-2.dll`，缺失 DLL 时优雅降级为安全预览模式。
  - **智能画质决策管线**（`Auto 智能` / `Native HDR/DV` / `RTX VSR + HDR` / `Anime4K / ArtCNN` / `Balanced`）：
    - **原生 4K HDR10 / 杜比视界**：自动启用 `vo=gpu-next`、`target-colorspace-hint=yes`、`tone-mapping=bt.2446a`、`hdr-compute-peak=yes`。
    - **SDR 720p/1080p 超分与 HDR 化**：一键调用 **NVIDIA RTX Video Super Resolution (VSR)** 与 **RTX Video HDR**（`d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr`）。
    - **番剧专属着色器管线**：一键切换 **Anime4K / ArtCNN / FSRCNNX** GLSL 着色器。
  - **OLED 防烧屏保护**：真 `#000000` 纯黑画布、鼠标与 OSD 自动隐藏、暂停自动压暗计时器。
  - **专业播放控制与监控**：支持类 PotPlayer 快捷键（`Space`、`左右方向键`、`[`/`]`、`.`/`,`、`Shift+I`、`F`、`Esc`）、A-B 循环、逐帧步进及实时 `Shift+I` 技术参数 HUD。

- **多源 VFS 与海报墙媒体库（`kuro-library`）**：
  - **统一异步虚拟文件系统**：支持本地目录、SMB/UNC 局域网共享、**WebDAV**（`PROPFIND` XML 解析，开箱兼容 **OpenList / AList / CloudDrive2 / NAS**）、**Emby**、**Jellyfin** 与 **Plex**。
  - **中英文智能文件名解析器**：精准识别电影、剧集与番剧命名规范（`S01E02`、`EP03`、`第04集`、`[字幕组] 标题 - 05 [1080p]`），自动提取分辨率（`4K`/`1080p`）、HDR 徽章（`DV`、`HDR10+`、`HDR10`、`HLG`）、音轨徽章（`Atmos`、`TrueHD`、`DTS-HD`、`FLAC`）与片源标签（`Remux`、`BluRay`、`WEB-DL`）。
  - **SQLite WAL 持久化 + TMDB 中文刮削**：毫秒级海报墙检索与标签筛选、续播进度记录、单影片画质/音轨/字幕记忆。

- **本地 AI 与着色器插件槽（`kuro-plugins`）**：
  - **本地 AI 双语字幕槽**：集成 `ffmpeg` 16kHz 单声道音频提取、`whisper.cpp` CUDA CLI / Whisper HTTP 语音识别，支持对接任意 OpenAI 兼容本地大模型接口（如 `llama.cpp`、Ollama、vLLM）进行上下文分批翻译，并输出 OLED 专属双语 `.ass` 字幕。
  - **AI 补帧插件槽**：支持 `mpv` 原生平滑重采样（`interpolation=yes`, `tscale=oversample`）及 **VapourSynth + RIFE**（自动生成 TensorRT / NCNN `.vpy` 脚本，面向 120/240Hz 高刷屏）。
  - **GLSL 着色器机架**：自动扫描 `%LOCALAPPDATA%\KuroPlay\shaders`，内置 `ArtCNN`、`FSRCNNX`、`Anime4K Mode A/B/C` 与自定义预设。

## 架构设计

```mermaid
flowchart TB
    subgraph UI["Tauri v2 桌面壳 & 纯黑 #000000 OLED UI"]
        React["React 19 + TypeScript + Tailwind v4<br/>(海报墙 / 透明播放舞台 / 画质 HUD / 媒体源管理 / AI 插件架)"]
        Shell["src-tauri (Tauri v2 + win_embed.rs Win32 HWND --wid)"]
    end

    subgraph Core["Headless Rust Core（零 Tauri 依赖）"]
        Facade["kuro-core<br/>(KuroCore 统一门面与核心编排)"]
        Mpv["kuro-mpv<br/>(libmpv-2.dll 动态 FFI + AutoQualityEngine)"]
        Lib["kuro-library<br/>(VFS: Local/SMB/WebDAV/Emby/Jellyfin/OpenList + SQLite WAL + TMDB)"]
        Plug["kuro-plugins<br/>(Whisper + 本地 LLM 双语 ASS / VapourSynth RIFE / GLSL 着色器)"]
    end

    React <-->|"Tauri IPC 命令"| Shell
    Shell -->|"原生 Win32 HWND 直通"| Mpv
    Shell --> Facade
    Facade --> Mpv
    Facade --> Lib
    Facade --> Plug
```

### 目录结构

```text
kuroplay/
├── Cargo.toml                  # Rust Workspace 根配置
├── crates/
│   ├── kuro-mpv/               # libmpv v0.40+ 动态 FFI、智能画质决策引擎、播放遥测
│   ├── kuro-library/           # 智能文件名解析、多源 VFS、SQLite WAL 数据库、TMDB 刮削
│   ├── kuro-plugins/           # 本地 AI 字幕（Whisper+LLM）、RIFE 补帧脚本、GLSL 着色器机架
│   └── kuro-core/              # UI 无关的无头核心门面（编排全部 core crates）
├── src-tauri/                  # Tauri v2 桌面壳、IPC 命令绑定、Win32 HWND 嵌入
├── src/                        # React 19 + Tailwind v4 纯黑 OLED 前端界面
└── bin/                        # 本地动态库目录（已 gitignore；请将 libmpv-2.dll 放于此）
```

## 界面预览

> _纯 `#000000` OLED 海报墙、RTX VSR/HDR 一键画质切换面板与 `Shift+I` 实时技术 HUD。_
>
> _（可在本地启动 `pnpm dev` 进入独立浏览器预览模式，或运行 Tauri 桌面端并保存截图至 `docs/screenshots/`。）_

## 从源码构建

### 环境要求

- **Rust** 1.85+（Windows 支持 `x86_64-pc-windows-gnu` + MinGW64 `gcc` 或 `x86_64-pc-windows-msvc`；Linux/macOS 使用标准工具链）
- **Node.js** 22+ 与 **pnpm** 10+
- **Windows 播放运行时**：从 [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases) 下载 `libmpv-2.dll`（v0.40+），放入 `bin/libmpv-2.dll`（或与编译产物 `kuroplay.exe` 同目录）。

### 1. 安装前端依赖并构建 UI

```bash
pnpm install
pnpm typecheck
pnpm build
```

### 2. 运行 Rust Workspace 测试与编译

```bash
cargo test --workspace
cargo build --workspace
```

### 3. 本地开发运行

```bash
# 纯浏览器模式预览 OLED UI（内置示例 4K DV/HDR/番剧片单与实时模拟遥测）
pnpm dev

# 启动完整 Tauri v2 桌面端
cargo run --manifest-path src-tauri/Cargo.toml
```

## 开源协议

KuroPlay 基于 **MIT + NO CLAUDE License (MITNC-1.0)**（`LicenseRef-MITNC-1.0`）发布，详见 [LICENSE](./LICENSE)。
