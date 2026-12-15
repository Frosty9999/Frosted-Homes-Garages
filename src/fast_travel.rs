//! Instant Hotel Lobby <-> Room Elevator-Skip Fast Travel.
//!
//! Provides instant bidirectional travel between hotel/apartment lobbies and upstairs rooms/suites
//! (skipping elevators and stairwells) for:
//! - Built-in **Ch.4 Hotel (Vice Beach)**: Lobby Elevators A & B + Lobby Zone `<->` Suite 701 +
//!   7th-Floor Hallway Door.
//! - Any **user-linked Lobby <-> Room pair** recorded on any built-in motel/apartment or custom
//!   safehouse (`lobby.<house_id>` in the mod's store).
//!
//! Includes a non-blocking **Interior Floor Settle Guard** so warping between elevations never
//! drops the player through a slowly streaming interior floor.

use alloc::format;
use alloc::string::{String, ToString};

use viper::{Game, Vec3};

pub const HOTEL_SUITE_ID: &str = "ch4_hotel_suite_701";
pub const HOTEL_LOBBY_ID: &str = "ch4_hotel_lobby";

/// Verified in-game coordinates for Chapter 4 Hotel (Suite 701 <-> Ground Floor Lobby).
pub const HOTEL_ELEVATOR_A: Vec3 = Vec3::new(1945.09, 1586.60, 4.54);
pub const HOTEL_ELEVATOR_B: Vec3 = Vec3::new(1987.31, 1588.54, 4.54);
pub const HOTEL_LOBBY_CENTER: Vec3 = Vec3::new(1966.20, 1587.57, 4.54);
pub const HOTEL_HALLWAY_DOOR: Vec3 = Vec3::new(1999.33, 1585.46, 25.72);
pub const HOTEL_SUITE_701: Vec3 = Vec3::new(2001.47, 1588.82, 25.72);

pub const ELEVATOR_RADIUS: f32 = 4.0;
pub const HALLWAY_DOOR_RADIUS: f32 = 3.0;
pub const SUITE_EXIT_RADIUS: f32 = 3.0;
pub const CUSTOM_LINK_RADIUS: f32 = 3.5;

/// Broad zone radii used by contextual menu/hotkey/command Lobby <-> Room detection so pressing
/// the shortcut anywhere inside the lobby or suite warps cleanly without standing on the exact door.
pub const HOTEL_LOBBY_ZONE_XY: f32 = 42.0;
pub const HOTEL_SUITE_ZONE_XY: f32 = 32.0;
pub const CUSTOM_ZONE_XY: f32 = 24.0;
pub const SAME_FLOOR_MAX_DZ: f32 = 5.5;

pub const WARP_COOLDOWN_MS: u64 = 2500;
/// How long (ms) the floor settle guard watches after a vertical warp.
pub const FLOOR_SETTLE_WINDOW_MS: u64 = 350;
/// Maximum allowed vertical drop during floor streaming before re-snapping to destination.
pub const FLOOR_SETTLE_DROP_M: f32 = 1.75;

/// A linked lobby <-> room pair on a safehouse/hotel.
#[derive(Clone, Debug, PartialEq)]
pub struct LobbyRoomLink {
    pub house_id: String,
    pub building_name: String,
    pub lobby: Vec3,
    pub room: Vec3,
}

/// A resolved proximity trigger zone (for `[E]` / D-Pad Right prompts).
#[derive(Clone, Debug, PartialEq)]
pub struct WarpTrigger {
    pub key: String,
    pub label: String,
    pub prompt: String,
    pub destination: Vec3,
    pub arrived_msg: String,
}

/// Direction of a contextual Lobby <-> Room fast-travel action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TravelDirection {
    LobbyToRoom,
    RoomToLobby,
    DefaultToSuite,
}

/// A resolved contextual fast-travel jump (used by menu shortcut, hotkey, and `safe_warp`).
#[derive(Clone, Debug, PartialEq)]
pub struct ContextualWarp {
    pub direction: TravelDirection,
    pub menu_label: String,
    pub menu_detail: String,
    pub destination: Vec3,
    pub arrived_msg: String,
}

/// Active post-warp interior floor settle guard state.
#[derive(Clone, Copy, Debug)]
pub struct PendingSettle {
    pub target: Vec3,
    pub until_ms: u64,
    pub rescues: u8,
}

#[inline]
pub fn dist_xy(a: Vec3, b: Vec3) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let sq = dx * dx + dy * dy;
    if sq <= 0.0 || !sq.is_finite() {
        return 0.0;
    }
    // Newton-Raphson sqrt in no_std.
    let mut x = sq;
    let mut i = 0;
    while i < 8 {
        x = 0.5 * (x + sq / x);
        i += 1;
    }
    x
}

