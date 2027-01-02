/** Typed REST + SSE client for Klar Voice endpoints (`/api/v2/voice/...`). */

import {
  appPath,
  authHeaders,
  retentionQueryString,
  type RetentionDeleteParams,
  type VoiceHealthSummary,
} from "../../api";
import { takeSseEvents } from "../../lib/sse";

export type VoiceDownloadProgress = {
  downloading: boolean;
  stage?: "queued" | "connecting" | "downloading" | "verifying" | "done" | "error" | string;
  bytes_done: number;
  bytes_total?: number | null;
  speed_bps?: number;
  error?: string | null;
};

export type SttAccelerator = "auto" | "cpu" | "gpu" | "npu" | "hybrid";

export type HardwareCapabilities = {
  arch: string;
  os: string;
  cpu_cores: number;
  onnx_compiled: boolean;
  detected_gpu?: string | null;
  detected_gpus?: string[];
  gpu_vendors?: string[];
  detected_npu?: string | null;
  compiled_providers: string[];
  selected_mode: SttAccelerator;
  active_provider: string;
  hybrid_plan?: string | null;
  supported_modes: SttAccelerator[];
};

export type VoiceModelStatus = {
  key: string;
  filename: string;
  title: string;
  role: "vad" | "speaker" | "isolator" | "stt" | "tts" | string;
  family?: string;
  languages?: string;
  recommended?: boolean;
  license: string;
  project_url?: string;
  approx_mb: number;
  present: boolean;
  size_bytes: number;
  verified: boolean;
  downloadable: boolean;
  progress?: VoiceDownloadProgress | null;
};

export function formatBytesMb(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0.0 MB";
  return `${(bytes / 1_048_576).toFixed(1)} MB`;
}

export function formatTransferSpeed(speedBps?: number): string {
  if (!speedBps || !Number.isFinite(speedBps) || speedBps <= 0) return "";
  if (speedBps >= 1_048_576) return `${(speedBps / 1_048_576).toFixed(1)} MB/s`;
  return `${Math.round(speedBps / 1024)} KB/s`;
}

export function formatEtaSeconds(remainingBytes: number, speedBps?: number): string {
  if (!speedBps || speedBps <= 0 || remainingBytes <= 0) return "";
  const secs = Math.ceil(remainingBytes / speedBps);
  if (secs < 60) return `~${secs} s`;
  const mins = Math.floor(secs / 60);
  const rem = secs % 60;
  return `~${mins}m ${rem}s`;
}

export type RejectFeedbackMode = "off" | "sound" | "speech";
export type EosMode = "turbo" | "ultrafast" | "fast" | "default" | "relaxed";
export type TtsEngineKind =
  | "auto"
  | "kokoro"
  | "piper"
  | "picotts"
  | "neutts_mini"
  | "ming_tts"
  | "qwentts"
  | "supertonic"
  | "pocket_tts";

export type SttBenchCandidate = {
  id: string;
  mode: string;
  model: string;
  accelerator: SttAccelerator;
  provider: string;
  device_class: string;
  cold_ms: number;
  warm_ms: number;
  audio_ms: number;
  rtf: number;
  quality_score?: number;
  supports_language_pin?: boolean;
  supports_prompt_boost?: boolean;
  composite_score?: number;
  ok: boolean;
  sample_text: string;
  error?: string | null;
};

export type TtsBenchCandidate = {
  id: string;
  engine: TtsEngineKind;
  model: string;
  voice: string;
  accelerator: SttAccelerator;
  provider: string;
  device_class: string;
  streaming: boolean;
  ttfb_ms: number;
  total_ms: number;
  audio_ms: number;
  rtf: number;
  perceived_score_ms: number;
  ok: boolean;
  error?: string | null;
};

export type LlmBenchCandidate = {
  id: string;
  provider: string;
  model: string;
  title: string;
  backend?: string;
  accelerator?: SttAccelerator | null;
  engine_provider?: string;
  device_class: string;
  cold_ms: number;
  ttft_ms: number;
  total_ms: number;
  tok_per_s: number;
  cached_prefix_tokens?: number;
  ok: boolean;
  sample_reply: string;
  error?: string | null;
};

