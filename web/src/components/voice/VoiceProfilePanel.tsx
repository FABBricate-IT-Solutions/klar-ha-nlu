import {
  CheckIcon,
  HomeIcon,
  LightbulbIcon,
  MicIcon,
  PlayIcon,
  SaveIcon,
  SparklesIcon,
  UserIcon,
  Volume2Icon,
} from "lucide-react";
import { useMemo, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  voiceApi,
  type HaDiscovery,
  type PersonPreferences,
  type PersonSummary,
  type PersonThings,
  type VoiceStatus,
} from "./voiceApi";

const PALETTE = ["#4F8A6E", "#7B61FF", "#D98A2B", "#3B82F6", "#14B8A6", "#EC4899", "#F59E0B", "#10B981"];
const SELF_KEY = "klar.profile.selected_person_id";

const LED_EFFECTS = [
  { id: "", labelDe: "Satelliten-Standard", labelEn: "Satellite default" },
  { id: "pulse", labelDe: "Sanftes Pulsieren (Pulse)", labelEn: "Gentle pulse" },
  { id: "blink", labelDe: "Kurzes Aufblinken (Blink)", labelEn: "Single blink" },
  { id: "double_blink", labelDe: "Doppel-Blink (2×)", labelEn: "Double blink (2×)" },
  { id: "breathe", labelDe: "Ruhiges Atmen (Breathe)", labelEn: "Calm breathe" },
  { id: "solid", labelDe: "Kurz konstant leuchten", labelEn: "Short solid glow" },
  { id: "rainbow", labelDe: "Farb-Akzent (Rainbow)", labelEn: "Color accent (Rainbow)" },
  { id: "off", labelDe: "Kein LED-Signal für mich", labelEn: "Disable LED indicator for me" },
];

const PERSONALITIES = [
  { id: "", labelDe: "Globale Klar-Persönlichkeit übernehmen", labelEn: "Use global Klar personality" },
  { id: "default", labelDe: "Standard · Sachlich & klar", labelEn: "Default · Crisp & clear" },
  { id: "jarvis", labelDe: "Jarvis · Präzise & elegant", labelEn: "Jarvis · Precise & refined" },
  { id: "butler", labelDe: "Butler · Höflich & zuvorkommend", labelEn: "Butler · Polite & attentive" },
  { id: "locker", labelDe: "Locker · Entspannt & direkt", labelEn: "Casual · Relaxed & friendly" },
  { id: "fuersorglich", labelDe: "Fürsorglich · Warm & herzlich", labelEn: "Caring · Warm & supportive" },
  { id: "party", labelDe: "Party · Gut gelaunt & energisch", labelEn: "Party · Upbeat & lively" },
  { id: "sarkastisch", labelDe: "Sarkastisch · Trockener Humor", labelEn: "Sarcastic · Dry wit" },
  { id: "grantig", labelDe: "Grantig · Kurz & brummig", labelEn: "Grumpy · Short & gruff" },
  { id: "pirat", labelDe: "Pirat · Ahoi-Tonfall", labelEn: "Pirate · Ahoy flavor" },
  { id: "hippie", labelDe: "Hippie · Entspannt & friedlich", labelEn: "Hippie · Chill & peaceful" },
  { id: "gollum", labelDe: "Gollum · Mein Schatz", labelEn: "Gollum · My precious" },
];

