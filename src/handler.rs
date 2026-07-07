use std::sync::Arc;

use serenity::all::{Context, EventHandler, GuildId, Message, OnlineStatus, Ready};
use serenity::model::event::GuildMemberUpdateEvent;
use serenity::model::guild::Member;
use tracing::{error, info};

use crate::config::Config;
use crate::rename::{RenameService, SyncStats};

pub struct Handler {
    pub config: Arc<Config>,
    pub guild_id: GuildId,
    service: tokio::sync::Mutex<Option<RenameService>>,
}

impl Handler {
    pub fn new(config: Arc<Config>) -> Self {
        let guild_id = GuildId::new(config.guild.id);
        Self {
            config,
            guild_id,
            service: tokio::sync::Mutex::new(None),
        }
    }

    async fn ensure_service(&self, ctx: &Context) -> Option<RenameService> {
        let mut guard = self.service.lock().await;
        if let Some(service) = guard.as_ref() {
            return Some(service.clone());
        }

        match RenameService::new(&ctx.http, self.config.clone()).await {
            Ok(service) => {
                *guard = Some(service.clone());
                Some(service)
            }
            Err(error) => {
                error!(%error, "failed to initialize rename service");
                None
            }
        }
    }

    async fn sync_all(&self, ctx: &Context) -> Option<SyncStats> {
        let service = self.ensure_service(ctx).await?;
        service.sync_guild(&ctx.http).await.ok()
    }

    async fn process_member_update(&self, ctx: &Context, member: &Member) {
        if member.guild_id != self.guild_id {
            return;
        }

        let service = match self.ensure_service(ctx).await {
            Some(service) => service,
            None => return,
        };

        let mut stats = SyncStats::default();
        service
            .process_member(&ctx.http, member, &mut stats)
            .await;
    }
}

#[async_trait::async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        info!(user = %ready.user.name, "bot connected");

        if let Some(activity) = self.config.bot.to_activity() {
            info!(
                activity = %self.config.bot.activity.as_deref().unwrap_or(""),
                "setting bot activity"
            );
            ctx.set_presence(Some(activity), OnlineStatus::Online);
        }

        match self.sync_all(&ctx).await {
            Some(stats) => info!(
                checked = stats.checked,
                updated = stats.updated,
                skipped = stats.skipped,
                failed = stats.failed,
                "initial sync complete"
            ),
            None => error!("initial sync failed"),
        }
    }

    async fn guild_member_update(
        &self,
        ctx: Context,
        _old: Option<Member>,
        new: Option<Member>,
        _event: GuildMemberUpdateEvent,
    ) {
        let Some(member) = new else {
            return;
        };

        self.process_member_update(&ctx, &member).await;
    }

    async fn guild_member_addition(&self, ctx: Context, member: Member) {
        self.process_member_update(&ctx, &member).await;
    }

    async fn message(&self, ctx: Context, message: Message) {
        if message.author.bot || message.guild_id != Some(self.guild_id) {
            return;
        }

        let content = message.content.trim();
        if content != "!sync" {
            return;
        }

        let is_admin = ctx
            .cache
            .guild(self.guild_id)
            .and_then(|guild| {
                guild
                    .members
                    .get(&message.author.id)
                    .map(|member| guild.member_permissions(member).administrator())
            })
            .unwrap_or(false);

        if !is_admin {
            let _ = message
                .channel_id
                .say(
                    &ctx.http,
                    "You need administrator permission to run `!sync`.",
                )
                .await;
            return;
        }

        let _ = message
            .channel_id
            .say(&ctx.http, "Starting member nickname sync...")
            .await;

        match self.sync_all(&ctx).await {
            Some(stats) => {
                let _ = message
                    .channel_id
                    .say(
                        &ctx.http,
                        format!(
                            "Sync complete. Checked: {}, updated: {}, skipped: {}, failed: {}.",
                            stats.checked, stats.updated, stats.skipped, stats.failed
                        ),
                    )
                    .await;
            }
            None => {
                let _ = message
                    .channel_id
                    .say(&ctx.http, "Sync failed. Check bot logs for details.")
                    .await;
            }
        }
    }
}