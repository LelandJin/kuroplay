import type {
  AppBootstrap,
  MediaItem,
  MediaProbe,
  MediaSource,
  MediaTrack,
  OledShieldConfig,
  PlaybackStats,
  PluginSlotInfo,
  QualityMode,
} from '../types/kuro';

function encodeSvg(svg: string): string {
  return `data:image/svg+xml;charset=UTF-8,${encodeURIComponent(svg.trim())}`;
}

function makePosterArt(opts: {
  primary: string;
  secondary: string;
  accent: string;
  monogram: string;
  tag: string;
  motif: 'horizon' | 'monolith' | 'rings' | 'prism' | 'eclipse' | 'grid';
}): string {
  const { primary, secondary, accent, monogram, tag, motif } = opts;
  let shape = '';
  if (motif === 'horizon') {
    shape = `
      <ellipse cx="200" cy="360" rx="220" ry="90" fill="${primary}" opacity="0.45" filter="url(#blur)" />
      <rect x="0" y="360" width="400" height="240" fill="#000000" opacity="0.88" />
      <line x1="28" y1="360" x2="372" y2="360" stroke="${accent}" stroke-width="1.5" opacity="0.85" />
      <circle cx="200" cy="312" r="56" fill="url(#orb)" opacity="0.92" />
    `;
  } else if (motif === 'monolith') {
    shape = `
      <ellipse cx="200" cy="240" rx="165" ry="210" fill="${primary}" opacity="0.34" filter="url(#blur)" />
      <rect x="148" y="128" width="104" height="270" rx="2" fill="#040406" stroke="${accent}" stroke-opacity="0.55" stroke-width="1.2" />
      <line x1="200" y1="72" x2="200" y2="128" stroke="${accent}" stroke-opacity="0.7" stroke-width="1" />
      <circle cx="200" cy="180" r="140" fill="none" stroke="${secondary}" stroke-opacity="0.22" stroke-width="1" />
    `;
  } else if (motif === 'rings') {
    shape = `
      <circle cx="200" cy="260" r="150" fill="${primary}" opacity="0.32" filter="url(#blur)" />
      <circle cx="200" cy="260" r="126" fill="none" stroke="${accent}" stroke-opacity="0.52" stroke-width="1.2" />
      <circle cx="200" cy="260" r="88" fill="none" stroke="${secondary}" stroke-opacity="0.65" stroke-width="1.5" />
      <circle cx="200" cy="260" r="44" fill="#000000" stroke="${accent}" stroke-opacity="0.9" stroke-width="1.5" />
      <line x1="36" y1="260" x2="364" y2="260" stroke="${accent}" stroke-opacity="0.35" stroke-width="1" />
    `;
  } else if (motif === 'prism') {
    shape = `
      <polygon points="200,96 322,332 78,332" fill="url(#orb)" opacity="0.26" stroke="${accent}" stroke-opacity="0.75" stroke-width="1.4" />
      <polygon points="200,152 284,312 116,312" fill="#000000" fill-opacity="0.7" stroke="${secondary}" stroke-opacity="0.55" stroke-width="1" />
      <line x1="200" y1="96" x2="200" y2="410" stroke="${accent}" stroke-opacity="0.4" stroke-width="1" />
    `;
  } else if (motif === 'eclipse') {
    shape = `
      <circle cx="200" cy="245" r="122" fill="${primary}" opacity="0.6" filter="url(#blur)" />
      <circle cx="200" cy="245" r="88" fill="#000000" stroke="${accent}" stroke-width="2" stroke-opacity="0.88" />
      <ellipse cx="200" cy="245" rx="176" ry="30" fill="none" stroke="${secondary}" stroke-width="1.5" stroke-opacity="0.75" transform="rotate(-14 200 245)" />
    `;
  } else {
    shape = `
      <circle cx="290" cy="180" r="140" fill="${primary}" opacity="0.4" filter="url(#blur)" />
      <circle cx="110" cy="340" r="130" fill="${secondary}" opacity="0.3" filter="url(#blur)" />
      <path d="M40 420 L360 120 M40 340 L280 120 M120 420 L360 200" stroke="${accent}" stroke-opacity="0.32" stroke-width="1" />
      <rect x="64" y="136" width="272" height="248" fill="none" stroke="${accent}" stroke-opacity="0.38" stroke-width="1" />
    `;
  }

  return encodeSvg(`
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 600" width="400" height="600">
      <defs>
        <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stop-color="#000000"/>
          <stop offset="55%" stop-color="#05060b"/>
          <stop offset="100%" stop-color="#000000"/>
        </linearGradient>
        <radialGradient id="orb" cx="50%" cy="45%" r="55%">
          <stop offset="0%" stop-color="${accent}" stop-opacity="0.95"/>
          <stop offset="50%" stop-color="${primary}" stop-opacity="0.55"/>
          <stop offset="100%" stop-color="#000000" stop-opacity="0"/>
        </radialGradient>
        <filter id="blur" x="-40%" y="-40%" width="180%" height="180%">
          <feGaussianBlur stdDeviation="34"/>
        </filter>
      </defs>
      <rect width="400" height="600" fill="url(#bg)"/>
      ${shape}
      <rect x="0" y="0" width="400" height="600" fill="none" stroke="rgba(255,255,255,0.08)" stroke-width="2"/>
      <text x="28" y="486" fill="rgba(255,255,255,0.52)" font-family="ui-monospace,Consolas,monospace" font-size="13" letter-spacing="3">${tag}</text>
      <text x="28" y="556" fill="rgba(255,255,255,0.16)" font-family="Inter,Segoe UI,sans-serif" font-weight="800" font-size="68" letter-spacing="-2">${monogram}</text>
    </svg>
  `);
}

