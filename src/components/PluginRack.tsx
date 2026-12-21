import { useState } from 'react';
import {
  CheckCircle2,
  Cpu,
  Gauge,
  Layers,
  Loader2,
  Play,
  Puzzle,
  Sparkles,
  Subtitles,
  Wand2,
} from 'lucide-react';
import type {
  GenerateAiSubRequest,
  GenerateAiSubResult,
  HardwareProfile,
  PluginSlotInfo,
  ShaderPresetId,
} from '../types/kuro';

interface PluginRackProps {
  plugins: PluginSlotInfo[];
  currentMediaPath: string | null;
  hardware?: HardwareProfile;
  onUpdatePluginConfig: (pluginId: string, config: Record<string, unknown>) => Promise<PluginSlotInfo>;
  onGenerateAiSub: (req: GenerateAiSubRequest) => Promise<GenerateAiSubResult>;
}

const SHADER_PRESETS: Array<{ id: ShaderPresetId; name: string; desc: string }> = [
  { id: 'None', name: '无着色器 (原画直出)', desc: '跳过所有 GLSL 滤镜，最低延迟' },
  { id: 'ArtCnn', name: 'ArtCNN C4F32 (推荐)', desc: '新一代 CNN 通用/番剧超分，极低振铃伪影' },
  { id: 'Fsrcnnx', name: 'FSRCNNX x2 16-0-4-1', desc: '均衡锐化与自然纹理还原，适合高码率电影' },
  { id: 'Anime4kModeA', name: 'Anime4K Mode A (HQ)', desc: '强线条重建 + 去模糊，专攻 720p/1080p 老番' },
  { id: 'Anime4kModeB', name: 'Anime4K Mode B', desc: '温和去噪与清晰度增强，适合现代新番 BDRip' },
  { id: 'Anime4kModeC', name: 'Anime4K Mode C', desc: '轻量极速超分，低 GPU 占用' },
  { id: 'Custom', name: '自定义 .glsl 管线', desc: '从 %LOCALAPPDATA%\\KuroPlay\\shaders 加载自定义链' },
];

