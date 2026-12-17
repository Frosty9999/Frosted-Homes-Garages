# Changelog

## v0.6.13

- **Fix: a stored car keeps its full name.** The garage slot record split into one field too many, so a car named "Blue Banshee" came back as "Blue" and a line missing its name field read as valid. Names with spaces now survive a save and reload, and a truncated record is ignored instead of half-loaded.
- **Cleanup:** removed the dead driveway spot helper and an unused argument it left behind, so the build is warning-free again.

## v0.6.12

- **Fix: picking another vehicle no longer freezes the game and crashes it.** v0.6.11 read the "car out" record inside an `if let`/`match` head, which keeps the state locked for the whole branch; applying the new pick then locked it again and the mod aborted with `RefCell already borrowed` the moment a second slot was chosen. The record is copied out first now, and every other state read in the mod was checked against the same rule.

## v0.6.11

- **Fix: a garage car is never put out twice.** Driving a slot's car off its spot — even when you stay inside the 150 m lot radius — now marks that slot **In Use** at once, instead of leaving the car as an untracked preview that re-selecting the slot then duplicated. Picking an In Use slot brings that same car back to the lot.
- **Change: a car you drive away keeps its slot.** It is no longer removed from its saved slot and "released"; it keeps its slot, its map blip and its paints, and only picking another slot takes it back in first. One car is ever out, and a slot is never shown twice.
- **Hardening:** if the game takes a car's handle back while the car is still out, the slot keeps its In Use record and finds that car again by model where it was last seen; a spawn is skipped whenever the same car is already standing in the lot, and reloading the mod no longer deletes a car you are using.

## v0.6.10

- **Fix menu text collisions:** shorten menu labels and compact right-column values to fit VIper 0.3.12's fixed menu columns; truncate player-defined names safely, and use concise titles and actions throughout safehouse, travel, wardrobe, and garage pages.

## v0.6.9

- **Standalone VIper identity:** the Cargo/runtime package, DLL, and VIper store ID are now uniquely `viper-frosted-homes-garages`, `viper_frosted_homes_garages.dll`, and `frosted-homes-garages`. The `nearest_claimed` export keeps its name under the new package namespace; the companion VIper Garage caller is updated. Save keys remain the same, but VIper now stores them under `mods/viper-frosted-homes-garages/`; copy the contents of the previous `mods/viper-safehouses/` folder there, and copy the old launcher config to `mods/viper_frosted_homes_garages.toml` once to migrate data/settings.

## v0.6.8

- **Identity: Frosted Homes & Garages now has its own VIper store ID** (`frosted-homes-garages`) instead of sharing Safehouses' `safehouses` listing. Its DLL is already separately named. The Cargo/runtime identity remains `viper-safehouses` to preserve existing save data and the `nearest_claimed` export used by companion mods; do not install the upstream Safehouses DLL alongside this fork.

## v0.6.7

- **Change: split the menus by context.** The assigned menu key opens the management page. Within 30 m of a claimed safehouse, the shared E / D-pad Right prompt opens a distinct Current Safehouse menu, with Vehicle Garage first, followed by rest, wardrobe, healing, interior, travel, and per-house controls. Local features are no longer top-level on the management page. Outside that radius, the same prompt offers lobby fast travel when enabled; using one prompt action prevents competing menus or duplicate E actions.

## v0.6.6

- **Branding: Frosted Homes & Garages.** The release name, in-game menu, launcher settings page, and DLL/UI filenames now use the new project identity. VIper store ID `safehouses`, ABI 2, Cargo package/runtime identity `viper-safehouses`, save/settings keys, and upstream attribution remain unchanged so existing data and inter-mod calls continue to work.
- **Release packaging:** every successful main-branch build publishes a distinct prerelease with the DLL, `viper-mod.toml`, launcher UI, install bundle, checksum file, and notes from this changelog section.
- **DLL rename:** VIper's store updater replaces a renamed DLL for the same store ID. If you installed the old DLL manually, remove `viper_safehouses.dll` from your VIper `mods` folder before installing `frosted_homes_garages.dll` to prevent both copies loading.
- **Store listing name:** changing this repository's metadata does not automatically rename an already-created marketplace listing; that listing is managed separately.
- **Vehicle Garage storage:** new saves fill the lowest-numbered open slot instead of replacing an existing vehicle. The picker lists stored vehicles only, shows the used count out of 10, and refuses saves when the garage is full.
- **Menu entry:** the assigned menu key always opens the main page; the nearby garage prompt opens the garage face directly.

---

## v0.6.5

- **Fix: driveway cars settle onto their wheels.** After a driveway car finishes spawning, Safehouses now uses the game's own vehicle-on-ground placement routine to account for model pivots that can clip into the surface when spawned at terrain height.

## v0.6.4

