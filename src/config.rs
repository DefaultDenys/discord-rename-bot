use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub guild: GuildConfig,
    pub roles: Vec<RoleEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GuildConfig {
    pub id: u64,
    pub clan_tag: String,
    pub clan_role_name: Option<String>,
    pub clan_role_id: Option<u64>,
}

impl GuildConfig {
    pub fn clan_role(&self) -> RoleReference {
        RoleReference {
            name: self.clan_role_name.clone(),
            id: self.clan_role_id,
        }
    }

    pub fn clan_role_configured(&self) -> bool {
        self.clan_role_name.is_some() || self.clan_role_id.is_some()
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoleReference {
    pub name: Option<String>,
    pub id: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoleEntry {
    pub name: Option<String>,
    pub id: Option<u64>,
    pub prefix: Option<String>,
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let contents = std::fs::read_to_string(path.as_ref())
            .with_context(|| format!("reading config at {}", path.as_ref().display()))?;
        toml::from_str(&contents).context("parsing config TOML")
    }

    pub fn known_prefixes(&self) -> Vec<String> {
        self.roles
            .iter()
            .filter_map(|role| role.prefix.clone())
            .collect()
    }
}