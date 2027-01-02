import { BanIcon, CheckCircle2Icon, PlayIcon, ShieldAlertIcon, SparklesIcon, TableIcon, UsersIcon } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { api } from "../../api";
import { SearchSelect } from "../SearchSelect";
import { domainLabel, rbacCopy } from "./rbacCopy";
import type { PermEffect, RbacCatalog, RbacConfig, RbacEvaluateOut, RbacGroup, RbacPersonView, RbacRole } from "./rbacTypes";

const SAMPLE_UTTERANCES_DE = [
  "Mach das Licht im Wohnzimmer an",
  "Schließ die Haustür auf",
  "Stell die Heizung im Wohnzimmer auf 24 Grad",
  "Alle Lichter aus",
  "Wie warm ist es im Wohnzimmer?",
];

const SAMPLE_UTTERANCES_EN = [
  "Turn on the living room light",
  "Unlock the front door",
  "Set the living room heating to 24 degrees",
  "Turn off all lights",
  "What is the temperature in the living room?",
];

const MATRIX_COLUMNS = [
  { key: "domain:light", domain: "light", labelDe: "Lichter", labelEn: "Lights" },
  { key: "domain:climate", domain: "climate", labelDe: "Klima", labelEn: "Climate" },
  { key: "domain:cover", domain: "cover", labelDe: "Rollos", labelEn: "Covers" },
  { key: "domain:lock", domain: "lock", labelDe: "Schlösser", labelEn: "Locks" },
  { key: "domain:media_player", domain: "media_player", labelDe: "Medien", labelEn: "Media" },
  { key: "cap:ai.chat", capability: "ai.chat", labelDe: "KI-Chat", labelEn: "AI Chat" },
  { key: "cap:admin.settings", capability: "admin.settings", labelDe: "Admin", labelEn: "Admin" },
] as const;

function evalRolesForCol(roleList: RbacRole[], col: (typeof MATRIX_COLUMNS)[number]): PermEffect {
  if (roleList.length === 0) return "allow";

  if ("capability" in col) {
    const anyOn = roleList.some((r) => r.permissions.capabilities[col.capability] !== false);
    return anyOn ? "allow" : "deny";
  }

  let hasDeny = false;
  let hasAllow = false;
  let hasConfirm = false;
  let bestDefault: PermEffect = "deny";
  const rank = (e: PermEffect) => (e === "allow" ? 0 : e === "confirm" ? 1 : 2);

  for (const r of roleList) {
    const explicit = r.permissions.domains[col.domain];
    if (explicit) {
      if (explicit === "deny") hasDeny = true;
      else if (explicit === "allow") hasAllow = true;
      else hasConfirm = true;
    } else if (rank(r.permissions.default_domain) < rank(bestDefault)) {
      bestDefault = r.permissions.default_domain;
    }
  }
  if (hasDeny) return "deny";
  if (hasAllow) return "allow";
  if (hasConfirm) return "confirm";
  return bestDefault;
}

function quickLocalEval(
  config: RbacConfig,
  userId: string | undefined,
  col: (typeof MATRIX_COLUMNS)[number],
): PermEffect {
  if (!config.enabled) return "allow";
  const byId = new Map(config.roles.map((r) => [r.id, r]));
  const roleList: RbacRole[] = [];
  const seen = new Set<string>();

  if (!userId || userId === "unknown") {
    const r = byId.get(config.unknown_speaker_role_id) ?? byId.get("user");
    if (r) roleList.push(r);
  } else {
    const b = config.user_bindings.find((item) => item.user_id === userId);
    for (const rid of b?.role_ids ?? []) {
      const r = byId.get(rid);
      if (r && !seen.has(r.id)) {
        seen.add(r.id);
        roleList.push(r);
      }
    }
    for (const g of config.groups) {
      if (!g.member_ids.includes(userId)) continue;
      for (const rid of g.role_ids) {
        const r = byId.get(rid);
        if (r && !seen.has(r.id)) {
          seen.add(r.id);
          roleList.push(r);
        }
      }
    }
    if (roleList.length === 0) {
      const def = byId.get(config.default_role_id) ?? byId.get("user");
      if (def) roleList.push(def);
    }
  }
  return evalRolesForCol(roleList, col);
}