function makeBackdropArt(primary: string, secondary: string, accent: string): string {
  return encodeSvg(`
    <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 900" width="1600" height="900">
      <defs>
        <radialGradient id="glowA" cx="74%" cy="34%" r="54%">
          <stop offset="0%" stop-color="${primary}" stop-opacity="0.52"/>
          <stop offset="48%" stop-color="${secondary}" stop-opacity="0.18"/>
          <stop offset="100%" stop-color="#000000" stop-opacity="0"/>
        </radialGradient>
        <radialGradient id="glowB" cx="28%" cy="76%" r="42%">
          <stop offset="0%" stop-color="${accent}" stop-opacity="0.22"/>
          <stop offset="100%" stop-color="#000000" stop-opacity="0"/>
        </radialGradient>
      </defs>
      <rect width="1600" height="900" fill="#000000"/>
      <rect width="1600" height="900" fill="url(#glowA)"/>
      <rect width="1600" height="900" fill="url(#glowB)"/>
      <g opacity="0.26" stroke="${accent}" fill="none">
        <circle cx="1140" cy="360" r="240" stroke-width="1"/>
        <circle cx="1140" cy="360" r="360" stroke-width="0.7" stroke-dasharray="4 10"/>
        <line x1="620" y1="620" x2="1520" y2="620" stroke-width="1" stroke-opacity="0.6"/>
      </g>
    </svg>
  `);
}

export const PREVIEW_SOURCES: MediaSource[] = [
  {
    id: 'src-local-nvme',
    name: '本地 4K Remux 影库 (T:\\Media)',
    kind: 'Local',
    endpoint: 'T:\\Media\\4K-Remux',
    enabled: true,
    item_count: 42,
    last_scanned_at: '2026-12-18 01:45',
    status: 'connected',
  },
  {
    id: 'src-nas-smb',
    name: 'ROG NAS 万兆影库 (SMB)',
    kind: 'Smb',
    endpoint: '\\\\192.168.50.10\\Cinema',
    username: 'kuro',
    enabled: true,
    item_count: 186,
    last_scanned_at: '2026-12-18 01:12',
    status: 'connected',
  },
  {
    id: 'src-openlist-dav',
    name: 'OpenList / AList 115 直连 (WebDAV)',
    kind: 'OpenList',
    endpoint: 'https://alist.lan:5244/dav/Cinema',
    username: 'admin',
    enabled: true,
    item_count: 318,
    last_scanned_at: '2026-12-18 00:50',
    status: 'connected',
  },
  {
    id: 'src-emby-home',
    name: 'Emby 剧集 & 番剧中心',
    kind: 'Emby',
    endpoint: 'http://192.168.50.10:8096',
    api_key: 'configured',
    enabled: true,
    item_count: 264,
    last_scanned_at: '2026-12-18 01:28',
    status: 'connected',
  },
];

