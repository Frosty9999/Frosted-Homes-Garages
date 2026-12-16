//! Safehouses: use the story safehouses, motels, enterable houses, and Chapter 4 Hotel (Suite 701)
//! as your own.
//!
//! Features:
//! - **Sprint Indoors** (ON by default): jog and sprint freely inside safehouses, hotels,
//!   apartments, and interiors without being forced into a slow walk.
//! - **Instant Hotel Lobby <-> Room Fast Travel** (ON by default): skip elevators and stairs
//!   between hotel/apartment lobbies and upstairs rooms — built-in for Chapter 4 Hotel (Suite 701
//!   <-> Ground Floor Lobby) plus linkable on any built-in or custom safehouse!
//! - **Sleep & Save**, **Wardrobe** (3 persistent outfit slots + live clothes editor), **Heal &
//!   Ammo Refill**, **Clear Interior NPCs**, **Map Blips**, and **Driveway Vehicle Persistence**.
//! - **Launcher Settings UI** (`viper_safehouses.ui.html`) synced with
//!   `mods/viper-safehouses/settings.toml`.
//!
//! Console commands: `safe_list`, `safe_sleep`, `safe_go name`, `safe_heal`, `safe_clear`,
//! `safe_suite`, `safe_lobby`, `safe_warp`, `safe_sprint [on|off]`, `safe_diag`.

#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

mod blips;
mod clothing;
mod config;
mod driveway;
mod fast_travel;
mod garage;
mod indoor;
mod indoor_sprint;
mod paint;
mod personal;
mod slots;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::appearance::{Item, Outfit};
use viper::button_prompt::{ButtonPrompt, PromptState};
use viper::menu::{Event, Menu, MenuHandler, Page, Row};
use viper::{Args, Blip, BlipType, Error, Flow, Game, Key, Mod, Model, PadButton, Player, Result, Vec3};

use config::Config;
use fast_travel::{
    LobbyRoomLink, PendingSettle, FLOOR_SETTLE_WINDOW_MS, HOTEL_ELEVATOR_B,
    HOTEL_LOBBY_ID, HOTEL_SUITE_701, HOTEL_SUITE_ID, WARP_COOLDOWN_MS,
};
use indoor_sprint::IndoorSprintState;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Interiors the game has for safehouses, motels and houses (interior position, not the door).
const BUILT_IN: &[(&str, &str, f32, f32, f32)] = &[
    (HOTEL_SUITE_ID, "Ch.4 Hotel - Suite 701", HOTEL_SUITE_701.x, HOTEL_SUITE_701.y, HOTEL_SUITE_701.z),
    (HOTEL_LOBBY_ID, "Ch.4 Hotel - Lobby", HOTEL_ELEVATOR_B.x, HOTEL_ELEVATOR_B.y, HOTEL_ELEVATOR_B.z),
    ("jason_house", "Jason's House", -2351.63, -5522.83, 8.42),
    ("watson_bay_1", "Watson Bay Safehouse", -2202.06, -5238.58, 3.50),
    ("watson_bay_2", "Watson Bay Safehouse (2)", -4582.70, -2945.79, 2.40),
    ("raul_houseboat", "Raul's Houseboat", -785.47, -1984.69, 1.31),
    ("kingfishers", "Kingfishers Stilt House", 79.04, -3049.01, 2.40),
    ("lake_view", "Lake View Cabin", -2019.21, 7045.94, 41.80),
    ("abandoned_cabin", "Abandoned Cabin", -4536.23, -2379.90, 2.92),
    ("winery_house", "Hillside Winery House", -3866.96, 5318.86, 56.51),
    ("ardler", "Ardler House", 1438.60, 2111.10, 5.00),
    ("calder", "Calder House", 1840.19, 347.09, 3.90),
    ("private_res", "Private Residence", -773.90, 1138.60, 3.10),
    ("house_ky34", "Residential House (Key Lento)", -2214.50, -5454.20, 3.60),
    ("house_ss42", "Residential House (Southside)", -1356.46, -726.73, 4.48),
    ("house_tw2", "Residential House (west coast)", -2799.80, -3328.70, 4.60),
    ("house_tw5", "Residential House (north)", -1419.20, 2989.10, 14.80),
    ("big_day", "Big Day Motel", -2787.20, 4519.99, 24.24),
    ("grayson", "Grayson Motel", -4238.50, 7337.77, 51.92),
    ("manatee", "Manatee Motel", -3018.10, -4118.74, 2.90),
    ("plaza_island", "Plaza Island Motel", -5151.67, -3125.22, 3.90),
    ("starlet", "Starlet Motel", -5338.86, 3504.67, 67.00),
    ("sunlite", "Sunlite Motel", 1914.70, 415.46, 7.72),
    ("sunrise", "Sunrise Motel", -947.42, -930.32, 3.20),
    ("velvet_palm", "Velvet Palm Motel", -1139.60, -971.80, 2.40),
];

const SLEEP_NEAR_HOUSE: f32 = 30.0;
const SLEEP_NEAR_BED: f32 = 3.0;
/// How near a claimed house the player has to be, inside an interior, for its safe zone to apply.
const SAFE_ZONE_RADIUS: f32 = 40.0;
const DRIVEWAY_NEAR: f32 = 60.0;
/// How long after summoning one car another may be summoned.
const SUMMON_COOLDOWN_MS: u64 = 3000;
const RESPAWN_RADIUS: f32 = 120.0;
const LEAVE_RADIUS: f32 = 250.0;
const CLEAR_NPC_RADIUS: f32 = 25.0;
const CLEAR_NPC_MAX_DZ: f32 = 4.0;
const SLEEP_HOURS: u32 = 8;
/// The prompt name (its action) for the contextual lobby <-> room warp.
const PROMPT_LOBBY_WARP: &str = "lobby_warp";

const PAGE_MAIN: u32 = 1;
const PAGE_HOUSE: u32 = 2;
const PAGE_WARDROBE: u32 = 3;
const PAGE_CLOTHES: u32 = 4;
const PAGE_HOTEL_TRAVEL: u32 = 5;
const PAGE_GARAGE: u32 = 6;
const PAGE_TRAVEL: u32 = 7;

// Main page rows before the house list.
const ROW_SLEEP: usize = 0;
const ROW_WARDROBE: usize = 1;
const ROW_HEAL: usize = 2;
const ROW_CLEAR_NPCS: usize = 3;
const ROW_WAYPOINT: usize = 4;
const ROW_INSTANT_WARP: usize = 5;
const ROW_HOTEL_TRAVEL: usize = 6;
const ROW_SPRINT_INDOORS: usize = 7;
const ROW_HOTEL_FT_TOGGLE: usize = 8;
const ROW_PROMPTS: usize = 9;
const ROW_BLIPS: usize = 10;
const ROW_PARK: usize = 11;
const ROW_BED: usize = 12;
const ROW_ADD: usize = 13;
const ROW_LOG: usize = 14;
const ROW_TRAVEL: usize = 15;
const ROW_PERSONAL: usize = 16;
const ROW_HOUSES: usize = 17;

// House page rows.
const H_CLAIM: usize = 0;
const H_GO: usize = 1;
const H_WAYPOINT: usize = 2;
const H_NOTE: usize = 3;
const H_ICON: usize = 4;
const H_GARAGE: usize = 5;
const H_SET_LOBBY: usize = 6;
const H_CLEAR_LOBBY: usize = 7;
const H_CLEAR_BED: usize = 8;
const H_SAFE: usize = 9;
const H_REMOVE: usize = 10;

// Hotel & Lobby Fast Travel subpage rows.
const HT_CH4_SUITE: usize = 0;
const HT_CH4_LOBBY: usize = 1;
const HT_LINK_NEAREST: usize = 2;
const HT_CUSTOM_START: usize = 3;

// Wardrobe page rows.
const W_CLOTHES: usize = 0;
const W_SAVE_1: usize = 1;
const W_WEAR_1: usize = 2;
const W_SAVE_2: usize = 3;
const W_WEAR_2: usize = 4;
const W_SAVE_3: usize = 5;
const W_WEAR_3: usize = 6;

#[derive(Clone)]
struct House {
    id: String,
    name: String,
    at: Vec3,
    custom: bool,
}

struct State {
    cfg: Config,
    sprint: IndoorSprintState,
    /// Houses shown on the main page, in row order (nearest first when the page was built).
    listed: Vec<House>,
    /// Claimed houses shown on the Travel page, in row order (nearest first when the page was built).
    listed_travel: Vec<House>,
    /// Custom lobby<->room links shown on the Hotel Fast Travel page.
    listed_links: Vec<LobbyRoomLink>,
    /// The house whose page is open.
    open: Option<House>,
    /// The cars listed when the garage page was built.
    listed_cars: Vec<garage::Car>,
    /// Blips on the map for the houses, with the area blip of each house's lot.
    blips: Vec<HouseBlip>,
    /// Cars this mod put back for a house, so they can be taken away again on leaving, with the
    /// blip that follows each one.
    spawned_cars: Vec<(String, viper::ScriptHandle, Option<viper::Blip>)>,
    /// Houses whose cars have already been put back this visit (so they are not respawned).
    visited: Vec<(String, bool)>,
    /// Timestamp (ms) of the last car summoned from a garage.
    last_summon_ms: u64,
    /// Whether the Safehouses menu is currently open.
    menu_open: bool,
    /// Cached lobby <-> room links: the 30 ms tick reads them, and rebuilding them from the store
    /// every tick meant a `format!` and a `String` per house, 33 times a second.
    links: Option<Rc<Vec<LobbyRoomLink>>>,
    /// Set whenever a house or a lobby link changes, so the cache is rebuilt once on the next read.
    links_dirty: bool,
    /// Timestamp (ms) of the last proximity warp to prevent bounce-back.
    last_warp_ms: u64,
    /// Active post-warp interior floor settle guard.
    pending_settle: Option<PendingSettle>,
    /// Snapshot of what the player wore when opening the Clothes subpage.
    wardrobe_before: Option<Outfit>,
    /// The Clothes page's rows: `None` for a slot heading or the restore row, the piece otherwise.
    wardrobe_rows: Vec<Option<clothing::Piece>>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            cfg: Config::default(),
            sprint: IndoorSprintState::default(),
            listed: Vec::new(),
            listed_travel: Vec::new(),
            listed_links: Vec::new(),
            open: None,
            listed_cars: Vec::new(),
            blips: Vec::new(),
            spawned_cars: Vec::new(),
            visited: Vec::new(),
            last_summon_ms: 0,
            menu_open: false,
            links: None,
            links_dirty: true,
            last_warp_ms: 0,
            pending_settle: None,
            wardrobe_before: None,
            wardrobe_rows: Vec::new(),
        }
    }
}

type Shared = Rc<RefCell<State>>;

#[cfg(not(test))]
viper::register!(register);

