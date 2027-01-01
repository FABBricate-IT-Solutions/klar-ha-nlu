import {
  ClockIcon,
  CopyIcon,
  CpuIcon,
  HomeIcon,
  LayersIcon,
  RotateCcwIcon,
  SearchIcon,
  SlidersHorizontalIcon,
  Trash2Icon,
  XIcon,
} from "lucide-react";
import { useMemo, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { SearchSelect } from "../SearchSelect";
import { PermSegmented, type TriOrInherit } from "./PermSegmented";
import {
  allCapsRecord,
  buildAllowAllPermissions,
  domainLabel,
  RBAC_PALETTE,
  rbacCopy,
  ROLE_ICONS,
  WEEKDAYS,
} from "./rbacCopy";
import type { PermEffect, RbacCatalog, RbacRole, RolePermissions, TimeSchedule } from "./rbacTypes";

type RoleSubTab = "capabilities" | "domains" | "spatial" | "intents";

function RoleBadgeIcon({ iconId, className }: { iconId: string; className?: string }) {
  const entry = ROLE_ICONS.find((item) => item.id === iconId) ?? ROLE_ICONS[1];
  const Comp = entry.Icon;
  return <Comp className={className} aria-hidden="true" />;
}

export function RoleEditorPanel({
  role,
  catalog,
  locale,
  memberCount,
  onChange,
  onDuplicate,
  onDelete,
}: {
  role: RbacRole;
  catalog: RbacCatalog;
  locale: string;
  memberCount: number;
  onChange: (next: RbacRole) => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const copy = rbacCopy(locale);
  const [subTab, setSubTab] = useState<RoleSubTab>("capabilities");
  const [domainQuery, setDomainQuery] = useState("");
  const [confirmDelete, setConfirmDelete] = useState(false);

  const perms = role.permissions;

  const updatePerms = (patch: Partial<RolePermissions>) => {
    onChange({ ...role, permissions: { ...perms, ...patch } });
  };

  // Live summary stats across domains & capabilities
  const stats = useMemo(() => {
    let allow = 0;
    let confirm = 0;
    let deny = 0;
    for (const d of catalog.domains) {
      const eff = perms.domains[d.domain] ?? perms.default_domain;
      if (eff === "allow") allow += 1;
      else if (eff === "confirm") confirm += 1;
      else deny += 1;
    }
    const capsTotal = catalog.capabilities.length;
    const capsOn = catalog.capabilities.filter((c) => perms.capabilities[c.id] !== false).length;
    const overrideCount =
      Object.keys(perms.domains).length +
      Object.keys(perms.areas).length +
      Object.keys(perms.floors).length +
      Object.keys(perms.intents).length +
      Object.keys(perms.entities).length;
    return { allow, confirm, deny, total: Math.max(1, allow + confirm + deny), capsOn, capsTotal, overrideCount };
  }, [catalog.domains, catalog.capabilities, perms]);

  const filteredDomains = useMemo(() => {
    const q = domainQuery.trim().toLowerCase();
    if (!q) return catalog.domains;
    return catalog.domains.filter(
      (d) => d.domain.toLowerCase().includes(q) || domainLabel(d.domain, locale).toLowerCase().includes(q),
    );
  }, [catalog.domains, domainQuery, locale]);

  const entityOptions = useMemo(
    () =>
      catalog.entities
        .filter((e) => !(e.entity_id in perms.entities))
        .map((e) => ({ value: e.entity_id, label: `${e.name || e.entity_id} (${e.entity_id})` })),
    [catalog.entities, perms.entities],
  );

  const intentOptions = useMemo(
    () =>
      catalog.intents
        .filter((name) => !(name in perms.intents))
        .map((name) => ({ value: name, label: name })),
    [catalog.intents, perms.intents],
  );

  const entityNameById = useMemo(
    () => new Map(catalog.entities.map((e) => [e.entity_id, e.name || e.entity_id])),
    [catalog.entities],
  );

  const toggleCapGroup = (group: string, value: boolean) => {
    const next = { ...perms.capabilities };
    for (const cap of catalog.capabilities) {
      if (cap.group === group) next[cap.id] = value;
    }
    updatePerms({ capabilities: next });
  };

  const setDomainOverride = (domain: string, value: TriOrInherit) => {
    const next = { ...perms.domains };
    if (value === "inherit") delete next[domain];
    else next[domain] = value;
    updatePerms({ domains: next });
  };

  const setAreaOverride = (areaId: string, value: TriOrInherit) => {
    const next = { ...perms.areas };
    if (value === "inherit") delete next[areaId];
    else next[areaId] = value;
    updatePerms({ areas: next });
  };

  const setFloorOverride = (floorId: string, value: TriOrInherit) => {
    const next = { ...perms.floors };
    if (value === "inherit") delete next[floorId];
    else next[floorId] = value;
    updatePerms({ floors: next });
  };

  const setEntityOverride = (entityId: string, value: PermEffect | null) => {
    const next = { ...perms.entities };
    if (value === null) delete next[entityId];
    else next[entityId] = value;
    updatePerms({ entities: next });
  };

  const setIntentOverride = (intentName: string, value: PermEffect | null) => {
    const next = { ...perms.intents };
    if (value === null) delete next[intentName];
    else next[intentName] = value;
    updatePerms({ intents: next });
  };

  const schedule: TimeSchedule = perms.schedule ?? {
    enabled: false,
    from: "07:00",
    until: "22:00",
    days: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
  };

  const updateSchedule = (patch: Partial<TimeSchedule>) => {
    updatePerms({ schedule: { ...schedule, ...patch } });
  };

  const toggleDay = (dayId: string) => {
    const has = schedule.days.includes(dayId);
    const next = has ? schedule.days.filter((d) => d !== dayId) : [...schedule.days, dayId];
    updateSchedule({ days: next });
  };

  const capGroups: { key: string; title: string }[] = [
    { key: "voice", title: copy.capVoice },
    { key: "ai", title: copy.capAi },
    { key: "admin", title: copy.capAdmin },
  ];

  const subTabs: { key: RoleSubTab; label: string; Icon: typeof CpuIcon; count?: string }[] = [
    { key: "capabilities", label: copy.subCapabilities, Icon: SlidersHorizontalIcon, count: `${stats.capsOn}/${stats.capsTotal}` },
    { key: "domains", label: copy.subDomains, Icon: LayersIcon, count: String(Object.keys(perms.domains).length || "") },
    {
      key: "spatial",
      label: copy.subSpatial,
      Icon: HomeIcon,
      count: String(Object.keys(perms.areas).length + Object.keys(perms.floors).length + Object.keys(perms.entities).length || ""),
    },
    {
      key: "intents",
      label: copy.subIntentsSchedule,
      Icon: ClockIcon,
      count: String(Object.keys(perms.intents).length + (schedule.enabled ? 1 : 0) || ""),
    },
  ];

  return (
    <div className="flex flex-col gap-4 min-w-0">
      {/* Role Header Card */}
      <Card className="klar-surface-card">
        <CardContent className="flex flex-col gap-4 py-4">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="flex items-start gap-3 min-w-0 flex-1">
              <span
                className="size-11 rounded-xl flex items-center justify-center shrink-0 border"
                style={{
                  background: `color-mix(in srgb, ${role.color} 16%, transparent)`,
                  borderColor: `color-mix(in srgb, ${role.color} 40%, transparent)`,
                  color: role.color,
                }}
              >
                <RoleBadgeIcon iconId={role.icon} className="size-5" />
              </span>
              <div className="min-w-0 flex-1 grid gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <input
                    aria-label={copy.roleName}
                    value={role.name}
                    maxLength={64}
                    onChange={(ev) => onChange({ ...role, name: ev.target.value })}
                    className="font-semibold text-base min-w-[160px] max-w-xs"
                  />
                  {role.builtin ? (
                    <Badge variant="secondary" className="text-[11px]">
                      {copy.builtinBadge}
                    </Badge>
                  ) : null}
                  <span className="chip text-[11px] mono">{copy.membersCount(memberCount)}</span>
                </div>
                <input
                  aria-label={copy.roleDesc}
                  placeholder={copy.roleDesc}
                  value={role.description}
                  maxLength={240}
                  onChange={(ev) => onChange({ ...role, description: ev.target.value })}
                  className="text-xs text-muted-foreground w-full"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-1.5 shrink-0">
              <Button variant="outline" size="sm" type="button" onClick={onDuplicate}>
                <CopyIcon className="size-3.5" />
                {copy.duplicateRole}
              </Button>
              {role.builtin ? (
                <Button
                  variant="outline"
                  size="sm"
                  type="button"
                  onClick={() => onChange({ ...role, permissions: buildAllowAllPermissions(catalog.capabilities) })}
                >
                  <RotateCcwIcon className="size-3.5" />
                  {copy.resetUserRole}
                </Button>
              ) : (
                <Button variant="ghost" size="sm" type="button" className="text-destructive hover:text-destructive" onClick={() => setConfirmDelete(true)}>
                  <Trash2Icon className="size-3.5" />
                  {copy.deleteRole}
                </Button>
              )}
            </div>
          </div>

          {/* Icon + Color Swatch row */}
          <div className="flex flex-wrap items-center justify-between gap-3 pt-2 border-t border-border/60">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] text-muted-foreground mr-1">{copy.roleIcon}:</span>
              {ROLE_ICONS.map(({ id, Icon: Ic, labelDe, labelEn }) => (
                <button
                  key={id}
                  type="button"
                  title={copy.de ? labelDe : labelEn}
                  aria-label={copy.de ? labelDe : labelEn}
                  onClick={() => onChange({ ...role, icon: id })}
                  className={`size-7 rounded-md flex items-center justify-center border transition cursor-pointer ${
                    role.icon === id
                      ? "border-primary bg-primary/15 text-primary"
                      : "border-transparent bg-muted/40 text-muted-foreground hover:text-foreground"
                  }`}
                >
                  <Ic className="size-3.5" />
                </button>
              ))}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[11px] text-muted-foreground mr-1">{copy.roleColor}:</span>
              {RBAC_PALETTE.map((hex) => (
                <button
                  key={hex}
                  type="button"
                  aria-label={hex}
                  onClick={() => onChange({ ...role, color: hex })}
                  className="size-5 rounded-full transition cursor-pointer"
                  style={{
                    background: hex,
                    outline: role.color.toLowerCase() === hex.toLowerCase() ? "2px solid var(--foreground)" : "none",
                    outlineOffset: "2px",
                  }}
                />
              ))}
            </div>
          </div>

          {/* Live Permission Coverage Strip */}
          <div className="grid gap-1.5 pt-2 border-t border-border/60">
            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px]">
              <div className="flex flex-wrap items-center gap-2">
                <span className="inline-flex items-center gap-1 text-emerald-600 dark:text-emerald-400 mono">
                  <span className="size-2 rounded-full bg-emerald-500" />
                  {stats.allow} {copy.de ? "erlaubt" : "allow"}
                </span>
                <span className="inline-flex items-center gap-1 text-amber-600 dark:text-amber-400 mono">
                  <span className="size-2 rounded-full bg-amber-500" />
                  {stats.confirm} {copy.de ? "bestätigen" : "confirm"}
                </span>
                <span className="inline-flex items-center gap-1 text-rose-600 dark:text-rose-400 mono">
                  <span className="size-2 rounded-full bg-rose-500" />
                  {stats.deny} {copy.de ? "verboten" : "deny"}
                </span>
              </div>
              <span className="mono text-muted-foreground">
                {stats.capsOn}/{stats.capsTotal} {copy.de ? "Funktionen" : "capabilities"}
                {stats.overrideCount > 0 ? ` · ${stats.overrideCount} Overrides` : ""}
                {schedule.enabled ? ` · ${schedule.from}–${schedule.until}` : ""}
              </span>
            </div>
            <div className="h-1.5 w-full rounded-full overflow-hidden bg-muted flex">
              {stats.allow > 0 ? <div className="bg-emerald-500 h-full" style={{ width: `${(stats.allow / stats.total) * 100}%` }} /> : null}
              {stats.confirm > 0 ? <div className="bg-amber-500 h-full" style={{ width: `${(stats.confirm / stats.total) * 100}%` }} /> : null}
              {stats.deny > 0 ? <div className="bg-rose-500 h-full" style={{ width: `${(stats.deny / stats.total) * 100}%` }} /> : null}
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Inner Permission Sub-Tabs */}
      <div className="flex flex-wrap gap-1.5">
        {subTabs.map(({ key, label, Icon: TabIcon, count }) => (
          <button
            key={key}
            type="button"
            onClick={() => setSubTab(key)}
            className={`chip inline-flex items-center gap-1.5 cursor-pointer${subTab === key ? " on" : ""}`}
          >
            <TabIcon className="size-3.5" aria-hidden="true" />
            <span>{label}</span>
            {count ? <span className="mono text-[10px] opacity-75">{count}</span> : null}
          </button>
        ))}
      </div>

      {/* Sub-Tab 1: Capabilities */}
      {subTab === "capabilities" ? (
        <div className="grid gap-3">
          {capGroups.map((group) => {
            const items = catalog.capabilities.filter((c) => c.group === group.key);
            const activeCount = items.filter((c) => perms.capabilities[c.id] !== false).length;
            return (
              <Card key={group.key} className="klar-surface-card">
                <CardContent className="grid gap-2.5 py-4">
                  <div className="flex flex-wrap items-center justify-between gap-2 pb-2 border-b border-border/60">
                    <div className="flex items-center gap-2">
                      <h3 className="text-sm font-semibold m-0">{group.title}</h3>
                      <span className="chip text-[11px] mono">
                        {activeCount}/{items.length}
                      </span>
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button type="button" className="klar-mini-btn" onClick={() => toggleCapGroup(group.key, true)}>
                        {copy.enableAll}
                      </button>
                      <button type="button" className="klar-mini-btn" onClick={() => toggleCapGroup(group.key, false)}>
                        {copy.disableAll}
                      </button>
                    </div>
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
                    {items.map((cap) => {
                      const checked = perms.capabilities[cap.id] !== false;
                      return (
                        <div
                          key={cap.id}
                          data-checked={checked ? "true" : "false"}
                          className="klar-toggle-card flex items-start justify-between gap-3 rounded-lg border border-border/60 bg-background/50 p-2.5"
                        >
                          <div className="min-w-0">
                            <div className="text-xs font-medium text-foreground">{copy.de ? cap.label_de : cap.label_en}</div>
                            <p className="text-[11px] text-muted-foreground m-0 mt-0.5 leading-snug">
                              {copy.de ? cap.desc_de : cap.desc_en}
                            </p>
                          </div>
                          <Switch
                            checked={checked}
                            aria-label={copy.de ? cap.label_de : cap.label_en}
                            onCheckedChange={(val) =>
                              updatePerms({ capabilities: { ...perms.capabilities, [cap.id]: val } })
                            }
                          />
                        </div>
                      );
                    })}
                  </div>
                </CardContent>
              </Card>
            );
          })}
          <div className="flex flex-wrap justify-end gap-2">
            <button
              type="button"
              className="klar-mini-btn"
              onClick={() => updatePerms({ capabilities: allCapsRecord(catalog.capabilities, true) })}
            >
              {copy.de ? "Alle Plattform-Rechte aktivieren" : "Enable all platform capabilities"}
            </button>
            <button
              type="button"
              className="klar-mini-btn"
              onClick={() => updatePerms({ capabilities: allCapsRecord(catalog.capabilities, false) })}
            >
              {copy.de ? "Alle Plattform-Rechte deaktivieren" : "Disable all platform capabilities"}
            </button>
          </div>
        </div>
      ) : null}

      {/* Sub-Tab 2: Smart-Home Domains */}
      {subTab === "domains" ? (
        <Card className="klar-surface-card">
          <CardContent className="grid gap-3 py-4">
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-muted/30 p-3">
              <div className="min-w-0">
                <div className="text-xs font-semibold text-foreground">{copy.defaultDomainTitle}</div>
                <p className="text-[11px] text-muted-foreground m-0 mt-0.5">
                  {copy.de
                    ? "Für Allowlist-Rollen (z. B. Gast) auf „Verbieten“ stellen und gezielt einzelne Geräte-Typen erlauben."
                    : "Set to Deny for allowlist roles (e.g. Guest), then allow specific device domains below."}
                </p>
              </div>
              <PermSegmented
                value={perms.default_domain}
                onChange={(val) => val !== "inherit" && updatePerms({ default_domain: val })}
                de={copy.de}
                ariaLabel={copy.defaultDomainTitle}
              />
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="relative flex-1 min-w-[180px]">
                <SearchIcon className="size-3.5 text-muted-foreground absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                <input
                  value={domainQuery}
                  onChange={(ev) => setDomainQuery(ev.target.value)}
                  placeholder={copy.searchDomains}
                  className="input-with-icon text-xs"
                />
              </div>
              {Object.keys(perms.domains).length > 0 ? (
                <button type="button" className="klar-mini-btn" onClick={() => updatePerms({ domains: {} })}>
                  <RotateCcwIcon className="size-3" />
                  {copy.resetOverrides}
                </button>
              ) : null}
            </div>

            <div className="grid grid-cols-1 gap-2">
              {filteredDomains.map((d) => {
                const override = perms.domains[d.domain];
                return (
                  <div
                    key={d.domain}
                    className={`flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 ${
                      override ? "border-primary/40 bg-primary/5" : "border-border/60 bg-background/50"
                    }`}
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="text-xs font-medium text-foreground">{domainLabel(d.domain, locale)}</span>
                      <span className="mono text-[10px] text-muted-foreground">{d.domain}</span>
                      {d.count > 0 ? <span className="chip text-[10px] mono">{copy.devicesCount(d.count)}</span> : null}
                    </div>
                    <PermSegmented
                      value={override ?? "inherit"}
                      allowInherit
                      inheritEffect={perms.default_domain}
                      compact
                      de={copy.de}
                      ariaLabel={d.domain}
                      onChange={(val) => setDomainOverride(d.domain, val)}
                    />
                  </div>
                );
              })}
            </div>
          </CardContent>
        </Card>
      ) : null}

      {/* Sub-Tab 3: Rooms, Floors & Specific Entities */}
      {subTab === "spatial" ? (
        <div className="grid gap-3">
          <Card className="klar-surface-card">
            <CardContent className="grid gap-3 py-4">
              <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-muted/30 p-3">
                <div className="min-w-0">
                  <div className="text-xs font-semibold text-foreground">{copy.defaultAreaTitle}</div>
                  <p className="text-[11px] text-muted-foreground m-0 mt-0.5">
                    {copy.de
                      ? "Beispiel: Für Kinder auf „Verbieten“ setzen und nur das Kinderzimmer auf „Erlauben“."
                      : "Example: set to Deny for kids and explicitly Allow only their bedroom."}
                  </p>
                </div>
                <PermSegmented
                  value={perms.default_area}
                  onChange={(val) => val !== "inherit" && updatePerms({ default_area: val })}
                  de={copy.de}
                  ariaLabel={copy.defaultAreaTitle}
                />
              </div>

              {catalog.floors.length > 0 ? (
                <div className="grid gap-2">
                  <span className="klar-kicker">{copy.floorsTitle}</span>
                  {catalog.floors.map((floor) => {
                    const override = perms.floors[floor.floor_id];
                    return (
                      <div
                        key={floor.floor_id}
                        className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/60 bg-background/50 px-3 py-2"
                      >
                        <span className="text-xs font-medium">{floor.name}</span>
                        <PermSegmented
                          value={override ?? "inherit"}
                          allowInherit
                          inheritEffect={perms.default_area}
                          compact
                          de={copy.de}
                          onChange={(val) => setFloorOverride(floor.floor_id, val)}
                        />
                      </div>
                    );
                  })}
                </div>
              ) : null}

              <div className="grid gap-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="klar-kicker">{copy.areasTitle} ({catalog.areas.length})</span>
                  {Object.keys(perms.areas).length > 0 ? (
                    <button type="button" className="klar-mini-btn" onClick={() => updatePerms({ areas: {} })}>
                      <RotateCcwIcon className="size-3" />
                      {copy.resetOverrides}
                    </button>
                  ) : null}
                </div>
                <div className="grid grid-cols-1 gap-2">
                  {catalog.areas.map((area) => {
                    const override = perms.areas[area.area_id];
                    return (
                      <div
                        key={area.area_id}
                        className={`flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 ${
                          override ? "border-primary/40 bg-primary/5" : "border-border/60 bg-background/50"
                        }`}
                      >
                        <div className="flex items-center gap-2 min-w-0">
                          <span className="text-xs font-medium">{area.name}</span>
                          <span className="mono text-[10px] text-muted-foreground">{area.area_id}</span>
                        </div>
                        <PermSegmented
                          value={override ?? "inherit"}
                          allowInherit
                          inheritEffect={perms.default_area}
                          compact
                          de={copy.de}
                          onChange={(val) => setAreaOverride(area.area_id, val)}
                        />
                      </div>
                    );
                  })}
                </div>
              </div>
            </CardContent>
          </Card>

          <Card className="klar-surface-card">
            <CardContent className="grid gap-3 py-4">
              <div>
                <h3 className="text-sm font-semibold m-0">{copy.entitiesTitle}</h3>
                <p className="text-xs text-muted-foreground m-0 mt-0.5">{copy.entitiesHint}</p>
              </div>
              <SearchSelect
                id="klar-rbac-add-entity"
                value=""
                options={entityOptions}
                placeholder={copy.addEntityOverride}
                onChange={(eid) => {
                  if (eid) setEntityOverride(eid, "deny");
                }}
              />
              {Object.keys(perms.entities).length === 0 ? (
                <p className="muted text-xs m-0">{copy.noEntityOverrides}</p>
              ) : (
                <div className="grid gap-2">
                  {Object.entries(perms.entities).map(([eid, eff]) => (
                    <div
                      key={eid}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-background/60 px-3 py-2"
                    >
                      <div className="min-w-0">
                        <div className="text-xs font-medium truncate">{entityNameById.get(eid) || eid}</div>
                        <div className="mono text-[10px] text-muted-foreground truncate">{eid}</div>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <PermSegmented
                          value={eff}
                          compact
                          de={copy.de}
                          onChange={(val) => val !== "inherit" && setEntityOverride(eid, val)}
                        />
                        <button
                          type="button"
                          className="klar-pblock-btn"
                          aria-label="Remove"
                          onClick={() => setEntityOverride(eid, null)}
                        >
                          <XIcon className="size-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>
        </div>
      ) : null}

      {/* Sub-Tab 4: Intents & Time Schedule */}
      {subTab === "intents" ? (
        <div className="grid gap-3">
          <Card className="klar-surface-card">
            <CardContent className="grid gap-3 py-4">
              <div>
                <h3 className="text-sm font-semibold m-0">{copy.intentsTitle}</h3>
                <p className="text-xs text-muted-foreground m-0 mt-0.5">{copy.intentsHint}</p>
              </div>
              <SearchSelect
                id="klar-rbac-add-intent"
                value=""
                options={intentOptions}
                placeholder={copy.addIntentOverride}
                onChange={(name) => {
                  if (name) setIntentOverride(name, "confirm");
                }}
              />
              {Object.keys(perms.intents).length === 0 ? (
                <p className="muted text-xs m-0">{copy.noIntentOverrides}</p>
              ) : (
                <div className="grid gap-2">
                  {Object.entries(perms.intents).map(([name, eff]) => (
                    <div
                      key={name}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-background/60 px-3 py-2"
                    >
                      <span className="mono text-xs font-medium">{name}</span>
                      <div className="flex items-center gap-1.5">
                        <PermSegmented
                          value={eff}
                          compact
                          de={copy.de}
                          onChange={(val) => val !== "inherit" && setIntentOverride(name, val)}
                        />
                        <button
                          type="button"
                          className="klar-pblock-btn"
                          aria-label="Remove"
                          onClick={() => setIntentOverride(name, null)}
                        >
                          <XIcon className="size-3.5" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>

          <Card
            data-checked={schedule.enabled ? "true" : "false"}
            className="klar-surface-card klar-toggle-card"
          >
            <CardContent className="grid gap-3 py-4">
              <div className="flex items-start justify-between gap-3">
                <div>
                  <h3 className="text-sm font-semibold m-0 flex items-center gap-1.5">
                    <ClockIcon className="size-4 text-primary" aria-hidden="true" />
                    {copy.scheduleTitle}
                  </h3>
                  <p className="text-xs text-muted-foreground m-0 mt-0.5">{copy.scheduleHint}</p>
                </div>
                <Switch
                  checked={schedule.enabled}
                  aria-label={copy.scheduleTitle}
                  onCheckedChange={(val) => updateSchedule({ enabled: val })}
                />
              </div>
              {schedule.enabled ? (
                <div className="grid gap-3 pt-2 border-t border-border/60">
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                    <div>
                      <label htmlFor="klar-rbac-sched-from" className="text-xs text-muted-foreground block mb-1">
                        {copy.scheduleFrom}
                      </label>
                      <input
                        id="klar-rbac-sched-from"
                        type="time"
                        value={schedule.from}
                        onChange={(ev) => updateSchedule({ from: ev.target.value || "07:00" })}
                      />
                    </div>
                    <div>
                      <label htmlFor="klar-rbac-sched-until" className="text-xs text-muted-foreground block mb-1">
                        {copy.scheduleUntil}
                      </label>
                      <input
                        id="klar-rbac-sched-until"
                        type="time"
                        value={schedule.until}
                        onChange={(ev) => updateSchedule({ until: ev.target.value || "22:00" })}
                      />
                    </div>
                  </div>
                  <div>
                    <span className="text-xs text-muted-foreground block mb-1.5">{copy.scheduleDays}</span>
                    <div className="flex flex-wrap gap-1.5">
                      {WEEKDAYS.map((day) => {
                        const on = schedule.days.includes(day.id);
                        return (
                          <button
                            key={day.id}
                            type="button"
                            onClick={() => toggleDay(day.id)}
                            className={`chip cursor-pointer${on ? " on" : ""}`}
                          >
                            {copy.de ? day.de : day.en}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                </div>
              ) : null}
            </CardContent>
          </Card>
        </div>
      ) : null}

      <AlertDialog open={confirmDelete} onOpenChange={setConfirmDelete}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{copy.confirmDeleteRole}</AlertDialogTitle>
            <AlertDialogDescription>{copy.confirmDeleteRoleDesc}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{copy.de ? "Abbrechen" : "Cancel"}</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                setConfirmDelete(false);
                onDelete();
              }}
            >
              {copy.deleteRole}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