export const PREVIEW_CATALOG: MediaItem[] = [
  {
    id: 'item-dune-2',
    source_id: 'src-local-nvme',
    source_kind: 'Local',
    path: 'T:\\Media\\4K-Remux\\Dune.Part.Two.2024.2160p.UHD.BluRay.REMUX.DV.HDR10.TrueHD.7.1.Atmos.mkv',
    title: '沙丘 2',
    original_title: 'Dune: Part Two',
    year: 2024,
    overview:
      '保罗·厄崔迪与弗雷曼人联手踏上复仇之路，在厄拉科斯的无垠沙海与纯黑夜幕间抉择帝国与宇宙的命运。UHD Blu-ray 原盘 Remux，完整保留 Dolby Vision Profile 7 FEL 与 Dolby TrueHD 7.1 Atmos 音轨。',
    rating: 8.8,
    poster_url: makePosterArt({
      primary: '#d97706',
      secondary: '#7c3aed',
      accent: '#fbbf24',
      monogram: 'DUNE',
      tag: 'UHD REMUX · DV P7',
      motif: 'horizon',
    }),
    backdrop_url: makeBackdropArt('#b45309', '#6d28d9', '#fbbf24'),
    accent_hex: '#fbbf24',
    badges: ['4K', 'DV', 'HDR10', 'Atmos', 'Remux'],
    resolution: '3840×2160',
    duration_secs: 9960,
    resume_secs: 4120,
    last_played_at: '刚刚',
    is_anime: false,
    file_size_gb: 84.6,
    probe: {
      width: 3840,
      height: 2160,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: true,
      is_dolby_vision: true,
      dv_profile: 7,
      is_anime: false,
    },
    sibling_subtitles: [
      'Dune.Part.Two.2024.zh-CN.ass',
      'Dune.Part.Two.2024.en.srt',
    ],
  },
  {
    id: 'item-br2049',
    source_id: 'src-local-nvme',
    source_kind: 'Local',
    path: 'T:\\Media\\4K-Remux\\Blade.Runner.2049.2017.2160p.UHD.BluRay.REMUX.HDR10.TrueHD.7.1.Atmos.mkv',
    title: '银翼杀手 2049',
    original_title: 'Blade Runner 2049',
    year: 2017,
    overview:
      '罗杰·狄金斯传奇级 HDR 摄影参考片：拉斯维加斯琥珀尘暴与霓虹雨夜在纯黑 OLED 像素级自发光下呈现极致明暗层次。',
    rating: 8.6,
    poster_url: makePosterArt({
      primary: '#0891b2',
      secondary: '#ea580c',
      accent: '#22d3ee',
      monogram: '2049',
      tag: 'REFERENCE HDR10',
      motif: 'monolith',
    }),
    backdrop_url: makeBackdropArt('#0e7490', '#c2410c', '#22d3ee'),
    accent_hex: '#22d3ee',
    badges: ['4K', 'HDR10', 'Atmos', 'Remux'],
    resolution: '3840×2160',
    duration_secs: 9810,
    resume_secs: 6480,
    last_played_at: '昨天 23:18',
    is_anime: false,
    file_size_gb: 76.2,
    probe: {
      width: 3840,
      height: 2160,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: true,
      is_dolby_vision: false,
      dv_profile: null,
      is_anime: false,
    },
    sibling_subtitles: ['Blade.Runner.2049.zh-CN.ass'],
  },
  {
    id: 'item-interstellar',
    source_id: 'src-nas-smb',
    source_kind: 'Smb',
    path: '\\\\192.168.50.10\\Cinema\\Interstellar.2014.IMAX.2160p.UHD.BluRay.REMUX.HDR10.DTS-HD.MA.5.1.mkv',
    title: '星际穿越 (IMAX 满屏版)',
    original_title: 'Interstellar',
    year: 2014,
    overview:
      '卡冈图雅黑洞吸积盘与深空零亮度星野是 4K OLED 面板最严苛的暗场与高亮对比测试素材。',
    rating: 9.3,
    poster_url: makePosterArt({
      primary: '#f59e0b',
      secondary: '#0ea5e9',
      accent: '#fde68a',
      monogram: 'IMAX',
      tag: 'UHD IMAX · 10-BIT',
      motif: 'eclipse',
    }),
    backdrop_url: makeBackdropArt('#d97706', '#0284c7', '#fde68a'),
    accent_hex: '#fde68a',
    badges: ['4K', 'HDR10', 'DTS-HD', 'Remux'],
    resolution: '3840×2160',
    duration_secs: 10140,
    resume_secs: 2890,
    last_played_at: '2 天前',
    is_anime: false,
    file_size_gb: 89.4,
    probe: {
      width: 3840,
      height: 2160,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: true,
      is_dolby_vision: false,
      dv_profile: null,
      is_anime: false,
    },
    sibling_subtitles: ['Interstellar.IMAX.zh-CN.ass'],
  },
  {
    id: 'item-frieren',
    source_id: 'src-emby-home',
    source_kind: 'Emby',
    path: 'http://192.168.50.10:8096/Videos/frieren-s01e28/stream.mkv',
    title: '葬送的芙莉莲',
    original_title: '葬送のフリーレン',
    year: 2024,
    season: 1,
    episode: 28,
    overview:
      '打倒魔王之后的千年旅程。1080p BDRip 10-bit FLAC 源，自动触发 ArtCNN / Anime4K 二次元线条重建管线，并可选 RTX 5090 RIFE 120fps 插帧。',
    rating: 9.5,
    poster_url: makePosterArt({
      primary: '#8b5cf6',
      secondary: '#06b6d4',
      accent: '#e879f9',
      monogram: 'EP28',
      tag: 'BD 1080P · ANIME4K',
      motif: 'rings',
    }),
    backdrop_url: makeBackdropArt('#7c3aed', '#0891b2', '#e879f9'),
    accent_hex: '#e879f9',
    badges: ['1080p', 'Anime', 'FLAC', 'BluRay'],
    resolution: '1920×1080',
    duration_secs: 1470,
    resume_secs: 920,
    last_played_at: '今天 00:40',
    is_anime: true,
    file_size_gb: 3.1,
    probe: {
      width: 1920,
      height: 1080,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: false,
      is_dolby_vision: false,
      dv_profile: null,
      is_anime: true,
    },
    sibling_subtitles: ['Frieren.S01E28.bilingual.ass'],
  },
  {
    id: 'item-oppenheimer',
    source_id: 'src-openlist-dav',
    source_kind: 'OpenList',
    path: 'https://alist.lan:5244/dav/Cinema/Oppenheimer.2023.2160p.UHD.BluRay.DV.HDR10.DTS-HD.mkv',
    title: '奥本海默',
    original_title: 'Oppenheimer',
    year: 2023,
    overview:
      '65mm IMAX 胶片黑白与彩色交错叙事。通过 OpenList WebDAV 原画直链播放，Dolby Vision + DTS-HD MA 无损透传。',
    rating: 8.9,
    poster_url: makePosterArt({
      primary: '#ea580c',
      secondary: '#dc2626',
      accent: '#fb923c',
      monogram: 'TRIN',
      tag: 'WEBDAV · DV / IMAX',
      motif: 'prism',
    }),
    backdrop_url: makeBackdropArt('#c2410c', '#991b1b', '#fb923c'),
    accent_hex: '#fb923c',
    badges: ['4K', 'DV', 'HDR10', 'DTS-HD', 'BluRay'],
    resolution: '3840×2160',
    duration_secs: 10809,
    resume_secs: 0,
    is_anime: false,
    file_size_gb: 68.7,
    probe: {
      width: 3840,
      height: 2160,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: true,
      is_dolby_vision: true,
      dv_profile: 8,
      is_anime: false,
    },
    sibling_subtitles: [],
  },
  {
    id: 'item-severance',
    source_id: 'src-openlist-dav',
    source_kind: 'OpenList',
    path: 'https://alist.lan:5244/dav/Series/Severance.S02E01.2160p.ATVP.WEB-DL.DV.Atmos.mkv',
    title: '人生切割术',
    original_title: 'Severance',
    year: 2025,
    season: 2,
    episode: 1,
    overview:
      '卢蒙工业记忆分离实验进入第二季。Apple TV+ 4K Dolby Vision Profile 5 + Atmos 极简冷峻美学。',
    rating: 9.1,
    poster_url: makePosterArt({
      primary: '#10b981',
      secondary: '#0284c7',
      accent: '#34d399',
      monogram: 'S02',
      tag: 'DV PROFILE 5 · ATMOS',
      motif: 'grid',
    }),
    backdrop_url: makeBackdropArt('#059669', '#0369a1', '#34d399'),
    accent_hex: '#34d399',
    badges: ['4K', 'DV', 'Atmos', 'WEB-DL'],
    resolution: '3840×2160',
    duration_secs: 3420,
    resume_secs: 0,
    is_anime: false,
    file_size_gb: 9.4,
    probe: {
      width: 3840,
      height: 2160,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: false,
      is_dolby_vision: true,
      dv_profile: 5,
      is_anime: false,
    },
    sibling_subtitles: ['Severance.S02E01.zh-CN.srt'],
  },
  {
    id: 'item-f1-sdr',
    source_id: 'src-nas-smb',
    source_kind: 'Smb',
    path: '\\\\192.168.50.10\\Cinema\\Top.Gun.Maverick.1080p.SDR.WEB-DL.mkv',
    title: '壮志凌云 2 (RTX VSR 示范)',
    original_title: 'Top Gun: Maverick (1080p SDR)',
    year: 2022,
    overview:
      '1080p SDR 8-bit 演示片源：自动命中 RTX 5090 `d3d11vpp` Video Super Resolution 2x 超分 + NVIDIA TrueHDR 动态转换，将普通 SDR 瞬时升级至 4K HDR 观感。',
    rating: 8.5,
    poster_url: makePosterArt({
      primary: '#10b981',
      secondary: '#06b6d4',
      accent: '#6ee7b7',
      monogram: 'VSR',
      tag: '1080P SDR → RTX VSR',
      motif: 'horizon',
    }),
    backdrop_url: makeBackdropArt('#047857', '#0e7490', '#34d399'),
    accent_hex: '#34d399',
    badges: ['1080p', 'RTX VSR', 'WEB-DL'],
    resolution: '1920×1080',
    duration_secs: 7815,
    resume_secs: 0,
    is_anime: false,
    file_size_gb: 6.8,
    probe: {
      width: 1920,
      height: 1080,
      fps: 23.976,
      bit_depth: 8,
      is_hdr10: false,
      is_dolby_vision: false,
      dv_profile: null,
      is_anime: false,
    },
    sibling_subtitles: [],
  },
  {
    id: 'item-suzume',
    source_id: 'src-emby-home',
    source_kind: 'Emby',
    path: 'http://192.168.50.10:8096/Videos/suzume-4k/stream.mkv',
    title: '铃芽之旅',
    original_title: 'すずめの戸締まり',
    year: 2022,
    overview:
      '新海诚光影美学代表作，4K UHD HDR10 + TrueHD Atmos 原盘封装，色彩通透锐利，无灰雾暗场极佳。',
    rating: 8.2,
    poster_url: makePosterArt({
      primary: '#2563eb',
      secondary: '#ec4899',
      accent: '#60a5fa',
      monogram: 'DOOR',
      tag: '4K ANIME · HDR10',
      motif: 'monolith',
    }),
    backdrop_url: makeBackdropArt('#1d4ed8', '#be185d', '#60a5fa'),
    accent_hex: '#60a5fa',
    badges: ['4K', 'HDR10', 'Atmos', 'Anime', 'Remux'],
    resolution: '3840×2160',
    duration_secs: 7320,
    resume_secs: 0,
    is_anime: true,
    file_size_gb: 54.2,
    probe: {
      width: 3840,
      height: 2160,
      fps: 23.976,
      bit_depth: 10,
      is_hdr10: true,
      is_dolby_vision: false,
      dv_profile: null,
      is_anime: true,
    },
    sibling_subtitles: ['Suzume.2022.zh-CN.ass'],
  },
];