fn register(m: &mut Mod) {
    m.author("VIper").description(
        "Claim safehouses, motels, houses & Ch.4 Hotel Suite 701: sprint indoors, instant lobby <-> room fast travel, sleep & save, wardrobe, heal/refill, NPC clearing, driveway garages, and a personal 10-slot VIper Garage (Driveway & Garage faces)",
    );
    let state: Shared = Rc::new(RefCell::new(State::default()));

    let s = state.clone();
    m.on_start(move |g| {
        let added = import_file(g);
        let cfg = Config::load(g);
        {
            let mut st = s.borrow_mut();
            st.cfg = cfg;
            indoor_sprint::init(&mut st.sprint, cfg.sprint_indoors);
        }
        let st_snap = s.borrow().sprint;
        viper::log!(
            "safehouses: v{} ready ({} house(s), {} claimed{}, sprint_indoors={}, sprint_sig={}, sprint_hook={}, sprint_shared={}, hotel_ft={}, prompts={})",
            VERSION,
            houses(g).len(),
            houses(g).iter().filter(|h| owned(g, &h.id)).count(),
            if added > 0 { format!(", {added} added from houses.txt") } else { String::new() },
            cfg.sprint_indoors,
            st_snap.sig_ok,
            st_snap.hook_owned,
            st_snap.hook_shared_with_other_mod,
            cfg.hotel_fast_travel,
            cfg.lobby_auto_prompt,
        );
        refresh_blips(g, &s);

        let s_drive = s.clone();
        g.every(2000, move |g| {
            garage_tick(g, &s_drive);
            Ok(Flow::Continue)
        });

        let s_tick = s.clone();
        g.every(30, move |g| {
            fast_tick(g, &s_tick);
            Ok(Flow::Continue)
        });

        Ok(())
    });

    let s = state.clone();
    let pg_unload = pg.clone();
    m.on_unload(move |g| {
        personal::cleanup(g, &pg_unload);
        clear_blips(g, &s);
        g.withdraw_prompt(PROMPT_LOBBY_WARP);
        let mut st = s.borrow_mut();
        indoor_sprint::shutdown(&mut st.sprint);
        st.pending_settle = None;
        if let Some(o) = st.wardrobe_before.take() {
            o.release(g);
        }
        st.wardrobe_rows.clear();
        Ok(())
    });

    let s_interact = state.clone();
    m.button_prompt(
        ButtonPrompt::new(PROMPT_LOBBY_WARP, PadButton::Right, Key::E).priority(60),
        move |g| {
            if g.offer_prompt(PROMPT_LOBBY_WARP, "Fast travel")? == PromptState::Taken {
                return Ok(());
            }
            try_proximity_warp(g, &s_interact, "prompt");
            Ok(())
        },
    );

    // Optional rebindable hotkeys (unbound by default so they never collide with other mods).
    {
        let s_warp = state.clone();
        m.unbound_action("hotel_lobby_room_warp", move |g| {
            trigger_contextual_warp(g, &s_warp, "hotkey")
        });
    }
    {
        let s_sprint = state.clone();
        m.unbound_action("toggle_sprint_indoors", move |g| {
            let next = !s_sprint.borrow().cfg.sprint_indoors;
            set_sprint_indoors(g, &s_sprint, next)?;
            g.notify(if next {
                "Safehouses: Sprint Indoors ON"
            } else {
                "Safehouses: Sprint Indoors OFF (vanilla indoor walk)"
            })
        });
    }

    // The standardized mod menu: the launcher assigns the player a free F5-F12 key for it.
    let pg: personal::Shared = Rc::new(RefCell::new(personal::State::default()));
    m.mod_menu(SafeMenu { state: state.clone(), pg: pg.clone() });

    // Read-only lookup for other mods (e.g. VIper Garage's Driveway face): the nearest
    // claimed safehouse to the player, as (name, position). It never changes any store key.
    m.export(
        "nearest_claimed",
        "name and position of the nearest claimed safehouse to the player",
        |g, _| {
            let here = g.player()?.position()?;
            let chosen = houses(g)
                .into_iter()
                .filter(|h| owned(g, &h.id))
                .min_by(|a, b| {
                    a.at.distance(here)
                        .partial_cmp(&b.at.distance(here))
                        .unwrap_or(core::cmp::Ordering::Equal)
                })
                .ok_or(Error::NotFound)?;
            Ok(Args::new().with(chosen.name).with(chosen.at))
        },
    );

    m.command("safe_list", "the houses and which are claimed", |g, _| {
        let list: Vec<String> = houses(g)
            .into_iter()
            .map(|h| format!("{}{}", h.name, if owned(g, &h.id) { " (claimed)" } else { "" }))
            .collect();
        Ok(Args::new().with(list.join(", ")))
    });
    m.command("safe_sleep", "sleep & save at a claimed house nearby", |g, _| {
        sleep(g)?;
        Ok(Args::new().with("slept"))
    });
    m.command("safe_heal", "heal to full health and refill all weapon ammo", |g, _| {
        heal_and_refill(g)?;
        Ok(Args::new().with("healed"))
    });
    m.command("safe_clear", "clear interior NPCs on your floor", |g, _| {
        let n = clear_interior_npcs(g)?;
        Ok(Args::new().with(format!("cleared {n} NPCs")))
    });
    {
        let s_suite = state.clone();
        m.command("safe_suite", "warp inside Ch.4 Hotel Suite 701", move |g, _| {
            warp_player(g, &s_suite, HOTEL_SUITE_701, "Warped to Ch.4 Hotel - Suite 701", "safe_suite")?;
            Ok(Args::new().with("at Ch.4 Hotel - Suite 701"))
        });
    }
    {
        let s_lobby = state.clone();
        m.command("safe_lobby", "instant-warp to Ch.4 Hotel Lobby", move |g, _| {
            warp_player(g, &s_lobby, HOTEL_ELEVATOR_B, "Warped down to Ch.4 Hotel - Lobby", "safe_lobby")?;
            Ok(Args::new().with("at Ch.4 Hotel - Lobby"))
        });
    }
    {
        let s_warp = state.clone();
        m.command("safe_warp", "instant contextual Lobby <-> Room fast travel", move |g, _| {
            trigger_contextual_warp(g, &s_warp, "safe_warp")?;
            Ok(Args::new().with("warped"))
        });
    }
    {
        let s_sprint = state.clone();
        m.command("safe_sprint", "toggle or set Sprint Indoors (on|off)", move |g, a| {
            let next = a
                .str(0)
                .and_then(config::parse_bool_arg)
                .unwrap_or_else(|| !s_sprint.borrow().cfg.sprint_indoors);
            set_sprint_indoors(g, &s_sprint, next)?;
            let st = s_sprint.borrow().sprint;
            Ok(Args::new().with(format!(
                "sprint_indoors={} hook_owned={} bypass_hits={} ticks_lifted={}",
                next,
                st.hook_owned,
                indoor_sprint::hook_bypass_count(),
                st.ticks_lifted
            )))
        });
    }
    {
        let s_go = state.clone();
        m.command("safe_go", "name: teleport to a house", move |g, a| {
            let want = a.str(0).ok_or(Error::InvalidArgument("safe_go name"))?.to_lowercase();
            let h = houses(g)
                .into_iter()
                .find(|h| h.id == want || h.name.to_lowercase().contains(&want))
                .ok_or(Error::NotFound)?;
            warp_player(g, &s_go, h.at, &format!("At {}", h.name), "safe_go")?;
            Ok(Args::new().with(format!("at {}", h.name)))
        });
    }
    m.command("safe_wp", "set a waypoint on the nearest claimed safehouse (or name one)", |g, a| {
        let name = waypoint_to_claimed(g, a.str(0).map(|w| w.to_lowercase()))?;
        Ok(Args::new().with(format!("waypoint at {name}")))
    });
    m.command("safe_diag", "log the game addresses the mod patches and the bytes found there", |g, _| {
        indoor_sprint::log_layout();
        if let Ok(at) = g.player().and_then(|p| p.position()) {
            viper::log!("safehouses: diag from ({:.2}, {:.2}, {:.2})", at.x, at.y, at.z);
        }
        Ok(Args::new().with("layout written to viper.log"))
    });
}

// ---- data ------------------------------------------------------------------------------------

fn houses(g: &Game) -> Vec<House> {
    let mut out: Vec<House> = BUILT_IN
        .iter()
        .map(|&(id, name, x, y, z)| House {
            id: id.to_string(),
            name: name.to_string(),
            at: Vec3::new(x, y, z),
            custom: false,
        })
        .collect();
    for (id, v) in g.store().with_prefix("house.") {
        let mut w = v.splitn(4, ' ');
        let (Some(x), Some(y), Some(z)) = (w.next(), w.next(), w.next()) else { continue };
        let (Ok(x), Ok(y), Ok(z)) = (x.parse::<f32>(), y.parse::<f32>(), z.parse::<f32>()) else { continue };
        let name = w.next().unwrap_or(&id).to_string();
        out.push(House { id, name, at: Vec3::new(x, y, z), custom: true });
    }
    out
}

fn custom_lobby_links(g: &Game) -> Vec<LobbyRoomLink> {
    let mut links = Vec::new();
    for h in houses(g) {
        if h.id == HOTEL_SUITE_ID || h.id == HOTEL_LOBBY_ID {
            continue;
        }
        if let Some(lobby) = fast_travel::custom_lobby(g, &h.id) {
            links.push(LobbyRoomLink {
                house_id: h.id,
                building_name: h.name,
                lobby,
                room: h.at,
            });
        }
    }
    links
}

/// The lobby <-> room links, rebuilt from the store only after something changed them.
///
/// `fast_tick` reads them 33 times a second; building them walks every house and formats a store
/// key per house, so the tick shares one cached copy and cloning the `Rc` costs nothing.
fn lobby_links(g: &Game, s: &Shared) -> Rc<Vec<LobbyRoomLink>> {
    let mut st = s.borrow_mut();
    if st.links_dirty || st.links.is_none() {
        st.links = Some(Rc::new(custom_lobby_links(g)));
        st.links_dirty = false;
    }
    st.links.clone().unwrap_or_default()
}

/// Marks the cached lobby links stale: call it after adding, claiming or removing a house, or
/// after linking or forgetting a lobby entrance.
fn links_changed(s: &Shared) {
    s.borrow_mut().links_dirty = true;
}

/// The house page's note row's right-hand side: the note itself, or a hint when there is none.
fn note_detail(g: &Game, id: &str) -> String {
    note(g, id).unwrap_or_else(|| String::from("none"))
}

/// Moves a house to the next map icon in the list: the plain marker first, then each icon the game
/// defines, and round again. Returns the key it settled on (`None` for the plain marker).
fn cycle_icon(g: &Game, id: &str) -> Result<Option<String>> {
    let icons = house_icons(g);
    let current = blip_name(g, id);
    let position = current
        .as_deref()
        .and_then(|key| icons.iter().position(|i| i.key == key));
    let next = match position {
        // A chosen icon that the game (or a later build) no longer has starts the cycle over.
        Some(index) if index + 1 < icons.len() => Some(index + 1),
        Some(_) => None,
        None if icons.is_empty() => None,
        None => Some(0),
    };
    match next {
        Some(index) => {
            let key = icons[index].key;
            g.store().set(&format!("blip.{id}"), key)?;
            Ok(Some(key.to_string()))
        }
        None => {
            g.store().remove(&format!("blip.{id}"));
            Ok(None)
        }
    }
}

fn owned(g: &Game, id: &str) -> bool {
    g.store().get_bool(&format!("owned.{id}")).unwrap_or(id == HOTEL_SUITE_ID)
}

fn bed(g: &Game, id: &str) -> Option<Vec3> {
    g.store().get_vec3(&format!("bed.{id}"))
}