export type BenchmarkReport = {
  ran_at: number;
  cpu_cores: number;
  detected_gpu?: string | null;
  detected_npu?: string | null;
  compiled_providers: string[];
  stt_candidates: SttBenchCandidate[];
  tts_candidates: TtsBenchCandidate[];
  llm_candidates?: LlmBenchCandidate[];
  recommendation: {
    benchmark_language?: string;
    reference_phrase?: string;
    stt_id?: string | null;
    stt_mode?: string | null;
    stt_model?: string | null;
    stt_accelerator?: SttAccelerator | null;
    stt_warm_ms?: number | null;
    stt_quality_score?: number | null;
    stt_reason: string;
    tts_id?: string | null;
    tts_engine?: TtsEngineKind | null;
    tts_model?: string | null;
    tts_voice?: string | null;
    tts_accelerator?: SttAccelerator | null;
    tts_ttfb_ms?: number | null;
    tts_total_ms?: number | null;
    tts_reason: string;
    llm_id?: string | null;
    llm_provider?: string | null;
    llm_model?: string | null;
    llm_accelerator?: SttAccelerator | null;
    llm_ttft_ms?: number | null;
    llm_total_ms?: number | null;
    llm_tok_per_s?: number | null;
    llm_reason?: string;
    estimated_voice_pipeline_ms: number;
    recommended_eos: EosMode;
    applied: boolean;
  };
};

export type SttConfusionRule = {
  heard: string;
  target: string;
  language: string;
  source: string;
  confidence: number;
  hits: number;
  enabled: boolean;
  updated_at: number;
};

export type SttTrainerStatus = {
  auto_repair_enabled: boolean;
  auto_learn_enabled: boolean;
  rules_count: number;
  enabled_rules: number;
  boost_terms: string[];
  samples_count: number;
  verified_audio_s: number;
  avg_wer_before: number;
  avg_wer_after: number;
  total_repairs_applied: number;
  indexed_vocab_count: number;
  dataset_path: string;
  ready_for_finetune: boolean;
  last_auto_train_at?: number | null;
  rules: SttConfusionRule[];
};

export type TtsVoiceKind = "standard" | "cloned" | "designed";

export type SavedTtsVoice = {
  id: string;
  name: string;
  kind: TtsVoiceKind;
  engine: TtsEngineKind;
  model: string;
  language: string;
  speed: number;
  base_voice?: string | null;
  instruct?: string | null;
  reference_text?: string | null;
  reference_wav_file?: string | null;
  reference_duration_ms?: number | null;
  created_at_unix: number;
};

export type StandardVoicePreset = {
  id: string;
  label: string;
  engine: string;
  model: string;
  language: string;
  gender: string;
  style: string;
  streaming: boolean;
  available: boolean;
  from_server: boolean;
};

export type TtsEngineCapabilities = {
  engine: string;
  model: string;
  supports_standard_voices: boolean;
  supports_voice_cloning: boolean;
  supports_voice_design: boolean;
  supports_streaming: boolean;
  supports_speed: boolean;
};

export type TtsVoicesResponse = {
  active_engine: TtsEngineKind;
  resolved_engine: string;
  active_model: string;
  active_voice: string;
  standard_voices: StandardVoicePreset[];
  saved_voices: SavedTtsVoice[];
  capabilities: TtsEngineCapabilities[];
  upstream_models: string[];
};

export type SaveTtsVoicePayload = {
  id?: string;
  name: string;
  kind: TtsVoiceKind;
  engine: string;
  model?: string;
  language?: string;
  speed?: number;
  base_voice?: string;
  instruct?: string;
  reference_text?: string;
  reference_audio_base64?: string;
  session_id?: string;
  activate?: boolean;
};

export type TtsStatusSummary = {
  active_engine: string;
  kokoro_local_available: boolean;
  kokoro_voices: string[];
  cache_entries: number;
  cache_max_entries?: number;
  cache_max_mb?: number;
  cache_ttl_s?: number;
  cache_bytes?: number;
  cache_hit_rate?: number;
  cache_hits: number;
  cache_misses: number;
  last_ttfb_ms: number;
  last_total_ms: number;
  voices: Array<{ id: string; engine: string; model: string; language: string; streaming: boolean; available: boolean }>;
  standard_voices?: StandardVoicePreset[];
  saved_voices?: SavedTtsVoice[];
  capabilities?: TtsEngineCapabilities[];
};

