//! Persistent configuration for Safehouses (`mods/viper-frosted-homes-garages/settings.toml`).
//!
//! Reads from `g.settings()` (`[mod]` values from the launcher config and saved settings under
//! `mods/viper-frosted-homes-garages/`) and falls back to legacy `g.store()` keys (`blips`,
//! `hotel_prompts`) so existing v0.2.x preference keys still work after the old package data folder is copied here.

use viper::{Game, Result};

pub const KEY_SPRINT_INDOORS: &str = "sprint_indoors";
pub const KEY_HOTEL_FAST_TRAVEL: &str = "hotel_fast_travel";
pub const KEY_LOBBY_AUTO_PROMPT: &str = "lobby_auto_prompt";
pub const KEY_MAP_BLIPS: &str = "map_blips";
pub const KEY_FLOOR_SETTLE_GUARD: &str = "floor_settle_guard";

// Legacy store keys from v0.2.x preserved for backwards compatibility.
pub const LEGACY_STORE_BLIPS: &str = "blips";
pub const LEGACY_STORE_PROMPTS: &str = "hotel_prompts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Bypass GTA VI's forced slow-walk inside safehouses, hotels, and interiors.
    pub sprint_indoors: bool,
    /// Enable Instant Hotel Lobby <-> Room elevator-skip fast travel (menu, hotkey, and commands).
    pub hotel_fast_travel: bool,
    /// Show proximity `[E]` / D-Pad Right warp prompts at hotel lobbies, elevators, and room doors.
    pub lobby_auto_prompt: bool,
    /// Show map blips for claimed safehouses.
    pub map_blips: bool,
    /// Briefly guard interior floor streaming after a Lobby <-> Room warp so you never clip through.
    pub floor_settle_guard: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sprint_indoors: true,
            hotel_fast_travel: true,
            lobby_auto_prompt: true,
            map_blips: true,
            floor_settle_guard: true,
        }
    }
}

impl Config {
    /// Loads settings from `settings.toml` (`[mod]`), falling back to legacy `g.store()` values
    /// for `map_blips` and `lobby_auto_prompt` when upgrading from v0.2.x.
    pub fn load(g: &Game<'_>) -> Self {
        let s = g.settings();
        let store = g.store();
        let def = Self::default();

        let map_blips = s
            .get_bool(KEY_MAP_BLIPS)
            .or_else(|| store.get_bool(LEGACY_STORE_BLIPS))
            .unwrap_or(def.map_blips);
        let lobby_auto_prompt = s
            .get_bool(KEY_LOBBY_AUTO_PROMPT)
            .or_else(|| store.get_bool(LEGACY_STORE_PROMPTS))
            .unwrap_or(def.lobby_auto_prompt);

        Self {
            sprint_indoors: s.get_bool(KEY_SPRINT_INDOORS).unwrap_or(def.sprint_indoors),
            hotel_fast_travel: s
                .get_bool(KEY_HOTEL_FAST_TRAVEL)
                .unwrap_or(def.hotel_fast_travel),
            lobby_auto_prompt,
            map_blips,
            floor_settle_guard: s
                .get_bool(KEY_FLOOR_SETTLE_GUARD)
                .unwrap_or(def.floor_settle_guard),
        }
    }

    /// Persists all settings to `settings.toml` and mirrors legacy store flags for v0.2.x parity.
    pub fn save(self, g: &Game<'_>) -> Result<()> {
        let s = g.settings();
        s.set(KEY_SPRINT_INDOORS, self.sprint_indoors)?;
        s.set(KEY_HOTEL_FAST_TRAVEL, self.hotel_fast_travel)?;
        s.set(KEY_LOBBY_AUTO_PROMPT, self.lobby_auto_prompt)?;
        s.set(KEY_MAP_BLIPS, self.map_blips)?;
        s.set(KEY_FLOOR_SETTLE_GUARD, self.floor_settle_guard)?;
        s.save()?;

        let store = g.store();
        let _ = store.set(LEGACY_STORE_BLIPS, self.map_blips);
        let _ = store.set(LEGACY_STORE_PROMPTS, self.lobby_auto_prompt);
        Ok(())
    }

    /// Returns whether proximity `[E]` / D-Pad Right lobby & elevator warps should run.
    #[inline]
    pub const fn proximity_warps_active(self) -> bool {
        self.hotel_fast_travel && self.lobby_auto_prompt
    }
}

/// Parses standard CLI boolean arguments (`on`/`off`, `true`/`false`, `1`/`0`, `yes`/`no`).
pub fn parse_bool_arg(s: &str) -> Option<bool> {
    if s.eq_ignore_ascii_case("on")
        || s.eq_ignore_ascii_case("true")
        || s == "1"
        || s.eq_ignore_ascii_case("yes")
    {
        Some(true)
    } else if s.eq_ignore_ascii_case("off")
        || s.eq_ignore_ascii_case("false")
        || s == "0"
        || s.eq_ignore_ascii_case("no")
    {
        Some(false)
    } else {
        None
    }
}
