import { CheckIcon, MicIcon, PlusIcon, Trash2Icon, UserPlusIcon, UsersIcon } from "lucide-react";
import { useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { voiceApi } from "../voice/voiceApi";
import { toastActionFailed } from "../../saveToast";
import { RBAC_PALETTE, rbacCopy, roleIconComponent, slugifyId } from "./rbacCopy";
import type { RbacConfig, RbacGroup, RbacPersonView } from "./rbacTypes";

function resolveLocalEffectiveRoles(config: RbacConfig, userId: string) {
  const byId = new Map(config.roles.map((r) => [r.id, r]));
  const seen = new Set<string>();
  const out: { id: string; name: string; color: string; via: string }[] = [];

  const binding = config.user_bindings.find((b) => b.user_id === userId);
  for (const rid of binding?.role_ids ?? []) {
    const role = byId.get(rid);
    if (role && !seen.has(role.id)) {
      seen.add(role.id);
      out.push({ id: role.id, name: role.name, color: role.color, via: "direct" });
    }
  }
  for (const group of config.groups) {
    if (!group.member_ids.includes(userId)) continue;
    for (const rid of group.role_ids) {
      const role = byId.get(rid);
      if (role && !seen.has(role.id)) {
        seen.add(role.id);
        out.push({ id: role.id, name: role.name, color: role.color, via: `group:${group.name}` });
      }
    }
  }
  if (out.length === 0) {
    const def = byId.get(config.default_role_id) ?? byId.get("user") ?? config.roles[0];
    if (def) {
      out.push({ id: def.id, name: def.name, color: def.color, via: "default" });
    }
  }
  return out;
}

export function PeopleAccessPanel({
  config,
  people,
  locale,
  onChangeConfig,
  onPersonCreated,
}: {
  config: RbacConfig;
  people: RbacPersonView[];
  locale: string;
  onChangeConfig: (next: RbacConfig) => void;
  onPersonCreated: () => void;
}) {
  const copy = rbacCopy(locale);
  const [newPersonName, setNewPersonName] = useState("");
  const [creating, setCreating] = useState(false);

  const createPerson = async () => {
    const name = newPersonName.trim();
    if (!name || creating) return;
    setCreating(true);
    try {
      await voiceApi.addPerson(name);
      setNewPersonName("");
      onPersonCreated();
    } catch (err) {
      toastActionFailed(err, copy.de ? "Person konnte nicht angelegt werden" : "Could not create person");
    } finally {
      setCreating(false);
    }
  };

  const toggleDirectRole = (userId: string, roleId: string) => {
    const existing = config.user_bindings.find((b) => b.user_id === userId);
    const currentRoles = existing?.role_ids ?? [];
    const nextRoles = currentRoles.includes(roleId)
      ? currentRoles.filter((id) => id !== roleId)
      : [...currentRoles, roleId];
    const rest = config.user_bindings.filter((b) => b.user_id !== userId);
    const nextBindings = nextRoles.length > 0 ? [...rest, { user_id: userId, role_ids: nextRoles }] : rest;
    onChangeConfig({ ...config, user_bindings: nextBindings });
  };

  const toggleGroupMember = (userId: string, groupId: string) => {
    const nextGroups = config.groups.map((g) => {
      if (g.id !== groupId) return g;
      const isMember = g.member_ids.includes(userId);
      return {
        ...g,
        member_ids: isMember ? g.member_ids.filter((id) => id !== userId) : [...g.member_ids, userId],
      };
    });
    onChangeConfig({ ...config, groups: nextGroups });
  };

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="muted text-xs m-0 max-w-2xl">{copy.peopleIntro}</p>
        <div className="flex items-center gap-2 min-w-0">
          <input
            value={newPersonName}
            onChange={(ev) => setNewPersonName(ev.target.value)}
            onKeyDown={(ev) => {
              if (ev.key === "Enter") {
                ev.preventDefault();
                void createPerson();
              }
            }}
            placeholder={copy.addPersonPlaceholder}
            className="text-xs min-w-[200px]"
          />
          <Button variant="outline" size="sm" type="button" disabled={creating || !newPersonName.trim()} onClick={() => void createPerson()}>
            <UserPlusIcon className="size-3.5" />
            {copy.addPersonBtn}
          </Button>
        </div>
      </div>

      {/* Virtual Unknown Speaker Policy Card */}
      <Card className="klar-surface-card border-dashed">
        <CardContent className="flex flex-wrap items-center justify-between gap-3 py-3.5">
          <div className="flex items-center gap-3 min-w-0">
            <span className="size-9 rounded-full bg-muted flex items-center justify-center text-muted-foreground font-semibold text-xs shrink-0">
              ?
            </span>
            <div className="min-w-0">
              <div className="text-sm font-medium">{copy.unknownSpeaker}</div>
              <p className="text-xs text-muted-foreground m-0">{copy.unknownSpeakerDesc}</p>
            </div>
          </div>
          <select
            aria-label={copy.unknownSpeaker}
            value={config.unknown_speaker_role_id}
            onChange={(ev) => onChangeConfig({ ...config, unknown_speaker_role_id: ev.target.value })}
            className="w-full sm:w-52"
          >
            {config.roles.map((r) => (
              <option key={r.id} value={r.id}>
                {r.name}
              </option>
            ))}
          </select>
        </CardContent>
      </Card>

      {people.length === 0 ? (
        <Card className="klar-surface-card">
          <CardContent className="py-6 text-center text-xs text-muted-foreground">
            {copy.de
              ? "Noch keine Personen in Klar Voice angelegt. Lege oben eine Person an oder synchronisiere Personen aus Home Assistant unter Stimme → Personen."
              : "No people created in Klar Voice yet. Add a person above or sync from Home Assistant under Voice → People."}
          </CardContent>
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-3">
          {people.map((person) => {
            const directIds = config.user_bindings.find((b) => b.user_id === person.id)?.role_ids ?? [];
            const effective = resolveLocalEffectiveRoles(config, person.id);
            return (
              <Card key={person.id} className="klar-surface-card">
                <CardContent className="grid gap-3 py-4">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-2.5 min-w-0">
                      <span
                        className="size-9 rounded-full flex items-center justify-center text-white text-xs font-semibold shrink-0"
                        style={{ background: person.color }}
                      >
                        {person.name.slice(0, 2).toUpperCase()}
                      </span>
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <strong className="text-sm">{person.name}</strong>
                          <Badge variant={person.has_voice ? "secondary" : "outline"} className="text-[10px] inline-flex items-center gap-1">
                            <MicIcon className="size-2.5" />
                            {person.has_voice ? copy.voiceActive : copy.noVoiceYet}
                          </Badge>
                          {person.person_entity ? (
                            <span className="mono text-[10px] text-muted-foreground">{person.person_entity}</span>
                          ) : null}
                        </div>
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-[10px] uppercase tracking-wider text-muted-foreground">{copy.effectiveRoles}:</span>
                      {effective.map((ref) => (
                        <span
                          key={`${ref.id}-${ref.via}`}
                          className="chip inline-flex items-center gap-1.5 text-[11px]"
                          style={{ borderColor: `color-mix(in srgb, ${ref.color} 45%, transparent)` }}
                        >
                          <span className="size-2 rounded-full" style={{ background: ref.color }} />
                          <span>{ref.name}</span>
                          <span className="text-[10px] opacity-65">
                            ({ref.via === "default" ? copy.builtinBadge : ref.via === "direct" ? (copy.de ? "direkt" : "direct") : ref.via.replace("group:", "")})
                          </span>
                        </span>
                      ))}
                    </div>
                  </div>

                  {/* Direct roles toggle chips */}
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-2 border-t border-border/60">
                    <div className="grid gap-1.5">
                      <span className="klar-kicker">{copy.directRoles}</span>
                      <div className="flex flex-wrap gap-1.5">
                        {config.roles.map((role) => {
                          const assigned = directIds.includes(role.id);
                          const Ic = roleIconComponent(role.icon);
                          return (
                            <button
                              key={role.id}
                              type="button"
                              onClick={() => toggleDirectRole(person.id, role.id)}
                              className={`chip inline-flex items-center gap-1.5 cursor-pointer transition${assigned ? " on" : ""}`}
                              style={assigned ? { borderColor: role.color } : undefined}
                            >
                              {assigned ? <CheckIcon className="size-3" /> : <Ic className="size-3 opacity-70" />}
                              <span>{role.name}</span>
                            </button>
                          );
                        })}
                      </div>
                    </div>

                    <div className="grid gap-1.5">
                      <span className="klar-kicker">{copy.groupMemberships}</span>
                      {config.groups.length === 0 ? (
                        <span className="text-xs text-muted-foreground">
                          {copy.de ? "Keine Gruppen vorhanden" : "No groups created"}
                        </span>
                      ) : (
                        <div className="flex flex-wrap gap-1.5">
                          {config.groups.map((group) => {
                            const member = group.member_ids.includes(person.id);
                            return (
                              <button
                                key={group.id}
                                type="button"
                                onClick={() => toggleGroupMember(person.id, group.id)}
                                className={`chip inline-flex items-center gap-1.5 cursor-pointer transition${member ? " on" : ""}`}
                                style={member ? { borderColor: group.color } : undefined}
                              >
                                <span className="size-2 rounded-full" style={{ background: group.color }} />
                                <span>{group.name}</span>
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </div>
                  </div>
                </CardContent>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}

const GROUP_STARTERS = [
  { nameDe: "Erwachsene", nameEn: "Adults", color: "#4F8A6E", descDe: "Haushalts-Erwachsene", descEn: "Household adults" },
  { nameDe: "Kinder", nameEn: "Kids", color: "#D98A2B", descDe: "Kinder im Haushalt", descEn: "Children in the home" },
  { nameDe: "Gäste", nameEn: "Guests", color: "#3B82F6", descDe: "Besucher & Freunde", descEn: "Visitors and friends" },
] as const;

export function GroupsAccessPanel({
  config,
  people,
  locale,
  onChangeConfig,
}: {
  config: RbacConfig;
  people: RbacPersonView[];
  locale: string;
  onChangeConfig: (next: RbacConfig) => void;
}) {
  const copy = rbacCopy(locale);

  const addGroup = (name?: string, color?: string, description?: string) => {
    const existingIds = new Set(config.groups.map((g) => g.id));
    const title = name || (copy.de ? "Neue Gruppe" : "New group");
    const group: RbacGroup = {
      id: slugifyId(title, "group", existingIds),
      name: title,
      description: description || "",
      color: color || RBAC_PALETTE[config.groups.length % RBAC_PALETTE.length]!,
      member_ids: [],
      role_ids: [],
    };
    onChangeConfig({ ...config, groups: [...config.groups, group] });
  };

  const updateGroup = (groupId: string, patch: Partial<RbacGroup>) => {
    onChangeConfig({
      ...config,
      groups: config.groups.map((g) => (g.id === groupId ? { ...g, ...patch } : g)),
    });
  };

  const removeGroup = (groupId: string) => {
    onChangeConfig({ ...config, groups: config.groups.filter((g) => g.id !== groupId) });
  };

  const toggleGroupRole = (group: RbacGroup, roleId: string) => {
    const has = group.role_ids.includes(roleId);
    updateGroup(group.id, {
      role_ids: has ? group.role_ids.filter((r) => r !== roleId) : [...group.role_ids, roleId],
    });
  };

  const toggleGroupMember = (group: RbacGroup, personId: string) => {
    const has = group.member_ids.includes(personId);
    updateGroup(group.id, {
      member_ids: has ? group.member_ids.filter((m) => m !== personId) : [...group.member_ids, personId],
    });
  };

  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="muted text-xs m-0 max-w-2xl">{copy.groupsIntro}</p>
        <div className="flex flex-wrap items-center gap-1.5">
          {GROUP_STARTERS.map((preset) => (
            <button
              key={preset.nameEn}
              type="button"
              className="klar-sample-pill"
              onClick={() =>
                addGroup(
                  copy.de ? preset.nameDe : preset.nameEn,
                  preset.color,
                  copy.de ? preset.descDe : preset.descEn,
                )
              }
            >
              + {copy.de ? preset.nameDe : preset.nameEn}
            </button>
          ))}
          <Button variant="default" size="sm" type="button" onClick={() => addGroup()}>
            <PlusIcon className="size-3.5" />
            {copy.newGroup}
          </Button>
        </div>
      </div>

      {config.groups.length === 0 ? (
        <Card className="klar-surface-card">
          <CardContent className="py-8 flex flex-col items-center gap-2 text-center">
            <UsersIcon className="size-7 text-muted-foreground opacity-70" aria-hidden="true" />
            <p className="muted text-xs m-0 max-w-md">{copy.noGroupsYet}</p>
          </CardContent>
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-3">
          {config.groups.map((group) => (
            <Card key={group.id} className="klar-surface-card">
              <CardContent className="grid gap-3 py-4">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="flex items-start gap-3 flex-1 min-w-0">
                    <span
                      className="size-9 rounded-lg flex items-center justify-center shrink-0 border"
                      style={{
                        background: `color-mix(in srgb, ${group.color} 16%, transparent)`,
                        borderColor: `color-mix(in srgb, ${group.color} 40%, transparent)`,
                        color: group.color,
                      }}
                    >
                      <UsersIcon className="size-4" aria-hidden="true" />
                    </span>
                    <div className="grid gap-1.5 flex-1 min-w-0">
                      <div className="flex flex-wrap items-center gap-2">
                        <input
                          aria-label={copy.groupName}
                          value={group.name}
                          maxLength={64}
                          onChange={(ev) => updateGroup(group.id, { name: ev.target.value })}
                          className="font-semibold text-sm min-w-[160px] max-w-xs"
                        />
                        <div className="flex items-center gap-1">
                          {RBAC_PALETTE.slice(0, 6).map((hex) => (
                            <button
                              key={hex}
                              type="button"
                              aria-label={hex}
                              onClick={() => updateGroup(group.id, { color: hex })}
                              className="size-4 rounded-full cursor-pointer"
                              style={{
                                background: hex,
                                outline: group.color.toLowerCase() === hex.toLowerCase() ? "2px solid var(--foreground)" : "none",
                                outlineOffset: "1px",
                              }}
                            />
                          ))}
                        </div>
                      </div>
                      <input
                        aria-label={copy.groupDesc}
                        placeholder={copy.groupDesc}
                        value={group.description}
                        maxLength={240}
                        onChange={(ev) => updateGroup(group.id, { description: ev.target.value })}
                        className="text-xs text-muted-foreground w-full"
                      />
                    </div>
                  </div>
                  <Button
                    variant="ghost"
                    size="sm"
                    type="button"
                    className="text-destructive hover:text-destructive shrink-0"
                    onClick={() => removeGroup(group.id)}
                  >
                    <Trash2Icon className="size-3.5" />
                    {copy.deleteGroup}
                  </Button>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-2 border-t border-border/60">
                  <div className="grid gap-1.5">
                    <span className="klar-kicker">
                      {copy.groupRoles} ({group.role_ids.length})
                    </span>
                    <div className="flex flex-wrap gap-1.5">
                      {config.roles.map((role) => {
                        const on = group.role_ids.includes(role.id);
                        const Ic = roleIconComponent(role.icon);
                        return (
                          <button
                            key={role.id}
                            type="button"
                            onClick={() => toggleGroupRole(group, role.id)}
                            className={`chip inline-flex items-center gap-1.5 cursor-pointer transition${on ? " on" : ""}`}
                            style={on ? { borderColor: role.color } : undefined}
                          >
                            {on ? <CheckIcon className="size-3" /> : <Ic className="size-3 opacity-70" />}
                            <span>{role.name}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="grid gap-1.5">
                    <span className="klar-kicker">
                      {copy.groupMembers} ({group.member_ids.length})
                    </span>
                    {people.length === 0 ? (
                      <span className="text-xs text-muted-foreground">
                        {copy.de ? "Lege zuerst Personen im Tab „Personen“ an." : "Create people in the People tab first."}
                      </span>
                    ) : (
                      <div className="flex flex-wrap gap-1.5">
                        {people.map((person) => {
                          const on = group.member_ids.includes(person.id);
                          return (
                            <button
                              key={person.id}
                              type="button"
                              onClick={() => toggleGroupMember(group, person.id)}
                              className={`chip inline-flex items-center gap-1.5 cursor-pointer transition${on ? " on" : ""}`}
                              style={on ? { borderColor: person.color } : undefined}
                            >
                              <span className="size-2 rounded-full" style={{ background: person.color }} />
                              <span>{person.name}</span>
                            </button>
                          );
                        })}
                      </div>
                    )}
                  </div>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
