import { useCallback, useEffect, useRef, useState } from 'react';
import type {
  AddSourceRequest,
  AppBootstrap,
  GenerateAiSubRequest,
  GenerateAiSubResult,
  KuroIpcCommands,
  MediaItem,
  MediaProbe,
  MediaSource,
  MpvCommandPayload,
  MpvLoadFileRequest,
  OledShieldConfig,
  PlaybackState,
  PlaybackStats,
  PluginSlotInfo,
  QualityMode,
  QueryWallRequest,
  QueryWallResponse,
  ScanSourceResult,
  TmdbSettings,
  WallFilter,
  WindowAttachMpvResult,
} from '../types/kuro';
import {
  buildPreviewBootstrap,
  DEFAULT_AUDIO_TRACKS,
  DEFAULT_SUB_TRACKS,
  PREVIEW_CATALOG,
  resolveQualityStats,
} from '../data/previewCatalog';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function tauriInvoke<K extends keyof KuroIpcCommands>(
  command: K,
  args?: KuroIpcCommands[K]['args'],
): Promise<KuroIpcCommands[K]['result']> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<KuroIpcCommands[K]['result']>(command, args as Record<string, unknown> | undefined);
}

function inferProbeFromPath(path: string): MediaProbe {
  const lower = path.toLowerCase();
  const is4k = lower.includes('2160p') || lower.includes('4k') || lower.includes('uhd');
  const isDv = lower.includes('dv') || lower.includes('dovi') || lower.includes('dolby');
  const isHdr = isDv || lower.includes('hdr10') || lower.includes('hdr');
  const isAnime =
    lower.includes('anime') ||
    lower.includes('bdrip') ||
    lower.includes('ep') ||
    lower.includes('第') ||
    lower.includes('番');

  return {
    width: is4k ? 3840 : 1920,
    height: is4k ? 2160 : 1080,
    fps: 23.976,
    bit_depth: isHdr || isAnime ? 10 : 8,
    is_hdr10: isHdr,
    is_dolby_vision: isDv,
    dv_profile: isDv ? 8 : null,
    is_anime: isAnime,
  };
}

