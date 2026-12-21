import { useEffect, useId, useRef, useState } from 'react';
import {
  Film,
  FolderOpen,
  Play,
  RotateCcw,
  Search,
  Sparkles,
  Star,
  Subtitles,
  Upload,
  X,
} from 'lucide-react';
import type { MediaItem, QualityMode, QueryWallResponse, WallFilter } from '../types/kuro';
import { formatDuration, formatRemaining, formatResumePercent, getQualityLabel } from '../utils/format';
import { MediaBadgePill } from './MediaBadgePill';

interface PosterWallProps {
  isTauri: boolean;
  wall: QueryWallResponse;
  activeFilter: WallFilter;
  searchQuery: string;
  activeQuality: QualityMode;
  pipelineBadgeLabel?: string;
  onFilterChange: (filter: WallFilter) => void;
  onSearchChange: (q: string) => void;
  onPlayItem: (item: MediaItem, restart?: boolean) => void;
  onOpenLocalPath: (path: string, title?: string) => void;
  onPickNativeFile: () => Promise<void>;
  onOpenQualitySheet: () => void;
  onTriggerAiSub: (item: MediaItem) => void;
}

const FILTER_PILLS: Array<{ id: WallFilter; label: string }> = [
  { id: 'all', label: '全部' },
  { id: '4k_hdr', label: '4K HDR' },
  { id: 'dv', label: '杜比视界' },
  { id: 'anime', label: '番剧' },
  { id: 'local', label: '本地 / SMB' },
  { id: 'remote', label: 'WebDAV / Emby' },
];

