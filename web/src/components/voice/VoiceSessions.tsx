import { FlaskConicalIcon, Trash2Icon, UserPlusIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { voiceApi, type PersonSummary, type SessionRecord, type VoiceMatchSummary } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";
import { VoiceWaveform } from "./VoiceWaveform";

export function VoiceSessions({
  sessions,
  people,
  copy,
  onRefresh,
}: {
  sessions: SessionRecord[];
  people: PersonSummary[];
  copy: VoiceCopy;
  onRefresh: () => void;
}) {
  const [selectedId, setSelectedId] = useState<string>(sessions[0]?.id || "");
  const [assignPerson, setAssignPerson] = useState<string>(people[0]?.id || "");
  const [recThr, setRecThr] = useState(0.5);
  const [otherThr, setOtherThr] = useState(0.29);
  const [replayState, setReplayState] = useState<{ sessionId: string; summary: VoiceMatchSummary } | null>(null);
  const [replaying, setReplaying] = useState(false);

  const selected = sessions.find((s) => s.id === selectedId) || sessions[0] || null;
  const replayResult = replayState && selected && replayState.sessionId === selected.id ? replayState.summary : null;

  if (sessions.length === 0) {
    return (
      <Card>
        <CardHeader>
          <CardTitle className="text-base">{copy.sessionsEmpty}</CardTitle>
          <CardDescription>{copy.sessionsHint}</CardDescription>
        </CardHeader>
      </Card>
    );
  }

  const doAssign = async () => {
    if (!selected || !assignPerson) return;
    try {
      await voiceApi.assignSession(selected.id, assignPerson, selected.has_clean_audio);
      toast.success(copy.enrollmentSaved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const doReplay = async () => {
    if (!selected) return;
    setReplaying(true);
    try {
      const res = await voiceApi.replaySession(selected.id, {
        recognition_threshold: recThr,
        other_voice_threshold: otherThr,
      });
      setReplayState({ sessionId: selected.id, summary: res.summary });
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setReplaying(false);
    }
  };

  const doDelete = async (id: string) => {
    try {
      await voiceApi.deleteSession(id);
      if (selectedId === id) setSelectedId("");
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="grid gap-4 lg:grid-cols-12">
      <div className="flex flex-col gap-2 lg:col-span-5 max-h-[70vh] overflow-y-auto pr-1">
        {sessions.map((s) => {
          const active = selected?.id === s.id;
          return (
            <button
              key={s.id}
              type="button"
              onClick={() => setSelectedId(s.id)}
              className={`flex flex-col gap-1.5 rounded-xl border p-3 text-left transition ${
                active ? "border-primary bg-primary/5" : "border-border/70 bg-card hover:border-foreground/30"
              }`}
            >
              <div className="flex items-center justify-between gap-2 text-xs">
                <div className="flex items-center gap-1.5">
                  {s.summary.speaker?.name ? (
                    <Badge variant="secondary" className="gap-1.5 text-[11px]">
                      <span
                        className="size-2 rounded-full"
                        style={{ background: s.summary.speaker.color || "var(--primary)" }}
                      />
                      {s.summary.speaker.name}
                    </Badge>
                  ) : (
                    <Badge variant="outline" className="text-[11px]">unknown</Badge>
                  )}
                  {s.summary.rejected ? <Badge variant="destructive" className="text-[11px]">{copy.rejectedBadge}</Badge> : null}
                  {s.summary.isolated_by_voxlock ? <Badge variant="default" className="text-[11px]">{copy.voxlockBadge}</Badge> : null}
                </div>
                <span className="mono text-muted-foreground">
                  {new Date(s.created_at * 1000).toLocaleTimeString()}
                </span>
              </div>
              <p className="text-sm font-medium line-clamp-2">{s.transcript || "—"}</p>
              <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground mono">
                <span>{s.satellite_name}</span>
                <span>· {s.stt_ms}ms STT</span>
                {s.summary.isolation_ms > 0 ? <span>· {s.summary.isolation_ms}ms Iso</span> : null}
                {s.summary.other_voice_removed_s > 0 ? (
                  <span className="text-rose-400">· -{s.summary.other_voice_removed_s.toFixed(1)}s</span>
                ) : null}
              </div>
            </button>
          );
        })}
      </div>

      {selected ? (
        <div className="flex flex-col gap-4 lg:col-span-7">
          <Card>
            <CardHeader className="pb-3">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <CardTitle className="text-lg">“{selected.transcript || "—"}”</CardTitle>
                  <CardDescription>
                    {selected.satellite_name} · {selected.language} · {selected.summary.model} · STT {selected.stt_ms}ms
                  </CardDescription>
                </div>
                <Button type="button" size="icon-sm" variant="ghost" onClick={() => void doDelete(selected.id)}>
                  <Trash2Icon className="size-4 text-muted-foreground" />
                </Button>
              </div>
            </CardHeader>
            <CardContent className="flex flex-col gap-4">
              <VoiceWaveform key={selected.id} session={selected} copy={copy} />

              <div className="flex flex-wrap gap-1.5">
                {selected.summary.timeline.slice(0, 14).map((ev, i) => (
                  <Badge key={i} variant="outline" className="mono text-[11px]">
                    {ev.t.toFixed(2)}s {ev.kind}
                    {ev.score != null ? ` (${ev.score.toFixed(2)})` : ""}
                  </Badge>
                ))}
              </div>
            </CardContent>
          </Card>

          <div className="grid gap-4 sm:grid-cols-2">
            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm flex items-center gap-1.5">
                  <UserPlusIcon className="size-4 text-primary" />
                  {copy.assignTitle}
                </CardTitle>
              </CardHeader>
              <CardContent className="flex flex-col gap-2.5">
                <select
                  className="h-9 rounded-md border border-input bg-background px-2.5 text-sm"
                  value={assignPerson}
                  onChange={(e) => setAssignPerson(e.target.value)}
                >
                  <option value="">{copy.assignPlaceholder}</option>
                  {people.map((p) => (
                    <option key={p.id} value={p.id}>{p.name}</option>
                  ))}
                </select>
                <Button type="button" size="sm" onClick={() => void doAssign()} disabled={!assignPerson}>
                  {copy.assignBtn}
                </Button>
              </CardContent>
            </Card>

            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm flex items-center gap-1.5">
                  <FlaskConicalIcon className="size-4 text-primary" />
                  {copy.replayTitle}
                </CardTitle>
              </CardHeader>
              <CardContent className="flex flex-col gap-2.5 text-xs">
                <div className="flex flex-col gap-1">
                  <label htmlFor="voice-replay-rec" className="voice-slider-label flex justify-between">
                    <span>{copy.replayRecThr}</span>
                    <span className="mono">{recThr.toFixed(2)}</span>
                  </label>
                  <input
                    id="voice-replay-rec"
                    type="range"
                    min={0.2}
                    max={0.85}
                    step={0.01}
                    value={recThr}
                    onChange={(e) => setRecThr(Number(e.target.value))}
                  />
                </div>
                <div className="flex flex-col gap-1">
                  <label htmlFor="voice-replay-other" className="voice-slider-label flex justify-between">
                    <span>{copy.replayOtherThr}</span>
                    <span className="mono">{otherThr.toFixed(2)}</span>
                  </label>
                  <input
                    id="voice-replay-other"
                    type="range"
                    min={0.1}
                    max={0.65}
                    step={0.01}
                    value={otherThr}
                    onChange={(e) => setOtherThr(Number(e.target.value))}
                  />
                </div>
                <Button type="button" size="sm" variant="secondary" onClick={() => void doReplay()} disabled={replaying}>
                  {copy.replayRun}
                </Button>
                {replayResult ? (
                  <div className="rounded-lg border border-border/60 bg-muted/20 p-2 mono text-[11px]">
                    speaker={replayResult.speaker?.name || "unknown"} ({replayResult.speaker?.score?.toFixed(2) ?? "—"}) ·
                    removed={replayResult.other_voice_removed_s.toFixed(2)}s · wall={replayResult.wall_ms}ms
                  </div>
                ) : null}
              </CardContent>
            </Card>
          </div>
        </div>
      ) : null}
    </div>
  );
}
