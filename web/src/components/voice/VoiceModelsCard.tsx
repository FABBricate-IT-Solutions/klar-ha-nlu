import {
  AlertCircleIcon,
  CheckCircle2Icon,
  ClockIcon,
  CpuIcon,
  DownloadIcon,
  HardDriveIcon,
  Loader2Icon,
  RefreshCwIcon,
  ShieldCheckIcon,
  Trash2Icon,
  UploadIcon,
} from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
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
  de,
  copy,
  onRefresh,
}: {
  models: VoiceModelStatus[];
  de: boolean;
  copy: VoiceCopy;
  onRefresh: () => void;
}) {
  const [uploads, setUploads] = useState<Record<string, UploadState>>({});
  const [startingAll, setStartingAll] = useState(false);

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

  const readyCount = models.filter((m) => m.present).length;
  const totalDiskBytes = models.reduce((sum, m) => sum + (m.present ? m.size_bytes : 0), 0);
  const readinessPct = models.length > 0 ? Math.round((readyCount / models.length) * 100) : 0;
  const activeDownloads = models.filter((m) => m.progress?.downloading);
  const downloadableMissing = models.filter((m) => !m.present && m.downloadable && !m.progress?.downloading);

  return (
    <Card>
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <CpuIcon className="size-4 text-primary" />
              {copy.modelsTitle}
              <Badge variant="outline" className="mono text-[11px]">
                {readyCount}/{models.length}
              </Badge>
              {totalDiskBytes > 0 ? (
                <span className="mono text-xs font-normal text-muted-foreground">
                  · {formatBytesMb(totalDiskBytes)}
                </span>
              ) : null}
            </CardTitle>
            <CardDescription>{copy.modelsSubtitle}</CardDescription>
          </div>
          {downloadableMissing.length > 0 ? (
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
              {copy.downloadAvailable} ({downloadableMissing.length})
            </Button>
          ) : null}
        </div>

        {/* Aggregate Readiness Progress Bar */}
        <div className="mt-3 flex flex-col gap-1.5">
          <div className="flex items-center justify-between text-[11px] text-muted-foreground">
            <span>
              {activeDownloads.length > 0
                ? de
                  ? `${activeDownloads.length} Download${activeDownloads.length > 1 ? "s" : ""} aktiv…`
                  : `${activeDownloads.length} download${activeDownloads.length > 1 ? "s" : ""} active…`
                : readyCount === models.length
                  ? de
                    ? "Alle ONNX-Sprachmodelle installiert & bereit"
                    : "All ONNX voice models installed & ready"
                  : de
                    ? `${readyCount} von ${models.length} Modellen bereit`
                    : `${readyCount} of ${models.length} models ready`}
            </span>
            <span className="mono font-medium text-foreground">{readinessPct}%</span>
          </div>
          <div className="voice-progress-track is-slim">
            <div
              className={`voice-progress-fill ${readyCount === models.length ? "is-verifying" : ""}`}
              style={{ width: `${readinessPct}%` }}
            />
          </div>
        </div>
      </CardHeader>

      <CardContent className="grid gap-3 md:grid-cols-2">
        {models.map((m) => (
          <ModelCard
            key={m.key}
            model={m}
            uploadState={uploads[m.key]}
            de={de}
            copy={copy}
            onDownload={() => void download(m.key)}
            onUpload={(file) => void upload(m.key, file)}
            onRemove={() => void remove(m.key)}
          />
        ))}
      </CardContent>
    </Card>
  );
}

function ModelCard({
  model,
  uploadState,
  de,
  copy,
  onDownload,
  onUpload,
  onRemove,
}: {
  model: VoiceModelStatus;
  uploadState?: UploadState;
  de: boolean;
  copy: VoiceCopy;
  onDownload: () => void;
  onUpload: (file: File | undefined) => void;
  onRemove: () => void;
}) {
  const prog = model.progress;
  const isDownloading = Boolean(prog?.downloading);
  const isUploading = Boolean(uploadState);
  const hasError = Boolean(prog?.error && !isDownloading);
  const stage = prog?.stage || (isDownloading ? "downloading" : "");

  const totalBytes = prog?.bytes_total || Math.round(model.approx_mb * 1_048_576);
  const doneBytes = prog?.bytes_done || 0;
  const dlPct = totalBytes > 0 ? Math.min(100, Math.round((doneBytes / totalBytes) * 100)) : 0;
  const speedText = formatTransferSpeed(prog?.speed_bps);
  const etaText = formatEtaSeconds(Math.max(0, totalBytes - doneBytes), prog?.speed_bps);

  const upPct =
    uploadState && uploadState.total > 0 ? Math.min(100, Math.round((uploadState.loaded / uploadState.total) * 100)) : 0;

  return (
    <div
      className={`flex flex-col justify-between gap-3 rounded-xl border p-3.5 transition ${
        isDownloading || isUploading
          ? "border-primary/55 bg-primary/5"
          : hasError
            ? "border-rose-500/45 bg-rose-500/5"
            : model.present
              ? "border-border/70 bg-muted/15"
              : "border-dashed border-border bg-muted/5"
      }`}
    >
      {/* Header row */}
      <div className="flex items-start justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-sm font-semibold">{model.title}</span>
            <Badge variant="outline" className={`text-[10px] uppercase ${roleBadgeTone(model.role)}`}>
              {roleLabel(model.role, de)}
            </Badge>
          </div>
          <div className="mono text-[11px] text-muted-foreground mt-0.5 truncate">
            {model.filename} · ~{Number(model.approx_mb.toFixed(1))} MB · {model.license}
          </div>
        </div>

        {isDownloading ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-primary/45 bg-primary/10 text-primary text-[11px]"
          >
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
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-primary/45 bg-primary/10 text-primary text-[11px]"
          >
            <Loader2Icon className="size-3 animate-spin" />
            {de ? "Hochladen…" : "Uploading…"}
          </Badge>
        ) : model.present ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-emerald-500/40 bg-emerald-500/10 text-emerald-400 text-[11px]"
          >
            <CheckCircle2Icon className="size-3" />
            {model.verified ? copy.verified : copy.installed}
          </Badge>
        ) : hasError ? (
          <Badge
            variant="outline"
            className="shrink-0 gap-1 border-rose-500/45 bg-rose-500/10 text-rose-400 text-[11px]"
          >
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
                      ? "Prüfe SHA-256-Prüfsumme & lade neu…"
                      : "Verifying SHA-256 & hot-reloading…"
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
          <span />
        )}

        <div className="flex flex-wrap items-center gap-1.5">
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
          {model.present && !isDownloading ? (
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              title={copy.remove}
              onClick={onRemove}
            >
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
  if (stage === "verifying") return de ? "SHA-256…" : "Verifying…";
  return de ? "Lädt…" : "Downloading…";
}

function roleLabel(role: string, de: boolean): string {
  if (role === "vad") return "VAD";
  if (role === "speaker") return de ? "Sprecher" : "Speaker";
  return "VoxLock";
}

function roleBadgeTone(role: string): string {
  if (role === "vad") return "border-sky-500/35 bg-sky-500/10 text-sky-400";
  if (role === "speaker") return "border-emerald-500/35 bg-emerald-500/10 text-emerald-400";
  return "border-primary/40 bg-primary/10 text-primary";
}