export function VoiceProfilePanel({
  people,
  ha,
  status,
  locale,
  onEnroll,
  onRefresh,
}: {
  people: PersonSummary[];
  ha: HaDiscovery;
  status: VoiceStatus;
  locale: string;
  onEnroll: (person: PersonSummary) => void;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [selectedId, setSelectedId] = useState<string>(() => {
    try {
      const stored = localStorage.getItem(SELF_KEY);
      if (stored && people.some((p) => p.id === stored)) return stored;
    } catch {
      // ignore
    }
    return people[0]?.id ?? "";
  });

  const person = useMemo(
    () => people.find((p) => p.id === selectedId) ?? people[0] ?? null,
    [people, selectedId],
  );

  const selectPerson = (id: string) => {
    setSelectedId(id);
    try {
      localStorage.setItem(SELF_KEY, id);
    } catch {
      // ignore
    }
  };

  if (!person) {
    return (
      <Card>
        <CardContent className="py-10 text-center text-sm text-muted-foreground">
          {de
            ? "Lege zuerst unter „Personen“ dein Profil an (oder synchronisiere aus Home Assistant)."
            : 'Create your profile under "People" first (or sync from Home Assistant).'}
        </CardContent>
      </Card>
    );
  }

  return (
    <ProfileEditorInner
      key={person.id}
      person={person}
      people={people}
      ha={ha}
      status={status}
      de={de}
      onSelectPerson={selectPerson}
      onEnroll={onEnroll}
      onRefresh={onRefresh}
    />
  );
}

function ProfileEditorInner({
  person,
  people,
  ha,
  status,
  de,
  onSelectPerson,
  onEnroll,
  onRefresh,
}: {
  person: PersonSummary;
  people: PersonSummary[];
  ha: HaDiscovery;
  status: VoiceStatus;
  de: boolean;
  onSelectPerson: (id: string) => void;
  onEnroll: (person: PersonSummary) => void;
  onRefresh: () => void;
}) {
  const [name, setName] = useState(person.name);
  const [color, setColor] = useState(person.color);
  const [things, setThings] = useState<PersonThings>(person.things ?? {});
  const [prefs, setPrefs] = useState<PersonPreferences>(person.prefs ?? {});
  const [saving, setSaving] = useState(false);
  const [testingVoice, setTestingVoice] = useState(false);

  const standardVoices = status.tts?.standard_voices ?? [];
  const savedVoices = status.tts?.saved_voices ?? [];

  const saveProfile = async () => {
    setSaving(true);
    try {
      await voiceApi.patchPerson(person.id, { name: name.trim() || person.name, color, things, prefs });
      toast.success(de ? `Profil „${name.trim() || person.name}“ gespeichert` : `Saved profile "${name.trim() || person.name}"`);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const testPersonalVoice = async () => {
    setTestingVoice(true);
    try {
      const voice = prefs.tts_voice || status.settings.tts_voice || "lena";
      const res = await voiceApi.synthesizeTts({
        text: de
          ? `Hallo ${name || "du"}, so klingt deine persönliche Klar Stimme.`
          : `Hello ${name || "there"}, this is your personal Klar voice.`,
        voice,
        language: prefs.language || status.settings.default_language || "de",
      });
      const url = URL.createObjectURL(res.blob);
      const audio = new Audio(url);
      audio.onended = () => URL.revokeObjectURL(url);
      await audio.play();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setTestingVoice(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      {/* Profile Selector Hero */}
      <Card className="border-primary/30 bg-gradient-to-r from-primary/10 via-card to-card">
        <CardContent className="flex flex-wrap items-center justify-between gap-3 py-4">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium text-muted-foreground flex items-center gap-1.5 mr-1">
              <UserIcon className="size-3.5 text-primary" />
              {de ? "Mein Profil:" : "My Profile:"}
            </span>
            {people.map((p) => {
              const active = p.id === person.id;
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => onSelectPerson(p.id)}
                  className={`inline-flex items-center gap-2 rounded-full border px-3 py-1 text-xs font-medium transition ${
                    active
                      ? "border-primary bg-primary/15 text-foreground shadow-sm"
                      : "border-border/60 bg-background/60 text-muted-foreground hover:text-foreground"
                  }`}
                >
                  <span className="size-2.5 rounded-full shrink-0" style={{ background: p.color }} />
                  <span>{p.name}</span>
                  {active ? <CheckIcon className="size-3 text-primary" /> : null}
                </button>
              );
            })}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button type="button" size="sm" variant="outline" onClick={() => onEnroll(person)}>
              <MicIcon className="size-3.5" />
              {de ? "Stimme trainieren" : "Train voice"}
            </Button>
            <Button type="button" size="sm" disabled={saving} onClick={() => void saveProfile()}>
              <SaveIcon className="size-3.5" />
              {saving ? "…" : de ? "Profil speichern" : "Save profile"}
            </Button>
          </div>
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {/* Left: Identity, Color & LED Indicator + Voice Match */}
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base">
              <LightbulbIcon className="size-4 text-primary" />
              {de ? "Identität, Farbe & LED-Indikator" : "Identity, Color & LED Indicator"}
            </CardTitle>
            <CardDescription>
              {de
                ? "Deine Klar-Farbe markiert dich im Journal und blinkt auf unterstützten Satelliten kurz auf, wenn deine Stimme erkannt wird."
                : "Your Klar color marks your turns and briefly flashes on supported satellites when your voice is recognized."}
            </CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-3.5 text-xs">
            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{de ? "Anzeigename" : "Display Name"}</span>
              <Input value={name} onChange={(e) => setName(e.target.value)} />
            </label>

            <div className="flex flex-col gap-1.5">
              <span className="text-muted-foreground font-medium">{de ? "Deine Klar- & LED-Farbe" : "Your Klar & LED Color"}</span>
              <div className="flex flex-wrap items-center gap-2">
                {PALETTE.map((c) => (
                  <button
                    key={c}
                    type="button"
                    aria-label={c}
                    onClick={() => setColor(c)}
                    className={`size-7 rounded-full border-2 transition ${color === c ? "border-foreground scale-110" : "border-transparent opacity-80 hover:opacity-100"}`}
                    style={{ background: c }}
                  />
                ))}
                <Input
                  type="color"
                  aria-label="Custom color"
                  value={color}
                  onChange={(e) => setColor(e.target.value)}
                  className="h-7 w-11 p-0.5 cursor-pointer"
                />
                <span className="mono text-[11px] text-muted-foreground">{color}</span>
              </div>
            </div>

            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">
                {de ? "Persönlicher Satelliten-LED-Effekt" : "Personal Satellite LED Effect"}
              </span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={prefs.led_effect ?? ""}
                onChange={(e) => setPrefs((prev) => ({ ...prev, led_effect: e.target.value || null }))}
              >
                {LED_EFFECTS.map((ef) => (
                  <option key={ef.id} value={ef.id}>
                    {de ? ef.labelDe : ef.labelEn}
                  </option>
                ))}
              </select>
            </label>

            <div className="flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5">
              <div>
                <span className="font-medium text-foreground block">
                  {de ? "Stimm-Profil (Voice Match)" : "Voice Match Profile"}
                </span>
                <span className="text-[11px] text-muted-foreground">
                  {person.has_voice
                    ? de
                      ? `${person.sample_count} Aufnahme(n) · ${person.total_speech_s.toFixed(1)} s trainiert`
                      : `${person.sample_count} sample(s) · ${person.total_speech_s.toFixed(1)} s trained`
                    : de
                      ? "Noch nicht trainiert"
                      : "Not trained yet"}
                </span>
              </div>
              <Badge variant="outline" className={person.has_voice ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-300" : ""}>
                {person.has_voice ? (de ? "Aktiv" : "Ready") : de ? "Offen" : "Pending"}
              </Badge>
            </div>
          </CardContent>
        </Card>

        {/* Right: Per-Person Klar Personality, Extra Prompt & Preferred TTS Voice */}
        <Card>
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base">
              <SparklesIcon className="size-4 text-primary" />
              {de ? "Persönliche Klar-Einstellungen & Stimme" : "Personal Klar Behavior & Voice"}
            </CardTitle>
            <CardDescription>
              {de
                ? "Wenn Klar dich erkennt, gelten automatisch deine Persönlichkeit, dein Extra-Prompt und deine bevorzugte TTS-Stimme."
                : "When Klar recognizes you, your personal personality, extra prompt, and preferred TTS voice apply automatically."}
            </CardDescription>
          </CardHeader>
          <CardContent className="flex flex-col gap-3.5 text-xs">
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <label className="flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{de ? "Persönlichkeit" : "Personality"}</span>
                <select
                  className="voice-select rounded-md border border-input bg-background text-xs"
                  value={prefs.personality ?? ""}
                  onChange={(e) => setPrefs((prev) => ({ ...prev, personality: e.target.value || null }))}
                >
                  {PERSONALITIES.map((p) => (
                    <option key={p.id} value={p.id}>
                      {de ? p.labelDe : p.labelEn}
                    </option>
                  ))}
                </select>
              </label>

              <label className="flex flex-col gap-1">
                <span className="text-muted-foreground font-medium">{de ? "Bevorzugte Sprache" : "Preferred Language"}</span>
                <Input
                  value={prefs.language ?? ""}
                  onChange={(e) => setPrefs((prev) => ({ ...prev, language: e.target.value || null }))}
                  placeholder={de ? "Global (z. B. de / en)" : "Global (e.g. en / de)"}
                />
              </label>
            </div>

            <div className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium flex items-center gap-1.5">
                <Volume2Icon className="size-3.5 text-primary" />
                {de ? "Meine bevorzugte TTS-Stimme" : "My Preferred TTS Voice"}
              </span>
              <div className="flex items-center gap-2">
                <select
                  className="voice-select flex-1 rounded-md border border-input bg-background text-xs"
                  value={prefs.tts_voice ?? ""}
                  onChange={(e) => setPrefs((prev) => ({ ...prev, tts_voice: e.target.value || null }))}
                >
                  <option value="">{de ? "— Globale Klar-Stimme nutzen —" : "— Use global Klar voice —"}</option>
                  {savedVoices.length > 0 ? (
                    <optgroup label={de ? "Gespeicherte & geklonte Stimmen" : "Saved & cloned voices"}>
                      {savedVoices.map((sv) => (
                        <option key={`saved:${sv.id}`} value={`saved:${sv.id}`}>
                          ★ {sv.name} ({sv.kind})
                        </option>
                      ))}
                    </optgroup>
                  ) : null}
                  <optgroup label={de ? "Standard-Stimmen" : "Standard voices"}>
                    {standardVoices.map((v) => (
                      <option key={`${v.engine}:${v.id}`} value={v.id}>
                        {v.label} ({v.engine})
                      </option>
                    ))}
                  </optgroup>
                </select>
                <Button type="button" size="sm" variant="outline" disabled={testingVoice} onClick={() => void testPersonalVoice()}>
                  <PlayIcon className="size-3.5" />
                </Button>
              </div>
            </div>

            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">
                {de ? "Persönlicher Extra-Prompt für Klar" : "Personal Extra Prompt for Klar"}
              </span>
              <textarea
                rows={3}
                value={prefs.extra_prompt ?? ""}
                onChange={(e) => setPrefs((prev) => ({ ...prev, extra_prompt: e.target.value || null }))}
                placeholder={
                  de
                    ? "z. B. Duze mich immer, fasse Antworten kurz zusammen und nenne Temperaturen immer in Celsius."
                    : "e.g. Keep answers under two sentences and call me by my first name."
                }
                className="w-full rounded-md border border-input bg-background px-3 py-2 text-xs focus:outline-none focus:ring-1 focus:ring-primary"
              />
            </label>
          </CardContent>
        </Card>

        {/* Full-width Bottom: Personal Home Assistant Links */}
        <Card className="lg:col-span-2">
          <CardHeader className="pb-3">
            <CardTitle className="flex items-center gap-2 text-base">
              <HomeIcon className="size-4 text-primary" />
              {de ? "Meine Home-Assistant-Verknüpfungen" : "My Home Assistant Links"}
            </CardTitle>
            <CardDescription>
              {de
                ? "Wenn du „mein Kalender“, „meine Einkaufsliste“ oder „meine Playlist“ sagst, nutzt Klar automatisch diese Entitäten."
                : 'When you say "my calendar", "my shopping list", or "my playlist", Klar routes automatically to these entities.'}
            </CardDescription>
          </CardHeader>
          <CardContent className="grid grid-cols-1 gap-3 text-xs sm:grid-cols-2 lg:grid-cols-4">
            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{de ? "HA-Person" : "HA Person"}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={things.person_entity ?? ""}
                onChange={(e) => setThings((prev) => ({ ...prev, person_entity: e.target.value || null }))}
              >
                <option value="">—</option>
                {ha.persons.map((p) => (
                  <option key={p.entity_id} value={p.entity_id}>
                    {p.name} ({p.entity_id})
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{de ? "Mein Kalender" : "My Calendar"}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={things.calendar ?? ""}
                onChange={(e) => setThings((prev) => ({ ...prev, calendar: e.target.value || null }))}
              >
                <option value="">—</option>
                {ha.calendars.map((c) => (
                  <option key={c.entity_id} value={c.entity_id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{de ? "Meine Aufgabenliste" : "My To-Do List"}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={things.todo_list ?? ""}
                onChange={(e) => setThings((prev) => ({ ...prev, todo_list: e.target.value || null }))}
              >
                <option value="">—</option>
                {ha.todos.map((td) => (
                  <option key={td.entity_id} value={td.entity_id}>
                    {td.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-1">
              <span className="text-muted-foreground font-medium">{de ? "Mein Mediaplayer / Playlist" : "My Media Player / Playlist"}</span>
              <select
                className="voice-select rounded-md border border-input bg-background text-xs"
                value={things.playlist ?? ""}
                onChange={(e) => setThings((prev) => ({ ...prev, playlist: e.target.value || null }))}
              >
                <option value="">—</option>
                {ha.media_players.map((mp) => (
                  <option key={mp.entity_id} value={mp.entity_id}>
                    {mp.name}
                  </option>
                ))}
              </select>
            </label>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
