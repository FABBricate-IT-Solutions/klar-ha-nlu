import { AlertTriangleIcon, CheckCircle2Icon, MicIcon, RadioIcon, RefreshCwIcon, UploadIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { voiceApi, type PersonSummary, type SatelliteView, type VoiceLiveEnvelope } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

type EnrollProgress = {
  speech_s: number;
  target_s: number;
  sentence_text: string;
  sentence_fill: number;
  level_dbfs: number;
  dropped_s: number;
};

const INITIAL_PROGRESS: EnrollProgress = {
  speech_s: 0,
  target_s: 14,
  sentence_text: "",
  sentence_fill: 0,
  level_dbfs: -60,
  dropped_s: 0,
};

function hasBrowserMicSupport(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof navigator !== "undefined" &&
    typeof navigator.mediaDevices?.getUserMedia === "function"
  );
}

function downsampleTo16kPcm16(input: Float32Array, srcRate: number): Uint8Array {
  const ratio = srcRate / 16000;
  const outLen = Math.max(1, Math.round(input.length / ratio));
  const bytes = new Uint8Array(outLen * 2);
  const view = new DataView(bytes.buffer);
  for (let i = 0; i < outLen; i++) {
    const pos = Math.min(input.length - 1, i * ratio);
    const lo = Math.floor(pos);
    const hi = Math.min(input.length - 1, lo + 1);
    const frac = pos - lo;
    const sample = input[lo] + (input[hi] - input[lo]) * frac;
    const clamped = Math.max(-1, Math.min(1, sample));
    view.setInt16(i * 2, Math.round(clamped * 32767), true);
  }
  return bytes;
}

type VoiceEnrollSheetProps = {
  open: boolean;
  person: PersonSummary | null;
  satellites: SatelliteView[];
  language: string;
  initialSatelliteId?: string;
  registerLiveListener: (fn: ((ev: VoiceLiveEnvelope) => void) | null) => void;
  copy: VoiceCopy;
  onClose: () => void;
  onSaved: () => void;
};

export function VoiceEnrollSheet(props: VoiceEnrollSheetProps) {
  if (!props.person) return null;
  const resetKey = `${props.open ? "open" : "closed"}:${props.person.id}:${props.initialSatelliteId ?? ""}`;
  return <VoiceEnrollSheetInner key={resetKey} {...props} person={props.person} />;
}

