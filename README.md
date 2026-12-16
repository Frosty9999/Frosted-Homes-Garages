# Safehouses

Use any safehouse, motel, enterable house, or Ch.4 Hotel Suite 701 as your own: **Sprint Indoors**, **Instant Hotel Lobby <-> Room Elevator-Skip Fast Travel**, travel between claimed safehouses, a **Vehicle Garage** (a personal 10-slot garage with Driveway and Garage faces), readable map blips, a per-house safe zone, Sleep & Save, Wardrobe, Heal & Refill, and NPC clearing.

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
- **Vehicle Garage (moved in from the separate VIper Garage mod):** A personal garage of 10 slots — 10 spaces, no others — with two faces, listed under **Wardrobe / Outfit** in the menu. The lot always shows **one** car: the selected slot's. The 10-card dropdown is a preview selector, so picking a slot swaps the car in the lot for that slot's car; all 10 slots are always listed, empty ones reading "Empty" and staying selectable. Cars stay as data in this mod's own store keys (`garage.slot.<0..9>`) — model hash, the name you give it, primary and secondary paint and pearl colour — and only the shown car physically exists. The shown car stays out until you are 150 m from the face, and opening the menu never removes it. At a recorded garage or driveway, a prompt (D-pad Right, key `E`) opens the menu straight on that garage's page, and the menu's own key does the same when you are standing at one. **Store** saves the car you're driving into the selected slot; once you step out the car is despawned and the slot's car takes the spot. **Forget** deletes a slot's data; **Swap** exchanges two slots. The **Driveway face** stands the car at the spot you record per safehouse with *Set driveway here* — your own position and heading, taken where you stand, so each house has its own driveway; the game settles the spawned vehicle onto its wheels; every slot uses that one spot, so picking another slot replaces the car standing there. A house with no driveway recorded has no lot and says so. The **Garage face** puts the car at an indoor spot recorded with *Set garage location here*. The shown car gets a blip that follows it on the map.
- **Safehouses submenu:** The **Safehouses** row groups every safehouse by kind — Story safehouses, Hotels, Motels, Apartments and your own spots — each with its count (and how many are claimed). Picking a kind lists its houses nearest first; picking a house opens its page.
- **Readable map blips:** Every house gets a blip that says what the place is — hotel, motel, apartment, story safehouse or a spot you added, each with its own colour. Unclaimed houses flash; claiming a house, picking an icon or writing a note re-dresses that house's blip in place instead of rebuilding the map.
- **Notes and icons per house:** Give each house a short note (shown on the house page and in the house list) and a map icon picked from the game's blip table. Both go with a custom house when it is removed.
- **Per-house safe zone:** A toggle on each house page clears your wanted level while you're inside that claimed house.
- **Wardrobe and clothes editor:** Three persistent outfit slots, and a live editor for what you're wearing that names each piece and groups it by body slot, falling back to the hash when the game has no name for it.
- **Sleep, heal and upkeep:** Sleep & Autosave (+8 hours and healed, the date rolling over at midnight), Heal & Ammo Refill, Clear Interior NPCs (people inside interiors on your floor only), per-house bed positions, and a waypoint to the nearest claimed house.
- **Menu:** Registered through VIper's menu list, so the launcher assigns its own free key; the toggles (Sprint Indoors, hotel fast travel, `[E]` prompts, map blips, floor settle guard) are also in the Launcher Settings UI.
- **Read-only exports:** `nearest_claimed` returns the nearest claimed safehouse to the player as `(name, position)`, for other mods' Driveway faces. It reads no other mod's keys and writes none.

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
