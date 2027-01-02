export const LLM_PROVIDER_IDS = ["local", "openai", "anthropic", "google", "ollama", "lemonade", "llamacpp", "custom"] as const;

export type LlmProviderId = (typeof LLM_PROVIDER_IDS)[number];

export type LlmProvider = {
  id: LlmProviderId;
  url: string;
  model: string;
};

export type VoiceFastPreset = {
  id: string;
  provider: LlmProviderId;
  model: string;
  label: string;
  url?: string;
  local: boolean;
  noteDe: string;
  noteEn: string;
};

export const LLM_PROVIDERS: LlmProvider[] = [
  { id: "local", url: "local://klar-rust", model: "qwen3-0.6b-q4" },
  { id: "openai", url: "https://api.openai.com/v1", model: "gpt-4o-mini" },
  { id: "anthropic", url: "https://api.anthropic.com/v1", model: "claude-haiku-4-5" },
  { id: "google", url: "https://generativelanguage.googleapis.com/v1beta/openai/", model: "gemini-2.5-flash" },
  { id: "ollama", url: "http://localhost:11434/v1", model: "gemma3:4b" },
  { id: "lemonade", url: "http://127.0.0.1:13305/api/v1", model: "" },
  { id: "llamacpp", url: "http://127.0.0.1:8080/v1", model: "" },
  { id: "custom", url: "", model: "" },
];

