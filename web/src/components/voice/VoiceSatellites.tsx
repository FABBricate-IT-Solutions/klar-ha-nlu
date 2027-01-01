import { LightbulbIcon, MicIcon, RadioIcon, RotateCcwIcon, SparklesIcon, UsersIcon, Volume2Icon } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";
import { api } from "../../api";
import { dictionaries, matchLocale } from "../../i18n";
import type { RbacGroup } from "../rbac/rbacTypes";
import {
  voiceApi,
  type AccessPolicy,
  type HaEntityRef,
  type PersonSummary,
  type RejectFeedbackMode,
  type SatelliteView,
  type VoiceSettings,
} from "./voiceApi";
import type { VoiceCopy } from "./voiceCopy";

const LED_EFFECT_OPTIONS = [
  { id: "pulse", de: "Sanftes Pulsieren (Pulse)", en: "Gentle Pulse" },
  { id: "blink", de: "Kurzes Blinken (Blink)", en: "Single Blink" },
  { id: "double_blink", de: "Doppel-Blink (2×)", en: "Double Blink (2×)" },
  { id: "breathe", de: "Ruhiges Atmen (Breathe)", en: "Calm Breathe" },
  { id: "solid", de: "Kurz Leuchten (Solid)", en: "Short Solid" },
  { id: "rainbow", de: "Farb-Akzent (Rainbow)", en: "Color Accent" },
];

function satPriority(state: string): number {
  if (state === "listening" || state === "processing" || state === "responding") return 0;
  if (state === "idle") return 1;
  if (state === "unavailable" || state === "unknown") return 3;
  return 2;
}

