# Frosted Homes & Garages

Claim any safehouse, motel, enterable house, or Ch.4 Hotel Suite 701 as your own. Explore with **Sprint Indoors**, use **Instant Hotel Lobby <-> Room Fast Travel** and travel between claimed homes, then settle in with Sleep & Save, Wardrobe, Heal & Refill, NPC clearing, readable map blips, per-house notes and safe zones, and a personal 10-slot **Vehicle Garage** with Driveway and indoor Garage faces.

A [VIper](https://github.com/viper-community/viper) mod for GTA VI with its own store ID (`frosted-homes-garages`), runtime package (`viper-frosted-homes-garages`), and DLL (`viper_frosted_homes_garages.dll`). ABI 2 and the `nearest_claimed` export name are retained under the new runtime namespace. Data keys are unchanged; to migrate existing saves, copy the contents of `mods/viper-safehouses/` into `mods/viper-frosted-homes-garages/` before launching.

This GPL-3.0-or-later project is a fork and rebrand of
[viper-mods/mod-safehouses](https://github.com/viper-mods/mod-safehouses), not a clean-room rewrite.
The upstream source and license remain credited; fork-specific changes are documented in
`CHANGELOG.md`. Console command `safe_diag` writes every game address the sprint override patches,
with the bytes found there, to `viper.log` — run it after a game patch and the addresses can be
re-targeted from the log.

## Features

- **Sprint Indoors (ON by default):** Bypass GTA VI's forced indoor slow-walk inside safehouses, hotels, apartments, and interiors. Toggle in-game, via `safe_sprint`, via optional Key Binding (`toggle_sprint_indoors`), or in the Launcher Settings UI.
- **Instant Hotel Lobby <-> Room Fast Travel (ON by default):** Skip elevator waits and stairs between lobbies and upstairs rooms.
  - Built-in for **Ch.4 Hotel** (Lobby Elevators A/B & Lobby zone `<->` Suite 701 & 7th-Floor Hallway Door).
  - Pair **any** built-in motel/apartment or custom safehouse with a ground-floor lobby entrance (*Hotel & Lobby Fast Travel* submenu or *Link lobby entrance here* on any house).
  - Contextual one-click menu action and a shared `[E]` / D-pad Right prompt: within 30 m of a claimed safehouse it opens **Current Safehouse**; outside that radius it offers lobby warps when enabled. VIper's prompts take turns with other mods' hints; also available as an optional Key Binding (`hotel_lobby_room_warp`) and console command (`safe_warp`), protected by an interior floor settle guard.
- **Travel between claimed safehouses:** The **Travel** page lists every claimed safehouse nearest first with its distance; selecting one jumps there through the same warp path and floor settle guard. Works anywhere on the map and refuses while you're in a vehicle.
- **10-slot Vehicle Garage:** A personal garage of 10 slots — 10 spaces, no others — with two faces, accessed from the **Vehicle Garage** row at the top of each **Current Safehouse** menu. The lot always shows **one** car: the selected slot's. The vehicle picker lists saved cars only, and selecting one previews it in the lot. **Store** fills the lowest-numbered open slot (1–10) instead of overwriting a saved car; the interface shows how many of the 10 are used, and asks you to forget a car before saving when full. Cars stay as data in this mod's own store keys (`garage.slot.<0..9>`) — model hash, the name you give it, primary and secondary paint and pearl colour — and only the shown car physically exists. A car you never entered stays out until you are 150 m from the face, and opening the menu never removes it. Drive one off its spot and it is marked **In Use**: it keeps its slot, stays in the world as your car, and picking that slot again brings that same car back to the lot instead of putting a second copy out. Picking a different slot takes the car that is out back in first, so one car is ever out and no slot is ever duplicated. Within 30 m of a claimed safehouse, the shared `[E]` / D-pad Right prompt opens a distinct **Current Safehouse** menu with Vehicle Garage first and that home's features; outside that radius, the same prompt offers lobby fast travel when enabled. The assigned menu key always opens the main management menu. **Store** saves the car you're driving into the next open slot; once you step out the car is despawned and the saved copy takes the spot. **Forget** deletes a saved vehicle; **Swap** exchanges two saved vehicles or moves one into the next open slot. The **Driveway face** stands the car at the spot you record per safehouse with *Set driveway here* — your own position and heading, taken where you stand, so each house has its own driveway; the game settles the spawned vehicle onto its wheels; every slot uses that one spot, so picking another slot replaces the car standing there. A house with no driveway recorded has no lot and says so. The **Garage face** puts the car at an indoor spot recorded with *Set garage location here*. The shown car gets a blip that follows it on the map.
- **Safehouses submenu:** The **Safehouses** row groups every safehouse by kind — Story safehouses, Hotels, Motels, Apartments and your own spots — each with its count (and how many are claimed). Picking a kind lists its houses nearest first; picking a house opens its page.
- **Readable map blips:** Every house gets a blip that says what the place is — hotel, motel, apartment, story safehouse or a spot you added, each with its own colour. Unclaimed houses flash; claiming a house, picking an icon or writing a note re-dresses that house's blip in place instead of rebuilding the map.
- **Notes and icons per house:** Give each house a short note (shown on the house page and in the house list) and a map icon picked from the game's blip table, from either its house page or Current Safehouse menu. Both go with a custom house when it is removed.
- **Per-house safe zone:** A toggle on each house page and the Current Safehouse menu clears your wanted level while you're inside that claimed house.
- **Wardrobe and clothes editor:** Three persistent outfit slots, and a live editor for what you're wearing that names each piece and groups it by body slot, falling back to the hash when the game has no name for it.
- **Sleep, heal and upkeep:** Rest & Autosave (+8 hours and healed, the date rolling over at midnight), Heal & Ammo Refill, Clear Interior NPCs (people inside interiors on your floor only), per-house bed positions, and a waypoint to the current house from its Current Safehouse menu.
- **Menus:** The assigned key opens the management page for Safehouses, Travel, and global settings. Within 30 m of a claimed house, `[E]` / D-pad Right opens a separate **Current Safehouse** menu, with Vehicle Garage first and the home's features; elsewhere the same prompt offers lobby fast travel when enabled. VIper assigns the menu key, and global toggles remain in the Launcher Settings UI.
- **Read-only exports:** `nearest_claimed` returns the nearest claimed safehouse to the player as `(name, position)`, for other mods' Driveway faces. It reads no other mod's keys and writes none.

## Building

```sh
rustup target add x86_64-pc-windows-msvc
cargo test --lib --target aarch64-apple-darwin
cargo build --release --locked
```

The DLL is `target/x86_64-pc-windows-msvc/release/viper_frosted_homes_garages.dll`.

## Releasing

The store builds and publishes from GitHub — nobody uploads a DLL by hand once the repository is
enrolled. See [VIper's mod repository guide](https://github.com/viper-community/viper/blob/v0.3.12/docs/mod-repos.md)
for the full spec.

1. Bump `version` in `Cargo.toml`, add a matching `## v<version>` section to `CHANGELOG.md`, and
   update `Cargo.lock` (CI builds with `--locked`, so a stale lock fails the build).
2. Open a pull request and merge it once the build passes. `main` in the store's repository takes
   changes only through pull requests with code-owner review.
3. The marketplace checks `main` every few minutes. When the version went up it fetches the build
   artifact and its Sigstore attestation, checks the PE file, the changelog section,
   `viper-mod.toml`, and scans the source. A clean release publishes at once; anything the scan
   flags is held for a maintainer to approve, with the findings shown to the author.

A pre-release version such as `0.6.14-beta.1` publishes beside the release as the mod's beta, which
only players who turned on *Get beta versions* receive.

`.github/` and `CODEOWNERS` must match `templates/mod-repo/` **byte for byte, with no extra files** —
the publisher refuses a repository that changed that directory, which is why `tools/ci/build-release.yml`
is parked outside `.github/`. The metadata `name` and `description` seed the store entry when a mod is
first listed; later releases keep whatever the store shows, so renaming or rewording the listing goes
through a VIper maintainer.

Until this repository is forked into the `viper-mods` organization as `mod-frosted-homes-garages`
by the [upload flow](https://viper-mods.com/upload), releases reach the store through the manual
suggestion upload instead: build with `cargo build --release --locked`, run the strict PE check, and
`POST` the DLL to `https://viper-mods.com/suggestions` as an update to `frosted-homes-garages` with
the store's own developer token.

For a manual install, copy the DLL and its matching `.ui.html` into VIper's `mods` folder. Remove
older `frosted_homes_garages.dll` or `viper_safehouses.dll` copies first to avoid duplicate versions.
To migrate an existing install, copy the contents of `mods/viper-safehouses/` into
`mods/viper-frosted-homes-garages/`, and copy the old launcher TOML (`mods/frosted_homes_garages.toml`
from the fork or `mods/viper_safehouses.toml` from upstream) to
`mods/viper_frosted_homes_garages.toml` if present. Keep the old files as backups until the new
install has loaded your houses and settings.

## License

GPL-3.0-or-later. See `LICENSE`.

## Credits

- **ZeOliphant96** (`@zeoliphant21`, [Discord](https://discord.com/users/332534181823512576)) — original Safehouse Mod request & playtesting

- VIper proof-of-ownership code grant user uGotFrost all permissions (2386e897b9d7)
