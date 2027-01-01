import { PlayIcon, SaveIcon, Wand2Icon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { voiceApi, type TtsEngineCapabilities, type TtsEngineKind, type VoiceSettings } from "./voiceApi";

const PRESETS_DE = [
  { label: "Warmer Assistent", text: "Warme, ruhige weibliche deutsche Assistentenstimme, klare Aussprache, freundlicher natürlicher Tonfall." },
  { label: "Ruhiger Erzähler", text: "Tiefe, entspannte männliche deutsche Erzählerstimme mit angenehmem Studio-Timbre und ruhigem Tempo." },
  { label: "Freundlich & Lebhaft", text: "Helle, freundliche und lebendige deutsche Stimme mit leichter Wärme und klarer Artikulation." },
  { label: "Sachlich & Präzise", text: "Neutrale, prägnante Smart-Home-Stimme, deutlich und ohne unnötige Betonungen." },
];

const PRESETS_EN = [
  { label: "Warm Assistant", text: "Warm, calm female smart-home assistant voice with crisp diction and natural friendly cadence." },
  { label: "Deep Narrator", text: "Deep, relaxed male studio narrator voice with smooth resonance and measured pacing." },
  { label: "Bright & Friendly", text: "Bright, welcoming upbeat voice with clear pronunciation and gentle enthusiasm." },
  { label: "Crisp & Neutral", text: "Clean, concise neutral assistant voice with steady tone and effortless clarity." },
];

export function VoiceTtsDesignPanel({
  activeCaps,
  resolvedEngine,
  form,
  de,
  testText,
  onQuickSwitch,
  onPlayBlob,
  onSaved,
}: {
  activeCaps: TtsEngineCapabilities;
  resolvedEngine: TtsEngineKind;
  form: VoiceSettings;
  de: boolean;
  testText: string;
  onQuickSwitch: (eng: TtsEngineKind, model: string, voice: string) => void;
  onPlayBlob: (res: { blob: Blob; engine: string; voice: string; ttfbMs: number; totalMs: number; cache: string }) => Promise<void>;
  onSaved: (engine: TtsEngineKind, model: string, voiceId: string) => void;
}) {
  const presets = de ? PRESETS_DE : PRESETS_EN;
  const [name, setName] = useState("");
  const [instruct, setInstruct] = useState(presets[0].text);
  const [baseVoice, setBaseVoice] = useState("Serena");
  const [busy, setBusy] = useState<"test" | "save" | null>(null);

  if (!activeCaps.supports_voice_design) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-violet-500/35 bg-violet-500/10 p-4">
        <div>
          <p className="font-semibold text-foreground m-0">
            {de
              ? `Aktives Modell (${activeCaps.model}) unterstützt kein Text-Voice-Design`
              : `Active model (${activeCaps.model}) does not support prompt-based Voice Design`}
          </p>
          <p className="text-[11px] text-muted-foreground mt-1 mb-0">
            {de
              ? "Voice Design per Stil-Beschreibung („instruct“) wird von QwenTTS / Qwen3-TTS VoiceDesign und Instruct-Modellen unterstützt."
              : "Prompt-guided Voice Design (`instruct`) is supported by QwenTTS / Qwen3-TTS VoiceDesign and instruct models."}
          </p>
        </div>
        <Button type="button" size="sm" onClick={() => onQuickSwitch("qwentts", form.tts_qwen_model || "qwentts", "Serena")}>
          <Wand2Icon className="size-3.5" />
          {de ? "Zu QwenTTS wechseln" : "Switch to QwenTTS"}
        </Button>
      </div>
    );
  }

  const runAction = async (save: boolean) => {
    if (!instruct.trim()) {
      toast.error(de ? "Bitte eine Stimm-Beschreibung eingeben" : "Please enter a voice description");
      return;
    }
    if (save && !name.trim()) {
      toast.error(de ? "Bitte einen Namen eingeben" : "Please enter a voice name");
      return;
    }
    setBusy(save ? "save" : "test");
    try {
      const model = form.tts_model || (resolvedEngine === "qwentts" ? form.tts_qwen_model || "qwentts" : activeCaps.model);
      if (save) {
        const res = await voiceApi.saveTtsVoice({
          name: name.trim(),
          kind: "designed",
          engine: resolvedEngine,
          model,
          language: form.default_language || "de",
          speed: form.tts_speed ?? 1.05,
          base_voice: baseVoice.trim() || undefined,
          instruct: instruct.trim(),
          activate: true,
        });
        toast.success(de ? `Voice-Design „${res.voice.name}“ gespeichert & aktiviert` : `Designed voice "${res.voice.name}" saved & activated`);
        onSaved(res.voice.engine, res.voice.model, `saved:${res.voice.id}`);
      } else {
        const res = await voiceApi.synthesizeTts({
          text: testText.trim() || (de ? "Hallo, das ist deine neue Voice-Design-Stimme." : "Hello, speaking with your new Voice Design profile."),
          engine: resolvedEngine,
          model,
          voice: baseVoice.trim() || undefined,
          language: form.default_language || "de",
          speed: form.tts_speed ?? 1.05,
          bypass_cache: true,
          instruct: instruct.trim(),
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
    <div className="flex flex-col gap-3 rounded-xl border border-border/60 bg-background/50 p-3.5">
      <div className="flex flex-wrap gap-1.5">
        {presets.map((p) => (
          <button
            key={p.label}
            type="button"
            onClick={() => {
              setInstruct(p.text);
              if (!name.trim()) setName(p.label);
            }}
            className="rounded-full border border-violet-500/35 bg-violet-500/10 px-2.5 py-1 text-[11px] text-violet-200 hover:bg-violet-500/20 transition"
          >
            ✦ {p.label}
          </button>
        ))}
      </div>
      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
        <div className="flex flex-col gap-1">
          <label htmlFor="design-voice-name" className="text-muted-foreground font-medium">
            {de ? "Name des Stimm-Designs" : "Voice Design Name"}
          </label>
          <Input id="design-voice-name" value={name} onChange={(e) => setName(e.target.value)} placeholder={de ? "z. B. Abend-Assistent" : "e.g. Evening Assistant"} />
        </div>
        <div className="flex flex-col gap-1">
          <label htmlFor="design-base-voice" className="text-muted-foreground font-medium">
            {de ? "Basis-Sprecher (optional)" : "Base Speaker (optional)"}
          </label>
          <Input id="design-base-voice" value={baseVoice} onChange={(e) => setBaseVoice(e.target.value)} placeholder="Serena / Ryan / Vivian" />
        </div>
      </div>
      <div className="flex flex-col gap-1">
        <label htmlFor="design-instruct" className="text-muted-foreground font-medium">
          {de ? "Stimm-Beschreibung (Tonlage, Tempo, Charakter, Emotion)" : "Voice Description (timbre, pace, character, mood)"}
        </label>
        <textarea
          id="design-instruct"
          rows={3}
          value={instruct}
          onChange={(e) => setInstruct(e.target.value)}
          className="w-full rounded-md border border-input bg-background px-3 py-2 text-xs focus:outline-none focus:ring-1 focus:ring-primary"
        />
      </div>
      <div className="flex flex-wrap items-center gap-2 pt-1">
        <Button type="button" size="sm" variant="outline" disabled={busy !== null} onClick={() => void runAction(false)}>
          <PlayIcon className="size-3.5" />
          {busy === "test" ? "…" : de ? "Vorschau sprechen" : "Preview Design"}
        </Button>
        <Button type="button" size="sm" disabled={busy !== null} onClick={() => void runAction(true)}>
          <SaveIcon className="size-3.5" />
          {busy === "save" ? "…" : de ? "Speichern & Aktivieren" : "Save & Activate"}
        </Button>
      </div>
    </div>
  );
}
