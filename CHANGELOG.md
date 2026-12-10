# Changelog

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