export function VoiceSatellites({
  satellites,
  people,
  haLights = [],
  settings,
  locale,
  copy,
  onEnrollSatellite,
  onRefresh,
}: {
  satellites: SatelliteView[];
  people: PersonSummary[];
  haLights?: HaEntityRef[];
  settings?: VoiceSettings;
  locale: string;
  copy: VoiceCopy;
  onEnrollSatellite: (satelliteId: string) => void;
  onRefresh: () => void;
}) {
  const de = locale.toLowerCase().startsWith("de");
  const msg = dictionaries[matchLocale(locale) || "en"] ?? dictionaries.en;
  const [rbacGroups, setRbacGroups] = useState<RbacGroup[]>([]);
  useEffect(() => {
    let active = true;
    void api
      .rbac()
      .then((res) => {
        if (active) setRbacGroups(res.config?.groups ?? []);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);
  const isLight = settings?.speaker_model === "light";
  const globalRecThr = isLight
    ? (settings?.recognition_threshold_light ?? 0.4)
    : (settings?.recognition_threshold_accurate ?? 0.5);
  const globalOtherThr = isLight
    ? (settings?.other_voice_threshold_light ?? 0.26)
    : (settings?.other_voice_threshold_accurate ?? 0.29);
  const [thrDrafts, setThrDrafts] = useState<Record<string, { rec?: number; other?: number; chime?: number }>>({});

  const patch = async (entityId: string, body: Partial<SatelliteView>) => {
    try {
      await voiceApi.patchSatellite(entityId, body);
      toast.success(copy.saved);
      onRefresh();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : String(err));
    }
  };

  const commitDraft = async (entityId: string, field: "rec" | "other" | "chime", value: number) => {
    setThrDrafts((prev) => {
      const next = { ...prev };
      if (next[entityId]) {
        const entry = { ...next[entityId] };
        delete entry[field];
        if (Object.keys(entry).length === 0) delete next[entityId];
        else next[entityId] = entry;
      }
      return next;
    });
    if (field === "chime") {
      await patch(entityId, { chime_cut_ms: Math.max(0, Math.min(2000, Math.round(value))) });
      return;
    }
    const rounded = Math.round(value * 100) / 100;
    await patch(
      entityId,
      field === "rec" ? { recognition_threshold_override: rounded } : { other_voice_threshold_override: rounded },
    );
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
                <label
                  data-checked={sat.voice_match_enabled ? "true" : "false"}
                  className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer"
                >
                  <span>{copy.voiceMatch}</span>
                  <Switch
                    checked={sat.voice_match_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { voice_match_enabled: v })}
                  />
                </label>

                <label
                  data-checked={sat.trimming_enabled ? "true" : "false"}
                  className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer"
                >
                  <span>{copy.trimming}</span>
                  <Switch
                    checked={sat.trimming_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { trimming_enabled: v })}
                  />
                </label>

                <label
                  data-checked={sat.denoise_enabled ? "true" : "false"}
                  className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer"
                >
                  <span>{copy.denoise}</span>
                  <Switch
                    checked={sat.denoise_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { denoise_enabled: v })}
                  />
                </label>

                <label
                  data-checked={sat.isolation_enabled ? "true" : "false"}
                  className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer"
                >
                  <span className="flex items-center gap-1.5">
                    <SparklesIcon className="size-3.5 text-primary shrink-0" />
                    {copy.voxlockIsolation}
                  </span>
                  <Switch
                    checked={sat.isolation_enabled}
                    onCheckedChange={(v) => void patch(sat.entity_id, { isolation_enabled: v })}
                  />
                </label>

                <label
                  data-checked={(sat.agc_enabled ?? true) ? "true" : "false"}
                  className="voice-toggle flex items-center justify-between gap-3 rounded-lg border border-border/60 bg-muted/15 px-3 py-2.5 cursor-pointer sm:col-span-2"
                >
                  <span>{copy.softwareAgc}</span>
                  <Switch
                    checked={sat.agc_enabled ?? true}
                    onCheckedChange={(v) => void patch(sat.entity_id, { agc_enabled: v })}
                  />
                </label>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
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
                    <option value="groups">{msg.voiceSatPolicyGroups}</option>
                  </select>
                </label>

                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.eosLabel}</span>
                  <select
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={sat.eos_override || ""}
                    onChange={(e) =>
                      void patch(sat.entity_id, {
                        eos_override: (e.target.value || null) as "turbo" | "ultrafast" | "fast" | "default" | "relaxed" | null,
                      })
                    }
                  >
                    <option value="">{copy.eosInherit}</option>
                    <option value="turbo">{msg.voiceEosTurbo}</option>
                    <option value="ultrafast">{msg.voiceEosUltraFast}</option>
                    <option value="fast">{copy.eosFast}</option>
                    <option value="default">{copy.eosDefault}</option>
                    <option value="relaxed">{copy.eosRelaxed}</option>
                  </select>
                </label>

                <label className="voice-field flex flex-col gap-1">
                  <span className="text-muted-foreground font-medium">{copy.rejectFeedbackVoice}</span>
                  <select
                    aria-label={`${sat.name} ${copy.rejectFeedbackVoice}`}
                    className="voice-select rounded-md border border-input bg-background text-xs"
                    value={sat.reject_feedback_override || ""}
                    onChange={(e) =>
                      void patch(sat.entity_id, {
                        reject_feedback_override: (e.target.value || null) as RejectFeedbackMode | null,
                      })
                    }
                  >
                    <option value="">{copy.eosInherit}</option>
                    <option value="off">{copy.rejectFeedbackOff}</option>
                    <option value="sound">{copy.rejectFeedbackSound}</option>
                    <option value="speech">{copy.rejectFeedbackSpeech}</option>
                  </select>
                </label>
              </div>

              {(() => {
                const chimeVal = thrDrafts[sat.entity_id]?.chime ?? sat.chime_cut_ms ?? 0;
                return (
                  <div className="flex flex-col gap-1.5 rounded-lg border border-border/60 bg-muted/10 p-3">
                    <div className="flex items-center justify-between gap-1.5">
                      <span className="text-muted-foreground font-medium">{copy.chimeCutLabel}</span>
                      <div className="flex items-center gap-1">
                        <span className="mono text-[11px] font-medium">
                          {chimeVal === 0 ? `${copy.chimeCutAuto} (0 ms)` : `${chimeVal} ms`}
                        </span>
                        {(sat.chime_cut_ms ?? 0) > 0 ? (
                          <button
                            type="button"
                            title={copy.chimeCutAuto}
                            aria-label={`${copy.chimeCutAuto} ${copy.chimeCutLabel}`}
                            onClick={() => void patch(sat.entity_id, { chime_cut_ms: 0 })}
                            className="inline-flex items-center rounded p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground"
                          >
                            <RotateCcwIcon className="size-3" />
                          </button>
                        ) : null}
                      </div>
                    </div>
                    <input
                      type="range"
                      aria-label={`${sat.name} ${copy.chimeCutLabel}`}
                      min={0}
                      max={2000}
                      step={10}
                      value={chimeVal}
                      onChange={(e) => {
                        const v = Number(e.target.value);
                        setThrDrafts((prev) => ({ ...prev, [sat.entity_id]: { ...prev[sat.entity_id], chime: v } }));
                      }}
                      onPointerUp={(e) => void commitDraft(sat.entity_id, "chime", Number(e.currentTarget.value))}
                      onTouchEnd={(e) => void commitDraft(sat.entity_id, "chime", Number(e.currentTarget.value))}
                      onKeyUp={(e) => void commitDraft(sat.entity_id, "chime", Number(e.currentTarget.value))}
                      onBlur={(e) => {
                        if (thrDrafts[sat.entity_id]?.chime != null) {
                          void commitDraft(sat.entity_id, "chime", Number(e.currentTarget.value));
                        }
                      }}
                    />
                    <span className="text-[11px] text-muted-foreground">{copy.chimeCutHint}</span>
                  </div>
                );
              })()}

              {sat.voice_match_enabled ? (
                <div className="grid grid-cols-1 gap-3 rounded-lg border border-border/60 bg-muted/10 p-3 sm:grid-cols-2">
                  {(() => {
                    const draft = thrDrafts[sat.entity_id];
                    const recSaved = sat.recognition_threshold_override;
                    const recVal = draft?.rec ?? recSaved ?? globalRecThr;
                    const otherSaved = sat.other_voice_threshold_override;
                    const otherVal = draft?.other ?? otherSaved ?? globalOtherThr;
                    return (
                      <>
                        <div className="flex flex-col gap-1">
                          <div className="flex items-center justify-between gap-1.5">
                            <span className="text-muted-foreground font-medium">{copy.recThresholdLabel}</span>
                            <div className="flex items-center gap-1">
                              <span className="mono text-[11px] font-medium">
                                {recSaved == null && draft?.rec == null
                                  ? `${copy.inheritGlobal} (${recVal.toFixed(2)})`
                                  : `${recVal.toFixed(2)} (${Math.round(recVal * 100)}%)`}
                              </span>
                              {recSaved != null ? (
                                <button
                                  type="button"
                                  title={copy.eosInherit}
                                  aria-label={`${copy.eosInherit} ${copy.recThresholdLabel}`}
                                  onClick={() => void patch(sat.entity_id, { recognition_threshold_override: null })}
                                  className="inline-flex items-center rounded p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground"
                                >
                                  <RotateCcwIcon className="size-3" />
                                </button>
                              ) : null}
                            </div>
                          </div>
                          <input
                            type="range"
                            aria-label={`${sat.name} ${copy.recThresholdLabel}`}
                            min={0.1}
                            max={0.95}
                            step={0.01}
                            value={recVal}
                            onChange={(e) => {
                              const v = Number(e.target.value);
                              setThrDrafts((prev) => ({ ...prev, [sat.entity_id]: { ...prev[sat.entity_id], rec: v } }));
                            }}
                            onPointerUp={(e) => void commitDraft(sat.entity_id, "rec", Number(e.currentTarget.value))}
                            onTouchEnd={(e) => void commitDraft(sat.entity_id, "rec", Number(e.currentTarget.value))}
                            onKeyUp={(e) => void commitDraft(sat.entity_id, "rec", Number(e.currentTarget.value))}
                            onBlur={(e) => {
                              if (draft?.rec != null) void commitDraft(sat.entity_id, "rec", Number(e.currentTarget.value));
                            }}
                          />
                        </div>

                        <div className="flex flex-col gap-1">
                          <div className="flex items-center justify-between gap-1.5">
                            <span className="text-muted-foreground font-medium">{copy.otherThresholdLabel}</span>
                            <div className="flex items-center gap-1">
                              <span className="mono text-[11px] font-medium">
                                {otherSaved == null && draft?.other == null
                                  ? `${copy.inheritGlobal} (${otherVal.toFixed(2)})`
                                  : `${otherVal.toFixed(2)} (${Math.round(otherVal * 100)}%)`}
                              </span>
                              {otherSaved != null ? (
                                <button
                                  type="button"
                                  title={copy.eosInherit}
                                  aria-label={`${copy.eosInherit} ${copy.otherThresholdLabel}`}
                                  onClick={() => void patch(sat.entity_id, { other_voice_threshold_override: null })}
                                  className="inline-flex items-center rounded p-0.5 text-muted-foreground hover:bg-muted hover:text-foreground"
                                >
                                  <RotateCcwIcon className="size-3" />
                                </button>
                              ) : null}
                            </div>
                          </div>
                          <input
                            type="range"
                            aria-label={`${sat.name} ${copy.otherThresholdLabel}`}
                            min={0.05}
                            max={0.85}
                            step={0.01}
                            value={otherVal}
                            onChange={(e) => {
                              const v = Number(e.target.value);
                              setThrDrafts((prev) => ({ ...prev, [sat.entity_id]: { ...prev[sat.entity_id], other: v } }));
                            }}
                            onPointerUp={(e) => void commitDraft(sat.entity_id, "other", Number(e.currentTarget.value))}
                            onTouchEnd={(e) => void commitDraft(sat.entity_id, "other", Number(e.currentTarget.value))}
                            onKeyUp={(e) => void commitDraft(sat.entity_id, "other", Number(e.currentTarget.value))}
                            onBlur={(e) => {
                              if (draft?.other != null) void commitDraft(sat.entity_id, "other", Number(e.currentTarget.value));
                            }}
                          />
                        </div>
                      </>
                    );
                  })()}
                </div>
              ) : null}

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

              {sat.policy === "groups" ? (
                <div className="flex flex-col gap-1.5 rounded-lg border border-border/60 bg-muted/10 p-2.5">
                  <span className="text-[11px] text-muted-foreground font-medium flex items-center gap-1.5">
                    <UsersIcon className="size-3 text-primary" />
                    {msg.voiceSatAllowedGroups}
                  </span>
                  {rbacGroups.length === 0 ? (
                    <span className="text-[11px] text-muted-foreground">
                      {de
                        ? "Noch keine Gruppen angelegt (Einstellungen → Zugriff & Rollen → Gruppen)."
                        : "No RBAC groups yet (Settings → Access & Roles → Groups)."}
                    </span>
                  ) : (
                    <div className="flex flex-wrap gap-1.5">
                      {rbacGroups.map((g) => {
                        const current = sat.allowed_groups ?? [];
                        const allowed = current.includes(g.id);
                        const toggle = () => {
                          const next = allowed ? current.filter((x) => x !== g.id) : [...current, g.id];
                          void patch(sat.entity_id, { allowed_groups: next });
                        };
                        return (
                          <button
                            key={g.id}
                            type="button"
                            onClick={toggle}
                            className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs transition ${
                              allowed
                                ? "border-primary bg-primary/15 text-foreground"
                                : "border-border text-muted-foreground hover:text-foreground"
                            }`}
                          >
                            <UsersIcon className="size-3" />
                            <span>{g.name}</span>
                            <span className="mono text-[10px] opacity-70">{g.member_ids.length}</span>
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>
              ) : null}

              {/* Person LED Color Indicator & Visual Effects */}
              <div
                data-checked={sat.led_indicator_enabled ? "true" : "false"}
                className="klar-toggle-card flex flex-col gap-2 rounded-lg border border-border/60 bg-muted/10 p-3"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-muted-foreground font-medium flex items-center gap-1.5">
                    <LightbulbIcon className="size-3.5 text-amber-400" />
                    {msg.voiceSatLedTitle}
                  </span>
                  <Switch
                    checked={Boolean(sat.led_indicator_enabled)}
                    onCheckedChange={(v) => void patch(sat.entity_id, { led_indicator_enabled: v })}
                  />
                </div>
                {sat.led_indicator_enabled ? (
                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <label className="voice-field flex flex-col gap-1">
                      <span className="text-[11px] text-muted-foreground">{de ? "LED / RGB-Licht" : "LED / RGB Light"}</span>
                      <select
                        className="voice-select rounded-md border border-input bg-background text-xs"
                        value={sat.led_entity || ""}
                        onChange={(e) => void patch(sat.entity_id, { led_entity: e.target.value || null })}
                      >
                        <option value="">{de ? "— LED-Entität wählen —" : "— Select LED entity —"}</option>
                        {haLights.map((lt) => (
                          <option key={lt.entity_id} value={lt.entity_id}>
                            {lt.name} ({lt.entity_id})
                          </option>
                        ))}
                        {sat.led_entity && !haLights.some((lt) => lt.entity_id === sat.led_entity) ? (
                          <option value={sat.led_entity}>{sat.led_entity}</option>
                        ) : null}
                      </select>
                    </label>
                    <label className="voice-field flex flex-col gap-1">
                      <span className="text-[11px] text-muted-foreground">{de ? "Effekt" : "Effect"}</span>
                      <select
                        className="voice-select rounded-md border border-input bg-background text-xs"
                        value={sat.led_effect || "pulse"}
                        onChange={(e) => void patch(sat.entity_id, { led_effect: e.target.value })}
                      >
                        {LED_EFFECT_OPTIONS.map((ef) => (
                          <option key={ef.id} value={ef.id}>
                            {de ? ef.de : ef.en}
                          </option>
                        ))}
                      </select>
                    </label>
                  </div>
                ) : null}
              </div>

              <div className="flex flex-wrap justify-end gap-2 pt-0.5">
                {sat.led_indicator_enabled && sat.led_entity ? (
                  <Button
                    type="button"
                    size="sm"
                    variant="ghost"
                    onClick={() =>
                      void voiceApi
                        .testSatelliteLed(sat.entity_id, {
                          led_entity: sat.led_entity || undefined,
                          color: people[0]?.color || "#4F8A6E",
                          effect: sat.led_effect || "pulse",
                        })
                        .then(() => toast.success(de ? "LED-Effekt ausgelöst" : "LED effect triggered"))
                        .catch((err) => toast.error(err instanceof Error ? err.message : String(err)))
                    }
                  >
                    <LightbulbIcon className="size-3.5 text-amber-400" />
                    {msg.voiceSatLedTest}
                  </Button>
                ) : null}
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  onClick={() =>
                    void voiceApi
                      .testSatelliteFeedback(sat.entity_id, "voice_match")
                      .then(() => toast.success(copy.testOnSat))
                      .catch((err) => toast.error(err instanceof Error ? err.message : String(err)))
                  }
                >
                  <Volume2Icon className="size-3.5" />
                  {copy.testOnSat}
                </Button>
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
