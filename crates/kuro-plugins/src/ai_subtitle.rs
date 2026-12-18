use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tokio::process::Command;
use tracing::{debug, warn};

/// Errors produced by the local AI subtitle pipeline.
#[derive(Debug, Error)]
pub enum AiSubtitleError {
    #[error("invalid SRT content: {0}")]
    InvalidSrt(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("HTTP request error: {0}")]
    Http(#[from] reqwest::Error),

    #[error("external process `{program}` failed with exit code {status}: {stderr}")]
    ProcessFailed {
        program: String,
        status: i32,
        stderr: String,
    },

    #[error("configuration error: {0}")]
    Config(String),
}

/// Transcription backend for local speech-to-text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WhisperBackend {
    /// Local `whisper-cli` (whisper.cpp) binary with optional CUDA acceleration.
    WhisperCppCli {
        bin_path: PathBuf,
        model_path: PathBuf,
        #[serde(default = "default_true")]
        use_cuda: bool,
    },
    /// Local or LAN whisper HTTP server (whisper.cpp server or OpenAI-compatible transcription endpoint).
    WhisperHttpServer { endpoint: String },
}

impl Default for WhisperBackend {
    fn default() -> Self {
        Self::WhisperCppCli {
            bin_path: PathBuf::from("whisper-cli"),
            model_path: PathBuf::from("models/ggml-large-v3-turbo.bin"),
            use_cuda: true,
        }
    }
}

/// Configuration for OpenAI-compatible local/remote LLM subtitle translation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmTranslatorConfig {
    /// Chat completions endpoint (e.g. `http://127.0.0.1:8080/v1/chat/completions` or Ollama `/v1/chat/completions`).
    #[serde(default = "default_llm_endpoint")]
    pub endpoint: String,
    /// Model identifier understood by the endpoint.
    #[serde(default = "default_llm_model")]
    pub model: String,
    /// Optional Bearer token / API key.
    #[serde(default)]
    pub api_key: Option<String>,
    /// Target language BCP-47 tag or name (default: `"zh-CN"`).
    #[serde(default = "default_target_lang")]
    pub target_lang: String,
    /// Number of preceding subtitle lines passed as context for terminology/pronoun consistency.
    #[serde(default = "default_context_window_lines")]
    pub context_window_lines: usize,
    /// Number of cues translated per API call.
    #[serde(default = "default_batch_size")]
    pub batch_size: usize,
    /// Request timeout in seconds.
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    /// Whether LLM translation is active.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for LlmTranslatorConfig {
    fn default() -> Self {
        Self {
            endpoint: default_llm_endpoint(),
            model: default_llm_model(),
            api_key: None,
            target_lang: default_target_lang(),
            context_window_lines: default_context_window_lines(),
            batch_size: default_batch_size(),
            timeout_secs: default_timeout_secs(),
            enabled: true,
        }
    }
}

/// Persisted configuration for the AI Subtitle plugin slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSubtitleConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub ffmpeg_path: Option<PathBuf>,
    #[serde(default)]
    pub whisper: WhisperBackend,
    #[serde(default)]
    pub translator: LlmTranslatorConfig,
    #[serde(default = "default_source_lang")]
    pub source_lang: Option<String>,
    #[serde(default = "default_true")]
    pub bilingual: bool,
}

impl Default for AiSubtitleConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ffmpeg_path: None,
            whisper: WhisperBackend::default(),
            translator: LlmTranslatorConfig::default(),
            source_lang: default_source_lang(),
            bilingual: true,
        }
    }
}

/// A single timed subtitle cue with optional translated line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubtitleCue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub original: String,
    #[serde(default)]
    pub translated: Option<String>,
}

/// Summary returned after running the full AI subtitle pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiSubtitleResult {
    pub output_path: PathBuf,
    pub cue_count: usize,
    pub translated_count: usize,
    pub fallback_used: bool,
}

fn default_true() -> bool {
    true
}

fn default_llm_endpoint() -> String {
    "http://127.0.0.1:8080/v1/chat/completions".to_string()
}

