import {
  CheckCircle2Icon,
  CpuIcon,
  DownloadIcon,
  GaugeIcon,
  LayersIcon,
  Loader2Icon,
  PowerOffIcon,
  SparklesIcon,
  Trash2Icon,
  ZapIcon,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { api } from "../../api";
import type { LocalLlmStatus } from "../../types";
import type { LlmForm } from "../../useLlmForm";
import {
  formatBytesMb,
  formatTransferSpeed,
  voiceApi,
  type SttAccelerator,
  type VoiceDownloadProgress,
  type VoiceModelStatus,
} from "../voice/voiceApi";

const ACCEL_OPTIONS: Array<{ id: SttAccelerator; label: string; hintDe: string; hintEn: string }> = [
  { id: "auto", label: "Auto", hintDe: "Beste Hardware", hintEn: "Best device" },
  { id: "cpu", label: "CPU", hintDe: "Pure-Rust GGUF", hintEn: "Pure-Rust GGUF" },
  { id: "gpu", label: "GPU", hintDe: "ROCm/CUDA/Metal", hintEn: "ROCm/CUDA/Metal" },
  { id: "npu", label: "NPU", hintDe: "XDNA/OpenVINO/ANE", hintEn: "XDNA/OpenVINO/ANE" },
  { id: "hybrid", label: "Hybrid", hintDe: "Prefill GPU · Decode CPU", hintEn: "Prefill GPU · Decode CPU" },
];

export function LocalRustLlmCard({
  form,
  locale = "de",
  compact = false,
  onActivated,
}: {
  form?: LlmForm;
  locale?: string;
  compact?: boolean;
  onActivated?: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [status, setStatus] = useState<LocalLlmStatus | null>(null);
  const [voiceModels, setVoiceModels] = useState<Record<string, VoiceModelStatus>>({});
  const [backendTab, setBackendTab] = useState<"gguf" | "onnx">("gguf");
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [switchingAccel, setSwitchingAccel] = useState(false);

  const refresh = useCallback(async () => {
    try {
      const [st, vs] = await Promise.all([api.localLlmStatus(), voiceApi.status().catch(() => null)]);
      setStatus(st);
      if (vs?.models) {
        const map: Record<string, VoiceModelStatus> = {};
        for (const m of vs.models) {
          if (m.role === "llm") map[m.key] = m;
        }
        setVoiceModels(map);
      }
    } catch {
      /* optional in minimal mock tests */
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
  }, [refresh]);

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
              setVoiceModels((prev) => (prev[key] ? { ...prev, [key]: { ...prev[key], progress: prog } } : prev));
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

  const activeAccel = status.accelerator || "auto";
  const visibleModels = status.models.filter((m) => m.backend === backendTab);
  const activeEndpointModel = form?.saved.configured && form.saved.provider === "local" ? form.saved.model : null;

  const setAccelerator = async (accel: SttAccelerator) => {
    setSwitchingAccel(true);
    try {
      await voiceApi.patchSettings({ llm_accelerator: accel });
      if (accel === "gpu" || accel === "npu" || accel === "hybrid") {
        setBackendTab("onnx");
      } else if (accel === "cpu") {
        setBackendTab("gguf");
      }
      await refresh();
      toast.success(de ? `LLM-Beschleuniger: ${accel.toUpperCase()}` : `LLM accelerator: ${accel.toUpperCase()}`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSwitchingAccel(false);
    }
  };

  const activateModel = async (key: string) => {
    setBusyKey(key);
    try {
      const saved = await api.saveLlmEndpoint({
        provider: "local",
        base_url: "local://klar-rust",
        model: key,
        configured: true,
        enable_thinking: false,
      });
      form?.load(saved);
      toast.success(de ? `Klar Rust LLM aktiv: ${key} (No-Think)` : `Klar Rust LLM active: ${key} (no-think)`);
      await refresh();
      onActivated?.();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const downloadAndActivate = async (key: string) => {
    setBusyKey(key);
    try {
      await voiceApi.downloadModel(key);
      toast.success(de ? `Download gestartet: ${key}` : `Download started: ${key}`);
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const removeModel = async (key: string) => {
    setBusyKey(key);
    try {
      await voiceApi.deleteModel(key);
      toast.success(de ? `Modell entfernt: ${key}` : `Model removed: ${key}`);
      await refresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const unloadModel = async () => {
    try {
      const st = await api.localLlmUnload();
      setStatus(st);
      toast.success(de ? "Lokales LLM aus RAM entladen" : "Local LLM unloaded from RAM");
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <Card className="klar-surface-card border-primary/30 bg-gradient-to-br from-primary/6 via-background to-cyan-500/5">
      <CardHeader className={compact ? "pb-2 pt-3 px-3.5" : "pb-3"}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex flex-wrap items-center gap-2 text-base">
              <ZapIcon className="size-4 text-primary shrink-0" />
              {de ? "Eingebaute Klar Rust LLM Engine" : "Built-in Klar Rust LLM Engine"}
              <Badge variant="outline" className="mono text-[10.5px] border-emerald-500/40 bg-emerald-500/10 text-emerald-300">
                {status.simd} · {status.threads}T
              </Badge>
            </CardTitle>
            <CardDescription className="text-xs">
              {de
                ? "Ultraschnelle lokale Inferenz direkt in Klar (0 Cloud, kein Ollama nötig) — optimiert für Antwort-Veredelung, Chat & Lotse."
                : "Ultra-fast local inference built directly into Klar (zero cloud, no Ollama needed) — tuned for speech refinement, chat & Lotse."}
            </CardDescription>
          </div>
          {status.loaded_model ? (
            <div className="flex items-center gap-1.5">
              <Badge variant="outline" className="mono text-[10.5px] border-cyan-500/40 bg-cyan-500/10 text-cyan-300">
                RAM: {status.loaded_model}
                {status.kv_prefix_tokens > 0 ? ` · KV ${status.kv_prefix_tokens}t` : ""}
              </Badge>
              <Button
                type="button"
                size="icon-sm"
                variant="ghost"
                title={de ? "Aus RAM entladen" : "Unload from RAM"}
                aria-label={de ? "Lokales LLM aus RAM entladen" : "Unload local LLM from RAM"}
                onClick={() => void unloadModel()}
              >
                <PowerOffIcon className="size-3.5 text-muted-foreground" />
              </Button>
            </div>
          ) : null}
        </div>
      </CardHeader>
      <CardContent className={compact ? "flex flex-col gap-2.5 px-3.5 pb-3.5 text-xs" : "flex flex-col gap-3 text-xs"}>
        {/* Hardware Accelerator Strip: Auto / CPU / GPU / NPU / Hybrid */}
        <div className="flex flex-col gap-1.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-medium text-muted-foreground">
              {de ? "LLM Inferenz-Beschleunigung (CPU · GPU · NPU · Hybrid)" : "LLM Inference Acceleration (CPU · GPU · NPU · Hybrid)"}
            </span>
            <span className="mono text-[10.5px] text-cyan-300">{status.active_provider}</span>
          </div>
          <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-5">
            {ACCEL_OPTIONS.map((opt) => {
              const selected = activeAccel === opt.id;
              return (
                <button
                  key={opt.id}
                  type="button"
                  disabled={switchingAccel}
                  onClick={() => void setAccelerator(opt.id)}
                  className={`flex flex-col items-start gap-0.5 rounded-lg border px-2.5 py-2 text-left transition ${
                    selected
                      ? "border-primary bg-primary/12 text-foreground"
                      : "border-border/60 bg-background/60 text-muted-foreground hover:border-border hover:text-foreground"
                  }`}
                >
                  <span className="flex items-center gap-1 font-semibold text-foreground text-[11px]">
                    {opt.id === "auto" ? (
                      <SparklesIcon className="size-3 text-primary" />
                    ) : opt.id === "hybrid" ? (
                      <LayersIcon className="size-3 text-cyan-400" />
                    ) : opt.id === "gpu" || opt.id === "npu" ? (
                      <GaugeIcon className="size-3 text-amber-400" />
                    ) : (
                      <CpuIcon className="size-3 text-emerald-400" />
                    )}
                    {opt.label}
                  </span>
                  <span className="text-[10px] leading-tight text-muted-foreground">{de ? opt.hintDe : opt.hintEn}</span>
                </button>
              );
            })}
          </div>
          {status.hybrid_plan ? (
            <span className="mono text-[10.5px] text-cyan-300/90">{status.hybrid_plan}</span>
          ) : null}
        </div>

        {/* Backend Switch: Pure-Rust GGUF (CPU) vs ONNX Q4 (GPU / NPU / Hybrid) */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/50 pt-2.5">
          <div className="klar-segmented" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={backendTab === "gguf"}
              className={backendTab === "gguf" ? "is-active" : ""}
              onClick={() => setBackendTab("gguf")}
            >
              {de ? "Rust GGUF (CPU · KV-Cache)" : "Rust GGUF (CPU · KV Cache)"}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={backendTab === "onnx"}
              className={backendTab === "onnx" ? "is-active" : ""}
              onClick={() => setBackendTab("onnx")}
            >
              {de ? "ONNX Q4 (GPU · NPU · Hybrid)" : "ONNX Q4 (GPU · NPU · Hybrid)"}
            </button>
          </div>
          <span className="text-[11px] text-muted-foreground">
            {status.detected_gpu ? `GPU: ${status.detected_gpu}` : "CPU"}
            {status.detected_npu ? ` · NPU: ${status.detected_npu}` : ""}
          </span>
        </div>

        {/* Curated Compact Downloadable Models */}
        <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
          {visibleModels.map((m) => {
            const vm = voiceModels[m.key];
            const prog = vm?.progress;
            const downloading = Boolean(prog?.downloading);
            const pct =
              downloading && prog?.bytes_total && prog.bytes_total > 0
                ? Math.min(100, Math.round((prog.bytes_done / prog.bytes_total) * 100))
                : 0;
            const isActive = activeEndpointModel === m.key;

            return (
              <div
                key={m.key}
                className={`flex flex-col justify-between gap-2 rounded-xl border p-3 transition ${
                  isActive
                    ? "border-emerald-500/50 bg-emerald-500/10"
                    : "border-border/60 bg-background/65"
                }`}
              >
                <div className="flex flex-col gap-1">
                  <div className="flex flex-wrap items-center justify-between gap-1.5">
                    <span className="font-semibold text-foreground">{m.title}</span>
                    <div className="flex items-center gap-1">
                      {m.recommended ? (
                        <Badge variant="outline" className="text-[10px] border-primary/40 bg-primary/10 text-primary">
                          {de ? "Empfohlen" : "Recommended"}
                        </Badge>
                      ) : null}
                      <span className="mono text-[10.5px] text-muted-foreground">{Math.round(m.approx_mb)} MB</span>
                    </div>
                  </div>
                  <span className="text-[11px] text-muted-foreground">
                    {m.languages} · {m.license}
                  </span>
                </div>

                {downloading && prog ? (
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center justify-between mono text-[10.5px] text-primary">
                      <span className="flex items-center gap-1">
                        <Loader2Icon className="size-3 animate-spin" />
                        {pct > 0 ? `${pct}%` : prog.stage || "downloading"}
                      </span>
                      <span>
                        {formatBytesMb(prog.bytes_done)}
                        {prog.bytes_total ? ` / ${formatBytesMb(prog.bytes_total)}` : ""}
                        {prog.speed_bps ? ` · ${formatTransferSpeed(prog.speed_bps)}` : ""}
                      </span>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted/50">
                      <div className="h-full bg-primary transition-all duration-150" style={{ width: `${Math.max(4, pct)}%` }} />
                    </div>
                  </div>
                ) : (
                  <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
                    {m.present ? (
                      <div className="flex items-center gap-1.5">
                        <Button
                          type="button"
                          size="sm"
                          variant={isActive ? "secondary" : "default"}
                          disabled={busyKey === m.key || isActive}
                          onClick={() => void activateModel(m.key)}
                        >
                          <CheckCircle2Icon className="size-3.5" />
                          {isActive ? (de ? "Aktiv" : "Active") : de ? "Aktivieren" : "Activate"}
                        </Button>
                        <Button
                          type="button"
                          size="icon-sm"
                          variant="ghost"
                          disabled={busyKey === m.key}
                          title={de ? "Löschen" : "Delete"}
                          aria-label={de ? `${m.title} löschen` : `Delete ${m.title}`}
                          onClick={() => void removeModel(m.key)}
                        >
                          <Trash2Icon className="size-3.5 text-muted-foreground" />
                        </Button>
                      </div>
                    ) : (
                      <Button
                        type="button"
                        size="sm"
                        variant="outline"
                        disabled={busyKey === m.key}
                        onClick={() => void downloadAndActivate(m.key)}
                      >
                        <DownloadIcon className="size-3.5" />
                        {de ? "Herunterladen" : "Download"} ({Math.round(m.approx_mb)} MB)
                      </Button>
                    )}
                    {m.supports_gpu_npu ? (
                      <Badge variant="outline" className="mono text-[10px] border-cyan-500/35 text-cyan-300">
                        GPU · NPU · Hybrid
                      </Badge>
                    ) : (
                      <Badge variant="outline" className="mono text-[10px] border-emerald-500/35 text-emerald-300">
                        CPU · KV-Cache
                      </Badge>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
}
