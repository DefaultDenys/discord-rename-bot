# Discord Rename Bot

A Rust bot that renames server members based on their Discord roles. Nicknames are built from an optional clan tag (for clan members only), an optional role prefix, and the member's base display name.

## Nickname format

**Clan members** (have `clan_role`):

```
<clan_tag> <role_prefix> <base_name>
```

**Everyone else:**

```
<role_prefix> <base_name>    (if they have a prefixed role)
<base_name>                  (if they have no prefixed role)
```

Examples with `clan_tag = "[CLAN]"` and `clan_role_name = "clan"`:

| Member | Roles | Resulting nickname |
|---|---|---|
| Clan member | `clan` + `master` | `[CLAN] ☆☆☆ Alice` |
| Clan member | `clan` only | `[CLAN] Alice` |
| Non-clan member | `master` | `☆☆☆ Alice` |
| Non-clan member | none | `Alice` (unchanged) |

The clan tag is **never** added to members without `clan_role`. If a non-clan member already has the clan tag, it is removed.

If neither `clan_role_name` nor `clan_role_id` is set, the bot leaves clan tags untouched — it won't add or remove them, but still manages role prefixes.

The bot:

- Skips members whose nickname is already correct
- Adds a clan tag only for members with `clan_role`
- Adds a role prefix when one is missing
- Updates the prefix when it does not match the member's highest-priority role
- Removes stale prefixes when a member no longer has a prefixed role
- Uses role priority from the config (first matching role wins)
- Syncs all members on startup and when roles change
- Supports a manual `!sync` command for administrators

## Prerequisites

- [Rust](https://rustup.rs/) (2024 edition)
- A Discord bot application with:
  - **Server Members Intent** enabled
  - **Message Content Intent** enabled (for the `!sync` command)
  - **Manage Nicknames** permission in your server
  - A role position **above** the roles of members it should rename

## Setup

### 1. Create the bot

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and create an application.
2. Go to **Bot**, create a bot, and copy the token.
3. Under **Privileged Gateway Intents**, enable **Server Members Intent** and **Message Content Intent**.
4. Invite the bot to your server with **Manage Nicknames** permission.

### 2. Configure roles

Copy the example config and edit it:

```powershell
Copy-Item config.example.toml config.toml
```

Edit `config.toml`:

```toml
[guild]
id = 123456789012345678
clan_tag = "[CLAN]"
clan_role_name = "clan"

# First matching role = highest priority
[[roles]]
name = "master"
prefix = "☆☆☆"

[[roles]]
name = "officer"
prefix = "★★"

[[roles]]
name = "member"
# No prefix — this role does not add a prefix
```

Use `id` instead of `name` when possible — role IDs are stable if someone renames a role:

```toml
[[roles]]
id = 987654321098765432
prefix = "☆☆☆"
```

Only roles with a `prefix` field affect nicknames. Roles listed without a prefix are ignored for naming.

### 3. Run the bot

Set the bot token via a `.env` file (recommended) or an environment variable.

**Option A — `.env` file**

```powershell
Copy-Item .env.example .env
# Edit .env and set DISCORD_TOKEN
cargo run
```

**Option B — environment variable**

```powershell
$env:DISCORD_TOKEN = "your-bot-token-here"
cargo run
```

The bot loads `.env` from the current working directory on startup. Variables already set in the environment take precedence.

To use a custom config path:

```powershell
cargo run -- path/to/config.toml
```

## Commands

| Command | Who can use | Description |
|---|---|---|
| `!sync` | Administrators | Re-sync nicknames for all server members |

## How prefix priority works

Roles are listed in `config.toml` from highest to lowest priority. When a member has multiple roles with prefixes, the first matching entry in the file wins.

```toml
[[roles]]
name = "master"
prefix = "☆☆☆"   # priority 1

[[roles]]
name = "officer"
prefix = "★★"    # priority 2
```

A member with both `master` and `officer` gets the `☆☆☆` prefix.

## Project structure

```
src/
  main.rs      — entry point
  config.rs    — TOML config loading
  nickname.rs  — nickname parsing and building
  rename.rs    — member sync and Discord API calls
  handler.rs   — Discord event handling
config.example.toml
```

## Development

```powershell
cargo build
cargo test
```

## Notes

- Discord nicknames are limited to 32 characters; long names are truncated automatically.
- The bot waits ~600 ms between renames to stay within Discord rate limits.
- Members above the bot's highest role are skipped.
- Bot accounts are never renamed.