export const DEFAULT_OLED_SHIELD: OledShieldConfig = {
  pure_black_bg: true,
  cursor_autohide_ms: 1500,
  pause_dim_secs: 180,
};

export const PREVIEW_PLUGINS: PluginSlotInfo[] = [
  {
    id: 'ai-subtitle',
    name: '本地 AI 听译双语字幕',
    category: 'ai_subtitle',
    status: 'Ready',
    description:
      'ffmpeg 16kHz 抽音 → Whisper CUDA / HTTP 语音转写 → 本地 OpenAI 兼容 LLM 语境批量润色，输出 OLED 友好双语 .ass 字幕。',
    detected_tools: ['ffmpeg', 'whisper-cli (CUDA)', 'local-llm :8080'],
    config: {
      whisper_mode: 'cuda_cli',
      whisper_bin_path: 'whisper-cli.exe',
      whisper_model_path: 'models/ggml-large-v3-turbo.bin',
      whisper_http_endpoint: 'http://127.0.0.1:8178/inference',
      use_cuda: true,
      llm_endpoint: 'http://127.0.0.1:8080/v1/chat/completions',
      llm_model: 'qwen3-32b-local',
      llm_api_key: '',
      target_lang: 'zh-CN',
      context_window_lines: 12,
      bilingual_ass: true,
    },
  },
  {
    id: 'frame-interpolation',
    name: 'AI 补帧 & 240Hz 平滑引擎',
    category: 'interpolation',
    status: 'Ready',
    description:
      '支持零负担 mpv display-resample 平滑，或 RTX 5090 VapourSynth RIFE TensorRT 实时 120fps / 240fps 补帧（适配 PG32UCWM 240Hz）。',
    detected_tools: ['mpv display-resample', 'vspipe (VapourSynth R70)', 'TensorRT 10'],
    config: {
      mode: 'MpvSmooth',
      target_fps: 120,
      rife_model: 'rife4.25-lite-fp16-trt',
      use_tensorrt: true,
      vspipe_path: 'vspipe.exe',
    },
  },
  {
    id: 'glsl-shaders',
    name: 'GLSL 画质着色器架',
    category: 'shader',
    status: 'Ready',
    description:
      '内置 ArtCNN、FSRCNNX 与 Anime4K Mode A/B/C 预设，支持加载 %LOCALAPPDATA%\\KuroPlay\\shaders 自定义 .glsl 管线。',
    detected_tools: ['gpu-next (libplacebo)', 'D3D11 compute shaders'],
    config: {
      preset: 'ArtCnn',
      shader_dir: '%LOCALAPPDATA%\\KuroPlay\\shaders',
      custom_shaders: [],
    },
  },
];