/** Curated fast, no-thinking voice models per provider (built-in Rust GGUF/ONNX + local + cloud). */
export const VOICE_FAST_PRESETS: VoiceFastPreset[] = [
  {
    id: "local-qwen3-06b-gguf",
    provider: "local",
    model: "qwen3-0.6b-q4",
    url: "local://klar-rust",
    label: "Qwen3 0.6B (Rust GGUF)",
    local: true,
    noteDe: "Eingebaut · CPU 45+ tok/s · KV-Prefix-Cache · 378 MB",
    noteEn: "Built-in · CPU 45+ tok/s · KV prefix cache · 378 MB",
  },
  {
    id: "local-qwen25-05b-gguf",
    provider: "local",
    model: "qwen2.5-0.5b-q4",
    url: "local://klar-rust",
    label: "Qwen2.5 0.5B (Rust GGUF)",
    local: true,
    noteDe: "Eingebaut · Ultraschnell für DE/EN Refinement · 469 MB",
    noteEn: "Built-in · Ultra-fast DE/EN refinement · 469 MB",
  },
  {
    id: "local-smollm2-360m-gguf",
    provider: "local",
    model: "smollm2-360m-q4",
    url: "local://klar-rust",
    label: "SmolLM2 360M (Pi / Light)",
    local: true,
    noteDe: "Eingebaut · Minimaler RAM (Pi 4) · 258 MB",
    noteEn: "Built-in · Low RAM (Pi 4) · 258 MB",
  },
  {
    id: "local-gemma4-e2b-gguf",
    provider: "local",
    model: "gemma4-e2b-q4",
    url: "local://klar-rust",
    label: "Gemma 4 E2B (Google · Rust GGUF)",
    local: true,
    noteDe: "Eingebaut · 2.3B aktiv · 140+ Sprachen · KV-Prefix-Cache · 2,96 GB",
    noteEn: "Built-in · 2.3B active · 140+ languages · KV prefix cache · 2.96 GB",
  },
  {
    id: "local-gemma4-e4b-gguf",
    provider: "local",
    model: "gemma4-e4b-q4",
    url: "local://klar-rust",
    label: "Gemma 4 E4B (Google · Rust GGUF)",
    local: true,
    noteDe: "Eingebaut · Flaggschiff-Edge · 4.5B aktiv · KV-Prefix-Cache · 4,75 GB",
    noteEn: "Built-in · Flagship edge · 4.5B active · KV prefix cache · 4.75 GB",
  },
  {
    id: "local-qwen3-06b-onnx",
    provider: "local",
    model: "qwen3-0.6b-onnx",
    url: "local://klar-rust",
    label: "Qwen3 0.6B ONNX (GPU/NPU/Hybrid)",
    local: true,
    noteDe: "Eingebaut · ROCm / CUDA / XDNA / OpenVINO / Hybrid",
    noteEn: "Built-in · ROCm / CUDA / XDNA / OpenVINO / Hybrid",
  },
  {
    id: "ollama-gemma4-e2b",
    provider: "ollama",
    model: "gemma4:e2b",
    url: "http://localhost:11434/v1",
    label: "Gemma 4 E2B",
    local: true,
    noteDe: "Lokal · Google Edge-Allrounder (2.3B aktiv, No-Think)",
    noteEn: "Local · Google edge all-rounder (2.3B active, no-think)",
  },
  {
    id: "ollama-gemma4-e4b",
    provider: "ollama",
    model: "gemma4:e4b",
    url: "http://localhost:11434/v1",
    label: "Gemma 4 E4B",
    local: true,
    noteDe: "Lokal · höchste Sprach- & Chat-Qualität (4.5B aktiv)",
    noteEn: "Local · top voice & chat quality (4.5B active)",
  },
  {
    id: "ollama-gemma3",
    provider: "ollama",
    model: "gemma3:4b",
    url: "http://localhost:11434/v1",
    label: "Gemma 3 4B",
    local: true,
    noteDe: "Lokal · sehr schnell für Sprache",
    noteEn: "Local · very fast for voice",
  },
  {
    id: "ollama-qwen3",
    provider: "ollama",
    model: "qwen3:4b",
    url: "http://localhost:11434/v1",
    label: "Qwen 3 4B (No-Think)",
    local: true,
    noteDe: "Lokal · stark in DE/EN mit think: false",
    noteEn: "Local · strong multilingual with think: false",
  },
  {
    id: "lemonade-gemma4-e2b",
    provider: "lemonade",
    model: "gemma-4-E2B-it",
    label: "Gemma 4 E2B",
    local: true,
    noteDe: "Lokal (NPU/GPU) · Google Edge 2.3B aktiv",
    noteEn: "Local (NPU/GPU) · Google edge 2.3B active",
  },
  {
    id: "lemonade-gemma4-e4b",
    provider: "lemonade",
    model: "gemma-4-E4B-it",
    label: "Gemma 4 E4B",
    local: true,
    noteDe: "Lokal (NPU/GPU) · Google Flaggschiff-Edge 4.5B",
    noteEn: "Local (NPU/GPU) · Google flagship edge 4.5B",
  },
  {
    id: "lemonade-qwen3",
    provider: "lemonade",
    model: "Qwen3-4B-Instruct",
    label: "Qwen 3 4B",
    local: true,
    noteDe: "Lokal (NPU/GPU) · No-Thinking aktiv",
    noteEn: "Local (NPU/GPU) · no-thinking active",
  },
  {
    id: "llamacpp-gemma4-e2b",
    provider: "llamacpp",
    model: "gemma-4-E2B-it",
    label: "Gemma 4 E2B",
    local: true,
    noteDe: "Lokal · Google Edge 2.3B aktiv (GGUF)",
    noteEn: "Local · Google edge 2.3B active (GGUF)",
  },
  {
    id: "llamacpp-gemma4-e4b",
    provider: "llamacpp",
    model: "gemma-4-E4B-it",
    label: "Gemma 4 E4B",
    local: true,
    noteDe: "Lokal · Google Flaggschiff-Edge 4.5B (GGUF)",
    noteEn: "Local · Google flagship edge 4.5B (GGUF)",
  },
  {
    id: "llamacpp-gemma3",
    provider: "llamacpp",
    model: "gemma-3-4b-it",
    label: "Gemma 3 4B",
    local: true,
    noteDe: "Lokal · kompakte Voice-Latenz",
    noteEn: "Local · low voice latency",
  },
  {
    id: "openai-4o-mini",
    provider: "openai",
    model: "gpt-4o-mini",
    label: "GPT-4o mini",
    local: false,
    noteDe: "Cloud · bewährter Voice-Allrounder",
    noteEn: "Cloud · proven low-latency voice default",
  },
  {
    id: "openai-5-nano",
    provider: "openai",
    model: "gpt-5-nano",
    label: "GPT-5 nano",
    local: false,
    noteDe: "Cloud · reasoning_effort: none",
    noteEn: "Cloud · reasoning_effort: none",
  },
  {
    id: "google-flash-lite",
    provider: "google",
    model: "gemini-2.5-flash-lite",
    label: "Gemini 2.5 Flash-Lite",
    local: false,
    noteDe: "Cloud · thinking_budget: 0 (ultraschnell)",
    noteEn: "Cloud · thinking_budget: 0 (ultra-fast)",
  },
  {
    id: "google-flash",
    provider: "google",
    model: "gemini-2.5-flash",
    label: "Gemini 2.5 Flash",
    local: false,
    noteDe: "Cloud · ausgewogen, thinking_budget: 0",
    noteEn: "Cloud · balanced, thinking_budget: 0",
  },
  {
    id: "anthropic-haiku",
    provider: "anthropic",
    model: "claude-haiku-4-5",
    label: "Claude Haiku 4.5",
    local: false,
    noteDe: "Cloud · schnellstes Claude-Voice-Modell",
    noteEn: "Cloud · fastest Claude voice model",
  },
];

