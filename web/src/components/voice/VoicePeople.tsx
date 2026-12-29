import { MicIcon, PlusIcon, RefreshCwIcon, Trash2Icon, UserCheckIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { voiceApi, type HaDiscovery, type PersonSummary, type PersonThings } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

export function VoicePeople({
  people,
  ha,
  copy,
  onEnroll,
  onRefresh,
}: {
  people: PersonSummary[];
  ha: HaDiscovery;
  copy: VoiceCopy;
  onEnroll: (person: PersonSummary) => void;
  onRefresh: () => void;
}) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [editing, setEditing] = useState<Record<string, PersonThings>>({});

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
      toast.success("Home Assistant synced");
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
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const removePerson = async (person: PersonSummary) => {
    try {
      await voiceApi.deletePerson(person.id);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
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
          className="max-w-xs"
          placeholder={copy.personNamePlaceholder}
          value={name}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") void addPerson(); }}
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

      <div className="grid gap-4 lg:grid-cols-2">
        {people.map((person) => {
          const things = editing[person.id] || person.things;
          const setField = (k: keyof PersonThings, v: string) =>
            setEditing((prev) => ({ ...prev, [person.id]: { ...things, [k]: v || null } }));

          return (
            <Card key={person.id}>
              <CardHeader className="pb-3">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2.5">
                    <span className="size-3.5 rounded-full shrink-0" style={{ background: person.color }} />
                    <div>
                      <CardTitle className="text-base">{person.name}</CardTitle>
                      <CardDescription>
                        {person.has_voice
                          ? `${person.sample_count} ${copy.samples} · ${person.total_speech_s.toFixed(1)}s`
                          : copy.noSamples}
                      </CardDescription>
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <Button type="button" size="sm" onClick={() => onEnroll(person)}>
                      <MicIcon className="size-3.5" />
                      {copy.enrollVoice}
                    </Button>
                    <Button
                      type="button"
                      size="icon-sm"
                      variant="ghost"
                      title={copy.deletePerson}
                      onClick={() => void removePerson(person)}
                    >
                      <Trash2Icon className="size-4 text-muted-foreground" />
                    </Button>
                  </div>
                </div>
              </CardHeader>

              <CardContent className="flex flex-col gap-4">
                {person.samples.length > 0 ? (
                  <div className="flex flex-col gap-2">
                    {person.samples.map((s) => (
                      <div
                        key={s.id}
                        className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/20 px-2.5 py-1.5 text-xs"
                      >
                        <div className="flex items-center gap-2">
                          <Badge variant="outline" className="mono text-[11px]">{s.source}</Badge>
                          <span className="mono text-muted-foreground">{s.speech_s.toFixed(1)}s</span>
                        </div>
                        <div className="flex items-center gap-2">
                          <audio controls preload="none" className="h-7 w-44" src={voiceApi.sampleAudioUrl(person.id, s.id)}>
                            <track kind="captions" />
                          </audio>
                          <Button
                            type="button"
                            size="icon-sm"
                            variant="ghost"
                            onClick={() => void removeSample(person.id, s.id)}
                          >
                            <Trash2Icon className="size-3.5" />
                          </Button>
                        </div>
                      </div>
                    ))}
                  </div>
                ) : null}

                <div className="rounded-lg border border-border/60 bg-background/50 p-3">
                  <div className="mb-2 flex items-center justify-between">
                    <span className="text-xs font-medium text-muted-foreground flex items-center gap-1.5">
                      <UserCheckIcon className="size-3.5" />
                      {copy.thingsTitle}
                    </span>
                    {editing[person.id] ? (
                      <Button type="button" size="sm" variant="secondary" onClick={() => void saveThings(person)}>
                        {copy.saveChanges}
                      </Button>
                    ) : null}
                  </div>
                  <div className="grid gap-2 sm:grid-cols-2 text-xs">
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
      <span className="text-muted-foreground">{label}</span>
      <select
        className="h-9 rounded-md border border-input bg-background px-2.5 text-xs"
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
