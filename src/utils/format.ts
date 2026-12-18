export function formatDuration(totalSecs: number): string {
  if (!Number.isFinite(totalSecs) || totalSecs < 0) return '00:00';
  const secs = Math.floor(totalSecs);
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export function formatResumePercent(resumeSecs: number, durationSecs: number): number {
  if (!durationSecs || durationSecs <= 0) return 0;
  return Math.min(100, Math.max(0, Math.round((resumeSecs / durationSecs) * 100)));
}

export function formatRemaining(resumeSecs: number, durationSecs: number): string {
  const rem = Math.max(0, durationSecs - resumeSecs);
  const mins = Math.ceil(rem / 60);
  if (mins >= 60) {
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return `剩余 ${h}h ${m}m`;
  }
  return `剩余 ${mins} 分钟`;
}

export function getBadgeTone(badge: string): string {
  switch (badge) {
    case 'DV':
      return 'border-violet-400/50 bg-violet-500/12 text-violet-300 shadow-[0_0_12px_rgba(167,139,250,0.22)]';
    case 'HDR10+':
    case 'HDR10':
    case 'HLG':
      return 'border-amber-400/50 bg-amber-500/12 text-amber-300 shadow-[0_0_12px_rgba(251,191,36,0.2)]';
    case 'RTX VSR':
      return 'border-emerald-400/50 bg-emerald-500/12 text-emerald-300 shadow-[0_0_12px_rgba(52,211,153,0.22)]';
    case '4K':
    case '2160p':
      return 'border-cyan-400/50 bg-cyan-500/12 text-cyan-300 shadow-[0_0_12px_rgba(34,211,238,0.2)]';
    case 'Atmos':
    case 'TrueHD':
    case 'DTS-HD':
      return 'border-sky-400/45 bg-sky-500/12 text-sky-300';
    case 'Remux':
    case 'BluRay':
      return 'border-white/20 bg-white/[0.06] text-white/85';
    case 'Anime':
      return 'border-fuchsia-400/45 bg-fuchsia-500/12 text-fuchsia-300';
    default:
      return 'border-white/15 bg-white/[0.04] text-white/75';
  }
}

export function getQualityLabel(mode: string): { title: string; subtitle: string; color: string } {
  switch (mode) {
    case 'NativeHdrDv':
      return {
        title: 'Native HDR/DV',
        subtitle: '10-bit 直通 · bt.2446a 峰值映射',
        color: 'text-violet-300 border-violet-400/45 bg-violet-500/12',
      };
    case 'RtxVsrHdr':
      return {
        title: 'RTX VSR + HDR',
        subtitle: '5090 Tensor 2x 超分 + TrueHDR',
        color: 'text-emerald-300 border-emerald-400/45 bg-emerald-500/12',
      };
    case 'AnimeShader':
      return {
        title: 'Anime4K / ArtCNN',
        subtitle: '线条重建 · GLSL 二次元超分管线',
        color: 'text-fuchsia-300 border-fuchsia-400/45 bg-fuchsia-500/12',
      };
    case 'Balanced':
      return {
        title: 'Balanced 省电',
        subtitle: 'D3D11VA 硬解 · 静音低功耗',
        color: 'text-sky-300 border-sky-400/45 bg-sky-500/12',
      };
    default:
      return {
        title: 'Auto 智能',
        subtitle: '按片源 HDR/DV/番剧 自动切换管线',
        color: 'text-cyan-300 border-cyan-400/45 bg-cyan-500/12',
      };
  }
}
