mod config;
mod handler;
mod nickname;
mod rename;

use std::env;
use std::sync::Arc;

use anyhow::{Context, Result};
use serenity::all::{Client, GatewayIntents};
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::handler::Handler;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("discord_rename_bot=info,serenity=warn")),
        )
        .init();

    let config_path = env::args()
        .nth(1)
        .unwrap_or_else(|| "config.toml".to_string());
    let config = Arc::new(Config::load(&config_path)?);

    info!(guild_id = config.guild.id, "loaded config");

    let token = env::var("DISCORD_TOKEN").context("DISCORD_TOKEN environment variable is required")?;

    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT;

    let handler = Handler::new(config.clone());
    let mut client = Client::builder(token, intents)
        .event_handler(handler)
        .await
        .context("creating Discord client")?;

    info!("starting bot");
    client.start().await.context("running Discord client")?;

    Ok(())
}