export type MediaBadge =
  | '4K'
  | '2160p'
  | '1080p'
  | '720p'
  | 'DV'
  | 'HDR10+'
  | 'HDR10'
  | 'HLG'
  | 'Atmos'
  | 'TrueHD'
  | 'DTS-HD'
  | 'FLAC'
  | 'Remux'
  | 'BluRay'
  | 'WEB-DL'
  | 'RTX VSR'
  | 'Anime';

export type SourceKind =
  | 'Local'
  | 'Smb'
  | 'WebDav'
  | 'Emby'
  | 'Jellyfin'
  | 'Plex'
  | 'OpenList';

export type QualityMode =
  | 'Auto'
  | 'NativeHdrDv'
  | 'RtxVsrHdr'
  | 'AnimeShader'
  | 'Balanced';

export type WallFilter =
  | 'all'
  | '4k_hdr'
  | 'dv'
  | 'anime'
  | 'local'
  | 'remote';

export interface OledShieldConfig {
  pure_black_bg: boolean;
  cursor_autohide_ms: number;
  pause_dim_secs: number;
}

export interface MediaProbe {
  width: number;
  height: number;
  fps: number;
  bit_depth: number;
  is_hdr10: boolean;
  is_dolby_vision: boolean;
  dv_profile: number | null;
  is_anime: boolean;
}

export interface QualityPlan {
  mode: QualityMode;
  reason: string;
  options: Array<[string, string]>;
}

export interface MediaTrack {
  id: number;
  kind: 'audio' | 'sub' | 'video';
  title: string;
  lang: string;
  codec: string;
  channels?: string;
  is_default: boolean;
  is_selected: boolean;
}

export interface AbLoopState {
  a_secs: number | null;
  b_secs: number | null;
}

export interface PlaybackStats {
  active_mode: QualityMode;
  resolved_mode: QualityMode;
  decision_reason: string;
  video_codec: string;
  audio_codec: string;
  width: number;
  height: number;
  video_fps: number;
  display_fps: number;
  bit_depth: number;
  hdr_format: string;
  color_primaries: string;
  transfer_fn: string;
  hwdec: string;
  gpu_api: string;
  vo: string;
  dropped_frames: number;
  av_sync_ms: number;
  bitrate_mbps: number;
  vram_mb: number;
  wasapi_exclusive: boolean;
  audio_device: string;
  active_shaders: string[];
  rtx_vsr_active: boolean;
  rtx_hdr_active: boolean;
  rife_target_fps: number | null;
  mpv_options: Array<[string, string]>;
}

export interface PlaybackState {
  is_playing: boolean;
  is_paused: boolean;
  position_secs: number;
  duration_secs: number;
  volume: number;
  is_muted: boolean;
  speed: number;
  ab_loop: AbLoopState;
  audio_tracks: MediaTrack[];
  subtitle_tracks: MediaTrack[];
  active_quality: QualityMode;
  current_item_id: string | null;
  current_path: string | null;
  current_title: string | null;
  mpv_attached: boolean;
  mpv_available: boolean;
}

export interface MediaItem {
  id: string;
  source_id: string;
  source_kind: SourceKind;
  path: string;
  title: string;
  original_title?: string;
  year?: number;
  season?: number;
  episode?: number;
  overview: string;
  rating: number;
  poster_url: string;
  backdrop_url: string;
  accent_hex?: string;
  badges: MediaBadge[];
  resolution: string;
  duration_secs: number;
  resume_secs: number;
  last_played_at?: string;
  is_anime: boolean;
  file_size_gb?: number;
  probe: MediaProbe;
  sibling_subtitles: string[];
  preferred_quality?: QualityMode;
}

export interface MediaSource {
  id: string;
  name: string;
  kind: SourceKind;
  endpoint: string;
  username?: string;
  password?: string;
  api_key?: string;
  enabled: boolean;
  item_count: number;
  last_scanned_at?: string;
  status: 'connected' | 'scanning' | 'idle' | 'error';
}

export interface AddSourceRequest {
  name: string;
  kind: SourceKind;
  endpoint: string;
  username?: string;
  password?: string;
  api_key?: string;
}

export interface ScanSourceResult {
  source_id: string;
  discovered: number;
  updated: number;
  subtitles_matched: number;
  elapsed_ms: number;
}

export interface QueryWallRequest {
  filter?: WallFilter;
  search?: string;
  source_id?: string;
  continue_watching_only?: boolean;
}

export interface QueryWallResponse {
  items: MediaItem[];
  continue_watching: MediaItem[];
  hero: MediaItem | null;
  total_count: number;
}

export interface SaveProgressRequest {
  item_id: string;
  position_secs: number;
  duration_secs: number;
}

export type PluginCategory = 'ai_subtitle' | 'interpolation' | 'shader';
export type PluginStatus = 'Ready' | 'MissingDependency' | 'Disabled';

