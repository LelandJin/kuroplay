import { useId, useRef, useState } from 'react';
import {
  CheckCircle2,
  Cloud,
  Database,
  Folder,
  Globe,
  HardDrive,
  Loader2,
  Plus,
  RefreshCw,
  Server,
  X,
} from 'lucide-react';
import type { AddSourceRequest, MediaSource, SourceKind, TmdbSettings } from '../types/kuro';

interface SourceManagerProps {
  sources: MediaSource[];
  tmdb: TmdbSettings;
  onAddSource: (req: AddSourceRequest) => Promise<MediaSource>;
  onScanSource: (sourceId: string) => Promise<unknown>;
  onUpdateTmdb: (patch: Partial<TmdbSettings>) => void;
}

const SOURCE_KINDS: Array<{ kind: SourceKind; label: string; placeholder: string; hint: string }> = [
  { kind: 'Local', label: '本地磁盘', placeholder: 'T:\\Media\\4K', hint: '自动递归扫描 MKV/MP4/ISO 与同目录字幕' },
  { kind: 'Smb', label: 'SMB / NAS', placeholder: '\\\\192.168.50.10\\Cinema', hint: 'Windows UNC 局域网万兆零转码直读' },
  { kind: 'WebDav', label: 'WebDAV', placeholder: 'https://nas.lan:5006/Movies', hint: 'PROPFIND Depth:1 + Basic/Bearer 鉴权' },
  { kind: 'OpenList', label: 'OpenList (AList)', placeholder: 'https://alist.lan:5244/dav/115', hint: '直连 115 / 阿里云盘 / 夸克原画流' },
  { kind: 'Emby', label: 'Emby', placeholder: 'http://192.168.50.10:8096', hint: 'REST /Items 同步 + Direct Stream 原始流' },
  { kind: 'Jellyfin', label: 'Jellyfin', placeholder: 'http://192.168.50.10:8096', hint: '原生 API 挂载剧集与海报元数据' },
  { kind: 'Plex', label: 'Plex', placeholder: 'http://192.168.50.10:32400', hint: '通过 X-Plex-Token 直读原画码流' },
];

function SourceIcon({ kind }: { kind: SourceKind }) {
  switch (kind) {
    case 'Local':
      return <HardDrive className="h-4 w-4 text-cyan-300" aria-hidden="true" />;
    case 'Smb':
      return <Folder className="h-4 w-4 text-amber-300" aria-hidden="true" />;
    case 'WebDav':
    case 'OpenList':
      return <Cloud className="h-4 w-4 text-emerald-300" aria-hidden="true" />;
    default:
      return <Server className="h-4 w-4 text-violet-300" aria-hidden="true" />;
  }
}