fn default_llm_model() -> String {
    "local-model".to_string()
}

fn default_target_lang() -> String {
    "zh-CN".to_string()
}

fn default_source_lang() -> Option<String> {
    Some("auto".to_string())
}

fn default_context_window_lines() -> usize {
    4
}

fn default_batch_size() -> usize {
    12
}

fn default_timeout_secs() -> u64 {
    60
}

/// Build `ffmpeg` CLI arguments to extract a 16kHz mono 16-bit PCM WAV track for Whisper.
pub fn extract_audio_cmd(input_media: &Path, output_wav: &Path) -> Vec<String> {
    extract_audio_cmd_with_stream(input_media, output_wav, None)
}

/// Build `ffmpeg` CLI arguments for 16kHz mono WAV extraction with an optional audio stream index.
pub fn extract_audio_cmd_with_stream(
    input_media: &Path,
    output_wav: &Path,
    audio_stream_index: Option<usize>,
) -> Vec<String> {
    let mut args = vec![
        "-y".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-i".to_string(),
        input_media.to_string_lossy().into_owned(),
    ];

    if let Some(stream_idx) = audio_stream_index {
        args.push("-map".to_string());
        args.push(format!("0:a:{stream_idx}"));
    }

    args.extend([
        "-vn".to_string(),
        "-sn".to_string(),
        "-dn".to_string(),
        "-ar".to_string(),
        "16000".to_string(),
        "-ac".to_string(),
        "1".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        output_wav.to_string_lossy().into_owned(),
    ]);
    args
}

/// Build `whisper-cli` arguments when using `WhisperBackend::WhisperCppCli`.
pub fn build_whisper_cli_args(
    backend: &WhisperBackend,
    wav_path: &Path,
    output_prefix: &Path,
    language: Option<&str>,
) -> Option<Vec<String>> {
    match backend {
        WhisperBackend::WhisperCppCli {
            model_path,
            use_cuda,
            ..
        } => {
            let mut args = vec![
                "-m".to_string(),
                model_path.to_string_lossy().into_owned(),
                "-f".to_string(),
                wav_path.to_string_lossy().into_owned(),
                "-osrt".to_string(),
                "-of".to_string(),
                output_prefix.to_string_lossy().into_owned(),
            ];
            if let Some(lang) = language.map(str::trim).filter(|s| !s.is_empty()) {
                args.push("-l".to_string());
                args.push(lang.to_string());
            }
            if !*use_cuda {
                args.push("-ng".to_string());
            }
            Some(args)
        }
        WhisperBackend::WhisperHttpServer { .. } => None,
    }
}

/// Parse an SRT subtitle document into structured [`SubtitleCue`] records.
pub fn parse_srt(input: &str) -> Result<Vec<SubtitleCue>, AiSubtitleError> {
    let cleaned = input.strip_prefix('\u{feff}').unwrap_or(input);
    let normalized = cleaned.replace("\r\n", "\n").replace('\r', "\n");

    let mut cues = Vec::new();
    for raw_block in normalized.split("\n\n") {
        let lines: Vec<&str> = raw_block
            .lines()
            .map(str::trim_end)
            .filter(|line| !line.trim().is_empty())
            .collect();

        if lines.is_empty() {
            continue;
        }

        let (time_line_idx, (start_ms, end_ms)) = if let Some(pair) = parse_srt_time_range(lines[0])
        {
            (0usize, pair)
        } else if lines.len() >= 2 {
            if let Some(pair) = parse_srt_time_range(lines[1]) {
                (1usize, pair)
            } else {
                return Err(AiSubtitleError::InvalidSrt(format!(
                    "expected SRT timestamp range, found `{}`",
                    lines[1]
                )));
            }
        } else {
            return Err(AiSubtitleError::InvalidSrt(format!(
                "incomplete SRT cue block `{}`",
                lines[0]
            )));
        };

        if end_ms < start_ms {
            return Err(AiSubtitleError::InvalidSrt(format!(
                "end timestamp ({end_ms}ms) precedes start timestamp ({start_ms}ms)"
            )));
        }

        let text_lines = &lines[time_line_idx + 1..];
        let original = text_lines.join("\n").trim().to_string();
        if original.is_empty() {
            continue;
        }

        cues.push(SubtitleCue {
            start_ms,
            end_ms,
            original,
            translated: None,
        });
    }

    Ok(cues)
}

