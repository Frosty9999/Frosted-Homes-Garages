# Safehouses

Use any safehouse, motel, enterable house, or Ch.4 Hotel Suite 701 as your own: **Sprint Indoors**, **Instant Hotel Lobby <-> Room Elevator-Skip Fast Travel**, Sleep & Save, Wardrobe, Heal & Refill, NPC clearing, map blips, and driveway cars.

A [VIper](https://github.com/viper-community/viper) mod for GTA VI. Install it from the mod store in the VIper launcher.

This repository is a GPL-3.0-or-later fork of
[viper-mods/mod-safehouses](https://github.com/viper-mods/mod-safehouses): same features, plus the
fixes noted in `CHANGELOG.md`. Console command `safe_diag` writes every game address the sprint
override patches, with the bytes found there, to `viper.log` — run it after a game patch and the
addresses can be re-targeted from the log.

## Features

- **Sprint Indoors (ON by default):** Bypass GTA VI's forced indoor slow-walk inside safehouses, hotels, apartments, and interiors. Toggle in-game, via `safe_sprint`, via optional Key Binding (`toggle_sprint_indoors`), or in the Launcher Settings UI.
- **Instant Hotel Lobby <-> Room Fast Travel (ON by default):** Skip elevator waits and stairs between lobbies and upstairs rooms.
  - Built-in for **Ch.4 Hotel** (Lobby Elevators A/B & Lobby zone `<->` Suite 701 & 7th-Floor Hallway Door).
  - Pair **any** built-in motel/apartment or custom safehouse with a ground-floor lobby entrance (*Hotel & Lobby Fast Travel* submenu or *Link lobby entrance here* on any house).
  - Contextual one-click menu action, proximity `[E]` / D-Pad Right prompts, optional Key Binding (`hotel_lobby_room_warp`), and console command (`safe_warp`), protected by an interior floor settle guard.
- **Safehouse Amenities:** Claim any house for readable map blips, notes and icons, a per-house safe zone, a Travel page between claimed houses, Sleep & Autosave (+8 hours + heal), Wardrobe (3 persistent outfit slots + live clothes editor with real item names), Heal & Ammo Refill, Clear Interior NPCs, custom bed positions, and garages of named cars.

## Building

```sh
rustup target add x86_64-pc-windows-msvc
cargo test --lib --target aarch64-apple-darwin
cargo build --release --locked
```

The DLL is `target/x86_64-pc-windows-msvc/release/viper_safehouses.dll`.

## Releasing

Bump `version` in `Cargo.toml`, add a `## v<version>` section to `CHANGELOG.md`, and merge the
change into `main` through a pull request. GitHub Actions builds and attests the DLL, and the
VIper marketplace publishes it after its checks. See
[docs/mod-repos.md](https://github.com/viper-community/viper/blob/main/docs/mod-repos.md).

Don't edit `.github/` or `CODEOWNERS`: they come from the VIper template.

## License

GPL-3.0-or-later. See `LICENSE`.

## Credits

- **ZeOliphant96** (`@zeoliphant21`, [Discord](https://discord.com/users/332534181823512576)) — original Safehouse Mod request & playtesting