function VoiceEnrollSheetInner({
  open,
  person,
  satellites,
  language,
  initialSatelliteId,
  registerLiveListener,
  copy,
  onClose,
  onSaved,
}: Omit<VoiceEnrollSheetProps, "person"> & { person: PersonSummary }) {
  const sortedSats = [...satellites].sort((a, b) => {
    const score = (s: string) =>
      s === "listening" || s === "processing" || s === "responding" ? 0 : s === "idle" ? 1 : s === "unavailable" || s === "unknown" ? 3 : 2;
    return score(a.state) - score(b.state) || a.name.localeCompare(b.name);
  });
  const browserMicSupported = hasBrowserMicSupport();
  const defaultMode: "browser" | "satellite" | "upload" =
    initialSatelliteId || (!browserMicSupported && sortedSats.length > 0) ? "satellite" : "browser";
  const [mode, setMode] = useState<"browser" | "satellite" | "upload">(defaultMode);
  const [satId, setSatId] = useState(initialSatelliteId || sortedSats[0]?.entity_id || "");
  const [recording, setRecording] = useState(false);
  const [satActive, setSatActive] = useState(false);
  const [reopening, setReopening] = useState(false);
  const [saving, setSaving] = useState(false);
  const [progress, setProgress] = useState<EnrollProgress>(INITIAL_PROGRESS);

  const activeSatId = satId || sortedSats[0]?.entity_id || "";
  const ctxRef = useRef<AudioContext | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const procRef = useRef<ScriptProcessorNode | null>(null);
  const sinkRef = useRef<GainNode | null>(null);
  const inflightRef = useRef(false);
  const finishingRef = useRef(false);

  const releaseMicNodes = () => {
    procRef.current?.disconnect();
    procRef.current = null;
    sinkRef.current?.disconnect();
    sinkRef.current = null;
    streamRef.current?.getTracks().forEach((tr) => tr.stop());
    streamRef.current = null;
    void ctxRef.current?.close();
    ctxRef.current = null;
  };

  const cleanupMic = () => {
    releaseMicNodes();
    setRecording(false);
  };

  // Listen to satellite enrollment SSE events without calling setState synchronously in effect
  useEffect(() => {
    if (!open || !satActive) {
      registerLiveListener(null);
      return;
    }
    const personId = person.id;
    registerLiveListener((liveEvent) => {
      if (liveEvent.event === "satellite_enroll" && liveEvent.data.person_id === personId) {
        const ev = (liveEvent.data.event || {}) as Record<string, unknown>;
        if (ev.type === "progress") {
          setProgress({
            speech_s: Number(ev.speech_s || 0),
            target_s: Number(ev.target_s || 14),
            sentence_text: String(ev.sentence_text || ""),
            sentence_fill: Number(ev.sentence_fill || 0),
            level_dbfs: Number(ev.level_dbfs ?? -60),
            dropped_s: Number(ev.dropped_s || 0),
          });
        } else if (ev.type === "other_voice") {
          toast.info(copy.otherVoiceIgnored);
        } else if (ev.type === "utterance_paused") {
          toast.info(copy.utterancePausedHint);
        }
      } else if (liveEvent.event === "satellite_enroll_saved" && liveEvent.data.person_id === personId) {
        setSatActive(false);
        toast.success(copy.enrollmentSaved);
        onSaved();
        onClose();
      } else if (liveEvent.event === "satellite_enroll_error" && (liveEvent.data.person_id === personId || liveEvent.data.satellite_id === activeSatId)) {
        setSatActive(false);
        toast.error(String(liveEvent.data.error || "Satellite enrollment failed"));
      } else if (liveEvent.event === "satellite_enroll_prompt_error" && liveEvent.data.person_id === personId) {
        toast.warning(String(liveEvent.data.error || "Satellite prompt error"));
      }
    });
    return () => registerLiveListener(null);
  }, [open, satActive, activeSatId, person, copy, onSaved, onClose, registerLiveListener]);

  useEffect(() => () => releaseMicNodes(), []);

  const startBrowser = async () => {
    if (!hasBrowserMicSupport()) {
      toast.error(copy.browserMicUnavailableTitle);
      return;
    }
    try {
      // Acquire microphone access before creating a backend enrollment session so denied/unsupported
      // contexts never leave orphaned sessions or stale prompt text behind.
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef.current = stream;
      const started = await voiceApi.startBrowserEnroll(person.id, language, 14);
      setProgress({
        speech_s: 0,
        target_s: started.target_s,
        sentence_text: started.sentence_text,
        sentence_fill: 0,
        level_dbfs: -60,
        dropped_s: 0,
      });
      const ctx = new AudioContext();
      const source = ctx.createMediaStreamSource(stream);
      const proc = ctx.createScriptProcessor(4096, 1, 1);
      const sink = ctx.createGain();
      sink.gain.value = 0;
      source.connect(proc);
      proc.connect(sink);
      sink.connect(ctx.destination);
      ctxRef.current = ctx;
      procRef.current = proc;
      sinkRef.current = sink;
      finishingRef.current = false;
      setRecording(true);

      proc.onaudioprocess = (ev) => {
        if (inflightRef.current) return;
        const raw = ev.inputBuffer.getChannelData(0);
        const pcm = downsampleTo16kPcm16(raw, ctx.sampleRate);
        inflightRef.current = true;
        void voiceApi
          .feedBrowserEnroll(person.id, pcm)
          .then((res) => {
            let done = false;
            for (const item of res.events || []) {
              if (item.type === "progress") {
                setProgress({
                  speech_s: Number(item.speech_s || 0),
                  target_s: Number(item.target_s || 14),
                  sentence_text: String(item.sentence_text || ""),
                  sentence_fill: Number(item.sentence_fill || 0),
                  level_dbfs: Number(item.level_dbfs ?? -60),
                  dropped_s: Number(item.dropped_s || 0),
                });
              } else if (item.type === "other_voice") {
                toast.info(copy.otherVoiceIgnored);
              } else if (item.type === "done") {
                done = true;
              }
            }
            if (done) void finishBrowser(true);
          })
          .catch(() => undefined)
          .finally(() => {
            inflightRef.current = false;
          });
      };
    } catch (err) {
      cleanupMic();
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const finishBrowser = async (save: boolean) => {
    if (finishingRef.current) return;
    finishingRef.current = true;
    cleanupMic();
    setSaving(true);
    try {
      const res = await voiceApi.finishBrowserEnroll(person.id, save);
      if (save && res.saved) {
        toast.success(copy.enrollmentSaved);
        onSaved();
        onClose();
      }
    } catch (err) {
      if (save) toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
      finishingRef.current = false;
    }
  };

  const startSatellite = async () => {
    if (!activeSatId) return;
    try {
      const res = await voiceApi.startSatEnroll(activeSatId, person.id, language, 14, true);
      setSatActive(true);
      setProgress({
        speech_s: 0,
        target_s: 14,
        sentence_text: res.sentence_text,
        sentence_fill: 0,
        level_dbfs: -60,
        dropped_s: 0,
      });
      if (res.prompt_error) toast.warning(res.prompt_error);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const stopSatellite = async (save: boolean) => {
    if (!activeSatId) return;
    setSaving(true);
    try {
      const res = await voiceApi.stopSatEnroll(activeSatId, save);
      setSatActive(false);
      if (save && res.saved) {
        toast.success(copy.enrollmentSaved);
        onSaved();
        onClose();
      }
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const uploadFile = async (file: File | null) => {
    if (!file) return;
    setSaving(true);
    try {
      await voiceApi.uploadSample(person.id, file);
      toast.success(copy.enrollmentSaved);
      onSaved();
      onClose();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const reopenSatelliteMic = async () => {
    if (!activeSatId) return;
    setReopening(true);
    try {
      await voiceApi.promptSatEnroll(activeSatId);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setReopening(false);
    }
  };

  const handleSheetOpenChange = (next: boolean) => {
    if (next) return;
    if (recording) void finishBrowser(false);
    else cleanupMic();
    if (satActive && activeSatId) {
      setSatActive(false);
      void voiceApi.stopSatEnroll(activeSatId, false).catch(() => undefined);
    }
    onClose();
  };

  const pct = Math.min(100, Math.round((progress.speech_s / Math.max(1, progress.target_s)) * 100));
  const meterPct = Math.max(0, Math.min(100, ((progress.level_dbfs + 60) / 54) * 100));

  return (
    <Sheet open={open} onOpenChange={handleSheetOpenChange}>
      <SheetContent className="w-full sm:max-w-lg overflow-y-auto px-4 pb-[calc(1.5rem+var(--klar-safe-bottom,env(safe-area-inset-bottom,0px)))]">
        <SheetHeader className="pe-10">
          <SheetTitle className="flex items-center gap-2">
            <span className="size-3 rounded-full" style={{ background: person.color }} />
            <span>{copy.enrollTitle}: {person.name}</span>
          </SheetTitle>
          <SheetDescription>{copy.readAloudHint}</SheetDescription>
        </SheetHeader>

        <div className="mt-4 flex flex-col gap-4 px-1">
          <Tabs value={mode} onValueChange={(v) => setMode(v as "browser" | "satellite" | "upload")}>
            <TabsList className="grid w-full grid-cols-3 gap-1">
              <TabsTrigger value="browser" aria-label={copy.enrollBrowserTab} className="min-w-0 gap-1 px-2 py-1.5 text-xs">
                <MicIcon className="size-3.5 shrink-0" />
                <span className="whitespace-nowrap">{language.startsWith("de") ? "Browser" : "Browser"}</span>
              </TabsTrigger>
              <TabsTrigger value="satellite" aria-label={copy.enrollSatelliteTab} className="min-w-0 gap-1 px-2 py-1.5 text-xs">
                <RadioIcon className="size-3.5 shrink-0" />
                <span className="whitespace-nowrap">{language.startsWith("de") ? "Satellit" : "Satellite"}</span>
              </TabsTrigger>
              <TabsTrigger value="upload" aria-label={copy.enrollUploadTab} className="min-w-0 gap-1 px-2 py-1.5 text-xs">
                <UploadIcon className="size-3.5 shrink-0" />
                <span className="whitespace-nowrap">{language.startsWith("de") ? "WAV-Datei" : "WAV File"}</span>
              </TabsTrigger>
            </TabsList>

            <TabsContent value="browser" className="mt-4 flex flex-col gap-4">
              {!browserMicSupported ? (
                <div className="rounded-xl border border-amber-500/35 bg-amber-500/10 p-4 text-sm">
                  <div className="flex items-start gap-2.5">
                    <AlertTriangleIcon className="mt-0.5 size-4 shrink-0 text-amber-400" />
                    <div className="flex flex-col gap-2">
                      <p className="font-medium text-foreground">{copy.browserMicUnavailableTitle}</p>
                      <p className="text-xs leading-relaxed text-muted-foreground">{copy.browserMicUnavailableBody}</p>
                      <div className="mt-1 flex flex-wrap gap-2">
                        {satellites.length > 0 ? (
                          <Button type="button" size="sm" onClick={() => setMode("satellite")}>
                            <RadioIcon className="size-3.5" />
                            {copy.switchToSatelliteTab}
                          </Button>
                        ) : null}
                        <Button type="button" size="sm" variant="outline" onClick={() => setMode("upload")}>
                          <UploadIcon className="size-3.5" />
                          {copy.switchToUploadTab}
                        </Button>
                      </div>
                    </div>
                  </div>
                </div>
              ) : null}

              {progress.sentence_text ? (
                <div className="rounded-xl border border-primary/30 bg-primary/5 p-4">
                  <p className="text-lg font-medium leading-snug">{progress.sentence_text}</p>
                  <div className="mt-3 h-2 w-full overflow-hidden rounded-full bg-foreground/15">
                    <div className="h-full bg-primary transition-all duration-150" style={{ width: `${pct}%` }} />
                  </div>
                  <div className="mt-2 flex items-center justify-between text-xs text-muted-foreground">
                    <span className="mono">{progress.speech_s.toFixed(1)}s / {progress.target_s.toFixed(0)}s ({pct}%)</span>
                    <div className="flex items-center gap-2">
                      <span>Mic</span>
                      <div className="h-1.5 w-16 overflow-hidden rounded-full bg-foreground/15">
                        <div className="h-full bg-emerald-500 transition-all duration-100" style={{ width: `${meterPct}%` }} />
                      </div>
                    </div>
                  </div>
                </div>
              ) : null}

              <div className="flex flex-wrap gap-2">
                {!recording ? (
                  <Button type="button" onClick={() => void startBrowser()} disabled={saving || !browserMicSupported}>
                    <MicIcon className="size-4" />
                    {copy.startRecording}
                  </Button>
                ) : (
                  <>
                    <Button type="button" onClick={() => void finishBrowser(true)} disabled={saving}>
                      <CheckCircle2Icon className="size-4" />
                      {copy.stopAndSave}
                    </Button>
                    <Button type="button" variant="outline" onClick={() => void finishBrowser(false)}>
                      {copy.cancel}
                    </Button>
                  </>
                )}
              </div>
            </TabsContent>

            <TabsContent value="satellite" className="mt-4 flex flex-col gap-4">
              {satellites.length === 0 ? (
                <p className="text-sm text-muted-foreground">{copy.satellitesEmpty}</p>
              ) : (
                <>
                  <select
                    className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm"
                    value={activeSatId}
                    onChange={(e) => setSatId(e.target.value)}
                    disabled={satActive}
                  >
                    {sortedSats.map((s) => (
                      <option key={s.entity_id} value={s.entity_id}>
                        {s.state === "idle" || s.state === "listening" ? "● " : "○ "}
                        {s.name} ({s.state})
                      </option>
                    ))}
                  </select>

                  {satActive && progress.sentence_text ? (
                    <div className="rounded-xl border border-primary/30 bg-primary/5 p-4">
                      <div className="mb-2 flex items-center gap-2">
                        <Badge variant="default">Live</Badge>
                        <span className="text-xs text-muted-foreground mono">
                          {progress.speech_s.toFixed(1)}s / {progress.target_s.toFixed(0)}s
                        </span>
                      </div>
                      <p className="text-lg font-medium leading-snug">{progress.sentence_text}</p>
                      <div className="mt-3 h-2 w-full overflow-hidden rounded-full bg-foreground/15">
                        <div className="h-full bg-primary transition-all duration-150" style={{ width: `${pct}%` }} />
                      </div>
                      <p className="mt-2.5 text-[11px] text-muted-foreground m-0">
                        {language.startsWith("de")
                          ? "Universeller Modus: Sprich nach dem Ton ODER sag einfach dein Wake-Word auf einem beliebigen Satelliten und lies den Satz laut vor."
                          : "Universal mode: speak after the prompt OR simply say your wake word on any satellite and read the sentence aloud."}
                      </p>
                    </div>
                  ) : null}

                  <div className="flex flex-wrap gap-2">
                    {!satActive ? (
                      <Button type="button" onClick={() => void startSatellite()} disabled={!activeSatId || saving}>
                        <RadioIcon className="size-4" />
                        {copy.enrollViaSat}
                      </Button>
                    ) : (
                      <>
                        <Button type="button" variant="secondary" disabled={reopening} onClick={() => void reopenSatelliteMic()}>
                          <RefreshCwIcon className={`size-4 ${reopening ? "animate-spin" : ""}`} />
                          {copy.reopenMic}
                        </Button>
                        <Button type="button" onClick={() => void stopSatellite(true)} disabled={saving}>
                          <CheckCircle2Icon className="size-4" />
                          {copy.stopAndSave}
                        </Button>
                        <Button type="button" variant="outline" onClick={() => void stopSatellite(false)}>
                          {copy.cancel}
                        </Button>
                      </>
                    )}
                  </div>
                </>
              )}
            </TabsContent>

            <TabsContent value="upload" className="mt-4 flex flex-col gap-3">
              <label className="flex cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border-2 border-dashed border-border/80 bg-muted/20 p-6 text-center hover:border-primary/60 transition">
                <UploadIcon className="size-6 text-muted-foreground" />
                <span className="text-sm font-medium">{copy.uploadWav} (.wav)</span>
                <input
                  type="file"
                  accept=".wav,audio/wav"
                  className="hidden"
                  disabled={saving}
                  onChange={(e) => {
                    void uploadFile(e.target.files?.[0] || null);
                    e.currentTarget.value = "";
                  }}
                />
              </label>
            </TabsContent>
          </Tabs>
        </div>
      </SheetContent>
    </Sheet>
  );
}
