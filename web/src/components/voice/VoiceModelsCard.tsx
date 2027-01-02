import {
  AlertCircleIcon,
  CheckCircle2Icon,
  CheckIcon,
  ClockIcon,
  CpuIcon,
  DownloadIcon,
  ExternalLinkIcon,
  HardDriveIcon,
  Loader2Icon,
  MicIcon,
  RefreshCwIcon,
  ShieldCheckIcon,
  SparklesIcon,
  Trash2Icon,
  UploadIcon,
  Volume2Icon,
} from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { dictionaries, type Messages } from "../../i18n";
import {
  formatBytesMb,
  formatEtaSeconds,
  formatTransferSpeed,
  voiceApi,
  type VoiceModelStatus,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

type UploadState = { loaded: number; total: number };

export function VoiceModelsCard({
  models,
  activeSttModel,
  sttIsLocal = false,
  activeTtsModel,
  ttsIsLocal = false,
  activeLlmModel,
  msg,
  de,
  copy,
  onSelectSttModel,
  onSelectTtsModel,
  onSelectLlmModel,
  onRefresh,
}: {
  models: VoiceModelStatus[];
  activeSttModel?: string;
  sttIsLocal?: boolean;
  activeTtsModel?: string;
  ttsIsLocal?: boolean;
  activeLlmModel?: string;
  msg?: Messages;
  de: boolean;
  copy: VoiceCopy;
  onSelectSttModel?: (key: string) => void;
  onSelectTtsModel?: (key: string) => void;
  onSelectLlmModel?: (key: string) => void;
  onRefresh: () => void;
}) {
  const m = msg ?? (de ? dictionaries.de : dictionaries.en);
  const [uploads, setUploads] = useState<Record<string, UploadState>>({});
  const [startingAll, setStartingAll] = useState(false);
  const [category, setCategory] = useState<"all" | "stt" | "tts" | "llm" | "core">("all");

  const sttModels = models.filter((m) => m.role === "stt");
  const ttsModels = models.filter((m) => m.role === "tts");
  const llmModels = models.filter((m) => m.role === "llm");
  const coreModels = models.filter((m) => m.role !== "stt" && m.role !== "tts" && m.role !== "llm");

  const download = async (key: string) => {
    try {
      await voiceApi.downloadModel(key);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const downloadAll = async () => {
    setStartingAll(true);
    try {
      await voiceApi.downloadAllModels();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setStartingAll(false);
    }
  };

  const upload = async (key: string, file: File | undefined) => {
    if (!file) return;
    setUploads((prev) => ({ ...prev, [key]: { loaded: 0, total: file.size } }));
    try {
      await voiceApi.uploadModelWithProgress(key, file, (loaded, total) => {
        setUploads((prev) => ({ ...prev, [key]: { loaded, total } }));
      });
      toast.success(copy.installed);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setUploads((prev) => {
        const next = { ...prev };
        delete next[key];
        return next;
      });
    }
  };

  const remove = async (key: string) => {
    try {
      await voiceApi.deleteModel(key);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const coreReady = coreModels.filter((m) => m.present).length;
  const sttReady = sttModels.filter((m) => m.present).length;
  const ttsReady = ttsModels.filter((m) => m.present).length;
  const llmReady = llmModels.filter((m) => m.present).length;
  const totalDiskBytes = models.reduce((sum, m) => sum + (m.present ? m.size_bytes : 0), 0);
  const coreReadinessPct = coreModels.length > 0 ? Math.round((coreReady / coreModels.length) * 100) : 0;
  const activeDownloads = models.filter((m) => m.progress?.downloading);
  const downloadableCoreMissing = coreModels.filter((m) => !m.present && m.downloadable && !m.progress?.downloading);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="klar-segmented" role="tablist" aria-label={de ? "Modell-Kategorien" : "Model categories"}>
          {(
            [
              { id: "all", label: de ? "Alle" : "All", count: `${sttReady + ttsReady + llmReady + coreReady}/${models.length}` },
              { id: "stt", label: "STT", count: `${sttReady}/${sttModels.length}` },
              { id: "tts", label: "TTS", count: `${ttsReady}/${ttsModels.length}` },
              { id: "llm", label: de ? "Lokales LLM" : "Local LLM", count: `${llmReady}/${llmModels.length}` },
              { id: "core", label: de ? "Basis-Pipeline" : "Core Pipeline", count: `${coreReady}/${coreModels.length}` },
            ] as const
          ).map((item) => (
            <button
              key={item.id}
              type="button"
              role="tab"
              aria-selected={category === item.id}
              className={category === item.id ? "is-active" : ""}
              onClick={() => setCategory(item.id)}
            >
              <span>{item.label}</span>
              <span className="voice-tab-count">{item.count}</span>
            </button>
          ))}
        </div>
        {totalDiskBytes > 0 ? (
          <span className="mono text-xs text-muted-foreground flex items-center gap-1.5">
            <HardDriveIcon className="size-3.5" />
            {formatBytesMb(totalDiskBytes)}
          </span>
        ) : null}
      </div>

      {/* 1. Local ONNX STT Models (Whisper, Parakeet TDT v3, Cohere Transcribe) */}
      {(category === "all" || category === "stt") && sttModels.length > 0 ? (
        <Card>
          <CardHeader className="pb-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                  <MicIcon className="size-4 text-primary" />
                  {de ? "Lokale STT-Modelle (Eingebaute Spracherkennung)" : "Local ONNX STT Models (Built-in Speech Recognition)"}
                  <Badge variant="outline" className="mono text-[11px]">
                    {sttReady}/{sttModels.length}
                  </Badge>
                </CardTitle>
                <CardDescription>
                  {de
                    ? "1-Klick Download & direkte Ausführung in Klar — kein externer Whisper- oder STT-Server nötig."
                    : "One-click download & native inference inside Klar — zero external Whisper or STT server needed."}
                </CardDescription>
              </div>
            </div>
          </CardHeader>
          <CardContent className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {sttModels.map((item) => (
              <ModelCard
                key={item.key}
                model={item}
                isActive={sttIsLocal && activeSttModel === item.key}
                uploadState={uploads[item.key]}
                msg={m}
                de={de}
                copy={copy}
                onSelect={onSelectSttModel ? () => onSelectSttModel(item.key) : undefined}
                onDownload={() => void download(item.key)}
                onUpload={(file) => void upload(item.key, file)}
                onRemove={() => void remove(item.key)}
              />
            ))}
          </CardContent>
        </Card>
      ) : null}

      {/* 2. Local ONNX TTS Models (Kokoro & Piper ONNX — Zero External Server Required) */}
      {(category === "all" || category === "tts") && ttsModels.length > 0 ? (
        <Card>
          <CardHeader className="pb-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                  <Volume2Icon className="size-4 text-primary" />
                  {m.voiceModelsLocalTts}
                  <Badge variant="outline" className="mono text-[11px]">
                    {ttsReady}/{ttsModels.length}
                  </Badge>
                </CardTitle>
                <CardDescription>{m.voiceModelsLocalTtsDesc}</CardDescription>
              </div>
            </div>
          </CardHeader>
          <CardContent className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {ttsModels.map((item) => (
              <ModelCard
                key={item.key}
                model={item}
                isActive={ttsIsLocal && (activeTtsModel === item.key || (!activeTtsModel && item.key === "kokoro-german-martin"))}
                uploadState={uploads[item.key]}
                msg={m}
                de={de}
                copy={copy}
                onSelect={onSelectTtsModel ? () => onSelectTtsModel(item.key) : undefined}
                onDownload={() => void download(item.key)}
                onUpload={(file) => void upload(item.key, file)}
                onRemove={() => void remove(item.key)}
              />
            ))}
          </CardContent>
        </Card>
      ) : null}

      {/* 2b. Built-in Rust Local LLM Models (GGUF CPU + ONNX GPU/NPU/Hybrid) */}
      {(category === "all" || category === "llm") && llmModels.length > 0 ? (
        <Card>
          <CardHeader className="pb-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                  <SparklesIcon className="size-4 text-primary" />
                  {de
                    ? "Lokale Klar Rust LLM-Modelle (GGUF CPU · ONNX GPU/NPU/Hybrid)"
                    : "Built-in Klar Rust LLM Models (GGUF CPU · ONNX GPU/NPU/Hybrid)"}
                  <Badge variant="outline" className="mono text-[11px]">
                    {llmReady}/{llmModels.length}
                  </Badge>
                </CardTitle>
                <CardDescription>
                  {de
                    ? "Kleine, ultraschnelle lokale Modelle für Antwort-Veredelung, Chat & Lotse — komplett ohne Ollama oder Cloud."
                    : "Compact, ultra-fast local models for speech refinement, chat & Lotse — zero Ollama or cloud required."}
                </CardDescription>
              </div>
            </div>
          </CardHeader>
          <CardContent className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {llmModels.map((item) => (
              <ModelCard
                key={item.key}
                model={item}
                isActive={Boolean(activeLlmModel && activeLlmModel === item.key)}
                uploadState={uploads[item.key]}
                msg={m}
                de={de}
                copy={copy}
                onSelect={onSelectLlmModel ? () => onSelectLlmModel(item.key) : undefined}
                onDownload={() => void download(item.key)}
                onUpload={(file) => void upload(item.key, file)}
                onRemove={() => void remove(item.key)}
              />
            ))}
          </CardContent>
        </Card>
      ) : null}

      {/* 3. Core Klar Voice Audio & Speaker Models */}
      {category === "all" || category === "core" ? (
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex flex-wrap items-center gap-2 text-base">
                <CpuIcon className="size-4 text-primary" />
                {de ? "Audio-Pipeline & Stimmerkennung (ONNX)" : copy.modelsTitle}
                <Badge variant="outline" className="mono text-[11px]">
                  {coreReady}/{coreModels.length}
                </Badge>
                {totalDiskBytes > 0 ? (
                  <span className="mono text-xs font-normal text-muted-foreground">
                    · {formatBytesMb(totalDiskBytes)}
                  </span>
                ) : null}
              </CardTitle>
              <CardDescription>{copy.modelsSubtitle}</CardDescription>
            </div>
            {downloadableCoreMissing.length > 0 ? (
              <Button
                type="button"
                size="sm"
                onClick={() => void downloadAll()}
                disabled={startingAll || activeDownloads.length > 0}
              >
                {startingAll || activeDownloads.length > 0 ? (
                  <Loader2Icon className="size-4 animate-spin" />
                ) : (
                  <DownloadIcon className="size-4" />
                )}
                {copy.downloadAvailable} ({downloadableCoreMissing.length})
              </Button>
            ) : null}
          </div>

          <div className="mt-3 flex flex-col gap-1.5">
            <div className="flex items-center justify-between text-[11px] text-muted-foreground">
              <span>
                {activeDownloads.length > 0
                  ? de
                    ? `${activeDownloads.length} Download${activeDownloads.length > 1 ? "s" : ""} aktiv…`
                    : `${activeDownloads.length} download${activeDownloads.length > 1 ? "s" : ""} active…`
                  : coreReady === coreModels.length
                    ? de
                      ? "Alle Basis-Sprachmodelle installiert & bereit"
                      : "All core voice models installed & ready"
                    : de
                      ? `${coreReady} von ${coreModels.length} Basis-Modellen bereit`
                      : `${coreReady} of ${coreModels.length} core models ready`}
              </span>
              <span className="mono font-medium text-foreground">{coreReadinessPct}%</span>
            </div>
            <div className="voice-progress-track is-slim">
              <div
                className={`voice-progress-fill ${coreReady === coreModels.length ? "is-verifying" : ""}`}
                style={{ width: `${coreReadinessPct}%` }}
              />
            </div>
          </div>
        </CardHeader>

        <CardContent className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {coreModels.map((item) => (
            <ModelCard
              key={item.key}
              model={item}
              isActive={false}
              uploadState={uploads[item.key]}
              msg={m}
              de={de}
              copy={copy}
              onDownload={() => void download(item.key)}
              onUpload={(file) => void upload(item.key, file)}
              onRemove={() => void remove(item.key)}
            />
          ))}
        </CardContent>
      </Card>
      ) : null}
    </div>
  );
}

function ModelCard({
  model,
  isActive,
  uploadState,
  msg,
  de,
  copy,
  onSelect,
  onDownload,
  onUpload,
  onRemove,
}: {
  model: VoiceModelStatus;
  isActive: boolean;
  uploadState?: UploadState;
  msg: Messages;
  de: boolean;
  copy: VoiceCopy;
  onSelect?: () => void;
  onDownload: () => void;
  onUpload: (file: File | undefined) => void;
  onRemove: () => void;
}) {
  const prog = model.progress;
  const isDownloading = Boolean(prog?.downloading);
  const isUploading = Boolean(uploadState);
  const hasError = Boolean(prog?.error && !isDownloading);
  const stage = prog?.stage || (isDownloading ? "downloading" : "");
  const isSelectableRole = model.role === "stt" || model.role === "tts" || model.role === "llm";
  const allowOnnxUpload = !isSelectableRole;

  const totalBytes = prog?.bytes_total || Math.round(model.approx_mb * 1_048_576);
  const doneBytes = prog?.bytes_done || 0;
  const dlPct = totalBytes > 0 ? Math.min(100, Math.round((doneBytes / totalBytes) * 100)) : 0;
  const speedText = formatTransferSpeed(prog?.speed_bps);
  const etaText = formatEtaSeconds(Math.max(0, totalBytes - doneBytes), prog?.speed_bps);

  const upPct =
    uploadState && uploadState.total > 0 ? Math.min(100, Math.round((uploadState.loaded / uploadState.total) * 100)) : 0;

  return (
    <div
      className={`flex min-w-0 max-w-full flex-col justify-between gap-3 rounded-xl border p-3.5 transition ${
        isActive
          ? "border-primary/65 bg-primary/8"
          : isDownloading || isUploading
            ? "border-primary/55 bg-primary/5"
            : hasError
              ? "border-rose-500/45 bg-rose-500/5"
              : model.present
                ? "border-border/70 bg-muted/15"
                : "border-dashed border-border bg-muted/5"
      }`}
    >
      {/* Header row */}
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-sm font-semibold break-words">{model.title}</span>
            <Badge variant="outline" className={`text-[10px] uppercase ${roleBadgeTone(model.role)}`}>
              {roleLabel(model.role, de)}
            </Badge>
            {model.recommended && isSelectableRole ? (
              <Badge variant="outline" className="gap-0.5 border-amber-500/40 bg-amber-500/10 text-amber-300 text-[10px]">
                <SparklesIcon className="size-2.5" />
                {msg.voiceBenchRec}
              </Badge>
            ) : null}
          </div>
          <div className="mono text-[11px] text-muted-foreground mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 break-words">
            <span>
              {model.languages ? `${model.languages} · ` : ""}~{Number(model.approx_mb.toFixed(1))} MB · {model.license}
            </span>
            {model.project_url ? (
              <a
                href={model.project_url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-0.5 text-primary/90 hover:text-primary underline decoration-primary/40 underline-offset-2"
              >
                <span>{msg.voiceModelsProject}</span>
                <ExternalLinkIcon className="size-2.5" />
              </a>
            ) : null}
          </div>
        </div>

        {isActive ? (
          <Badge variant="outline" className="shrink-0 gap-1 border-primary/50 bg-primary/15 text-primary text-[11px]">
            <CheckIcon className="size-3" />
            {msg.voiceTtsActive}
          </Badge>
        ) : isDownloading ? (
          <Badge variant="outline" className="shrink-0 gap-1 border-primary/45 bg-primary/10 text-primary text-[11px]">
            {stage === "queued" ? (
              <ClockIcon className="size-3" />
            ) : stage === "verifying" ? (
              <ShieldCheckIcon className="size-3 animate-pulse" />
            ) : (
              <Loader2Icon className="size-3 animate-spin" />
            )}
            {stageLabel(stage, de)}
          </Badge>
        ) : isUploading ? (
          <Badge variant="outline" className="shrink-0 gap-1 border-primary/45 bg-primary/10 text-primary text-[11px]">
            <Loader2Icon className="size-3 animate-spin" />
            {de ? "Hochladen…" : "Uploading…"}
          </Badge>
        ) : model.present ? (
          <Badge variant="outline" className="shrink-0 gap-1 border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[11px]">
            <CheckCircle2Icon className="size-3" />
            {model.verified ? copy.verified : copy.installed}
          </Badge>
        ) : hasError ? (
          <Badge variant="outline" className="shrink-0 gap-1 border-rose-500/45 bg-rose-500/10 text-rose-400 text-[11px]">
            <AlertCircleIcon className="size-3" />
            {de ? "Fehler" : "Failed"}
          </Badge>
        ) : (
          <Badge variant="outline" className="shrink-0 text-[11px] text-muted-foreground">
            {copy.missing}
          </Badge>
        )}
      </div>

      {/* Live Download Progress Panel */}
      {isDownloading ? (
        <div className="flex flex-col gap-1.5 rounded-lg border border-primary/25 bg-background/70 p-2.5">
          <div className="voice-progress-track">
            <div
              className={`voice-progress-fill ${
                stage === "verifying"
                  ? "is-verifying is-indeterminate"
                  : stage === "queued" || stage === "connecting"
                    ? "is-indeterminate"
                    : ""
              }`}
              style={{ width: `${stage === "verifying" ? 100 : Math.max(4, dlPct)}%` }}
            />
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 mono text-[11px] text-muted-foreground">
            <span>
              {stage === "queued"
                ? de
                  ? "Wartet auf freien Slot…"
                  : "Waiting in queue…"
                : stage === "connecting"
                  ? de
                    ? "Verbinde mit Download-Server…"
                    : "Connecting to server…"
                  : stage === "verifying"
                    ? de
                      ? "Prüfe Prüfsumme & lade neu…"
                      : "Verifying & hot-reloading…"
                    : `${formatBytesMb(doneBytes)} / ${formatBytesMb(totalBytes)}`}
            </span>
            <div className="flex items-center gap-2">
              {speedText && stage === "downloading" ? <span className="text-foreground">{speedText}</span> : null}
              {etaText && stage === "downloading" ? <span>{etaText}</span> : null}
              {stage === "downloading" ? <span className="font-semibold text-primary">{dlPct}%</span> : null}
            </div>
          </div>
        </div>
      ) : null}

      {/* Live Upload Progress Panel */}
      {isUploading && uploadState ? (
        <div className="flex flex-col gap-1.5 rounded-lg border border-primary/25 bg-background/70 p-2.5">
          <div className="voice-progress-track">
            <div className="voice-progress-fill" style={{ width: `${Math.max(4, upPct)}%` }} />
          </div>
          <div className="flex items-center justify-between gap-2 mono text-[11px] text-muted-foreground">
            <span>
              {formatBytesMb(uploadState.loaded)} / {formatBytesMb(uploadState.total)}
            </span>
            <span className="font-semibold text-primary">{upPct}%</span>
          </div>
        </div>
      ) : null}

      {/* Inline Download Error Banner with Retry */}
      {hasError && prog?.error ? (
        <div className="flex items-start justify-between gap-2 rounded-lg border border-rose-500/35 bg-rose-500/10 px-2.5 py-2 text-[11px] text-rose-300">
          <span className="break-words">{prog.error}</span>
          {model.downloadable ? (
            <Button type="button" size="sm" variant="outline" className="shrink-0 h-6 px-2 text-[11px]" onClick={onDownload}>
              <RefreshCwIcon className="size-3" />
              {de ? "Nochmal" : "Retry"}
            </Button>
          ) : null}
        </div>
      ) : null}

      {/* Footer metadata & actions */}
      <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5">
        {model.present ? (
          <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground mono">
            <HardDriveIcon className="size-3" />
            {formatBytesMb(model.size_bytes)}
          </span>
        ) : !model.downloadable ? (
          <span className="text-[11px] text-muted-foreground">
            {de ? "Manueller .onnx-Upload" : "Manual .onnx upload"}
          </span>
        ) : (
          <span className="mono text-[11px] text-muted-foreground">{model.filename}</span>
        )}

        <div className="flex flex-wrap items-center gap-1.5">
          {isSelectableRole && model.present && !isActive && onSelect ? (
            <Button type="button" size="sm" onClick={onSelect}>
              <CheckIcon className="size-3.5" />
              {de ? "Aktivieren" : "Use model"}
            </Button>
          ) : null}
          {model.downloadable && !isDownloading ? (
            <Button
              type="button"
              size="sm"
              variant={model.present ? "outline" : "default"}
              onClick={onDownload}
            >
              {model.present ? <RefreshCwIcon className="size-3.5" /> : <DownloadIcon className="size-3.5" />}
              {model.present ? (de ? "Neu laden" : "Re-download") : copy.download}
            </Button>
          ) : null}
          {allowOnnxUpload ? (
            <label
              className={`voice-upload-btn inline-flex cursor-pointer items-center gap-1.5 rounded-md border border-input bg-background px-2.5 py-1.5 text-xs font-medium hover:bg-accent ${
                isDownloading || isUploading ? "pointer-events-none opacity-50" : ""
              }`}
            >
              <UploadIcon className="size-3.5" />
              {copy.uploadOnnx}
              <input
                type="file"
                accept=".onnx"
                className="hidden"
                disabled={isDownloading || isUploading}
                onChange={(e) => {
                  onUpload(e.target.files?.[0]);
                  e.currentTarget.value = "";
                }}
              />
            </label>
          ) : null}
          {model.present && !isDownloading ? (
            <Button type="button" size="icon-sm" variant="ghost" title={copy.remove} aria-label={`${copy.remove} ${model.title}`} onClick={onRemove}>
              <Trash2Icon className="size-3.5 text-muted-foreground" />
            </Button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

function stageLabel(stage: string, de: boolean): string {
  if (stage === "queued") return de ? "Warteschlange" : "Queued";
  if (stage === "connecting") return de ? "Verbinde…" : "Connecting…";
  if (stage === "verifying") return de ? "Prüfe…" : "Verifying…";
  return de ? "Lädt…" : "Downloading…";
}

function roleLabel(role: string, de: boolean): string {
  if (role === "stt") return "STT";
  if (role === "tts") return "TTS";
  if (role === "llm") return "Rust LLM";
  if (role === "vad") return "VAD";
  if (role === "speaker") return de ? "Sprecher" : "Speaker";
  return "VoxLock";
}

function roleBadgeTone(role: string): string {
  if (role === "stt") return "border-cyan-500/40 bg-cyan-500/10 text-cyan-300";
  if (role === "tts") return "border-violet-500/40 bg-violet-500/10 text-violet-300";
  if (role === "llm") return "border-amber-500/40 bg-amber-500/10 text-amber-300";
  if (role === "vad") return "border-sky-500/35 bg-sky-500/10 text-sky-400";
  if (role === "speaker") return "border-emerald-500/35 bg-emerald-500/10 text-emerald-400";
  return "border-primary/40 bg-primary/10 text-primary";
}