- **New: a garage prompt that opens the menu at the garage.** Standing at a recorded garage or driveway, a prompt (D-pad Right, key `E`) opens the menu straight on that garage's page, and the menu's own key does the same when you are at one — the cars no longer need walking through the main page.
- **Change: safehouses moved into their own submenu, grouped by kind.** The main page no longer lists every safehouse flat. One **Safehouses** row shows the total and how many are claimed, and opens a page grouping them as Story safehouses, Hotels, Motels, Apartments and your own spots, each with its count and only listing kinds that have houses. Picking a kind lists its houses nearest first as before.
- **Fix: cars no longer left stacked on exit from Store.** If you stored a car you had driven and then stepped out, it stayed in the lot beside the slot's car; leaving now removes the car you drove before placing the slot's car.

## v0.6.3

- **Fix: cars no longer hang in the air.** A driveway spot kept the player's own position, and a ped's position sits above the road under their feet, so the car spawned at that height and floated. Every spawn now drops its point onto the ground first — the game's ground probe, falling back to the terrain height map when the collision isn't loaded — which is the same pair of lookups the SDK itself uses to place objects on the ground. Recording a spot does the same, so what is saved is already a ground height, and the Garage face gets the same treatment for its floor.

## v0.6.2

- **Change: the Driveway face is a spot you record per safehouse.** Instead of a ring drawn 15 m around the house — which put cars in yards, on lawns or through fences — *Set driveway here* records where you are standing, and that is where the car goes. The spot is your exact position and heading, stored per house (`garage.driveway.<id>`), so each claimed safehouse has its own driveway. A house with none recorded has no lot and says so, rather than dropping a car where it guesses.
- **Change: all ten slots use that one spot.** Only one car is ever out, so picking another slot in the dropdown replaces the car standing there with the newly selected one, in the same place and facing the same way — rather than each slot getting a slightly different position in the yard.
- **Fix: a heading was rounded** to four decimals when a driveway was saved; it is now stored at full precision.

## v0.6.1

- **Change: the garage is now the "Vehicle Garage", under Wardrobe / Outfit.** Same personal 10-slot garage, renamed and moved up the main page.
- **Fix: the shown car no longer vanishes.** The lot used to delete and respawn on every menu open, so bringing another vehicle nearby and opening the menu made the displayed car disappear. The lot now tracks the car it actually displays and is only re-synced when the slot or face changes; the car stays out until you are 150 m from the face, and opening the menu never removes it.
- **Fix: switching slots shows the right car.** Storing a second car overwrote the tracking of the first, orphaning it in the world, so swapping back to slot 1 showed the wrong car. Every change to the lot (preview, retrieve, store, forget, swap) now puts the old car away before the new one appears.
- **The 10-card dropdown is a preview selector:** picking a slot swaps the car in the lot for that slot's car, the way a showroom works.
- **New: a garage prompt at the lot.** Standing at the Driveway or Garage face offers *Garage: <car>* (D-pad Down, key `G`), which puts the selected car out without opening the menu. If the shown car is gone or the game removed it, the garage stops tracking it; leaving the area puts it back in the garage unless you are driving it.
- **Store is clearer:** it saves the car you are driving into the selected slot, which replaces that slot's car in the lot; the stored car comes back into the lot once you step out.

## v0.6.0

- **Change: the personal 10-slot Vehicle Garage is now the only garage** — the per-house 16-space garage is gone: its house page Garage section, the "Park this car here" row, the 16-space lot with its cars coming back on arrival, its store keys and its map blips. The Vehicle Garage has 10 spaces, and no others. Its Driveway face's lot is back on the 15 m ring (there is no other lot left to keep clear of), and the car it summons gets a blip that follows it on the map.
- **Fix: Store did nothing** — VIper won't show a text prompt while a mod's menu is open, so "Name this car" was refused before it appeared; the menu now closes first (the house Note prompt had the same bug). And the first car saved in an empty garage now stays displayed (only saved, not removed), so a car is always shown at the garage.

## v0.5.0

- **New: personal 10-slot Vehicle Garage** — one car is shown at a time, with a 10-card dropdown to pick any other slot; all 10 slots are always listed, empty ones reading "Empty" and staying selectable. Cars stay as data in this mod's own store keys (`garage.slot.<0..9>`): model hash, the name you give it, primary/secondary paint and pearl colour; only a summoned car physically exists (Retrieve spawns it, Store asks for a name and removes the car, Forget deletes a slot's data, Swap exchanges two slots). The **Driveway face** puts the selected slot's car in one of 10 spaces at 24 m from the nearest claimed safehouse, clear of the per-house garage's 16-space ring; the **Garage face** puts it at an indoor spot recorded with *Set garage location here*. The per-house garages stay as they are, and the new keys never touch theirs.

## v0.4.0

