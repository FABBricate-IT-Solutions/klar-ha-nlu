import { FlaskConicalIcon, SearchIcon, SparklesIcon, Trash2Icon, UserPlusIcon } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RetentionCleanupButton } from "../RetentionCleanupButton";
import { VoiceWaveform } from "./VoiceWaveform";
import { formatVoiceTime, voiceApi, type PersonSummary, type SessionRecord, type VoiceMatchSummary, type VoiceSettings } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

type SessionFilter = "all" | "recognized" | "rejected" | "voxlock";

export function VoiceSessions({
  sessions,
  people,
  settings,
  initialSelectedId,
  locale,
  copy,
  onRefresh,
}: {
  sessions: SessionRecord[];
  people: PersonSummary[];
  settings?: VoiceSettings;
  initialSelectedId?: string | null;
  locale: string;
  copy: VoiceCopy;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const isLight = settings?.speaker_model === "light";
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [filter, setFilter] = useState<SessionFilter>("all");
  const [query, setQuery] = useState("");
  const [assignPerson, setAssignPerson] = useState("");
  const [recThr, setRecThr] = useState(() =>
    isLight ? (settings?.recognition_threshold_light ?? 0.4) : (settings?.recognition_threshold_accurate ?? 0.5),
  );
  const [otherThr, setOtherThr] = useState(() =>
    isLight ? (settings?.other_voice_threshold_light ?? 0.26) : (settings?.other_voice_threshold_accurate ?? 0.29),
  );
  const [chimeCutMs, setChimeCutMs] = useState<number | null>(null);
  const [replay, setReplay] = useState<VoiceMatchSummary | null>(null);
  const [replaying, setReplaying] = useState(false);
  const [applyingThr, setApplyingThr] = useState(false);

  const effectiveSelectedId = selectedId ?? initialSelectedId ?? sessions[0]?.id ?? null;

  const filteredSessions = sessions.filter((s) => {
    if (filter === "recognized" && (s.summary.rejected || !s.summary.speaker?.name)) return false;
    if (filter === "rejected" && !s.summary.rejected) return false;
    if (filter === "voxlock" && !s.summary.isolated_by_voxlock) return false;
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      s.transcript.toLowerCase().includes(q) ||
      s.satellite_name.toLowerCase().includes(q) ||
      (s.summary.speaker?.name || "").toLowerCase().includes(q)
    );
  });

  const active =
    filteredSessions.find((s) => s.id === effectiveSelectedId) ||
    sessions.find((s) => s.id === effectiveSelectedId) ||
    filteredSessions[0] ||
    null;

  const remove = async (id: string) => {
    try {
      await voiceApi.deleteSession(id);
      if (selectedId === id) setSelectedId(null);
      setReplay(null);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const assign = async () => {
    if (!active || !assignPerson) return;
    try {
      await voiceApi.assignSession(active.id, assignPerson, true);
      toast.success(copy.enrollmentSaved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const runReplay = async () => {
    if (!active) return;
    setReplaying(true);
    try {
      const res = await voiceApi.replaySession(active.id, {
        recognition_threshold: recThr,
        other_voice_threshold: otherThr,
        ...(chimeCutMs !== null ? { chime_cut_ms: chimeCutMs } : {}),
      });
      setReplay(res.summary);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setReplaying(false);
    }
  };

  const applyThresholds = async (scope: "engine" | "satellite") => {
    setApplyingThr(true);
    try {
      if (scope === "satellite" && active && active.satellite_id !== "assist_satellite.default") {
        await voiceApi.patchSatellite(active.satellite_id, {
          recognition_threshold_override: recThr,
          other_voice_threshold_override: otherThr,
          ...(chimeCutMs !== null ? { chime_cut_ms: chimeCutMs } : {}),
        });
      } else {
        const patch: Partial<VoiceSettings> = isLight
          ? { recognition_threshold_light: recThr, other_voice_threshold_light: otherThr }
          : { recognition_threshold_accurate: recThr, other_voice_threshold_accurate: otherThr };
        await voiceApi.patchSettings(patch);
      }
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    } finally {
      setApplyingThr(false);
    }
  };

  if (sessions.length === 0) {
    return (
      <Card>
        <CardContent className="flex flex-col gap-2 py-10 text-center text-sm text-muted-foreground">
          <p className="font-medium text-foreground">{copy.sessionsEmpty}</p>
          <p className="max-w-lg mx-auto">{copy.sessionsHint}</p>
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
      {/* Left session stream with search & filter pills */}
      <div className="flex flex-col gap-3 lg:col-span-5">
        <div className="flex flex-col gap-2">
          <div className="flex items-center gap-2">
            <div className="relative flex-1 min-w-0">
              <SearchIcon className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground" />
              <Input
                className="voice-search-input h-9 text-xs"
                placeholder={de ? "Transkript, Person oder Satellit filtern…" : "Filter transcript, speaker, satellite…"}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>
            <RetentionCleanupButton
              locale={locale}
              kind="sessions"
              timestampsMs={sessions.map((s) => Math.round(s.created_at * 1000))}
              onDelete={(params) => voiceApi.deleteSessions(params)}
              onDeleted={() => {
                setSelectedId(null);
                setReplay(null);
                onRefresh();
              }}
            />
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            {(
              [
                ["all", de ? "Alle" : "All", sessions.length],
                [
                  "recognized",
                  de ? "Erkannt" : "Matched",
                  sessions.filter((s) => !s.summary.rejected && Boolean(s.summary.speaker?.name)).length,
                ],
                ["rejected", de ? "Abgelehnt" : "Rejected", sessions.filter((s) => s.summary.rejected).length],
                ["voxlock", "VoxLock", sessions.filter((s) => s.summary.isolated_by_voxlock).length],
              ] as [SessionFilter, string, number][]
            ).map(([key, label, count]) => (
              <button
                key={key}
                type="button"
                onClick={() => setFilter(key)}
                className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-[11px] font-medium transition ${
                  filter === key
                    ? "border-primary/60 bg-primary/15 text-foreground"
                    : "border-border/70 bg-muted/20 text-muted-foreground hover:text-foreground"
                }`}
              >
                <span>{label}</span>
                <span className="mono text-[10px] opacity-80">{count}</span>
              </button>
            ))}
          </div>
        </div>

        <div className="klar-voice-tl max-h-[68vh] overflow-y-auto pr-1">
          {filteredSessions.length === 0 ? (
            <div className="rounded-xl border border-dashed border-border/70 py-8 text-center text-xs text-muted-foreground">
              {de ? "Keine passenden Sessions." : "No matching sessions."}
            </div>
          ) : (
            filteredSessions.map((s) => {
              const isSelected = active?.id === s.id;
              const accent = s.summary.rejected
                ? "var(--danger)"
                : s.summary.speaker?.color || "var(--primary)";
              const miniBars = sampleMiniPeaks(s.clean_peaks.length ? s.clean_peaks : s.raw_peaks, 28);
              return (
                <div key={s.id} className="klar-voice-tl-item">
                  <span
                    className={`klar-voice-tl-node ${isSelected ? "is-selected" : ""}`}
                    style={{ background: accent }}
                    aria-hidden="true"
                  />
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedId(s.id);
                      setReplay(null);
                    }}
                    className={`flex flex-1 min-w-0 flex-col gap-1.5 rounded-xl border p-3 text-left transition ${
                      isSelected
                        ? "border-primary bg-primary/10 shadow-[0_0_0_1px_color-mix(in_srgb,var(--primary)_25%,transparent)]"
                        : "border-border/70 bg-card hover:border-border hover:bg-muted/20"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="flex items-center gap-1.5 font-medium truncate">
                        {s.summary.speaker?.name ? (
                          <span className="truncate">{s.summary.speaker.name}</span>
                        ) : (
                          <span className="text-muted-foreground">{copy.unknownSpeaker}</span>
                        )}
                        {s.summary.speaker?.score != null ? (
                          <span className="mono text-[10px] text-muted-foreground">
                            {Math.round(s.summary.speaker.score * 100)}%
                          </span>
                        ) : null}
                        {s.summary.rejected ? (
                          <Badge variant="destructive" className="text-[10px] px-1.5 py-0">
                            {copy.rejectedBadge}
                          </Badge>
                        ) : null}
                        {s.summary.isolated_by_voxlock ? (
                          <Badge variant="secondary" className="text-[10px] px-1.5 py-0">
                            VoxLock
                          </Badge>
                        ) : null}
                      </span>
                      <span className="mono text-[11px] text-muted-foreground shrink-0">
                        {formatVoiceTime(s.created_at)}
                      </span>
                    </div>
                    <p className="text-sm font-medium leading-snug line-clamp-2 m-0">{s.transcript || "—"}</p>
                    {miniBars.length > 0 ? (
                      <div className="klar-mini-wave" aria-hidden="true">
                        {miniBars.map((v, i) => (
                          <span
                            key={i}
                            style={{
                              height: `${Math.max(18, Math.round(v * 100))}%`,
                              background: isSelected ? "var(--primary)" : accent,
                            }}
                          />
                        ))}
                      </div>
                    ) : null}
                    <div className="flex flex-wrap items-center gap-2 mono text-[11px] text-muted-foreground">
                      <span className="truncate">{s.satellite_name}</span>
                      <span>· {s.stt_ms} ms</span>
                      <span>· {s.summary.audio_s.toFixed(1)} s</span>
                    </div>
                  </button>
                </div>
              );
            })
          )}
        </div>
      </div>

      {/* Right deep-dive detail pane */}
      <div className="lg:col-span-7">
        {active ? (
          <Card>
            <CardHeader className="pb-3">
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2 mb-1">
                    {active.summary.speaker?.name ? (
                      <Badge
                        variant="outline"
                        className="gap-1.5 text-xs"
                        style={{
                          borderColor: `color-mix(in srgb, ${active.summary.speaker.color || "var(--primary)"} 50%, transparent)`,
                        }}
                      >
                        <span
                          className="size-2 rounded-full"
                          style={{ background: active.summary.speaker.color || "var(--primary)" }}
                        />
                        {active.summary.speaker.name}
                        {active.summary.speaker.score != null ? (
                          <span className="mono text-muted-foreground">
                            {Math.round(active.summary.speaker.score * 100)}%
                          </span>
                        ) : null}
                      </Badge>
                    ) : (
                      <Badge variant="outline" className="text-xs text-muted-foreground">
                        {copy.unknownSpeaker}
                      </Badge>
                    )}
                    {active.summary.isolated_by_voxlock ? (
                      <Badge variant="secondary" className="text-[11px]">
                        <SparklesIcon className="size-3" />
                        VoxLock · {active.summary.isolation_ms} ms
                      </Badge>
                    ) : null}
                    <span className="mono text-[11px] text-muted-foreground">{formatVoiceTime(active.created_at)}</span>
                  </div>
                  <CardTitle className="text-lg leading-snug">„{active.transcript || "—"}“</CardTitle>
                  <CardDescription className="mt-1.5 flex flex-wrap items-center gap-2 text-xs">
                    <span>{active.satellite_name}</span>
                    <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">STT {active.stt_ms} ms</span>
                    <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">Wall {active.summary.wall_ms} ms</span>
                    <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">
                      {de ? "Sprache" : "Speech"} {active.summary.speech_s.toFixed(1)} s
                    </span>
                    <span className="mono rounded bg-muted/60 px-1.5 py-0.5 text-[11px]">{active.summary.model}</span>
                  </CardDescription>
                </div>
                <Button
                  type="button"
                  size="icon-sm"
                  variant="ghost"
                  onClick={() => void remove(active.id)}
                  aria-label="Delete session"
                >
                  <Trash2Icon className="size-4 text-muted-foreground" />
                </Button>
              </div>
            </CardHeader>

            <CardContent className="flex flex-col gap-4">
              <VoiceWaveform key={active.id} session={replay ? { ...active, summary: replay } : active} copy={copy} />

              {(replay ?? active.summary).rejected && (replay ?? active.summary).reject_reason ? (
                <div className="rounded-lg border border-rose-500/35 bg-rose-500/10 px-3 py-1.5 text-xs text-rose-300">
                  {(replay ?? active.summary).reject_reason}
                </div>
              ) : null}

              {(replay ? replay.timeline : active.summary.timeline).length > 0 ? (
                <div className="klar-event-trace">
                  {(replay ? replay.timeline : active.summary.timeline).slice(0, 10).map((ev, idx) => (
                    <span key={`${ev.kind}-${ev.t}-${idx}`} className="klar-event-pill">
                      <span className="mono text-primary">{ev.t.toFixed(2)}s</span>
                      <span>{ev.kind.replace(/_/g, " ")}</span>
                      {ev.score != null ? <span className="mono text-muted-foreground">{Math.round(ev.score * 100)}%</span> : null}
                    </span>
                  ))}
                </div>
              ) : null}

              {/* 1-Click Speaker Calibration */}
              <div className="rounded-xl border border-border/60 bg-muted/15 p-3.5">
                <div className="mb-2.5 flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
                  <UserPlusIcon className="size-3.5 text-primary" />
                  {copy.assignTitle}
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <select
                    className="voice-select rounded-md border border-input bg-background text-xs min-w-[180px]"
                    value={assignPerson}
                    onChange={(e) => setAssignPerson(e.target.value)}
                  >
                    <option value="">{copy.assignPlaceholder}</option>
                    {people.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </select>
                  <Button type="button" size="sm" disabled={!assignPerson} onClick={() => void assign()}>
                    {copy.assignBtn}
                  </Button>
                </div>
              </div>

              {/* Threshold Replay Lab */}
              <div className="rounded-xl border border-border/60 bg-muted/15 p-3.5">
                <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
                  <span className="flex items-center gap-1.5 text-xs font-medium">
                    <FlaskConicalIcon className="size-3.5 text-primary" />
                    {copy.replayTitle}
                  </span>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button type="button" size="sm" variant="secondary" disabled={replaying} onClick={() => void runReplay()}>
                      {replaying ? "…" : copy.replayRun}
                    </Button>
                    {active.satellite_id && active.satellite_id !== "assist_satellite.default" ? (
                      <Button type="button" size="sm" variant="outline" disabled={applyingThr} onClick={() => void applyThresholds("satellite")}>
                        {copy.applyToSatellite}
                      </Button>
                    ) : null}
                    <Button type="button" size="sm" variant="outline" disabled={applyingThr} onClick={() => void applyThresholds("engine")}>
                      {copy.applyThresholds}
                    </Button>
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-3 text-xs">
                  <div className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label htmlFor="voice-replay-rec-thr" className="text-muted-foreground">{copy.replayRecThr}</label>
                      <span className="mono font-medium">{recThr.toFixed(2)}</span>
                    </div>
                    <input id="voice-replay-rec-thr" type="range" min={0.1} max={0.95} step={0.01} value={recThr} onChange={(e) => setRecThr(Number(e.target.value))} />
                  </div>
                  <div className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label htmlFor="voice-replay-other-thr" className="text-muted-foreground">{copy.replayOtherThr}</label>
                      <span className="mono font-medium">{otherThr.toFixed(2)}</span>
                    </div>
                    <input id="voice-replay-other-thr" type="range" min={0.05} max={0.85} step={0.01} value={otherThr} onChange={(e) => setOtherThr(Number(e.target.value))} />
                  </div>
                  <div className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <label htmlFor="voice-replay-chime-cut" className="text-muted-foreground">{copy.chimeCutLabel}</label>
                      <span className="mono font-medium">
                        {chimeCutMs === null ? copy.chimeCutAuto : chimeCutMs === 0 ? "0 ms" : `${chimeCutMs} ms`}
                      </span>
                    </div>
                    <input id="voice-replay-chime-cut" type="range" min={0} max={2000} step={10} value={chimeCutMs ?? 0} onChange={(e) => setChimeCutMs(Number(e.target.value))} />
                  </div>
                </div>

                {replay ? (
                  <div className="mt-3.5 flex flex-wrap items-center gap-2 rounded-lg border border-border/70 bg-background/70 px-3 py-2 text-xs">
                    <Badge
                      variant="outline"
                      className={
                        replay.rejected
                          ? "border-rose-500/40 bg-rose-500/10 text-rose-400"
                          : "border-emerald-500/40 bg-emerald-500/10 text-emerald-400"
                      }
                    >
                      {replay.rejected ? copy.rejectedBadge : replay.speaker?.name || copy.unknownSpeaker}
                    </Badge>
                    {replay.speaker?.score != null ? (
                      <span className="mono font-medium">{Math.round(replay.speaker.score * 100)}%</span>
                    ) : null}
                    <span className="mono text-muted-foreground">
                      {de ? "Behalten" : "Kept"}: {replay.trimmed_speech_s.toFixed(2)}s
                    </span>
                    <span className="mono text-muted-foreground">
                      {de ? "Entfernt" : "Cut"}: {replay.other_voice_removed_s.toFixed(2)}s
                    </span>
                    <span className="mono text-muted-foreground">{replay.wall_ms} ms</span>
                  </div>
                ) : null}
              </div>
            </CardContent>
          </Card>
        ) : null}
      </div>
    </div>
  );
}

function sampleMiniPeaks(peaks: number[], count: number): number[] {
  if (!peaks.length) return [];
  if (peaks.length <= count) return peaks;
  const out: number[] = [];
  for (let i = 0; i < count; i++) {
    const start = Math.floor((i * peaks.length) / count);
    const end = Math.max(start + 1, Math.floor(((i + 1) * peaks.length) / count));
    let max = 0;
    for (let j = start; j < end; j++) {
      if (peaks[j]! > max) max = peaks[j]!;
    }
    out.push(max);
  }
  return out;
}