export type AsrBoostVerifyReport = {
  language: string;
  prompt: string;
  estimated_tokens: number;
  max_tokens: number;
  term_count: number;
  dropped: number;
  learned_terms_injected: number;
  command_vocab_pool: number;
  noise_leaks: string[];
};

export type VoiceSettings = {
  speaker_model: "auto" | "accurate" | "light" | string;
  recognition_threshold_accurate: number;
  recognition_threshold_light: number;
  other_voice_threshold_accurate: number;
  other_voice_threshold_light: number;
  finished_speaking: EosMode;
  take_short_answers: boolean;
  trailing_silence_s: number;
  spectral_denoise: boolean;
  voice_isolation: boolean;
  max_session_s: number;
  max_stored_sessions: number;
  session_retention_days: number;
  publish_ha_sensors: boolean;
  reject_feedback?: RejectFeedbackMode;
  authz_reject_feedback?: RejectFeedbackMode;
  reject_sound_url?: string;
  auto_asr_boost: boolean;
  ha_url: string;
  ha_token: string;
  ha_token_set?: boolean;
  stt_upstream_mode: "local_onnx" | "openai_http" | "audiocpp_live" | "wyoming" | "ha_stt";
  local_stt_model?: string;
  stt_accelerator?: SttAccelerator;
  stt_upstream_url: string;
  stt_upstream_model: string;
  stt_upstream_api_key: string;
  stt_upstream_api_key_set?: boolean;
  stt_upstream_wyoming_host: string;
  stt_upstream_wyoming_port: number;
  stt_upstream_ha_entity?: string;
  stt_prompt: string;
  stt_prompt_file: string;
  default_language: string;
  auto_stt_repair?: boolean;
  asr_boost_full_commands?: boolean;
  tts_engine?: TtsEngineKind;
  tts_accelerator?: SttAccelerator;
  llm_accelerator?: SttAccelerator;
  tts_upstream_url?: string;
  tts_qwen_url?: string;
  tts_qwen_model?: string;
  tts_kokoro_dir?: string;
  tts_model?: string;
  tts_voice?: string;
  tts_api_key?: string;
  tts_api_key_set?: boolean;
  tts_speed?: number;
  tts_streaming?: boolean;
  tts_cache_enabled?: boolean;
  tts_cache_max_entries?: number;
  tts_cache_max_mb?: number;
  tts_cache_ttl_s?: number;
};

export type HaEntityRef = { entity_id: string; name: string; state: string };

export type HaDiscovery = {
  connected: boolean;
  ha_url?: string | null;
  persons: HaEntityRef[];
  calendars: HaEntityRef[];
  todos: HaEntityRef[];
  media_players: HaEntityRef[];
  lights?: HaEntityRef[];
  stt_entities?: HaEntityRef[];
  last_error?: string | null;
};

export type RecognizedSpeaker = {
  id?: string | null;
  name?: string | null;
  color?: string | null;
  person_entity?: string | null;
  score?: number | null;
  margin?: number | null;
  method?: string | null;
};

export type RecentSpeaker = {
  speaker: RecognizedSpeaker;
  satellite_id: string;
  satellite_name: string;
  recorded_at_unix: number;
};

export type VoiceStatus = {
  health: VoiceHealthSummary;
  settings: VoiceSettings;
  ha: HaDiscovery;
  models: VoiceModelStatus[];
  hardware?: HardwareCapabilities;
  local_stt_ready?: boolean;
  tts?: TtsStatusSummary;
  stt_trainer?: SttTrainerStatus;
  last_benchmark?: BenchmarkReport | null;
  people_count: number;
  sessions_count: number;
  recent_speaker?: RecentSpeaker | null;
  voxlock_model?: string | null;
  voxlock_last_rtf?: number | null;
};

export type PersonThings = {
  person_entity?: string | null;
  calendar?: string | null;
  todo_list?: string | null;
  playlist?: string | null;
};