function filterCatalog(
  catalog: MediaItem[],
  filter: WallFilter,
  search: string,
  sourceId?: string,
): QueryWallResponse {
  const q = search.trim().toLowerCase();
  const filtered = catalog.filter((item) => {
    if (sourceId && item.source_id !== sourceId) return false;
    if (filter === '4k_hdr') {
      const has4k = item.badges.includes('4K') || item.badges.includes('2160p');
      const hasHdr =
        item.badges.includes('HDR10') || item.badges.includes('HDR10+') || item.badges.includes('DV');
      if (!has4k && !hasHdr) return false;
    } else if (filter === 'dv') {
      if (!item.badges.includes('DV') && !item.probe.is_dolby_vision) return false;
    } else if (filter === 'anime') {
      if (!item.is_anime && !item.badges.includes('Anime')) return false;
    } else if (filter === 'local') {
      if (item.source_kind !== 'Local' && item.source_kind !== 'Smb') return false;
    } else if (filter === 'remote') {
      if (item.source_kind === 'Local' || item.source_kind === 'Smb') return false;
    }

    if (q) {
      const hay = `${item.title} ${item.original_title ?? ''} ${item.path} ${item.badges.join(' ')}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  const continueWatching = catalog.filter((item) => item.resume_secs > 0 && item.resume_secs < item.duration_secs * 0.96);
  return {
    items: filtered,
    continue_watching: continueWatching,
    hero: filtered[0] ?? catalog[0] ?? null,
    total_count: filtered.length,
  };
}

export interface KuroEngineState {
  isTauri: boolean;
  ready: boolean;
  initialOpenPath: string | null;
  bootstrap: AppBootstrap;
  wall: QueryWallResponse;
  sources: MediaSource[];
  plugins: PluginSlotInfo[];
  playback: PlaybackState;
  stats: PlaybackStats;
  oledShield: OledShieldConfig;
  tmdb: TmdbSettings;
  activeFilter: WallFilter;
  searchQuery: string;
  toast: string | null;
  setFilter: (filter: WallFilter) => void;
  setSearchQuery: (query: string) => void;
  queryWall: (req?: QueryWallRequest) => Promise<void>;
  loadMediaItem: (item: MediaItem, restart?: boolean) => Promise<void>;
  loadLocalPath: (path: string, title?: string) => Promise<void>;
  pickLocalMediaFile: () => Promise<string | null>;
  sendMpvCommand: (command: MpvCommandPayload) => Promise<void>;
  setQualityMode: (mode: QualityMode) => Promise<void>;
  updateOledShield: (patch: Partial<OledShieldConfig>) => void;
  updateTmdbSettings: (patch: Partial<TmdbSettings>) => void;
  addSource: (req: AddSourceRequest) => Promise<MediaSource>;
  scanSource: (sourceId: string) => Promise<ScanSourceResult>;
  updatePluginConfig: (pluginId: string, config: Record<string, unknown>) => Promise<PluginSlotInfo>;
  generateAiSub: (req: GenerateAiSubRequest) => Promise<GenerateAiSubResult>;
  attachMpvWindow: () => Promise<WindowAttachMpvResult>;
  notify: (msg: string) => void;
}

export function useKuroEngine(): KuroEngineState {
  const tauri = isTauriRuntime();
  const initialRef = useRef<AppBootstrap | null>(null);
  if (!initialRef.current) {
    initialRef.current = buildPreviewBootstrap();
  }

  const [ready, setReady] = useState(!tauri);
  const [initialOpenPath, setInitialOpenPath] = useState<string | null>(null);
  const [bootstrap, setBootstrap] = useState<AppBootstrap>(initialRef.current);
  const [catalog, setCatalog] = useState<MediaItem[]>(PREVIEW_CATALOG);
  const [wall, setWall] = useState<QueryWallResponse>(initialRef.current.wall);
  const [sources, setSources] = useState<MediaSource[]>(initialRef.current.sources);
  const [plugins, setPlugins] = useState<PluginSlotInfo[]>(initialRef.current.plugins);
  const [playback, setPlayback] = useState<PlaybackState>(initialRef.current.playback);
  const [stats, setStats] = useState<PlaybackStats>(initialRef.current.stats);
  const [oledShield, setOledShield] = useState<OledShieldConfig>(initialRef.current.oled_shield);
  const [tmdb, setTmdb] = useState<TmdbSettings>(initialRef.current.tmdb);
  const [activeFilter, setActiveFilter] = useState<WallFilter>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [toast, setToast] = useState<string | null>(null);

  const toastTimerRef = useRef<number | null>(null);
  const currentProbeRef = useRef<MediaProbe>(PREVIEW_CATALOG[0].probe);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
    }, 3200);
  }, []);

  // Bootstrap from Tauri backend if running natively
  useEffect(() => {
    if (!tauri) return;
    let cancelled = false;
    (async () => {
      try {
        const data = await tauriInvoke('get_app_bootstrap', {});
        if (cancelled) return;
        setBootstrap(data);
        setWall(data.wall);
        setSources(data.sources);
        setPlugins(data.plugins);
        setPlayback(data.playback);
        setStats(data.stats);
        setOledShield(data.oled_shield);
        setTmdb(data.tmdb);
        if (data.initial_open_path) {
          setInitialOpenPath(data.initial_open_path);
        }
        if (data.wall.items.length > 0) {
          setCatalog(data.wall.items);
          currentProbeRef.current = data.wall.items[0].probe;
        }
      } catch (err) {
        notify(`Tauri 初始化回退预览模式: ${String(err)}`);
      } finally {
        if (!cancelled) setReady(true);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [tauri, notify]);

  // Live Tauri polling (both mpv_get_state & mpv_get_stats) or simulated browser preview playback
  const activeMediaPath = playback.current_path;
  useEffect(() => {
    if (tauri) {
      if (!activeMediaPath) return;

      let alive = true;
      const poll = () => {
        void Promise.allSettled([
          tauriInvoke('mpv_get_state', {}),
          tauriInvoke('mpv_get_stats', {}),
        ]).then(([stateRes, statsRes]) => {
          if (!alive) return;
          if (stateRes.status === 'fulfilled') {
            const nextState = stateRes.value;
            setPlayback((prev) => ({
              ...prev,
              ...nextState,
              current_path: nextState.current_path ?? prev.current_path,
              current_title: nextState.current_title ?? prev.current_title,
              current_item_id: nextState.current_item_id ?? prev.current_item_id,
            }));
          }
          if (statsRes.status === 'fulfilled') {
            setStats(statsRes.value);
          }
        });
      };

      poll();
      const timer = window.setInterval(poll, 500);
      return () => {
        alive = false;
        window.clearInterval(timer);
      };
    }

    if (!playback.is_playing) return;

    const timer = window.setInterval(() => {
      setPlayback((prev) => {
        if (!prev.is_playing || prev.is_paused) return prev;
        let nextPos = prev.position_secs + 0.5 * prev.speed;
        const { a_secs, b_secs } = prev.ab_loop;
        if (a_secs !== null && b_secs !== null && b_secs > a_secs && nextPos >= b_secs) {
          nextPos = a_secs;
        }
        if (nextPos >= prev.duration_secs) {
          return { ...prev, position_secs: prev.duration_secs, is_paused: true };
        }
        return { ...prev, position_secs: nextPos };
      });

      setStats((prev) => ({
        ...prev,
        av_sync_ms: Number(((Math.sin(Date.now() / 1100) * 0.22) + 0.08).toFixed(2)),
        bitrate_mbps: Number(
          Math.max(4.2, prev.bitrate_mbps + Math.sin(Date.now() / 1700) * 0.9).toFixed(1),
        ),
      }));
    }, 500);

    return () => window.clearInterval(timer);
  }, [tauri, activeMediaPath, playback.is_playing]);

  const queryWall = useCallback(
    async (req?: QueryWallRequest) => {
      const nextFilter = req?.filter ?? activeFilter;
      const nextSearch = req?.search ?? searchQuery;
      if (tauri) {
        try {
          const res = await tauriInvoke('library_query_wall', {
            request: {
              filter: nextFilter,
              search: nextSearch,
              source_id: req?.source_id,
              continue_watching_only: req?.continue_watching_only,
            },
          });
          setWall(res);
          return;
        } catch {
          // Fallback to client filter
        }
      }
      setWall(filterCatalog(catalog, nextFilter, nextSearch, req?.source_id));
    },
    [tauri, activeFilter, searchQuery, catalog],
  );

  const setFilter = useCallback(
    (filter: WallFilter) => {
      setActiveFilter(filter);
      void queryWall({ filter, search: searchQuery });
    },
    [queryWall, searchQuery],
  );

  const handleSetSearchQuery = useCallback(
    (q: string) => {
      setSearchQuery(q);
      void queryWall({ filter: activeFilter, search: q });
    },
    [queryWall, activeFilter],
  );

  const attachMpvWindow = useCallback(async (): Promise<WindowAttachMpvResult> => {
    if (tauri) {
      try {
        const res = await tauriInvoke('window_attach_mpv', {});
        setPlayback((p) => ({ ...p, mpv_attached: res.attached, mpv_available: res.mpv_available }));
        return res;
      } catch (err) {
        return { attached: false, hwnd: null, mpv_available: false, message: String(err) };
      }
    }
    setPlayback((p) => ({ ...p, mpv_attached: true }));
    return {
      attached: true,
      hwnd: '0x001A08F0 (Preview)',
      mpv_available: true,
      message: 'Web 预览模式：已模拟 Win32 HWND + gpu-next 透明叠加层',
    };
  }, [tauri]);

  const getActivePluginParams = useCallback(() => {
    const interp = plugins.find((p) => p.category === 'interpolation');
    const shader = plugins.find((p) => p.category === 'shader');
    return {
      interpMode: String(interp?.config.mode ?? 'MpvSmooth'),
      rifeFps: Number(interp?.config.target_fps ?? 120),
      shaderPreset: String(shader?.config.preset ?? 'ArtCnn'),
    };
  }, [plugins]);

  const loadMediaItem = useCallback(
    async (item: MediaItem, restart = false) => {
      currentProbeRef.current = item.probe;
      const resumeSecs = restart ? 0 : item.resume_secs;
      const mode = item.preferred_quality ?? playback.active_quality;
      const req: MpvLoadFileRequest = {
        path: item.path,
        item_id: item.id,
        title: item.title,
        resume_secs: resumeSecs,
        quality_mode: mode,
        probe: item.probe,
      };

      if (tauri) {
        try {
          await tauriInvoke('window_attach_mpv', {});
          const nextState = await tauriInvoke('mpv_load_file', { request: req });
          const nextStats = await tauriInvoke('mpv_get_stats', {});
          setPlayback({
            ...nextState,
            is_playing: true,
            current_item_id: nextState.current_item_id ?? item.id,
            current_path: nextState.current_path ?? item.path,
            current_title: nextState.current_title ?? item.title,
          });
          setStats(nextStats);
          return;
        } catch (err) {
          notify(`libmpv 加载失败，已切换预览回放: ${String(err)}`);
        }
      }

      const { interpMode, rifeFps, shaderPreset } = getActivePluginParams();
      const nextStats = resolveQualityStats(mode, item.probe, interpMode, rifeFps, shaderPreset);
      setStats(nextStats);
      setPlayback((prev) => ({
        ...prev,
        is_playing: true,
        is_paused: false,
        position_secs: resumeSecs,
        duration_secs: item.duration_secs,
        ab_loop: { a_secs: null, b_secs: null },
        audio_tracks: DEFAULT_AUDIO_TRACKS,
        subtitle_tracks: DEFAULT_SUB_TRACKS,
        active_quality: mode,
        current_item_id: item.id,
        current_path: item.path,
        current_title: item.title,
        mpv_attached: true,
      }));
      notify(`正在播放 ${item.title} · ${nextStats.resolved_mode}`);
    },
    [tauri, playback.active_quality, getActivePluginParams, notify],
  );

  const loadLocalPath = useCallback(
    async (path: string, title?: string) => {
      const cleanName = title || path.split(/[\\/]/).pop() || 'Local Media';
      const probe = inferProbeFromPath(path);
      currentProbeRef.current = probe;
      const req: MpvLoadFileRequest = {
        path,
        title: cleanName,
        resume_secs: 0,
        quality_mode: playback.active_quality,
        probe,
      };

      if (tauri) {
        try {
          await tauriInvoke('window_attach_mpv', {});
          const nextState = await tauriInvoke('mpv_load_file', { request: req });
          const nextStats = await tauriInvoke('mpv_get_stats', {});
          setPlayback({
            ...nextState,
            is_playing: true,
            current_path: nextState.current_path ?? path,
            current_title: nextState.current_title ?? cleanName,
          });
          setStats(nextStats);
          notify(`已载入本地片源: ${cleanName}`);
          return;
        } catch (err) {
          notify(`打开失败: ${String(err)}`);
        }
      }

      const { interpMode, rifeFps, shaderPreset } = getActivePluginParams();
      const nextStats = resolveQualityStats(playback.active_quality, probe, interpMode, rifeFps, shaderPreset);
      setStats(nextStats);
      setPlayback((prev) => ({
        ...prev,
        is_playing: true,
        is_paused: false,
        position_secs: 0,
        duration_secs: 5400,
        ab_loop: { a_secs: null, b_secs: null },
        audio_tracks: DEFAULT_AUDIO_TRACKS,
        subtitle_tracks: DEFAULT_SUB_TRACKS,
        current_item_id: null,
        current_path: path,
        current_title: cleanName,
        mpv_attached: true,
      }));
      notify(`已载入本地片源: ${cleanName}`);
    },
    [tauri, playback.active_quality, getActivePluginParams, notify],
  );

  const pickLocalMediaFile = useCallback(async (): Promise<string | null> => {
    if (!tauri) return null;
    try {
      const picked = await tauriInvoke('pick_local_media_file', {});
      if (picked && picked.trim()) {
        await loadLocalPath(picked.trim());
        return picked.trim();
      }
      return null;
    } catch (err) {
      notify(`打开系统文件对话框失败: ${String(err)}`);
      return null;
    }
  }, [tauri, loadLocalPath, notify]);

  const sendMpvCommand = useCallback(
    async (command: MpvCommandPayload) => {
      if (tauri) {
        try {
          const nextState = await tauriInvoke('mpv_command', { command });
          if (command.action === 'stop') {
            if (playback.current_item_id) {
              void tauriInvoke('library_save_progress', {
                request: {
                  item_id: playback.current_item_id,
                  position_secs: playback.position_secs,
                  duration_secs: playback.duration_secs,
                },
              }).catch(() => {});
            }
            setPlayback({
              ...nextState,
              is_playing: false,
              is_paused: true,
              current_path: null,
            });
          } else {
            setPlayback((prev) => ({
              ...prev,
              ...nextState,
              current_path: nextState.current_path ?? prev.current_path,
              current_title: nextState.current_title ?? prev.current_title,
            }));
          }
          return;
        } catch {
          // Fallback to local state update
        }
      }

      setPlayback((prev) => {
        switch (command.action) {
          case 'toggle_pause':
            return { ...prev, is_paused: !prev.is_paused };
          case 'seek': {
            const target = command.absolute ? command.seconds : prev.position_secs + command.seconds;
            return {
              ...prev,
              position_secs: Math.min(prev.duration_secs, Math.max(0, target)),
            };
          }
          case 'set_speed':
            return { ...prev, speed: Math.min(4, Math.max(0.25, Number(command.speed.toFixed(2)))) };
          case 'frame_step': {
            const delta = command.direction === 'forward' ? 1 / 24 : -1 / 24;
            return {
              ...prev,
              is_paused: true,
              position_secs: Math.min(prev.duration_secs, Math.max(0, prev.position_secs + delta)),
            };
          }
          case 'set_volume':
            return { ...prev, volume: Math.min(130, Math.max(0, Math.round(command.volume))), is_muted: false };
          case 'toggle_mute':
            return { ...prev, is_muted: !prev.is_muted };
          case 'set_ab_loop': {
            if (command.point === 'clear') {
              return { ...prev, ab_loop: { a_secs: null, b_secs: null } };
            }
            const t = command.seconds ?? prev.position_secs;
            if (command.point === 'a') {
              return { ...prev, ab_loop: { a_secs: t, b_secs: prev.ab_loop.b_secs } };
            }
            return { ...prev, ab_loop: { a_secs: prev.ab_loop.a_secs ?? 0, b_secs: t } };
          }
          case 'select_audio':
            return {
              ...prev,
              audio_tracks: prev.audio_tracks.map((tr) => ({
                ...tr,
                is_selected: tr.id === command.track_id,
              })),
            };
          case 'select_sub':
            return {
              ...prev,
              subtitle_tracks: prev.subtitle_tracks.map((tr) => ({
                ...tr,
                is_selected: command.track_id !== null && tr.id === command.track_id,
              })),
            };
          case 'stop': {
            if (prev.current_item_id) {
              setCatalog((items) => {
                const updated = items.map((m) =>
                  m.id === prev.current_item_id
                    ? { ...m, resume_secs: Math.floor(prev.position_secs), last_played_at: '刚刚' }
                    : m,
                );
                setWall(filterCatalog(updated, activeFilter, searchQuery));
                return updated;
              });
            }
            return { ...prev, is_playing: false, is_paused: true };
          }
        }
      });
    },
    [tauri, playback.current_item_id, playback.position_secs, playback.duration_secs, activeFilter, searchQuery],
  );

  const setQualityMode = useCallback(
    async (mode: QualityMode) => {
      if (tauri) {
        try {
          const nextStats = await tauriInvoke('mpv_set_quality', {
            request: { mode, probe: currentProbeRef.current, oled_shield: oledShield },
          });
          setStats(nextStats);
          setPlayback((p) => ({ ...p, active_quality: mode }));
          notify(`画质管线已切换: ${mode}`);
          return;
        } catch (err) {
          notify(`画质切换回退模拟: ${String(err)}`);
        }
      }

      const { interpMode, rifeFps, shaderPreset } = getActivePluginParams();
      const nextStats = resolveQualityStats(mode, currentProbeRef.current, interpMode, rifeFps, shaderPreset);
      setStats(nextStats);
      setPlayback((p) => ({ ...p, active_quality: mode }));
      notify(`画质管线 → ${nextStats.resolved_mode}`);
    },
    [tauri, oledShield, getActivePluginParams, notify],
  );

  const updateOledShield = useCallback(
    (patch: Partial<OledShieldConfig>) => {
      setOledShield((prev) => {
        const next = { ...prev, ...patch };
        if (tauri) {
          void tauriInvoke('mpv_set_quality', {
            request: { mode: playback.active_quality, probe: currentProbeRef.current, oled_shield: next },
          }).catch(() => {});
        }
        return next;
      });
    },
    [tauri, playback.active_quality],
  );

  const updateTmdbSettings = useCallback(
    (patch: Partial<TmdbSettings>) => {
      setTmdb((prev) => ({ ...prev, ...patch }));
      notify('TMDB zh-CN 刮削配置已更新');
    },
    [notify],
  );

  const addSource = useCallback(
    async (req: AddSourceRequest): Promise<MediaSource> => {
      if (tauri) {
        try {
          const created = await tauriInvoke('library_add_source', { request: req });
          setSources((prev) => [...prev, created]);
          notify(`已添加媒体源: ${created.name}`);
          return created;
        } catch (err) {
          notify(`添加媒体源失败: ${String(err)}`);
        }
      }

      const created: MediaSource = {
        id: `src-${Date.now()}`,
        name: req.name,
        kind: req.kind,
        endpoint: req.endpoint,
        username: req.username,
        api_key: req.api_key ? 'configured' : undefined,
        enabled: true,
        item_count: 0,
        last_scanned_at: '尚未扫描',
        status: 'idle',
      };
      setSources((prev) => [...prev, created]);
      notify(`已添加媒体源: ${created.name}`);
      return created;
    },
    [tauri, notify],
  );

  const scanSource = useCallback(
    async (sourceId: string): Promise<ScanSourceResult> => {
      setSources((prev) =>
        prev.map((s) => (s.id === sourceId ? { ...s, status: 'scanning' } : s)),
      );

      if (tauri) {
        try {
          const res = await tauriInvoke('library_scan_source', { source_id: sourceId });
          const nextSources = await tauriInvoke('library_list_sources', {});
          setSources(nextSources);
          await queryWall();
          notify(`扫描完成：发现 ${res.discovered} 部影片，匹配 ${res.subtitles_matched} 条外挂字幕`);
          return res;
        } catch (err) {
          setSources((prev) => prev.map((s) => (s.id === sourceId ? { ...s, status: 'error' } : s)));
          notify(`扫描失败: ${String(err)}`);
          return { source_id: sourceId, discovered: 0, updated: 0, subtitles_matched: 0, elapsed_ms: 0 };
        }
      }

      await new Promise((r) => window.setTimeout(r, 420));
      const res: ScanSourceResult = {
        source_id: sourceId,
        discovered: 14,
        updated: 6,
        subtitles_matched: 11,
        elapsed_ms: 418,
      };
      setSources((prev) =>
        prev.map((s) =>
          s.id === sourceId
            ? {
                ...s,
                status: 'connected',
                item_count: Math.max(s.item_count, res.discovered),
                last_scanned_at: '刚刚',
              }
            : s,
        ),
      );
      notify(`扫描完成：入库 ${res.discovered} 项，匹配 ${res.subtitles_matched} 条字幕 (${res.elapsed_ms}ms)`);
      return res;
    },
    [tauri, queryWall, notify],
  );

  const updatePluginConfig = useCallback(
    async (pluginId: string, config: Record<string, unknown>): Promise<PluginSlotInfo> => {
      if (tauri) {
        try {
          const updated = await tauriInvoke('plugins_update_config', {
            request: { plugin_id: pluginId, config },
          });
          setPlugins((prev) => prev.map((p) => (p.id === pluginId ? updated : p)));
          notify(`插件配置已生效: ${updated.name}`);
          return updated;
        } catch (err) {
          notify(`插件更新失败: ${String(err)}`);
        }
      }

      let updatedSlot: PluginSlotInfo | null = null;
      setPlugins((prev) =>
        prev.map((p) => {
          if (p.id !== pluginId) return p;
          updatedSlot = { ...p, config: { ...p.config, ...config } };
          return updatedSlot;
        }),
      );

      // Reflect interpolation or shader changes live in telemetry
      if (pluginId === 'frame-interpolation' || pluginId === 'glsl-shaders') {
        const nextInterp =
          pluginId === 'frame-interpolation'
            ? String(config.mode ?? 'MpvSmooth')
            : getActivePluginParams().interpMode;
        const nextRife =
          pluginId === 'frame-interpolation'
            ? Number(config.target_fps ?? 120)
            : getActivePluginParams().rifeFps;
        const nextShader =
          pluginId === 'glsl-shaders'
            ? String(config.preset ?? 'ArtCnn')
            : getActivePluginParams().shaderPreset;
        setStats(
          resolveQualityStats(
            playback.active_quality,
            currentProbeRef.current,
            nextInterp,
            nextRife,
            nextShader,
          ),
        );
      }

      notify(`插件配置已保存: ${pluginId}`);
      return (
        updatedSlot ?? {
          id: pluginId,
          name: pluginId,
          category: 'shader',
          status: 'Ready',
          description: '',
          detected_tools: [],
          config,
        }
      );
    },
    [tauri, playback.active_quality, getActivePluginParams, notify],
  );

  const generateAiSub = useCallback(
    async (req: GenerateAiSubRequest): Promise<GenerateAiSubResult> => {
      if (tauri) {
        try {
          const res = await tauriInvoke('plugins_generate_ai_sub', { request: req });
          notify(`AI 双语字幕已生成 (${res.cue_count} 条对白)`);
          return res;
        } catch (err) {
          notify(`AI 字幕任务异常: ${String(err)}`);
        }
      }

      await new Promise((r) => window.setTimeout(r, 650));
      const base = req.media_path.replace(/\.[^.\\/]+$/, '');
      const res: GenerateAiSubResult = {
        output_ass_path: `${base}.kuro-ai.zh-CN.ass`,
        cue_count: 1428,
        elapsed_ms: 18420,
        preview_lines: [
          'Dialogue: 0,0:01:12.40,0:01:15.80,ZhPrimary,,0,0,0,,在厄拉科斯的黑夜里，唯有沙漠真正醒着。',
          'Dialogue: 0,0:01:12.40,0:01:15.80,OrigSub,,0,0,0,,In the dark of Arrakis, only the desert truly wakes.',
          'Dialogue: 0,0:01:16.10,0:01:19.45,ZhPrimary,,0,0,0,,听见沙虫的脉动了吗？那是行星的心跳。',
        ],
      };
      notify(`本地 AI 双语 ASS 字幕已生成 (${res.cue_count} 条)`);
      return res;
    },
    [tauri, notify],
  );

  return {
    isTauri: tauri,
    ready,
    initialOpenPath,
    bootstrap,
    wall,
    sources,
    plugins,
    playback,
    stats,
    oledShield,
    tmdb,
    activeFilter,
    searchQuery,
    toast,
    setFilter,
    setSearchQuery: handleSetSearchQuery,
    queryWall,
    loadMediaItem,
    loadLocalPath,
    pickLocalMediaFile,
    sendMpvCommand,
    setQualityMode,
    updateOledShield,
    updateTmdbSettings,
    addSource,
    scanSource,
    updatePluginConfig,
    generateAiSub,
    attachMpvWindow,
    notify,
  };
}