export const DEFAULT_AUDIO_TRACKS: MediaTrack[] = [
  {
    id: 1,
    kind: 'audio',
    title: 'English · Dolby TrueHD 7.1 Atmos',
    lang: 'eng',
    codec: 'truehd',
    channels: '7.1',
    is_default: true,
    is_selected: true,
  },
  {
    id: 2,
    kind: 'audio',
    title: '国语配音 · AC-3 5.1',
    lang: 'zh-CN',
    codec: 'ac3',
    channels: '5.1',
    is_default: false,
    is_selected: false,
  },
  {
    id: 3,
    kind: 'audio',
    title: 'Director Commentary · AAC 2.0',
    lang: 'eng',
    codec: 'aac',
    channels: '2.0',
    is_default: false,
    is_selected: false,
  },
];

export const DEFAULT_SUB_TRACKS: MediaTrack[] = [
  {
    id: 1,
    kind: 'sub',
    title: '简体双语特效 · OLED ASS (外挂)',
    lang: 'zh-CN',
    codec: 'ass',
    is_default: true,
    is_selected: true,
  },
  {
    id: 2,
    kind: 'sub',
    title: '繁體中文 · PGS',
    lang: 'zh-TW',
    codec: 'hdmv_pgs_subtitle',
    is_default: false,
    is_selected: false,
  },
  {
    id: 3,
    kind: 'sub',
    title: 'English SDH · SRT',
    lang: 'eng',
    codec: 'subrip',
    is_default: false,
    is_selected: false,
  },
];

