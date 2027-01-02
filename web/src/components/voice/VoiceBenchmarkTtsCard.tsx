import { GaugeIcon, PlayIcon, SparklesIcon, Trash2Icon, Volume2Icon, ZapIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import type { Messages } from "../../i18n";
import { VoiceTtsStudioCard } from "./VoiceTtsStudioCard";
import {
  voiceApi,
  type BenchmarkReport,
  type SttAccelerator,
  type TtsEngineKind,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";

export function VoiceBenchmarkTtsCard({
  status,
  form,
  setField,
  msg,
  de,
  mode = "both",
  onRefresh,
}: {
  status: VoiceStatus;
  form: VoiceSettings;
  setField: <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => void;
  msg: Messages;
  de: boolean;
  mode?: "both" | "benchmark" | "tts";
  onRefresh: () => void;
}) {
  const showBench = mode === "both" || mode === "benchmark";
  const showTts = mode === "both" || mode === "tts";
  const [bench, setBench] = useState<BenchmarkReport | null>(status.last_benchmark ?? null);
  const [ttsSubTab, setTtsSubTab] = useState<"engine" | "studio">("engine");
  const [running, setRunning] = useState(false);
  const [applyingTurbo, setApplyingTurbo] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const defaultTestText = de
    ? "Das Licht im Wohnzimmer ist eingeschaltet."
    : "The living room light is now turned on.";
  const [testText, setTestText] = useState(defaultTestText);
  const [testTextEdited, setTestTextEdited] = useState(false);
  const [lastPlayInfo, setLastPlayInfo] = useState<string | null>(null);
  const activeAudioRef = useRef<{ audio: HTMLAudioElement; url: string } | null>(null);

  useEffect(() => {
    if (status.last_benchmark) setBench(status.last_benchmark);
  }, [status.last_benchmark]);

  useEffect(() => {
    if (!testTextEdited) setTestText(defaultTestText);
  }, [defaultTestText, testTextEdited]);

  useEffect(() => {
    return () => {
      if (activeAudioRef.current) {
        activeAudioRef.current.audio.pause();
        URL.revokeObjectURL(activeAudioRef.current.url);
        activeAudioRef.current = null;
      }
    };
  }, []);

  const runBench = async (apply: boolean) => {
    setRunning(true);
    try {
      const report = await voiceApi.runBenchmark({
        run_stt: true,
        run_tts: true,
        run_llm: true,
        apply,
        language: form.default_language || "de",
      });
      setBench(report);
      toast.success(
        apply
          ? de
            ? "Auto-Benchmark abgeschlossen & schnellste Engines aktiviert"
            : "Auto-benchmark complete & fastest engines selected"
          : de
            ? "Hardware-Benchmark abgeschlossen"
            : "Hardware benchmark complete",
      );
      if (apply) onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setRunning(false);
    }
  };

  const activateTurbo = async () => {
    setApplyingTurbo(true);
    try {
      const res = await voiceApi.applyTurboPreset(true);
      const llmNote = res.llm_model ? ` · LLM ${res.llm_model}` : "";
      toast.success(
        de
          ? `Turbo-Preset aktiv (~${res.estimated_pipeline_ms} ms): EOS ${res.breakdown.eos_ms}ms · STT ~${res.breakdown.stt_ms}ms · TTS ~${res.breakdown.tts_ttfb_ms}ms${llmNote}`
          : `Turbo Preset active (~${res.estimated_pipeline_ms} ms): EOS ${res.breakdown.eos_ms}ms · STT ~${res.breakdown.stt_ms}ms · TTS ~${res.breakdown.tts_ttfb_ms}ms${llmNote}`,
      );
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setApplyingTurbo(false);
    }
  };

  const testSpeak = async () => {
    if (!testText.trim()) return;
    setSpeaking(true);
    try {
      const res = await voiceApi.synthesizeTts({
        text: testText.trim(),
        engine: form.tts_engine || "auto",
        model: form.tts_model || undefined,
        voice: form.tts_voice || undefined,
        language: form.default_language || "de",
        speed: form.tts_speed ?? 1.05,
        accelerator: form.tts_accelerator || "auto",
      });
      setLastPlayInfo(`${res.engine} (${res.voice || form.tts_voice || "auto"}) · TTFB ${res.ttfbMs}ms · Total ${res.totalMs}ms · cache=${res.cache}`);
      if (activeAudioRef.current) {
        activeAudioRef.current.audio.pause();
        URL.revokeObjectURL(activeAudioRef.current.url);
        activeAudioRef.current = null;
      }
      const url = URL.createObjectURL(res.blob);
      const audio = new Audio(url);
      const cleanup = () => {
        URL.revokeObjectURL(url);
        if (activeAudioRef.current?.url === url) activeAudioRef.current = null;
      };
      audio.onended = cleanup;
      audio.onerror = cleanup;
      activeAudioRef.current = { audio, url };
      try {
        await audio.play();
      } catch (playErr) {
        cleanup();
        throw playErr;
      }
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSpeaking(false);
    }
  };

  const ttsStatus = status.tts;
  const maxSttMs = Math.max(1, ...(bench?.stt_candidates.filter((c) => c.ok).map((c) => c.warm_ms) ?? [1]));
  const maxTtsMs = Math.max(1, ...(bench?.tts_candidates.filter((c) => c.ok).map((c) => c.total_ms) ?? [1]));
  const maxLlmMs = Math.max(1, ...(bench?.llm_candidates?.filter((c) => c.ok).map((c) => c.total_ms) ?? [1]));
  const cacheUsedMb = ((ttsStatus?.cache_bytes ?? 0) / 1_048_576).toFixed(1);
  const cacheMaxEntries = form.tts_cache_max_entries ?? ttsStatus?.cache_max_entries ?? 128;
  const cacheMaxMb = form.tts_cache_max_mb ?? ttsStatus?.cache_max_mb ?? 32;
  const cacheTtlS = form.tts_cache_ttl_s ?? ttsStatus?.cache_ttl_s ?? 0;
  const eosMs =
    bench?.recommendation.recommended_eos === "turbo"
      ? 140
      : bench?.recommendation.recommended_eos === "ultrafast"
        ? 220
        : bench?.recommendation.recommended_eos === "fast"
          ? 350
          : 550;
  const sttMs = bench?.recommendation.stt_warm_ms ?? 45;
  const ttsTtfbMs = bench?.recommendation.tts_ttfb_ms ?? 16;
  const nluMs = 8;
  const pipeTotal = Math.max(1, eosMs + sttMs + nluMs + ttsTtfbMs);
  const devColor = (dev: string) =>
    dev === "gpu"
      ? "border-cyan-500/40 bg-cyan-500/10 text-cyan-300"
      : dev === "npu"
        ? "border-amber-500/40 bg-amber-500/10 text-amber-300"
        : dev === "hybrid"
          ? "border-violet-500/40 bg-violet-500/10 text-violet-300"
          : "border-emerald-500/40 bg-emerald-500/10 text-emerald-300";

  const resolvedTtsEngine =
    form.tts_engine && form.tts_engine !== "auto"
      ? form.tts_engine
      : ((ttsStatus?.active_engine as TtsEngineKind) || "neutts_mini");
  const engineStandardVoices = (ttsStatus?.standard_voices ?? []).filter((v) => v.engine === resolvedTtsEngine);
  const savedVoices = ttsStatus?.saved_voices ?? [];
  const fmtRtf = (v: number) => (Number.isFinite(v) ? v.toFixed(3) : "0.000");
  const modePill = (m: string) => (m === "audiocpp_live" ? "live" : m === "local_onnx" ? "onnx" : "http");

  return (
    <div className="flex flex-col gap-4">
      <div className={`grid grid-cols-1 gap-4 ${showBench && showTts ? "lg:grid-cols-2" : ""}`}>
      {/* Auto-Benchmark & Auto-Select (CPU / GPU / NPU / Hybrid · STT + TTS + LLM) */}
      {showBench ? (
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <GaugeIcon className="size-4 text-primary" />
                {msg.voiceBenchTitle}
              </CardTitle>
              <CardDescription>{msg.voiceBenchDesc}</CardDescription>
            </div>
            {bench ? (
              <Badge variant="outline" className="mono text-[11px] border-emerald-500/40 bg-emerald-500/10 text-emerald-300">
                <ZapIcon className="size-3 mr-1" />~{bench.recommendation.estimated_voice_pipeline_ms} ms
              </Badge>
            ) : null}
          </div>
        </CardHeader>
        <CardContent className="flex flex-col gap-3 text-xs">
          <div className="flex flex-wrap gap-2">
            <Button type="button" size="sm" variant="outline" disabled={running || applyingTurbo} onClick={() => void runBench(false)}>
              <GaugeIcon className="size-3.5" />
              {running ? msg.voiceBenchRunning : msg.voiceBenchRun}
            </Button>
            <Button type="button" size="sm" variant="outline" disabled={running || applyingTurbo} onClick={() => void runBench(true)}>
              <SparklesIcon className="size-3.5" />
              {msg.voiceBenchAutoSelect}
            </Button>
            <Button
              type="button"
              size="sm"
              disabled={running || applyingTurbo}
              onClick={() => void activateTurbo()}
              className="bg-amber-500 text-zinc-950 hover:bg-amber-400"
            >
              <ZapIcon className="size-3.5" />
              {applyingTurbo ? msg.voiceTurboApplying : msg.voiceTurboPreset}
            </Button>
          </div>

          {bench ? (
            <div className="flex flex-col gap-3">
              {/* End-to-End Voice Latency Waterfall */}
              <div className="rounded-xl border border-primary/30 bg-gradient-to-br from-primary/10 via-background/80 to-emerald-500/5 p-3 flex flex-col gap-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-semibold text-foreground">{msg.voiceBenchRec}</span>
                  <span className="mono text-[11px] text-emerald-300 font-semibold">
                    EOS {eosMs}ms · STT {sttMs}ms · NLU {nluMs}ms · TTS {ttsTtfbMs}ms
                  </span>
                </div>
                <div className="flex h-2 w-full overflow-hidden rounded-full bg-muted/40">
                  <div className="bg-amber-400/85" style={{ width: `${(eosMs / pipeTotal) * 100}%` }} />
                  <div className="bg-emerald-400" style={{ width: `${(sttMs / pipeTotal) * 100}%` }} />
                  <div className="bg-primary" style={{ width: `${Math.max(3, (nluMs / pipeTotal) * 100)}%` }} />
                  <div className="bg-cyan-400" style={{ width: `${Math.max(4, (ttsTtfbMs / pipeTotal) * 100)}%` }} />
                </div>
                <span className="text-[11px] text-muted-foreground leading-snug">
                  <strong className="text-foreground">STT:</strong> {bench.recommendation.stt_reason}
                </span>
                <span className="text-[11px] text-muted-foreground leading-snug">
                  <strong className="text-foreground">TTS:</strong> {bench.recommendation.tts_reason}
                </span>
                {bench.recommendation.llm_reason ? (
                  <span className="text-[11px] text-muted-foreground leading-snug">
                    <strong className="text-foreground">LLM:</strong> {bench.recommendation.llm_reason}
                  </span>
                ) : null}
              </div>

              {bench.stt_candidates.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <span className="font-medium text-muted-foreground">STT ({bench.stt_candidates.length})</span>
                  {bench.stt_candidates.slice(0, 5).map((c, idx) => {
                    const winner = idx === 0 && c.ok;
                    const pct = c.ok ? Math.max(8, Math.min(100, Math.round((c.warm_ms / maxSttMs) * 100))) : 0;
                    return (
                      <div
                        key={c.id}
                        className={`flex flex-col gap-1 rounded-lg border px-2.5 py-2 transition ${
                          winner ? "border-emerald-500/45 bg-emerald-500/10" : "border-border/60 bg-background/60"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <div className="flex items-center gap-1.5 min-w-0">
                            {winner ? <SparklesIcon className="size-3.5 text-emerald-400 shrink-0" /> : null}
                            <span className="truncate font-medium text-foreground">{c.model}</span>
                            <Badge variant="outline" className={`mono h-4 px-1.5 text-[10px] ${devColor(c.device_class)}`}>
                              {c.device_class.toUpperCase()}
                            </Badge>
                            <span className="mono text-[10px] text-muted-foreground">{modePill(c.mode)}</span>
                          </div>
                          <span className="mono text-[11px] shrink-0 font-medium">
                            {c.ok
                              ? `${c.warm_ms} ms · ${c.quality_score ?? 100}% · RTF ${fmtRtf(c.rtf)}`
                              : "—"}
                          </span>
                        </div>
                        {c.ok ? (
                          <div className="h-1 w-full overflow-hidden rounded-full bg-muted/40">
                            <div
                              className={winner ? "h-full bg-emerald-400" : "h-full bg-muted-foreground/50"}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        ) : null}
                      </div>
                    );
                  })}
                </div>
              ) : null}

              {bench.tts_candidates.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <span className="font-medium text-muted-foreground">TTS ({bench.tts_candidates.length})</span>
                  {bench.tts_candidates.slice(0, 5).map((c, idx) => {
                    const winner = idx === 0 && c.ok;
                    const pct = c.ok ? Math.max(6, Math.min(100, Math.round((c.total_ms / maxTtsMs) * 100))) : 0;
                    return (
                      <div
                        key={c.id}
                        className={`flex flex-col gap-1 rounded-lg border px-2.5 py-2 transition ${
                          winner ? "border-cyan-500/45 bg-cyan-500/10" : "border-border/60 bg-background/60"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <div className="flex items-center gap-1.5 min-w-0">
                            {winner ? <ZapIcon className="size-3.5 text-cyan-400 shrink-0" /> : null}
                            <span className="truncate font-medium text-foreground">
                              {c.model} <span className="text-muted-foreground">({c.voice})</span>
                            </span>
                            <Badge variant="outline" className={`mono h-4 px-1.5 text-[10px] ${devColor(c.device_class)}`}>
                              {c.device_class.toUpperCase()}
                            </Badge>
                          </div>
                          <span className="mono text-[11px] shrink-0 font-medium">
                            {c.ok ? `TTFB ${c.ttfb_ms} ms · ${c.total_ms} ms` : "Error"}
                          </span>
                        </div>
                        {c.ok ? (
                          <div className="h-1 w-full overflow-hidden rounded-full bg-muted/40">
                            <div
                              className={winner ? "h-full bg-cyan-400" : "h-full bg-muted-foreground/50"}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        ) : null}
                      </div>
                    );
                  })}
                </div>
              ) : null}

              {bench.llm_candidates && bench.llm_candidates.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <span className="font-medium text-muted-foreground">
                    {de ? "LLM Refinement" : "LLM Refinement"} ({bench.llm_candidates.length})
                  </span>
                  {bench.llm_candidates.slice(0, 6).map((c, idx) => {
                    const winner = idx === 0 && c.ok;
                    const pct = c.ok ? Math.max(8, Math.min(100, Math.round((c.total_ms / maxLlmMs) * 100))) : 0;
                    return (
                      <div
                        key={c.id}
                        className={`flex flex-col gap-1 rounded-lg border px-2.5 py-2 transition ${
                          winner ? "border-primary/50 bg-primary/10" : "border-border/60 bg-background/60"
                        }`}
                      >
                        <div className="flex items-center justify-between gap-2">
                          <div className="flex items-center gap-1.5 min-w-0">
                            {winner ? <SparklesIcon className="size-3.5 text-primary shrink-0" /> : null}
                            <span className="truncate font-medium text-foreground">{c.model}</span>
                            <Badge variant="outline" className={`mono h-4 px-1.5 text-[10px] ${devColor(c.device_class)}`}>
                              {c.device_class.toUpperCase()}
                            </Badge>
                            {c.backend ? <span className="mono text-[10px] text-muted-foreground">{c.backend}</span> : null}
                          </div>
                          <span className="mono text-[11px] shrink-0 font-medium">
                            {c.ok
                              ? `TTFT ${c.ttft_ms} ms · ${(Number.isFinite(c.tok_per_s) ? c.tok_per_s : 0).toFixed(1)} tok/s`
                              : c.error ? "—" : "Error"}
                          </span>
                        </div>
                        {c.ok ? (
                          <div className="h-1 w-full overflow-hidden rounded-full bg-muted/40">
                            <div
                              className={winner ? "h-full bg-primary" : "h-full bg-muted-foreground/50"}
                              style={{ width: `${pct}%` }}
                            />
                          </div>
                        ) : null}
                      </div>
                    );
                  })}
                </div>
              ) : null}
            </div>
          ) : (
            <p className="text-[11px] text-muted-foreground m-0">{msg.voiceBenchEmpty}</p>
          )}
        </CardContent>
      </Card>
      ) : null}

      {/* Unified Rust TTS Inference Engine + Configurable Answer LRU Cache & Voice Studio Tabs */}
      {showTts && !showBench ? (
        <div className="klar-segmented" role="tablist" aria-label={de ? "TTS Bereiche" : "TTS sections"}>
          <button
            type="button"
            role="tab"
            aria-selected={ttsSubTab === "engine"}
            className={ttsSubTab === "engine" ? "is-active" : ""}
            onClick={() => setTtsSubTab("engine")}
          >
            <Volume2Icon className="size-3.5" />
            {de ? "Engine & Antwort-Cache" : "Engine & Answer Cache"}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={ttsSubTab === "studio"}
            className={ttsSubTab === "studio" ? "is-active" : ""}
            onClick={() => setTtsSubTab("studio")}
          >
            <SparklesIcon className="size-3.5" />
            {de ? "Stimmen-Studio & Klonen" : "Voice Studio & Cloning"}
          </button>
        </div>
      ) : null}

      {showTts && (showBench || ttsSubTab === "engine") ? (
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <Volume2Icon className="size-4 text-primary" />
                {msg.voiceTtsTitle}
              </CardTitle>
              <CardDescription>{msg.voiceTtsDesc}</CardDescription>
            </div>
            {ttsStatus ? (
              <Badge variant="outline" className="mono text-[11px]">
                {ttsStatus.active_engine} · {ttsStatus.cache_hits} hits
              </Badge>
            ) : null}
          </div>
        </CardHeader>
        <CardContent className="flex flex-col gap-3 text-xs">
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{msg.voiceTtsEngine}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={form.tts_engine || "auto"}
                onChange={(e) => setField("tts_engine", e.target.value as TtsEngineKind)}
              >
                <option value="auto">Auto (fastest verified)</option>
                <option value="neutts_mini">NeuTTS-Mini (Streaming · Voice Cloning)</option>
                <option value="ming_tts">MingTTS (ming-tts / ming3-audio)</option>
                <option value="kokoro">Kokoro 82M ONNX (In-Process Rust)</option>
                <option value="piper">Piper VITS ONNX (In-Process CPU · DE/EN)</option>
                <option value="picotts">PicoTTS SVOX (Offline · Ultra-Light)</option>
                <option value="qwentts">QwenTTS / Qwen3-TTS (Cloning + Voice Design)</option>
                <option value="supertonic">Supertonic 3 (31 Languages · Streaming)</option>
                <option value="pocket_tts">PocketTTS 100M (CPU Streaming · Cloning)</option>
              </select>
            </label>
            <label className="voice-field flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{msg.voiceTtsAccel}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={form.tts_accelerator || "auto"}
                onChange={(e) => setField("tts_accelerator", e.target.value as SttAccelerator)}
              >
                <option value="auto">Auto</option>
                <option value="gpu">GPU</option>
                <option value="npu">NPU</option>
                <option value="hybrid">Hybrid</option>
                <option value="cpu">CPU</option>
              </select>
            </label>
          </div>

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-voice" className="text-muted-foreground font-medium">
                {msg.voiceTtsVoice}
              </label>
              <select
                id="voice-tts-voice"
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={form.tts_voice ?? "lena"}
                onChange={(e) => setField("tts_voice", e.target.value)}
              >
                {savedVoices.length > 0 ? (
                  <optgroup label={msg.voiceTtsTabSaved}>
                    {savedVoices.map((sv) => (
                      <option key={`saved:${sv.id}`} value={`saved:${sv.id}`}>
                        ★ {sv.name} ({sv.kind})
                      </option>
                    ))}
                  </optgroup>
                ) : null}
                <optgroup label={msg.voiceTtsTabStandard}>
                  {engineStandardVoices.map((v) => (
                    <option key={v.id} value={v.id}>
                      {v.label}
                    </option>
                  ))}
                  {form.tts_voice &&
                  !form.tts_voice.startsWith("saved:") &&
                  !engineStandardVoices.some((v) => v.id === form.tts_voice) ? (
                    <option value={form.tts_voice}>{form.tts_voice}</option>
                  ) : null}
                </optgroup>
              </select>
            </div>
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-model" className="text-muted-foreground font-medium">
                {msg.voiceTtsModel}
              </label>
              <Input
                id="voice-tts-model"
                value={form.tts_model ?? "neutts-mini"}
                onChange={(e) => setField("tts_model", e.target.value)}
                placeholder="neutts-mini / piper / qwentts / supertonic"
              />
            </div>
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-speed" className="text-muted-foreground font-medium">
                {msg.voiceTtsSpeed}
              </label>
              <Input
                id="voice-tts-speed"
                type="number"
                step="0.05"
                min="0.5"
                max="2.0"
                value={Math.round((form.tts_speed ?? 1.05) * 100) / 100}
                onChange={(e) => setField("tts_speed", Math.max(0.5, Math.min(2.0, Number(e.target.value) || 1.0)))}
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-upstream-url" className="text-muted-foreground font-medium">
                audio.cpp / TTS Endpoint URL
              </label>
              <Input
                id="voice-tts-upstream-url"
                value={form.tts_upstream_url ?? "http://127.0.0.1:8092/v1"}
                onChange={(e) => setField("tts_upstream_url", e.target.value)}
              />
            </div>
            <div className="voice-field flex flex-col gap-1">
              <label htmlFor="voice-tts-qwen-url" className="text-muted-foreground font-medium">
                QwenTTS URL (optional)
              </label>
              <Input
                id="voice-tts-qwen-url"
                value={form.tts_qwen_url ?? ""}
                onChange={(e) => setField("tts_qwen_url", e.target.value)}
                placeholder="http://127.0.0.1:8093/v1"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <div
              data-checked={(form.tts_streaming ?? true) ? "true" : "false"}
              className="klar-toggle-card flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2"
            >
              <label htmlFor="voice-tts-streaming" className="cursor-pointer">
                {msg.voiceTtsStreaming}
              </label>
              <Switch
                id="voice-tts-streaming"
                checked={form.tts_streaming ?? true}
                onCheckedChange={(v) => setField("tts_streaming", v)}
              />
            </div>
            <div
              data-checked={(form.tts_cache_enabled ?? true) ? "true" : "false"}
              className="klar-toggle-card flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2"
            >
              <label htmlFor="voice-tts-cache" className="cursor-pointer">
                {msg.voiceTtsCache}
              </label>
              <Switch
                id="voice-tts-cache"
                checked={form.tts_cache_enabled ?? true}
                onCheckedChange={(v) => setField("tts_cache_enabled", v)}
              />
            </div>
          </div>

          {/* Configurable Answer LRU Cache Settings (Max Entries, RAM Budget, TTL, Live Hit Rate & Clear) */}
          {(form.tts_cache_enabled ?? true) ? (
            <div className="flex flex-col gap-2.5 rounded-xl border border-border/60 bg-muted/15 p-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-semibold text-foreground">
                  {de ? "Antwort-LRU-Cache Einstellungen" : "Answer LRU Cache Configuration"}
                </span>
                <div className="flex flex-wrap items-center gap-1.5">
                  <Badge variant="outline" className="mono text-[10.5px]">
                    {ttsStatus?.cache_entries ?? 0} / {cacheMaxEntries} {de ? "Einträge" : "entries"} · {cacheUsedMb} / {cacheMaxMb} MB
                  </Badge>
                  <Badge variant="outline" className="mono text-[10.5px] border-emerald-500/40 bg-emerald-500/10 text-emerald-300">
                    {(ttsStatus?.cache_hit_rate ?? 0).toFixed(1)}% {de ? "Treffer" : "hit"}
                  </Badge>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                <div className="voice-field flex flex-col gap-1">
                  <label htmlFor="voice-tts-cache-entries" className="text-muted-foreground font-medium">
                    {de ? "Max. Antworten" : "Max entries"}
                  </label>
                  <Input
                    id="voice-tts-cache-entries"
                    type="number"
                    min="16"
                    max="2048"
                    step="16"
                    value={cacheMaxEntries}
                    onChange={(e) =>
                      setField("tts_cache_max_entries", Math.max(16, Math.min(2048, Math.trunc(Number(e.target.value) || 128))))
                    }
                  />
                  <div className="flex flex-wrap gap-1">
                    {[64, 128, 256, 512].map((n) => (
                      <button
                        key={n}
                        type="button"
                        onClick={() => setField("tts_cache_max_entries", n)}
                        className={`mono rounded border px-1.5 py-0.5 text-[10px] transition ${
                          cacheMaxEntries === n
                            ? "border-primary bg-primary/15 text-primary font-semibold"
                            : "border-border/50 text-muted-foreground hover:text-foreground"
                        }`}
                      >
                        {n}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="voice-field flex flex-col gap-1">
                  <label htmlFor="voice-tts-cache-mb" className="text-muted-foreground font-medium">
                    {de ? "RAM-Limit (MB)" : "RAM budget (MB)"}
                  </label>
                  <Input
                    id="voice-tts-cache-mb"
                    type="number"
                    min="4"
                    max="512"
                    step="4"
                    value={cacheMaxMb}
                    onChange={(e) =>
                      setField("tts_cache_max_mb", Math.max(4, Math.min(512, Math.trunc(Number(e.target.value) || 32))))
                    }
                  />
                  <div className="flex flex-wrap gap-1">
                    {[16, 32, 64, 128].map((mb) => (
                      <button
                        key={mb}
                        type="button"
                        onClick={() => setField("tts_cache_max_mb", mb)}
                        className={`mono rounded border px-1.5 py-0.5 text-[10px] transition ${
                          cacheMaxMb === mb
                            ? "border-primary bg-primary/15 text-primary font-semibold"
                            : "border-border/50 text-muted-foreground hover:text-foreground"
                        }`}
                      >
                        {mb}M
                      </button>
                    ))}
                  </div>
                </div>

                <div className="voice-field flex flex-col gap-1">
                  <label htmlFor="voice-tts-cache-ttl" className="text-muted-foreground font-medium">
                    {de ? "Lebensdauer (TTL)" : "Expiry (TTL)"}
                  </label>
                  <select
                    id="voice-tts-cache-ttl"
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={String(cacheTtlS)}
                    onChange={(e) => setField("tts_cache_ttl_s", Math.max(0, Math.trunc(Number(e.target.value) || 0)))}
                  >
                    <option value="0">{de ? "Unbegrenzt (LRU)" : "Unlimited (LRU)"}</option>
                    <option value="900">{de ? "15 Minuten" : "15 minutes"}</option>
                    <option value="3600">{de ? "1 Stunde" : "1 hour"}</option>
                    <option value="86400">{de ? "24 Stunden" : "24 hours"}</option>
                    <option value="604800">{de ? "7 Tage" : "7 days"}</option>
                  </select>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    className="h-6 text-[10.5px] mt-0.5"
                    onClick={() =>
                      void voiceApi
                        .clearTtsCache()
                        .then(() => {
                          toast.success(de ? "Antwort-Cache geleert" : "Answer cache cleared");
                          onRefresh();
                        })
                        .catch((err) => toast.error(err instanceof Error ? err.message : String(err)))
                    }
                  >
                    <Trash2Icon className="size-3" />
                    {de ? "Cache leeren" : "Clear cache"}
                  </Button>
                </div>
              </div>
            </div>
          ) : null}

          <div className="flex flex-wrap items-center gap-2 border-t border-border/60 pt-2.5">
            <Input
              className="flex-1 min-w-[180px]"
              value={testText}
              onChange={(e) => {
                setTestText(e.target.value);
                setTestTextEdited(true);
              }}
              placeholder={msg.voiceTtsSpeak}
            />
            <Button type="button" size="sm" disabled={speaking} onClick={() => void testSpeak()}>
              <PlayIcon className="size-3.5" />
              {speaking ? "…" : msg.voiceTtsSpeak}
            </Button>
          </div>
          {lastPlayInfo ? (
            <span className="mono text-[11px] text-cyan-300 flex items-center gap-1">
              <ZapIcon className="size-3" /> {lastPlayInfo}
            </span>
          ) : null}
        </CardContent>
      </Card>
      ) : null}
      </div>

      {showTts && (showBench || ttsSubTab === "studio") ? (
        <VoiceTtsStudioCard
          status={status}
          form={form}
          setField={setField}
          msg={msg}
          de={de}
          testText={testText}
          onRefresh={onRefresh}
          onPlayResult={setLastPlayInfo}
        />
      ) : null}
    </div>
  );
}
