import type { Area, Entity, Floor } from "../../types";

export type PermEffect = "allow" | "confirm" | "deny";

export type TimeSchedule = {
  enabled: boolean;
  from: string;
  until: string;
  days: string[];
};

export type RolePermissions = {
  capabilities: Record<string, boolean>;
  default_domain: PermEffect;
  domains: Record<string, PermEffect>;
  default_area: PermEffect;
  areas: Record<string, PermEffect>;
  floors: Record<string, PermEffect>;
  intents: Record<string, PermEffect>;
  entities: Record<string, PermEffect>;
  schedule?: TimeSchedule | null;
};

export type RbacRole = {
  id: string;
  name: string;
  description: string;
  color: string;
  icon: string;
  builtin: boolean;
  permissions: RolePermissions;
};

export type RbacGroup = {
  id: string;
  name: string;
  description: string;
  color: string;
  member_ids: string[];
  role_ids: string[];
};

export type UserRoleBinding = {
  user_id: string;
  role_ids: string[];
};

export type RbacConfig = {
  schema_version: number;
  enabled: boolean;
  default_role_id: string;
  unknown_speaker_role_id: string;
  roles: RbacRole[];
  groups: RbacGroup[];
  user_bindings: UserRoleBinding[];
};

export type EffectiveRoleRef = {
  id: string;
  name: string;
  color: string;
  via: string;
};

export type RbacDecision = {
  effect: PermEffect;
  allowed: boolean;
  effective_roles: EffectiveRoleRef[];
  matched_role_id?: string | null;
  matched_role_name?: string | null;
  source: string;
  detail: string;
};

export type RbacPersonView = {
  id: string;
  name: string;
  color: string;
  has_voice: boolean;
  person_entity?: string | null;
  direct_role_ids: string[];
  group_ids: string[];
  effective_roles: EffectiveRoleRef[];
};

export type CapabilitySpec = {
  id: string;
  group: "voice" | "ai" | "admin" | string;
  label_de: string;
  label_en: string;
  desc_de: string;
  desc_en: string;
};

export type RbacDomainInfo = {
  domain: string;
  count: number;
};

export type RbacCatalog = {
  capabilities: CapabilitySpec[];
  domains: RbacDomainInfo[];
  areas: Area[];
  floors: Floor[];
  entities: Entity[];
  intents: string[];
};

export type RbacBundleOut = {
  config: RbacConfig;
  people: RbacPersonView[];
  unknown_speaker_roles: EffectiveRoleRef[];
  catalog: RbacCatalog;
};

export type RbacEvaluateIn = {
  user_id?: string;
  group_id?: string;
  utterance?: string;
  language?: string;
  intent?: string;
  domain?: string;
  area?: string;
  floor?: string;
  entity_id?: string;
  capability?: string;
  area_wide?: boolean;
  config?: RbacConfig;
};

export type RbacEvaluateOut = {
  decision: RbacDecision;
  parsed_intent?: string | null;
  parsed_domain?: string | null;
  parsed_area?: string | null;
  parsed_entity_id?: string | null;
  parse_decision?: string | null;
};