fn parse_srt_time_range(line: &str) -> Option<(u64, u64)> {
    let (left, right) = line.split_once("-->")?;
    let start = parse_srt_timestamp(left.trim())?;
    let end_token = right.split_whitespace().next()?;
    let end = parse_srt_timestamp(end_token)?;
    Some((start, end))
}

fn parse_srt_timestamp(ts: &str) -> Option<u64> {
    let (hms, ms_str) = ts.split_once(',').or_else(|| ts.split_once('.'))?;
    let mut parts = hms.split(':');
    let hours: u64 = parts.next()?.parse().ok()?;
    let minutes: u64 = parts.next()?.parse().ok()?;
    let seconds: u64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || minutes >= 60 || seconds >= 60 {
        return None;
    }

    let ms_digits = ms_str.trim();
    if ms_digits.is_empty() || ms_digits.len() > 3 || !ms_digits.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let ms_val: u64 = ms_digits.parse().ok()?;
    let ms = match ms_digits.len() {
        1 => ms_val * 100,
        2 => ms_val * 10,
        3 => ms_val,
        _ => return None,
    };

    Some(hours * 3_600_000 + minutes * 60_000 + seconds * 1_000 + ms)
}

/// Format milliseconds into exact ASS timestamp format `H:MM:SS.cc`.
pub fn format_ass_timestamp(ms: u64) -> String {
    let total_cs = ms / 10;
    let cs = total_cs % 100;
    let total_secs = total_cs / 100;
    let secs = total_secs % 60;
    let total_mins = total_secs / 60;
    let mins = total_mins % 60;
    let hours = total_mins / 60;
    format!("{hours}:{mins:02}:{secs:02}.{cs:02}")
}

/// Escape raw cue text for ASS `Dialogue` lines.
fn escape_ass_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('{', "｛")
        .replace('}', "｝")
        .replace('\n', r"\N")
}

