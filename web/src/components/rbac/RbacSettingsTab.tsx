import {
  FlaskConicalIcon,
  KeyRoundIcon,
  PlusIcon,
  SaveIcon,
  SearchIcon,
  ShieldCheckIcon,
  SparklesIcon,
  UserIcon,
  UsersIcon,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Switch } from "@/components/ui/switch";
import { api } from "../../api";
import type { Messages } from "../../i18n";
import { toastSaved, toastSaveFailed } from "../../saveToast";
import { PeopleAccessPanel, GroupsAccessPanel } from "./PeopleAndGroupsPanels";
import { PermissionSimulatorPanel } from "./PermissionSimulatorPanel";
import {
  buildAllowAllPermissions,
  RBAC_PALETTE,
  rbacCopy,
  ROLE_TEMPLATES,
  roleIconComponent,
  slugifyId,
} from "./rbacCopy";
import type { RbacBundleOut, RbacConfig, RbacRole } from "./rbacTypes";
import { RoleEditorPanel } from "./RoleEditorPanel";

type RbacTab = "roles" | "people" | "groups" | "simulator";

function countRoleMembers(config: RbacConfig, peopleIds: string[], roleId: string): number {
  let count = 0;
  for (const uid of peopleIds) {
    const direct = config.user_bindings.find((b) => b.user_id === uid)?.role_ids ?? [];
    const viaGroups = config.groups.filter((g) => g.member_ids.includes(uid)).flatMap((g) => g.role_ids);
    const effective = direct.length > 0 || viaGroups.length > 0 ? new Set([...direct, ...viaGroups]) : new Set([config.default_role_id]);
    if (effective.has(roleId)) count += 1;
  }
  return count;
}

