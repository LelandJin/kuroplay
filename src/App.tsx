import { useCallback, useEffect, useRef, useState } from 'react';
import {
  Activity,
  Database,
  Film,
  FolderOpen,
  Play,
  Puzzle,
  Sparkles,
  Tv,
  Upload,
} from 'lucide-react';
import { useKuroEngine } from './hooks/useKuroEngine';
import { PosterWall } from './components/PosterWall';
import { PlayerStage } from './components/PlayerStage';
import { QualityPanel, TechHudOverlay } from './components/QualityHud';
import { SourceManager } from './components/SourceManager';
import { PluginRack } from './components/PluginRack';
import { formatDuration, getQualityLabel } from './utils/format';

type NavTab = 'wall' | 'sources' | 'plugins' | 'quality';

export default function App() {
  const engine = useKuroEngine();
  const initialParams =
    typeof window !== 'undefined' ? new URLSearchParams(window.location.search) : null;
  const initialTabParam = initialParams?.get('tab');
  const [activeTab, setActiveTab] = useState<NavTab>(
    initialTabParam === 'sources' || initialTabParam === 'plugins' || initialTabParam === 'quality'
      ? initialTabParam
      : 'wall',
  );
  const [showPlayer, setShowPlayer] = useState(initialParams?.get('stage') === '1');
  const [showHud, setShowHud] = useState(initialParams?.get('hud') === '1');
  const [qualityDrawerOpen, setQualityDrawerOpen] = useState(false);
  const [nativeDragActive, setNativeDragActive] = useState(false);
  const handledInitialRef = useRef<string | null>(null);
  const headerFileInputRef = useRef<HTMLInputElement>(null);

  const handleOpenLocalPath = useCallback(
    async (path: string, title?: string) => {
      await engine.loadLocalPath(path, title);
      setShowPlayer(true);
    },
    [engine.loadLocalPath],
  );

  const handlePickNativeFile = useCallback(async () => {
    if (engine.isTauri) {
      const picked = await engine.pickLocalMediaFile();
      if (picked) {
        setShowPlayer(true);
      }
      return;
    }
    headerFileInputRef.current?.click();
  }, [engine.isTauri, engine.pickLocalMediaFile]);

  // CLI startup auto-play when launched with a local video path argument
  useEffect(() => {
    if (!engine.initialOpenPath) return;
    if (handledInitialRef.current === engine.initialOpenPath) return;
    handledInitialRef.current = engine.initialOpenPath;
    void handleOpenLocalPath(engine.initialOpenPath);
  }, [engine.initialOpenPath, handleOpenLocalPath]);

  // Native Tauri v2 OS drag-and-drop listener (provides real full filesystem paths)
  useEffect(() => {
    if (!engine.isTauri) return;
    let active = true;
    let unlisten: (() => void) | null = null;

    void import('@tauri-apps/api/webview')
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent((event) => {
          if (!active) return;
          if (event.payload.type === 'enter') {
            setNativeDragActive(true);
          } else if (event.payload.type === 'leave') {
            setNativeDragActive(false);
          } else if (event.payload.type === 'drop') {
            setNativeDragActive(false);
            const firstPath = event.payload.paths?.[0];
            if (firstPath) {
              void handleOpenLocalPath(firstPath);
            }
          }
        }),
      )
      .then((fn) => {
        if (!active) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      unlisten?.();
    };
  }, [engine.isTauri, handleOpenLocalPath]);

  // Global Shift+I shortcut for Technical HUD anywhere in KuroPlay
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (showPlayer) return; // PlayerStage handles its own shortcuts
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return;
      if (e.shiftKey && (e.key === 'I' || e.key === 'i')) {
        e.preventDefault();
        setShowHud((v) => !v);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [showPlayer]);

  const handlePlayItem = async (item: Parameters<typeof engine.loadMediaItem>[0], restart = false) => {
    await engine.loadMediaItem(item, restart);
    setShowPlayer(true);
  };

  const handleExitStage = async () => {
    await engine.sendMpvCommand({ action: 'stop' });
    setShowPlayer(false);
    setQualityDrawerOpen(false);
  };

  const qInfo = getQualityLabel(engine.playback.active_quality);

  if (showPlayer) {
    return (
      <div className={`relative h-screen w-screen overflow-hidden ${engine.isTauri ? 'bg-transparent' : 'bg-black'}`}>
        <PlayerStage
          isTauri={engine.isTauri}
          playback={engine.playback}
          stats={engine.stats}
          oledShield={engine.oledShield}
          showHud={showHud}
          onCommand={(cmd) => void engine.sendMpvCommand(cmd)}
          onToggleHud={() => setShowHud((v) => !v)}
          onOpenQuality={() => setQualityDrawerOpen(true)}
          onExitStage={() => void handleExitStage()}
          onUpdateOledShield={engine.updateOledShield}
          onGenerateAiSubForCurrent={() => {
            void engine.generateAiSub({
              media_path: engine.playback.current_path ?? 'current.mkv',
              item_id: engine.playback.current_item_id ?? undefined,
              target_lang: 'zh-CN',
              bilingual: true,
            });
          }}
        />

        {showHud && <TechHudOverlay align="left" stats={engine.stats} onClose={() => setShowHud(false)} />}

        {qualityDrawerOpen && (
          <div className="fixed inset-y-0 right-0 z-50 w-full max-w-[540px] border-l border-white/[0.12] bg-black/95 shadow-2xl backdrop-blur-xl">
              <QualityPanel
                compact
                activeMode={engine.playback.active_quality}
                stats={engine.stats}
                oledShield={engine.oledShield}
                gpuAdapter={engine.bootstrap.gpu_adapter}
                displayProfile={engine.bootstrap.display_profile}
                hardware={engine.bootstrap.hardware}
                onSelectMode={(mode) => void engine.setQualityMode(mode)}
                onUpdateOledShield={engine.updateOledShield}
                onToggleHud={() => setShowHud((v) => !v)}
                showHud={showHud}
                onClose={() => setQualityDrawerOpen(false)}
              />
          </div>
        )}

        {nativeDragActive && (
          <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/88 backdrop-blur-md">
            <div className="flex flex-col items-center gap-4 rounded-2xl border border-cyan-400/50 bg-black px-14 py-12 shadow-[0_0_80px_rgba(34,211,238,0.22)]">
              <Upload className="h-12 w-12 text-cyan-300" aria-hidden="true" />
              <p className="text-xl font-semibold tracking-tight text-white">松手立即切换播放该本地视频</p>
            </div>
          </div>
        )}

        {engine.toast && (
          <div
            role="status"
            aria-live="polite"
            className="fixed bottom-24 right-6 z-50 rounded-full border border-cyan-400/40 bg-black/92 px-4 py-2 font-mono text-xs text-cyan-200 shadow-2xl"
          >
            {engine.toast}
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-black text-white">
      <a
        href="#kuro-main-content"
        className="visually-hidden fixed left-3 top-3 z-50 rounded-lg bg-cyan-300 px-3 py-1.5 text-xs font-semibold text-black"
      >
        跳到主内容
      </a>

      {/* Pure #000000 OLED Navigation Rail */}
      <aside className="kuro-chrome flex w-[76px] shrink-0 flex-col items-center justify-between border-r border-white/[0.08] bg-black py-5 lg:w-[216px] lg:items-stretch lg:px-4">
        <div className="space-y-6">
          {/* Brand */}
          <div className="flex items-center justify-center gap-2.5 lg:justify-start lg:px-2">
            <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-cyan-400/45 bg-black shadow-[0_0_24px_rgba(34,211,238,0.22)]">
              <Tv className="h-4 w-4 text-cyan-300" aria-hidden="true" />
            </div>
            <div className="hidden min-w-0 lg:block">
              <p className="text-sm font-bold tracking-tight text-white">KuroPlay</p>
              <p className="font-mono text-[10px] tracking-[0.14em] text-cyan-300/80">
                PURE OLED · HDR
              </p>
            </div>
          </div>

          {/* Primary Nav */}
          <nav aria-label="主导航" className="flex flex-col gap-1.5">
            {(
              [
                { id: 'wall', label: '海报墙', icon: Film },
                { id: 'sources', label: '媒体源', icon: Database },
                { id: 'plugins', label: 'AI 插件架', icon: Puzzle },
                { id: 'quality', label: '画质管线', icon: Sparkles },
              ] as const
            ).map(({ id, label, icon: Icon }) => {
              const active = activeTab === id;
              return (
                <button
                  key={id}
                  type="button"
                  aria-current={active ? 'page' : undefined}
                  onClick={() => setActiveTab(id)}
                  className={`flex min-h-10 items-center justify-center gap-3 rounded-xl border px-3 py-2 text-xs font-medium transition lg:justify-start ${
                    active
                      ? 'border-white/15 bg-white/[0.06] text-white shadow-[inset_2px_0_0_#22d3ee]'
                      : 'border-transparent text-white/60 hover:border-white/[0.08] hover:text-white'
                  }`}
                >
                  <Icon
                    className={`h-4 w-4 shrink-0 ${active ? 'text-cyan-300' : 'text-white/55'}`}
                    aria-hidden="true"
                  />
                  <span className="hidden lg:inline">{label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        {/* Bottom Hardware Telemetry Summary */}
        <div className="hidden space-y-2.5 border-t border-white/[0.08] pt-4 lg:block">
          <div className="rounded-xl border border-white/[0.08] bg-black p-3 font-mono text-[10px]">
            <div className="flex items-center justify-between text-white/50">
              <span>ENGINE</span>
              <span className={engine.bootstrap.mpv_available ? 'text-emerald-300' : 'text-amber-300'}>
                {engine.isTauri ? 'TAURI NATIVE' : 'WEB PREVIEW'}
              </span>
            </div>
            <p className="mt-1 truncate text-white/85">libmpv gpu-next</p>
            <p className="mt-0.5 truncate text-white/45">
              {engine.bootstrap.hardware
                ? `${engine.bootstrap.hardware.gpu_name} · ${Math.round(engine.bootstrap.hardware.refresh_hz)}Hz`
                : engine.bootstrap.display_profile}
            </p>
          </div>
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="flex min-w-0 flex-1 flex-col bg-black">
        {/* Top OLED Status Hairline */}
        <header className="kuro-chrome flex h-12 shrink-0 items-center justify-between gap-4 border-b border-white/[0.08] bg-black px-6">
          <div className="flex min-w-0 items-center gap-3 font-mono text-[11px] text-white/55">
            <span className="inline-flex items-center gap-1.5 text-white/85">
              <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]" />
              #000000 OLED
            </span>
            <span className="hidden sm:inline">·</span>
            <span className="hidden truncate sm:inline">{engine.bootstrap.display_profile}</span>
          </div>

          <div className="flex items-center gap-2">
            <input
              ref={headerFileInputRef}
              type="file"
              accept="video/*,.mkv,.ts,.m2ts,.iso"
              className="visually-hidden"
              onChange={(e) => {
                const file = e.target.files?.[0];
                if (!file) return;
                const fileWithPath = file as File & { path?: string };
                void handleOpenLocalPath(fileWithPath.path || file.name, file.name);
                e.target.value = '';
              }}
            />
            <button
              type="button"
              onClick={() => void handlePickNativeFile()}
              className="inline-flex h-7 items-center gap-1.5 rounded-full border border-white/15 bg-black px-3 text-[11px] font-medium text-white/90 transition hover:border-cyan-400/55 hover:text-cyan-200"
            >
              <FolderOpen className="h-3.5 w-3.5 text-cyan-300" aria-hidden="true" />
              打开本地文件
            </button>

            {engine.playback.current_title && (
              <button
                type="button"
                onClick={() => setShowPlayer(true)}
                className="inline-flex h-7 items-center gap-1.5 rounded-full border border-cyan-400/40 bg-cyan-500/10 px-3 font-mono text-[11px] text-cyan-200 transition hover:bg-cyan-500/20"
              >
                <Play className="h-3 w-3 fill-cyan-300" aria-hidden="true" />
                <span className="max-w-[160px] truncate">{engine.playback.current_title}</span>
                <span className="text-white/55">{formatDuration(engine.playback.position_secs)}</span>
              </button>
            )}

            <button
              type="button"
              onClick={() => setActiveTab('quality')}
              className={`hidden h-7 items-center gap-1 rounded-full border px-2.5 font-mono text-[10px] font-semibold md:inline-flex ${qInfo.color}`}
            >
              {qInfo.title}
            </button>

            <button
              type="button"
              aria-pressed={showHud}
              onClick={() => setShowHud((v) => !v)}
              className={`inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 font-mono text-[11px] transition ${
                showHud
                  ? 'border-amber-400/55 bg-amber-500/15 text-amber-200'
                  : 'border-white/12 text-white/65 hover:border-white/30 hover:text-white'
              }`}
            >
              <Activity className="h-3 w-3" aria-hidden="true" />
              Shift+I
            </button>
          </div>
        </header>

        <main id="kuro-main-content" tabIndex={-1} className="flex min-h-0 flex-1 flex-col outline-none">
          {activeTab === 'wall' && (
              <PosterWall
                isTauri={engine.isTauri}
                wall={engine.wall}
                activeFilter={engine.activeFilter}
                searchQuery={engine.searchQuery}
                activeQuality={engine.playback.active_quality}
                pipelineBadgeLabel={engine.bootstrap.hardware?.supports_rtx_vsr ? 'RTX · HDR PIPELINE' : 'D3D11VA · ADAPTIVE PIPELINE'}
                onFilterChange={engine.setFilter}
              onSearchChange={engine.setSearchQuery}
              onPlayItem={(item, restart) => void handlePlayItem(item, restart)}
              onOpenLocalPath={(path, title) => void handleOpenLocalPath(path, title)}
              onPickNativeFile={handlePickNativeFile}
              onOpenQualitySheet={() => setActiveTab('quality')}
              onTriggerAiSub={(item) => {
                setActiveTab('plugins');
                void engine.generateAiSub({
                  media_path: item.path,
                  item_id: item.id,
                  target_lang: 'zh-CN',
                  bilingual: true,
                });
              }}
            />
          )}

          {activeTab === 'sources' && (
            <SourceManager
              sources={engine.sources}
              tmdb={engine.tmdb}
              onAddSource={engine.addSource}
              onScanSource={engine.scanSource}
              onUpdateTmdb={engine.updateTmdbSettings}
            />
          )}

          {activeTab === 'plugins' && (
            <PluginRack
              plugins={engine.plugins}
              currentMediaPath={engine.playback.current_path}
              hardware={engine.bootstrap.hardware}
              onUpdatePluginConfig={engine.updatePluginConfig}
              onGenerateAiSub={engine.generateAiSub}
            />
          )}

          {activeTab === 'quality' && (
            <QualityPanel
              activeMode={engine.playback.active_quality}
              stats={engine.stats}
              oledShield={engine.oledShield}
              gpuAdapter={engine.bootstrap.gpu_adapter}
              displayProfile={engine.bootstrap.display_profile}
              hardware={engine.bootstrap.hardware}
              onSelectMode={(mode) => void engine.setQualityMode(mode)}
              onUpdateOledShield={engine.updateOledShield}
              onToggleHud={() => setShowHud((v) => !v)}
              showHud={showHud}
            />
          )}
        </main>
      </div>

      {nativeDragActive && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/90 backdrop-blur-md">
          <div className="flex flex-col items-center gap-4 rounded-2xl border border-cyan-400/50 bg-black px-14 py-12 shadow-[0_0_80px_rgba(34,211,238,0.22)]">
            <Upload className="h-12 w-12 text-cyan-300" aria-hidden="true" />
            <p className="text-xl font-semibold tracking-tight text-white">松手立即以 libmpv 硬件直通播放</p>
            <p className="font-mono text-xs text-white/60">
              原生 Tauri 文件拖放 · 支持 MKV · MP4 · MOV · ISO · 自动匹配同目录外挂字幕
            </p>
          </div>
        </div>
      )}

      {showHud && <TechHudOverlay align="right" stats={engine.stats} onClose={() => setShowHud(false)} />}

      {engine.toast && (
        <div
          role="status"
          aria-live="polite"
          className="fixed bottom-5 right-6 z-50 rounded-full border border-cyan-400/40 bg-black/95 px-4 py-2 font-mono text-xs text-cyan-200 shadow-[0_8px_36px_rgba(0,0,0,0.95)]"
        >
          {engine.toast}
        </div>
      )}
    </div>
  );
}