export function resolveQualityStats(
  requested: QualityMode,
  probe: MediaProbe,
  interpolationMode: string = 'MpvSmooth',
  rifeFps: number = 120,
  shaderPreset: string = 'ArtCnn',
): PlaybackStats {
  let resolved: QualityMode = requested;
  let reason = '';

  if (requested === 'Auto') {
    if (probe.is_dolby_vision || probe.is_hdr10) {
      resolved = 'NativeHdrDv';
      reason = probe.is_dolby_vision
        ? `检测到 Dolby Vision Profile ${probe.dv_profile ?? 8} 10-bit 片源，自动启用原生 HDR/DV 硬件直通`
        : '检测到原生 HDR10 10-bit 片源，自动启用 D3D11VA 原生色域直通与峰值映射';
    } else if (probe.is_anime && probe.height <= 1080) {
      resolved = 'AnimeShader';
      reason = `检测到 ${probe.height}p 番剧片源，自动切换 ${shaderPreset} 二次元线条重建管线`;
    } else if (probe.height <= 1080) {
      resolved = 'RtxVsrHdr';
      reason = `检测到 ${probe.height}p SDR 片源，自动启用 RTX 5090 VSR 2x 超分 + NVIDIA TrueHDR`;
    } else {
      resolved = 'NativeHdrDv';
      reason = '4K 高码率片源，默认启用 gpu-next 原画直通管线';
    }
  } else if (requested === 'NativeHdrDv') {
    reason = '手动锁定原生 10-bit HDR/DV 直通管线 (vo=gpu-next + bt.2446a)';
  } else if (requested === 'RtxVsrHdr') {
    reason = '手动启用 RTX 5090 Tensor VSR 2x 超分 + NVIDIA TrueHDR 实时转换';
  } else if (requested === 'AnimeShader') {
    reason = `手动启用二次元 GLSL 着色器管线 (${shaderPreset})`;
  } else {
    reason = '手动启用 Balanced 低功耗硬解模式';
  }

  const mpvOptions: Array<[string, string]> = [
    ['vo', 'gpu-next'],
    ['gpu-api', 'd3d11'],
    ['hwdec', 'd3d11va'],
    ['background-color', '#000000'],
  ];

  let activeShaders: string[] = [];
  let rtxVsr = false;
  let rtxHdr = false;

  if (resolved === 'NativeHdrDv') {
    mpvOptions.push(
      ['target-colorspace-hint', 'yes'],
      ['tone-mapping', 'bt.2446a'],
      ['hdr-compute-peak', 'yes'],
      ['d3d11-output-csp', 'pq'],
    );
  } else if (resolved === 'RtxVsrHdr') {
    rtxVsr = true;
    rtxHdr = true;
    mpvOptions.push(
      ['vf', 'd3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr'],
      ['target-colorspace-hint', 'yes'],
    );
  } else if (resolved === 'AnimeShader') {
    activeShaders =
      shaderPreset === 'Anime4kModeA'
        ? ['Anime4K_Clamp_Highlights.glsl', 'Anime4K_Restore_CNN_VL.glsl', 'Anime4K_Upscale_CNN_x2_VL.glsl']
        : ['ArtCNN_C4F32.glsl', 'KrigBilateral.glsl'];
    mpvOptions.push(
      ['glsl-shaders', activeShaders.join(';')],
      ['scale', 'ewa_lanczossharp'],
    );
  } else {
    mpvOptions.push(['profile', 'fast'], ['tone-mapping', 'hable']);
  }

  let rifeTargetFps: number | null = null;
  if (interpolationMode === 'VapourSynthRife') {
    rifeTargetFps = rifeFps;
    mpvOptions.push(['vf-append', `vapoursynth=kuro_rife_${rifeFps}fps.vpy`]);
  } else if (interpolationMode === 'MpvSmooth') {
    mpvOptions.push(['video-sync', 'display-resample'], ['interpolation', 'yes'], ['tscale', 'oversample']);
  }

  const hdrFormat = probe.is_dolby_vision
    ? `Dolby Vision P${probe.dv_profile ?? 8}${probe.is_hdr10 ? ' + HDR10' : ''}`
    : probe.is_hdr10
      ? 'HDR10 (PQ / BT.2020)'
      : rtxHdr
        ? 'RTX TrueHDR (SDR → PQ)'
        : 'SDR (BT.709)';

  return {
    active_mode: requested,
    resolved_mode: resolved,
    decision_reason: reason,
    video_codec: probe.width >= 3840 ? 'HEVC Main 10 (hev1)' : 'HEVC / H.264 10-bit',
    audio_codec: probe.is_dolby_vision || probe.is_hdr10 ? 'Dolby TrueHD 7.1 Atmos' : 'FLAC 24-bit 2.0',
    width: probe.width,
    height: probe.height,
    video_fps: probe.fps,
    display_fps: 240.0,
    bit_depth: probe.bit_depth,
    hdr_format: hdrFormat,
    color_primaries: probe.is_hdr10 || probe.is_dolby_vision || rtxHdr ? 'BT.2020' : 'BT.709',
    transfer_fn: probe.is_hdr10 || probe.is_dolby_vision || rtxHdr ? 'SMPTE ST 2084 (PQ)' : 'BT.1886',
    hwdec: 'd3d11va (zero-copy)',
    gpu_api: 'D3D11 / libplacebo',
    vo: 'gpu-next',
    dropped_frames: 0,
    av_sync_ms: 0.14,
    bitrate_mbps: probe.width >= 3840 ? 74.8 : 16.4,
    vram_mb: resolved === 'RtxVsrHdr' ? 1420 : resolved === 'AnimeShader' ? 1180 : 680,
    wasapi_exclusive: true,
    audio_device: 'WASAPI Exclusive · ROG SupremeFX / HDMI eARC',
    active_shaders: activeShaders,
    rtx_vsr_active: rtxVsr,
    rtx_hdr_active: rtxHdr,
    rife_target_fps: rifeTargetFps,
    mpv_options: mpvOptions,
  };
}

