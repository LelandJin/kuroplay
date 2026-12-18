import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Activity,
  ArrowLeft,
  ChevronLeft,
  ChevronRight,
  Eye,
  EyeOff,
  Gauge,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  Repeat,
  SkipBack,
  SkipForward,
  Sliders,
  Sparkles,
  Subtitles,
  Volume2,
  VolumeX,
  AudioLines,
} from 'lucide-react';
import type {
  MpvCommandPayload,
  OledShieldConfig,
  PlaybackState,
  PlaybackStats,
  QualityMode,
} from '../types/kuro';
import { formatDuration, getQualityLabel } from '../utils/format';
import { MediaBadgePill } from './MediaBadgePill';

interface PlayerStageProps {
  isTauri: boolean;
  playback: PlaybackState;
  stats: PlaybackStats;
  oledShield: OledShieldConfig;
  showHud: boolean;
  onCommand: (cmd: MpvCommandPayload) => void;
  onToggleHud: () => void;
  onOpenQuality: () => void;
  onExitStage: () => void;
  onUpdateOledShield: (patch: Partial<OledShieldConfig>) => void;
  onGenerateAiSubForCurrent: () => void;
}

const SPEED_PRESETS = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];

export function PlayerStage({
  isTauri,
  playback,
  stats,
  oledShield,
  showHud,
  onCommand,
  onToggleHud,
  onOpenQuality,
  onExitStage,
  onUpdateOledShield,
  onGenerateAiSubForCurrent,
}: PlayerStageProps) {
  const [osdVisible, setOsdVisible] = useState(true);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [openMenu, setOpenMenu] = useState<'none' | 'speed' | 'audio' | 'sub'>('none');
  const [hoverSeek, setHoverSeek] = useState<{ pct: number; secs: number } | null>(null);
  const [osdToast, setOsdToast] = useState<string | null>(null);

  const stageRef = useRef<HTMLDivElement>(null);
  const hideTimerRef = useRef<number | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const flashOsd = useCallback((msg: string) => {
    setOsdToast(msg);
    if (toastTimerRef.current !== null) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => setOsdToast(null), 1500);
  }, []);

  const wakeOsd = useCallback(() => {
    setOsdVisible(true);
    if (hideTimerRef.current !== null) window.clearTimeout(hideTimerRef.current);
    if (!oledShield.pure_black_bg || openMenu !== 'none') return;
    const delay = Math.max(800, oledShield.cursor_autohide_ms);
    hideTimerRef.current = window.setTimeout(() => {
      if (!playback.is_paused) {
        setOsdVisible(false);
      }
    }, delay);
  }, [oledShield.pure_black_bg, oledShield.cursor_autohide_ms, openMenu, playback.is_paused]);

  // Transparent root when running inside Tauri over native libmpv HWND
  useEffect(() => {
    if (!isTauri) return;
    document.documentElement.classList.add('kuro-stage-transparent');
    return () => {
      document.documentElement.classList.remove('kuro-stage-transparent');
    };
  }, [isTauri]);

  useEffect(() => {
    wakeOsd();
    return () => {
      if (hideTimerRef.current !== null) window.clearTimeout(hideTimerRef.current);
    };
  }, [wakeOsd]);

  const toggleFullscreen = useCallback(async () => {
    try {
      if (!document.fullscreenElement) {
        await stageRef.current?.requestFullscreen();
        setIsFullscreen(true);
      } else {
        await document.exitFullscreen();
        setIsFullscreen(false);
      }
    } catch {
      setIsFullscreen((v) => !v);
    }
  }, []);

  // PotPlayer-grade keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT')) {
        return;
      }

      if (e.code === 'Space') {
        e.preventDefault();
        onCommand({ action: 'toggle_pause' });
        flashOsd(playback.is_paused ? '播放' : '暂停');
        wakeOsd();
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        const step = e.shiftKey ? -30 : -5;
        onCommand({ action: 'seek', seconds: step });
        flashOsd(`${step}s`);
        wakeOsd();
      } else if (e.key === 'ArrowRight') {
        e.preventDefault();
        const step = e.shiftKey ? 30 : 5;
        onCommand({ action: 'seek', seconds: step });
        flashOsd(`+${step}s`);
        wakeOsd();
      } else if (e.key === '[') {
        e.preventDefault();
        const next = Math.max(0.25, Number((playback.speed - 0.25).toFixed(2)));
        onCommand({ action: 'set_speed', speed: next });
        flashOsd(`倍速 ${next.toFixed(2)}x`);
        wakeOsd();
      } else if (e.key === ']') {
        e.preventDefault();
        const next = Math.min(4.0, Number((playback.speed + 0.25).toFixed(2)));
        onCommand({ action: 'set_speed', speed: next });
        flashOsd(`倍速 ${next.toFixed(2)}x`);
        wakeOsd();
      } else if (e.key === '.') {
        e.preventDefault();
        onCommand({ action: 'frame_step', direction: 'forward' });
        flashOsd('单帧前进 (+1f)');
        wakeOsd();
      } else if (e.key === ',') {
        e.preventDefault();
        onCommand({ action: 'frame_step', direction: 'backward' });
        flashOsd('单帧后退 (-1f)');
        wakeOsd();
      } else if (e.shiftKey && (e.key === 'I' || e.key === 'i')) {
        e.preventDefault();
        onToggleHud();
        wakeOsd();
      } else if (e.key === 'f' || e.key === 'F') {
        e.preventDefault();
        void toggleFullscreen();
        wakeOsd();
      } else if (e.key === 'm' || e.key === 'M') {
        e.preventDefault();
        onCommand({ action: 'toggle_mute' });
        flashOsd(playback.is_muted ? '取消静音' : '已静音');
        wakeOsd();
      } else if (e.key === 'Escape') {
        e.preventDefault();
        if (openMenu !== 'none') {
          setOpenMenu('none');
        } else {
          onExitStage();
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    onCommand,
    onToggleHud,
    onExitStage,
    toggleFullscreen,
    playback.is_paused,
    playback.is_muted,
    playback.speed,
    openMenu,
    flashOsd,
    wakeOsd,
  ]);

  const progressPct =
    playback.duration_secs > 0
      ? Math.min(100, Math.max(0, (playback.position_secs / playback.duration_secs) * 100))
      : 0;
  const aPct =
    playback.ab_loop.a_secs !== null && playback.duration_secs > 0
      ? (playback.ab_loop.a_secs / playback.duration_secs) * 100
      : null;
  const bPct =
    playback.ab_loop.b_secs !== null && playback.duration_secs > 0
      ? (playback.ab_loop.b_secs / playback.duration_secs) * 100
      : null;

  const qInfo = getQualityLabel(stats.resolved_mode as QualityMode);
  const selectedSub = playback.subtitle_tracks.find((s) => s.is_selected);

  const cycleAbLoop = () => {
    if (playback.ab_loop.a_secs === null) {
      onCommand({ action: 'set_ab_loop', point: 'a', seconds: playback.position_secs });
      flashOsd(`A 点已设 ${formatDuration(playback.position_secs)}`);
    } else if (playback.ab_loop.b_secs === null) {
      onCommand({ action: 'set_ab_loop', point: 'b', seconds: playback.position_secs });
      flashOsd(`A-B 循环已启用`);
    } else {
      onCommand({ action: 'set_ab_loop', point: 'clear' });
      flashOsd('A-B 循环已清除');
    }
  };

  return (
    <div
      ref={stageRef}
      onMouseMove={wakeOsd}
      onMouseDown={wakeOsd}
      className={`relative flex h-full w-full flex-col justify-between overflow-hidden ${
        isTauri ? 'bg-transparent' : 'bg-black'
      } ${!osdVisible && !playback.is_paused ? 'cursor-none' : ''}`}
    >
      {/* Video Viewport Layer: transparent in Tauri HWND mode, cinematic OLED simulation in Web preview */}
      <div
        onClick={() => {
          setOpenMenu('none');
          onCommand({ action: 'toggle_pause' });
          wakeOsd();
        }}
        onDoubleClick={() => void toggleFullscreen()}
        className="absolute inset-0 flex items-center justify-center"
      >
        {!isTauri && (
          <div className="pointer-events-none relative flex h-full w-full flex-col items-center justify-center bg-black">
            <div
              className="h-[520px] w-[920px] max-w-[92vw] rounded-full opacity-25 blur-[120px]"
              style={{
                background:
                  stats.resolved_mode === 'RtxVsrHdr'
                    ? 'radial-gradient(circle, #34d399 0%, #0891b2 45%, #000000 75%)'
                    : stats.resolved_mode === 'AnimeShader'
                      ? 'radial-gradient(circle, #e879f9 0%, #7c3aed 45%, #000000 75%)'
                      : 'radial-gradient(circle, #a78bfa 0%, #fbbf24 42%, #000000 75%)',
              }}
            />
            <div className="absolute flex flex-col items-center gap-3 text-center">
              <div className="flex items-center gap-2">
                <MediaBadgePill label={stats.width >= 3840 ? '4K' : '1080p'} size="sm" />
                <MediaBadgePill
                  label={
                    stats.rtx_vsr_active
                      ? 'RTX VSR'
                      : stats.hdr_format.includes('Dolby')
                        ? 'DV'
                        : 'HDR10'
                  }
                  size="sm"
                />
                <MediaBadgePill label="Atmos" size="sm" />
              </div>
              <p className="font-mono text-xs tracking-[0.22em] text-white/50">
                PURE #000000 OLED · LIBMPV GPU-NEXT STAGE PREVIEW
              </p>
              <p className="max-w-lg px-4 font-mono text-[11px] text-white/35">
                {stats.decision_reason}
              </p>
            </div>

            {/* Simulated OLED Bilingual ASS subtitle preview */}
            {selectedSub && (
              <div className="absolute bottom-32 flex flex-col items-center gap-1 px-8 text-center">
                <p className="text-xl font-semibold tracking-wide text-white drop-shadow-[0_2px_10px_rgba(0,0,0,0.95)]">
                  在纯粹的 #000000 深黑中，每一束高光都拥有无限对比度。
                </p>
                <p className="font-sans text-sm text-white/65 drop-shadow-[0_2px_8px_rgba(0,0,0,0.95)]">
                  In true #000000 OLED darkness, every highlight commands infinite contrast.
                </p>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Center transient OSD feedback pill */}
      {osdToast && (
        <div
          role="status"
          aria-live="polite"
          className="pointer-events-none absolute left-1/2 top-24 z-30 -translate-x-1/2 rounded-full border border-white/15 bg-black/90 px-4 py-1.5 font-mono text-xs font-medium text-cyan-200 shadow-[0_8px_32px_rgba(0,0,0,0.9)]"
        >
          {osdToast}
        </div>
      )}

      {/* Top Floating OSD Bar */}
      <header
        className={`kuro-chrome relative z-20 flex items-center justify-between gap-4 bg-gradient-to-b from-black/95 via-black/70 to-transparent px-6 pb-8 pt-4 transition-opacity duration-200 ${
          osdVisible ? 'opacity-100' : 'pointer-events-none opacity-0'
        }`}
      >
        <div className="flex min-w-0 items-center gap-3">
          <button
            type="button"
            onClick={onExitStage}
            className="inline-flex h-9 items-center gap-2 rounded-full border border-white/15 bg-black/80 px-3.5 text-xs font-medium text-white/90 hover:border-white/35 hover:text-white"
          >
            <ArrowLeft className="h-4 w-4" aria-hidden="true" />
            返回海报墙
          </button>

          <div className="min-w-0">
            <h1 className="truncate text-sm font-semibold text-white">
              {playback.current_title || '未载入片源'}
            </h1>
            <p className="truncate font-mono text-[11px] text-white/50">
              {stats.vo} · {stats.hwdec} · {stats.hdr_format}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onOpenQuality}
            className={`inline-flex h-8 items-center gap-1.5 rounded-full border px-3 font-mono text-[11px] font-semibold transition hover:brightness-110 ${qInfo.color}`}
          >
            <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
            {qInfo.title}
          </button>

          <button
            type="button"
            aria-pressed={oledShield.pure_black_bg}
            onClick={() => {
              const next = !oledShield.pure_black_bg;
              onUpdateOledShield({ pure_black_bg: next });
              flashOsd(next ? 'OLED 防烧屏自动隐藏已开启' : 'OLED 常驻显示 OSD');
            }}
            className={`inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-xs transition ${
              oledShield.pure_black_bg
                ? 'border-cyan-400/40 bg-cyan-500/10 text-cyan-200'
                : 'border-white/15 bg-black/80 text-white/70'
            }`}
          >
            {oledShield.pure_black_bg ? (
              <EyeOff className="h-3.5 w-3.5" aria-hidden="true" />
            ) : (
              <Eye className="h-3.5 w-3.5" aria-hidden="true" />
            )}
            OLED 防烧屏
          </button>

          <button
            type="button"
            aria-pressed={showHud}
            onClick={onToggleHud}
            className={`inline-flex h-8 items-center gap-1.5 rounded-full border px-3 font-mono text-xs transition ${
              showHud
                ? 'border-amber-400/50 bg-amber-500/15 text-amber-200'
                : 'border-white/15 bg-black/80 text-white/75 hover:border-white/30'
            }`}
          >
            <Activity className="h-3.5 w-3.5" aria-hidden="true" />
            Shift+I HUD
          </button>
        </div>
      </header>

      {/* Bottom Floating PotPlayer-grade OSD */}
      <footer
        className={`kuro-chrome relative z-20 bg-gradient-to-t from-black via-black/90 to-transparent px-6 pb-5 pt-10 transition-opacity duration-200 ${
          osdVisible ? 'opacity-100' : 'pointer-events-none opacity-0'
        }`}
      >
        {/* Interactive Seek Bar with Hover Timestamp Preview & A-B markers */}
        <div className="mb-3 space-y-1.5">
          <div
            className="relative flex h-6 items-center"
            onMouseMove={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              const pct = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
              setHoverSeek({ pct: pct * 100, secs: pct * playback.duration_secs });
            }}
            onMouseLeave={() => setHoverSeek(null)}
          >
            {hoverSeek && (
              <div
                className="pointer-events-none absolute -top-7 -translate-x-1/2 rounded border border-white/15 bg-black px-2 py-0.5 font-mono text-[11px] text-cyan-200 shadow-lg"
                style={{ left: `${hoverSeek.pct}%` }}
              >
                {formatDuration(hoverSeek.secs)}
              </div>
            )}

            {/* A-B loop indicator range */}
            {aPct !== null && (
              <div
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 h-2.5 w-0.5 -translate-y-1/2 bg-amber-400"
                style={{ left: `${aPct}%` }}
              />
            )}
            {aPct !== null && bPct !== null && bPct > aPct && (
              <div
                aria-hidden="true"
                className="pointer-events-none absolute top-1/2 h-1 -translate-y-1/2 bg-amber-400/75"
                style={{ left: `${aPct}%`, width: `${bPct - aPct}%` }}
              />
            )}

            <label htmlFor="kuro-seek-slider" className="visually-hidden">
              播放进度条
            </label>
            <input
              id="kuro-seek-slider"
              type="range"
              min={0}
              max={Math.max(1, playback.duration_secs)}
              step={0.5}
              value={playback.position_secs}
              onChange={(e) =>
                onCommand({ action: 'seek', seconds: Number(e.target.value), absolute: true })
              }
              style={
                {
                  '--range-pct': `${progressPct}%`,
                  '--range-fill': '#22d3ee',
                } as React.CSSProperties
              }
              className="kuro-range w-full"
            />
          </div>

          <div className="flex items-center justify-between font-mono text-[11px] text-white/60">
            <div className="flex items-center gap-3">
              <span className="text-white">{formatDuration(playback.position_secs)}</span>
              <span>/</span>
              <span>{formatDuration(playback.duration_secs)}</span>
              {playback.ab_loop.a_secs !== null && (
                <span className="rounded border border-amber-400/40 bg-amber-500/10 px-1.5 py-0.5 text-[10px] text-amber-300">
                  A: {formatDuration(playback.ab_loop.a_secs)}
                  {playback.ab_loop.b_secs !== null
                    ? ` → B: ${formatDuration(playback.ab_loop.b_secs)}`
                    : ' → 待设 B'}
                </span>
              )}
            </div>

            <div className="hidden items-center gap-3 text-[10px] text-white/45 md:flex">
              <span>Space 暂停</span>
              <span>←/→ ±5s</span>
              <span>[ / ] 倍速</span>
              <span>, / . 逐帧</span>
              <span>Shift+I 参数</span>
              <span>F 全屏</span>
            </div>
          </div>
        </div>

        {/* Main Controls Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          {/* Left: Transport + Frame Step + Volume + WASAPI */}
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              aria-label="快退 5 秒"
              onClick={() => onCommand({ action: 'seek', seconds: -5 })}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-black/80 text-white/80 hover:border-white/25 hover:text-white"
            >
              <SkipBack className="h-4 w-4" aria-hidden="true" />
            </button>

            <button
              type="button"
              aria-label="单帧后退"
              onClick={() => onCommand({ action: 'frame_step', direction: 'backward' })}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-black/80 text-white/80 hover:border-white/25 hover:text-white"
            >
              <ChevronLeft className="h-4 w-4" aria-hidden="true" />
            </button>

            <button
              type="button"
              aria-label={playback.is_paused ? '播放' : '暂停'}
              onClick={() => onCommand({ action: 'toggle_pause' })}
              className="flex h-10 w-10 items-center justify-center rounded-full bg-white text-black transition hover:bg-cyan-200"
            >
              {playback.is_paused ? (
                <Play className="h-4 w-4 translate-x-[1px] fill-black" aria-hidden="true" />
              ) : (
                <Pause className="h-4 w-4 fill-black" aria-hidden="true" />
              )}
            </button>

            <button
              type="button"
              aria-label="单帧前进"
              onClick={() => onCommand({ action: 'frame_step', direction: 'forward' })}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-black/80 text-white/80 hover:border-white/25 hover:text-white"
            >
              <ChevronRight className="h-4 w-4" aria-hidden="true" />
            </button>

            <button
              type="button"
              aria-label="快进 5 秒"
              onClick={() => onCommand({ action: 'seek', seconds: 5 })}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-black/80 text-white/80 hover:border-white/25 hover:text-white"
            >
              <SkipForward className="h-4 w-4" aria-hidden="true" />
            </button>

            {/* Volume + WASAPI indicator */}
            <div className="ml-2 flex items-center gap-2 rounded-full border border-white/10 bg-black/80 px-3 py-1.5">
              <button
                type="button"
                aria-label={playback.is_muted ? '取消静音' : '静音'}
                onClick={() => onCommand({ action: 'toggle_mute' })}
                className="text-white/80 hover:text-white"
              >
                {playback.is_muted || playback.volume === 0 ? (
                  <VolumeX className="h-4 w-4 text-rose-300" aria-hidden="true" />
                ) : (
                  <Volume2 className="h-4 w-4 text-cyan-300" aria-hidden="true" />
                )}
              </button>
              <label htmlFor="kuro-volume-slider" className="visually-hidden">
                音量调节
              </label>
              <input
                id="kuro-volume-slider"
                type="range"
                min={0}
                max={130}
                value={playback.is_muted ? 0 : playback.volume}
                onChange={(e) => onCommand({ action: 'set_volume', volume: Number(e.target.value) })}
                style={
                  {
                    '--range-pct': `${((playback.is_muted ? 0 : playback.volume) / 130) * 100}%`,
                    '--range-fill': '#38bdf8',
                  } as React.CSSProperties
                }
                className="kuro-range w-20"
              />
              <span className="w-8 font-mono text-[11px] text-white/75">
                {playback.is_muted ? '0%' : `${playback.volume}%`}
              </span>
              {stats.wasapi_exclusive && (
                <span className="hidden rounded border border-sky-400/40 bg-sky-500/12 px-1.5 py-0.5 font-mono text-[10px] font-semibold text-sky-300 sm:inline-flex">
                  WASAPI
                </span>
              )}
            </div>
          </div>

          {/* Right: Speed, A-B Loop, Audio/Sub Pickers, Quality, Fullscreen */}
          <div className="relative flex items-center gap-1.5">
            {/* Speed Menu */}
            <div className="relative">
              <button
                type="button"
                aria-expanded={openMenu === 'speed'}
                onClick={() => setOpenMenu((m) => (m === 'speed' ? 'none' : 'speed'))}
                className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-white/10 bg-black/85 px-3 font-mono text-xs text-white/85 hover:border-white/25"
              >
                <Gauge className="h-3.5 w-3.5 text-cyan-300" aria-hidden="true" />
                {playback.speed.toFixed(2).replace(/\.00$/, '.0')}x
              </button>
              {openMenu === 'speed' && (
                <div className="absolute bottom-11 right-0 z-30 grid w-44 grid-cols-3 gap-1 rounded-xl border border-white/15 bg-black p-2 shadow-2xl">
                  {SPEED_PRESETS.map((sp) => (
                    <button
                      key={sp}
                      type="button"
                      onClick={() => {
                        onCommand({ action: 'set_speed', speed: sp });
                        setOpenMenu('none');
                      }}
                      className={`rounded-md py-1.5 font-mono text-xs ${
                        Math.abs(playback.speed - sp) < 0.01
                          ? 'bg-cyan-300 font-semibold text-black'
                          : 'text-white/75 hover:bg-white/10 hover:text-white'
                      }`}
                    >
                      {sp}x
                    </button>
                  ))}
                </div>
              )}
            </div>

            {/* A-B Loop */}
            <button
              type="button"
              onClick={cycleAbLoop}
              className={`inline-flex h-9 items-center gap-1.5 rounded-lg border px-3 font-mono text-xs transition ${
                playback.ab_loop.a_secs !== null
                  ? 'border-amber-400/50 bg-amber-500/15 text-amber-200'
                  : 'border-white/10 bg-black/85 text-white/80 hover:border-white/25'
              }`}
            >
              <Repeat className="h-3.5 w-3.5" aria-hidden="true" />
              A-B
            </button>

            {/* Audio Track Picker */}
            <div className="relative">
              <button
                type="button"
                aria-expanded={openMenu === 'audio'}
                onClick={() => setOpenMenu((m) => (m === 'audio' ? 'none' : 'audio'))}
                className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-white/10 bg-black/85 px-3 text-xs text-white/85 hover:border-white/25"
              >
                <AudioLines className="h-3.5 w-3.5 text-sky-300" aria-hidden="true" />
                音轨
              </button>
              {openMenu === 'audio' && (
                <div className="absolute bottom-11 right-0 z-30 w-72 space-y-1 rounded-xl border border-white/15 bg-black p-2 shadow-2xl">
                  <p className="px-2 py-1 font-mono text-[10px] uppercase tracking-wider text-white/45">
                    选择音轨 · WASAPI 直通
                  </p>
                  {playback.audio_tracks.map((tr) => (
                    <button
                      key={tr.id}
                      type="button"
                      onClick={() => {
                        onCommand({ action: 'select_audio', track_id: tr.id });
                        setOpenMenu('none');
                      }}
                      className={`flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-xs ${
                        tr.is_selected
                          ? 'border border-sky-400/40 bg-sky-500/12 text-sky-200'
                          : 'text-white/75 hover:bg-white/[0.06]'
                      }`}
                    >
                      <span className="truncate">{tr.title}</span>
                      <span className="ml-2 font-mono text-[10px] uppercase text-white/45">
                        {tr.channels ?? tr.codec}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>

            {/* Subtitle Track Picker */}
            <div className="relative">
              <button
                type="button"
                aria-expanded={openMenu === 'sub'}
                onClick={() => setOpenMenu((m) => (m === 'sub' ? 'none' : 'sub'))}
                className="inline-flex h-9 items-center gap-1.5 rounded-lg border border-white/10 bg-black/85 px-3 text-xs text-white/85 hover:border-white/25"
              >
                <Subtitles className="h-3.5 w-3.5 text-violet-300" aria-hidden="true" />
                字幕
              </button>
              {openMenu === 'sub' && (
                <div className="absolute bottom-11 right-0 z-30 w-72 space-y-1 rounded-xl border border-white/15 bg-black p-2 shadow-2xl">
                  <div className="flex items-center justify-between px-2 py-1">
                    <span className="font-mono text-[10px] uppercase tracking-wider text-white/45">
                      字幕轨 / ASS 渲染
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        setOpenMenu('none');
                        onGenerateAiSubForCurrent();
                      }}
                      className="font-mono text-[10px] text-violet-300 hover:underline"
                    >
                      + AI 生成双语
                    </button>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      onCommand({ action: 'select_sub', track_id: null });
                      setOpenMenu('none');
                    }}
                    className={`flex w-full rounded-lg px-2.5 py-2 text-left text-xs ${
                      !selectedSub
                        ? 'border border-white/25 bg-white/10 text-white'
                        : 'text-white/65 hover:bg-white/[0.06]'
                    }`}
                  >
                    关闭字幕
                  </button>
                  {playback.subtitle_tracks.map((tr) => (
                    <button
                      key={tr.id}
                      type="button"
                      onClick={() => {
                        onCommand({ action: 'select_sub', track_id: tr.id });
                        setOpenMenu('none');
                      }}
                      className={`flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left text-xs ${
                        tr.is_selected
                          ? 'border border-violet-400/45 bg-violet-500/12 text-violet-200'
                          : 'text-white/75 hover:bg-white/[0.06]'
                      }`}
                    >
                      <span className="truncate">{tr.title}</span>
                      <span className="ml-2 font-mono text-[10px] uppercase text-white/45">
                        {tr.codec}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>

            <button
              type="button"
              aria-label="画质管线设置"
              onClick={onOpenQuality}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-black/85 text-white/80 hover:border-cyan-400/45 hover:text-cyan-200"
            >
              <Sliders className="h-4 w-4" aria-hidden="true" />
            </button>

            <button
              type="button"
              aria-label={isFullscreen ? '退出全屏' : '全屏'}
              onClick={() => void toggleFullscreen()}
              className="flex h-9 w-9 items-center justify-center rounded-lg border border-white/10 bg-black/85 text-white/80 hover:border-white/25 hover:text-white"
            >
              {isFullscreen ? (
                <Minimize2 className="h-4 w-4" aria-hidden="true" />
              ) : (
                <Maximize2 className="h-4 w-4" aria-hidden="true" />
              )}
            </button>
          </div>
        </div>
      </footer>
    </div>
  );
}
