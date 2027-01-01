import {
  AudioLinesIcon,
  BookmarkIcon,
  CheckIcon,
  DownloadIcon,
  FolderOpenIcon,
  MicIcon,
  PlayIcon,
  RefreshCwIcon,
  SparklesIcon,
  Trash2Icon,
  Wand2Icon,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { VoiceTtsClonePanel } from "./VoiceTtsClonePanel";
import { VoiceTtsDesignPanel } from "./VoiceTtsDesignPanel";
import {
  voiceApi,
  type SavedTtsVoice,
  type StandardVoicePreset,
  type TtsEngineCapabilities,
  type TtsEngineKind,
  type TtsVoicesResponse,
  type VoiceSettings,
  type VoiceStatus,
} from "./voiceApi";

type StudioTab = "standard" | "saved" | "clone" | "design";

export function VoiceTtsStudioCard({
  status,
  form,
  setField,
  de,
  testText,
  onRefresh,
  onPlayResult,
}: {
  status: VoiceStatus;
  form: VoiceSettings;
  setField: <K extends keyof VoiceSettings>(k: K, v: VoiceSettings[K]) => void;
  de: boolean;
  testText: string;
  onRefresh: () => void;
  onPlayResult: (info: string) => void;
}) {
  const [tab, setTab] = useState<StudioTab>("standard");
  const [data, setData] = useState<TtsVoicesResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [engineFilter, setEngineFilter] = useState<string>("all");
  const [search, setSearch] = useState("");
  const importInputRef = useRef<HTMLInputElement | null>(null);

  const loadVoices = async () => {
    setLoading(true);
    try {
      setData(await voiceApi.ttsVoices());
    } catch {
      // Fallback to status.tts snapshot
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    let active = true;
    void voiceApi
      .ttsVoices()
      .then((res) => {
        if (active) setData(res);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [status.tts?.saved_voices?.length, status.tts?.active_engine]);

  const standardVoices = useMemo<StandardVoicePreset[]>(
    () => data?.standard_voices ?? status.tts?.standard_voices ?? [],
    [data?.standard_voices, status.tts?.standard_voices],
  );
  const savedVoices: SavedTtsVoice[] = data?.saved_voices ?? status.tts?.saved_voices ?? [];
  const capabilities = useMemo<TtsEngineCapabilities[]>(
    () => data?.capabilities ?? status.tts?.capabilities ?? [],
    [data?.capabilities, status.tts?.capabilities],
  );

  const resolvedEngine = (
    form.tts_engine && form.tts_engine !== "auto"
      ? form.tts_engine
      : data?.resolved_engine || status.tts?.active_engine || "neutts_mini"
  ) as TtsEngineKind;

  const activeCaps = useMemo<TtsEngineCapabilities>(() => {
    const found = capabilities.find((c) => c.engine === resolvedEngine);
    return (
      found ?? {
        engine: resolvedEngine,
        model: form.tts_model || "neutts-mini",
        supports_standard_voices: true,
        supports_voice_cloning: resolvedEngine !== "kokoro",
        supports_voice_design: resolvedEngine === "qwentts",
        supports_streaming: true,
        supports_speed: resolvedEngine === "kokoro" || resolvedEngine === "qwentts",
      }
    );
  }, [capabilities, resolvedEngine, form.tts_model]);

  const filteredStandard = useMemo(() => {
    const q = search.trim().toLowerCase();
    return standardVoices.filter((v) => {
      if (engineFilter === "active" && v.engine !== resolvedEngine) return false;
      if (engineFilter !== "all" && engineFilter !== "active" && v.engine !== engineFilter) return false;
      if (!q) return true;
      return (
        v.id.toLowerCase().includes(q) ||
        v.label.toLowerCase().includes(q) ||
        v.language.toLowerCase().includes(q) ||
        v.engine.toLowerCase().includes(q)
      );
    });
  }, [standardVoices, engineFilter, resolvedEngine, search]);

  const playBlob = async (res: { blob: Blob; engine: string; voice: string; ttfbMs: number; totalMs: number; cache: string }) => {
    onPlayResult(`${res.engine} (${res.voice || "default"}) · TTFB ${res.ttfbMs}ms · Total ${res.totalMs}ms · cache=${res.cache}`);
    const url = URL.createObjectURL(res.blob);
    const audio = new Audio(url);
    audio.onended = () => URL.revokeObjectURL(url);
    await audio.play();
  };

  const previewStandard = async (v: StandardVoicePreset) => {
    setBusyKey(`play-std-${v.engine}-${v.id}`);
    try {
      const res = await voiceApi.synthesizeTts({
        text: testText.trim() || (de ? "Hallo, ich bin deine Klar Stimme." : "Hello, this is your Klar voice."),
        engine: v.engine as TtsEngineKind,
        model: v.model,
        voice: v.id,
        language: v.language === "multi" ? form.default_language || "de" : v.language,
        speed: form.tts_speed ?? 1.05,
        accelerator: form.tts_accelerator || "auto",
      });
      await playBlob(res);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const applyStandard = async (v: StandardVoicePreset) => {
    setBusyKey(`use-std-${v.engine}-${v.id}`);
    try {
      setField("tts_engine", v.engine as TtsEngineKind);
      setField("tts_model", v.model);
      setField("tts_voice", v.id);
      await voiceApi.patchSettings({ tts_engine: v.engine as TtsEngineKind, tts_model: v.model, tts_voice: v.id });
      toast.success(de ? `Stimme „${v.id}“ aktiviert` : `Voice "${v.id}" activated`);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const bookmarkStandard = async (v: StandardVoicePreset) => {
    setBusyKey(`save-std-${v.engine}-${v.id}`);
    try {
      await voiceApi.saveTtsVoice({
        name: v.label,
        kind: "standard",
        engine: v.engine,
        model: v.model,
        language: v.language === "multi" ? form.default_language || "de" : v.language,
        speed: form.tts_speed ?? 1.05,
        base_voice: v.id,
      });
      toast.success(de ? `„${v.label}“ gespeichert` : `Saved "${v.label}"`);
      await loadVoices();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const activateSaved = async (sv: SavedTtsVoice) => {
    setBusyKey(`act-${sv.id}`);
    try {
      const res = await voiceApi.activateTtsVoice(sv.id);
      setField("tts_engine", res.settings.tts_engine);
      setField("tts_model", res.settings.tts_model);
      setField("tts_voice", res.settings.tts_voice);
      setField("tts_speed", res.settings.tts_speed);
      toast.success(de ? `Stimme „${sv.name}“ geladen` : `Loaded voice "${sv.name}"`);
      await loadVoices();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const previewSaved = async (sv: SavedTtsVoice) => {
    setBusyKey(`play-sv-${sv.id}`);
    try {
      const res = await voiceApi.synthesizeTts({
        text: testText.trim() || (de ? "Hallo, das ist meine gespeicherte Klar Stimme." : "Hello, this is my saved Klar voice."),
        saved_voice_id: sv.id,
        language: sv.language || form.default_language || "de",
        accelerator: form.tts_accelerator || "auto",
      });
      await playBlob(res);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const exportSaved = async (sv: SavedTtsVoice) => {
    try {
      const json = await voiceApi.exportTtsVoice(sv.id);
      const blob = new Blob([JSON.stringify(json, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `klar-voice-${sv.id}.json`;
      a.click();
      URL.revokeObjectURL(url);
      toast.success(de ? `Stimme „${sv.name}“ exportiert` : `Exported "${sv.name}"`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const deleteSaved = async (sv: SavedTtsVoice) => {
    setBusyKey(`del-${sv.id}`);
    try {
      await voiceApi.deleteTtsVoice(sv.id);
      toast.success(de ? `Stimme „${sv.name}“ gelöscht` : `Deleted "${sv.name}"`);
      await loadVoices();
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyKey(null);
    }
  };

  const handleImportJson = async (file: File) => {
    try {
      const p = JSON.parse(await file.text()) as Record<string, unknown>;
      if (!p.name || !p.kind || !p.engine) throw new Error(de ? "Ungültige Stimm-Datei" : "Invalid voice profile JSON");
      await voiceApi.saveTtsVoice({
        id: typeof p.id === "string" ? p.id : undefined,
        name: String(p.name),
        kind: p.kind as "standard" | "cloned" | "designed",
        engine: String(p.engine),
        model: typeof p.model === "string" ? p.model : undefined,
        language: typeof p.language === "string" ? p.language : form.default_language || "de",
        speed: typeof p.speed === "number" ? p.speed : 1.05,
        base_voice: typeof p.base_voice === "string" ? p.base_voice : undefined,
        instruct: typeof p.instruct === "string" ? p.instruct : undefined,
        reference_text: typeof p.reference_text === "string" ? p.reference_text : undefined,
        reference_audio_base64: typeof p.reference_audio_base64 === "string" ? p.reference_audio_base64 : undefined,
      });
      toast.success(de ? `Stimme „${String(p.name)}“ importiert` : `Imported "${String(p.name)}"`);
      await loadVoices();
      onRefresh();
      setTab("saved");
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const quickSwitch = async (eng: TtsEngineKind, model: string, voice: string) => {
    setField("tts_engine", eng);
    setField("tts_model", model);
    setField("tts_voice", voice);
    try {
      await voiceApi.patchSettings({ tts_engine: eng, tts_model: model, tts_voice: voice });
      toast.success(de ? `Auf ${model} gewechselt` : `Switched to ${model}`);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const onProfileSaved = (eng: TtsEngineKind, model: string, voiceId: string) => {
    setField("tts_engine", eng);
    setField("tts_model", model);
    setField("tts_voice", voiceId);
    void loadVoices();
    onRefresh();
    setTab("saved");
  };

  const kindBadgeClass = (k: SavedTtsVoice["kind"]) =>
    k === "cloned"
      ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
      : k === "designed"
        ? "border-violet-500/40 bg-violet-500/10 text-violet-300"
        : "border-cyan-500/40 bg-cyan-500/10 text-cyan-300";

  return (
    <Card className="overflow-hidden border-border/70 bg-gradient-to-b from-card via-card to-background/80">
      <CardHeader className="pb-3 border-b border-border/50 bg-gradient-to-r from-primary/8 via-transparent to-cyan-500/8">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <AudioLinesIcon className="size-4 text-primary" />
              {de ? "TTS Voice Studio · Stimmen, Cloning & Voice Design" : "TTS Voice Studio · Voices, Cloning & Voice Design"}
            </CardTitle>
            <CardDescription>
              {de
                ? "Standardstimmen wählen, Stimmen in Sekunden klonen, Stimmstile designen und deine Stimmen-Bibliothek speichern oder laden."
                : "Select standard voices, clone voices in seconds, design voices by prompt, and save/load your voice library."}
            </CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <Badge variant="outline" className="mono text-[10px] border-cyan-500/35 bg-cyan-500/10 text-cyan-300">
              {de ? "Aktiv:" : "Active:"} {form.tts_voice || "lena"}
            </Badge>
            <Badge
              variant="outline"
              className={`text-[10px] ${
                activeCaps.supports_voice_cloning
                  ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300"
                  : "border-border/60 text-muted-foreground opacity-70"
              }`}
            >
              Cloning {activeCaps.supports_voice_cloning ? "✓" : "—"}
            </Badge>
            <Badge
              variant="outline"
              className={`text-[10px] ${
                activeCaps.supports_voice_design
                  ? "border-violet-500/40 bg-violet-500/10 text-violet-300"
                  : "border-border/60 text-muted-foreground opacity-70"
              }`}
            >
              Voice Design {activeCaps.supports_voice_design ? "✓" : "—"}
            </Badge>
            <input
              ref={importInputRef}
              type="file"
              accept="application/json,.json"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleImportJson(f);
                e.target.value = "";
              }}
            />
            <Button type="button" size="sm" variant="outline" className="h-7 px-2.5 text-[11px]" onClick={() => importInputRef.current?.click()}>
              <FolderOpenIcon className="size-3.5" />
              {de ? "Laden (.json)" : "Import (.json)"}
            </Button>
            <Button type="button" size="sm" variant="ghost" className="h-7 w-7 p-0" disabled={loading} onClick={() => void loadVoices()}>
              <RefreshCwIcon className={`size-3.5 ${loading ? "animate-spin" : ""}`} />
            </Button>
          </div>
        </div>

        <div className="mt-3 flex flex-wrap gap-1.5" role="tablist">
          {(
            [
              { id: "standard", icon: SparklesIcon, label: de ? "Standard-Stimmen" : "Standard Voices", count: standardVoices.length },
              { id: "saved", icon: BookmarkIcon, label: de ? "Gespeicherte Stimmen" : "Saved Voices", count: savedVoices.length },
              { id: "clone", icon: MicIcon, label: "Voice Cloning", supported: activeCaps.supports_voice_cloning },
              { id: "design", icon: Wand2Icon, label: "Voice Design", supported: activeCaps.supports_voice_design },
            ] as const
          ).map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={tab === item.id}
                onClick={() => setTab(item.id)}
                className={`inline-flex items-center gap-1.5 whitespace-nowrap shrink-0 rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
                  tab === item.id
                    ? "border-primary/60 bg-primary/15 text-foreground shadow-sm"
                    : "border-border/60 bg-background/50 text-muted-foreground hover:border-border hover:text-foreground"
                }`}
              >
                <Icon className="size-3.5 shrink-0" />
                <span>{item.label}</span>
                {"count" in item ? (
                  <span className="mono whitespace-nowrap shrink-0 rounded-full bg-muted/60 px-1.5 text-[10px]">{item.count}</span>
                ) : (
                  <span className={`size-1.5 shrink-0 rounded-full ${item.supported ? "bg-emerald-400" : "bg-muted-foreground/40"}`} />
                )}
              </button>
            );
          })}
        </div>
      </CardHeader>

      <CardContent className="pt-4 text-xs">
        {tab === "standard" ? (
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap gap-1.5">
                {[
                  { id: "all", label: de ? "Alle" : "All" },
                  { id: "active", label: de ? `Aktiv (${resolvedEngine})` : `Active (${resolvedEngine})` },
                  { id: "neutts_mini", label: "NeuTTS-Mini" },
                  { id: "ming_tts", label: "MingTTS" },
                  { id: "kokoro", label: "Kokoro ONNX" },
                  { id: "qwentts", label: "QwenTTS" },
                ].map((f) => (
                  <button
                    key={f.id}
                    type="button"
                    onClick={() => setEngineFilter(f.id)}
                    className={`rounded-full border px-2.5 py-1 text-[11px] transition ${
                      engineFilter === f.id
                        ? "border-primary/60 bg-primary/15 text-foreground font-medium"
                        : "border-border/50 bg-background/40 text-muted-foreground hover:text-foreground"
                    }`}
                  >
                    {f.label}
                  </button>
                ))}
              </div>
              <Input className="h-8 w-48 text-xs" value={search} onChange={(e) => setSearch(e.target.value)} placeholder={de ? "Stimme suchen…" : "Search voice…"} />
            </div>

            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
              {filteredStandard.map((v) => {
                const isActive = form.tts_voice === v.id && (form.tts_engine === v.engine || resolvedEngine === v.engine);
                return (
                  <div
                    key={`${v.engine}-${v.model}-${v.id}`}
                    className={`flex flex-col justify-between gap-2.5 rounded-xl border p-3 transition ${
                      isActive ? "border-primary/60 bg-primary/10 shadow-sm" : "border-border/60 bg-background/50 hover:border-border"
                    }`}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5">
                          <span className="truncate font-semibold text-foreground">{v.label}</span>
                          {v.from_server ? <span className="size-1.5 rounded-full bg-emerald-400 shrink-0" /> : null}
                        </div>
                        <span className="mono text-[10px] text-muted-foreground">
                          {v.model} · {v.id}
                        </span>
                      </div>
                      <Badge variant="outline" className="mono h-5 px-1.5 text-[10px] uppercase shrink-0">
                        {v.language}
                      </Badge>
                    </div>
                    <div className="flex items-center justify-between gap-1.5">
                      <div className="flex items-center gap-1 text-[10px] text-muted-foreground">
                        <span className="rounded bg-muted/50 px-1.5 py-0.5">{v.gender}</span>
                        <span className="rounded bg-muted/50 px-1.5 py-0.5">{v.style}</span>
                      </div>
                      <div className="flex items-center gap-1">
                        <Button type="button" size="sm" variant="ghost" className="h-7 px-2" disabled={!v.available || busyKey === `play-std-${v.engine}-${v.id}`} onClick={() => void previewStandard(v)}>
                          <PlayIcon className="size-3" />
                        </Button>
                        <Button type="button" size="sm" variant="ghost" className="h-7 px-2" disabled={busyKey === `save-std-${v.engine}-${v.id}`} onClick={() => void bookmarkStandard(v)}>
                          <BookmarkIcon className="size-3" />
                        </Button>
                        <Button type="button" size="sm" variant={isActive ? "secondary" : "outline"} className="h-7 px-2.5 text-[11px]" disabled={!v.available || busyKey === `use-std-${v.engine}-${v.id}`} onClick={() => void applyStandard(v)}>
                          {isActive ? <CheckIcon className="size-3 text-emerald-400" /> : null}
                          {isActive ? (de ? "Aktiv" : "Active") : de ? "Wählen" : "Select"}
                        </Button>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        ) : null}

        {tab === "saved" ? (
          savedVoices.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border/70 bg-muted/10 p-8 text-center">
              <BookmarkIcon className="size-7 text-muted-foreground/60" />
              <p className="font-medium text-foreground m-0">{de ? "Noch keine Stimmen gespeichert" : "No saved voices yet"}</p>
              <div className="flex flex-wrap gap-2">
                <Button type="button" size="sm" variant="outline" onClick={() => setTab("clone")}>
                  <MicIcon className="size-3.5" /> Voice Cloning
                </Button>
                <Button type="button" size="sm" variant="outline" onClick={() => setTab("design")}>
                  <Wand2Icon className="size-3.5" /> Voice Design
                </Button>
                <Button type="button" size="sm" variant="outline" onClick={() => importInputRef.current?.click()}>
                  <FolderOpenIcon className="size-3.5" /> {de ? "JSON laden" : "Import JSON"}
                </Button>
              </div>
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
              {savedVoices.map((sv) => {
                const isActive = form.tts_voice === `saved:${sv.id}` || form.tts_voice === sv.id;
                return (
                  <div
                    key={sv.id}
                    className={`flex flex-col justify-between gap-2.5 rounded-xl border p-3.5 transition ${
                      isActive ? "border-primary/60 bg-primary/10 shadow-sm" : "border-border/60 bg-background/55"
                    }`}
                  >
                    <div className="flex flex-col gap-1.5">
                      <div className="flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <span className="truncate font-semibold text-foreground block">{sv.name}</span>
                          <span className="mono text-[10px] text-muted-foreground">
                            {sv.engine} · {sv.model} · {sv.language.toUpperCase()}
                          </span>
                        </div>
                        <Badge variant="outline" className={`h-5 px-1.5 text-[10px] shrink-0 ${kindBadgeClass(sv.kind)}`}>
                          {sv.kind === "cloned" ? (de ? "Geklont" : "Cloned") : sv.kind === "designed" ? "Design" : "Preset"}
                        </Badge>
                      </div>
                      {sv.reference_duration_ms ? (
                        <span className="text-[11px] text-emerald-300/90">
                          {(sv.reference_duration_ms / 1000).toFixed(1)} s {de ? "Ref" : "ref"}
                          {sv.reference_text ? ` · „${sv.reference_text.slice(0, 44)}${sv.reference_text.length > 44 ? "…" : ""}“` : ""}
                        </span>
                      ) : null}
                      {sv.instruct ? <span className="text-[11px] text-violet-300/90 line-clamp-2">„{sv.instruct}“</span> : null}
                      {sv.base_voice && sv.kind === "standard" ? <span className="mono text-[11px] text-muted-foreground">voice={sv.base_voice}</span> : null}
                    </div>
                    <div className="flex items-center justify-between gap-1.5 pt-1 border-t border-border/40">
                      <div className="flex items-center gap-1">
                        <Button type="button" size="sm" variant="ghost" className="h-7 px-2" disabled={busyKey === `play-sv-${sv.id}`} onClick={() => void previewSaved(sv)}>
                          <PlayIcon className="size-3.5" />
                        </Button>
                        <Button type="button" size="sm" variant="ghost" className="h-7 px-2" onClick={() => void exportSaved(sv)}>
                          <DownloadIcon className="size-3.5" />
                        </Button>
                        <Button type="button" size="sm" variant="ghost" className="h-7 px-2 text-destructive/80 hover:text-destructive" disabled={busyKey === `del-${sv.id}`} onClick={() => void deleteSaved(sv)}>
                          <Trash2Icon className="size-3.5" />
                        </Button>
                      </div>
                      <Button type="button" size="sm" variant={isActive ? "secondary" : "default"} className="h-7 px-3 text-[11px]" disabled={busyKey === `act-${sv.id}`} onClick={() => void activateSaved(sv)}>
                        {isActive ? <CheckIcon className="size-3 text-emerald-400" /> : null}
                        {isActive ? (de ? "Aktiv" : "Active") : de ? "Laden" : "Load"}
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          )
        ) : null}

        {tab === "clone" ? (
          <VoiceTtsClonePanel
            activeCaps={activeCaps}
            resolvedEngine={resolvedEngine}
            form={form}
            de={de}
            testText={testText}
            onQuickSwitch={(eng, mdl, v) => void quickSwitch(eng, mdl, v)}
            onPlayBlob={playBlob}
            onSaved={onProfileSaved}
          />
        ) : null}

        {tab === "design" ? (
          <VoiceTtsDesignPanel
            activeCaps={activeCaps}
            resolvedEngine={resolvedEngine}
            form={form}
            de={de}
            testText={testText}
            onQuickSwitch={(eng, mdl, v) => void quickSwitch(eng, mdl, v)}
            onPlayBlob={playBlob}
            onSaved={onProfileSaved}
          />
        ) : null}
      </CardContent>
    </Card>
  );
}