/// Render OLED-styled bilingual `.ass` subtitles.
///
/// Uses a glare-free soft off-white sans-serif primary style for translated Chinese lines,
/// subtle muted silver for original lines, and pure `#000000` outline/shadow suited for OLED displays.
pub fn render_bilingual_ass(cues: &[SubtitleCue], title: Option<&str>) -> String {
    let script_title = title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("KuroPlay AI Bilingual Subtitles");

    let mut out = String::with_capacity(1024 + cues.len() * 128);
    out.push_str("[Script Info]\n");
    out.push_str(&format!("Title: {script_title}\n"));
    out.push_str("ScriptType: v4.00+\n");
    out.push_str("WrapStyle: 0\n");
    out.push_str("ScaledBorderAndShadow: yes\n");
    out.push_str("YCbCr Matrix: TV.709\n");
    out.push_str("PlayResX: 1920\n");
    out.push_str("PlayResY: 1080\n\n");

    out.push_str("[V4+ Styles]\n");
    out.push_str(
        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n",
    );
    // Primary: crisp sans-serif Chinese subtitle, OLED-friendly off-white (#F2F2F2 -> &H00F2F2F2),
    // pure #000000 outline (&H00000000) and soft black shadow (&H90000000).
    out.push_str(
        "Style: Primary,Microsoft YaHei UI,60,&H00F2F2F2,&H000000FF,&H00000000,&H90000000,0,0,0,0,100,100,0.5,0,1,2.2,1.2,2,64,64,46,1\n",
    );
    // Secondary: subtle original subtitle, muted silver (&H00B8C0CC) with #000000 crisp outline.
    out.push_str(
        "Style: Secondary,Segoe UI,38,&H00B8C0CC,&H000000FF,&H00000000,&H90000000,0,0,0,0,100,100,0.3,0,1,1.6,0.8,2,64,64,22,1\n\n",
    );

    out.push_str("[Events]\n");
    out.push_str(
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
    );

    for cue in cues {
        let start = format_ass_timestamp(cue.start_ms);
        let end = format_ass_timestamp(cue.end_ms);
        let original = escape_ass_text(cue.original.trim());

        let body = match cue
            .translated
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        {
            Some(tr) => {
                let translated = escape_ass_text(tr);
                format!(r"{translated}\N{{\rSecondary}}{original}")
            }
            None => original,
        };

        out.push_str(&format!(
            "Dialogue: 0,{start},{end},Primary,,0,0,0,,{body}\n"
        ));
    }

    out
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest<'a> {
    model: &'a str,
    temperature: f32,
    messages: Vec<ChatMessage>,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

/// Translate subtitle cues in batches using an OpenAI-compatible chat completions API.
///
/// Any per-batch network, HTTP, or response-parsing failure degrades gracefully: a warning is
/// emitted and affected cues keep `translated = None` while preserving `original`.
pub async fn translate_cues_with_llm(
    cues: &[SubtitleCue],
    config: &LlmTranslatorConfig,
) -> Result<Vec<SubtitleCue>, AiSubtitleError> {
    let mut output = cues.to_vec();
    if output.is_empty() || !config.enabled || config.endpoint.trim().is_empty() {
        return Ok(output);
    }

    let timeout = Duration::from_secs(config.timeout_secs.max(5));
    let client = reqwest::Client::builder().timeout(timeout).build()?;
    let batch_size = config.batch_size.max(1);

    let mut offset = 0usize;
    while offset < output.len() {
        let end = (offset + batch_size).min(output.len());
        let context_start = offset.saturating_sub(config.context_window_lines);
        let context_slice = &output[context_start..offset];
        let batch_slice = &output[offset..end];

        match translate_batch(&client, config, context_slice, batch_slice).await {
            Ok(translations) => {
                for (cue, translated) in output[offset..end].iter_mut().zip(translations) {
                    let trimmed = translated.trim();
                    if !trimmed.is_empty() {
                        cue.translated = Some(trimmed.to_string());
                    }
                }
            }
            Err(err) => {
                warn!(
                    offset,
                    batch_len = batch_slice.len(),
                    endpoint = %config.endpoint,
                    error = %err,
                    "LLM subtitle translation batch failed; falling back to untranslated cues"
                );
            }
        }

        offset = end;
    }

    Ok(output)
}

async fn translate_batch(
    client: &reqwest::Client,
    config: &LlmTranslatorConfig,
    context_cues: &[SubtitleCue],
    batch_cues: &[SubtitleCue],
) -> Result<Vec<String>, String> {
    let system_prompt = format!(
        "You are a professional subtitle translator. Translate each subtitle line naturally into {}. \
         Keep lines concise for on-screen readability, preserve tone and speaker context, and return ONLY \
         a valid JSON array of {} strings matching the exact order of input lines.",
        config.target_lang,
        batch_cues.len()
    );

    let mut user_prompt = String::new();
    if !context_cues.is_empty() {
        user_prompt.push_str("Previous context (do NOT include in output):\n");
        for ctx in context_cues {
            user_prompt.push_str("- ");
            user_prompt.push_str(&ctx.original.replace('\n', " "));
            if let Some(tr) = &ctx.translated {
                user_prompt.push_str(" => ");
                user_prompt.push_str(&tr.replace('\n', " "));
            }
            user_prompt.push('\n');
        }
        user_prompt.push('\n');
    }

    let inputs: Vec<&str> = batch_cues.iter().map(|c| c.original.as_str()).collect();
    let payload_json =
        serde_json::to_string_pretty(&inputs).map_err(|e| format!("serialize batch: {e}"))?;
    user_prompt.push_str("Translate these subtitle lines into a JSON string array:\n");
    user_prompt.push_str(&payload_json);

    let request_body = ChatCompletionRequest {
        model: &config.model,
        temperature: 0.2,
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: system_prompt,
            },
            ChatMessage {
                role: "user".to_string(),
                content: user_prompt,
            },
        ],
    };

    let mut req = client.post(&config.endpoint).json(&request_body);
    if let Some(key) = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("HTTP send failed: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(format!("HTTP {status}: {body}"));
    }

    let parsed: ChatCompletionResponse = resp
        .json()
        .await
        .map_err(|e| format!("decode chat completions JSON: {e}"))?;
    let content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .ok_or_else(|| "empty choices in chat completion response".to_string())?;

    parse_llm_translation_response(&content, batch_cues.len())
}