export function buildPreviewBootstrap(): AppBootstrap {
  const hero = PREVIEW_CATALOG[0];
  const continueWatching = PREVIEW_CATALOG.filter((m) => m.resume_secs > 0);
  return {
    app_version: '0.1.0',
    mpv_available: true,
    mpv_version: 'libmpv 0.40.0-git (d3d11 / libplacebo)',
    gpu_adapter: 'NVIDIA GeForce RTX 5090 (32 GB)',
    display_profile: 'ASUS ROG PG32UCWM · 4K 240Hz OLED HDR',
    oled_shield: DEFAULT_OLED_SHIELD,
    tmdb: {
      api_key_configured: true,
      language: 'zh-CN',
      include_adult: false,
      auto_scrape_on_scan: true,
    },
    sources: PREVIEW_SOURCES,
    wall: {
      items: PREVIEW_CATALOG,
      continue_watching: continueWatching,
      hero,
      total_count: PREVIEW_CATALOG.length,
    },
    plugins: PREVIEW_PLUGINS,
    playback: {
      is_playing: false,
      is_paused: true,
      position_secs: hero.resume_secs,
      duration_secs: hero.duration_secs,
      volume: 86,
      is_muted: false,
      speed: 1.0,
      ab_loop: { a_secs: null, b_secs: null },
      audio_tracks: DEFAULT_AUDIO_TRACKS,
      subtitle_tracks: DEFAULT_SUB_TRACKS,
      active_quality: 'Auto',
      current_item_id: hero.id,
      current_path: hero.path,
      current_title: hero.title,
      mpv_attached: false,
      mpv_available: true,
    },
    stats: resolveQualityStats('Auto', hero.probe),
  };
}