function quickLocalEvalGroup(
  config: RbacConfig,
  group: RbacGroup,
  col: (typeof MATRIX_COLUMNS)[number],
): PermEffect {
  if (!config.enabled) return "allow";
  const byId = new Map(config.roles.map((r) => [r.id, r]));
  const roleList: RbacRole[] = [];
  const seen = new Set<string>();
  for (const rid of group.role_ids) {
    const r = byId.get(rid);
    if (r && !seen.has(r.id)) {
      seen.add(r.id);
      roleList.push(r);
    }
  }
  if (roleList.length === 0) {
    const def = byId.get(config.default_role_id) ?? byId.get("user");
    if (def) roleList.push(def);
  }
  return evalRolesForCol(roleList, col);
}

export function PermissionSimulatorPanel({
  config,
  people,
  catalog,
  locale,
}: {
  config: RbacConfig;
  people: RbacPersonView[];
  catalog: RbacCatalog;
  locale: string;
}) {
  const copy = rbacCopy(locale);
  const [mode, setMode] = useState<"utterance" | "target">("utterance");
  const [matrixFilter, setMatrixFilter] = useState<"all" | "people" | "groups">("all");
  const [userId, setUserId] = useState<string>(() => people[0]?.id ?? (config.groups[0] ? `group:${config.groups[0].id}` : "unknown"));
  const [utterance, setUtterance] = useState(() =>
    copy.de ? SAMPLE_UTTERANCES_DE[1]! : SAMPLE_UTTERANCES_EN[1]!,
  );
  const [domain, setDomain] = useState("lock");
  const [area, setArea] = useState("");
  const [entityId, setEntityId] = useState("");
  const [capability, setCapability] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<RbacEvaluateOut | null>(null);
  const [error, setError] = useState("");

  const domainOptions = useMemo(
    () => catalog.domains.map((d) => ({ value: d.domain, label: `${domainLabel(d.domain, locale)} (${d.domain})` })),
    [catalog.domains, locale],
  );
  const areaOptions = useMemo(
    () => catalog.areas.map((a) => ({ value: a.area_id, label: a.name })),
    [catalog.areas],
  );
  const entityOptions = useMemo(
    () => catalog.entities.map((e) => ({ value: e.entity_id, label: `${e.name || e.entity_id} (${e.entity_id})` })),
    [catalog.entities],
  );
  const capOptions = useMemo(
    () => catalog.capabilities.map((c) => ({ value: c.id, label: copy.de ? c.label_de : c.label_en })),
    [catalog.capabilities, copy.de],
  );

  const evalSeqRef = useRef(0);

  const validSubject = useMemo(() => {
    if (userId === "unknown") return userId;
    if (userId.startsWith("group:")) {
      const gid = userId.slice(6);
      if (config.groups.some((g) => g.id === gid)) return userId;
    } else if (people.some((p) => p.id === userId)) {
      return userId;
    }
    return people[0]?.id ?? (config.groups[0] ? `group:${config.groups[0].id}` : "unknown");
  }, [userId, people, config.groups]);

  const runEval = async (overrideUtterance?: string) => {
    const seq = ++evalSeqRef.current;
    setBusy(true);
    setError("");
    try {
      const text = (overrideUtterance ?? utterance).trim();
      const isGroup = validSubject.startsWith("group:");
      const subject = isGroup ? { group_id: validSubject.slice(6), user_id: validSubject } : { user_id: validSubject };
      const body =
        mode === "utterance"
          ? {
              ...subject,
              utterance: text,
              language: copy.de ? "de" : "en",
              config,
            }
          : {
              ...subject,
              domain: domain || undefined,
              area: area || undefined,
              entity_id: entityId || undefined,
              capability: capability || undefined,
              config,
            };
      const out = await api.evaluateRbac(body);
      if (seq === evalSeqRef.current) setResult(out);
    } catch (err) {
      if (seq === evalSeqRef.current) setError(String(err));
    } finally {
      if (seq === evalSeqRef.current) setBusy(false);
    }
  };

  useEffect(() => {
    const timer = window.setTimeout(() => {
      if (mode === "utterance" && !utterance.trim()) return;
      void runEval();
    }, 180);
    return () => window.clearTimeout(timer);
    // Re-evaluate automatically when draft config, person, or target changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [config, userId, mode, domain, area, entityId, capability]);

  const samples = copy.de ? SAMPLE_UTTERANCES_DE : SAMPLE_UTTERANCES_EN;
  const dec = result?.decision;

  const matrixRows = [
    ...people.map((p) => ({ id: p.id, name: p.name, color: p.color })),
    { id: "unknown", name: copy.unknownSpeaker, color: "#64748B" },
  ];

  return (
    <div className="grid gap-4">
      <Card className="klar-surface-card">
        <CardContent className="grid gap-4 py-4">
          <div className="flex flex-wrap items-start justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold m-0 flex items-center gap-1.5">
                <SparklesIcon className="size-4 text-primary" aria-hidden="true" />
                {copy.simTitle}
              </h3>
              <p className="muted text-xs m-0 mt-0.5">{copy.simHint}</p>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                className={`chip cursor-pointer${mode === "utterance" ? " on" : ""}`}
                onClick={() => setMode("utterance")}
              >
                {copy.simModeUtterance}
              </button>
              <button
                type="button"
                className={`chip cursor-pointer${mode === "target" ? " on" : ""}`}
                onClick={() => setMode("target")}
              >
                {copy.simModeTarget}
              </button>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
            <div>
              <label htmlFor="klar-sim-user" className="text-xs text-muted-foreground block mb-1">
                {copy.simPerson}
              </label>
              <select
                id="klar-sim-user"
                value={validSubject}
                onChange={(ev) => setUserId(ev.target.value)}
                className="w-full"
              >
                <optgroup label={copy.tabPeople}>
                  {people.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
                  <option value="unknown">{copy.unknownSpeaker}</option>
                </optgroup>
                {config.groups.length > 0 ? (
                  <optgroup label={copy.tabGroups}>
                    {config.groups.map((g) => (
                      <option key={`group:${g.id}`} value={`group:${g.id}`}>
                        {g.name} ({copy.membersCount(g.member_ids.length)})
                      </option>
                    ))}
                  </optgroup>
                ) : null}
              </select>
            </div>

            {mode === "utterance" ? (
              <div className="md:col-span-2">
                <label htmlFor="klar-sim-text" className="text-xs text-muted-foreground block mb-1">
                  {copy.simModeUtterance}
                </label>
                <div className="flex gap-2">
                  <input
                    id="klar-sim-text"
                    value={utterance}
                    onChange={(ev) => setUtterance(ev.target.value)}
                    onKeyDown={(ev) => {
                      if (ev.key === "Enter") {
                        ev.preventDefault();
                        void runEval();
                      }
                    }}
                    placeholder={copy.simUtterancePlaceholder}
                    className="flex-1 min-w-0"
                  />
                  <Button variant="default" size="sm" type="button" disabled={busy || !utterance.trim()} onClick={() => void runEval()}>
                    <PlayIcon className="size-3.5" />
                    {copy.simRun}
                  </Button>
                </div>
              </div>
            ) : (
              <div className="md:col-span-2 grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                <div>
                  <label htmlFor="klar-sim-domain" className="text-xs text-muted-foreground block mb-1">
                    Domain
                  </label>
                  <SearchSelect id="klar-sim-domain" value={domain} options={domainOptions} onChange={setDomain} placeholder="Domain" />
                </div>
                <div>
                  <label htmlFor="klar-sim-area" className="text-xs text-muted-foreground block mb-1">
                    {copy.areasTitle}
                  </label>
                  <SearchSelect id="klar-sim-area" value={area} options={areaOptions} onChange={setArea} placeholder={copy.areasTitle} />
                </div>
                <div>
                  <label htmlFor="klar-sim-entity" className="text-xs text-muted-foreground block mb-1">
                    {copy.de ? "Einzelgerät" : "Device"}
                  </label>
                  <SearchSelect id="klar-sim-entity" value={entityId} options={entityOptions} onChange={setEntityId} placeholder="entity_id" />
                </div>
                <div>
                  <label htmlFor="klar-sim-cap" className="text-xs text-muted-foreground block mb-1">
                    {copy.de ? "Plattform-Funktion" : "Capability"}
                  </label>
                  <SearchSelect id="klar-sim-cap" value={capability} options={capOptions} onChange={setCapability} placeholder="capability" />
                </div>
              </div>
            )}
          </div>

          {mode === "utterance" ? (
            <div className="flex flex-wrap gap-1.5">
              {samples.map((sample) => (
                <button
                  key={sample}
                  type="button"
                  className="klar-sample-pill"
                  onClick={() => {
                    setUtterance(sample);
                    void runEval(sample);
                  }}
                >
                  {sample}
                </button>
              ))}
            </div>
          ) : null}

          {error ? <p className="danger text-xs m-0">{error}</p> : null}

          {dec ? (
            <div
              className={`rounded-xl border p-4 grid gap-2.5 ${
                dec.effect === "allow"
                  ? "border-emerald-500/40 bg-emerald-500/10"
                  : dec.effect === "confirm"
                    ? "border-amber-500/40 bg-amber-500/10"
                    : "border-rose-500/40 bg-rose-500/10"
              }`}
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  {dec.effect === "allow" ? (
                    <CheckCircle2Icon className="size-5 text-emerald-600 dark:text-emerald-400" />
                  ) : dec.effect === "confirm" ? (
                    <ShieldAlertIcon className="size-5 text-amber-600 dark:text-amber-400" />
                  ) : (
                    <BanIcon className="size-5 text-rose-600 dark:text-rose-400" />
                  )}
                  <strong className="text-sm tracking-wide">
                    {dec.effect === "allow"
                      ? copy.verdictAllow
                      : dec.effect === "confirm"
                        ? copy.verdictConfirm
                        : copy.verdictDeny}
                  </strong>
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {dec.effective_roles.map((r) => (
                    <span key={`${r.id}-${r.via}`} className="chip text-[11px] inline-flex items-center gap-1.5">
                      <span className="size-2 rounded-full" style={{ background: r.color }} />
                      {r.name}
                    </span>
                  ))}
                </div>
              </div>
              <p className="text-xs m-0 text-foreground/90">
                {dec.matched_role_name ? <strong>{dec.matched_role_name}</strong> : null}
                {dec.matched_role_name ? " · " : ""}
                <span className="mono text-[11px] opacity-80">{dec.source}</span> — {dec.detail}
              </p>
              {result?.parsed_intent || result?.parsed_domain || result?.parsed_entity_id ? (
                <div className="flex flex-wrap gap-1.5 pt-1">
                  {result.parsed_intent ? <span className="chip mono text-[10px]">intent: {result.parsed_intent}</span> : null}
                  {result.parsed_domain ? <span className="chip mono text-[10px]">domain: {result.parsed_domain}</span> : null}
                  {result.parsed_area ? <span className="chip mono text-[10px]">area: {result.parsed_area}</span> : null}
                  {result.parsed_entity_id ? <span className="chip mono text-[10px]">entity: {result.parsed_entity_id}</span> : null}
                </div>
              ) : null}
            </div>
          ) : null}
        </CardContent>
      </Card>

      {/* At-a-glance Permission Matrix (People & Groups) */}
      <Card className="klar-surface-card">
        <CardContent className="grid gap-3 py-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-sm font-semibold m-0 flex items-center gap-1.5">
              <TableIcon className="size-4 text-primary" aria-hidden="true" />
              {copy.simMatrixTitle}
            </h3>
            <div className="flex items-center gap-1.5">
              {(
                [
                  { id: "all", label: copy.de ? "Alle" : "All" },
                  { id: "people", label: `${copy.tabPeople} (${matrixRows.length})` },
                  { id: "groups", label: `${copy.tabGroups} (${config.groups.length})` },
                ] as const
              ).map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  className={`chip cursor-pointer${matrixFilter === tab.id ? " on" : ""}`}
                  onClick={() => setMatrixFilter(tab.id)}
                >
                  {tab.label}
                </button>
              ))}
            </div>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-xs border-collapse">
              <thead>
                <tr className="border-b border-border text-left text-muted-foreground">
                  <th className="py-2 pr-3 font-medium">
                    {copy.de ? "Person / Gruppe" : "Person / Group"}
                  </th>
                  {MATRIX_COLUMNS.map((col) => (
                    <th key={col.key} className="py-2 px-2 font-medium text-center">
                      {copy.de ? col.labelDe : col.labelEn}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {matrixFilter !== "groups" ? (
                  <>
                    {matrixFilter === "all" && config.groups.length > 0 ? (
                      <tr className="border-b border-border/40 bg-muted/20">
                        <td colSpan={MATRIX_COLUMNS.length + 1} className="py-1.5 px-1 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                          {copy.tabPeople} ({matrixRows.length})
                        </td>
                      </tr>
                    ) : null}
                    {matrixRows.map((row) => {
                      const active = userId === row.id;
                      return (
                        <tr
                          key={row.id}
                          onClick={() => setUserId(row.id)}
                          className={`border-b border-border/50 last:border-b-0 cursor-pointer transition ${
                            active ? "bg-primary/10" : "hover:bg-muted/20"
                          }`}
                        >
                          <td className="py-2.5 pr-3 font-medium whitespace-nowrap">
                            <span className="inline-flex items-center gap-2">
                              <span className="size-2.5 rounded-full shrink-0" style={{ background: row.color }} />
                              {row.name}
                            </span>
                          </td>
                          {MATRIX_COLUMNS.map((col) => {
                            const eff = quickLocalEval(config, row.id, col);
                            return (
                              <td key={col.key} className="py-2 px-2 text-center">
                                <span
                                  className={`inline-flex items-center justify-center rounded-md px-2 py-0.5 text-[11px] font-medium ${
                                    eff === "allow"
                                      ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                                      : eff === "confirm"
                                        ? "bg-amber-500/15 text-amber-600 dark:text-amber-400"
                                        : "bg-rose-500/15 text-rose-600 dark:text-rose-400"
                                  }`}
                                >
                                  {eff === "allow" ? "✓" : eff === "confirm" ? "?" : "✕"}
                                </span>
                              </td>
                            );
                          })}
                        </tr>
                      );
                    })}
                  </>
                ) : null}

                {matrixFilter !== "people" ? (
                  <>
                    {matrixFilter === "all" && config.groups.length > 0 ? (
                      <tr className="border-b border-border/40 bg-muted/20">
                        <td colSpan={MATRIX_COLUMNS.length + 1} className="py-1.5 px-1 text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                          {copy.tabGroups} ({config.groups.length})
                        </td>
                      </tr>
                    ) : null}
                    {config.groups.length === 0 && matrixFilter === "groups" ? (
                      <tr>
                        <td colSpan={MATRIX_COLUMNS.length + 1} className="py-6 text-center text-muted-foreground">
                          {copy.noGroupsYet}
                        </td>
                      </tr>
                    ) : null}
                    {config.groups.map((group) => {
                      const simKey = `group:${group.id}`;
                      const active = userId === simKey;
                      const roleNames = group.role_ids
                        .map((rid) => config.roles.find((r) => r.id === rid)?.name)
                        .filter(Boolean) as string[];
                      return (
                        <tr
                          key={simKey}
                          onClick={() => setUserId(simKey)}
                          className={`border-b border-border/50 last:border-b-0 cursor-pointer transition ${
                            active ? "bg-primary/10" : "hover:bg-muted/20"
                          }`}
                        >
                          <td className="py-2.5 pr-3 font-medium whitespace-nowrap">
                            <span className="inline-flex items-center gap-2">
                              <span
                                className="inline-flex size-5 items-center justify-center rounded-md shrink-0"
                                style={{ background: `${group.color}26`, color: group.color }}
                              >
                                <UsersIcon className="size-3" aria-hidden="true" />
                              </span>
                              <span>{group.name}</span>
                              <span className="chip text-[10px]">{copy.membersCount(group.member_ids.length)}</span>
                              {roleNames.length > 0 ? (
                                <span className="text-[10px] text-muted-foreground">{roleNames.join(", ")}</span>
                              ) : null}
                            </span>
                          </td>
                          {MATRIX_COLUMNS.map((col) => {
                            const eff = quickLocalEvalGroup(config, group, col);
                            return (
                              <td key={col.key} className="py-2 px-2 text-center">
                                <span
                                  className={`inline-flex items-center justify-center rounded-md px-2 py-0.5 text-[11px] font-medium ${
                                    eff === "allow"
                                      ? "bg-emerald-500/15 text-emerald-600 dark:text-emerald-400"
                                      : eff === "confirm"
                                        ? "bg-amber-500/15 text-amber-600 dark:text-amber-400"
                                        : "bg-rose-500/15 text-rose-600 dark:text-rose-400"
                                  }`}
                                >
                                  {eff === "allow" ? "✓" : eff === "confirm" ? "?" : "✕"}
                                </span>
                              </td>
                            );
                          })}
                        </tr>
                      );
                    })}
                  </>
                ) : null}
              </tbody>
            </table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
