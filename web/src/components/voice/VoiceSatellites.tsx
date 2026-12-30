import { MicIcon, RadioIcon, SparklesIcon } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";
import { voiceApi, type AccessPolicy, type PersonSummary, type SatelliteView } from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

function satPriority(state: string): number {
  if (state === "listening" || state === "processing" || state === "responding") return 0;
  if (state === "idle") return 1;
  if (state === "unavailable" || state === "unknown") return 3;
  return 2;
}

export function VoiceSatellites({
  satellites,
  people,
  locale,
  copy,
  onEnrollSatellite,
  onRefresh,
}: {
  satellites: SatelliteView[];
  people: PersonSummary[];
  locale: string;
  copy: VoiceCopy;
  onEnrollSatellite: (satelliteId: string) => void;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");

  const patch = async (entityId: string, body: Partial<SatelliteView>) => {
    try {
      await voiceApi.patchSatellite(entityId, body);
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  if (satellites.length === 0) {
    return (
      <Card>
        <CardContent className="flex flex-col gap-2 py-10 text-center text-sm text-muted-foreground">
          <p className="font-medium text-foreground">{copy.satellitesEmpty}</p>
          <p className="max-w-lg mx-auto">{copy.satellitesHint}</p>
        </CardContent>
      </Card>
    );
  }

  const sorted = [...satellites].sort((a, b) => {
    const p = satPriority(a.state) - satPriority(b.state);
    return p !== 0 ? p : a.name.localeCompare(b.name);
  });

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      {sorted.map((sat) => {
        const isActive = sat.state === "listening" || sat.state === "processing" || sat.state === "responding";
        const isOnline = sat.state !== "unavailable" && sat.state !== "unknown";

        return (
          <Card
            key={sat.entity_id}
            className={`transition ${
              isActive
                ? "border-primary/50 shadow-[0_0_0_1px_color-mix(in_srgb,var(--primary)_25%,transparent)]"
                : !isOnline
                  ? "opacity-75"
                  : ""
            }`}
          >
            <CardHeader className="pb-3">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <CardTitle className="flex items-center gap-2 text-base">
                    <span
                      className={`size-2 rounded-full shrink-0 ${
                        isActive
                          ? "bg-primary animate-pulse"
                          : isOnline
                            ? "bg-emerald-500"
                            : "bg-muted-foreground/50"
                      }`}
                    />
                    <RadioIcon className="size-4 text-primary shrink-0" />
                    <span className="truncate">{sat.name}</span>
                  </CardTitle>
                  <CardDescription className="mono mt-0.5 text-[11px] truncate">
                    {sat.entity_id}
                    {sat.area ? ` · ${sat.area}` : ""}
                  </CardDescription>
                </div>
                <Badge
                  variant="outline"
                  className={`shrink-0 text-[11px] ${
                    isActive
                      ? "border-primary/45 bg-primary/15 text-primary"
                      : isOnline
                        ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-400"
                        : "text-muted-foreground"
                  }`}
                >
                  {formatSatState(sat.state, de)}
                </Badge>
              </div>
            </CardHeader>

            <CardContent className="flex flex-col gap-3.5 text-xs">
              {sat.last_transcript ? (
                <div className="flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/20 px-3 py-2">
                  <span className="truncate text-foreground/95">„{sat.last_transcript}“</span>
                  {sat.last_speaker?.name ? (
                    <Badge variant="secondary" className="shrink-0 text-[11px]">
                      {sat.last_speaker.name}
                    </Badge>
                  ) : null}
                </div>
              ) : null}

              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer hover:border-border">
                  <span>{copy.voiceMatch}</span>
                  <Switch
                    checked={sat.voice_match_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { voice_match_enabled: v })}
                  />
                </label>

                <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer hover:border-border">
                  <span>{copy.trimming}</span>
                  <Switch
                    checked={sat.trimming_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { trimming_enabled: v })}
                  />
                </label>

                <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer hover:border-border">
                  <span>{copy.denoise}</span>
                  <Switch
                    checked={sat.denoise_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { denoise_enabled: v })}
                  />
                </label>

                <label className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer hover:border-border">
                  <span className="flex items-center gap-1.5">
                    <SparklesIcon className="size-3.5 text-primary shrink-0" />
                    {copy.voxlockIsolation}
                  </span>
                  <Switch
                    checked={sat.isolation_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { isolation_enabled: v })}
                  />
                </label>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.policyLabel}</span>
                  <select
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={sat.policy}
                    onChange={(e) => void patch(sat.entity_id, { policy: e.target.value as AccessPolicy })}
                  >
                    <option value="anyone">{copy.policyAnyone}</option>
                    <option value="enrolled">{copy.policyEnrolled}</option>
                    <option value="people">{copy.policyPeople}</option>
                  </select>
                </label>

                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.eosLabel}</span>
                  <select
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={sat.eos_override || ""}
                    onChange={(e) =>
                      void patch(sat.entity_id, {
                        eos_override: (e.target.value || null) as "fast" | "default" | "relaxed" | null,
                      })
                    }
                  >
                    <option value="">{copy.eosInherit}</option>
                    <option value="fast">{copy.eosFast}</option>
                    <option value="default">{copy.eosDefault}</option>
                    <option value="relaxed">{copy.eosRelaxed}</option>
                  </select>
                </label>
              </div>

              {sat.policy === "people" && people.length > 0 ? (
                <div className="flex flex-wrap gap-1.5 pt-0.5">
                  {people.map((p) => {
                    const allowed = sat.allowed_people.includes(p.id);
                    const toggle = () => {
                      const next = allowed
                        ? sat.allowed_people.filter((x) => x !== p.id)
                        : [...sat.allowed_people, p.id];
                      void patch(sat.entity_id, { allowed_people: next });
                    };
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={toggle}
                        className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs transition ${
                          allowed
                            ? "border-primary bg-primary/15 text-foreground"
                            : "border-border text-muted-foreground hover:text-foreground"
                        }`}
                      >
                        <span className="size-2 rounded-full" style={{ background: p.color }} />
                        {p.name}
                      </button>
                    );
                  })}
                </div>
              ) : null}

              <div className="flex justify-end pt-0.5">
                <Button type="button" size="sm" variant="outline" onClick={() => onEnrollSatellite(sat.entity_id)}>
                  <MicIcon className="size-3.5" />
                  {copy.enrollViaSat}
                </Button>
              </div>
            </CardContent>
          </Card>
        );
      })}
    </div>
  );
}

function formatSatState(state: string, de: boolean): string {
  if (!de) return state;
  if (state === "idle") return "Bereit";
  if (state === "listening") return "Hört zu";
  if (state === "processing") return "Verarbeitet";
  if (state === "responding") return "Antwortet";
  if (state === "unavailable") return "Nicht erreichbar";
  if (state === "unknown") return "Unbekannt";
  return state;
}