/// Whether a house's safe zone is on: the player's wanted level is cleared while they are inside.
fn safe_zone(g: &Game, id: &str) -> bool {
    g.store().get_bool(&format!("safe.{id}")).unwrap_or(false)
}

/// The player's own note for a house ("north safehouse, has garage").
fn note(g: &Game, id: &str) -> Option<String> {
    g.store()
        .get(&format!("note.{id}"))
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
}

fn set_note(g: &Game, id: &str, text: &str) -> Result<()> {
    let text = text.trim();
    if text.is_empty() {
        g.store().remove(&format!("note.{id}"));
        Ok(())
    } else {
        g.store().set(&format!("note.{id}"), text)
    }
}

/// The map blip type chosen for a house, as the key it was picked by.
fn blip_name(g: &Game, id: &str) -> Option<String> {
    g.store().get(&format!("blip.{id}")).filter(|n| !n.is_empty())
}

/// A map icon a house can be given: an entry of the game's blip table, used either as the blip's
/// own type (its icon) or as a style layered over the plain marker (its colour or flashing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HouseIcon {
    /// The key stored with the house (`"CAR"`, `"RED"`, ...).
    key: &'static str,
    /// What the player sees in the menu.
    label: &'static str,
    kind: BlipType,
    /// `true` for a style layered over the marker, `false` for a blip type of its own.
    layered: bool,
}

/// The icons offered for a house: the entries of the game's blip table whose names this mod knows.
///
/// A blip table entry is the hash of its `BLIP_STYLE_...` name, and the framework exposes the
/// hashes without those names, so the menu offers the entries the crate itself names, and only
/// those the game actually defines.
const HOUSE_ICONS: &[HouseIcon] = &[
    HouseIcon { key: "LOCATION", label: "Location", kind: BlipType::LOCATION, layered: false },
    HouseIcon { key: "WAYPOINT", label: "Waypoint", kind: BlipType::WAYPOINT, layered: false },
    HouseIcon { key: "OBJECTIVE", label: "Objective", kind: BlipType::OBJECTIVE, layered: false },
    HouseIcon { key: "CAR", label: "Car", kind: BlipType::CAR, layered: false },
    HouseIcon { key: "FRIENDLY", label: "Friendly (green)", kind: BlipType::FRIENDLY, layered: true },
    HouseIcon { key: "ENEMY", label: "Enemy (red)", kind: BlipType::ENEMY, layered: true },
    HouseIcon { key: "NEUTRAL", label: "Neutral", kind: BlipType::NEUTRAL, layered: true },
    HouseIcon { key: "FLASH", label: "Flashing", kind: BlipType::FLASH, layered: true },
    HouseIcon { key: "RED", label: "Red", kind: BlipType::RED, layered: true },
    HouseIcon { key: "GREEN", label: "Green", kind: BlipType::GREEN, layered: true },
    HouseIcon { key: "BLUE", label: "Blue", kind: BlipType::BLUE, layered: true },
    HouseIcon { key: "YELLOW", label: "Yellow", kind: BlipType::YELLOW, layered: true },
    HouseIcon { key: "PINK", label: "Pink", kind: BlipType::PINK, layered: true },
];

/// The icons this game defines, in menu order.
fn house_icons(g: &Game) -> Vec<HouseIcon> {
    let have = g.blip_types();
    HOUSE_ICONS.iter().copied().filter(|i| have.contains(&i.kind)).collect()
}

/// The icon chosen for a house, when it is one the game has.
fn house_icon(g: &Game, id: &str) -> Option<HouseIcon> {
    let key = blip_name(g, id)?;
    house_icons(g).into_iter().find(|i| i.key == key)
}

/// The icon a house's menu row shows.
fn icon_label(g: &Game, id: &str) -> String {
    house_icon(g, id).map_or_else(|| String::from("default"), |i| i.label.to_string())
}

fn nearest_owned(g: &Game, at: Vec3, radius: f32) -> Option<House> {
    nearest(g, at, radius, true)
}

fn nearest(g: &Game, at: Vec3, radius: f32, only_owned: bool) -> Option<House> {
    houses(g)
        .into_iter()
        .filter(|h| !only_owned || owned(g, &h.id))
        .map(|h| (h.at.distance(at), h))
        .filter(|(d, _)| *d <= radius)
        .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(core::cmp::Ordering::Equal))
        .map(|(_, h)| h)
}

fn slug(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "house".to_string() } else { s }
}

fn add_custom(g: &Game, name: &str, at: Vec3) -> Result<String> {
    let base = format!("custom_{}", slug(name));
    let have = houses(g);
    let id = (1..)
        .map(|i| if i == 1 { base.clone() } else { format!("{base}_{i}") })
        .find(|id| !have.iter().any(|h| &h.id == id))
        .unwrap_or(base);
    g.store().set(&format!("house.{id}"), format!("{:.2} {:.2} {:.2} {}", at.x, at.y, at.z, name))?;
    Ok(id)
}

/// Adds the houses in `houses.txt` (`name x y z`, name without spaces or with `_`) not known yet.
fn import_file(g: &Game) -> usize {
    let Ok(text) = g.read_mod_text("houses.txt") else { return 0 };
    let mut known = houses(g);
    let mut added = 0;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        if w.len() < 4 {
            continue;
        }
        let n = w.len();
        let (Ok(x), Ok(y), Ok(z)) = (w[n - 3].parse::<f32>(), w[n - 2].parse::<f32>(), w[n - 1].parse::<f32>()) else { continue };
        let name = w[..n - 3].join(" ").replace('_', " ");
        let at = Vec3::new(x, y, z);
        if known.iter().any(|h| h.at.distance(at) < 5.0) {
            continue;
        }
        if add_custom(g, &name, at).is_ok() {
            // Remember it at once: two identical lines in houses.txt used to add the house twice.
            known.push(House { id: String::new(), name, at, custom: true });
            added += 1;
        }
    }
    added
}

// ---- settings helpers ------------------------------------------------------------------------

fn set_sprint_indoors(g: &Game, s: &Shared, on: bool) -> Result<()> {
    let cfg = {
        let mut st = s.borrow_mut();
        st.cfg.sprint_indoors = on;
        indoor_sprint::set_enabled(on, &mut st.sprint);
        st.cfg
    };
    let _ = cfg.save(g);
    viper::log!(
        "safehouses: sprint_indoors={} (hook_owned={}, bypass_hits={}, ticks_lifted={})",
        on,
        s.borrow().sprint.hook_owned,
        indoor_sprint::hook_bypass_count(),
        s.borrow().sprint.ticks_lifted,
    );
    Ok(())
}

// ---- wardrobe persistence --------------------------------------------------------------------

fn outfit_slot_items(g: &Game, slot: u8) -> Vec<Item> {
    let Some(raw) = g.store().get(&format!("outfit.slot{slot}")) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    for entry in raw.split(',').filter(|s| !s.is_empty()) {
        let Some((h, v)) = entry.split_once(':') else { continue };
        let (Ok(hash), Ok(variant)) = (u32::from_str_radix(h, 16), u32::from_str_radix(v, 16)) else {
            continue;
        };
        items.push(Item { hash, variant });
    }
    items
}

fn save_outfit_slot(g: &Game, slot: u8) -> Result<()> {
    let me = g.player()?;
    let o = Outfit::of(g, &me)?;
    let items = o.items(g);
    o.release(g);
    if items.is_empty() {
        return Err(Error::Refused("no outfit items found on player"));
    }
    let encoded: Vec<String> = items.iter().map(|i| format!("{:x}:{:x}", i.hash, i.variant)).collect();
    g.store().set(&format!("outfit.slot{slot}"), encoded.join(","))?;
    viper::log!("safehouses: saved outfit slot {slot} ({} items)", items.len());
    g.notify(&format!("Saved outfit to Wardrobe Slot {slot} ({} items)", items.len()))
}

fn wear_outfit_slot(g: &Game, slot: u8) -> Result<()> {
    let items = outfit_slot_items(g, slot);
    if items.is_empty() {
        return g.notify(&format!("Wardrobe Slot {slot} is empty (save an outfit first)"));
    }
    let me = g.player()?;
    let o = Outfit::new(g)?;
    for item in items {
        let _ = o.add(g, item);
    }
    if o.items(g).is_empty() {
        o.release(g);
        return Err(Error::Refused("saved outfit items don't fit this character"));
    }
    let msg = format!("Wearing Wardrobe Slot {slot}");
    let res = o.apply(g, &me, move |g, r| {
        o.release(g);
        match r {
            Ok(()) => g.notify(&msg),
            Err(e) => g.notify(&format!("Wardrobe error: {e}")),
        }
    });
    if res.is_err() {
        o.release(g);
    }
    res
}

// ---- actions -----------------------------------------------------------------------------------

/// Sets a map waypoint on a claimed safehouse (the nearest one, or the first whose name matches
/// `by_name`) and returns the name it chose, for the command's result and the notification.
fn waypoint_to_claimed(g: &Game, by_name: Option<String>) -> Result<String> {
    let here = g.player()?.position()?;
    let claimed: Vec<House> = houses(g).into_iter().filter(|h| owned(g, &h.id)).collect();
    let chosen = match by_name {
        Some(want) => claimed
            .into_iter()
            .find(|h| h.id == want || h.name.to_lowercase().contains(&want))
            .ok_or(Error::NotFound)?,
        None => claimed
            .into_iter()
            .min_by(|a, b| a.at.distance(here).partial_cmp(&b.at.distance(here)).unwrap_or(core::cmp::Ordering::Equal))
            .ok_or(Error::Refused("no claimed safehouse yet (claim one in the menu)"))?,
    };
    g.set_waypoint(chosen.at)?;
    let away = chosen.at.distance(here);
    g.notify(&format!("Waypoint: {} ({:.0} m)", chosen.name, away))?;
    viper::log!(
        "safehouses: waypoint set to {} ({:.2}, {:.2}, {:.2}), {:.0} m away",
        chosen.name,
        chosen.at.x,
        chosen.at.y,
        chosen.at.z,
        away
    );
    Ok(chosen.name)
}

/// The menu row's waypoint: the nearest claimed house, telling the player when there is none.
fn waypoint_to_nearest_claimed(g: &Game) -> Result<()> {
    waypoint_to_claimed(g, None).map(|_| ())
}

fn sleep(g: &Game) -> Result<()> {
    let me = g.player()?;
    if me.vehicle()?.is_some() {
        return Err(Error::Refused("get out of the vehicle to sleep"));
    }
    let here = me.position()?;
    let house = nearest_owned(g, here, SLEEP_NEAR_HOUSE)
        .or_else(|| {
            houses(g)
                .into_iter()
                .find(|h| owned(g, &h.id) && bed(g, &h.id).is_some_and(|b| b.distance(here) <= SLEEP_NEAR_BED))
        })
        .ok_or(Error::Refused("no claimed safehouse here (claim one in the menu)"))?;
    let (h, m) = g.clock();
    // advance_clock rolls the date over at midnight, so a night's sleep lands on the next morning.
    g.advance_clock(SLEEP_HOURS, 0, 0)?;
    let _ = me.heal();
    let saved = viper::stats::autosave(g);
    viper::log!(
        "safehouses: slept at {} ({h:02}:{m:02} -> {:02}:{m:02}), save {}",
        house.name,
        (h + SLEEP_HOURS) % 24,
        if saved.is_ok() { "started" } else { "refused" }
    );
    g.notify(&match saved {
        Ok(()) => format!("Slept at {}. Game saved.", house.name),
        Err(_) => format!("Slept at {}. The game can't save right now.", house.name),
    })
}

