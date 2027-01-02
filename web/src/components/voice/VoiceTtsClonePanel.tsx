import { AudioLinesIcon, MicIcon, PlayIcon, SaveIcon, SparklesIcon, SquareIcon, UploadIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { Messages } from "../../i18n";
import {
  voiceApi,
  type SessionRecord,
  type TtsEngineCapabilities,
  type TtsEngineKind,
  type VoiceSettings,
} from "./voiceApi";
import { blobToBase64, isBrowserMicSupported, startMicWavRecorder, type MicRecorderHandle } from "./wavRecorder";

export function VoiceTtsClonePanel({
  activeCaps,
  resolvedEngine,
  form,
  msg,
  de,
  testText,
  onQuickSwitch,
  onPlayBlob,
  onSaved,
}: {
  activeCaps: TtsEngineCapabilities;
  resolvedEngine: TtsEngineKind;
  form: VoiceSettings;
  msg: Messages;
  de: boolean;
  testText: string;
  onQuickSwitch: (eng: TtsEngineKind, model: string, voice: string) => void;
  onPlayBlob: (res: { blob: Blob; engine: string; voice: string; ttfbMs: number; totalMs: number; cache: string }) => Promise<void>;
  onSaved: (engine: TtsEngineKind, model: string, voiceId: string) => void;
}) {
  const micSupported = isBrowserMicSupported();
  const [source, setSource] = useState<"mic" | "upload" | "session">(micSupported ? "mic" : "upload");
  const [name, setName] = useState("");
  const [refText, setRefText] = useState("");
  const [wavB64, setWavB64] = useState<string | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [durationMs, setDurationMs] = useState(0);
  const [fileName, setFileName] = useState("");
  const [sessions, setSessions] = useState<SessionRecord[]>([]);
  const [sessionId, setSessionId] = useState("");
  const [recording, setRecording] = useState(false);
  const [recSec, setRecSec] = useState(0);
  const [recLevel, setRecLevel] = useState(0);
  const [busy, setBusy] = useState<"test" | "save" | null>(null);
  const recorderRef = useRef<MicRecorderHandle | null>(null);
  const recTimerRef = useRef<number | null>(null);
  const wavInputRef = useRef<HTMLInputElement | null>(null);
  const previewUrlRef = useRef<string | null>(null);
  const stoppingRef = useRef(false);

  useEffect(() => {
    previewUrlRef.current = previewUrl;
  }, [previewUrl]);

  useEffect(() => {
    return () => {
      if (recTimerRef.current !== null) {
        window.clearInterval(recTimerRef.current);
        recTimerRef.current = null;
      }
      if (recorderRef.current) {
        const h = recorderRef.current;
        recorderRef.current = null;
        void h.stop().catch(() => {});
      }
      if (previewUrlRef.current) {
        URL.revokeObjectURL(previewUrlRef.current);
        previewUrlRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    if (source === "session" && sessions.length === 0) {
      let alive = true;
      void voiceApi
        .sessions(30)
        .then((list) => {
          if (alive) setSessions(list.filter((s) => s.has_clean_audio && !s.summary.rejected));
        })
        .catch(() => {});
      return () => {
        alive = false;
      };
    }
  }, [source, sessions.length]);

  const stopMic = async () => {
    if (stoppingRef.current || !recorderRef.current) return;
    stoppingRef.current = true;
    try {
      if (recTimerRef.current !== null) {
        window.clearInterval(recTimerRef.current);
        recTimerRef.current = null;
      }
      setRecording(false);
      setRecLevel(0);
      const handle = recorderRef.current;
      recorderRef.current = null;
      const res = await handle.stop();
      if (previewUrlRef.current) URL.revokeObjectURL(previewUrlRef.current);
      const nextUrl = URL.createObjectURL(res.blob);
      setWavB64(res.base64);
      setPreviewUrl(nextUrl);
      setDurationMs(res.durationMs);
      setFileName(de ? `Mikrofon (${(res.durationMs / 1000).toFixed(1)} s)` : `Mic (${(res.durationMs / 1000).toFixed(1)} s)`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      stoppingRef.current = false;
    }
  };

  if (!activeCaps.supports_voice_cloning) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-amber-500/35 bg-amber-500/10 p-4">
        <div>
          <p className="font-semibold text-foreground m-0">
            {msg.voiceTtsCloneUnsupported} ({activeCaps.model})
          </p>
          <p className="text-[11px] text-muted-foreground mt-1 mb-0">
            {de
              ? "Zero-Shot Voice Cloning wird von NeuTTS-Mini, MingTTS, QwenTTS und PocketTTS unterstützt."
              : "Zero-shot Voice Cloning is supported by NeuTTS-Mini, MingTTS, QwenTTS, and PocketTTS."}
          </p>
        </div>
        <Button type="button" size="sm" onClick={() => onQuickSwitch("neutts_mini", "neutts-mini", "lena")}>
          <SparklesIcon className="size-3.5" />
          {de ? "Zu NeuTTS-Mini wechseln" : "Switch to NeuTTS-Mini"}
        </Button>
      </div>
    );
  }

  const toggleMic = async () => {
    if (recorderRef.current) {
      await stopMic();
      return;
    }
    try {
      const handle = await startMicWavRecorder((lvl) => setRecLevel(lvl));
      recorderRef.current = handle;
      setRecSec(0);
      setRecording(true);
      let ticks = 0;
      recTimerRef.current = window.setInterval(() => {
        ticks += 1;
        const elapsed = ticks * 0.1;
        setRecSec(elapsed);
        if (elapsed >= 15) void stopMic();
      }, 100);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const handleWavFile = async (file: File) => {
    try {
      if (file.size > 5 * 1024 * 1024) throw new Error(de ? "WAV max. 5 MB" : "WAV must be under 5 MB");
      const b64 = await blobToBase64(file);
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      setWavB64(b64);
      setPreviewUrl(URL.createObjectURL(file));
      setDurationMs(0);
      setFileName(file.name);
      if (!name.trim()) setName(file.name.replace(/\.wav$/i, ""));
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const runAction = async (save: boolean) => {
    const hasAudio = source === "session" ? Boolean(sessionId) : Boolean(wavB64);
    if (!hasAudio) {
      toast.error(de ? "Bitte zuerst Referenz-Audio auswählen" : "Please record, upload, or select reference audio first");
      return;
    }
    if (save && !name.trim()) {
      toast.error(de ? "Bitte einen Namen angeben" : "Please enter a voice name");
      return;
    }
    setBusy(save ? "save" : "test");
    try {
      if (save) {
        const res = await voiceApi.saveTtsVoice({
          name: name.trim(),
          kind: "cloned",
          engine: resolvedEngine,
          model: form.tts_model || activeCaps.model,
          language: form.default_language || "de",
          speed: form.tts_speed ?? 1.05,
          reference_text: refText.trim() || undefined,
          reference_audio_base64: source === "session" ? undefined : wavB64 || undefined,
          session_id: source === "session" ? sessionId : undefined,
          activate: true,
        });
        toast.success(de ? `Stimme „${res.voice.name}“ geklont & aktiviert` : `Cloned voice "${res.voice.name}" saved & activated`);
        onSaved(res.voice.engine, res.voice.model, `saved:${res.voice.id}`);
      } else {
        const res = await voiceApi.synthesizeTts({
          text: testText.trim() || (de ? "Hallo, das ist meine geklonte Klar Stimme." : "Hello, this is my cloned Klar voice."),
          engine: resolvedEngine,
          model: form.tts_model || activeCaps.model,
          language: form.default_language || "de",
          speed: form.tts_speed ?? 1.05,
          bypass_cache: true,
          reference_text: refText.trim() || undefined,
          reference_audio_base64: source === "session" ? undefined : wavB64 || undefined,
          session_id: source === "session" ? sessionId : undefined,
        });
        await onPlayBlob(res);
      }
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      <div className="flex flex-col gap-3 rounded-xl border border-border/60 bg-background/50 p-3.5">
        <div className="flex flex-wrap gap-1.5">
          {(
            [
              { id: "mic", label: msg.voiceTtsCloneMic, icon: MicIcon },
              { id: "upload", label: msg.voiceTtsCloneUpload, icon: UploadIcon },
              { id: "session", label: msg.voiceTtsCloneRecording, icon: AudioLinesIcon },
            ] as const
          ).map((s) => {
            const Icon = s.icon;
            return (
              <button
                key={s.id}
                type="button"
                onClick={() => setSource(s.id)}
                className={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-[11px] transition ${
                  source === s.id
                    ? "border-emerald-500/50 bg-emerald-500/15 text-foreground font-medium"
                    : "border-border/50 text-muted-foreground hover:text-foreground"
                }`}
              >
                <Icon className="size-3.5" />
                {s.label}
              </button>
            );
          })}
        </div>

        {source === "mic" ? (
          micSupported ? (
            <div className="flex flex-col gap-2.5 rounded-lg border border-border/50 bg-muted/15 p-3">
              <div className="flex items-center justify-between gap-2">
                <Button type="button" size="sm" variant={recording ? "destructive" : "default"} onClick={() => void toggleMic()}>
                  {recording ? <SquareIcon className="size-3.5" /> : <MicIcon className="size-3.5" />}
                  {recording
                    ? `${de ? "Stoppen" : "Stop"} (${recSec.toFixed(1)}s)`
                    : de
                      ? "3–10 s aufnehmen"
                      : "Record 3–10s sample"}
                </Button>
                <span className="mono text-[11px] text-muted-foreground">
                  {durationMs > 0 ? `${(durationMs / 1000).toFixed(1)} s WAV` : "24 kHz Mono"}
                </span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted/50">
                <div className="h-full bg-emerald-400 transition-all duration-75" style={{ width: `${Math.round(recLevel * 100)}%` }} />
              </div>
              {previewUrl ? (
                <audio controls src={previewUrl} className="h-8 w-full">
                  <track kind="captions" />
                </audio>
              ) : null}
            </div>
          ) : (
            <div className="flex flex-col gap-2.5 rounded-lg border border-amber-500/35 bg-amber-500/10 p-3 text-xs">
              <p className="font-medium text-foreground m-0">
                {de
                  ? "Browser-Mikrofon erfordert HTTPS oder localhost"
                  : "Browser microphone requires HTTPS or localhost"}
              </p>
              <p className="text-[11px] text-muted-foreground m-0 leading-relaxed">
                {de
                  ? "Über unverschlüsseltes HTTP im LAN oder Home-Assistant-Ingress blockieren Browser den direkten Mikrofonzugriff. Nutze stattdessen einfach eine vorhandene Klar-Satelliten-Aufnahme oder lade eine WAV-Datei hoch."
                  : "Browsers block direct microphone access over plain HTTP on LAN or Home Assistant Ingress. Use an existing Klar satellite recording or upload a WAV file instead."}
              </p>
              <div className="flex flex-wrap gap-2 pt-0.5">
                <Button type="button" size="sm" variant="outline" onClick={() => setSource("upload")}>
                  <UploadIcon className="size-3.5" />
                  {msg.voiceTtsCloneUpload}
                </Button>
                <Button type="button" size="sm" variant="outline" onClick={() => setSource("session")}>
                  <AudioLinesIcon className="size-3.5" />
                  {msg.voiceTtsCloneRecording}
                </Button>
              </div>
            </div>
          )
        ) : null}

        {source === "upload" ? (
          <div className="flex flex-col gap-2 rounded-lg border border-dashed border-border/70 bg-muted/10 p-4 text-center">
            <input
              ref={wavInputRef}
              type="file"
              accept="audio/wav,.wav"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleWavFile(f);
                e.target.value = "";
              }}
            />
            <Button type="button" size="sm" variant="outline" className="mx-auto" onClick={() => wavInputRef.current?.click()}>
              <UploadIcon className="size-3.5" />
              {de ? "WAV-Datei wählen (3–15 s)" : "Choose WAV file (3–15s)"}
            </Button>
            {fileName ? <span className="mono text-[11px] text-emerald-300">{fileName}</span> : null}
            {previewUrl ? (
              <audio controls src={previewUrl} className="h-8 w-full mt-1">
                <track kind="captions" />
              </audio>
            ) : null}
          </div>
        ) : null}

        {source === "session" ? (
          <div className="flex flex-col gap-2">
            <label className="text-muted-foreground font-medium">
              {de ? "Saubere Klar-Aufnahme wählen" : "Select a clean Klar recording"}
            </label>
            <select
              className="voice-select rounded-md border border-input bg-background text-xs"
              value={sessionId}
              onChange={(e) => {
                const sid = e.target.value;
                setSessionId(sid);
                const found = sessions.find((s) => s.id === sid);
                if (found) {
                  if (found.transcript) setRefText(found.transcript);
                  if (!name.trim() && found.summary.speaker?.name) setName(`${found.summary.speaker.name} Klon`);
                }
              }}
            >
              <option value="">{de ? "— Aufnahme auswählen —" : "— Select recording —"}</option>
              {sessions.map((s) => (
                <option key={s.id} value={s.id}>
                  {(s.summary.speaker?.name || "Speaker")} · {s.summary.trimmed_speech_s.toFixed(1)}s · „{s.transcript.slice(0, 44)}“
                </option>
              ))}
            </select>
          </div>
        ) : null}
      </div>

      <div className="flex flex-col justify-between gap-3 rounded-xl border border-border/60 bg-background/50 p-3.5">
        <div className="flex flex-col gap-2.5">
          <div className="flex flex-col gap-1">
            <label htmlFor="clone-voice-name" className="text-muted-foreground font-medium">
              {msg.voiceTtsCloneName}
            </label>
            <Input id="clone-voice-name" value={name} onChange={(e) => setName(e.target.value)} placeholder={de ? "z. B. Lars Assistent" : "e.g. Alex Assistant"} />
          </div>
          <div className="flex flex-col gap-1">
            <label htmlFor="clone-ref-text" className="text-muted-foreground font-medium">
              {msg.voiceTtsCloneRefText}
            </label>
            <Input
              id="clone-ref-text"
              value={refText}
              onChange={(e) => setRefText(e.target.value)}
              placeholder={de ? "Exakter Satz aus der Aufnahme…" : "Exact words spoken in the reference clip…"}
            />
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2 pt-2 border-t border-border/40">
          <Button type="button" size="sm" variant="outline" disabled={busy !== null} onClick={() => void runAction(false)}>
            <PlayIcon className="size-3.5" />
            {busy === "test" ? "…" : msg.voiceTtsPreview}
          </Button>
          <Button type="button" size="sm" disabled={busy !== null} onClick={() => void runAction(true)}>
            <SaveIcon className="size-3.5" />
            {busy === "save" ? "…" : msg.voiceTtsSaveActivate}
          </Button>
        </div>
      </div>
    </div>
  );
}
