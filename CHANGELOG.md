# Changelog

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