fn heal_and_refill(g: &Game) -> Result<()> {
    let me = g.player()?;
    let _ = me.heal();
    let mut refilled = 0u32;
    for w in g.weapons() {
        let w = w.weapon;
        if w == viper::weapons::HANDS || me.has_weapon(w) != Ok(true) {
            continue;
        }
        if let (Ok(max), Ok(Some(_))) = (me.max_ammo(w), me.ammo_type(w)) {
            if me.set_ammo(w, max).is_ok() {
                refilled += 1;
            }
        }
    }
    if let Ok(Some(w)) = me.weapon_in_hand() {
        let _ = me.fill_clip(w);
    }
    viper::log!("safehouses: healed player & refilled {refilled} weapon(s)");
    g.notify(&format!("Healed & refilled {refilled} weapon(s)"))
}

fn clear_interior_npcs(g: &Game) -> Result<u32> {
    let me = g.player()?;
    let here = me.position()?;
    if me.interior().ok().flatten().is_none() {
        return Err(Error::Refused("stand inside the safehouse to clear its interior NPCs"));
    }
    let mut removed = 0u32;
    for ped in g.nearby_peds(CLEAR_NPC_RADIUS)? {
        let Ok(pos) = ped.position() else { continue };
        if (pos.z - here.z).abs() > CLEAR_NPC_MAX_DZ {
            continue;
        }
        // Only people inside an interior: a claimed house on a street must not empty the sidewalk.
        if ped.interior().ok().flatten().is_none() {
            continue;
        }
        if ped.delete().is_ok() {
            removed += 1;
        }
    }
    viper::log!("safehouses: cleared {removed} interior NPC(s)");
    let _ = g.notify(&if removed == 0 {
        "No interior NPCs nearby".to_string()
    } else {
        format!("Cleared {removed} interior NPC(s)")
    });
    Ok(removed)
}

/// Keeps the car the player is in for a claimed house, under `name`.
///
/// Parking the same car again updates its record instead of adding a second one, and two cars
/// given the same name get separate records and separate spaces, so nothing is overwritten.
fn park_car(g: &Game, house: &House, name: &str) -> Result<()> {
    let me = g.player()?;
    let vehicle = me.vehicle()?.ok_or(Error::Refused("get in the car you want to keep first"))?;
    let kept = garage::cars(g, &house.id);
    let model = vehicle.model()?.hash();
    let at = vehicle.position()?;
    let (id, space) = match garage::same_car(&kept, model, at) {
        // The very same car, parked again: keep its record and its space, take the new name.
        Some(existing) => (existing.id.clone(), existing.space),
        None => {
            let Some(space) = garage::free_space(&kept) else {
                return Err(Error::Refused("this lot is full (16 spaces): forget a car first"));
            };
            (garage::unique_id(&kept, name), space)
        }
    };
    let car = garage::capture(&vehicle, name, &id, space)?;
    garage::save(g, &house.id, &car)?;
    viper::log!(
        "safehouses: kept {} for {} in space {}, model {:#x}, {} item(s)",
        car.name,
        house.name,
        car.space + 1,
        car.model,
        car.items.len()
    );
    g.notify(&format!("{} kept at {} (space {})", car.name, house.name, car.space + 1))
}

/// Keeps the car the player is in for the nearest claimed house, asking for its name.
fn park_here(g: &Game) -> Result<()> {
    let me = g.player()?;
    let car = me.vehicle()?.ok_or(Error::Refused("get in the car you want to keep first"))?;
    let at = car.position()?;
    let house = nearest_owned(g, at, DRIVEWAY_NEAR).ok_or(Error::Refused("no claimed safehouse within 60 m"))?;
    let suggested = garage::model_name(g, car.model()?.hash()).unwrap_or_else(|| String::from("My car"));
    g.ask_text("Name this car", &suggested, move |g, answer| {
        let Some(name) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) else { return Ok(()) };
        park_car(g, &house, &name)
    })
}

/// Brings a kept car to the player.
fn summon_car(g: &Game, s: &Shared, house: &House, car: &garage::Car) -> Result<()> {
    let me = g.player()?;
    if me.vehicle()?.is_some() {
        return Err(Error::Refused("get out of the vehicle to summon a car"));
    }
    let now = g.now_ms();
    if now.saturating_sub(s.borrow().last_summon_ms) < SUMMON_COOLDOWN_MS {
        return Err(Error::Refused("wait a moment before summoning again"));
    }
    let at = me.ahead(5.0)?;
    let spawned = g.spawn_vehicle(Model::from_hash(car.model), at, me.heading()?)?;
    garage::apply_look(&spawned, car);
    if let Ok(handle) = spawned.entity().handle() {
        garage::reapply_look(g, handle, car.clone());
    }
    s.borrow_mut().last_summon_ms = now;
    viper::log!("safehouses: summoned {} from {} to ({:.2}, {:.2}, {:.2})", car.name, house.name, at.x, at.y, at.z);
    g.notify(&format!("{} brought over", car.name))
}

fn record_bed(g: &Game) -> Result<()> {
    let at = g.player()?.position()?;
    let house = nearest_owned(g, at, DRIVEWAY_NEAR).ok_or(Error::Refused("no claimed safehouse within 60 m"))?;
    g.store().set_vec3(&format!("bed.{}", house.id), at)?;
    viper::log!("safehouses: bed for {} at ({:.2}, {:.2}, {:.2})", house.name, at.x, at.y, at.z);
    g.notify(&format!("Bed recorded for {}", house.name))
}

fn link_lobby_for_nearest(g: &Game) -> Result<()> {
    let at = g.player()?.position()?;
    let house = nearest(g, at, 120.0, false)
        .filter(|h| h.id != HOTEL_SUITE_ID && h.id != HOTEL_LOBBY_ID)
        .ok_or(Error::Refused("no safehouse within 120 m to link a lobby entrance"))?;
    fast_travel::set_custom_lobby(g, &house.id, at)?;
    viper::log!(
        "safehouses: linked lobby for {} ({}) at ({:.2}, {:.2}, {:.2})",
        house.name,
        house.id,
        at.x,
        at.y,
        at.z
    );
    g.notify(&format!("Linked lobby entrance for {}", house.name))
}

fn log_coordinates(g: &Game) -> Result<()> {
    viper::log!("safehouses: ---- houses.txt (custom houses) ----");
    for h in houses(g).iter().filter(|h| h.custom) {
        viper::log!("{} {:.2} {:.2} {:.2}", h.name.replace(' ', "_"), h.at.x, h.at.y, h.at.z);
    }
    viper::log!("safehouses: ---- beds, lobbies and garages ----");
    for h in houses(g) {
        if let Some(b) = bed(g, &h.id) {
            viper::log!("bed {} {:.2} {:.2} {:.2}", h.name.replace(' ', "_"), b.x, b.y, b.z);
        }
        if let Some(l) = fast_travel::custom_lobby(g, &h.id) {
            viper::log!("lobby {} {:.2} {:.2} {:.2}", h.name.replace(' ', "_"), l.x, l.y, l.z);
        }
        for c in garage::cars(g, &h.id) {
            viper::log!(
                "car {} {} {:.2} {:.2} {:.2} heading {:.3}",
                h.name.replace(' ', "_"),
                c.name.replace(' ', "_"),
                c.at.x,
                c.at.y,
                c.at.z,
                c.heading
            );
        }
    }
    if let Ok(at) = g.player().and_then(|p| p.position()) {
        viper::log!("safehouses: you are at {:.2} {:.2} {:.2}", at.x, at.y, at.z);
    }
    g.notify("Coordinates written to viper.log")
}

// ---- instant lobby <-> room warps & indoor sprint 30 ms tick ---------------------------------

fn warp_player(g: &Game, s: &Shared, dst: Vec3, msg: &str, trigger: &str) -> Result<()> {
    let me = g.player()?;
    let from = me.position().unwrap_or(dst);
    g.withdraw_prompt(PROMPT_LOBBY_WARP);
    me.teleport(dst)?;
    let now = g.now_ms();
    {
        let mut st = s.borrow_mut();
        st.last_warp_ms = now;
        if st.cfg.floor_settle_guard {
            st.pending_settle = Some(PendingSettle {
                target: dst,
                until_ms: now.saturating_add(FLOOR_SETTLE_WINDOW_MS),
                rescues: 0,
            });
        }
    }
    viper::log!(
        "safehouses: warp via {} ({:.2}, {:.2}, {:.2}) -> ({:.2}, {:.2}, {:.2}): {}",
        trigger,
        from.x,
        from.y,
        from.z,
        dst.x,
        dst.y,
        dst.z,
        msg,
    );
    let _ = g.notify(msg);
    Ok(())
}

fn trigger_contextual_warp(g: &Game, s: &Shared, trigger: &str) -> Result<()> {
    if !s.borrow().cfg.hotel_fast_travel {
        return g.notify("Hotel Lobby <-> Room Fast Travel is OFF (enable in Safehouses menu)");
    }
    let me = g.player()?;
    if me.vehicle()?.is_some() {
        return g.notify("Exit your vehicle to use Lobby <-> Room Fast Travel");
    }
    let here = me.position().ok();
    let links = lobby_links(g, s);
    let warp = fast_travel::resolve_contextual_warp(here, &links);
    warp_player(g, s, warp.destination, &warp.arrived_msg, trigger)
}

fn try_proximity_warp(g: &Game, s: &Shared, trigger: &str) {
    {
        let st = s.borrow();
        if !st.cfg.proximity_warps_active() || st.menu_open {
            return;
        }
    }
    let Ok(me) = g.player() else { return };
    if me.vehicle().ok().flatten().is_some() {
        return;
    }
    let Ok(here) = me.position() else { return };
    let links = lobby_links(g, s);
    let Some(t) = fast_travel::detect_warp_trigger(here, &links) else { return };
    let now = g.now_ms();
    if now.saturating_sub(s.borrow().last_warp_ms) < WARP_COOLDOWN_MS {
        return;
    }
    let _ = warp_player(g, s, t.destination, &t.arrived_msg, trigger);
}

/// Clears the player's wanted level while they are inside a claimed house whose safe zone is on.
///
/// The zone applies to a claimed house only, and inside an interior: a claimed house on a street
/// must not clear the police outdoors. The house is the one the player stands in, within
/// [`SAFE_ZONE_RADIUS`] of its centre.
fn safe_zone_tick(g: &Game, me: &Player<'_>) {
    let Ok(level) = me.wanted_level() else { return };
    if level == 0 {
        return;
    }
    if me.interior().ok().flatten().is_none() {
        return;
    }
    let Ok(here) = me.position() else { return };
    let Some(h) = nearest_owned(g, here, SAFE_ZONE_RADIUS) else { return };
    if !safe_zone(g, &h.id) {
        return;
    }
    if me.clear_wanted_level().is_ok() {
        viper::log!("safehouses: safe zone at {} cleared wanted level {level}", h.name);
        let _ = g.notify(&format!("Safe zone: wanted level cleared at {}", h.name));
    }
}