fn parse_llm_translation_response(content: &str, expected: usize) -> Result<Vec<String>, String> {
    let trimmed = strip_markdown_code_fence(content.trim());

    if let Ok(arr) = serde_json::from_str::<Vec<String>>(trimmed) {
        if !arr.is_empty() {
            return Ok(arr);
        }
    }

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
        if let Some(arr) = val
            .get("translations")
            .and_then(|v| v.as_array())
            .or_else(|| val.get("lines").and_then(|v| v.as_array()))
        {
            let strings: Vec<String> = arr
                .iter()
                .filter_map(|item| item.as_str().map(ToString::to_string))
                .collect();
            if !strings.is_empty() {
                return Ok(strings);
            }
        }
    }

    if let (Some(start), Some(end)) = (trimmed.find('['), trimmed.rfind(']')) {
        if end > start {
            if let Ok(arr) = serde_json::from_str::<Vec<String>>(&trimmed[start..=end]) {
                if !arr.is_empty() {
                    return Ok(arr);
                }
            }
        }
    }

    // Fallback: numbered or plain lines matching expected count.
    let lines: Vec<String> = trimmed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(strip_line_prefix)
        .collect();
    if lines.len() == expected {
        return Ok(lines);
    }

    Err(format!(
        "could not parse {expected} translations from LLM response"
    ))
}

fn strip_markdown_code_fence(text: &str) -> &str {
    let stripped = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```JSON"))
        .or_else(|| text.strip_prefix("```"))
        .unwrap_or(text);
    stripped.strip_suffix("```").unwrap_or(stripped).trim()
}

fn strip_line_prefix(line: &str) -> String {
    let s = line.trim();
    if let Some(rest) = s.strip_prefix('[') {
        if let Some((num, tail)) = rest.split_once(']') {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                return tail.trim().to_string();
            }
        }
    }
    if let Some((num, tail)) = s.split_once(". ") {
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            return tail.trim().to_string();
        }
    }
    s.to_string()
}

