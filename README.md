# Haruu-Core

Core gameplay plugin for **HaruuMC** (Eco-Sword & Mace SMP) targeting Pumpkin `0.3.0+26.4-26.70` on `wasm32-wasip3`.

## Features

- Economy: balance, pay, baltop, bounty/bounties, banknote withdraw
- Shop, sell GUI, and auction house
- Survival: homes, TPA, spawn, RTP, combat tag, and teleport warmup
- Clan/team system with friendly fire toggle and team chat
- Player ranks and prefixes
- Login/authentication in `form`, `command`, or `off` mode
- HUD, tab list, and scoreboard rendering for Java and Bedrock players
- MOTD, The End lock, lighting optimization, and maintenance tasks
- Vietnamese and English UI via `settings.js` (`"language": "vi" | "en"`)

## Build

Install the Rust wasm target and build the plugin:

```bash
rustup target add wasm32-wasip3
cd haruu-core
cargo build --release --target wasm32-wasip3
```

The compiled plugin is:

```text
haruu-core/target/wasm32-wasip3/release/haruu_core.wasm
```

## Install

1. Copy `haruu_core.wasm` into your Pumpkin server's plugins directory.
2. Start the server once (or reload plugins) so Pumpkin creates the plugin data folder and default files.
3. Edit `settings.js`, `config.json`, `shop.json`, or `prices.json` in the Haruu-Core data folder as needed.
4. Run `/haruu reload` in-game or from console to reload configuration files.

## Configuration

`settings.js` is JavaScript-like JSON (`export default { ... };` with comments and trailing commas allowed) and contains:

- `language`: `"vi"` (default) or `"en"`
- `features`: enable/disable `economy`, `shop`, `sell`, `auction`, `survival`, `team`, `rank`, `restrictions`, `motd`, `hud`, and `lighting`. Changing feature command/event registration requires a plugin/server reload.
- `auth.mode`: `"form"` (default), `"command"`, or `"off"`
  - `form`: GUI/login form flow
  - `command`: `/register` and `/login` available before authentication
  - `off`: authentication gating disabled
- `hud`: tab list, scoreboard, and HUD templates with `&` color codes and placeholders such as `{name}`, `{rank}`, `{team}`, `{balance}`, `{bounty}`, `{kills}`, `{online}`, `{tps}`, and `{ping}`

If `settings.js` cannot be parsed, the plugin backs it up as `settings.js.corrupt.<timestamp>` and loads defaults.

## Commands

- Economy: `/bal`, `/pay`, `/baltop`, `/bounty`, `/bounties`, `/withdraw`, `/eco` (admin)
- Shop / selling / auction: `/shop`, `/sell`, `/sellall`, `/ah`
- Survival: `/sethome`, `/home`, `/delhome`, `/homes`, `/tpa`, `/tpaccept`, `/tpdeny`, `/spawn`, `/rtp`
- Team: `/team` (aliases `/clan`, `/party`) with `create`, `invite`, `join`, `leave`, `kick`, `disband`, `chat`, `info`, `ff`
- Rank: `/rank` and rank admin subcommands
- Auth: `/register`, `/login`
- Admin: `/haruu reload`, `/haruu setspawn`, `/haruu resetpass <player> <password>`, `/lockend`

Permissions are registered with the `Haruu-Core:` prefix (for example `Haruu-Core:haruu.economy.balance`, `Haruu-Core:haruu.admin.reload`).

## License

Licensed under either of MIT (`LICENSE-MIT`) or Apache-2.0 (`LICENSE-APACHE`) at your option.