export function voicePresetsFor(provider: LlmProviderId): VoiceFastPreset[] {
  const exact = VOICE_FAST_PRESETS.filter((p) => p.provider === provider);
  if (exact.length > 0) return exact;
  const featured = [
    "local-qwen3-06b-gguf",
    "local-gemma4-e2b-gguf",
    "local-gemma4-e4b-gguf",
    "ollama-gemma4-e2b",
    "ollama-gemma3",
    "openai-4o-mini",
  ];
  return featured
    .map((id) => VOICE_FAST_PRESETS.find((p) => p.id === id))
    .filter((p): p is VoiceFastPreset => Boolean(p));
}

export function noThinkingGuardLabel(provider: LlmProviderId): string {
  switch (provider) {
    case "local":
      return "Native Rust GGUF/ONNX · KV-Prefix-Cache + Qwen3 / Gemma 4 No-Think guard";
    case "openai":
      return "reasoning_effort: none + <think> stream guard";
    case "anthropic":
      return "thinking omitted + <think> stream guard";
    case "google":
      return "thinking_budget: 0 + reasoning_effort: none";
    case "ollama":
      return "think: false + chat_template_kwargs + <think> guard";
    case "lemonade":
    case "llamacpp":
    case "custom":
      return "chat_template_kwargs: false + <think> stream guard";
    default: {
      const _never: never = provider;
      return _never;
    }
  }
}

function norm(url: string): string {
  return url.trim().replace(/\/+$/, "").toLowerCase();
}

export function providerById(id: string): LlmProvider | undefined {
  return LLM_PROVIDERS.find((row) => row.id === id);
}

export function isProviderId(id: string | undefined): id is LlmProviderId {
  return Boolean(id && LLM_PROVIDER_IDS.includes(id as LlmProviderId));
}

export function exactProvider(url: string): LlmProviderId {
  const trimmed = norm(url);
  const hit = LLM_PROVIDERS.find((row) => row.id !== "custom" && norm(row.url) === trimmed);
  return hit?.id ?? "custom";
}

export function guessProvider(url: string): LlmProviderId {
  const exact = exactProvider(url);
  if (exact !== "custom") return exact;
  const raw = norm(url);
  if (!raw) return "custom";
  if (raw.startsWith("local://")) return "local";
  if (raw.includes("anthropic.com")) return "anthropic";
  if (raw.includes("api.openai.com")) return "openai";
  if (raw.includes("googleapis.com") || raw.includes("generativelanguage")) return "google";
  if (raw.includes("lemonade") || raw.includes(":13305") || raw.includes("/api/v1")) return "lemonade";
  if (raw.includes(":8000") && raw.endsWith("/v1")) return "lemonade";
  if (raw.includes(":8080") && raw.endsWith("/v1")) return "llamacpp";
  return "custom";
}

function baseParts(raw: string): string | undefined {
  const trimmed = raw.trim().replace(/\/+$/, "").toLowerCase();
  if (trimmed.startsWith("local://")) return trimmed;
  try {
    const url = new URL(trimmed);
    if (url.protocol !== "http:" && url.protocol !== "https:") return undefined;
    const port = url.port || (url.protocol === "https:" ? "443" : "80");
    // Like the engine: a base URL without a path means `/v1`.
    const path = url.pathname.replace(/\/+$/, "") || "/v1";
    return `${url.protocol}//${url.hostname.toLowerCase()}:${port}${path}`;
  } catch {
    return undefined;
  }
}

/**
 * Whether two base URLs name the same address: scheme, host, port and path. The engine sends the
 * stored API key to the stored address only (`LlmEndpoint::same_base`), so this decides whether an
 * edited URL still gets that key.
 */
export function sameBase(left: string, right: string): boolean {
  const a = baseParts(left);
  return a !== undefined && a === baseParts(right);
}

/**
 * The provider that goes with `url`: the saved one while the URL is still the saved address,
 * otherwise what the URL itself says.
 */
export function providerForUrl(url: string, saved: { base_url?: string; provider?: string } = {}): LlmProviderId {
  if (saved.base_url && isProviderId(saved.provider) && sameBase(url, saved.base_url)) return saved.provider;
  return guessProvider(url);
}

/** Cloud providers refuse a request without a key; local servers and unknown endpoints may run without one. */
export function needsKey(provider: LlmProviderId): boolean {
  switch (provider) {
    case "openai":
    case "anthropic":
    case "google":
      return true;
    case "local":
    case "ollama":
    case "lemonade":
    case "llamacpp":
    case "custom":
      return false;
    default: {
      const _never: never = provider;
      return _never;
    }
  }
}