export function PluginRack({
  plugins,
  currentMediaPath,
  hardware,
  onUpdatePluginConfig,
  onGenerateAiSub,
}: PluginRackProps) {
  const aiSlot = plugins.find((p) => p.category === 'ai_subtitle');
  const interpSlot = plugins.find((p) => p.category === 'interpolation');
  const shaderSlot = plugins.find((p) => p.category === 'shader');

  const [whisperMode, setWhisperMode] = useState<'cuda_cli' | 'http_server'>(
    (aiSlot?.config.whisper_mode as 'cuda_cli' | 'http_server') ?? 'cuda_cli',
  );
  const [whisperEndpoint, setWhisperEndpoint] = useState(
    String(aiSlot?.config.whisper_http_endpoint ?? 'http://127.0.0.1:8178/inference'),
  );
  const [whisperModel, setWhisperModel] = useState(
    String(aiSlot?.config.whisper_model_path ?? 'models/ggml-large-v3-turbo.bin'),
  );
  const [llmEndpoint, setLlmEndpoint] = useState(
    String(aiSlot?.config.llm_endpoint ?? 'http://127.0.0.1:8080/v1/chat/completions'),
  );
  const [llmModel, setLlmModel] = useState(String(aiSlot?.config.llm_model ?? 'qwen3-32b-local'));
  const [bilingualAss, setBilingualAss] = useState(Boolean(aiSlot?.config.bilingual_ass ?? true));
  const [generatingSub, setGeneratingSub] = useState(false);
  const [subResult, setSubResult] = useState<GenerateAiSubResult | null>(null);

  const interpMode = String(interpSlot?.config.mode ?? 'MpvSmooth') as
    | 'Off'
    | 'MpvSmooth'
    | 'VapourSynthRife';
  const targetFps = Number(interpSlot?.config.target_fps ?? Math.round(hardware?.refresh_hz ?? 60)) as 60 | 120 | 240;
  const useTensorRt = Boolean(interpSlot?.config.use_tensorrt ?? Boolean(hardware?.supports_cuda));
  const shaderPreset = String(shaderSlot?.config.preset ?? 'ArtCnn') as ShaderPresetId;
  const shaderDir = String(shaderSlot?.config.shader_dir ?? '%LOCALAPPDATA%\\KuroPlay\\shaders');

  const handleSaveAiSub = async () => {
    if (!aiSlot) return;
    await onUpdatePluginConfig(aiSlot.id, {
      whisper_mode: whisperMode,
      whisper_http_endpoint: whisperEndpoint,
      whisper_model_path: whisperModel,
      llm_endpoint: llmEndpoint,
      llm_model: llmModel,
      bilingual_ass: bilingualAss,
      use_cuda: whisperMode === 'cuda_cli' && Boolean(hardware?.supports_cuda),
    });
  };

  const handleRunAiSub = async () => {
    setGeneratingSub(true);
    try {
      const res = await onGenerateAiSub({
        media_path:
          currentMediaPath ?? 'T:\\Media\\4K-Remux\\Dune.Part.Two.2024.2160p.DV.Atmos.mkv',
        target_lang: 'zh-CN',
        bilingual: bilingualAss,
      });
      setSubResult(res);
    } finally {
      setGeneratingSub(false);
    }
  };

  return (
    <div className="flex-1 overflow-y-auto kuro-scroll bg-black">
      <div className="mx-auto max-w-[1360px] space-y-8 px-8 py-8">
        <div className="border-b border-white/[0.08] pb-5">
          <div className="flex items-center gap-2 font-mono text-[11px] uppercase tracking-[0.16em] text-violet-300">
            <Puzzle className="h-3.5 w-3.5" aria-hidden="true" />
            MODULAR LOCAL AI &amp; GPU PLUGIN RACK
          </div>
          <h1 className="mt-1 text-2xl font-bold tracking-tight text-white">
            本地 AI 字幕 · RIFE 补帧 · GLSL 着色器插件架
          </h1>
          <p className="mt-1 text-xs text-white/55">
            全部插件槽位由 Rust `kuro-plugins` 驱动，零云端强制依赖，支持本机 CPU / NCNN / 可选 CUDA·TensorRT 与本地大模型网关。
          </p>
        </div>

        {/* Slot 1: Local AI Bilingual Subtitle Generator */}
        <section
          aria-labelledby="plugin-ai-sub-heading"
          className="rounded-xl border border-white/[0.08] bg-black p-6"
        >
          <div className="flex flex-wrap items-start justify-between gap-4 border-b border-white/[0.07] pb-4">
            <div className="space-y-1">
              <div className="flex items-center gap-2">
                <Subtitles className="h-4 w-4 text-violet-300" aria-hidden="true" />
                <h2 id="plugin-ai-sub-heading" className="text-base font-semibold text-white">
                  {aiSlot?.name ?? '本地 AI 听译双语字幕'}
                </h2>
                <span className="inline-flex items-center gap-1 rounded-full border border-emerald-400/40 bg-emerald-500/10 px-2 py-0.5 font-mono text-[10px] text-emerald-300">
                  <CheckCircle2 className="h-3 w-3" aria-hidden="true" />
                  {aiSlot?.status ?? 'Ready'}
                </span>
              </div>
              <p className="text-xs text-white/55">{aiSlot?.description}</p>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {(aiSlot?.detected_tools ?? ['ffmpeg', 'whisper-cli']).map((tool) => (
                <span
                  key={tool}
                  className="rounded border border-white/10 bg-black px-2 py-0.5 font-mono text-[10px] text-white/65"
                >
                  {tool}
                </span>
              ))}
            </div>
          </div>

          <div className="mt-5 grid grid-cols-1 gap-5 lg:grid-cols-2">
            {/* Whisper Engine */}
            <div className="space-y-3 rounded-xl border border-white/[0.07] p-4">
              <p className="font-mono text-[11px] uppercase tracking-wider text-violet-300">
                STEP 1 · WHISPER 语音识别 (ASR)
              </p>
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  aria-pressed={whisperMode === 'cuda_cli'}
                  onClick={() => setWhisperMode('cuda_cli')}
                  className={`rounded-lg border px-3 py-2 text-xs font-medium ${
                    whisperMode === 'cuda_cli'
                      ? 'border-violet-400/60 bg-violet-500/12 text-violet-200'
                      : 'border-white/10 text-white/65 hover:border-white/25'
                  }`}
                >
                  Whisper.cpp CUDA CLI
                </button>
                <button
                  type="button"
                  aria-pressed={whisperMode === 'http_server'}
                  onClick={() => setWhisperMode('http_server')}
                  className={`rounded-lg border px-3 py-2 text-xs font-medium ${
                    whisperMode === 'http_server'
                      ? 'border-violet-400/60 bg-violet-500/12 text-violet-200'
                      : 'border-white/10 text-white/65 hover:border-white/25'
                  }`}
                >
                  Whisper HTTP Server
                </button>
              </div>

              {whisperMode === 'cuda_cli' ? (
                <div className="space-y-1.5">
                  <label htmlFor="whisper-model" className="block text-xs text-white/70">
                    GGML 模型路径
                  </label>
                  <input
                    id="whisper-model"
                    type="text"
                    value={whisperModel}
                    onChange={(e) => setWhisperModel(e.target.value)}
                    className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
                  />
                </div>
              ) : (
                <div className="space-y-1.5">
                  <label htmlFor="whisper-http" className="block text-xs text-white/70">
                    Whisper HTTP Endpoint
                  </label>
                  <input
                    id="whisper-http"
                    type="url"
                    value={whisperEndpoint}
                    onChange={(e) => setWhisperEndpoint(e.target.value)}
                    className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
                  />
                </div>
              )}
            </div>

            {/* Local OpenAI-Compatible LLM */}
            <div className="space-y-3 rounded-xl border border-white/[0.07] p-4">
              <p className="font-mono text-[11px] uppercase tracking-wider text-cyan-300">
                STEP 2 · 本地 LLM 语境双语翻译 &amp; ASS 渲染
              </p>
              <div className="space-y-1.5">
                <label htmlFor="llm-endpoint" className="block text-xs text-white/70">
                  OpenAI 兼容接口 (llama.cpp / Ollama / vLLM)
                </label>
                <input
                  id="llm-endpoint"
                  type="url"
                  value={llmEndpoint}
                  onChange={(e) => setLlmEndpoint(e.target.value)}
                  className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
                />
              </div>
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1.5">
                  <label htmlFor="llm-model" className="block text-xs text-white/70">
                    模型名称
                  </label>
                  <input
                    id="llm-model"
                    type="text"
                    value={llmModel}
                    onChange={(e) => setLlmModel(e.target.value)}
                    className="h-9 w-full rounded-lg border border-white/12 bg-black px-3 font-mono text-xs text-white"
                  />
                </div>
                <label className="mt-5 inline-flex cursor-pointer items-center gap-2 text-xs text-white/80">
                  <input
                    type="checkbox"
                    checked={bilingualAss}
                    onChange={(e) => setBilingualAss(e.target.checked)}
                    className="h-4 w-4"
                  />
                  生成 OLED 双语 .ass
                </label>
              </div>
            </div>
          </div>

          <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
            <p className="truncate font-mono text-[11px] text-white/45">
              当前目标片源: {currentMediaPath ?? 'Dune.Part.Two.2024.2160p.DV.Atmos.mkv'}
            </p>
            <div className="flex items-center gap-2.5">
              <button
                type="button"
                onClick={() => void handleSaveAiSub()}
                className="rounded-lg border border-white/15 px-4 py-2 text-xs font-medium text-white/85 hover:border-white/30"
              >
                保存配置
              </button>
              <button
                type="button"
                disabled={generatingSub}
                onClick={() => void handleRunAiSub()}
                className="inline-flex items-center gap-2 rounded-lg bg-violet-400 px-4 py-2 text-xs font-semibold text-black transition hover:bg-violet-300 disabled:opacity-50"
              >
                {generatingSub ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <Wand2 className="h-3.5 w-3.5" aria-hidden="true" />
                )}
                {generatingSub ? '正在抽取音轨并翻译...' : '立即生成双语 ASS'}
              </button>
            </div>
          </div>

          {subResult && (
            <div className="mt-4 space-y-2 rounded-xl border border-violet-400/35 bg-black p-4 font-mono text-[11px]">
              <div className="flex items-center justify-between text-violet-300">
                <span>输出文件: {subResult.output_ass_path}</span>
                <span>
                  {subResult.cue_count} 条字幕 · {(subResult.elapsed_ms / 1000).toFixed(1)}s
                </span>
              </div>
              <pre className="overflow-x-auto text-white/75">
                {subResult.preview_lines.join('\n')}
              </pre>
            </div>
          )}
        </section>

        {/* Slot 2 & Slot 3 Grid */}
        <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
          {/* Frame Interpolation Slot */}
          <section
            aria-labelledby="plugin-interp-heading"
            className="flex flex-col justify-between gap-4 rounded-xl border border-white/[0.08] bg-black p-6"
          >
            <div className="space-y-4">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2">
                    <Gauge className="h-4 w-4 text-emerald-300" aria-hidden="true" />
                    <h2 id="plugin-interp-heading" className="text-base font-semibold text-white">
                      {interpSlot?.name ?? '帧率平滑 & AI 补帧'}
                    </h2>
                  </div>
                  <p className="mt-1 text-xs text-white/55">{interpSlot?.description}</p>
                </div>
                <span className="rounded-full border border-emerald-400/40 bg-emerald-500/10 px-2 py-0.5 font-mono text-[10px] text-emerald-300">
                  {Math.round(hardware?.refresh_hz ?? 60)}Hz {hardware?.hdr_enabled ? 'HDR' : 'SDR'}
                </span>
              </div>

              <div className="grid grid-cols-3 gap-2">
                {(
                  [
                    { id: 'Off', label: '关闭 (原帧率)' },
                    { id: 'MpvSmooth', label: 'mpv 平滑' },
                    { id: 'VapourSynthRife', label: 'RIFE TensorRT' },
                  ] as const
                ).map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    aria-pressed={interpMode === opt.id}
                    onClick={() =>
                      interpSlot &&
                      void onUpdatePluginConfig(interpSlot.id, {
                        ...interpSlot.config,
                        mode: opt.id,
                      })
                    }
                    className={`rounded-lg border px-2.5 py-2.5 text-xs font-medium transition ${
                      interpMode === opt.id
                        ? 'border-emerald-400/60 bg-emerald-500/12 text-emerald-200'
                        : 'border-white/10 text-white/65 hover:border-white/25'
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>

              {interpMode === 'VapourSynthRife' && (
                <div className="space-y-3 rounded-xl border border-white/[0.07] p-4">
                  <div className="flex items-center justify-between">
                    <span className="text-xs text-white/75">RIFE 目标帧率</span>
                    <div className="flex gap-1.5">
                      {([60, 120, 240] as const).map((fps) => (
                        <button
                          key={fps}
                          type="button"
                          aria-pressed={targetFps === fps}
                          onClick={() =>
                            interpSlot &&
                            void onUpdatePluginConfig(interpSlot.id, {
                              ...interpSlot.config,
                              mode: 'VapourSynthRife',
                              target_fps: fps,
                            })
                          }
                          className={`rounded-md border px-2.5 py-1 font-mono text-xs ${
                            targetFps === fps
                              ? 'border-emerald-400 bg-emerald-400 font-semibold text-black'
                              : 'border-white/12 text-white/70 hover:border-white/30'
                          }`}
                        >
                          {fps}fps
                        </button>
                      ))}
                    </div>
                  </div>
                  <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-white/80">
                    <input
                      type="checkbox"
                      checked={useTensorRt}
                      onChange={(e) =>
                        interpSlot &&
                        void onUpdatePluginConfig(interpSlot.id, {
                          ...interpSlot.config,
                          use_tensorrt: e.target.checked,
                        })
                      }
                      className="h-4 w-4"
                    />
                    启用 FP16 TensorRT 加速引擎（需 NVIDIA GPU）
                  </label>
                </div>
              )}
            </div>

            <div className="rounded-lg border border-white/[0.06] px-3 py-2.5 font-mono text-[11px] text-white/55">
              <span className="inline-flex items-center gap-1.5 text-emerald-300">
                <Cpu className="h-3.5 w-3.5" aria-hidden="true" />
                {interpMode === 'VapourSynthRife'
                  ? `vf=vapoursynth=kuro_rife_${targetFps}fps.vpy (${useTensorRt ? 'TensorRT FP16' : 'NCNN'})`
                  : interpMode === 'MpvSmooth'
                    ? 'video-sync=display-resample · interpolation=yes · tscale=oversample'
                    : '原生 23.976fps 电影节拍输出（无插帧）'}
              </span>
            </div>
          </section>

          {/* GLSL Shader Rack */}
          <section
            aria-labelledby="plugin-shader-heading"
            className="flex flex-col justify-between gap-4 rounded-xl border border-white/[0.08] bg-black p-6"
          >
            <div className="space-y-4">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2">
                    <Layers className="h-4 w-4 text-fuchsia-300" aria-hidden="true" />
                    <h2 id="plugin-shader-heading" className="text-base font-semibold text-white">
                      {shaderSlot?.name ?? 'GLSL 着色器预设架'}
                    </h2>
                  </div>
                  <p className="mt-1 text-xs text-white/55">{shaderSlot?.description}</p>
                </div>
                <span className="inline-flex items-center gap-1 rounded-full border border-fuchsia-400/40 bg-fuchsia-500/10 px-2 py-0.5 font-mono text-[10px] text-fuchsia-300">
                  <Sparkles className="h-3 w-3" aria-hidden="true" />
                  {shaderPreset}
                </span>
              </div>

              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {SHADER_PRESETS.map((preset) => {
                  const active = shaderPreset === preset.id;
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      aria-pressed={active}
                      onClick={() =>
                        shaderSlot &&
                        void onUpdatePluginConfig(shaderSlot.id, {
                          ...shaderSlot.config,
                          preset: preset.id,
                        })
                      }
                      className={`flex flex-col gap-0.5 rounded-lg border p-3 text-left transition ${
                        active
                          ? 'border-fuchsia-400/60 bg-fuchsia-500/12 text-white'
                          : 'border-white/[0.08] bg-black text-white/75 hover:border-white/25'
                      }`}
                    >
                      <span className="text-xs font-semibold">{preset.name}</span>
                      <span className="text-[11px] text-white/50">{preset.desc}</span>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="flex items-center justify-between rounded-lg border border-white/[0.06] px-3 py-2 font-mono text-[11px] text-white/50">
              <span className="truncate">目录: {shaderDir}</span>
              <span className="inline-flex shrink-0 items-center gap-1 text-fuchsia-300">
                <Play className="h-3 w-3" aria-hidden="true" />
                Win `;` 链式加载
              </span>
            </div>
          </section>
        </div>
      </div>
    </div>
  );
}