export type VoiceSampleMeta = {
  id: string;
  filename: string;
  source: string;
  speech_s: number;
  created_at: number;
};

export type PersonPreferences = {
  personality?: string | null;
  extra_prompt?: string | null;
  tts_voice?: string | null;
  language?: string | null;
  led_effect?: string | null;
};

export type PersonSummary = {
  id: string;
  name: string;
  color: string;
  things: PersonThings;
  prefs?: PersonPreferences;
  sample_count: number;
  total_speech_s: number;
  has_voice: boolean;
  samples: VoiceSampleMeta[];
  created_at: number;
};

export type AccessPolicy = "anyone" | "enrolled" | "people" | "groups";

export type SatelliteView = {
  entity_id: string;
  name: string;
  area?: string | null;
  voice_match_enabled: boolean;
  policy: AccessPolicy;
  allowed_people: string[];
  allowed_groups?: string[];
  trimming_enabled: boolean;
  denoise_enabled: boolean;
  isolation_enabled: boolean;
  agc_enabled?: boolean;
  chime_cut_ms: number;
  eos_override?: EosMode | null;
  recognition_threshold_override?: number | null;
  other_voice_threshold_override?: number | null;
  reject_feedback_override?: RejectFeedbackMode | null;
  led_entity?: string | null;
  led_indicator_enabled?: boolean;
  led_effect?: string;
  state: string;
  listening_since?: number | null;
  last_seen_at?: number | null;
  last_speaker?: RecognizedSpeaker | null;
  last_transcript?: string | null;
  enrolling_person_id?: string | null;
};

export type TimelineEvent = {
  t: number;
  kind: string;
  score?: number | null;
  person_id?: string | null;
  person_name?: string | null;
  detail?: string | null;
};

export type VoiceMatchSummary = {
  audio_s: number;
  speech_s: number;
  trimmed_speech_s: number;
  other_voice_removed_s: number;
  speaker?: RecognizedSpeaker | null;
  rejected: boolean;
  reject_reason?: string | null;
  end_reason?: string | null;
  checks: number;
  lowest_check?: number | null;
  model: string;
  wall_ms: number;
  post_speech_eos_ms?: number | null;
  stt_overlap_ms?: number | null;
  stt_speculative?: boolean | null;
  isolated_by_voxlock: boolean;
  isolation_ms: number;
  applied_recognition_threshold?: number | null;
  vad_segments: [number, number][];
  kept_segments: [number, number][];
  removed_segments: [number, number][];
  timeline: TimelineEvent[];
};

export type SessionRecord = {
  id: string;
  created_at: number;
  satellite_id: string;
  satellite_name: string;
  language: string;
  transcript: string;
  stt_ms: number;
  has_clean_audio: boolean;
  raw_peaks: number[];
  clean_peaks: number[];
  summary: VoiceMatchSummary;
  assigned_person_id?: string | null;
};

export type VoiceLogEntry = {
  ts?: number;
  ts_ms?: number;
  level: string;
  target?: string;
  source?: string;
  message: string;
};

export type VoiceLiveEnvelope = {
  event: string;
  ts?: number;
  ts_ms?: number;
  data: Record<string, unknown>;
};

export function formatVoiceTime(ts?: number, tsMs?: number): string {
  const ms =
    typeof tsMs === "number" && Number.isFinite(tsMs)
      ? tsMs
      : typeof ts === "number" && Number.isFinite(ts)
        ? ts > 1e12
          ? ts
          : ts * 1000
        : NaN;
  if (!Number.isFinite(ms) || ms <= 0) return "—";
  const d = new Date(ms);
  return Number.isNaN(d.getTime()) ? "—" : d.toLocaleTimeString();
}

async function jsonReq<T>(path: string, init: RequestInit = {}): Promise<T> {
  const res = await fetch(appPath(path), {
    ...init,
    headers: {
      "content-type": "application/json",
      ...authHeaders(),
      ...(init.headers || {}),
    },
  });
  const txt = await res.text();
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    try {
      const parsed = JSON.parse(txt) as { error?: string };
      if (parsed.error) msg = parsed.error;
    } catch {
      if (txt) msg = txt;
    }
    throw new Error(msg);
  }
  return (txt ? JSON.parse(txt) : {}) as T;
}

