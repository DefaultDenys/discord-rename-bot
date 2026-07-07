use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;
use serenity::all::ActivityData;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub guild: GuildConfig,
    pub roles: Vec<RoleEntry>,
    #[serde(default)]
    pub bot: BotConfig,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BotConfig {
    /// Status text shown under the bot name (displays as "Watching …").
    pub activity: Option<String>,
}

impl BotConfig {
    pub fn to_activity(&self) -> Option<ActivityData> {
        let text = self.activity.as_deref()?.trim();
        if text.is_empty() {
            return None;
        }

        Some(ActivityData::watching(text))
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use serenity::model::gateway::ActivityType;

    #[test]
    fn activity_uses_watching() {
        let bot = BotConfig {
            activity: Some("member nicknames".to_string()),
        };
        let activity = bot.to_activity().unwrap();
        assert_eq!(activity.name, "member nicknames");
        assert_eq!(activity.kind, ActivityType::Watching);
    }

    #[test]
    fn activity_none_when_unset() {
        let bot = BotConfig::default();
        assert!(bot.to_activity().is_none());
    }
}