export interface AiSubtitleConfig {
  whisper_mode: 'cuda_cli' | 'http_server';
  whisper_bin_path: string;
  whisper_model_path: string;
  whisper_http_endpoint: string;
  use_cuda: boolean;
  llm_endpoint: string;
  llm_model: string;
  llm_api_key: string;
  target_lang: string;
  context_window_lines: number;
  bilingual_ass: boolean;
}

export interface InterpolationConfig {
  mode: 'Off' | 'MpvSmooth' | 'VapourSynthRife';
  target_fps: 60 | 120 | 240;
  rife_model: string;
  use_tensorrt: boolean;
  vspipe_path: string;
}

export type ShaderPresetId =
  | 'None'
  | 'ArtCnn'
  | 'Fsrcnnx'
  | 'Anime4kModeA'
  | 'Anime4kModeB'
  | 'Anime4kModeC'
  | 'Custom';

export interface ShaderConfig {
  preset: ShaderPresetId;
  shader_dir: string;
  custom_shaders: string[];
}

export interface PluginSlotInfo {
  id: string;
  name: string;
  category: PluginCategory;
  status: PluginStatus;
  description: string;
  detected_tools: string[];
  config: Record<string, unknown>;
}

export interface GenerateAiSubRequest {
  media_path: string;
  item_id?: string;
  target_lang?: string;
  bilingual?: boolean;
}

export interface GenerateAiSubResult {
  output_ass_path: string;
  cue_count: number;
  elapsed_ms: number;
  preview_lines: string[];
}

export interface TmdbSettings {
  api_key_configured: boolean;
  language: string;
  include_adult: boolean;
  auto_scrape_on_scan: boolean;
}

export interface HardwareProfile {
  gpu_name: string;
  gpu_vendor: 'Nvidia' | 'Intel' | 'Amd' | 'Unknown';
  display_width: number;
  display_height: number;
  refresh_hz: number;
  hdr_enabled: boolean;
  supports_rtx_vsr: boolean;
  supports_cuda: boolean;
}

export interface AppBootstrap {
  app_version: string;
  mpv_available: boolean;
  mpv_version: string;
  gpu_adapter: string;
  display_profile: string;
  hardware?: HardwareProfile;
  initial_open_path?: string | null;
  oled_shield: OledShieldConfig;
  tmdb: TmdbSettings;
  sources: MediaSource[];
  wall: QueryWallResponse;
  plugins: PluginSlotInfo[];
  playback: PlaybackState;
  stats: PlaybackStats;
}

export type MpvCommandPayload =
  | { action: 'toggle_pause' }
  | { action: 'seek'; seconds: number; absolute?: boolean }
  | { action: 'set_speed'; speed: number }
  | { action: 'frame_step'; direction: 'forward' | 'backward' }
  | { action: 'set_volume'; volume: number }
  | { action: 'toggle_mute' }
  | { action: 'set_ab_loop'; point: 'a' | 'b' | 'clear'; seconds?: number }
  | { action: 'select_audio'; track_id: number }
  | { action: 'select_sub'; track_id: number | null }
  | { action: 'stop' };

export interface MpvLoadFileRequest {
  path: string;
  item_id?: string;
  title?: string;
  resume_secs?: number;
  quality_mode?: QualityMode;
  probe?: MediaProbe;
}

export interface MpvSetQualityRequest {
  mode: QualityMode;
  probe?: MediaProbe;
  oled_shield?: OledShieldConfig;
}

export interface UpdatePluginConfigRequest {
  plugin_id: string;
  config: Record<string, unknown>;
}

export interface WindowAttachMpvResult {
  attached: boolean;
  hwnd: string | null;
  mpv_available: boolean;
  message: string;
}

/**
 * Exact Tauri v2 IPC command registry shared between React UI and src-tauri/src/commands.rs.
 */
export interface KuroIpcCommands {
  get_app_bootstrap: { args: Record<string, never>; result: AppBootstrap };
  mpv_load_file: { args: { request: MpvLoadFileRequest }; result: PlaybackState };
  mpv_command: { args: { command: MpvCommandPayload }; result: PlaybackState };
  mpv_set_quality: { args: { request: MpvSetQualityRequest }; result: PlaybackStats };
  mpv_get_state: { args: Record<string, never>; result: PlaybackState };
  mpv_get_stats: { args: Record<string, never>; result: PlaybackStats };
  pick_local_media_file: { args: Record<string, never>; result: string | null };
  library_list_sources: { args: Record<string, never>; result: MediaSource[] };
  library_add_source: { args: { request: AddSourceRequest }; result: MediaSource };
  library_scan_source: { args: { source_id: string }; result: ScanSourceResult };
  library_query_wall: { args: { request: QueryWallRequest }; result: QueryWallResponse };
  library_save_progress: { args: { request: SaveProgressRequest }; result: { ok: boolean } };
  plugins_list: { args: Record<string, never>; result: PluginSlotInfo[] };
  plugins_update_config: { args: { request: UpdatePluginConfigRequest }; result: PluginSlotInfo };
  plugins_generate_ai_sub: { args: { request: GenerateAiSubRequest }; result: GenerateAiSubResult };
  window_attach_mpv: { args: Record<string, never>; result: WindowAttachMpvResult };
}
