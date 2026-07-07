use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use serenity::all::{EditMember, Http, Member, Role, RoleId, UserId};
use serenity::model::id::GuildId;
use tokio::time::sleep;
use tracing::{info, warn};

use crate::config::{Config, RoleEntry, RoleReference};
use crate::nickname::{self, ResolvedRole};

const RENAME_DELAY: Duration = Duration::from_millis(600);

#[derive(Clone)]
pub struct GuildState {
    pub id: GuildId,
    pub roles: HashMap<RoleId, Role>,
    pub bot_top_role: u64,
}

#[derive(Clone)]
pub struct RenameService {
    pub config: Arc<Config>,
    pub resolved_roles: Vec<ResolvedRole>,
    pub clan_role_id: Option<u64>,
    pub guild: GuildState,
}

impl RenameService {
    pub async fn new(http: &Http, config: Arc<Config>) -> Result<Self> {
        let guild_id = GuildId::new(config.guild.id);
        let guild = load_guild_state(http, guild_id).await?;
        let resolved_roles = resolve_config_roles(&config.roles, &guild.roles);
        let clan_role_id = resolve_role_reference(&config.guild.clan_role(), &guild.roles);

        if config.guild.clan_role_configured() && clan_role_id.is_none() {
            warn!("configured clan_role not found in guild");
        }

        Ok(Self {
            config,
            resolved_roles,
            clan_role_id,
            guild,
        })
    }

    pub async fn sync_guild(&self, http: &Http) -> Result<SyncStats> {
        let mut stats = SyncStats::default();
        let mut after: Option<UserId> = None;

        loop {
            let members = self
                .guild
                .id
                .members(http, Some(1000), after)
                .await
                .context("fetching guild members")?;

            let batch_size = members.len();
            if batch_size == 0 {
                break;
            }

            for member in members {
                after = Some(member.user.id);
                self.process_member(http, &member, &mut stats).await;
                sleep(RENAME_DELAY).await;
            }

            if batch_size < 1000 {
                break;
            }
        }

        info!(
            checked = stats.checked,
            updated = stats.updated,
            skipped = stats.skipped,
            failed = stats.failed,
            "guild sync finished"
        );

        Ok(stats)
    }

    pub async fn process_member(&self, http: &Http, member: &Member, stats: &mut SyncStats) {
        stats.checked += 1;

        if member.user.bot {
            stats.skipped += 1;
            return;
        }

        if !can_manage_member(&self.guild, &member.roles) {
            warn!(
                user = %member.user.name,
                "skipping member above bot role hierarchy"
            );
            stats.skipped += 1;
            return;
        }

        let member_role_ids: Vec<u64> = member.roles.iter().map(|id| id.get()).collect();
        let has_clan_role = self
            .clan_role_id
            .is_some_and(|id| member_role_ids.contains(&id));
        let current_display = member.nick.as_deref();
        let desired = nickname::compute_nickname(
            current_display,
            &member.user.name,
            &member_role_ids,
            &self.config,
            &self.resolved_roles,
            self.config.guild.clan_role_configured(),
            has_clan_role,
        );

        let current = current_display.unwrap_or(&member.user.name);
        if desired == current {
            stats.skipped += 1;
            return;
        }

        match member
            .clone()
            .edit(http, EditMember::new().nickname(&desired))
            .await
        {
            Ok(_) => {
                info!(
                    user = %member.user.name,
                    old = %current,
                    new = %desired,
                    "updated nickname"
                );
                stats.updated += 1;
            }
            Err(error) => {
                warn!(
                    user = %member.user.name,
                    error = %error,
                    "failed to update nickname"
                );
                stats.failed += 1;
            }
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct SyncStats {
    pub checked: usize,
    pub updated: usize,
    pub skipped: usize,
    pub failed: usize,
}

async fn load_guild_state(http: &Http, guild_id: GuildId) -> Result<GuildState> {
    let partial = guild_id
        .to_partial_guild(http)
        .await
        .context("fetching guild")?;

    let bot_user = http
        .get_current_user()
        .await
        .context("fetching bot user")?;
    let bot_member = guild_id
        .member(http, bot_user.id)
        .await
        .context("fetching bot member")?;

    let bot_top_role = highest_role_position(&partial.roles, &bot_member.roles);

    Ok(GuildState {
        id: guild_id,
        roles: partial.roles,
        bot_top_role,
    })
}

fn resolve_role_reference(
    reference: &RoleReference,
    guild_roles: &HashMap<RoleId, Role>,
) -> Option<u64> {
    resolve_role_id(reference, guild_roles).map(|id| id.get())
}

fn resolve_role_id(
    reference: &RoleReference,
    guild_roles: &HashMap<RoleId, Role>,
) -> Option<RoleId> {
    if let Some(id) = reference.id {
        let role_id = RoleId::new(id);
        if guild_roles.contains_key(&role_id) {
            return Some(role_id);
        }
    }

    if let Some(name) = &reference.name {
        return guild_roles
            .values()
            .find(|role| role.name.eq_ignore_ascii_case(name))
            .map(|role| role.id);
    }

    None
}

fn resolve_config_roles(
    entries: &[RoleEntry],
    guild_roles: &HashMap<RoleId, Role>,
) -> Vec<ResolvedRole> {
    let mut resolved = Vec::new();

    for (priority, entry) in entries.iter().enumerate() {
        let Some(prefix) = entry.prefix.as_ref() else {
            continue;
        };

        let reference = RoleReference {
            name: entry.name.clone(),
            id: entry.id,
        };

        let Some(role_id) = resolve_role_id(&reference, guild_roles) else {
            warn!(
                priority,
                role_name = entry.name.as_deref().unwrap_or("<unnamed>"),
                role_id = ?entry.id,
                "configured role not found in guild"
            );
            continue;
        };

        resolved.push(ResolvedRole {
            role_id: role_id.get(),
            prefix: prefix.clone(),
            priority,
        });
    }

    resolved
}

fn can_manage_member(guild: &GuildState, member_roles: &[RoleId]) -> bool {
    let member_top_role = highest_role_position(&guild.roles, member_roles);
    guild.bot_top_role > member_top_role
}

fn highest_role_position(roles: &HashMap<RoleId, Role>, role_ids: &[RoleId]) -> u64 {
    role_ids
        .iter()
        .filter_map(|role_id| roles.get(role_id).map(|role| role.position as u64))
        .max()
        .unwrap_or(0)
}