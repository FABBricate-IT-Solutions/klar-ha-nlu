import {
  CheckCircle2Icon,
  CopyIcon,
  CpuIcon,
  DownloadIcon,
  Loader2Icon,
  MicIcon,
  ServerIcon,
  SparklesIcon,
  ZapIcon,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  formatBytesMb,
  formatTransferSpeed,
  voiceApi,
  type SttAccelerator,
  type VoiceDownloadProgress,
  type VoiceStatus,
} from "../voice/voiceApi";

const ACCEL_OPTIONS: Array<{ id: SttAccelerator; label: string }> = [
  { id: "auto", label: "Auto" },
  { id: "cpu", label: "CPU" },
  { id: "gpu", label: "GPU" },
  { id: "npu", label: "NPU" },
  { id: "hybrid", label: "Hybrid" },
];

/**
 * Guided one-click Klar Voice setup embedded directly inside the Setup Wizard (Step 4).
 * Lets operators pick built-in Local ONNX STT (Whisper, Parakeet TDT v3, Cohere Transcribe)
 * or an external STT server, choose CPU/GPU/NPU/Hybrid acceleration, download models with
 * live progress, and copy the Home Assistant Wyoming STT endpoint.
 */
export function KlarVoiceSetupCard({ language, refreshNonce = 0 }: { language: string; refreshNonce?: number }) {
  const de = language.toLowerCase().startsWith("de");
  const [status, setStatus] = useState<VoiceStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [extUrl, setExtUrl] = useState("");
  const [extModel, setExtModel] = useState("");

  const refresh = useCallback(async () => {
    try {
      const st = await voiceApi.status();
      setStatus(st);
      setExtUrl((prev) => prev || st.settings.stt_upstream_url || "http://127.0.0.1:8092/v1");
      setExtModel((prev) => prev || st.settings.stt_upstream_model || "whisper-1");
    } catch {
      /* Klar Voice endpoint optional in mock/minimal tests */
    }
  }, []);

  useEffect(() => {
    let alive = true;
    void Promise.resolve().then(() => {
      if (alive) void refresh();
    });
    return () => {
      alive = false;
    };
  }, [refresh, refreshNonce]);

  useEffect(() => {
    const ctrl = new AbortController();
    let timer: number | null = null;
    const connect = () => {
      if (ctrl.signal.aborted) return;
      voiceApi
        .subscribeLive((ev) => {
          if (ev.event === "model_progress") {
            const key = typeof ev.data?.key === "string" ? ev.data.key : null;
            const prog = ev.data?.progress as VoiceDownloadProgress | undefined;
            if (key && prog) {
              setStatus((prev) =>
                prev ? { ...prev, models: prev.models.map((m) => (m.key === key ? { ...m, progress: prog } : m)) } : prev,
              );
            }
          } else if (ev.event === "model_ready" || ev.event === "model_deleted") {
            void refresh();
          }
        }, ctrl.signal)
        .catch(() => {
          if (!ctrl.signal.aborted) timer = window.setTimeout(connect, 4000);
        });
    };
    connect();
    return () => {
      if (timer !== null) window.clearTimeout(timer);
      ctrl.abort();
    };
  }, [refresh]);

  if (!status) return null;

  const isLocal = status.settings.stt_upstream_mode === "local_onnx";
  const selectedModel = status.settings.local_stt_model || "whisper-small";
  const selectedAccel: SttAccelerator = status.settings.stt_accelerator || "auto";
  const sttModels = status.models.filter((m) => m.role === "stt");
  const coreModels = status.models.filter((m) => m.role !== "stt" && m.role !== "tts" && m.role !== "llm");
  const coreMissing = coreModels.filter((m) => !m.present && m.downloadable);
  const coreReady = coreModels.filter((m) => m.present).length;
  const activeSttSpec = sttModels.find((m) => m.key === selectedModel);
  const wyomingHost = typeof window !== "undefined" ? window.location.hostname || "klar-nlu" : "klar-nlu";
  const wyomingPort = status.health.wyoming_stt_addr?.split(":").pop() || "10541";

  const patch = async (p: Parameters<typeof voiceApi.patchSettings>[0]) => {
    setBusy(true);
    try {
      await voiceApi.patchSettings(p);
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const downloadModel = async (key: string) => {
    try {
      await voiceApi.patchSettings({ stt_upstream_mode: "local_onnx", local_stt_model: key });
      await voiceApi.downloadModel(key);
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const downloadCore = async () => {
    try {
      await voiceApi.downloadAllModels();
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const copyWyoming = () => {
    const val = `${wyomingHost}:${wyomingPort}`;
    void navigator.clipboard?.writeText(val);
    toast.success(de ? `Kopiert: ${val}` : `Copied: ${val}`);
  };

  const runTurbo = async () => {
    setBusy(true);
    try {
      const res = await voiceApi.applyTurboPreset(true);
      toast.success(
        de
          ? `Turbo-Preset aktiv (~${res.estimated_pipeline_ms} ms)`
          : `Turbo Preset active (~${res.estimated_pipeline_ms} ms)`,
      );
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const runAutoBench = async () => {
    setBusy(true);
    try {
      const report = await voiceApi.runBenchmark({
        run_stt: true,
        run_tts: true,
        run_llm: true,
        apply: true,
        language: language.slice(0, 2) || "de",
      });
      toast.success(
        de
          ? `Auto-Benchmark angewendet (~${report.recommendation.estimated_voice_pipeline_ms} ms)`
          : `Auto-benchmark applied (~${report.recommendation.estimated_voice_pipeline_ms} ms)`,
      );
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex flex-col gap-3 rounded-xl border border-cyan-500/35 bg-gradient-to-br from-cyan-500/8 via-background to-primary/5 p-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <span className="inline-flex size-7 items-center justify-center rounded-lg bg-cyan-500/15 text-cyan-300">
            <MicIcon className="size-4" />
          </span>
          <div>
            <div className="text-sm font-semibold leading-tight">
              {de ? "Klar Voice — Spracherkennung & Stimmerkennung" : "Klar Voice — Speech & Speaker Engine"}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {de
                ? "Alles aus einer Hand: Lokales STT, Stimmerkennung & VoxLock direkt in Klar."
                : "All-in-one: built-in local STT, speaker match & VoxLock directly in Klar."}
            </div>
          </div>
        </div>
        <Badge
          variant="outline"
          className={
            status.health.wyoming_stt_up
              ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[10px]"
              : "text-[10px] text-muted-foreground"
          }
        >
          {status.health.wyoming_stt_up ? `Wyoming :${wyomingPort}` : "Wyoming"}
        </Badge>
      </div>

      {/* Acoustic Signal Pipeline + Auto-Detected AMD / NVIDIA / NPU Hardware Strip */}
      <div className="flex flex-col gap-1.5 rounded-lg border border-border/60 bg-background/70 px-2.5 py-2">
        <div className="flex flex-wrap items-center gap-1.5 text-[10.5px]">
          {(de
            ? ["🎙️ Satellit", "VAD", "ReDimNet2", "VoxLock", isLocal ? `STT (${selectedModel})` : "Externes STT"]
            : ["🎙️ Satellite", "VAD", "ReDimNet2", "VoxLock", isLocal ? `STT (${selectedModel})` : "External STT"]
          ).map((stage, i, arr) => (
            <span key={stage} className="inline-flex items-center gap-1">
              <span
                className={`rounded px-1.5 py-0.5 font-medium ${
                  i === arr.length - 1
                    ? "bg-primary/15 text-primary"
                    : "bg-muted/60 text-foreground/85"
                }`}
              >
                {stage}
              </span>
              {i < arr.length - 1 ? <span className="text-muted-foreground/60">→</span> : null}
            </span>
          ))}
        </div>
        {status.hardware ? (
          <div className="flex flex-wrap items-center gap-1.5 pt-0.5 text-[10px] mono">
            {(status.hardware.detected_gpus?.length ? status.hardware.detected_gpus : status.hardware.detected_gpu ? [status.hardware.detected_gpu] : []).map((gpu) => (
              <span
                key={gpu}
                className={`rounded-full border px-2 py-px ${
                  gpu.toLowerCase().includes("nvidia")
                    ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
                    : "border-rose-500/40 bg-rose-500/10 text-rose-300"
                }`}
              >
                ● {gpu}
              </span>
            ))}
            {status.hardware.detected_npu ? (
              <span className="rounded-full border border-cyan-500/40 bg-cyan-500/10 px-2 py-px text-cyan-300">
                ● {status.hardware.detected_npu}
              </span>
            ) : null}
            <span className="rounded-full border border-border/70 bg-muted/40 px-2 py-px text-muted-foreground">
              CPU · {status.hardware.cpu_cores} {de ? "Kerne" : "cores"}
            </span>
          </div>
        ) : null}
      </div>

      {/* Mode Switcher: Built-in Local STT vs External STT */}
      <div className="grid grid-cols-2 gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={() => void patch({ stt_upstream_mode: "local_onnx", default_language: language.slice(0, 2) || "de" })}
          className={`flex flex-col items-start gap-0.5 rounded-lg border p-2.5 text-left transition ${
            isLocal
              ? "border-primary bg-primary/12 text-foreground"
              : "border-border/70 bg-background/60 text-muted-foreground hover:text-foreground"
          }`}
        >
          <span className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
            <SparklesIcon className="size-3.5 text-primary" />
            {de ? "Eingebautes Lokales STT" : "Built-in Local STT"}
          </span>
          <span className="text-[11px] text-muted-foreground">
            {de ? "Whisper / Parakeet / Cohere — 1-Klick" : "Whisper / Parakeet / Cohere — 1-click"}
          </span>
        </button>

        <button
          type="button"
          disabled={busy}
          onClick={() => void patch({ stt_upstream_mode: "openai_http" })}
          className={`flex flex-col items-start gap-0.5 rounded-lg border p-2.5 text-left transition ${
            !isLocal
              ? "border-primary bg-primary/12 text-foreground"
              : "border-border/70 bg-background/60 text-muted-foreground hover:text-foreground"
          }`}
        >
          <span className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
            <ServerIcon className="size-3.5 text-cyan-400" />
            {de ? "Externer STT-Server" : "External STT Server"}
          </span>
          <span className="text-[11px] text-muted-foreground">
            {de ? "OpenAI HTTP / Wyoming / audio.cpp" : "OpenAI HTTP / Wyoming / audio.cpp"}
          </span>
        </button>
      </div>

      {/* Built-in Local STT Model Picker + 1-click Download */}
      {isLocal ? (
        <div className="flex flex-col gap-2">
          <div className="grid gap-1.5">
            {sttModels.map((m) => {
              const chosen = selectedModel === m.key;
              const prog = m.progress;
              const dl = Boolean(prog?.downloading);
              const total = prog?.bytes_total || Math.round(m.approx_mb * 1_048_576);
              const pct = total > 0 ? Math.min(100, Math.round(((prog?.bytes_done || 0) / total) * 100)) : 0;
              return (
                <div
                  key={m.key}
                  className={`flex flex-col gap-1.5 rounded-lg border px-2.5 py-2 transition ${
                    chosen ? "border-primary/60 bg-primary/8" : "border-border/60 bg-background/60"
                  }`}
                >
                  <div className="flex items-center justify-between gap-2">
                    <button
                      type="button"
                      onClick={() => void patch({ stt_upstream_mode: "local_onnx", local_stt_model: m.key })}
                      className="min-w-0 flex-1 text-left"
                    >
                      <div className="flex flex-wrap items-center gap-1.5 text-xs font-semibold">
                        <span>{m.title}</span>
                        {m.recommended ? (
                          <span className="rounded bg-amber-500/15 px-1.5 py-px text-[10px] text-amber-300">
                            {de ? "Top" : "Top"}
                          </span>
                        ) : null}
                      </div>
                      <div className="mono text-[10px] text-muted-foreground truncate">
                        {m.languages} · ~{Math.round(m.approx_mb)} MB
                      </div>
                    </button>

                    {dl ? (
                      <span className="mono flex items-center gap-1 text-[11px] text-primary shrink-0">
                        <Loader2Icon className="size-3.5 animate-spin" />
                        {pct}%
                      </span>
                    ) : m.present ? (
                      <Badge variant="outline" className="shrink-0 gap-1 border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[10px]">
                        <CheckCircle2Icon className="size-3" />
                        {de ? "Bereit" : "Ready"}
                      </Badge>
                    ) : (
                      <Button
                        type="button"
                        size="sm"
                        variant={chosen ? "default" : "outline"}
                        className="h-7 px-2.5 text-[11px] shrink-0"
                        onClick={() => void downloadModel(m.key)}
                      >
                        <DownloadIcon className="size-3" />
                        {de ? "Laden" : "Download"}
                      </Button>
                    )}
                  </div>
                  {dl && prog ? (
                    <div className="flex flex-col gap-1">
                      <div className="voice-progress-track is-slim">
                        <div className="voice-progress-fill" style={{ width: `${Math.max(4, pct)}%` }} />
                      </div>
                      <div className="flex justify-between mono text-[10px] text-muted-foreground">
                        <span>
                          {formatBytesMb(prog.bytes_done)} / {formatBytesMb(total)}
                        </span>
                        <span>{formatTransferSpeed(prog.speed_bps)}</span>
                      </div>
                    </div>
                  ) : null}
                </div>
              );
            })}
          </div>

          {/* Hardware Acceleration Pill Row */}
          <div className="flex flex-col gap-1.5 rounded-lg border border-border/60 bg-background/60 p-2.5">
            <div className="flex items-center justify-between gap-2 text-[11px]">
              <span className="flex items-center gap-1.5 font-medium text-foreground">
                <ZapIcon className="size-3.5 text-primary" />
                {de ? "Inferenz-Hardware" : "Inference hardware"}
              </span>
              {status.hardware ? (
                <span className="mono text-[10px] text-cyan-300">{status.hardware.active_provider}</span>
              ) : null}
            </div>
            <div className="grid grid-cols-5 gap-1">
              {ACCEL_OPTIONS.map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  disabled={busy}
                  onClick={() =>
                    void patch({ stt_accelerator: opt.id, tts_accelerator: opt.id, llm_accelerator: opt.id })
                  }
                  className={`rounded-md border py-1 text-[11px] font-medium transition ${
                    selectedAccel === opt.id
                      ? "border-primary bg-primary/15 text-primary"
                      : "border-border/60 bg-muted/20 text-muted-foreground hover:text-foreground"
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
            <div className="flex flex-wrap gap-1.5 pt-1">
              <Button
                type="button"
                size="sm"
                disabled={busy}
                onClick={() => void runTurbo()}
                className="h-7 px-2.5 text-[11px] bg-amber-500 text-zinc-950 hover:bg-amber-400"
              >
                <ZapIcon className="size-3" />
                {de ? "1-Klick Turbo-Preset" : "1-Click Turbo Preset"}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() => void runAutoBench()}
                className="h-7 px-2.5 text-[11px]"
              >
                <SparklesIcon className="size-3" />
                {de ? "Auto-Benchmark (STT · TTS · LLM)" : "Auto-Benchmark (STT · TTS · LLM)"}
              </Button>
            </div>
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 rounded-lg border border-border/60 bg-background/60 p-2.5">
          <div className="flex flex-col gap-1 text-[11px]">
            <label htmlFor="wizard-voice-ext-url" className="text-muted-foreground">
              STT API URL
            </label>
            <Input
              id="wizard-voice-ext-url"
              value={extUrl}
              onChange={(e) => setExtUrl(e.target.value)}
              onBlur={() => void patch({ stt_upstream_url: extUrl })}
              placeholder="http://127.0.0.1:8092/v1"
            />
          </div>
          <div className="flex flex-col gap-1 text-[11px]">
            <label htmlFor="wizard-voice-ext-model" className="text-muted-foreground">
              {de ? "Modellname" : "Model name"}
            </label>
            <Input
              id="wizard-voice-ext-model"
              value={extModel}
              onChange={(e) => setExtModel(e.target.value)}
              onBlur={() => void patch({ stt_upstream_model: extModel })}
              placeholder="whisper-1"
            />
          </div>
        </div>
      )}

      {/* Core Voice Models + Wyoming HA Quick-Connect Footer */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/50 pt-2.5 text-[11px]">
        <div className="flex items-center gap-2">
          <CpuIcon className="size-3.5 text-muted-foreground" />
          <span className="text-muted-foreground">
            {de ? `Audio-Basis: ${coreReady}/${coreModels.length}` : `Core voice: ${coreReady}/${coreModels.length}`}
          </span>
          {coreMissing.length > 0 ? (
            <Button type="button" size="sm" variant="outline" className="h-6 px-2 text-[11px]" onClick={() => void downloadCore()}>
              <DownloadIcon className="size-3" />
              {de ? "Basis laden" : "Download core"}
            </Button>
          ) : null}
        </div>
        <button
          type="button"
          onClick={copyWyoming}
          className="inline-flex items-center gap-1.5 rounded-md border border-border/70 bg-background/80 px-2 py-1 mono text-[10px] text-cyan-300 hover:border-cyan-500/50"
          title={de ? "In Home Assistant unter Wyoming hinzufügen" : "Add in Home Assistant under Wyoming"}
        >
          <span>
            HA Wyoming: {wyomingHost}:{wyomingPort}
          </span>
          <CopyIcon className="size-3" />
        </button>
      </div>

      {isLocal && activeSttSpec && !activeSttSpec.present ? (
        <p className="m-0 text-[11px] text-amber-300">
          {de
            ? `Hinweis: Klicke oben bei „${activeSttSpec.title}“ auf „Laden“, damit lokales STT sofort startet.`
            : `Tip: click "Download" on "${activeSttSpec.title}" above so local STT is ready right away.`}
        </p>
      ) : null}
    </div>
  );
}
