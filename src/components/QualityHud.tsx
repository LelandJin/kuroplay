import { Activity, Check, Cpu, Monitor, Shield, Sparkles, X, Zap } from 'lucide-react';
import type { HardwareProfile, OledShieldConfig, PlaybackStats, QualityMode } from '../types/kuro';

interface QualityPanelProps {
  activeMode: QualityMode;
  stats: PlaybackStats;
  oledShield: OledShieldConfig;
  gpuAdapter: string;
  displayProfile: string;
  hardware?: HardwareProfile;
  onSelectMode: (mode: QualityMode) => void;
  onUpdateOledShield: (patch: Partial<OledShieldConfig>) => void;
  onToggleHud: () => void;
  showHud: boolean;
  onClose?: () => void;
  compact?: boolean;
}

const QUALITY_MODES: Array<{
  mode: QualityMode;
  title: string;
  badge: string;
  accent: string;
  desc: string;
  pipeline: string;
}> = [
  {
    mode: 'Auto',
    title: 'Auto 智能调度',
    badge: 'RECOMMENDED',
    accent: 'border-cyan-400/55 bg-cyan-500/10 text-cyan-200',
    desc: '按当前显卡与屏幕动态切换：HDR/DV 直通或色调映射、NVIDIA 独显开 RTX VSR+TrueHDR、核显/常规环境走 D3D11VA 低功耗直出。',
    pipeline: 'AutoQualityEngine → Hardware-adaptive mpv profile',
  },
  {
    mode: 'NativeHdrDv',
    title: 'Native HDR / Dolby Vision',
    badge: 'HDR / BT.2446a',
    accent: 'border-violet-400/55 bg-violet-500/10 text-violet-200',
    desc: 'HDR 屏走 D3D11 10-bit 原画直通；SDR 屏自动使用 libplacebo bt.2446a 动态峰值色调映射防止发灰。',
    pipeline: 'vo=gpu-next · tone-mapping=bt.2446a · hdr-compute-peak=yes',
  },
  {
    mode: 'RtxVsrHdr',
    title: 'RTX VSR + TrueHDR',
    badge: 'NVIDIA ONLY',
    accent: 'border-emerald-400/55 bg-emerald-500/10 text-emerald-200',
    desc: '调用 NVIDIA RTX Tensor 核心实时 2x AI 超分并注入 TrueHDR（仅支持 NVIDIA 独显；核显/AMD 下自动回退）。',
    pipeline: 'vf=d3d11vpp=scale=2:scaling-mode=nvidia,d3d11vpp=nvidia-true-hdr',
  },
  {
    mode: 'AnimeShader',
    title: 'Anime4K / ArtCNN',
    badge: 'GLSL',
    accent: 'border-fuchsia-400/55 bg-fuchsia-500/10 text-fuchsia-200',
    desc: '针对动画线条与平涂色块优化：核显默认 ewa_lanczos + deband 轻量化渲染，配置本地着色器后自动挂载 GLSL 链。',
    pipeline: 'deband=yes · scale=ewa_lanczos(sharp) · optional glsl-shaders',
  },
  {
    mode: 'Balanced',
    title: 'Balanced 静音省电',
    badge: 'LOW POWER',
    accent: 'border-sky-400/55 bg-sky-500/10 text-sky-200',
    desc: '纯 D3D11VA 硬解直出，关闭重型着色器与滤镜，风扇零噪运行。',
    pipeline: 'hwdec=d3d11va · profile=fast',
  },
];

