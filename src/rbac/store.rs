//! Atomic persistence of `rbac.json` in Klar's data directory.

use super::types::{sanitize_rbac_config, RbacConfig};
use crate::home::paths::{read_to_string_confined, write_atomic_confined};
use std::path::Path;

pub const RBAC_FILE: &str = "rbac.json";

pub fn load_rbac(data_dir: &Path) -> RbacConfig {
    let Ok(raw) = read_to_string_confined(data_dir, RBAC_FILE) else {
        return RbacConfig::default();
    };
    let parsed: RbacConfig = match serde_json::from_str(&raw) {
        Ok(cfg) => cfg,
        Err(err) => {
            tracing::warn!("rbac.json invalid, using default User role: {err}");
            return RbacConfig::default();
        }
    };
    sanitize_rbac_config(parsed).unwrap_or_default()
}

pub fn save_rbac(data_dir: &Path, config: &RbacConfig) -> Result<(), String> {
    let clean = sanitize_rbac_config(config.clone()).map_err(str::to_string)?;
    let bytes = serde_json::to_vec_pretty(&clean).map_err(|err| err.to_string())?;
    write_atomic_confined(data_dir, RBAC_FILE, &bytes).map_err(|err| err.to_string())
}