- **New: Travel page** — every claimed safehouse nearest first with its distance and a one-key jump. Works anywhere on the map, refuses while you're in a vehicle, and goes through the same warp path and floor settle guard as the hotel warps.
- **New: Garages** — several named cars per safehouse (up to 16, one per lot space): keep the car you're in under a name, bring one to you, or forget one. Each car keeps its model, position, heading, tint, dirt and custom items, comes back in its own space when you arrive, and is removed when you leave the area. Saves with the old single `drive.<id>` car still load.
- **New: per-house note and map icon, and readable map blips** — each house can have a note and an icon from the game's blip table; blips say what each place is (hotel, motel, apartment, story safehouse or a spot you added, each with its own colour), unclaimed houses flash, a claimed house with cars gets an area blip over its lot, a car put back gets a blip that follows it, and claiming a house re-dresses its blip in place instead of rebuilding every blip.
- **New: per-house safe zone** — clears your wanted level while you're inside that claimed house.
- **New: real clothing names in the wardrobe editor** — the Current Clothes page names each piece and groups it by body slot, falling back to the hash when the game has no name for it.
- **Improved: menus use VIper's button prompts** (keyboard `E`, controller D-pad Right), so the lobby prompt and other mods' prompts and hints take turns instead of overwriting each other, and the menu is registered through VIper's menu list so the launcher assigns its own free key.
- **Fixed: sleep lands on the right day** — sleeping at 20:00 used to leave you at 04:00 the same day; the date now rolls over at midnight.
- **Fixed: clearing interior NPCs** now only removes people inside an interior, so a claimed house on a street no longer empties the sidewalk.
- **Fixed: the 30 ms tick** caches the lobby links and house list instead of rebuilding them every tick, `nearby_vehicles` is queried once per pass rather than once per house, and duplicate lines in `houses.txt` are added once.
- **New console command `safe_diag`** — writes every game address the sprint override patches, the hook site's state and the sprint mask to `viper.log`.

## v0.3.0

- **New: Sprint Indoors** (ON by default) — jog and sprint freely inside safehouses, hotels, apartments, and interiors without being forced into a slow walk. Coexists cleanly with other indoor mods and reverts cleanly on toggle/unload.
- **New: Instant Hotel Lobby <-> Room Elevator-Skip Fast Travel** — contextual one-click warp between hotel/apartment lobbies and upstairs rooms (Ch.4 Hotel Lobby <-> Suite 701 built-in, plus linkable lobby entrances on any safehouse), a dedicated **Hotel & Lobby Fast Travel** submenu, interior floor settle guard, optional rebindable hotkeys (`hotel_lobby_room_warp`, `toggle_sprint_indoors`), and `safe_warp` / `safe_sprint` console commands.
- **New: VIper Launcher Settings UI** (`viper_safehouses.ui.html`) — toggle Sprint Indoors, Hotel Lobby <-> Room Fast Travel, Lobby & Elevator Auto-Prompts, Map Blips, and Interior Floor Settle Guard directly from the launcher (backwards-compatible with all existing v0.2.x claimed houses, outfits, beds, and driveway cars).

## v0.2.7

- **Fixed: double presses in mod menus.** With several mods installed, one tap of an arrow key,
  Enter, the D-pad or A / Cross could count twice (moving two rows, or selecting and then closing
  the menu). Built on VIper 08494111, which stops the controller copy that older mods needed from
  being read a second time; one updated mod with a menu fixes it for every mod menu.

## v0.2.6

- **New controller chord: View + D-pad down** (hold it, 600 ms) opens the mod menus, instead of L3 + R3, which also is the game's focus mode. Change it with `pad_menu_chord` under `[viper]` in this mod's settings (for example `"L3+R3"` for the old one), and `pad_menu_hold_ms` for the hold time. Every mod uses the same chord. Arrow keys and controller buttons count once in menus. New: `game_language` under `[viper]` runs the game in any of its 13 languages, Japanese included (VIper 3b3fe10f).

## v0.2.5

- **Controller menus work alongside every other mod**: **L3 + R3** opens the newest mod's "VIper Mods" picker even when older mods are installed, and while any mod menu is open the game gets no controller or menu-key input at all (B no longer punches, D-pad up no longer opens the phone) until you let go of the buttons. Native DualSense under every runtime, LARP included (VIper 707533a1).

## v0.2.4

- **Controller menus**: this mod's menu now works with a controller, a native DualSense included. Press **L3 + R3** to open it (with several mods, pick it in the "VIper Mods" list); the D-pad or left stick moves, A / Cross selects, B / Circle goes back, LB / RB change pages, and L3 + R3 closes it. `[viper] pad_menu = false` in its settings turns this off (VIper aa18256e).

## v0.2.3

- **Fix: no more crash when the menu opens.** The previous release was built on a VIper menu change (text that shrinks to fit) that made the game crash with a "device removed" error whenever this mod's menu opened. The menu is back to the VIper 0.2.24 one; your keys and settings are kept (VIper 8711262f).

## v0.2.2

- Built on VIper framework 9d713180: menu text that is too long now shrinks, then ends in "…".
- The menu's own key, used only when the launcher gives it none, is now **F9** (was Shift+Home):
  Keyboard and Mouse Settings binds Shift to sprint, so Shift+Home also sprinted. A menu key the
  launcher assigned, or one you set yourself, stays.

## v0.2.1

- Repository created from the VIper monorepo (`mods/examples/safehouses`). Same behaviour as the
  store's v0.2.1.
