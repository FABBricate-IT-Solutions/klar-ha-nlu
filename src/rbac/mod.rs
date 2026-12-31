//! Role-Based Access Control (RBAC) policy engine for Klar.
//! Every person starts with full permissions via the built-in `user` role,
//! while operators can define custom roles & groups with granular permissions across
//! capabilities, smart-home domains, areas, floors, entities, intents, and time windows.

mod eval;
mod store;
mod types;

pub use eval::{
    capability_for_intent, evaluate_intent_at, evaluate_plan, evaluate_plan_at, evaluate_target, evaluate_target_at, resolve_user_roles,
    speak_rbac_denied, EffectiveRoleRef, EvalQuery, RbacDecision,
};
pub use store::{load_rbac, save_rbac, RBAC_FILE};
pub use types::{
    sanitize_rbac_config, CapabilitySpec, PermEffect, RbacConfig, RbacGroup, RbacRole, RolePermissions, TimeSchedule, UserRoleBinding,
    BUILTIN_USER_ROLE_ID, CAPABILITY_CATALOG, MAX_RBAC_GROUPS, MAX_RBAC_ROLES, RBAC_SCHEMA_VERSION, STANDARD_DOMAINS, UNKNOWN_SPEAKER_ID,
};