/// Reads a custom lobby coordinate stored under `lobby.<house_id>`.
pub fn custom_lobby(g: &Game<'_>, house_id: &str) -> Option<Vec3> {
    g.store().get_vec3(&format!("lobby.{house_id}"))
}

/// Saves a custom lobby coordinate for `house_id`.
pub fn set_custom_lobby(g: &Game<'_>, house_id: &str, at: Vec3) -> viper::Result<()> {
    g.store().set_vec3(&format!("lobby.{house_id}"), at)
}

/// Clears any custom lobby coordinate for `house_id`.
pub fn clear_custom_lobby(g: &Game<'_>, house_id: &str) {
    g.store().remove(&format!("lobby.{house_id}"));
}

/// Detects the closest proximity Lobby <-> Room warp trigger at `here` (built-in Ch.4 Hotel
/// elevators/doors plus any user-linked custom lobby<->room pairs).
pub fn detect_warp_trigger(here: Vec3, custom_links: &[LobbyRoomLink]) -> Option<WarpTrigger> {
    let mut best: Option<(f32, WarpTrigger)> = None;

    let built_ins = [
        (
            "ch4_elev_a",
            "Ch.4 Hotel Lobby Elevator A",
            "Press [E] or D-Pad Right to instant-warp to Suite 701",
            HOTEL_ELEVATOR_A,
            ELEVATOR_RADIUS,
            HOTEL_SUITE_701,
            "Arrived at Ch.4 Hotel - Suite 701",
        ),
        (
            "ch4_elev_b",
            "Ch.4 Hotel Lobby Elevator B",
            "Press [E] or D-Pad Right to instant-warp to Suite 701",
            HOTEL_ELEVATOR_B,
            ELEVATOR_RADIUS,
            HOTEL_SUITE_701,
            "Arrived at Ch.4 Hotel - Suite 701",
        ),
        (
            "ch4_hall_door",
            "7th Floor Hallway Door",
            "Press [E] or D-Pad Right to enter Suite 701",
            HOTEL_HALLWAY_DOOR,
            HALLWAY_DOOR_RADIUS,
            HOTEL_SUITE_701,
            "Entered Ch.4 Hotel - Suite 701",
        ),
        (
            "ch4_suite_exit",
            "Suite 701 Exit",
            "Press [E] or D-Pad Right to instant-warp to Hotel Lobby",
            HOTEL_SUITE_701,
            SUITE_EXIT_RADIUS,
            HOTEL_ELEVATOR_B,
            "Warped down to Ch.4 Hotel - Lobby",
        ),
    ];

    for (key, label, prompt, pos, radius, dst, msg) in built_ins {
        let d = here.distance(pos);
        if d <= radius && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((
                d,
                WarpTrigger {
                    key: key.to_string(),
                    label: label.to_string(),
                    prompt: prompt.to_string(),
                    destination: dst,
                    arrived_msg: msg.to_string(),
                },
            ));
        }
    }

    for link in custom_links {
        let d_lobby = here.distance(link.lobby);
        if d_lobby <= CUSTOM_LINK_RADIUS && best.as_ref().is_none_or(|(bd, _)| d_lobby < *bd) {
            best = Some((
                d_lobby,
                WarpTrigger {
                    key: format!("custom_lobby_{}", link.house_id),
                    label: format!("{} Lobby", link.building_name),
                    prompt: format!(
                        "Press [E] or D-Pad Right to warp to {}",
                        link.building_name
                    ),
                    destination: link.room,
                    arrived_msg: format!("Warped to {}", link.building_name),
                },
            ));
        }
        let d_room = here.distance(link.room);
        if d_room <= CUSTOM_LINK_RADIUS && best.as_ref().is_none_or(|(bd, _)| d_room < *bd) {
            best = Some((
                d_room,
                WarpTrigger {
                    key: format!("custom_room_{}", link.house_id),
                    label: format!("{} Exit", link.building_name),
                    prompt: format!(
                        "Press [E] or D-Pad Right to warp to {} Lobby",
                        link.building_name
                    ),
                    destination: link.lobby,
                    arrived_msg: format!("Warped to {} Lobby", link.building_name),
                },
            ));
        }
    }

    best.map(|(_, t)| t)
}