async function binReq<T>(path: string, body: Blob | ArrayBuffer | Uint8Array): Promise<T> {
  const payload: BodyInit = body instanceof Uint8Array ? new Blob([body as BlobPart]) : body;
  const res = await fetch(appPath(path), {
    method: "POST",
    body: payload,
    headers: {
      "content-type": "application/octet-stream",
      ...authHeaders(),
    },
  });
  const txt = await res.text();
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    try {
      const parsed = JSON.parse(txt) as { error?: string };
      if (parsed.error) msg = parsed.error;
    } catch {
      if (txt) msg = txt;
    }
    throw new Error(msg);
  }
  return (txt ? JSON.parse(txt) : {}) as T;
}

export const voiceApi = {
  status: () => jsonReq<VoiceStatus>("/api/v2/voice/status"),
  patchSettings: (patch: Partial<VoiceSettings>) =>
    jsonReq<VoiceSettings>("/api/v2/voice/settings", { method: "PATCH", body: JSON.stringify(patch) }),
  refreshHa: () => jsonReq<HaDiscovery>("/api/v2/voice/ha/refresh", { method: "POST", body: "{}" }),
  downloadModel: (key: string) =>
    jsonReq<{ started: boolean }>(`/api/v2/voice/models/${encodeURIComponent(key)}/download`, { method: "POST", body: "{}" }),
  downloadAllModels: () =>
    jsonReq<{ started: boolean; queued?: string[] }>("/api/v2/voice/models/download-all", { method: "POST", body: "{}" }),
  uploadModel: (key: string, file: File) =>
    binReq<{ path?: string }>(`/api/v2/voice/models/${encodeURIComponent(key)}/upload`, file),
  uploadModelWithProgress: (
    key: string,
    file: File,
    onProgress: (loaded: number, total: number) => void,
  ): Promise<{ path?: string }> =>
    new Promise((resolve, reject) => {
      const xhr = new XMLHttpRequest();
      xhr.open("POST", appPath(`/api/v2/voice/models/${encodeURIComponent(key)}/upload`));
      xhr.setRequestHeader("content-type", "application/octet-stream");
      for (const [h, v] of Object.entries(authHeaders())) {
        if (v) xhr.setRequestHeader(h, v);
      }
      xhr.upload.onprogress = (ev) => {
        onProgress(ev.loaded, ev.lengthComputable && ev.total > 0 ? ev.total : file.size);
      };
      xhr.onload = () => {
        if (xhr.status >= 200 && xhr.status < 300) {
          try {
            resolve((xhr.responseText ? JSON.parse(xhr.responseText) : {}) as { path?: string });
          } catch {
            resolve({});
          }
        } else {
          let msg = `${xhr.status} ${xhr.statusText}`;
          try {
            const parsed = JSON.parse(xhr.responseText) as { error?: string };
            if (parsed.error) msg = parsed.error;
          } catch {
            if (xhr.responseText) msg = xhr.responseText;
          }
          reject(new Error(msg));
        }
      };
      xhr.onerror = () => reject(new Error("Upload network error"));
      xhr.send(file);
    }),
  deleteModel: (key: string) =>
    jsonReq<{ deleted: string }>(`/api/v2/voice/models/${encodeURIComponent(key)}`, { method: "DELETE" }),

  people: async () => (await jsonReq<{ people: PersonSummary[] }>("/api/v2/voice/people")).people,
  addPerson: (name: string, color?: string, things?: PersonThings, prefs?: PersonPreferences) =>
    jsonReq<PersonSummary>("/api/v2/voice/people", { method: "POST", body: JSON.stringify({ name, color, things, prefs }) }),
  patchPerson: (id: string, patch: { name?: string; color?: string; things?: PersonThings; prefs?: PersonPreferences }) =>
    jsonReq<PersonSummary>(`/api/v2/voice/people/${encodeURIComponent(id)}`, { method: "PATCH", body: JSON.stringify(patch) }),
  deletePerson: (id: string) =>
    jsonReq<{ deleted: string }>(`/api/v2/voice/people/${encodeURIComponent(id)}`, { method: "DELETE" }),
  uploadSample: (personId: string, file: File) =>
    binReq<VoiceSampleMeta>(`/api/v2/voice/people/${encodeURIComponent(personId)}/samples`, file),
  deleteSample: (personId: string, sampleId: string) =>
    jsonReq<{ deleted: string }>(
      `/api/v2/voice/people/${encodeURIComponent(personId)}/samples/${encodeURIComponent(sampleId)}`,
      { method: "DELETE" },
    ),
  sampleAudioUrl: (personId: string, sampleId: string) =>
    appPath(`/api/v2/voice/people/${encodeURIComponent(personId)}/samples/${encodeURIComponent(sampleId)}/audio`),

  passage: (language: string) =>
    jsonReq<{ language: string; sentences: string[] }>(`/api/v2/voice/enroll/passage?language=${encodeURIComponent(language)}`),
  startBrowserEnroll: (personId: string, language: string, target_s = 14) =>
    jsonReq<{ sentence_index: number; sentence_text: string; target_s: number }>(
      `/api/v2/voice/people/${encodeURIComponent(personId)}/enroll/start`,
      { method: "POST", body: JSON.stringify({ language, target_s }) },
    ),
  feedBrowserEnroll: (personId: string, pcm16: Uint8Array) =>
    binReq<{ events: Array<Record<string, unknown>> }>(
      `/api/v2/voice/people/${encodeURIComponent(personId)}/enroll/chunk`,
      pcm16,
    ),
  finishBrowserEnroll: (personId: string, save = true) =>
    jsonReq<{ saved: boolean; sample?: VoiceSampleMeta }>(
      `/api/v2/voice/people/${encodeURIComponent(personId)}/enroll/finish`,
      { method: "POST", body: JSON.stringify({ save }) },
    ),

  satellites: async () => (await jsonReq<{ satellites: SatelliteView[] }>("/api/v2/voice/satellites")).satellites,
  patchSatellite: (entityId: string, patch: Partial<SatelliteView>) =>
    jsonReq<SatelliteView>(`/api/v2/voice/satellites/${encodeURIComponent(entityId)}`, {
      method: "PATCH",
      body: JSON.stringify(patch),
    }),
  deleteSatellite: (entityId: string) =>
    jsonReq<{ deleted: string }>(`/api/v2/voice/satellites/${encodeURIComponent(entityId)}`, {
      method: "DELETE",
    }),
  testSatelliteFeedback: (entityId: string, kind: "voice_match" | "authz" = "voice_match", mode?: RejectFeedbackMode) =>
    jsonReq<{ ok: boolean; satellite_id: string; kind: string; mode: RejectFeedbackMode }>(
      `/api/v2/voice/satellites/${encodeURIComponent(entityId)}/test-feedback`,
      { method: "POST", body: JSON.stringify({ kind, mode }) },
    ),
  testSatelliteLed: (entityId: string, body: { led_entity?: string; color?: string; effect?: string } = {}) =>
    jsonReq<{ ok: boolean; satellite_id: string; led_entity: string; color: string; effect: string }>(
      `/api/v2/voice/satellites/${encodeURIComponent(entityId)}/test-led`,
      { method: "POST", body: JSON.stringify(body) },
    ),
  soundUrl: (name: "reject.wav" | "authz_denied.wav") => appPath(`/api/v2/voice/sounds/${name}`),
  startSatEnroll: (entityId: string, person_id: string, language: string, target_s = 14, trigger_prompt = true) =>
    jsonReq<{ active: boolean; sentence_text: string; prompt_error?: string | null }>(
      `/api/v2/voice/satellites/${encodeURIComponent(entityId)}/enroll/start`,
      { method: "POST", body: JSON.stringify({ person_id, language, target_s, trigger_prompt }) },
    ),
  promptSatEnroll: (entityId: string) =>
    jsonReq<{ ok: boolean }>(`/api/v2/voice/satellites/${encodeURIComponent(entityId)}/enroll/prompt`, {
      method: "POST",
      body: "{}",
    }),
  stopSatEnroll: (entityId: string, save: boolean) =>
    jsonReq<{ stopped: boolean; saved: boolean; sample?: VoiceSampleMeta }>(
      `/api/v2/voice/satellites/${encodeURIComponent(entityId)}/enroll/stop`,
      { method: "POST", body: JSON.stringify({ save }) },
    ),

  sessions: async (limit = 200) =>
    (await jsonReq<{ sessions: SessionRecord[] }>(`/api/v2/voice/sessions?limit=${limit}`)).sessions,
  deleteSession: (id: string) =>
    jsonReq<{ deleted: string }>(`/api/v2/voice/sessions/${encodeURIComponent(id)}`, { method: "DELETE" }),
  deleteSessions: (params: RetentionDeleteParams) =>
    jsonReq<{ deleted: number; remaining: number }>(`/api/v2/voice/sessions${retentionQueryString(params)}`, {
      method: "DELETE",
    }),
  sessionAudioUrl: (id: string, variant: "raw" | "clean") =>
    appPath(`/api/v2/voice/sessions/${encodeURIComponent(id)}/audio?variant=${variant}`),
  /**
   * Resolves a playable audio URL that works under direct token-authenticated LAN origins
   * (where `<audio src>` cannot send `x-klar-token`). Returns `null` when no auth header is
   * needed so the caller can use the direct streaming URL with zero extra fetch overhead.
   */
  fetchAuthorizedAudioUrl: async (url: string, signal?: AbortSignal): Promise<string | null> => {
    const headers = authHeaders();
    if (Object.keys(headers).length === 0) return null;
    const res = await fetch(url, { headers, signal });
    if (!res.ok) throw new Error(`Audio ${res.status}`);
    const blob = await res.blob();
    return URL.createObjectURL(blob);
  },
  assignSession: (id: string, person_id: string, use_clean = true) =>
    jsonReq<{ assigned: boolean; sample: VoiceSampleMeta }>(
      `/api/v2/voice/sessions/${encodeURIComponent(id)}/assign`,
      { method: "POST", body: JSON.stringify({ person_id, use_clean }) },
    ),
  replaySession: (
    id: string,
    body: {
      recognition_threshold?: number;
      other_voice_threshold?: number;
      trimming_enabled?: boolean;
      denoise_enabled?: boolean;
      policy?: AccessPolicy;
      take_short_answers?: boolean;
      chime_cut_ms?: number;
    },
  ) =>
    jsonReq<{ summary: VoiceMatchSummary }>(`/api/v2/voice/sessions/${encodeURIComponent(id)}/replay`, {
      method: "POST",
      body: JSON.stringify(body),
    }),

  logs: async (limit = 100) => (await jsonReq<{ logs: VoiceLogEntry[] }>(`/api/v2/voice/logs?limit=${limit}`)).logs,

  runBenchmark: (opts: { run_stt?: boolean; run_tts?: boolean; run_llm?: boolean; apply?: boolean; language?: string } = {}) =>
    jsonReq<BenchmarkReport>("/api/v2/voice/benchmark", { method: "POST", body: JSON.stringify(opts) }),
  applyTurboPreset: (apply = true) =>
    jsonReq<{
      applied: boolean;
      estimated_pipeline_ms: number;
      breakdown: { eos_ms: number; stt_ms: number; nlu_ms: number; tts_ttfb_ms: number; llm_refine_ms?: number | null };
      stt_reason: string;
      tts_reason: string;
      llm_model?: string | null;
      llm_reason?: string;
      settings: VoiceSettings;
    }>("/api/v2/voice/presets/turbo", { method: "POST", body: JSON.stringify({ apply }) }),
  sttTrainerStatus: () => jsonReq<SttTrainerStatus>("/api/v2/voice/stt-trainer"),
  runSttAutoTrain: () =>
    jsonReq<{ report: Record<string, number>; status: SttTrainerStatus }>("/api/v2/voice/stt-trainer/auto-train", {
      method: "POST",
      body: "{}",
    }),
  addSttRule: (heard: string, target: string, language?: string) =>
    jsonReq<{ rule: SttConfusionRule }>("/api/v2/voice/stt-trainer/rules", {
      method: "POST",
      body: JSON.stringify({ heard, target, language }),
    }),
  deleteSttRule: (heard: string) =>
    jsonReq<{ deleted: boolean }>(`/api/v2/voice/stt-trainer/rules/${encodeURIComponent(heard)}`, { method: "DELETE" }),
  verifyAsrBoost: (language?: string) =>
    jsonReq<AsrBoostVerifyReport>(
      `/api/v2/voice/asr-boost/verify${language ? `?language=${encodeURIComponent(language)}` : ""}`,
    ),
  clearTtsCache: () => jsonReq<{ cleared: boolean }>("/api/v2/voice/tts/cache/clear", { method: "POST", body: "{}" }),
  ttsVoices: () => jsonReq<TtsVoicesResponse>("/api/v2/voice/tts/voices"),
  saveTtsVoice: (payload: SaveTtsVoicePayload) =>
    jsonReq<{ voice: SavedTtsVoice; activated: boolean; saved_voices: SavedTtsVoice[] }>("/api/v2/voice/tts/voices", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  activateTtsVoice: (id: string) =>
    jsonReq<{
      activated: boolean;
      voice: SavedTtsVoice;
      settings: { tts_engine: TtsEngineKind; tts_model: string; tts_voice: string; tts_speed: number };
    }>(`/api/v2/voice/tts/voices/${encodeURIComponent(id)}/activate`, { method: "POST", body: "{}" }),
  exportTtsVoice: (id: string) =>
    jsonReq<Record<string, unknown>>(`/api/v2/voice/tts/voices/${encodeURIComponent(id)}/export`),
  deleteTtsVoice: (id: string) =>
    jsonReq<{ deleted: boolean; id: string; saved_voices: SavedTtsVoice[] }>(
      `/api/v2/voice/tts/voices/${encodeURIComponent(id)}`,
      { method: "DELETE" },
    ),
  synthesizeTts: async (body: {
    text: string;
    engine?: TtsEngineKind;
    model?: string;
    voice?: string;
    saved_voice_id?: string;
    language?: string;
    speed?: number;
    accelerator?: SttAccelerator;
    bypass_cache?: boolean;
    instruct?: string;
    reference_audio_base64?: string;
    reference_text?: string;
    session_id?: string;
  }): Promise<{ blob: Blob; engine: string; model: string; voice: string; ttfbMs: number; totalMs: number; cache: string }> => {
    const res = await fetch(appPath("/api/v2/voice/tts/synthesize"), {
      method: "POST",
      headers: { "content-type": "application/json", ...authHeaders() },
      body: JSON.stringify(body),
    });
    if (!res.ok) {
      const txt = await res.text();
      let msg = txt || `TTS HTTP ${res.status}`;
      try {
        const parsed = JSON.parse(txt) as { error?: string };
        if (parsed.error) msg = parsed.error;
      } catch {
        // raw text
      }
      throw new Error(msg);
    }
    const blob = await res.blob();
    return {
      blob,
      engine: res.headers.get("x-klar-tts-engine") || "tts",
      model: res.headers.get("x-klar-tts-model") || "",
      voice: res.headers.get("x-klar-tts-voice") || "",
      ttfbMs: Number(res.headers.get("x-klar-tts-ttfb-ms") || 0),
      totalMs: Number(res.headers.get("x-klar-tts-total-ms") || 0),
      cache: res.headers.get("x-klar-tts-cache") || "miss",
    };
  },

  subscribeLive: async (
    onEvent: (ev: VoiceLiveEnvelope) => void,
    signal: AbortSignal,
    onOpen?: () => void,
  ): Promise<void> => {
    const res = await fetch(appPath("/api/v2/voice/live"), {
      headers: { accept: "text/event-stream", ...authHeaders() },
      signal,
    });
    if (!res.ok || !res.body) throw new Error(`Voice SSE ${res.status}`);
    onOpen?.();
    const reader = res.body.getReader();
    const dec = new TextDecoder();
    let buf = "";
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      buf += dec.decode(value, { stream: true });
      const { events, rest } = takeSseEvents(buf);
      buf = rest;
      for (const raw of events) {
        try {
          const parsed = JSON.parse(raw) as VoiceLiveEnvelope;
          if (parsed && typeof parsed.event === "string") onEvent(parsed);
        } catch {
          /* ignore keepalive or hello */
        }
      }
    }
  },
};
