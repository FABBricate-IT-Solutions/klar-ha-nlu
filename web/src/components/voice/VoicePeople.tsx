import { MicIcon, PauseIcon, PlayIcon, PlusIcon, RefreshCwIcon, Trash2Icon, UserCheckIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { voiceApi, type HaDiscovery, type PersonSummary, type PersonThings, type VoiceSampleMeta } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

const COLOR_SWATCHES = ["#4F8A6E", "#7B61FF", "#E07A5F", "#3B82F6", "#D97706", "#EC4899", "#14B8A6"];

export function VoicePeople({
  people,
  ha,
  locale,
  copy,
  onEnroll,
  onRefresh,
}: {
  people: PersonSummary[];
  ha: HaDiscovery;
  locale: string;
  copy: VoiceCopy;
  onEnroll: (person: PersonSummary) => void;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [editing, setEditing] = useState<Record<string, PersonThings>>({});
  const [pendingDelete, setPendingDelete] = useState<PersonSummary | null>(null);
  const [deleting, setDeleting] = useState(false);

  const addPerson = async () => {
    const clean = name.trim();
    if (!clean) return;
    setBusy(true);
    try {
      await voiceApi.addPerson(clean);
      setName("");
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const syncHa = async () => {
    setSyncing(true);
    try {
      await voiceApi.refreshHa();
      onRefresh();
      toast.success(de ? "Home Assistant synchronisiert" : "Home Assistant synced");
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setSyncing(false);
    }
  };

  const saveThings = async (person: PersonSummary) => {
    const things = editing[person.id] || person.things;
    try {
      await voiceApi.patchPerson(person.id, { things });
      setEditing((prev) => {
        const copyMap = { ...prev };
        delete copyMap[person.id];
        return copyMap;
      });
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const updateColor = async (person: PersonSummary, color: string) => {
    try {
      await voiceApi.patchPerson(person.id, { color });
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const removePerson = async (person: PersonSummary) => {
    setDeleting(true);
    try {
      await voiceApi.deletePerson(person.id);
      setPendingDelete(null);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setDeleting(false);
    }
  };

  const removeSample = async (personId: string, sampleId: string) => {
    try {
      await voiceApi.deleteSample(personId, sampleId);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap items-center gap-2">
        <Input
          className="w-full sm:max-w-xs"
          placeholder={copy.personNamePlaceholder}
          value={name}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") void addPerson();
          }}
        />
        <Button type="button" onClick={() => void addPerson()} disabled={busy || !name.trim()}>
          <PlusIcon className="size-4" />
          {copy.addPerson}
        </Button>
        <Button type="button" variant="outline" onClick={() => void syncHa()} disabled={syncing}>
          <RefreshCwIcon className={`size-4 ${syncing ? "animate-spin" : ""}`} />
          {syncing ? copy.syncing : copy.syncHa}
        </Button>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        {people.map((person) => {
          const things = editing[person.id] || person.things;
          const isDirty = Boolean(editing[person.id]);
          const strengthPct = Math.min(100, Math.round((person.total_speech_s / 15) * 100));
          const setField = (k: keyof PersonThings, v: string) =>
            setEditing((prev) => ({ ...prev, [person.id]: { ...things, [k]: v || null } }));

          return (
            <Card key={person.id} className="overflow-hidden">
              <CardHeader className="pb-3">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="flex items-center gap-3 min-w-0">
                    <span
                      className="voice-avatar-lg shrink-0"
                      style={{
                        background: `color-mix(in srgb, ${person.color} 22%, transparent)`,
                        borderColor: `color-mix(in srgb, ${person.color} 55%, transparent)`,
                        color: person.color,
                      }}
                    >
                      {person.name.slice(0, 1).toUpperCase()}
                    </span>
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <CardTitle className="text-base truncate">{person.name}</CardTitle>
                        <Badge
                          variant="outline"
                          className={`text-[10px] ${
                            person.has_voice
                              ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                              : "border-amber-500/35 bg-amber-500/10 text-amber-400"
                          }`}
                        >
                          {person.has_voice
                            ? de ? "Stimmprofil aktiv" : "Voiceprint ready"
                            : de ? "Untrainiert" : "Not enrolled"}
                        </Badge>
                      </div>
                      <CardDescription className="mt-0.5 text-xs">
                        {person.has_voice
                          ? `${person.sample_count} ${copy.samples} · ${person.total_speech_s.toFixed(1)} s`
                          : copy.noSamples}
                      </CardDescription>
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <Button type="button" size="sm" onClick={() => onEnroll(person)}>
                      <MicIcon className="size-3.5" />
                      {copy.enrollVoice}
                    </Button>
                    <Button
                      type="button"
                      size="icon-sm"
                      variant="ghost"
                      title={copy.deletePerson}
                      aria-label={`${copy.deletePerson} ${person.name}`}
                      onClick={() => setPendingDelete(person)}
                    >
                      <Trash2Icon className="size-4 text-muted-foreground" />
                    </Button>
                  </div>
                </div>

                {/* Voiceprint strength bar + color swatch picker */}
                <div className="mt-3 flex flex-wrap items-center justify-between gap-3">
                  <div className="flex items-center gap-2 flex-1 min-w-[200px]">
                    <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-muted">
                      <div
                        className="h-full rounded-full transition-all"
                        style={{ width: `${strengthPct}%`, background: person.color }}
                      />
                    </div>
                    <span className="mono text-[11px] text-muted-foreground shrink-0">
                      {person.total_speech_s.toFixed(1)}s / 15s
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5" aria-label={de ? "Farbe" : "Color"}>
                    {COLOR_SWATCHES.map((swatch) => (
                      <button
                        key={swatch}
                        type="button"
                        onClick={() => void updateColor(person, swatch)}
                        aria-label={`Color ${swatch}`}
                        className={`size-4 rounded-full transition ${
                          person.color.toLowerCase() === swatch.toLowerCase()
                            ? "ring-2 ring-foreground ring-offset-2 ring-offset-background scale-110"
                            : "opacity-55 hover:opacity-100"
                        }`}
                        style={{ background: swatch }}
                      />
                    ))}
                  </div>
                </div>
              </CardHeader>

              <CardContent className="flex flex-col gap-4">
                {person.samples.length > 0 ? (
                  <div className="flex flex-col gap-2">
                    {person.samples.map((s) => (
                      <SamplePlayerRow
                        key={s.id}
                        personId={person.id}
                        sample={s}
                        accent={person.color}
                        onDelete={() => void removeSample(person.id, s.id)}
                      />
                    ))}
                  </div>
                ) : null}

                <div className="rounded-xl border border-border/60 bg-muted/15 p-3.5">
                  <div className="mb-3 flex items-center justify-between gap-2">
                    <span className="text-xs font-medium text-muted-foreground flex items-center gap-1.5">
                      <UserCheckIcon className="size-3.5 text-primary" />
                      {copy.thingsTitle}
                    </span>
                    {isDirty ? (
                      <Button type="button" size="sm" onClick={() => void saveThings(person)}>
                        {copy.saveChanges}
                      </Button>
                    ) : null}
                  </div>
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 text-xs">
                    <EntitySelect
                      label={copy.haPerson}
                      value={things.person_entity || ""}
                      options={ha.persons}
                      onChange={(v) => setField("person_entity", v)}
                    />
                    <EntitySelect
                      label={copy.calendar}
                      value={things.calendar || ""}
                      options={ha.calendars}
                      onChange={(v) => setField("calendar", v)}
                    />
                    <EntitySelect
                      label={copy.todoList}
                      value={things.todo_list || ""}
                      options={ha.todos}
                      onChange={(v) => setField("todo_list", v)}
                    />
                    <EntitySelect
                      label={copy.playlist}
                      value={things.playlist || ""}
                      options={ha.media_players}
                      onChange={(v) => setField("playlist", v)}
                    />
                  </div>
                </div>
              </CardContent>
            </Card>
          );
        })}
      </div>

      <AlertDialog open={Boolean(pendingDelete)} onOpenChange={(next) => { if (!next && !deleting) setPendingDelete(null); }}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {copy.deletePersonConfirmTitle} {pendingDelete ? `(${pendingDelete.name})` : ""}
            </AlertDialogTitle>
            <AlertDialogDescription>{copy.deletePersonConfirmBody}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel disabled={deleting}>{copy.cancel}</AlertDialogCancel>
            <Button
              type="button"
              variant="destructive"
              disabled={deleting}
              onClick={() => { if (pendingDelete) void removePerson(pendingDelete); }}
            >
              <Trash2Icon className="size-3.5" />
              {copy.deletePerson}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

function SamplePlayerRow({
  personId,
  sample,
  accent,
  onDelete,
}: {
  personId: string;
  sample: VoiceSampleMeta;
  accent: string;
  onDelete: () => void;
}) {
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const blobUrlRef = useRef<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [progress, setProgress] = useState(0);
  const directUrl = voiceApi.sampleAudioUrl(personId, sample.id);

  useEffect(() => () => {
    if (blobUrlRef.current) URL.revokeObjectURL(blobUrlRef.current);
  }, []);

  const toggle = async () => {
    const el = audioRef.current;
    if (!el) return;
    if (!el.paused) {
      el.pause();
      setPlaying(false);
      return;
    }
    try {
      if (!blobUrlRef.current) {
        const blobUrl = await voiceApi.fetchAuthorizedAudioUrl(directUrl);
        if (blobUrl) {
          blobUrlRef.current = blobUrl;
          el.src = blobUrl;
        }
      }
      await el.play();
      setPlaying(true);
    } catch {
      setPlaying(false);
    }
  };

  const prettySource = sample.source.startsWith("satellite:")
    ? sample.source.replace("satellite:assist_satellite.", "").replace("satellite:", "")
    : sample.source;

  return (
    <div className="flex items-center gap-2.5 rounded-lg border border-border/60 bg-background/60 px-2.5 py-2 text-xs">
      <audio
        ref={audioRef}
        preload="none"
        src={directUrl}
        onTimeUpdate={(e) => {
          const el = e.currentTarget;
          if (Number.isFinite(el.duration) && el.duration > 0) setProgress(el.currentTime / el.duration);
        }}
        onEnded={() => {
          setPlaying(false);
          setProgress(0);
        }}
      >
        <track kind="captions" />
      </audio>
      <Button type="button" size="icon-sm" variant="secondary" onClick={() => void toggle()} aria-label={playing ? "Pause" : "Play"}>
        {playing ? <PauseIcon className="size-3.5" /> : <PlayIcon className="size-3.5" />}
      </Button>
      <div className="flex flex-col gap-1 flex-1 min-w-0">
        <div className="flex items-center justify-between gap-2">
          <span className="mono text-[11px] text-foreground/90 truncate">{prettySource}</span>
          <span className="mono text-[11px] text-muted-foreground shrink-0">{sample.speech_s.toFixed(1)}s</span>
        </div>
        <div className="h-1 w-full overflow-hidden rounded-full bg-muted">
          <div
            className="h-full rounded-full transition-all duration-100"
            style={{ width: `${Math.round(progress * 100)}%`, background: accent }}
          />
        </div>
      </div>
      <Button type="button" size="icon-sm" variant="ghost" onClick={onDelete} aria-label="Delete sample">
        <Trash2Icon className="size-3.5 text-muted-foreground" />
      </Button>
    </div>
  );
}

function EntitySelect({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: { entity_id: string; name: string }[];
  onChange: (next: string) => void;
}) {
  return (
    <label className="voice-field flex flex-col gap-1">
      <span className="text-muted-foreground font-medium">{label}</span>
      <select
        className="voice-select rounded-md border border-input bg-background text-xs"
        value={value}
        onChange={(e) => onChange(e.target.value)}
      >
        <option value="">—</option>
        {options.map((o) => (
          <option key={o.entity_id} value={o.entity_id}>
            {o.name} ({o.entity_id})
          </option>
        ))}
        {value && !options.some((o) => o.entity_id === value) ? (
          <option value={value}>{value}</option>
        ) : null}
      </select>
    </label>
  );
}