fn fast_tick(g: &Game, s: &Shared) {
    let Ok(me) = g.player() else { return };
    let now = g.now_ms();
    safe_zone_tick(g, &me);

    // 1. Interior floor settle guard (prevents falling through slowly streaming floors after warp).
    let settle_action = {
        let mut st = s.borrow_mut();
        if let Some(mut p) = st.pending_settle {
            if now > p.until_ms || p.rescues >= 3 {
                st.pending_settle = None;
                None
            } else if let Ok(cur) = me.position() {
                if fast_travel::needs_floor_rescue(cur, p.target) {
                    p.rescues += 1;
                    st.pending_settle = Some(p);
                    Some(p.target)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    };
    if let Some(target) = settle_action {
        let _ = me.teleport(target);
        viper::log!("safehouses: floor settle guard re-snapped player to ({:.2}, {:.2}, {:.2})", target.x, target.y, target.z);
    }

    // 2. Sprint Indoors upkeep (local player only, conflict-free with Open All Doors).
    let on_foot = me.vehicle().ok().flatten().is_none();
    let in_interior = me.interior().ok().flatten().is_some();
    if on_foot {
        let mut st = s.borrow_mut();
        let enabled = st.cfg.sprint_indoors;
        indoor_sprint::tick(g, &me, in_interior, enabled, &mut st.sprint);
    }

    // 3. Proximity Lobby <-> Room prompt, offered through VIper's shared prompt table so other
    //    mods' prompts and the game's own hints take turns instead of overwriting each other.
    let prox_active = s.borrow().cfg.proximity_warps_active();
    if !prox_active {
        g.withdraw_prompt(PROMPT_LOBBY_WARP);
        return;
    }

    let menu_open = s.borrow().menu_open;
    let here = if on_foot && !menu_open { me.position().ok() } else { None };
    let trigger = here.and_then(|pos| {
        let links = lobby_links(g, s);
        fast_travel::detect_warp_trigger(pos, &links)
    });
    let in_cooldown = now.saturating_sub(s.borrow().last_warp_ms) < WARP_COOLDOWN_MS;
    match trigger.filter(|_| !in_cooldown) {
        Some(t) => {
            // Offered again every tick: it lapses about a second after the last offer.
            let _ = g.offer_prompt(PROMPT_LOBBY_WARP, &t.label);
        }
        None => {
            g.withdraw_prompt(PROMPT_LOBBY_WARP);
        }
    }
}

// ---- blips and garage cars -------------------------------------------------------------------------

/// A house on the map: its marker, and the area blip drawn around its lot when it has cars.
#[derive(Clone, Debug)]
struct HouseBlip {
    house: String,
    marker: Blip,
    lot: Option<Blip>,
}

fn clear_blips(g: &Game, s: &Shared) {
    let taken: Vec<HouseBlip> = s.borrow_mut().blips.drain(..).collect();
    for entry in taken {
        let _ = g.remove_blip(entry.marker);
        if let Some(lot) = entry.lot {
            let _ = g.remove_blip(lot);
        }
    }
}

/// Brings the map in line with the houses: adds a blip for a house that has none, drops the blips of
/// houses that are gone, and re-dresses the ones that are there so a claim or a note shows at once.
///
/// Houses keep their blip across this: nothing is cleared and rebuilt, so blips don't flicker and a
/// house's marker stays the same one the game is holding.
fn refresh_blips(g: &Game, s: &Shared) {
    if !s.borrow().cfg.map_blips {
        clear_blips(g, s);
        return;
    }
    let list = houses(g);
    // Drop the blips of houses that no longer exist.
    {
        let mut st = s.borrow_mut();
        let (alive, gone): (Vec<HouseBlip>, Vec<HouseBlip>) =
            st.blips.drain(..).partition(|b| list.iter().any(|h| h.id == b.house));
        st.blips = alive;
        drop(st);
        for entry in gone {
            let _ = g.remove_blip(entry.marker);
            if let Some(lot) = entry.lot {
                let _ = g.remove_blip(lot);
            }
        }
    }
    for h in &list {
        update_blip(g, s, h);
    }
}

/// One house's blips: adds the marker if it has none, re-dresses it, and adds or drops the lot's
/// area blip to match whether the house has cars.
fn update_blip(g: &Game, s: &Shared, h: &House) {
    if !s.borrow().cfg.map_blips {
        return;
    }
    let existing = s
        .borrow()
        .blips
        .iter()
        .find(|b| b.house == h.id)
        .cloned();
    let icon = house_icon(g, &h.id).map(|i| (i.kind, i.layered));
    let marker = match existing.as_ref() {
        Some(entry) if g.blip_exists(entry.marker) => entry.marker,
        // A blip the game dropped (or none yet): make one.
        _ => match g.add_blip(BlipType::LOCATION, h.at) {
            Ok(b) => b,
            Err(e) => {
                viper::log!("safehouses: no blip for {}: {e:?}", h.name);
                return;
            }
        },
    };
    blips::dress(g, h, marker, icon);
    let lot = match existing.as_ref().and_then(|b| b.lot) {
        Some(lot) if g.blip_exists(lot) => Some(lot),
        _ => None,
    };
    let lot = if blips::wants_lot_blip(g, h) {
        match lot {
            Some(lot) => {
                let _ = g.set_blip_name(lot, &format!("{} garage", h.name));
                Some(lot)
            }
            None => match g.add_radius_blip(BlipType::RADIUS, h.at, blips::lot_radius()) {
                Ok(b) => {
                    let _ = g.set_blip_name(b, &format!("{} garage", h.name));
                    Some(b)
                }
                Err(e) => {
                    viper::log!("safehouses: no garage blip for {}: {e:?}", h.name);
                    None
                }
            },
        }
    } else {
        if let Some(lot) = lot {
            let _ = g.remove_blip(lot);
        }
        None
    };
    let mut st = s.borrow_mut();
    match st.blips.iter_mut().find(|b| b.house == h.id) {
        Some(entry) => {
            entry.marker = marker;
            entry.lot = lot;
        }
        None => st.blips.push(HouseBlip { house: h.id.clone(), marker, lot }),
    }
}

/// Keeps the cars a house's lot holds: puts any that are missing back in their own space, and takes
/// them away again once the player is far from the house.
///
/// A car comes back in its space rather than where it was left, so two cars of the same house never
/// land on top of each other.
fn garage_tick(g: &Game, s: &Shared) {
    let Ok(me) = g.player() else { return };
    let Ok(here) = me.position() else { return };
    // One world query per pass, not one per car: a car is only put back within RESPAWN_RADIUS.
    let around: Vec<Vec3> = g
        .nearby_vehicles(RESPAWN_RADIUS + 10.0)
        .map(|vs| vs.iter().filter_map(|v| v.position().ok()).collect())
        .unwrap_or_default();
    let mine = me.vehicle().ok().flatten().and_then(|v| v.position().ok());
    for h in houses(g).into_iter().filter(|h| owned(g, &h.id)) {
        let cars = garage::cars(g, &h.id);
        if cars.is_empty() {
            continue;
        }
        if here.distance(h.at) > LEAVE_RADIUS {
            // Far from the house: the cars this mod put out are taken away again.
            remove_spawned(g, s, &h.id);
            s.borrow_mut().visited.retain(|(id, _)| id != &h.id);
            continue;
        }
        if s.borrow().visited.iter().any(|(id, v)| id == &h.id && *v) {
            continue;
        }
        let mut all_back = true;
        for car in &cars {
            let (spot, _) = garage::space_spot(h.at, car.space);
            if here.distance(spot) > RESPAWN_RADIUS {
                continue;
            }
            let occupied = around.iter().any(|p| p.distance(spot) < 4.0)
                || mine.is_some_and(|p| p.distance(spot) < 4.0);
            if occupied {
                continue;
            }
            match garage::restore(g, car, h.at) {
                Ok(vehicle) => {
                    viper::log!("safehouses: {} back at {} in space {}", car.name, h.name, car.space + 1);
                    if let Ok(handle) = vehicle.entity().handle() {
                        garage::reapply_look(g, handle, car.clone());
                        // A blip that follows the car, so it can be found on the map.
                        let blip = if s.borrow().cfg.map_blips {
                            blips::blip_for_car(g, &h, car, &vehicle)
                        } else {
                            None
                        };
                        s.borrow_mut().spawned_cars.push((h.id.clone(), handle, blip));
                    }
                }
                Err(Error::ModelStreaming) => all_back = false,
                Err(e) => {
                    viper::log!("safehouses: {} not put back at {}: {e:?}", car.name, h.name);
                }
            }
        }
        if all_back {
            s.borrow_mut().visited.push((h.id.clone(), true));
        }
    }
}

/// Takes away the cars this mod put back for `house_id`, and the blips that followed them.
fn remove_spawned(g: &Game, s: &Shared, house_id: &str) {
    let (mine, keep): (Vec<(String, viper::ScriptHandle, Option<Blip>)>, Vec<(String, viper::ScriptHandle, Option<Blip>)>) = s
        .borrow_mut()
        .spawned_cars
        .drain(..)
        .partition(|(id, _, _)| id == house_id);
    for (_, handle, blip) in mine {
        if let Some(vehicle) = g.vehicle_from_handle(handle) {
            let _ = vehicle.delete();
        }
        if let Some(blip) = blip {
            let _ = g.remove_blip(blip);
        }
    }
    s.borrow_mut().spawned_cars = keep;
}

// ---- menu --------------------------------------------------------------------------------------

struct SafeMenu {
    state: Shared,
    pg: personal::Shared,
}

impl SafeMenu {
    fn main_page(&self, g: &Game) -> Page {
        let here = g.player().and_then(|p| p.position()).ok();
        let mut list = houses(g);
        if let Some(h) = here {
            list.sort_by(|a, b| a.at.distance(h).partial_cmp(&b.at.distance(h)).unwrap_or(core::cmp::Ordering::Equal));
        }
        let near = here.and_then(|h| nearest_owned(g, h, SLEEP_NEAR_HOUSE));
        let near_detail = near.as_ref().map_or("not at a claimed house".to_string(), |h| h.name.clone());
        let nearest_claimed = here.and_then(|p| nearest(g, p, f32::MAX, true));
        let nearest_claimed_detail = nearest_claimed.as_ref().map_or("no claimed house yet".to_string(), |h| {
            let d = here.map_or(0.0, |p| h.at.distance(p));
            if d >= 1000.0 { format!("{} · {:.1} km", h.name, d / 1000.0) } else { format!("{} · {d:.0} m", h.name) }
        });
        let links = custom_lobby_links(g);
        let ctx_warp = fast_travel::resolve_contextual_warp(here, &links);
        let cfg = self.state.borrow().cfg;
        let claimed_count = list.iter().filter(|h| owned(g, &h.id)).count();

        let mut rows = alloc::vec![
            Row::action("Sleep & save")
                .detail(near_detail.clone())
                .description("Within 30 m of a claimed house (or 3 m of its bed): +8 hours, healed, autosave"),
            Row::submenu("Wardrobe / Outfit")
                .detail(near.as_ref().map_or(String::new(), |h| h.name.clone()))
                .description("Save/wear outfit slots or edit your current clothes"),
            Row::action("Heal & Refill")
                .description("Restore full health and top up ammo for all carried weapons"),
            Row::action("Clear Interior NPCs")
                .description("Remove NPCs inside your current safehouse floor (within 25 m)"),
            Row::action("Waypoint to nearest claimed house")
                .detail(nearest_claimed_detail.clone())
                .description("Puts a map waypoint on the closest claimed safehouse, wherever you are"),
            Row::action(ctx_warp.menu_label)
                .detail(ctx_warp.menu_detail)
                .description("Instant Lobby <-> Room shortcut (skips elevators & stairs; also bindable in Key Bindings)"),
            Row::submenu("Hotel & Lobby Fast Travel")
                .detail(format!("{} pair(s)", 1 + links.len()))
                .description("Direct jumps between Ch.4 Hotel Lobby & Suite 701 or link a lobby to any safehouse"),
            Row::toggle("Sprint Indoors", cfg.sprint_indoors)
                .description("Jog and sprint freely inside safehouses, hotels, and interiors (no forced slow-walk)"),
            Row::toggle("Hotel Lobby <-> Room Fast Travel", cfg.hotel_fast_travel)
                .description("Enable instant elevator-skip fast travel between hotel lobbies and upstairs rooms"),
            Row::toggle("Lobby & Elevator Prompts [E]", cfg.lobby_auto_prompt)
                .description("Show [E] / D-Pad Right warp prompts at Ch.4 Hotel elevators, Suite 701, and linked lobbies"),
            Row::toggle("Map blips for claimed houses", cfg.map_blips),
            Row::action("Park this car here").description("Keeps the car you're in on this spot of the nearest claimed house"),
            Row::action("Record the bed here").description("Stand at the bed of a claimed house"),
            Row::action("Add this spot as a safehouse").description("For houses not in the list; claim it after"),
            Row::action("Log coordinates").description("Writes custom houses, beds, lobbies and driveways to viper.log"),
            Row::submenu("Travel")
                .detail(match claimed_count {
                    0 => String::from("none claimed"),
                    n => format!("{n} claimed"),
                })
                .description("Jump to any claimed safehouse, nearest first"),
            Row::submenu("VIper Garage")
                .detail(personal::detail(g, &self.pg))
                .description("Personal 10-slot garage: Driveway face at your claimed safehouse, Garage face at a recorded indoor spot"),
        ];
        for h in &list {
            let dist = here.map_or(String::new(), |p| format!("{:.1} km", h.at.distance(p) / 1000.0));
            let tag = if owned(g, &h.id) { "claimed  " } else { "" };
            // The player's own note stands in for the distance: it is what they look for here.
            let detail = match (owned(g, &h.id), note(g, &h.id)) {
                (true, Some(text)) => format!("{tag}{text} · {dist}"),
                _ => format!("{tag}{dist}"),
            };
            // What kind of place it is, and whether it is the player's, as the map shows it.
            let kind = blips::kind(h);
            rows.push(
                Row::submenu(h.name.clone())
                    .detail(detail)
                    .description(blips::menu_detail(kind, owned(g, &h.id))),
            );
        }
        self.state.borrow_mut().listed = list;
        Page::new(PAGE_MAIN, format!("Safehouses v{VERSION}"), rows)
    }

    fn hotel_travel_page(&self, g: &Game) -> Page {
        let links = custom_lobby_links(g);
        let mut rows = alloc::vec![
            Row::action("Ch.4 Hotel -> Suite 701 (7th Floor)")
                .detail("Room")
                .description("Instant elevator-skip straight into Chapter 4 Hotel Suite 701"),
            Row::action("Ch.4 Hotel -> Ground Floor Lobby")
                .detail("Lobby")
                .description("Instant elevator-skip down to Chapter 4 Hotel Lobby (Elevator B)"),
            Row::action("Link Lobby Entrance Here (Nearest House)")
                .description("Stand in any motel/apartment lobby within 120 m of a safehouse to pair Lobby <-> Room warps"),
        ];
        for link in &links {
            rows.push(
                Row::action(format!("{} -> Room", link.building_name))
                    .detail("Custom")
                    .description("Instant warp to this safehouse's room"),
            );
            rows.push(
                Row::action(format!("{} -> Lobby", link.building_name))
                    .detail("Custom")
                    .description("Instant warp to this safehouse's linked lobby entrance"),
            );
        }
        self.state.borrow_mut().listed_links = links;
        Page::new(PAGE_HOTEL_TRAVEL, "Hotel & Lobby Fast Travel", rows)
    }

    /// Every claimed safehouse, nearest first, with its distance: picking one jumps there.
    fn travel_page(&self, g: &Game) -> Page {
        let here = g.player().and_then(|p| p.position()).ok();
        let mut list: Vec<House> = houses(g).into_iter().filter(|h| owned(g, &h.id)).collect();
        if let Some(p) = here {
            list.sort_by(|a, b| {
                a.at.distance(p).partial_cmp(&b.at.distance(p)).unwrap_or(core::cmp::Ordering::Equal)
            });
        }
        let mut rows = Vec::new();
        for h in &list {
            let detail = here.map_or(String::new(), |p| {
                let d = h.at.distance(p);
                if d >= 1000.0 { format!("{:.1} km", d / 1000.0) } else { format!("{d:.0} m") }
            });
            rows.push(
                Row::action(h.name.clone())
                    .detail(detail)
                    .description("Jump to this safehouse"),
            );
        }
        if rows.is_empty() {
            rows.push(
                Row::action("No claimed safehouses yet")
                    .description("Claim a house to travel to it from here"),
            );
        }
        self.state.borrow_mut().listed_travel = list;
        Page::new(PAGE_TRAVEL, "Travel", rows)
    }

    fn house_page(&self, g: &Game, h: &House) -> Page {
        let has_lobby = fast_travel::custom_lobby(g, &h.id).is_some();
        let kept = garage::cars(g, &h.id);
        let kind = blips::kind(h);
        let mut rows = alloc::vec![
            Row::toggle("Claimed", owned(g, &h.id))
                .detail(kind.label())
                .description("Free: a claimed house gets a blip, sleep & save and a garage"),
            Row::action("Go there"),
            Row::action("Set waypoint"),
            Row::action("Note").detail(note_detail(g, &h.id)).description("Your own reminder for this house, shown here and in the house list"),
            Row::action("Map icon").detail(icon_label(g, &h.id)).description("Pick the icon this house's map blip shows"),
            Row::submenu("Garage")
                .detail(if kept.is_empty() { "empty".to_string() } else { format!("{} car(s)", kept.len()) })
                .description("Keep the car you're in here, or bring one of them over"),
            Row::action("Link lobby entrance here")
                .detail(if has_lobby { "linked" } else { "none" })
                .description("Pair your current spot as this safehouse's ground-floor lobby for instant Lobby <-> Room warps"),
            Row::action("Forget the lobby link").detail(if has_lobby { "set" } else { "none" }),
            Row::action("Forget the bed").detail(if bed(g, &h.id).is_some() { "set" } else { "none" }),
            Row::toggle("Safe zone", safe_zone(g, &h.id))
                .description("Clear your wanted level while you're inside this claimed house"),
        ];
        if h.custom {
            rows.push(Row::action("Remove this house"));
        }
        self.state.borrow_mut().open = Some(h.clone());
        Page::new(PAGE_HOUSE, h.name.clone(), rows)
    }

    fn garage_page(&self, g: &Game, h: &House) -> Page {
        let kept = garage::cars(g, &h.id);
        let mut rows: Vec<Row> = alloc::vec![Row::action("Keep the car you're in")
            .detail(if kept.len() >= garage::BAYS { "all 16 spaces taken" } else { "name it" })
            .description("The car you're driving gets a space of this house's lot, under the name you give it")];
        for car in &kept {
            let model = garage::model_name(g, car.model);
            rows.push(
                Row::action(format!("Bring {}", car.name))
                    .detail(car.detail(model.as_deref()))
                    .description("Bring this car to you (get out of any vehicle first)"),
            );
            rows.push(
                Row::action(format!("Forget {}", car.name))
                    .detail(format!("space {}", car.space + 1))
                    .description("Remove this car from the garage; its space is freed"),
            );
        }
        if kept.is_empty() {
            rows.push(Row::action("Nothing kept here yet").description("Drive a car to this house and keep it"));
        }
        self.state.borrow_mut().listed_cars = kept;
        Page::new(PAGE_GARAGE, format!("Garage: {}", h.name), rows)
    }

    fn wardrobe_page(&self, g: &Game) -> Page {
        let slot_detail = |slot: u8| {
            let n = outfit_slot_items(g, slot).len();
            if n == 0 { "empty".to_string() } else { format!("{n} items") }
        };
        let rows = alloc::vec![
            Row::submenu("Edit current clothes").description("View worn items, take pieces off, or put everything back"),
            Row::action("Save current outfit -> Slot 1").description("Persist what you wear now to Slot 1"),
            Row::action("Wear Outfit Slot 1").detail(slot_detail(1)),
            Row::action("Save current outfit -> Slot 2").description("Persist what you wear now to Slot 2"),
            Row::action("Wear Outfit Slot 2").detail(slot_detail(2)),
            Row::action("Save current outfit -> Slot 3").description("Persist what you wear now to Slot 3"),
            Row::action("Wear Outfit Slot 3").detail(slot_detail(3)),
        ];
        Page::new(PAGE_WARDROBE, "Wardrobe", rows)
    }

    fn clothes_page(&self, g: &Game) -> Result<Page> {
        let me = g.player()?;
        {
            let mut st = self.state.borrow_mut();
            if let Some(o) = st.wardrobe_before.take() {
                o.release(g);
            }
        }
        let now = Outfit::of(g, &me)?;
        let items = now.items(g);
        // The game's own name for each piece and the body slot it sits on, grouped by slot.
        let pieces = clothing::describe(g, &me, &items);
        {
            let mut st = self.state.borrow_mut();
            st.wardrobe_rows = clothes_rows(&pieces);
            st.wardrobe_before = Some(now);
        }
        let mut rows = Vec::new();
        let mut current = None;
        for p in &pieces {
            if current != Some(p.slot) {
                let count = pieces.iter().filter(|o| o.slot == p.slot).count();
                rows.push(Row::action(clothing::group_label(p.slot, count)));
                current = Some(p.slot);
            }
            rows.push(
                Row::action(p.label())
                    .detail(p.detail())
                    .description("Select to take this piece off"),
            );
        }
        if rows.is_empty() {
            rows.push(Row::action("Nothing worn").description("This character has no clothing items to edit"));
        }
        rows.push(Row::action("Put everything back").description("Restore what you wore when this page opened"));
        Ok(Page::new(PAGE_CLOTHES, "Current Clothes", rows))
    }
}

/// The rows of the Clothes page that stand for a piece, so a selected row knows what it is.
fn clothes_rows(pieces: &[clothing::Piece]) -> Vec<Option<clothing::Piece>> {
    let mut out = Vec::new();
    let mut current = None;
    for p in pieces {
        if current != Some(p.slot) {
            out.push(None); // the slot heading
            current = Some(p.slot);
        }
        out.push(Some(p.clone()));
    }
    if out.is_empty() {
        out.push(None);
    }
    out.push(None); // "Put everything back"
    out
}

impl MenuHandler for SafeMenu {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        g.withdraw_prompt(PROMPT_LOBBY_WARP);
        self.state.borrow_mut().menu_open = true;
        personal::opened(&self.pg);
        Ok(self.main_page(g))
    }

    fn closed(&mut self, g: &Game<'_>) {
        let mut st = self.state.borrow_mut();
        st.menu_open = false;
        if let Some(o) = st.wardrobe_before.take() {
            o.release(g);
        }
        st.wardrobe_rows.clear();
        drop(st);
        personal::closed(&self.pg);
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        match event {
            Event::Toggled { page: PAGE_MAIN, row: ROW_SPRINT_INDOORS, on } => {
                set_sprint_indoors(g, &self.state, on)?;
                let _ = g.notify(if on {
                    "Sprint Indoors: ON"
                } else {
                    "Sprint Indoors: OFF"
                });
            }
            Event::Toggled { page: PAGE_MAIN, row: ROW_HOTEL_FT_TOGGLE, on } => {
                let cfg = {
                    let mut st = self.state.borrow_mut();
                    st.cfg.hotel_fast_travel = on;
                    st.cfg
                };
                if !on {
                    g.withdraw_prompt(PROMPT_LOBBY_WARP);
                }
                let _ = cfg.save(g);
            }
            Event::Toggled { page: PAGE_MAIN, row: ROW_PROMPTS, on } => {
                let cfg = {
                    let mut st = self.state.borrow_mut();
                    st.cfg.lobby_auto_prompt = on;
                    st.cfg
                };
                if !on {
                    g.withdraw_prompt(PROMPT_LOBBY_WARP);
                }
                let _ = cfg.save(g);
            }
            Event::Toggled { page: PAGE_MAIN, row: ROW_BLIPS, on } => {
                let cfg = {
                    let mut st = self.state.borrow_mut();
                    st.cfg.map_blips = on;
                    st.cfg
                };
                let _ = cfg.save(g);
                refresh_blips(g, &self.state);
            }
            Event::Selected { page: PAGE_MAIN, row } => match row {
                ROW_SLEEP => {
                    menu.close();
                    sleep(g)?;
                }
                ROW_WARDROBE => {
                    menu.push(self.wardrobe_page(g));
                }
                ROW_HEAL => {
                    heal_and_refill(g)?;
                }
                ROW_CLEAR_NPCS => {
                    clear_interior_npcs(g)?;
                }
                ROW_WAYPOINT => {
                    waypoint_to_nearest_claimed(g)?;
                }
                ROW_INSTANT_WARP => {
                    menu.close();
                    trigger_contextual_warp(g, &self.state, "menu")?;
                }
                ROW_HOTEL_TRAVEL => {
                    menu.push(self.hotel_travel_page(g));
                }
                ROW_PARK => {
                    menu.close();
                    park_here(g)?;
                }
                ROW_BED => record_bed(g)?,
                ROW_ADD => {
                    let at = g.player()?.position()?;
                    menu.close();
                    let state = self.state.clone();
                    return g.ask_text("Name this safehouse", "My safehouse", move |g, answer| {
                        let Some(name) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) else { return Ok(()) };
                        let id = add_custom(g, &name, at)?;
                        g.store().set(&format!("owned.{id}"), true)?;
                        links_changed(&state);
                        refresh_blips(g, &state);
                        viper::log!("safehouses: added {name} at {:.2} {:.2} {:.2}", at.x, at.y, at.z);
                        g.notify(&format!("{name} added and claimed"))
                    });
                }
                ROW_LOG => log_coordinates(g)?,
                ROW_TRAVEL => {
                    menu.push(self.travel_page(g));
                }
                ROW_PERSONAL => {
                    menu.push(personal::home_page(g, &self.pg));
                }
                r if r >= ROW_HOUSES => {
                    let h = self.state.borrow().listed.get(r - ROW_HOUSES).cloned();
                    if let Some(h) = h {
                        menu.push(self.house_page(g, &h));
                    }
                }
                _ => {}
            },
            Event::Selected { page: PAGE_HOTEL_TRAVEL, row } => match row {
                HT_CH4_SUITE => {
                    menu.close();
                    warp_player(g, &self.state, HOTEL_SUITE_701, "Warped up to Ch.4 Hotel - Suite 701", "menu_hotel_suite")?;
                }
                HT_CH4_LOBBY => {
                    menu.close();
                    warp_player(g, &self.state, HOTEL_ELEVATOR_B, "Warped down to Ch.4 Hotel - Lobby", "menu_hotel_lobby")?;
                }
                HT_LINK_NEAREST => {
                    link_lobby_for_nearest(g)?;
                    links_changed(&self.state);
                    let p = self.hotel_travel_page(g);
                    if let Some(page) = menu.page_mut() {
                        page.set_rows(p.rows);
                    }
                }
                r if r >= HT_CUSTOM_START => {
                    let offset = r - HT_CUSTOM_START;
                    let link_idx = offset / 2;
                    let to_lobby = (offset % 2) == 1;
                    let maybe = self.state.borrow().listed_links.get(link_idx).cloned();
                    if let Some(link) = maybe {
                        menu.close();
                        if to_lobby {
                            warp_player(
                                g,
                                &self.state,
                                link.lobby,
                                &format!("Warped down to {} Lobby", link.building_name),
                                "menu_custom_lobby",
                            )?;
                        } else {
                            warp_player(
                                g,
                                &self.state,
                                link.room,
                                &format!("Warped up to {}", link.building_name),
                                "menu_custom_room",
                            )?;
                        }
                    }
                }
                _ => {}
            },
            Event::Selected { page: PAGE_TRAVEL, row } => {
                let maybe = self.state.borrow().listed_travel.get(row).cloned();
                if let Some(h) = maybe {
                    let me = g.player()?;
                    if me.vehicle()?.is_some() {
                        return g.notify("Exit your vehicle to use safehouse travel");
                    }
                    menu.close();
                    warp_player(g, &self.state, h.at, &format!("Travelled to {}", h.name), "menu_travel")?;
                }
            }
            Event::Selected { page: PAGE_WARDROBE, row } => match row {
                W_CLOTHES => {
                    menu.push(self.clothes_page(g)?);
                }
                W_SAVE_1 | W_SAVE_2 | W_SAVE_3 => {
                    let slot = match row {
                        W_SAVE_1 => 1,
                        W_SAVE_2 => 2,
                        _ => 3,
                    };
                    save_outfit_slot(g, slot)?;
                    let p = self.wardrobe_page(g);
                    if let Some(page) = menu.page_mut() {
                        page.set_rows(p.rows);
                    }
                }
                W_WEAR_1 | W_WEAR_2 | W_WEAR_3 => {
                    let slot = match row {
                        W_WEAR_1 => 1,
                        W_WEAR_2 => 2,
                        _ => 3,
                    };
                    wear_outfit_slot(g, slot)?;
                }
                _ => {}
            },
            Event::Selected { page: PAGE_CLOTHES, row } => {
                let chosen = self.state.borrow().wardrobe_rows.get(row).cloned().flatten();
                match chosen {
                    Some(piece) => {
                        let me = g.player()?;
                        let edited = Outfit::of(g, &me)?;
                        if let Err(e) = edited.remove(g, piece.item.hash) {
                            edited.release(g);
                            return Err(e);
                        }
                        let msg = format!("Took off {}", piece.label());
                        let res = edited.apply(g, &me, move |g, r| {
                            edited.release(g);
                            match r {
                                Ok(()) => g.notify(&msg),
                                Err(e) => g.notify(&format!("Couldn't update clothes: {e}")),
                            }
                        });
                        if res.is_err() {
                            edited.release(g);
                        }
                        res?;
                    }
                    // A slot heading does nothing; the last row restores what was worn.
                    None if row + 1 == self.state.borrow().wardrobe_rows.len() => {
                        if let Some(before) = self.state.borrow().wardrobe_before {
                            let me = g.player()?;
                            before.apply(g, &me, move |g, r| match r {
                                Ok(()) => g.notify("Put everything back"),
                                Err(e) => g.notify(&format!("Couldn't restore clothes: {e}")),
                            })?;
                        }
                    }
                    None => {}
                }
            }
            Event::Toggled { page: PAGE_HOUSE, row: H_CLAIM, on } => {
                let Some(h) = self.state.borrow().open.clone() else { return Ok(()) };
                g.store().set(&format!("owned.{}", h.id), on)?;
                // Claiming re-dresses this house's blip in place rather than rebuilding the map.
                update_blip(g, &self.state, &h);
                g.notify(&if on { format!("{} is yours", h.name) } else { format!("{} released", h.name) })?;
            }
            Event::Toggled { page: PAGE_HOUSE, row: H_SAFE, on } => {
                let Some(h) = self.state.borrow().open.clone() else { return Ok(()) };
                g.store().set(&format!("safe.{}", h.id), on)?;
                viper::log!("safehouses: safe zone at {} {}", h.name, if on { "on" } else { "off" });
                let _ = g.notify(&if on {
                    format!("Safe zone on at {}", h.name)
                } else {
                    format!("Safe zone off at {}", h.name)
                });
            }
            Event::Selected { page: PAGE_HOUSE, row } => {
                let Some(h) = self.state.borrow().open.clone() else { return Ok(()) };
                match row {
                    H_GO => {
                        menu.close();
                        warp_player(g, &self.state, h.at, &format!("At {}", h.name), "menu_house_go")?;
                    }
                    H_WAYPOINT => {
                        g.set_waypoint(h.at)?;
                        g.notify(&format!("Waypoint set: {}", h.name))?;
                    }
                    H_NOTE => {
                        let current = note(g, &h.id).unwrap_or_default();
                        let open = h.clone();
                        return g.ask_text("Note for this safehouse", &current, move |g, answer| {
                            let Some(text) = answer else { return Ok(()) };
                            set_note(g, &open.id, &text)?;
                            g.notify(&if note(g, &open.id).is_some() {
                                format!("Note saved for {}", open.name)
                            } else {
                                format!("Note cleared for {}", open.name)
                            })
                        });
                    }
                    H_ICON => {
                        cycle_icon(g, &h.id)?;
                        update_blip(g, &self.state, &h);
                        let p = self.house_page(g, &h);
                        if let Some(page) = menu.page_mut() {
                            page.set_rows(p.rows);
                        }
                        g.notify(&format!("Map icon: {}", icon_label(g, &h.id)))?;
                    }
                    H_SET_LOBBY => {
                        let at = g.player()?.position()?;
                        fast_travel::set_custom_lobby(g, &h.id, at)?;
                        links_changed(&self.state);
                        g.notify(&format!("Linked lobby entrance for {}", h.name))?;
                        let p = self.house_page(g, &h);
                        if let Some(page) = menu.page_mut() {
                            page.set_rows(p.rows);
                        }
                    }
                    H_CLEAR_LOBBY => {
                        fast_travel::clear_custom_lobby(g, &h.id);
                        links_changed(&self.state);
                        let p = self.house_page(g, &h);
                        if let Some(page) = menu.page_mut() {
                            page.set_rows(p.rows);
                        }
                    }
                    H_GARAGE => {
                        menu.push(self.garage_page(g, &h));
                    }
                    H_CLEAR_BED => {
                        g.store().remove(&format!("bed.{}", h.id));
                        let p = self.house_page(g, &h);
                        if let Some(page) = menu.page_mut() {
                            page.set_rows(p.rows);
                        }
                    }
                    H_REMOVE if h.custom => {
                        garage::clear(g, &h.id);
                        for k in ["house", "owned", "bed", "lobby", "note", "blip", "safe"] {
                            g.store().remove(&format!("{k}.{}", h.id));
                        }
                        links_changed(&self.state);
                        refresh_blips(g, &self.state);
                        menu.close();
                        g.notify(&format!("{} removed", h.name))?;
                    }
                    _ => {}
                }
            }
            Event::Selected { page: PAGE_GARAGE, row } => {
                let Some(h) = self.state.borrow().open.clone() else { return Ok(()) };
                if row == 0 {
                    // Keep the car the player is in, under a name they type.
                    let me = g.player()?;
                    let car = me.vehicle()?.ok_or(Error::Refused("get in the car you want to keep first"))?;
                    let kept = garage::cars(g, &h.id);
                    if kept.len() >= garage::BAYS {
                        return Err(Error::Refused("this lot is full (16 spaces): forget a car first"));
                    }
                    let suggested = garage::model_name(g, car.model()?.hash()).unwrap_or_else(|| String::from("My car"));
                    let house = h.clone();
                    return g.ask_text("Name this car", &suggested, move |g, answer| {
                        let Some(name) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) else { return Ok(()) };
                        park_car(g, &house, &name)
                    });
                }
                // Two rows per kept car: bring it, then forget it.
                let index = (row - 1) / 2;
                let forget = (row - 1) % 2 == 1;
                let Some(car) = self.state.borrow().listed_cars.get(index).cloned() else { return Ok(()) };
                if forget {
                    garage::forget(g, &h.id, &car.id)?;
                    g.notify(&format!("{} forgotten", car.name))?;
                } else {
                    summon_car(g, &self.state, &h, &car)?;
                }
                let p = self.garage_page(g, &h);
                if let Some(page) = menu.page_mut() {
                    page.set_rows(p.rows);
                }
            }
            Event::Selected { page, row }
                if matches!(
                    page,
                    personal::PAGE_HOME
                        | personal::PAGE_DRIVEWAY
                        | personal::PAGE_GARAGE
                        | personal::PAGE_PICK
                ) =>
            {
                personal::selected(g, menu, &self.pg, page, row)?;
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fast_travel::{
        detect_warp_trigger, needs_floor_rescue, resolve_contextual_warp, LobbyRoomLink,
        TravelDirection, HOTEL_ELEVATOR_A, HOTEL_ELEVATOR_B, HOTEL_HALLWAY_DOOR, HOTEL_SUITE_701,
    };
    use indoor_sprint::{
        clear_motion_cap_bits, clear_sprint_cache_bits, effective_sprint_mask,
        MOTION_LOCO_CAP_MASK, SPRINT_RESTRICT_MASK_BASE,
    };

    fn house(id: &str, name: &str, custom: bool) -> House {
        House { id: id.to_string(), name: name.to_string(), at: Vec3::new(0.0, 0.0, 0.0), custom }
    }

    #[test]
    fn the_map_knows_what_each_place_is() {
        assert_eq!(blips::kind(&house("ch4_hotel_suite_701", "Ch.4 Hotel - Suite 701", false)), blips::Kind::Hotel);
        assert_eq!(blips::kind(&house("ch4_hotel_lobby", "Ch.4 Hotel - Lobby", false)), blips::Kind::Hotel);
        assert_eq!(blips::kind(&house("big_day", "Big Day Motel", false)), blips::Kind::Motel);
        assert_eq!(blips::kind(&house("manatee", "Manatee Motel", false)), blips::Kind::Motel);
        assert_eq!(blips::kind(&house("private_res", "Private Residence", false)), blips::Kind::Apartment);
        assert_eq!(blips::kind(&house("house_ky34", "Residential House (Key Lento)", false)), blips::Kind::Apartment);
        assert_eq!(blips::kind(&house("jason_house", "Jason's House", false)), blips::Kind::Story);
        assert_eq!(blips::kind(&house("watson_bay_1", "Watson Bay Safehouse", false)), blips::Kind::Story);
        // A spot the player added is its own kind, whatever they called it.
        assert_eq!(blips::kind(&house("custom_motel", "My Motel", true)), blips::Kind::Custom);
    }

    #[test]
    fn every_kind_reads_differently_on_the_map() {
        let kinds = [blips::Kind::Story, blips::Kind::Hotel, blips::Kind::Motel, blips::Kind::Apartment, blips::Kind::Custom];
        let mut seen: Vec<BlipType> = Vec::new();
        for kind in kinds {
            let style = kind.style().expect("every kind has a colour");
            assert!(!seen.contains(&style), "{:?} reuses another kind's colour", kind);
            seen.push(style);
            assert!(!kind.label().is_empty());
        }
        assert_eq!(seen.len(), kinds.len());
        assert_ne!(blips::menu_detail(blips::Kind::Motel, true), blips::menu_detail(blips::Kind::Motel, false));
    }

    #[test]
    fn the_lot_blip_is_wider_than_the_lot() {
        // The area drawn around a house has to cover its ring of spaces and a car standing in one.
        assert!(blips::lot_radius() > 15.0 + 2.0);
    }

    #[test]
    fn config_defaults_and_proximity_gating() {
        let mut cfg = Config::default();
        assert!(cfg.sprint_indoors);
        assert!(cfg.hotel_fast_travel);
        assert!(cfg.lobby_auto_prompt);
        assert!(cfg.map_blips);
        assert!(cfg.floor_settle_guard);
        assert!(cfg.proximity_warps_active());

        cfg.lobby_auto_prompt = false;
        assert!(!cfg.proximity_warps_active());

        cfg.lobby_auto_prompt = true;
        cfg.hotel_fast_travel = false;
        assert!(!cfg.proximity_warps_active());
    }

    #[test]
    fn bool_arg_parser_accepts_standard_tokens() {
        assert_eq!(config::parse_bool_arg("on"), Some(true));
        assert_eq!(config::parse_bool_arg("TRUE"), Some(true));
        assert_eq!(config::parse_bool_arg("1"), Some(true));
        assert_eq!(config::parse_bool_arg("off"), Some(false));
        assert_eq!(config::parse_bool_arg("False"), Some(false));
        assert_eq!(config::parse_bool_arg("0"), Some(false));
        assert_eq!(config::parse_bool_arg("maybe"), None);
    }

    #[test]
    fn ch4_hotel_proximity_and_contextual_lobby_room_warps() {
        // Standing at Lobby Elevator A -> triggers warp to Suite 701.
        let trig_a = detect_warp_trigger(HOTEL_ELEVATOR_A, &[]).expect("elevator A trigger");
        assert_eq!(trig_a.destination, HOTEL_SUITE_701);

        // Standing at 7th floor hallway door -> enters Suite 701.
        let trig_hall = detect_warp_trigger(HOTEL_HALLWAY_DOOR, &[]).expect("hallway trigger");
        assert_eq!(trig_hall.destination, HOTEL_SUITE_701);

        // Standing at Suite 701 exit -> warps down to Lobby Elevator B.
        let trig_exit = detect_warp_trigger(HOTEL_SUITE_701, &[]).expect("suite exit trigger");
        assert_eq!(trig_exit.destination, HOTEL_ELEVATOR_B);

        // Anywhere across the hotel lobby (15 m away from elevators, same ground elevation) -> LobbyToRoom.
        let lobby_mid = Vec3::new(1965.0, 1595.0, 4.6);
        let cw_lobby = resolve_contextual_warp(Some(lobby_mid), &[]);
        assert_eq!(cw_lobby.direction, TravelDirection::LobbyToRoom);
        assert_eq!(cw_lobby.destination, HOTEL_SUITE_701);

        // Anywhere inside Suite 701 (10 m away from exit door, 7th floor elevation) -> RoomToLobby.
        let suite_bed = Vec3::new(2009.0, 1592.0, 25.8);
        let cw_suite = resolve_contextual_warp(Some(suite_bed), &[]);
        assert_eq!(cw_suite.direction, TravelDirection::RoomToLobby);
        assert_eq!(cw_suite.destination, HOTEL_ELEVATOR_B);

        // Far across Leonida -> defaults to Ch.4 Suite 701.
        let far = Vec3::new(-2351.0, -5522.0, 8.4);
        let cw_far = resolve_contextual_warp(Some(far), &[]);
        assert_eq!(cw_far.direction, TravelDirection::DefaultToSuite);
        assert_eq!(cw_far.destination, HOTEL_SUITE_701);
    }

    #[test]
    fn custom_lobby_room_links_match_both_directions() {
        let links = alloc::vec![LobbyRoomLink {
            house_id: String::from("sunlite"),
            building_name: String::from("Sunlite Motel"),
            lobby: Vec3::new(1910.0, 410.0, 3.0),
            room: Vec3::new(1914.7, 415.5, 11.5),
        }];

        // At custom lobby -> trigger & contextual warp point to upstairs room.
        let t_up = detect_warp_trigger(Vec3::new(1911.0, 410.5, 3.0), &links).expect("custom lobby trigger");
        assert_eq!(t_up.destination, links[0].room);
        let cw_up = resolve_contextual_warp(Some(Vec3::new(1902.0, 405.0, 3.2)), &links);
        assert_eq!(cw_up.direction, TravelDirection::LobbyToRoom);
        assert_eq!(cw_up.destination, links[0].room);

        // At custom upstairs room -> trigger & contextual warp point down to lobby.
        let t_dn = detect_warp_trigger(Vec3::new(1915.0, 415.0, 11.5), &links).expect("custom room trigger");
        assert_eq!(t_dn.destination, links[0].lobby);
        let cw_dn = resolve_contextual_warp(Some(Vec3::new(1920.0, 418.0, 11.7)), &links);
        assert_eq!(cw_dn.direction, TravelDirection::RoomToLobby);
        assert_eq!(cw_dn.destination, links[0].lobby);
    }

    #[test]
    fn floor_settle_guard_detects_vertical_drop_only() {
        let target = HOTEL_SUITE_701;
        assert!(!needs_floor_rescue(Vec3::new(target.x + 1.0, target.y, target.z - 0.5), target));
        assert!(needs_floor_rescue(Vec3::new(target.x + 0.5, target.y, target.z - 3.0), target));
        assert!(!needs_floor_rescue(Vec3::new(target.x + 20.0, target.y, target.z - 5.0), target));
    }

    #[test]
    fn indoor_sprint_masks_clear_only_locomotion_bits() {
        // Uninitialized engine global (all-ones) falls back safely to verified baseline mask.
        let mask = effective_sprint_mask([u32::MAX, u32::MAX, u32::MAX]);
        assert_eq!(mask, SPRINT_RESTRICT_MASK_BASE);

        // Preserves unrelated weapon restriction bits in w0/w1/w2 while stripping sprint bits.
        let weapon_bits = [0x08C0_0000, 0x0800_8000, 0x0000_0200];
        let combined = [
            weapon_bits[0] | SPRINT_RESTRICT_MASK_BASE[0],
            weapon_bits[1] | SPRINT_RESTRICT_MASK_BASE[1],
            weapon_bits[2] | SPRINT_RESTRICT_MASK_BASE[2],
        ];
        let (cleared, changed) = clear_sprint_cache_bits(combined, mask);
        assert!(changed);
        assert_eq!(cleared, weapon_bits);

        // Motion cap clearing preserves outdoor bits (e.g., bit 21 = 0x0020_0000).
        let outdoor_flag = 0x0020_0000;
        let (next_mot, mot_changed) = clear_motion_cap_bits(outdoor_flag | MOTION_LOCO_CAP_MASK);
        assert!(mot_changed);
        assert_eq!(next_mot, outdoor_flag);
    }
}