/// Resolves the best contextual Lobby <-> Room fast-travel jump for the player's current position:
/// - Standing anywhere in Ch.4 Hotel Lobby -> instant warp up to Suite 701
/// - Standing anywhere in Ch.4 Hotel Suite 701 / 7th floor -> instant warp down to Lobby
/// - Standing near any custom-linked Lobby or Room -> instant warp to the paired destination
/// - Anywhere else -> quick jump to Ch.4 Hotel Suite 701
pub fn resolve_contextual_warp(here: Option<Vec3>, custom_links: &[LobbyRoomLink]) -> ContextualWarp {
    if let Some(pos) = here {
        // 1. Check built-in Ch.4 Hotel Lobby vs Suite 701 zones (distinguished cleanly by Z!).
        let dz_suite = (pos.z - HOTEL_SUITE_701.z).abs();
        let dz_lobby = (pos.z - HOTEL_LOBBY_CENTER.z).abs();
        let near_suite = dz_suite <= SAME_FLOOR_MAX_DZ
            && (dist_xy(pos, HOTEL_SUITE_701) <= HOTEL_SUITE_ZONE_XY
                || dist_xy(pos, HOTEL_HALLWAY_DOOR) <= HOTEL_SUITE_ZONE_XY);
        let near_lobby = dz_lobby <= SAME_FLOOR_MAX_DZ
            && (dist_xy(pos, HOTEL_LOBBY_CENTER) <= HOTEL_LOBBY_ZONE_XY
                || dist_xy(pos, HOTEL_ELEVATOR_A) <= HOTEL_LOBBY_ZONE_XY
                || dist_xy(pos, HOTEL_ELEVATOR_B) <= HOTEL_LOBBY_ZONE_XY);

        if near_suite && (!near_lobby || dz_suite <= dz_lobby) {
            return ContextualWarp {
                direction: TravelDirection::RoomToLobby,
                menu_label: String::from("Instant Warp -> Hotel Lobby"),
                menu_detail: String::from("Ch.4 Suite 701 -> Lobby"),
                destination: HOTEL_ELEVATOR_B,
                arrived_msg: String::from("Warped down to Ch.4 Hotel - Lobby"),
            };
        }
        if near_lobby {
            return ContextualWarp {
                direction: TravelDirection::LobbyToRoom,
                menu_label: String::from("Instant Warp -> Suite 701"),
                menu_detail: String::from("Ch.4 Lobby -> 7th Floor"),
                destination: HOTEL_SUITE_701,
                arrived_msg: String::from("Warped up to Ch.4 Hotel - Suite 701"),
            };
        }

        // 2. Check user-linked Lobby <-> Room pairs (closest matching zone wins).
        let mut best_custom: Option<(f32, ContextualWarp)> = None;
        for link in custom_links {
            let d_room_xy = dist_xy(pos, link.room);
            let dz_room = (pos.z - link.room.z).abs();
            let d_lobby_xy = dist_xy(pos, link.lobby);
            let dz_lobby = (pos.z - link.lobby.z).abs();

            let in_room = d_room_xy <= CUSTOM_ZONE_XY && dz_room <= SAME_FLOOR_MAX_DZ;
            let in_lobby = d_lobby_xy <= CUSTOM_ZONE_XY && dz_lobby <= SAME_FLOOR_MAX_DZ;

            if in_room && (!in_lobby || pos.distance(link.room) <= pos.distance(link.lobby)) {
                let d = pos.distance(link.room);
                if best_custom.as_ref().is_none_or(|(bd, _)| d < *bd) {
                    best_custom = Some((
                        d,
                        ContextualWarp {
                            direction: TravelDirection::RoomToLobby,
                            menu_label: format!("Instant Warp -> {} Lobby", link.building_name),
                            menu_detail: String::from("Room -> Lobby"),
                            destination: link.lobby,
                            arrived_msg: format!("Warped down to {} Lobby", link.building_name),
                        },
                    ));
                }
            } else if in_lobby {
                let d = pos.distance(link.lobby);
                if best_custom.as_ref().is_none_or(|(bd, _)| d < *bd) {
                    best_custom = Some((
                        d,
                        ContextualWarp {
                            direction: TravelDirection::LobbyToRoom,
                            menu_label: format!("Instant Warp -> {}", link.building_name),
                            menu_detail: String::from("Lobby -> Room"),
                            destination: link.room,
                            arrived_msg: format!("Warped up to {}", link.building_name),
                        },
                    ));
                }
            }
        }
        if let Some((_, warp)) = best_custom {
            return warp;
        }
    }

    ContextualWarp {
        direction: TravelDirection::DefaultToSuite,
        menu_label: String::from("Instant Hotel Warp -> Suite 701"),
        menu_detail: String::from("Ch.4 Hotel"),
        destination: HOTEL_SUITE_701,
        arrived_msg: String::from("Warped to Ch.4 Hotel - Suite 701"),
    }
}

/// Checks whether a player who just warped vertically slipped below the streaming floor and needs
/// a re-snap to `target`.
#[inline]
pub fn needs_floor_rescue(cur: Vec3, target: Vec3) -> bool {
    let xy = dist_xy(cur, target);
    xy < 6.0 && cur.z < target.z - FLOOR_SETTLE_DROP_M
}