export function PosterWall({
  isTauri,
  wall,
  activeFilter,
  searchQuery,
  activeQuality,
  pipelineBadgeLabel = 'D3D11VA · ADAPTIVE PIPELINE',
  onFilterChange,
  onSearchChange,
  onPlayItem,
  onOpenLocalPath,
  onPickNativeFile,
  onOpenQualitySheet,
  onTriggerAiSub,
}: PosterWallProps) {
  const [isDragging, setIsDragging] = useState(false);
  const [pathInput, setPathInput] = useState('');
  const openDialogRef = useRef<HTMLDialogElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const searchId = useId();
  const dialogTitleId = useId();
  const pathInputId = useId();

  const hero = wall.hero;
  const qInfo = getQualityLabel(activeQuality);

  // Light-dismiss fallback for browsers without native dialog closedby="any"
  useEffect(() => {
    const dialog = openDialogRef.current;
    if (!dialog || 'closedBy' in HTMLDialogElement.prototype) return;

    let pressedOutside = false;
    const isOutside = (e: PointerEvent) => {
      const r = dialog.getBoundingClientRect();
      return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom;
    };
    const onDown = (e: PointerEvent) => {
      pressedOutside = isOutside(e);
    };
    const onUp = (e: PointerEvent) => {
      if (pressedOutside && isOutside(e)) dialog.close();
    };
    dialog.addEventListener('pointerdown', onDown);
    dialog.addEventListener('pointerup', onUp);
    return () => {
      dialog.removeEventListener('pointerdown', onDown);
      dialog.removeEventListener('pointerup', onUp);
    };
  }, []);

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    if (!isDragging) setIsDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
    setIsDragging(false);
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
    const file = e.dataTransfer.files?.[0];
    if (file) {
      const fileWithPath = file as File & { path?: string };
      const targetPath = fileWithPath.path || file.name;
      onOpenLocalPath(targetPath, file.name);
      return;
    }
    const textUri = e.dataTransfer.getData('text/uri-list') || e.dataTransfer.getData('text/plain');
    if (textUri.trim()) {
      onOpenLocalPath(textUri.trim());
    }
  };

  const handleOpenPathSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = pathInput.trim().replace(/^"(.*)"$/, '$1');
    if (!cleaned) return;
    openDialogRef.current?.close();
    setPathInput('');
    onOpenLocalPath(cleaned);
  };

  const handleNativeFilePick = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const fileWithPath = file as File & { path?: string };
    openDialogRef.current?.close();
    onOpenLocalPath(fileWithPath.path || file.name, file.name);
    e.target.value = '';
  };

  const handleBrowseFiles = () => {
    if (isTauri) {
      openDialogRef.current?.close();
      void onPickNativeFile();
      return;
    }
    fileInputRef.current?.click();
  };

  return (
    <div
      className="relative flex-1 overflow-y-auto kuro-scroll bg-black"
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      {/* Full-viewport drag-and-drop OLED overlay */}
      {isDragging && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/90 backdrop-blur-md">
          <div className="flex flex-col items-center gap-4 rounded-2xl border border-cyan-400/50 bg-black px-14 py-12 shadow-[0_0_80px_rgba(34,211,238,0.22)]">
            <Upload className="h-12 w-12 text-cyan-300" aria-hidden="true" />
            <p className="text-xl font-semibold tracking-tight text-white">松手立即以 libmpv 硬件直通播放</p>
            <p className="font-mono text-xs text-white/60">
              支持 MKV · MP4 · ISO · BDMV · WebDAV / Emby 链接 · 自动匹配同目录外挂字幕
            </p>
          </div>
        </div>
      )}

      {/* Hero Showcase */}
      {hero && (
        <section className="relative min-h-[380px] overflow-hidden border-b border-white/[0.08] bg-black">
          <img
            src={hero.backdrop_url}
            alt=""
            className="pointer-events-none absolute inset-0 h-full w-full object-cover opacity-80"
          />
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 bg-gradient-to-r from-black via-black/82 to-black/35"
          />
          <div
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 bg-gradient-to-t from-black via-transparent to-black/55"
          />

          <div className="relative mx-auto flex max-w-[1600px] flex-col justify-end gap-5 px-8 py-10 lg:flex-row lg:items-end lg:justify-between">
            <div className="max-w-2xl space-y-4">
              <div className="flex flex-wrap items-center gap-2">
                <span className="inline-flex items-center gap-1.5 rounded-full border border-white/15 bg-black/80 px-2.5 py-0.5 font-mono text-[11px] uppercase tracking-wider text-cyan-300">
                  <span className="h-1.5 w-1.5 rounded-full bg-cyan-400 shadow-[0_0_8px_#22d3ee]" />
                  OLED REFERENCE SHOWCASE
                </span>
                {hero.badges.map((b) => (
                  <MediaBadgePill key={b} label={b} size="sm" />
                ))}
              </div>

              <div className="space-y-1.5">
                <h1 className="text-4xl font-bold tracking-tight text-white lg:text-5xl">
                  {hero.title}
                </h1>
                <div className="flex flex-wrap items-center gap-3 font-mono text-xs text-white/60">
                  {hero.original_title && <span>{hero.original_title}</span>}
                  {hero.year && <span>· {hero.year}</span>}
                  <span>· {hero.resolution}</span>
                  <span>· {formatDuration(hero.duration_secs)}</span>
                  {hero.file_size_gb && <span>· {hero.file_size_gb.toFixed(1)} GB</span>}
                  <span className="inline-flex items-center gap-1 text-amber-300">
                    <Star className="h-3.5 w-3.5 fill-amber-300" aria-hidden="true" />
                    {hero.rating.toFixed(1)}
                  </span>
                </div>
              </div>

              <p className="line-clamp-3 max-w-xl text-sm leading-relaxed text-white/75">
                {hero.overview}
              </p>

              <div className="flex flex-wrap items-center gap-3 pt-1">
                <button
                  type="button"
                  onClick={() => onPlayItem(hero, false)}
                  className="inline-flex min-h-11 items-center gap-2.5 rounded-full bg-white px-6 py-2.5 text-sm font-semibold text-black transition hover:bg-cyan-200 active:scale-[0.98]"
                >
                  <Play className="h-4 w-4 fill-black" aria-hidden="true" />
                  {hero.resume_secs > 0
                    ? `继续播放 · ${formatDuration(hero.resume_secs)}`
                    : '立即原画播放'}
                </button>

                {hero.resume_secs > 0 && (
                  <button
                    type="button"
                    onClick={() => onPlayItem(hero, true)}
                    className="inline-flex min-h-11 items-center gap-2 rounded-full border border-white/15 bg-black/80 px-4 py-2.5 text-sm font-medium text-white/90 transition hover:border-white/35 hover:text-white"
                  >
                    <RotateCcw className="h-4 w-4" aria-hidden="true" />
                    从头播放
                  </button>
                )}

                <button
                  type="button"
                  onClick={() => onTriggerAiSub(hero)}
                  className="inline-flex min-h-11 items-center gap-2 rounded-full border border-white/15 bg-black/80 px-4 py-2.5 text-sm font-medium text-white/85 transition hover:border-violet-400/50 hover:text-violet-200"
                >
                  <Subtitles className="h-4 w-4 text-violet-300" aria-hidden="true" />
                  AI 双语字幕
                </button>

                <button
                  type="button"
                  onClick={() => openDialogRef.current?.showModal()}
                  className="inline-flex min-h-11 items-center gap-2 rounded-full border border-white/15 bg-black/80 px-4 py-2.5 text-sm font-medium text-white/85 transition hover:border-cyan-400/50 hover:text-cyan-200"
                >
                  <FolderOpen className="h-4 w-4 text-cyan-300" aria-hidden="true" />
                  打开本地 / 串流
                </button>
              </div>
            </div>

            {/* Active Hardware Pipeline Pill */}
            <button
              type="button"
              onClick={onOpenQualitySheet}
              className="group flex flex-col items-start gap-1.5 rounded-xl border border-white/[0.1] bg-black/85 p-4 text-left transition hover:border-cyan-400/45 lg:min-w-[290px]"
            >
              <div className="flex w-full items-center justify-between gap-3">
                <span className="inline-flex items-center gap-1.5 font-mono text-[11px] uppercase tracking-wider text-white/55">
                  <Sparkles className="h-3.5 w-3.5 text-cyan-300" aria-hidden="true" />
                  {pipelineBadgeLabel}
                </span>
                <span className={`rounded border px-2 py-0.5 font-mono text-[10px] font-semibold ${qInfo.color}`}>
                  {qInfo.title}
                </span>
              </div>
              <p className="text-xs text-white/75">{qInfo.subtitle}</p>
              <p className="font-mono text-[11px] text-white/45 group-hover:text-cyan-300">
                点击切换画质管线 / 查看 Shift+I 遥测 →
              </p>
            </button>
          </div>
        </section>
      )}

      <div className="mx-auto max-w-[1600px] space-y-10 px-8 py-8">
        {/* Continue Watching Rail */}
        {wall.continue_watching.length > 0 && (
          <section aria-labelledby="continue-watching-heading" className="space-y-4">
            <div className="flex items-center justify-between">
              <h2
                id="continue-watching-heading"
                className="text-sm font-semibold uppercase tracking-[0.14em] text-white/80"
              >
                继续观看 · CONTINUE WATCHING
              </h2>
              <span className="font-mono text-xs text-white/45">
                {wall.continue_watching.length} 部进行中
              </span>
            </div>

            <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-4">
              {wall.continue_watching.map((item) => {
                const pct = formatResumePercent(item.resume_secs, item.duration_secs);
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => onPlayItem(item, false)}
                    className="group relative flex flex-col overflow-hidden rounded-xl border border-white/[0.08] bg-black text-left transition hover:border-white/25"
                  >
                    <div className="relative h-32 w-full overflow-hidden bg-black">
                      <img
                        src={item.backdrop_url}
                        alt={item.title}
                        className="h-full w-full object-cover opacity-85 transition duration-300 group-hover:scale-[1.03] group-hover:opacity-100"
                      />
                      <div
                        aria-hidden="true"
                        className="absolute inset-0 bg-gradient-to-t from-black via-black/35 to-transparent"
                      />
                      <div className="absolute left-3 top-3 flex flex-wrap gap-1">
                        {item.badges.slice(0, 3).map((b) => (
                          <MediaBadgePill key={b} label={b} />
                        ))}
                      </div>
                      <span className="absolute bottom-3 right-3 flex h-8 w-8 items-center justify-center rounded-full border border-white/25 bg-black/85 text-white transition group-hover:border-cyan-300 group-hover:bg-cyan-300 group-hover:text-black">
                        <Play className="h-3.5 w-3.5 fill-current" aria-hidden="true" />
                      </span>
                    </div>

                    <div className="flex flex-1 flex-col justify-between gap-2.5 p-3.5">
                      <div>
                        <p className="truncate text-sm font-semibold text-white">
                          {item.title}
                          {item.season && item.episode
                            ? ` · S${String(item.season).padStart(2, '0')}E${String(item.episode).padStart(2, '0')}`
                            : ''}
                        </p>
                        <div className="mt-1 flex items-center justify-between font-mono text-[11px] text-white/50">
                          <span>{formatRemaining(item.resume_secs, item.duration_secs)}</span>
                          <span>{pct}%</span>
                        </div>
                      </div>

                      {/* Pure OLED luminous resume bar */}
                      <div className="h-[3px] w-full overflow-hidden rounded-full bg-white/10">
                        <div
                          className="h-full rounded-full bg-gradient-to-r from-cyan-400 to-violet-400 shadow-[0_0_10px_rgba(34,211,238,0.65)]"
                          style={{ width: `${pct}%` }}
                        />
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </section>
        )}

        {/* Filter Pills & Instant Search Bar */}
        <section aria-labelledby="library-wall-heading" className="space-y-5">
          <div className="flex flex-col gap-4 border-b border-white/[0.08] pb-4 lg:flex-row lg:items-center lg:justify-between">
            <div className="flex flex-wrap items-center gap-2">
              <h2 id="library-wall-heading" className="mr-2 text-sm font-semibold uppercase tracking-[0.14em] text-white/80">
                海报墙
              </h2>
              {FILTER_PILLS.map((pill) => {
                const active = activeFilter === pill.id;
                return (
                  <button
                    key={pill.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => onFilterChange(pill.id)}
                    className={`min-h-8 rounded-full border px-3.5 py-1 text-xs font-medium transition ${
                      active
                        ? 'border-cyan-400/70 bg-cyan-400/12 text-cyan-200 shadow-[0_0_16px_rgba(34,211,238,0.18)]'
                        : 'border-white/[0.09] bg-black text-white/65 hover:border-white/25 hover:text-white'
                    }`}
                  >
                    {pill.label}
                  </button>
                );
              })}
            </div>

            <div className="flex items-center gap-3">
              <div className="relative flex-1 lg:w-72">
                <label htmlFor={searchId} className="visually-hidden">
                  检索影片标题、编码或标签
                </label>
                <Search
                  className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-white/45"
                  aria-hidden="true"
                />
                <input
                  id={searchId}
                  type="search"
                  value={searchQuery}
                  onChange={(e) => onSearchChange(e.target.value)}
                  placeholder="搜索片名 / DV / Atmos / 路径..."
                  className="h-9 w-full rounded-full border border-white/[0.1] bg-black pl-9 pr-4 text-xs text-white placeholder:text-white/40 focus:border-cyan-400/65"
                />
              </div>
              <span className="font-mono text-xs text-white/45">
                {wall.total_count} 项
              </span>
            </div>
          </div>

          {/* Poster Grid or Empty State */}
          {wall.items.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-4 rounded-2xl border border-dashed border-white/[0.12] bg-black px-6 py-16 text-center">
              <div className="flex h-12 w-12 items-center justify-center rounded-2xl border border-cyan-400/35 bg-black shadow-[0_0_28px_rgba(34,211,238,0.16)]">
                <Film className="h-6 w-6 text-cyan-300" aria-hidden="true" />
              </div>
              <div className="space-y-1.5">
                <h3 className="text-base font-semibold text-white">
                  {activeFilter === 'all' && !searchQuery.trim()
                    ? '媒体库为空 — 立即播放本地视频'
                    : '没有匹配当前筛选条件的影片'}
                </h3>
                <p className="max-w-md text-xs leading-relaxed text-white/55">
                  点击下方按钮通过系统文件对话框选择本地 MKV / MP4 / MOV / ISO 文件，或将视频文件直接拖入窗口任意位置播放。
                </p>
              </div>
              <div className="flex flex-wrap items-center justify-center gap-3 pt-1">
                <button
                  type="button"
                  onClick={handleBrowseFiles}
                  className="inline-flex min-h-10 items-center gap-2 rounded-full bg-white px-5 py-2 text-xs font-semibold text-black transition hover:bg-cyan-200"
                >
                  <FolderOpen className="h-4 w-4" aria-hidden="true" />
                  打开本地文件
                </button>
                <button
                  type="button"
                  onClick={() => openDialogRef.current?.showModal()}
                  className="inline-flex min-h-10 items-center gap-2 rounded-full border border-white/15 bg-black px-4 py-2 text-xs font-medium text-white/85 transition hover:border-cyan-400/50 hover:text-cyan-200"
                >
                  输入路径 / 网络串流
                </button>
                {(activeFilter !== 'all' || searchQuery.trim()) && (
                  <button
                    type="button"
                    onClick={() => {
                      onFilterChange('all');
                      onSearchChange('');
                    }}
                    className="inline-flex min-h-10 items-center rounded-full border border-white/15 px-4 py-2 text-xs text-cyan-300 hover:border-cyan-400/50"
                  >
                    重置筛选与搜索
                  </button>
                )}
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-2 gap-5 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
              {wall.items.map((item, idx) => {
                const pct = formatResumePercent(item.resume_secs, item.duration_secs);
                return (
                  <article
                    key={item.id}
                    className={`group flex flex-col overflow-hidden rounded-xl border border-white/[0.08] bg-black transition hover:border-white/25 ${
                      idx >= 5 ? 'kuro-poster-deferred' : ''
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => onPlayItem(item, false)}
                      className="relative aspect-[2/3] w-full overflow-hidden bg-black text-left"
                    >
                      <img
                        src={item.poster_url}
                        alt={item.title}
                        loading={idx < 5 ? 'eager' : 'lazy'}
                        className="h-full w-full object-cover transition duration-300 group-hover:scale-[1.03]"
                      />
                      <div
                        aria-hidden="true"
                        className="absolute inset-0 bg-gradient-to-t from-black via-transparent to-black/40 opacity-85"
                      />

                      {/* Top luminous badges */}
                      <div className="absolute left-2.5 top-2.5 flex flex-wrap gap-1">
                        {item.badges.slice(0, 3).map((b) => (
                          <MediaBadgePill key={b} label={b} />
                        ))}
                      </div>

                      {/* Rating */}
                      <span className="absolute right-2.5 top-2.5 inline-flex items-center gap-1 rounded border border-white/12 bg-black/80 px-1.5 py-0.5 font-mono text-[10px] text-amber-300">
                        <Star className="h-2.5 w-2.5 fill-amber-300" aria-hidden="true" />
                        {item.rating.toFixed(1)}
                      </span>

                      {/* Hover play badge */}
                      <span className="absolute bottom-3 right-3 flex h-9 w-9 translate-y-1 items-center justify-center rounded-full border border-white/25 bg-black/90 text-white opacity-0 transition group-hover:translate-y-0 group-hover:opacity-100">
                        <Play className="h-4 w-4 fill-white" aria-hidden="true" />
                      </span>

                      {pct > 0 && (
                        <div className="absolute inset-x-0 bottom-0 h-[3px] bg-white/10">
                          <div
                            className="h-full bg-cyan-400 shadow-[0_0_8px_#22d3ee]"
                            style={{ width: `${pct}%` }}
                          />
                        </div>
                      )}
                    </button>

                    <div className="flex flex-1 flex-col justify-between gap-1.5 p-3">
                      <div>
                        <h3 className="truncate text-sm font-semibold text-white">{item.title}</h3>
                        <p className="mt-0.5 truncate font-mono text-[11px] text-white/45">
                          {item.year ?? '—'} · {item.source_kind} · {item.resolution}
                        </p>
                      </div>
                      <div className="flex flex-wrap gap-1 pt-1">
                        {item.badges.slice(3, 5).map((b) => (
                          <MediaBadgePill key={b} label={b} />
                        ))}
                        {item.sibling_subtitles.length > 0 && (
                          <span className="rounded border border-white/10 px-1.5 py-[2px] font-mono text-[10px] text-white/55">
                            SUB×{item.sibling_subtitles.length}
                          </span>
                        )}
                      </div>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </section>
      </div>

      {/* Native <dialog> modal for opening local path / WebDAV / SMB URL (MWG dialog guidance) */}
      <dialog
        ref={openDialogRef}
        aria-labelledby={dialogTitleId}
        {...({ closedby: 'any' } as Record<string, string>)}
        className="kuro-dialog"
      >
        <div className="flex items-center justify-between border-b border-white/[0.08] px-6 py-4">
          <h1 id={dialogTitleId} className="text-base font-semibold text-white">
            打开本地文件或网络串流
          </h1>
          <button
            type="button"
            aria-label="关闭对话框"
            onClick={() => openDialogRef.current?.close()}
            className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/10 text-white/70 hover:border-white/25 hover:text-white"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <form onSubmit={handleOpenPathSubmit} className="space-y-4 p-6">
          <div className="space-y-2">
            <label htmlFor={pathInputId} className="block text-xs font-medium text-white/75">
              本地路径 / SMB UNC / WebDAV / Emby 直链
            </label>
            <input
              id={pathInputId}
              type="text"
              required
              autoFocus
              value={pathInput}
              onChange={(e) => setPathInput(e.target.value)}
              placeholder="例如 T:\Media\Movie.2160p.DV.mkv 或 https://alist.lan:5244/dav/..."
              className="h-10 w-full rounded-lg border border-white/15 bg-black px-3 font-mono text-xs text-white placeholder:text-white/35 focus:border-cyan-400"
            />
          </div>

          <div className="flex items-center justify-between gap-3 rounded-xl border border-white/[0.08] bg-black p-3.5">
            <div className="text-xs text-white/65">
              也可从资源管理器选择文件，或直接拖放视频到主界面任意位置。
            </div>
            <input
              ref={fileInputRef}
              type="file"
              accept="video/*,.mkv,.ts,.m2ts,.iso"
              className="visually-hidden"
              onChange={handleNativeFilePick}
            />
            <button
              type="button"
              onClick={handleBrowseFiles}
              className="shrink-0 rounded-lg border border-white/15 px-3 py-1.5 text-xs font-medium text-white hover:border-cyan-400/50 hover:text-cyan-200"
            >
              浏览文件
            </button>
          </div>

          <div className="flex justify-end gap-2.5 pt-2">
            <button
              type="button"
              onClick={() => openDialogRef.current?.close()}
              className="rounded-lg border border-white/12 px-4 py-2 text-xs text-white/75 hover:border-white/25 hover:text-white"
            >
              取消
            </button>
            <button
              type="submit"
              className="rounded-lg bg-cyan-300 px-5 py-2 text-xs font-semibold text-black hover:bg-cyan-200"
            >
              立即播放
            </button>
          </div>
        </form>
      </dialog>
    </div>
  );
}
