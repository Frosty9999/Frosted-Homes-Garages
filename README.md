# Safehouses

Use any safehouse, motel, enterable house, or Ch.4 Hotel Suite 701 as your own: **Sprint Indoors**, **Instant Hotel Lobby <-> Room Elevator-Skip Fast Travel**, travel between claimed safehouses, garages, readable map blips, a per-house safe zone, Sleep & Save, Wardrobe, Heal & Refill, and NPC clearing.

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
  - Contextual one-click menu action, proximity `[E]` / D-Pad Right prompts (VIper's button prompts, so prompts and other mods' hints take turns), optional Key Binding (`hotel_lobby_room_warp`), and console command (`safe_warp`), protected by an interior floor settle guard.
- **Travel between claimed safehouses:** The **Travel** page lists every claimed safehouse nearest first with its distance; selecting one jumps there through the same warp path and floor settle guard. Works anywhere on the map and refuses while you're in a vehicle.
- **Garages:** Several named cars per safehouse, one per lot space (16 spaces). Keep the car you're in under a name, bring one to you, or forget one. Each car keeps its model, position, heading, tint, dirt and custom items, comes back in its own space when you arrive, and is removed when you leave the area. Saves with the old single `drive.<id>` car still load.
- **Readable map blips:** Every house gets a blip that says what the place is — hotel, motel, apartment, story safehouse or a spot you added, each with its own colour. Unclaimed houses flash; claiming a house, picking an icon, writing a note or keeping a car re-dresses that house's blip in place instead of rebuilding the map. A claimed house with cars gets an area blip over its lot, and each car put back has a blip that follows it.
- **Notes and icons per house:** Give each house a short note (shown on the house page and in the house list) and a map icon picked from the game's blip table. Both go with a custom house when it is removed.
- **Per-house safe zone:** A toggle on each house page clears your wanted level while you're inside that claimed house.
- **Wardrobe and clothes editor:** Three persistent outfit slots, and a live editor for what you're wearing that names each piece and groups it by body slot, falling back to the hash when the game has no name for it.
- **Sleep, heal and upkeep:** Sleep & Autosave (+8 hours and healed, the date rolling over at midnight), Heal & Ammo Refill, Clear Interior NPCs (people inside interiors on your floor only), per-house bed positions, and a waypoint to the nearest claimed house.
- **Menu:** Registered through VIper's menu list, so the launcher assigns its own free key; the toggles (Sprint Indoors, hotel fast travel, `[E]` prompts, map blips, floor settle guard) are also in the Launcher Settings UI.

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

Don't edit `.github/` or `CODEOWNERS`: they come from the VIper template. Two
workflow changes are fork-local: `build-release.yml` is ours and publishes each push's DLL to
the `build` release, and the template `build.yml` runs only on pull requests here, because
GitHub offers no DLL attestation for a private repository under a personal account (its
`attest` job fails with "Feature not available for user-owned private repositories"). Making
the repository public brings attestation back, and the template `build.yml` should be
restored when changes go back to `viper-mods`.

## License

GPL-3.0-or-later. See `LICENSE`.

## Credits

- **ZeOliphant96** (`@zeoliphant21`, [Discord](https://discord.com/users/332534181823512576)) — original Safehouse Mod request & playtesting