export function RbacSettingsTab({
  t,
  locale,
}: {
  t: Messages;
  locale: string;
}) {
  const copy = rbacCopy(locale);
  const [bundle, setBundle] = useState<RbacBundleOut | null>(null);
  const [draft, setDraft] = useState<RbacConfig | null>(null);
  const [baseline, setBaseline] = useState("");
  const [tab, setTab] = useState<RbacTab>("roles");
  const [selectedRoleId, setSelectedRoleId] = useState<string>("user");
  const [roleSearch, setRoleSearch] = useState("");
  const [saving, setSaving] = useState(false);
  const [loadError, setLoadError] = useState("");

  const load = useCallback((keepDraft = false) => {
    void api
      .rbac()
      .then((data) => {
        setLoadError("");
        setBundle(data);
        const snap = JSON.stringify(data.config);
        setBaseline(snap);
        if (!keepDraft) {
          setDraft(data.config);
        }
      })
      .catch((err) => {
        setLoadError(String(err));
      });
  }, []);

  useEffect(() => {
    load(false);
  }, [load]);

  const isDirty = Boolean(draft && baseline && JSON.stringify(draft) !== baseline);

  const save = async () => {
    if (!draft || saving) return;
    setSaving(true);
    try {
      const saved = await api.saveRbac(draft);
      setBundle(saved);
      setDraft(saved.config);
      setBaseline(JSON.stringify(saved.config));
      toastSaved(t, copy.savedToast);
    } catch (err) {
      toastSaveFailed(t, err);
    } finally {
      setSaving(false);
    }
  };

  const discard = () => {
    if (!baseline) return;
    try {
      setDraft(JSON.parse(baseline) as RbacConfig);
    } catch {
      /* ignore */
    }
  };

  const peopleIds = useMemo(() => (bundle?.people ?? []).map((p) => p.id), [bundle?.people]);

  const filteredRoles = useMemo(() => {
    if (!draft) return [];
    const q = roleSearch.trim().toLowerCase();
    if (!q) return draft.roles;
    return draft.roles.filter(
      (r) =>
        r.name.toLowerCase().includes(q) ||
        r.id.toLowerCase().includes(q) ||
        r.description.toLowerCase().includes(q),
    );
  }, [draft, roleSearch]);

  if (loadError && !draft) {
    return (
      <Card className="klar-surface-card">
        <CardContent className="py-6 text-sm text-destructive">{loadError}</CardContent>
      </Card>
    );
  }

  if (!bundle || !draft) {
    return (
      <Card className="klar-surface-card">
        <CardContent className="py-6 text-sm text-muted-foreground">{t.loading}</CardContent>
      </Card>
    );
  }

  const activeRole = draft.roles.find((r) => r.id === selectedRoleId) ?? draft.roles[0] ?? null;

  const updateRole = (next: RbacRole) => {
    setDraft({
      ...draft,
      roles: draft.roles.map((r) => (r.id === next.id ? next : r)),
    });
  };

  const createCustomRole = (presetId?: string) => {
    const existingIds = new Set(draft.roles.map((r) => r.id));
    let nextRole: RbacRole;
    if (presetId) {
      const preset = ROLE_TEMPLATES.find((item) => item.id === presetId);
      if (preset) {
        const built = preset.build(bundle.catalog.capabilities, copy.de);
        nextRole = {
          id: slugifyId(built.name, "role", existingIds),
          ...built,
        };
      } else {
        return;
      }
    } else {
      const name = copy.de ? `Rolle ${draft.roles.length + 1}` : `Role ${draft.roles.length + 1}`;
      nextRole = {
        id: slugifyId(name, "role", existingIds),
        name,
        description: "",
        color: RBAC_PALETTE[draft.roles.length % RBAC_PALETTE.length]!,
        icon: "shield",
        builtin: false,
        permissions: buildAllowAllPermissions(bundle.catalog.capabilities),
      };
    }
    setDraft({ ...draft, roles: [...draft.roles, nextRole] });
    setSelectedRoleId(nextRole.id);
    setTab("roles");
  };

  const duplicateRole = (source: RbacRole) => {
    const existingIds = new Set(draft.roles.map((r) => r.id));
    const name = `${source.name} (${copy.de ? "Kopie" : "Copy"})`.slice(0, 64);
    const cloned: RbacRole = {
      ...structuredClone(source),
      id: slugifyId(name, "role", existingIds),
      name,
      builtin: false,
    };
    setDraft({ ...draft, roles: [...draft.roles, cloned] });
    setSelectedRoleId(cloned.id);
  };

  const deleteRole = (roleId: string) => {
    if (roleId === "user") return;
    const nextRoles = draft.roles.filter((r) => r.id !== roleId);
    const nextGroups = draft.groups.map((g) => ({
      ...g,
      role_ids: g.role_ids.filter((id) => id !== roleId),
    }));
    const nextBindings = draft.user_bindings
      .map((b) => ({ ...b, role_ids: b.role_ids.filter((id) => id !== roleId) }))
      .filter((b) => b.role_ids.length > 0);
    setDraft({
      ...draft,
      default_role_id: draft.default_role_id === roleId ? "user" : draft.default_role_id,
      unknown_speaker_role_id: draft.unknown_speaker_role_id === roleId ? "user" : draft.unknown_speaker_role_id,
      roles: nextRoles,
      groups: nextGroups,
      user_bindings: nextBindings,
    });
    setSelectedRoleId("user");
  };

  const tabs: { key: RbacTab; label: string; Icon: typeof ShieldCheckIcon; count?: number }[] = [
    { key: "roles", label: copy.tabRoles, Icon: KeyRoundIcon, count: draft.roles.length },
    { key: "people", label: copy.tabPeople, Icon: UserIcon, count: bundle.people.length },
    { key: "groups", label: copy.tabGroups, Icon: UsersIcon, count: draft.groups.length },
    { key: "simulator", label: copy.tabSimulator, Icon: FlaskConicalIcon },
  ];

  return (
    <div className="flex flex-col gap-4 min-w-0">
      {/* Sticky dirty bar when unsaved changes exist */}
      {isDirty ? (
        <div className="klar-dirty-bar" role="status">
          <div className="min-w-0">
            <strong className="text-xs block">{t.unsavedChanges}</strong>
            <span className="muted text-xs">
              {copy.de
                ? "Änderungen gelten für die Sprachsteuerung erst nach dem Speichern (im Simulator schon jetzt testbar)."
                : "Changes take effect for voice control after saving (already testable in Simulator)."}
            </span>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <Button variant="ghost" size="sm" type="button" disabled={saving} onClick={discard}>
              {t.discardChanges}
            </Button>
            <Button variant="default" size="sm" type="button" disabled={saving} onClick={() => void save()}>
              <SaveIcon className="size-3.5" />
              {copy.saveRbac}
            </Button>
          </div>
        </div>
      ) : null}

      {/* Top Policy Control Bar */}
      <Card
        data-checked={draft.enabled ? "true" : "false"}
        className="klar-surface-card klar-toggle-card"
      >
        <CardContent className="flex flex-wrap items-center justify-between gap-4 py-3.5">
          <div className="flex flex-wrap items-center gap-3 min-w-0">
            <div className="flex items-center gap-2.5">
              <Switch
                checked={draft.enabled}
                aria-label={copy.rbacActive}
                onCheckedChange={(val) => setDraft({ ...draft, enabled: val })}
              />
              <div>
                <div className="text-xs font-semibold text-foreground">
                  {draft.enabled ? copy.rbacActive : copy.rbacInactive}
                </div>
                <div className="flex flex-wrap items-center gap-1.5 mt-0.5 text-[11px] text-muted-foreground mono">
                  <span>{draft.roles.length} {copy.tabRoles}</span>
                  <span>·</span>
                  <span>{draft.groups.length} {copy.tabGroups}</span>
                  <span>·</span>
                  <span>{bundle.people.length} {copy.tabPeople}</span>
                </div>
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <div className="flex items-center gap-1.5 text-xs">
              <label htmlFor="klar-rbac-default-role" className="m-0 text-muted-foreground whitespace-nowrap">
                {copy.defaultRole}:
              </label>
              <select
                id="klar-rbac-default-role"
                value={draft.default_role_id}
                onChange={(ev) => setDraft({ ...draft, default_role_id: ev.target.value })}
                className="w-auto text-xs py-1 px-2"
              >
                {draft.roles.map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name}
                  </option>
                ))}
              </select>
            </div>
            <Button
              variant={isDirty ? "default" : "outline"}
              size="sm"
              type="button"
              disabled={saving || !isDirty}
              onClick={() => void save()}
            >
              <SaveIcon className="size-3.5" />
              {copy.saveRbac}
            </Button>
          </div>
        </CardContent>
      </Card>

      {/* 4-Tab Workspace Navigation */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="klar-segmented" role="tablist" aria-label={copy.navLabel}>
          {tabs.map(({ key, label, Icon, count }) => (
            <button
              key={key}
              type="button"
              role="tab"
              aria-selected={tab === key}
              onClick={() => setTab(key)}
              className={tab === key ? "is-active" : ""}
            >
              <Icon className="size-3.5" aria-hidden="true" />
              <span>{label}</span>
              {typeof count === "number" ? <span className="voice-tab-count">{count}</span> : null}
            </button>
          ))}
        </div>
        {tab === "roles" ? (
          <Button variant="default" size="sm" type="button" onClick={() => createCustomRole()}>
            <PlusIcon className="size-3.5" />
            {copy.newRole}
          </Button>
        ) : null}
      </div>

      {/* Tab 1: Roles Master-Detail Studio */}
      {tab === "roles" ? (
        <div className="grid grid-cols-1 lg:grid-cols-[290px_minmax(0,1fr)] gap-4 items-start min-w-0">
          {/* Left Rail: Role Directory + Quick Starter Templates */}
          <div className="flex flex-col gap-3 min-w-0">
            <Card className="klar-surface-card">
              <CardContent className="grid gap-2.5 py-3.5">
                <div className="relative">
                  <SearchIcon className="size-3.5 text-muted-foreground absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    value={roleSearch}
                    onChange={(ev) => setRoleSearch(ev.target.value)}
                    placeholder={copy.searchRoles}
                    className="input-with-icon text-xs"
                  />
                </div>
                <div className="grid gap-1.5">
                  {filteredRoles.map((role) => {
                    const Ic = roleIconComponent(role.icon);
                    const selected = role.id === activeRole.id;
                    const count = countRoleMembers(draft, peopleIds, role.id);
                    const deniedCount = Object.values(role.permissions.domains).filter((v) => v === "deny").length;
                    return (
                      <button
                        key={role.id}
                        type="button"
                        onClick={() => setSelectedRoleId(role.id)}
                        className={`w-full text-left rounded-lg border p-2.5 flex items-center gap-2.5 transition cursor-pointer ${
                          selected
                            ? "border-primary bg-primary/10"
                            : "border-border/60 bg-background/40 hover:bg-muted/50"
                        }`}
                      >
                        <span
                          className="size-8 rounded-lg flex items-center justify-center shrink-0"
                          style={{
                            background: `color-mix(in srgb, ${role.color} 18%, transparent)`,
                            color: role.color,
                          }}
                        >
                          <Ic className="size-4" aria-hidden="true" />
                        </span>
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-1.5">
                            <span className="text-xs font-semibold truncate">{role.name}</span>
                            {role.builtin ? (
                              <Badge variant="secondary" className="text-[9px] px-1.5 py-0">
                                {copy.builtinBadge}
                              </Badge>
                            ) : null}
                          </div>
                          <div className="text-[10px] text-muted-foreground mono flex items-center gap-1.5 mt-0.5">
                            <span>{copy.membersCount(count)}</span>
                            {role.permissions.default_domain === "deny" ? (
                              <span>· Allowlist</span>
                            ) : deniedCount > 0 ? (
                              <span>· {deniedCount} {copy.de ? "gesperrt" : "denied"}</span>
                            ) : (
                              <span>· {copy.de ? "Vollzugriff" : "Full"}</span>
                            )}
                          </div>
                        </div>
                      </button>
                    );
                  })}
                </div>
              </CardContent>
            </Card>

            {/* 1-Click Starter Templates */}
            <Card className="klar-surface-card">
              <CardContent className="grid gap-2 py-3.5">
                <span className="klar-kicker flex items-center gap-1.5">
                  <SparklesIcon className="size-3 text-primary" aria-hidden="true" />
                  {copy.templatesTitle}
                </span>
                <div className="grid gap-1.5">
                  {ROLE_TEMPLATES.map((tpl) => {
                    const Ic = roleIconComponent(tpl.icon);
                    return (
                      <button
                        key={tpl.id}
                        type="button"
                        onClick={() => createCustomRole(tpl.id)}
                        className="w-full text-left rounded-lg border border-border/60 bg-background/40 hover:bg-muted/60 hover:border-primary/40 p-2 transition cursor-pointer flex items-start gap-2"
                      >
                        <span
                          className="size-6 rounded-md flex items-center justify-center shrink-0 mt-0.5"
                          style={{ background: `color-mix(in srgb, ${tpl.color} 18%, transparent)`, color: tpl.color }}
                        >
                          <Ic className="size-3.5" />
                        </span>
                        <div className="min-w-0">
                          <div className="text-xs font-medium">+ {copy.de ? tpl.labelDe : tpl.labelEn}</div>
                          <p className="text-[10px] text-muted-foreground m-0 leading-snug">
                            {copy.de ? tpl.descDe : tpl.descEn}
                          </p>
                        </div>
                      </button>
                    );
                  })}
                </div>
              </CardContent>
            </Card>
          </div>

          {/* Right Detail Canvas */}
          {activeRole ? (
            <RoleEditorPanel
              role={activeRole}
              catalog={bundle.catalog}
              locale={locale}
              memberCount={countRoleMembers(draft, peopleIds, activeRole.id)}
              onChange={updateRole}
              onDuplicate={() => duplicateRole(activeRole)}
              onDelete={() => deleteRole(activeRole.id)}
            />
          ) : null}
        </div>
      ) : null}

      {/* Tab 2: People & Direct/Inherited Roles */}
      {tab === "people" ? (
        <PeopleAccessPanel
          config={draft}
          people={bundle.people}
          locale={locale}
          onChangeConfig={setDraft}
          onPersonCreated={() => void load(true)}
        />
      ) : null}

      {/* Tab 3: Groups Studio */}
      {tab === "groups" ? (
        <GroupsAccessPanel
          config={draft}
          people={bundle.people}
          locale={locale}
          onChangeConfig={setDraft}
        />
      ) : null}

      {/* Tab 4: Live Permission Simulator + Matrix */}
      {tab === "simulator" ? (
        <PermissionSimulatorPanel
          config={draft}
          people={bundle.people}
          catalog={bundle.catalog}
          locale={locale}
        />
      ) : null}
    </div>
  );
}
