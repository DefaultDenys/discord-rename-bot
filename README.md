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
- Supports a manual `!sync` command for administrators (optional)

## Prerequisites

- [Rust](https://rustup.rs/) (2024 edition)
- A Discord bot application with:
  - **Server Members Intent** enabled
  - **Manage Nicknames** permission in your server
  - A role position **above** the roles of members it should rename

Optional (only if you use `!sync`):

- **Message Content Intent** enabled in the Developer Portal
- Channel permissions: **View Channels**, **Send Messages**

## Setup

### 1. Create the bot

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and create an application.
2. Go to **Bot**, create a bot, and copy the token.
3. Under **Privileged Gateway Intents**, enable **Server Members Intent**.
4. Invite the bot with the **bot** scope and **Manage Nicknames** permission.

Invite URL (replace `CLIENT_ID` with your application's client ID):

```
https://discord.com/oauth2/authorize?client_id=CLIENT_ID&permissions=134217728&integration_type=0&scope=bot
```

`134217728` is the permission value for **Manage Nicknames** only. No other bot permissions are required for renaming.

5. In your server, move the **bot's role** above the member roles it should rename (Server Settings → Roles).

> **Note:** Discord does not allow bots to rename the **server owner**, even with correct permissions.

### 2. Configure the bot

Optional status line under the bot's name in the member list (add to `config.toml`):

```toml
[bot]
activity = "member nicknames"
```

Displays as **Watching member nicknames**. Omit the `[bot]` section to leave the default status.

### 3. Configure roles

Copy the example config and edit it.

**Windows (PowerShell)**

```powershell
Copy-Item config.example.toml config.toml
```

**macOS / Linux**

```sh
cp config.example.toml config.toml
```

Edit `config.toml`:

```toml
[guild]
id = 123456789012345678
clan_tag = "[CLAN]"
clan_role_name = "clan"

# First matching role = highest priority
[[roles]]
id = 987654321098765432
prefix = "☆☆☆"

[[roles]]
id = 987654321098765433
prefix = "★★"
```

Use `id` instead of `name` when possible — role IDs are stable if someone renames a role in Discord.

Only roles with a `prefix` field affect nicknames. Roles listed without a prefix are ignored for naming.

### 4. Set the bot token

**Option A — `.env` file (recommended)**

**Windows (PowerShell)**

```powershell
Copy-Item .env.example .env
# Edit .env and set DISCORD_TOKEN=your-bot-token
```

**macOS / Linux**

```sh
cp .env.example .env
# Edit .env and set DISCORD_TOKEN=your-bot-token
```

**Option B — environment variable**

**Windows (PowerShell)**

```powershell
$env:DISCORD_TOKEN = "your-bot-token-here"
```

**macOS / Linux**

```sh
export DISCORD_TOKEN="your-bot-token-here"
```

The bot loads `.env` from the current working directory on startup. Variables already set in the environment take precedence.

### 5. Run the bot

**Windows (PowerShell)**

```powershell
cargo run
```

**macOS / Linux**

```sh
cargo run
```

Custom config path:

**Windows (PowerShell)**

```powershell
cargo run -- path/to/config.toml
```

**macOS / Linux**

```sh
cargo run -- path/to/config.toml
```

## Commands

| Command | Who can use | Description |
|---|---|---|
| `!sync` | Administrators | Re-sync nicknames for all server members |

`!sync` is optional. The bot renames members automatically on startup and when roles change.

## How prefix priority works

Roles are listed in `config.toml` from highest to lowest priority. When a member has multiple roles with prefixes, the first matching entry in the file wins.

```toml
[[roles]]
id = 111111111111111111
prefix = "☆☆☆"   # priority 1

[[roles]]
id = 222222222222222222
prefix = "★★"    # priority 2
```

A member with both roles gets the `☆☆☆` prefix.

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

**Windows (PowerShell)**

```powershell
cargo build
cargo test
```

**macOS / Linux**

```sh
cargo build
cargo test
```

### Pre-push tests (local)

Install the git hook once per clone. This installs a `pre-push` hook via [cargo-husky](https://github.com/rhysd/cargo-husky) that runs `cargo test` before every push. A plain `cargo test` installs the hook too.

**Windows (PowerShell)**

```powershell
cargo install-hooks
```

**macOS / Linux**

```sh
cargo install-hooks
```

If tests fail, the push is blocked.

Skip hook installation temporarily:

**Windows (PowerShell)**

```powershell
$env:CARGO_HUSKY_DONT_INSTALL_HOOKS = "true"
cargo test
```

**macOS / Linux**

```sh
CARGO_HUSKY_DONT_INSTALL_HOOKS=true cargo test
```

### CI

GitHub Actions runs `cargo test` on every push and pull request (see `.github/workflows/ci.yml`).

## Notes

- Discord nicknames are limited to 32 characters; long names are truncated automatically.
- The bot waits ~600 ms between renames to stay within Discord rate limits.
- Members above the bot's highest role are skipped.
- The server owner cannot be renamed by any bot.
- Bot accounts are never renamed.