export function QualityPanel({
  activeMode,
  stats,
  oledShield,
  gpuAdapter,
  displayProfile,
  hardware,
  onSelectMode,
  onUpdateOledShield,
  onToggleHud,
  showHud,
  onClose,
  compact = false,
}: QualityPanelProps) {
  return (
    <div className={`flex h-full flex-col bg-black ${compact ? 'p-5' : 'mx-auto max-w-[1360px] px-8 py-8'}`}>
      <div className="flex flex-wrap items-start justify-between gap-4 border-b border-white/[0.08] pb-5">
        <div className="space-y-1">
          <div className="flex items-center gap-2 font-mono text-[11px] uppercase tracking-[0.16em] text-cyan-300">
            <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
            AUTO QUALITY ENGINE · GPU-NEXT
          </div>
          <h1 className="text-2xl font-bold tracking-tight text-white">
            自适应画质管线控制台
          </h1>
          <p className="font-mono text-xs text-white/50">
            {gpuAdapter} · {displayProfile}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            aria-pressed={showHud}
            onClick={onToggleHud}
            className={`inline-flex h-9 items-center gap-2 rounded-lg border px-3.5 font-mono text-xs transition ${
              showHud
                ? 'border-amber-400/55 bg-amber-500/12 text-amber-200'
                : 'border-white/15 bg-black text-white/80 hover:border-white/30'
            }`}
          >
            <Activity className="h-3.5 w-3.5" aria-hidden="true" />
            {showHud ? '隐藏 Shift+I HUD' : '显示 Shift+I HUD'}
          </button>
          {onClose && (
            <button
              type="button"
              aria-label="关闭画质面板"
              onClick={onClose}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/12 text-white/75 hover:border-white/30 hover:text-white"
            >
              <X className="h-4 w-4" aria-hidden="true" />
            </button>
          )}
        </div>
      </div>

      <div className="mt-6 grid flex-1 grid-cols-1 gap-6 overflow-y-auto kuro-scroll lg:grid-cols-12">
        {/* Left: One-click Pipeline Selector */}
        <section className="space-y-3 lg:col-span-7">
          <h2 className="font-mono text-xs uppercase tracking-[0.14em] text-white/55">
            一键渲染管线切换
          </h2>
          <div className="space-y-2.5">
            {QUALITY_MODES.map((item) => {
              const selected = activeMode === item.mode;
              const isResolved = stats.resolved_mode === item.mode;
              return (
                <button
                  key={item.mode}
                  type="button"
                  aria-pressed={selected}
                  onClick={() => onSelectMode(item.mode)}
                  className={`flex w-full flex-col gap-2 rounded-xl border p-4 text-left transition ${
                    selected
                      ? `${item.accent} shadow-[0_0_24px_rgba(34,211,238,0.12)]`
                      : 'border-white/[0.08] bg-black hover:border-white/25'
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2.5">
                      <span className="text-sm font-semibold text-white">{item.title}</span>
                      <span className="rounded border border-white/15 bg-black/70 px-1.5 py-0.5 font-mono text-[10px] tracking-wider text-white/70">
                        {item.mode === 'RtxVsrHdr' && hardware && !hardware.supports_rtx_vsr
                          ? 'NOT SUPPORTED'
                          : item.badge}
                      </span>
                      {activeMode === 'Auto' && isResolved && (
                        <span className="rounded border border-emerald-400/45 bg-emerald-500/15 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                          当前自动命中
                        </span>
                      )}
                    </div>
                    {selected && <Check className="h-4 w-4 text-cyan-300" aria-hidden="true" />}
                  </div>
                  <p className="text-xs leading-relaxed text-white/70">{item.desc}</p>
                  <p className="font-mono text-[11px] text-white/45">{item.pipeline}</p>
                </button>
              );
            })}
          </div>
        </section>

        {/* Right: OLED Burn-in Shield + Active mpv Options */}
        <aside className="space-y-5 lg:col-span-5">
          {/* OLED Burn-In Shield */}
          <div className="space-y-4 rounded-xl border border-white/[0.08] bg-black p-5">
            <div className="flex items-center gap-2">
              <Shield className="h-4 w-4 text-cyan-300" aria-hidden="true" />
              <h2 className="text-sm font-semibold text-white">纯黑背景与屏幕保护</h2>
            </div>

            <label className="flex cursor-pointer items-center justify-between gap-3 rounded-lg border border-white/[0.07] p-3">
              <div>
                <p className="text-xs font-medium text-white">纯黑像素级背景 (#000000)</p>
                <p className="text-[11px] text-white/50">暂停与黑边区域完全熄灭像素，零发灰零残影</p>
              </div>
              <input
                type="checkbox"
                checked={oledShield.pure_black_bg}
                onChange={(e) => onUpdateOledShield({ pure_black_bg: e.target.checked })}
                className="h-4 w-4"
              />
            </label>

            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs">
                <label htmlFor="oled-cursor-hide" className="text-white/75">
                  OSD 与鼠标自动隐藏延迟
                </label>
                <span className="font-mono text-cyan-300">{oledShield.cursor_autohide_ms} ms</span>
              </div>
              <input
                id="oled-cursor-hide"
                type="range"
                min={500}
                max={4000}
                step={250}
                value={oledShield.cursor_autohide_ms}
                onChange={(e) => onUpdateOledShield({ cursor_autohide_ms: Number(e.target.value) })}
                style={
                  {
                    '--range-pct': `${((oledShield.cursor_autohide_ms - 500) / 3500) * 100}%`,
                    '--range-fill': '#22d3ee',
                  } as React.CSSProperties
                }
                className="kuro-range w-full"
              />
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between text-xs">
                <label htmlFor="oled-pause-dim" className="text-white/75">
                  暂停防残影暗屏倒计时
                </label>
                <span className="font-mono text-violet-300">{oledShield.pause_dim_secs} s</span>
              </div>
              <input
                id="oled-pause-dim"
                type="range"
                min={30}
                max={600}
                step={30}
                value={oledShield.pause_dim_secs}
                onChange={(e) => onUpdateOledShield({ pause_dim_secs: Number(e.target.value) })}
                style={
                  {
                    '--range-pct': `${((oledShield.pause_dim_secs - 30) / 570) * 100}%`,
                    '--range-fill': '#a78bfa',
                  } as React.CSSProperties
                }
                className="kuro-range w-full"
              />
            </div>
          </div>

          {/* Live Applied mpv Parameters */}
          <div className="space-y-3 rounded-xl border border-white/[0.08] bg-black p-5">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Cpu className="h-4 w-4 text-emerald-300" aria-hidden="true" />
                <h2 className="text-sm font-semibold text-white">当前生效 libmpv 管线参数</h2>
              </div>
              <span className="font-mono text-[10px] text-emerald-300">{stats.resolved_mode}</span>
            </div>
            <p className="text-xs text-white/60">{stats.decision_reason}</p>
            <dl className="divide-y divide-white/[0.06] rounded-lg border border-white/[0.07] font-mono text-[11px]">
              {stats.mpv_options.map(([k, v]) => (
                <div key={`${k}-${v}`} className="flex items-start justify-between gap-4 px-3 py-2">
                  <dt className="shrink-0 text-white/50">{k}</dt>
                  <dd className="break-all text-right text-cyan-200">{v}</dd>
                </div>
              ))}
            </dl>
          </div>
        </aside>
      </div>
    </div>
  );
}

interface TechHudOverlayProps {
  stats: PlaybackStats;
  onClose: () => void;
  align?: 'left' | 'right';
}

export function TechHudOverlay({ stats, onClose, align = 'left' }: TechHudOverlayProps) {
  return (
    <aside
      aria-label="实时硬件与渲染技术遥测"
      className={`fixed top-16 z-40 w-[380px] max-w-[calc(100vw-2.5rem)] rounded-xl border border-white/[0.14] bg-black/92 p-4 font-mono text-[11px] text-white shadow-[0_16px_64px_rgba(0,0,0,0.95)] backdrop-blur-md ${
        align === 'right' ? 'right-6' : 'left-5'
      }`}
    >
      <div className="mb-3 flex items-center justify-between border-b border-white/[0.08] pb-2">
        <div className="flex items-center gap-2">
          <Zap className="h-3.5 w-3.5 text-amber-300" aria-hidden="true" />
          <span className="font-semibold tracking-wider text-white">KUROPLAY TELEMETRY · SHIFT+I</span>
        </div>
        <button
          type="button"
          aria-label="关闭技术 HUD"
          onClick={onClose}
          className="rounded p-1 text-white/60 hover:bg-white/10 hover:text-white"
        >
          <X className="h-3.5 w-3.5" aria-hidden="true" />
        </button>
      </div>

      <div className="space-y-2.5">
        <div className="grid grid-cols-2 gap-2">
          <div className="rounded-lg border border-white/[0.07] bg-black p-2">
            <p className="text-[10px] text-white/45">ACTIVE PIPELINE</p>
            <p className="mt-0.5 font-semibold text-cyan-300">{stats.resolved_mode}</p>
          </div>
          <div className="rounded-lg border border-white/[0.07] bg-black p-2">
            <p className="text-[10px] text-white/45">HDR / COLORSPACE</p>
            <p className="mt-0.5 truncate font-semibold text-violet-300">{stats.hdr_format}</p>
          </div>
        </div>

        <dl className="space-y-1.5 text-[11px]">
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Video</dt>
            <dd className="text-right text-white">
              {stats.width}×{stats.height} · {stats.bit_depth}-bit · {stats.video_codec}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Cadence</dt>
            <dd className="text-right text-emerald-300">
              {stats.video_fps.toFixed(3)} fps → {stats.rife_target_fps ?? stats.display_fps} Hz
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Renderer</dt>
            <dd className="text-right text-white/90">
              {stats.vo} ({stats.gpu_api}) · {stats.hwdec}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Color / EOTF</dt>
            <dd className="text-right text-amber-200">
              {stats.color_primaries} / {stats.transfer_fn}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">RTX Pipeline</dt>
            <dd className="text-right">
              <span className={stats.rtx_vsr_active ? 'text-emerald-300' : 'text-white/40'}>
                VSR:{stats.rtx_vsr_active ? 'ON' : 'OFF'}
              </span>
              {' · '}
              <span className={stats.rtx_hdr_active ? 'text-amber-300' : 'text-white/40'}>
                TrueHDR:{stats.rtx_hdr_active ? 'ON' : 'OFF'}
              </span>
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Dropped / Sync</dt>
            <dd className="text-right text-white">
              {stats.dropped_frames} frames · A/V {stats.av_sync_ms >= 0 ? '+' : ''}
              {stats.av_sync_ms.toFixed(2)} ms
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Bitrate{stats.vram_mb > 0 ? ' / VRAM' : ''}</dt>
            <dd className="text-right text-cyan-200">
              {stats.bitrate_mbps.toFixed(1)} Mbps{stats.vram_mb > 0 ? ` · ${stats.vram_mb} MB` : ''}
            </dd>
          </div>
          <div className="flex justify-between gap-2">
            <dt className="text-white/50">Audio Out</dt>
            <dd className="truncate text-right text-sky-300">
              {stats.wasapi_exclusive ? 'WASAPI Excl · ' : ''}
              {stats.audio_codec}
            </dd>
          </div>
          {stats.active_shaders.length > 0 && (
            <div className="flex justify-between gap-2 border-t border-white/[0.06] pt-1.5">
              <dt className="shrink-0 text-white/50">GLSL</dt>
              <dd className="truncate text-right text-fuchsia-300">
                {stats.active_shaders.join(', ')}
              </dd>
            </div>
          )}
        </dl>

        <div className="flex items-center gap-1.5 border-t border-white/[0.07] pt-2 text-[10px] text-white/50">
          <Monitor className="h-3 w-3 shrink-0 text-cyan-300" aria-hidden="true" />
          <span className="truncate">{stats.decision_reason}</span>
        </div>
      </div>
    </aside>
  );
}