/// Run `ffmpeg` to extract 16kHz mono WAV audio from a media file.
pub async fn run_ffmpeg_extract_audio(
    ffmpeg_bin: &Path,
    input_media: &Path,
    output_wav: &Path,
) -> Result<(), AiSubtitleError> {
    let args = extract_audio_cmd(input_media, output_wav);
    debug!(program = %ffmpeg_bin.display(), ?args, "running ffmpeg audio extraction");

    let output = Command::new(ffmpeg_bin).args(&args).output().await?;
    if !output.status.success() {
        return Err(AiSubtitleError::ProcessFailed {
            program: ffmpeg_bin.to_string_lossy().into_owned(),
            status: output.status.code().unwrap_or(-1),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(())
}

/// Transcribe a 16kHz mono WAV file using either `whisper-cli` or a Whisper HTTP server.
pub async fn transcribe_with_whisper(
    backend: &WhisperBackend,
    wav_path: &Path,
    work_dir: &Path,
    language: Option<&str>,
) -> Result<Vec<SubtitleCue>, AiSubtitleError> {
    match backend {
        WhisperBackend::WhisperCppCli { bin_path, .. } => {
            let output_prefix = work_dir.join("kuro_whisper_out");
            let args = build_whisper_cli_args(backend, wav_path, &output_prefix, language)
                .ok_or_else(|| {
                    AiSubtitleError::Config("failed to build whisper-cli arguments".to_string())
                })?;

            debug!(program = %bin_path.display(), ?args, "running whisper-cli");
            let output = Command::new(bin_path).args(&args).output().await?;
            if !output.status.success() {
                return Err(AiSubtitleError::ProcessFailed {
                    program: bin_path.to_string_lossy().into_owned(),
                    status: output.status.code().unwrap_or(-1),
                    stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
                });
            }

            let srt_path = output_prefix.with_extension("srt");
            let srt_content = tokio::fs::read_to_string(&srt_path).await?;
            let _ = tokio::fs::remove_file(&srt_path).await;
            parse_srt(&srt_content)
        }
        WhisperBackend::WhisperHttpServer { endpoint } => {
            if endpoint.trim().is_empty() {
                return Err(AiSubtitleError::Config(
                    "Whisper HTTP server endpoint is empty".to_string(),
                ));
            }
            let wav_bytes = tokio::fs::read(wav_path).await?;
            let boundary = "----KuroPlayWhisperBoundary7MA4YWxkTrZu0gW";
            let mut body = Vec::with_capacity(wav_bytes.len() + 512);
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"audio.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
                )
                .as_bytes(),
            );
            body.extend_from_slice(&wav_bytes);
            body.extend_from_slice(b"\r\n");
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"response_format\"\r\n\r\nsrt\r\n"
                )
                .as_bytes(),
            );
            if let Some(lang) = language
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "auto")
            {
                body.extend_from_slice(
                    format!(
                        "--{boundary}\r\nContent-Disposition: form-data; name=\"language\"\r\n\r\n{lang}\r\n"
                    )
                    .as_bytes(),
                );
            }
            body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

            let client = reqwest::Client::builder()
                .timeout(Duration::from_secs(300))
                .build()?;
            let resp = client
                .post(endpoint)
                .header(
                    reqwest::header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .body(body)
                .send()
                .await?;

            if !resp.status().is_success() {
                let status = resp.status().as_u16() as i32;
                let stderr = resp.text().await.unwrap_or_default();
                return Err(AiSubtitleError::ProcessFailed {
                    program: endpoint.clone(),
                    status,
                    stderr,
                });
            }

            let text = resp.text().await?;
            parse_srt(&text)
        }
    }
}

/// End-to-end local AI subtitle generation pipeline:
/// `ffmpeg` audio extraction -> Whisper transcription -> optional LLM translation -> bilingual `.ass`.
pub async fn generate_bilingual_subtitle_file(
    media_path: &Path,
    output_ass: &Path,
    config: &AiSubtitleConfig,
) -> Result<AiSubtitleResult, AiSubtitleError> {
    let ffmpeg_bin = config
        .ffmpeg_path
        .clone()
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let work_dir = std::env::temp_dir().join("kuroplay-ai-sub");
    tokio::fs::create_dir_all(&work_dir).await?;

    let wav_path = work_dir.join(format!("extract_{}.wav", std::process::id()));

    run_ffmpeg_extract_audio(&ffmpeg_bin, media_path, &wav_path).await?;
    let transcribe_res = transcribe_with_whisper(
        &config.whisper,
        &wav_path,
        &work_dir,
        config.source_lang.as_deref(),
    )
    .await;
    let _ = tokio::fs::remove_file(&wav_path).await;
    let cues = transcribe_res?;

    let final_cues = if config.bilingual && config.translator.enabled {
        translate_cues_with_llm(&cues, &config.translator).await?
    } else {
        cues
    };

    let translated_count = final_cues
        .iter()
        .filter(|c| {
            c.translated
                .as_deref()
                .map(str::trim)
                .is_some_and(|t| !t.is_empty())
        })
        .count();
    let fallback_used =
        config.bilingual && config.translator.enabled && translated_count < final_cues.len();

    let title = media_path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(|s| format!("{s} (KuroPlay AI Bilingual)"));
    let ass_content = render_bilingual_ass(&final_cues, title.as_deref());

    if let Some(parent) = output_ass.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }
    tokio::fs::write(output_ass, ass_content).await?;

    Ok(AiSubtitleResult {
        output_path: output_ass.to_path_buf(),
        cue_count: final_cues.len(),
        translated_count,
        fallback_used,
    })
}