export function SourceManager({
  sources,
  tmdb,
  onAddSource,
  onScanSource,
  onUpdateTmdb,
}: SourceManagerProps) {
  const dialogRef = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const [kind, setKind] = useState<SourceKind>('OpenList');
  const [name, setName] = useState('');
  const [endpoint, setEndpoint] = useState('');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [apiKey, setApiKey] = useState('');
  const [tmdbKeyDraft, setTmdbKeyDraft] = useState('');

  const kindMeta = SOURCE_KINDS.find((k) => k.kind === kind) ?? SOURCE_KINDS[0];
  const needsAuth = kind === 'Smb' || kind === 'WebDav' || kind === 'OpenList';
  const needsToken = kind === 'Emby' || kind === 'Jellyfin' || kind === 'Plex';

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !endpoint.trim()) return;
    await onAddSource({
      name: name.trim(),
      kind,
      endpoint: endpoint.trim(),
      username: username.trim() || undefined,
      password: password || undefined,
      api_key: apiKey.trim() || undefined,
    });
    setName('');
    setEndpoint('');
    setUsername('');
    setPassword('');
    setApiKey('');
    dialogRef.current?.close();
  };

  return (
    <div className="flex-1 overflow-y-auto kuro-scroll bg-black">
      <div className="mx-auto max-w-[1360px] space-y-8 px-8 py-8">
        {/* Header */}
        <div className="flex flex-wrap items-end justify-between gap-4 border-b border-white/[0.08] pb-5">
          <div className="space-y-1">
            <div className="flex items-center gap-2 font-mono text-[11px] uppercase tracking-[0.16em] text-cyan-300">
              <Database className="h-3.5 w-3.5" aria-hidden="true" />
              UNIFIED VFS · SQLITE WAL LIBRARY
            </div>
            <h1 className="text-2xl font-bold tracking-tight text-white">媒体源与 TMDB 刮削管理</h1>
            <p className="text-xs text-white/55">
              统一挂载本地磁盘、SMB、WebDAV、OpenList (AList)、Emby、Jellyfin 与 Plex，全链路零转码原画直通。
            </p>
          </div>

          <button
            type="button"
            onClick={() => dialogRef.current?.showModal()}
            className="inline-flex min-h-10 items-center gap-2 rounded-full bg-white px-5 py-2 text-xs font-semibold text-black transition hover:bg-cyan-200"
          >
            <Plus className="h-4 w-4" aria-hidden="true" />
            添加媒体源
          </button>
        </div>

        {/* Sources Grid */}
        <section aria-labelledby="sources-list-heading" className="space-y-4">
          <div className="flex items-center justify-between">
            <h2 id="sources-list-heading" className="font-mono text-xs uppercase tracking-[0.14em] text-white/60">
              已挂载媒体源 ({sources.length})
            </h2>
            <span className="font-mono text-xs text-white/45">
              总计入库 {sources.reduce((acc, s) => acc + s.item_count, 0)} 部影片
            </span>
          </div>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {sources.map((src) => {
              const scanning = src.status === 'scanning';
              return (
                <article
                  key={src.id}
                  className="flex flex-col justify-between gap-4 rounded-xl border border-white/[0.08] bg-black p-5 transition hover:border-white/20"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex min-w-0 flex-1 items-start gap-3">
                      <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-white/[0.1] bg-black">
                        <SourceIcon kind={src.kind} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2">
                          <h3 className="truncate text-sm font-semibold text-white">{src.name}</h3>
                          <span className="shrink-0 rounded border border-white/12 px-1.5 py-0.5 font-mono text-[10px] uppercase text-white/65">
                            {src.kind}
                          </span>
                        </div>
                        <p className="mt-1.5 truncate font-mono text-[11px] text-white/45">
                          {src.endpoint}
                        </p>
                      </div>
                    </div>

                    <span
                      className={`inline-flex shrink-0 items-center gap-1 rounded-full border px-2 py-0.5 font-mono text-[10px] ${
                        scanning
                          ? 'border-amber-400/50 bg-amber-500/12 text-amber-300'
                          : src.status === 'error'
                            ? 'border-rose-400/50 bg-rose-500/12 text-rose-300'
                            : 'border-emerald-400/40 bg-emerald-500/10 text-emerald-300'
                      }`}
                    >
                      {scanning ? (
                        <Loader2 className="h-3 w-3 animate-spin" aria-hidden="true" />
                      ) : (
                        <CheckCircle2 className="h-3 w-3" aria-hidden="true" />
                      )}
                      {scanning ? '扫描中' : src.status === 'connected' ? '在线' : src.status}
                    </span>
                  </div>

                  <div className="flex items-center justify-between border-t border-white/[0.06] pt-3">
                    <div className="flex items-center gap-4 font-mono text-[11px] text-white/50">
                      <span>{src.item_count} 部影片</span>
                      <span>最近扫描: {src.last_scanned_at ?? '—'}</span>
                    </div>
                    <button
                      type="button"
                      disabled={scanning}
                      onClick={() => void onScanSource(src.id)}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-white/12 px-3 py-1.5 text-xs font-medium text-white/85 transition hover:border-cyan-400/50 hover:text-cyan-200 disabled:opacity-45"
                    >
                      <RefreshCw className={`h-3.5 w-3.5 ${scanning ? 'animate-spin' : ''}`} aria-hidden="true" />
                      立即扫描
                    </button>
                  </div>
                </article>
              );
            })}
          </div>
        </section>

        {/* TMDB zh-CN Scraper Settings */}
        <section
          aria-labelledby="tmdb-scraper-heading"
          className="rounded-xl border border-white/[0.08] bg-black p-6"
        >
          <div className="flex flex-wrap items-center justify-between gap-4 border-b border-white/[0.07] pb-4">
            <div className="flex items-center gap-2.5">
              <Globe className="h-4 w-4 text-violet-300" aria-hidden="true" />
              <div>
                <h2 id="tmdb-scraper-heading" className="text-sm font-semibold text-white">
                  TMDB 简体中文 (zh-CN) 海报与元数据刮削器
                </h2>
                <p className="text-xs text-white/50">
                  支持离线文件名智能解析（中英文电影/剧集/番剧 + DV/HDR10/Atmos 徽章），配置 TMDB Key 后自动补全高清海报与剧情简介。
                </p>
              </div>
            </div>
            <span
              className={`rounded-full border px-2.5 py-0.5 font-mono text-[10px] ${
                tmdb.api_key_configured
                  ? 'border-emerald-400/45 bg-emerald-500/12 text-emerald-300'
                  : 'border-white/15 text-white/55'
              }`}
            >
              {tmdb.api_key_configured ? 'TMDB API 已就绪' : '离线文件名解析模式'}
            </span>
          </div>

          <div className="mt-5 grid grid-cols-1 gap-5 md:grid-cols-3">
            <div className="space-y-2 md:col-span-2">
              <label htmlFor="tmdb-api-key" className="block text-xs font-medium text-white/75">
                TMDB API Read Access Token / v3 Key（可选，留空自动离线回退）
              </label>
              <div className="flex gap-2">
                <input
                  id="tmdb-api-key"
                  type="password"
                  value={tmdbKeyDraft}
                  onChange={(e) => setTmdbKeyDraft(e.target.value)}
                  placeholder={tmdb.api_key_configured ? '••••••••••••••••••••••••' : '输入 TMDB API Key...'}
                  className="h-9 flex-1 rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white placeholder:text-white/35 focus:border-violet-400"
                />
                <button
                  type="button"
                  onClick={() => {
                    onUpdateTmdb({ api_key_configured: tmdbKeyDraft.trim().length > 0 || tmdb.api_key_configured });
                    setTmdbKeyDraft('');
                  }}
                  className="rounded-lg border border-violet-400/45 bg-violet-500/12 px-4 text-xs font-medium text-violet-200 hover:bg-violet-500/20"
                >
                  保存 Key
                </button>
              </div>
            </div>

            <div className="space-y-2">
              <label htmlFor="tmdb-lang" className="block text-xs font-medium text-white/75">
                首选刮削语言
              </label>
              <select
                id="tmdb-lang"
                value={tmdb.language}
                onChange={(e) => onUpdateTmdb({ language: e.target.value })}
                className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
              >
                <option value="zh-CN">zh-CN (简体中文)</option>
                <option value="zh-TW">zh-TW (繁體中文)</option>
                <option value="en-US">en-US (English)</option>
                <option value="ja-JP">ja-JP (日本語)</option>
              </select>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-6 pt-2">
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-white/80">
              <input
                type="checkbox"
                checked={tmdb.auto_scrape_on_scan}
                onChange={(e) => onUpdateTmdb({ auto_scrape_on_scan: e.target.checked })}
                className="h-4 w-4"
              />
              扫描媒体源时自动触发 TMDB 刮削
            </label>
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-white/80">
              <input
                type="checkbox"
                checked={tmdb.include_adult}
                onChange={(e) => onUpdateTmdb({ include_adult: e.target.checked })}
                className="h-4 w-4"
              />
              包含成人分级元数据
            </label>
          </div>
        </section>
      </div>

      {/* Add Source Native Modal Dialog */}
      <dialog
        ref={dialogRef}
        aria-labelledby={titleId}
        {...({ closedby: 'any' } as Record<string, string>)}
        className="kuro-dialog"
      >
        <div className="flex items-center justify-between border-b border-white/[0.08] px-6 py-4">
          <h1 id={titleId} className="text-base font-semibold text-white">
            挂载新的 VFS 媒体源
          </h1>
          <button
            type="button"
            aria-label="关闭对话框"
            onClick={() => dialogRef.current?.close()}
            className="flex h-8 w-8 items-center justify-center rounded-lg border border-white/10 text-white/70 hover:text-white"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4 p-6">
          <div className="space-y-2">
            <span className="block text-xs font-medium text-white/75">协议类型</span>
            <div className="grid grid-cols-3 gap-1.5 sm:grid-cols-4">
              {SOURCE_KINDS.map((item) => (
                <button
                  key={item.kind}
                  type="button"
                  aria-pressed={kind === item.kind}
                  onClick={() => setKind(item.kind)}
                  className={`rounded-lg border px-2 py-2 text-xs font-medium transition ${
                    kind === item.kind
                      ? 'border-cyan-400/65 bg-cyan-500/12 text-cyan-200'
                      : 'border-white/10 bg-black text-white/65 hover:border-white/25'
                  }`}
                >
                  {item.label}
                </button>
              ))}
            </div>
            <p className="font-mono text-[11px] text-white/45">{kindMeta.hint}</p>
          </div>

          <div className="space-y-1.5">
            <label htmlFor="src-name" className="block text-xs font-medium text-white/75">
              显示名称
            </label>
            <input
              id="src-name"
              type="text"
              required
              autoFocus
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={`例如：我的 ${kindMeta.label} 影库`}
              className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 text-xs text-white placeholder:text-white/35"
            />
          </div>

          <div className="space-y-1.5">
            <label htmlFor="src-endpoint" className="block text-xs font-medium text-white/75">
              路径或服务器地址
            </label>
            <input
              id="src-endpoint"
              type="text"
              required
              value={endpoint}
              onChange={(e) => setEndpoint(e.target.value)}
              placeholder={kindMeta.placeholder}
              className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white placeholder:text-white/35"
            />
          </div>

          {needsAuth && (
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <label htmlFor="src-user" className="block text-xs font-medium text-white/75">
                  用户名（可选）
                </label>
                <input
                  id="src-user"
                  type="text"
                  value={username}
                  onChange={(e) => setUsername(e.target.value)}
                  className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
                />
              </div>
              <div className="space-y-1.5">
                <label htmlFor="src-pass" className="block text-xs font-medium text-white/75">
                  密码（可选）
                </label>
                <input
                  id="src-pass"
                  type="password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
                />
              </div>
            </div>
          )}

          {needsToken && (
            <div className="space-y-1.5">
              <label htmlFor="src-apikey" className="block text-xs font-medium text-white/75">
                API Key / Access Token
              </label>
              <input
                id="src-apikey"
                type="password"
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
                placeholder="Emby / Jellyfin API Key 或 Plex Token"
                className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white placeholder:text-white/35"
              />
            </div>
          )}

          <div className="flex justify-end gap-2.5 pt-2">
            <button
              type="button"
              onClick={() => dialogRef.current?.close()}
              className="rounded-lg border border-white/12 px-4 py-2 text-xs text-white/75 hover:text-white"
            >
              取消
            </button>
            <button
              type="submit"
              className="rounded-lg bg-cyan-300 px-5 py-2 text-xs font-semibold text-black hover:bg-cyan-200"
            >
              保存并挂载
            </button>
          </div>
        </form>
      </dialog>
    </div>
  );
}
