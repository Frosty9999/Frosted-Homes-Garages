//! The Vehicle Garage: a personal 10-slot garage with two faces (Driveway and Garage).
//!
//! Cars are stored as data in this mod's own store keys (`garage.slot.<0..9>`, see [`crate::slots`]),
//! never as parked entities. Each occupied slot keeps its model hash (u64), the player-assigned name
//! and the primary, secondary and pearl paint item hashes.
//!
//! The lot always shows **one** car: the one belonging to the selected slot. The 10-card dropdown
//! is a preview selector — picking a slot replaces the car in the lot with that slot's car — so the
//! garage behaves like a showroom rather than a list of records.
//!
//! The shown car stays out while the player is within [`LEAVE_RADIUS`] of the face; leaving the
//! area puts it back into the garage. Opening the menu never removes it.
//!
//! - **Driveway face** ([`crate::driveway`]): one spot at the nearest claimed safehouse's recorded
//!   driveway, from this mod's own house list. Every slot stands in that same spot, so switching
//!   slots replaces the car there.
//! - **Garage face** ([`crate::indoor`]): an indoor spot the player records with *Set garage
//!   location here*.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::menu::{Input, Menu, Page, Row};
use viper::{Blip, Error, Flow, Game, Model, Result, ScriptHandle, Vec3};

use crate::driveway;
use crate::indoor;
use crate::paint;
use crate::slots;
use crate::slots::{SlotCar, SLOTS};

/// How long a spawn waits for a car's model hash to stream in before giving up.
const MODEL_WAIT_MS: u64 = 5000;

/// How far from the face the shown car stays out. Leaving this radius puts it back in the garage.
const LEAVE_RADIUS: f32 = 150.0;

/// How near the face the garage prompt is offered.
const PROMPT_RADIUS: f32 = 20.0;

/// The button prompt that retrieves the selected car while the player stands at the lot.
pub const PROMPT_GARAGE: &str = "garage_retrieve";

pub const PAGE_HOME: u32 = 8;
pub const PAGE_DRIVEWAY: u32 = 9;
pub const PAGE_GARAGE: u32 = 10;
pub const PAGE_PICK: u32 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Driveway,
    Garage,
}

/// The one car the lot displays: which slot it belongs to, which face's lot it stands in, its
/// script handle and the blip that follows it on the map.
///
/// Exactly one car is tracked at a time, and it is always the car that is physically out — so
/// storing or forgetting another slot can never leave a displayed car untracked.
#[derive(Clone, Copy)]
struct Shown {
    slot: u8,
    face: Face,
    handle: ScriptHandle,
    blip: Option<Blip>,
}

pub struct State {
    selected: u8,
    face: Face,
    /// The selected slot whose second swap slot is being chosen from the 10-card dropdown.
    swapping: Option<u8>,
    /// The car in the lot, if one is out.
    shown: Option<Shown>,
    /// The slot being spawned while its model streams in, and when that started.
    pending: Option<u8>,
    pending_at: u64,
    /// Cars the game is still removing: parked out of the way and no longer tracked, with when
    /// they were sent away. A spawn waits for these to be gone so the new car isn't shoved aside
    /// by the old one, which is what put two cars side by side.
    clearing: Vec<(ScriptHandle, u64)>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            selected: 0,
            face: Face::Driveway,
            swapping: None,
            shown: None,
            pending: None,
            pending_at: 0,
            clearing: Vec::new(),
        }
    }
}

pub type Shared = Rc<RefCell<State>>;

/// The main page row's detail: the selected slot and its car ("slot 3 · Blue Banshee").
pub fn detail(g: &Game<'_>, state: &Shared) -> String {
    let selected = state.borrow().selected;
    match slots::load(g, selected) {
        Some(car) => format!("slot {} · {}", selected as usize + 1, car.name),
        None => format!("slot {} · Empty", selected as usize + 1),
    }
}

/// The garage's home page: its two faces.
pub fn home_page(g: &Game<'_>, state: &Shared) -> Page {
    let detail = detail(g, state);
    let rows = vec![
        Row::submenu("Driveway face")
            .detail(detail.clone())
            .description("One spot at your claimed safehouse's recorded driveway: the selected car stands there, the dropdown swaps which car stands in it"),
        Row::submenu("Garage face")
            .detail(detail)
            .description("Indoor spot you record with Set garage location here: the selected car stands there, the dropdown swaps which car stands in it"),
    ];
    Page::new(PAGE_HOME, "Vehicle Garage", rows)
}

/// One of the two faces: the shown car, the slot picker, store, forget, swap and (on the Garage
/// face) recording the spot. There is no separate retrieve row: picking a slot brings its car out.
pub fn face_page(g: &Game<'_>, state: &Shared, face: Face) -> Result<Page> {
    let selected = state.borrow().selected;
    let car = slots::load(g, selected);
    let slot_no = selected as usize + 1;
    let label = match &car {
        Some(c) => format!("Preview: {}", c.name),
        None => format!("Preview: slot {slot_no} · Empty"),
    };
    let forget_detail = if car.is_some() { "delete slot data" } else { "Empty" };
    let forget_desc = "Removes only this slot's data (its shown car first, never the car you're driving); the slot stays Empty and selectable";
    let swap_detail = if car.is_some() { "choose a slot" } else { "Empty" };
    let swap_desc = "Choose a second slot from the 10-card dropdown to exchange the cars, or move this car into an Empty slot";
    match face {
        Face::Driveway => {
            let claimed = driveway::claimed(g);
            let (title, pick_detail, pick_desc, record_detail) = match &claimed {
                None => (
                    String::from("Driveway · no claimed safehouse"),
                    format!("slot {slot_no} · no claimed safehouse"),
                    "No claimed safehouse: claim one first; the Driveway lot is unavailable",
                    String::from("no claimed safehouse"),
                ),
                Some(safe) => {
                    let recorded = driveway::load(g, &safe.id);
                    let pick_detail = match &car {
                        Some(c) => format!("slot {slot_no} · {} · {}", c.name, safe.name),
                        None => format!("slot {slot_no} · Empty · {}", safe.name),
                    };
                    match recorded {
                        None => (
                            format!("Driveway · {}", safe.name),
                            pick_detail,
                            "Stand where the cars should stand and use Set driveway here",
                            String::from("not set"),
                        ),
                        Some(spot) => (
                            format!("Driveway · {}", safe.name),
                            pick_detail,
                            "Pick any slot from the 10-card dropdown; the lot then shows that car",
                            if spot.interior == 0 {
                                String::from("outside")
                            } else {
                                format!("interior {}", spot.interior)
                            },
                        ),
                    }
                }
            };
            let rows = vec![
                Row::submenu(label).detail(pick_detail).description(pick_desc),
                Row::action("Store the car you're driving")
                    .detail(if car.is_some() { "replaces this slot" } else { "name it" })
                    .description("Saves the car you're in into the selected slot, then removes it once you step out"),
                Row::action("Forget this car")
                    .detail(forget_detail)
                    .description(forget_desc),
                Row::action("Swap this slot")
                    .detail(swap_detail)
                    .description(swap_desc),
                Row::action("Set driveway here")
                    .detail(record_detail)
                    .description("Records your current position and heading as this safehouse's driveway, where its cars stand"),
            ];
            Ok(Page::new(PAGE_DRIVEWAY, title, rows))
        }
        Face::Garage => {
            let location = indoor::load(g);
            let (title, pick_detail, pick_desc, record_detail) = match &location {
                None => (
                    String::from("Garage · no location recorded"),
                    format!("slot {slot_no} · no garage location"),
                    "No garage location recorded: stand indoors and use Set garage location here",
                    String::from("not set"),
                ),
                Some(loc) => (
                    format!("Garage · interior {}", loc.interior),
                    match &car {
                        Some(c) => format!("slot {slot_no} · {}", c.name),
                        None => format!("slot {slot_no} · Empty"),
                    },
                    "Pick any slot from the 10-card dropdown; the lot then shows that car",
                    format!("interior {}", loc.interior),
                ),
            };
            let rows = vec![
                Row::submenu(label).detail(pick_detail).description(pick_desc),
                Row::action("Store the car you're driving")
                    .detail(if car.is_some() { "replaces this slot" } else { "name it" })
                    .description("Saves the car you're in into the selected slot, then removes it once you step out"),
                Row::action("Forget this car")
                    .detail(forget_detail)
                    .description(forget_desc),
                Row::action("Swap this slot")
                    .detail(swap_detail)
                    .description(swap_desc),
                Row::action("Set garage location here")
                    .detail(record_detail)
                    .description("Records your current indoor position and heading for the Garage face"),
            ];
            Ok(Page::new(PAGE_GARAGE, title, rows))
        }
    }
}

/// The 10-card dropdown: always all 10 slots, in fixed order, empty ones selectable. Picking one
/// previews that slot's car in the lot.
fn pick_page(g: &Game<'_>, state: &Shared, swapping: bool) -> Page {
    let source = state.borrow().swapping;
    let selected = state.borrow().selected;
    let shown = state.borrow().shown;
    let mut rows: Vec<Row> = Vec::with_capacity(SLOTS);
    for i in 0..SLOTS {
        let slot = i as u8;
        let car = slots::load(g, slot);
        let in_lot = shown.is_some_and(|s| s.slot == slot);
        let (label, detail, description) = match car {
            Some(c) => (
                c.name,
                if in_lot {
                    format!("slot {} · in the lot", i + 1)
                } else if slot == selected {
                    format!("slot {} · previewed", i + 1)
                } else {
                    format!("slot {}", i + 1)
                },
                "Preview this car in the lot",
            ),
            None => (
                String::from("Empty"),
                format!("slot {}", i + 1),
                "Empty slot; still selectable",
            ),
        };
        let description = match (swapping, source) {
            (true, Some(src)) if slot == src => {
                String::from("Current slot; pick another slot to swap with")
            }
            (true, Some(src)) => format!("Choose this slot for the swap with slot {}", src as usize + 1),
            _ => String::from(description),
        };
        rows.push(Row::action(label).detail(detail).description(description));
    }
    let title = if swapping {
        "Swap with a slot (10 cards)"
    } else {
        "Choose a slot (10 cards)"
    };
    Page::new(PAGE_PICK, title, rows)
}

/// Rebuilds the open page's rows after the lot, the store or the location changed.
fn refresh(g: &Game<'_>, state: &Shared, menu: &mut Menu) -> Result<()> {
    let page = menu.page().map(|p| p.id);
    let rows = match page {
        Some(PAGE_HOME) => Some(home_page(g, state).rows),
        Some(PAGE_DRIVEWAY) => Some(face_page(g, state, Face::Driveway)?.rows),
        Some(PAGE_GARAGE) => Some(face_page(g, state, Face::Garage)?.rows),
        Some(PAGE_PICK) => {
            let swapping = state.borrow().swapping.is_some();
            Some(pick_page(g, state, swapping).rows)
        }
        _ => None,
    };
    if let Some(rows) = rows {
        if let Some(page) = menu.page_mut() {
            page.set_rows(rows);
        }
    }
    Ok(())
}

/// The menu opened: forget any half-started swap. The shown car is left exactly as it is.
pub fn opened(state: &Shared) {
    state.borrow_mut().swapping = None;
}

/// The garage face whose spot the player is standing at, if any.
///
/// The indoor spot wins when both are somehow in reach: it is the more deliberate of the two, and
/// a recorded garage is normally inside the house the driveway belongs to.
pub fn face_at(g: &Game<'_>) -> Option<Face> {
    let me = g.player().ok()?;
    let at = me.position().ok()?;
    let near = |spot: Vec3| at.distance(spot) <= PROMPT_RADIUS;
    if indoor::load(g).is_some_and(|location| near(location.at)) {
        return Some(Face::Garage);
    }
    let safe = driveway::claimed(g)?;
    let spot = driveway::load(g, &safe.id)?;
    near(spot.at).then_some(Face::Driveway)
}

/// Opens the garage at the spot the player is standing at, or `None` when they are not at one, so
/// the menu lands on the cars instead of the top of the list.
pub fn open_here(g: &Game<'_>, state: &Shared) -> Result<Option<Page>> {
    let Some(face) = face_at(g) else {
        return Ok(None);
    };
    state.borrow_mut().face = face;
    state.borrow_mut().swapping = None;
    sync(g, state)?;
    Ok(Some(face_page(g, state, face)?))
}

/// The menu closed: forget any half-started swap. The shown car is left exactly as it is.
pub fn closed(state: &Shared) {
    state.borrow_mut().swapping = None;
}

/// Handles a selected row on one of the garage's pages.
pub fn selected(g: &Game<'_>, menu: &mut Menu, state: &Shared, page: u32, row: usize) -> Result<()> {
    match page {
        PAGE_HOME => match row {
            0 => {
                state.borrow_mut().face = Face::Driveway;
                sync(g, state)?;
                let page = face_page(g, state, Face::Driveway)?;
                menu.push(page);
            }
            1 => {
                state.borrow_mut().face = Face::Garage;
                sync(g, state)?;
                let page = face_page(g, state, Face::Garage)?;
                menu.push(page);
            }
            _ => {}
        },
        PAGE_DRIVEWAY | PAGE_GARAGE => {
            // Row 3 is Swap on both faces; choosing anything else abandons a half-started swap.
            if row != 3 {
                state.borrow_mut().swapping = None;
            }
            match row {
                0 => menu.push(pick_page(g, state, false)),
                1 => {
                    // The text prompt can't be shown while the mod's menu is open: close it
                    // first, then ask for the name.
                    menu.close();
                    return store(g, state);
                }
                2 => {
                    forget_selected(g, state)?;
                    refresh(g, state, menu)?;
                }
                3 => {
                    start_swap(g, state)?;
                    menu.push(pick_page(g, state, true));
                }
                4 if page == PAGE_GARAGE => {
                    record_garage_location(g, state)?;
                    refresh(g, state, menu)?;
                }
                4 if page == PAGE_DRIVEWAY => {
                    record_driveway(g, state)?;
                    refresh(g, state, menu)?;
                }
                _ => {}
            }
        }
        PAGE_PICK => {
            if row < SLOTS {
                let target = row as u8;
                let swapping = state.borrow().swapping;
                if let Some(source) = swapping {
                    let result = finish_swap(g, state, source, target);
                    state.borrow_mut().swapping = None;
                    let _ = menu.input(Input::Back);
                    if result.is_ok() {
                        let _ = sync(g, state);
                    }
                    refresh(g, state, menu)?;
                    result?;
                } else {
                    let previous = state.borrow().selected;
                    if target != previous {
                        state.borrow_mut().selected = target;
                        // Preview: the lot now shows the picked slot's car.
                        if let Err(e) = sync(g, state) {
                            state.borrow_mut().selected = previous;
                            return Err(e);
                        }
                    }
                    let _ = menu.input(Input::Back);
                    refresh(g, state, menu)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

// ---- The lot ------------------------------------------------------------------------------------

/// Where the face's lot is, when the face is usable.
///
/// The Driveway lot is the recorded driveway of the nearest claimed safehouse: a house with none
/// recorded has no lot, so nothing is dropped on ground the player never chose.
fn face_anchor(g: &Game<'_>, face: Face) -> Option<Vec3> {
    match face {
        Face::Driveway => driveway::claimed(g)
            .and_then(|safe| driveway::load(g, &safe.id))
            .map(|spot| spot.at),
        Face::Garage => indoor::load(g).map(|location| location.at),
    }
}

/// Keeps the lot showing the selected slot's car.
///
/// A car that is already the right one for this face is left alone — opening the menu, entering the
/// face or re-reading the page never removes it. Otherwise the shown car is put away and the
/// selected slot's car is spawned in its place.
fn sync(g: &Game<'_>, state: &Shared) -> Result<()> {
    let face = state.borrow().face;
    let selected = state.borrow().selected;
    let shown = state.borrow().shown;
    if let Some(s) = shown {
        let alive = g.entity_from_handle(s.handle).is_ok();
        if !alive {
            // Destroyed, or removed by the game: stop tracking it.
            if let Some(blip) = s.blip {
                let _ = g.remove_blip(blip);
            }
            state.borrow_mut().shown = None;
        } else if s.face == face && s.slot == selected {
            return Ok(());
        } else {
            put_away(g, state)?;
        }
    }
    if slots::load(g, selected).is_none() || face_anchor(g, face).is_none() {
        return Ok(());
    }
    start_spawn(g, state, selected, face)
}

/// Removes the shown car from the world and stops tracking it.
///
/// The game removes a vehicle a frame or two after being asked, so the car is first moved far out
/// of the way: a car still standing at the spot would collide with the one replacing it and shove
/// it aside, which is what left two cars side by side. The handle is remembered until the game is
/// done with it, so the next spawn can wait for the spot to be clear.
fn put_away(g: &Game<'_>, state: &Shared) -> Result<()> {
    let Some(shown) = state.borrow().shown else {
        return Ok(());
    };
    if player_driving(g, shown.handle) {
        return Err(Error::Refused(
            "get out of the shown car before switching to another slot",
        ));
    }
    if let Some(blip) = shown.blip {
        let _ = g.remove_blip(blip);
    }
    state.borrow_mut().shown = None;
    // Out of the world before it is asked to go, so it can't be in the way meanwhile.
    if let Ok(entity) = g.entity_from_handle(shown.handle) {
        let _ = entity.set_position(Vec3::new(0.0, 0.0, GONE_Z));
    }
    if delete_vehicle(g, shown.handle).is_err() {
        viper::log!("garage: the game would not remove the car leaving the lot");
    }
    state.borrow_mut().clearing.push((shown.handle, g.now_ms()));
    Ok(())
}

/// How far below the map a car being removed is parked, out of the way of anything.
const GONE_Z: f32 = -1000.0;

/// How long to wait for the game to finish removing a car before spawning the next one anyway.
const CLEAR_WAIT_MS: u64 = 1500;

/// Whether cars sent away are all gone; anything the game has dropped is forgotten, and one the
/// game keeps for too long is given up on so a spawn is never blocked forever.
fn spot_is_clear(g: &Game<'_>, state: &Shared) -> bool {
    let now = g.now_ms();
    let mut st = state.borrow_mut();
    st.clearing.retain(|&(handle, at)| {
        let waited = now.saturating_sub(at);
        // Still there and not yet given up on: wait.
        g.entity_from_handle(handle).is_ok() && waited < CLEAR_WAIT_MS
    });
    st.clearing.is_empty()
}

/// Starts spawning the selected slot's car, once its model has streamed in.
fn start_spawn(g: &Game<'_>, state: &Shared, slot: u8, face: Face) -> Result<()> {
    if state.borrow().pending.is_some() {
        return Err(Error::Refused("a car is already being brought out"));
    }
    {
        let mut st = state.borrow_mut();
        st.pending = Some(slot);
        st.pending_at = g.now_ms();
    }
    let shared = Rc::clone(state);
    g.after(0, move |g| {
        let result = finish_spawn(g, &shared, slot, face);
        if result.is_err() {
            shared.borrow_mut().pending = None;
        }
        result
    });
    Ok(())
}

/// Spawns the saved car at the face's spot, applies its paints and tracks it as the shown car.
fn finish_spawn(g: &Game<'_>, state: &Shared, slot: u8, face: Face) -> Result<()> {
    if state.borrow().pending != Some(slot) {
        return Ok(());
    }
    // The car leaving the lot may still be there for a frame: spawning now would put the two
    // together and physics would shove the new one aside. Wait for the spot, then go ahead.
    if !spot_is_clear(g, state) {
        let shared = Rc::clone(state);
        g.after(120, move |g| {
            // A failure here is retried by the caller's own guard, not reported twice.
            let _ = finish_spawn(g, &shared, slot, face);
            Ok(())
        });
        return Ok(());
    }
    let Some(car) = slots::load(g, slot) else {
        state.borrow_mut().pending = None;
        return Err(Error::Refused("this slot is Empty"));
    };
    let (at, heading) = match face {
        Face::Driveway => {
            let Some(safe) = driveway::claimed(g) else {
                state.borrow_mut().pending = None;
                return Err(Error::Refused("no claimed safehouse for the Driveway lot"));
            };
            let Some(spot) = driveway::load(g, &safe.id) else {
                state.borrow_mut().pending = None;
                return Err(Error::Refused(
                    "no driveway recorded for this house (stand where the cars should stand and use Set driveway here)",
                ));
            };
            // A recorded driveway outside is the player's own position, which sits above the road;
            // drop it onto the ground. Inside an interior the floor is already under it.
            let at = if spot.interior == 0 { driveway::on_ground(g, spot.at) } else { spot.at };
            (at, spot.heading)
        }
        Face::Garage => match indoor::load(g) {
            Some(location) => {
                // An older record kept the ped's origin; make sure the car rests on the floor.
                let at = driveway::on_ground(g, location.at);
                (at, location.heading)
            }
            None => {
                state.borrow_mut().pending = None;
                return Err(Error::Refused(
                    "no garage location recorded (stand indoors and use Set garage location here)",
                ));
            }
        },
    };
    let vehicle = match g.spawn_vehicle(Model::from_hash(car.model), at, heading) {
        Ok(vehicle) => vehicle,
        Err(Error::ModelStreaming) => {
            let started = state.borrow().pending_at;
            if g.now_ms().saturating_sub(started) < MODEL_WAIT_MS {
                let shared = Rc::clone(state);
                g.after(250, move |g| {
                    let result = finish_spawn(g, &shared, slot, face);
                    if result.is_err() {
                        shared.borrow_mut().pending = None;
                    }
                    result
                });
                return Ok(());
            }
            state.borrow_mut().pending = None;
            return Err(Error::ModelNotLoaded);
        }
        Err(e) => {
            state.borrow_mut().pending = None;
            return Err(e);
        }
    };
    let handle = match vehicle.entity().handle() {
        Ok(handle) => handle,
        Err(e) => {
            let _ = vehicle.delete();
            state.borrow_mut().pending = None;
            return Err(e);
        }
    };
    if let Err(e) = paint::apply(&vehicle, &car.paints) {
        let _ = vehicle.delete();
        state.borrow_mut().pending = None;
        return Err(e);
    }
    let blip = crate::blips::blip_for_vehicle(g, &format!("{} · garage", car.name), &vehicle);
    {
        let mut st = state.borrow_mut();
        st.pending = None;
        st.shown = Some(Shown { slot, face, handle, blip });
    }
    let paints = car.paints;
    g.after(600, move |g| {
        if let Ok(entity) = g.entity_from_handle(handle) {
            if let Some(vehicle) = entity.as_vehicle() {
                if let Err(e) = paint::apply(&vehicle, &paints) {
                    viper::log!("garage: re-applying paint failed: {e:?}");
                }
                // Ground height is not the same as every vehicle model's pivot. Let the game
                // settle driveway vehicles onto their wheels once world registration has finished.
                if face == Face::Driveway {
                    match vehicle.flip_upright() {
                        Ok(()) => {
                            if let Ok(at) = vehicle.position() {
                                viper::log!(
                                    "garage: grounded driveway car at ({:.2}, {:.2}, {:.2})",
                                    at.x,
                                    at.y,
                                    at.z
                                );
                            }
                        }
                        Err(e) => viper::log!("garage: grounding driveway car failed: {e:?}"),
                    }
                }
            }
        }
        Ok(())
    });
    g.notify(&format!("{} in the lot", car.name))?;
    Ok(())
}

/// Keeps the lot honest: a car the game removed stops being tracked, a car still waiting to be
/// removed is kept out of the way, and leaving the area puts the shown car back into the garage
/// (unless the player is driving it, which makes it their car).
pub fn tick(g: &Game<'_>, state: &Shared) {
    // Cars sent away but not gone yet: keep asking, and keep them below the map so they can't be
    // in the lot or in the shot with the car replacing them.
    let clearing: Vec<ScriptHandle> = state.borrow().clearing.iter().map(|&(h, _)| h).collect();
    for handle in clearing {
        if let Ok(entity) = g.entity_from_handle(handle) {
            let _ = entity.set_position(Vec3::new(0.0, 0.0, GONE_Z));
            let _ = delete_vehicle(g, handle);
        }
    }
    let Some(shown) = state.borrow().shown else {
        return;
    };
    if g.entity_from_handle(shown.handle).is_err() {
        if let Some(blip) = shown.blip {
            let _ = g.remove_blip(blip);
        }
        state.borrow_mut().shown = None;
        return;
    }
    if player_driving(g, shown.handle) {
        return;
    }
    let Some(anchor) = face_anchor(g, shown.face) else {
        let _ = put_away(g, state);
        return;
    };
    let near = g
        .player()
        .ok()
        .and_then(|p| p.position().ok())
        .map_or(true, |at| at.distance(anchor) <= LEAVE_RADIUS);
    if !near {
        if let Err(e) = put_away(g, state) {
            viper::log!("garage: putting the shown car away failed: {e:?}");
        }
    }
}

/// Offers the garage prompt while the player stands at the lot, so the garage can be opened there
/// instead of through the main menu.
pub fn prompt(g: &Game<'_>, state: &Shared) {
    let Some(face) = face_at(g) else {
        g.withdraw_prompt(PROMPT_GARAGE);
        return;
    };
    // Standing at a spot makes that face the one the menu opens on.
    state.borrow_mut().face = face;
    let _ = g.offer_prompt(PROMPT_GARAGE, "Open the garage");
}

/// The garage prompt's action: opens the mod's menu on this garage.
///
/// A prompt can't draw a page itself, so it asks the runtime for the menu, which lands on the face
/// the player is standing at (see [`open_here`]).
pub fn prompt_action(g: &Game<'_>, state: &Shared) -> Result<()> {
    g.withdraw_prompt(PROMPT_GARAGE);
    if let Some(face) = face_at(g) {
        state.borrow_mut().face = face;
    }
    let _ = g.open_menu();
    Ok(())
}

/// Records the player's current position and heading as the nearest claimed safehouse's driveway,
/// for the Driveway face: the one spot every slot stands in is exactly where they stand.
fn record_driveway(g: &Game<'_>, state: &Shared) -> Result<()> {
    let Some(safe) = driveway::claimed(g) else {
        return Err(Error::Refused("no claimed safehouse to record a driveway for"));
    };
    let spot = driveway::spot_here(g, &safe.id)?;
    // The car in the lot stands at the old driveway, or has none: put it away and place it again.
    let _ = put_away(g, state);
    sync(g, state)?;
    g.notify(&format!(
        "{}: driveway recorded at {:.2}, {:.2}, {:.2}",
        safe.name, spot.at.x, spot.at.y, spot.at.z
    ))?;
    Ok(())
}

/// Records the player's current indoor position and heading (and the interior they are in) for the
/// Garage face, in this mod's own store keys.
fn record_garage_location(g: &Game<'_>, state: &Shared) -> Result<()> {
    let me = g.player()?;
    let Some(interior) = me.interior()? else {
        g.notify("Stand inside an interior to set the garage location")?;
        return Err(Error::Refused("stand inside an interior to set the garage location"));
    };
    // The ped's position is above the floor, so drop it onto the floor under the player.
    let at = driveway::on_ground(g, me.position()?);
    let heading = me.heading()?;
    let location = indoor::Location { at, heading, interior };
    indoor::save(g, &location)?;
    sync(g, state)?;
    g.notify(&format!("Garage location recorded (interior {interior})"))?;
    Ok(())
}

/// Forgets the selected slot: its shown car goes first (never the car the player is driving), then
/// only that slot's data, so the slot reads `Empty` again and stays selectable.
fn forget_selected(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_none() {
        return Err(Error::Refused("this slot is Empty"));
    }
    if state.borrow().shown.is_some_and(|s| s.slot == selected) {
        put_away(g, state)?;
    }
    if state.borrow().pending == Some(selected) {
        state.borrow_mut().pending = None;
    }
    if !slots::forget(g, selected)? {
        return Err(Error::Refused("this slot is Empty"));
    }
    g.notify(&format!("Slot {} forgotten", selected as usize + 1))?;
    Ok(())
}

/// Starts a swap from the selected occupied slot: the 10-card dropdown then chooses the second slot.
fn start_swap(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_none() {
        return Err(Error::Refused("this slot is Empty"));
    }
    state.borrow_mut().swapping = Some(selected);
    Ok(())
}

/// Exchanges the two slots' car data. A shown car belonging to either slot is put away first.
fn finish_swap(g: &Game<'_>, state: &Shared, source: u8, target: u8) -> Result<()> {
    if source == target {
        return Ok(());
    }
    if state
        .borrow()
        .shown
        .is_some_and(|s| s.slot == source || s.slot == target)
    {
        put_away(g, state)?;
    }
    if state.borrow().pending.is_some_and(|p| p == source || p == target) {
        state.borrow_mut().pending = None;
    }
    slots::swap(g, source, target)?;
    g.notify(&format!(
        "Slots {} and {} swapped",
        source as usize + 1,
        target as usize + 1
    ))?;
    Ok(())
}

/// Stores the car the player is driving into the selected slot.
///
/// The car keeps running while they are in it; once they step out it is despawned and the slot's
/// car is placed in the lot in its place — one car, in the one spot. Any other car the lot was
/// showing is put away first, so nothing is left standing beside it.
fn store(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    let me = g.player()?;
    let vehicle = me
        .vehicle()?
        .ok_or(Error::Refused("get in the car you want to store first"))?;
    let model = vehicle.model()?.hash();
    let paints = paint::capture(&vehicle)?;
    let handle = vehicle.entity().handle()?;
    let suggested = slots::model_name(g, model).unwrap_or_else(|| String::from("My car"));
    let shared = Rc::clone(state);
    g.ask_text("Name this car", &suggested, move |g, answer| {
        let Some(name) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) else {
            return Ok(());
        };
        let car = SlotCar { model, name, paints };
        // A car the lot was showing leaves now; the driven car takes its place once they step out.
        if shared.borrow().shown.is_some() {
            put_away(g, &shared)?;
        }
        slots::save(g, selected, &car)?;
        g.notify(&format!("{} stored in slot {}", car.name, selected as usize + 1))?;
        if !player_driving(g, handle) {
            // Stored from a car they had already left: put the slot's car in the lot now.
            shared.borrow_mut().pending = Some(selected);
            shared.borrow_mut().pending_at = g.now_ms();
            let face = shared.borrow().face;
            return finish_spawn(g, &shared, selected, face);
        }
        let shared = Rc::clone(&shared);
        g.every(250, move |g| {
            if player_driving(g, handle) {
                return Ok(Flow::Continue);
            }
            // They stepped out: the car they drove goes away and its slot's car takes the spot.
            if let Ok(entity) = g.entity_from_handle(handle) {
                let _ = entity.set_position(Vec3::new(0.0, 0.0, GONE_Z));
            }
            if delete_vehicle(g, handle).is_err() {
                viper::log!("garage: the game would not remove the stored car");
            }
            {
                let mut st = shared.borrow_mut();
                st.clearing.push((handle, g.now_ms()));
                st.pending = Some(selected);
                st.pending_at = g.now_ms();
            }
            let face = shared.borrow().face;
            let _ = finish_spawn(g, &shared, selected, face);
            Ok(Flow::Stop)
        });
        Ok(())
    })
}

/// Removes the tracked shown car and its blip on unload (hot reload).
pub fn cleanup(g: &Game<'_>, state: &Shared) {
    state.borrow_mut().pending = None;
    state.borrow_mut().pending_at = 0;
    state.borrow_mut().swapping = None;
    state.borrow_mut().clearing.clear();
    let shown = state.borrow_mut().shown.take();
    if let Some(s) = shown {
        if let Some(blip) = s.blip {
            let _ = g.remove_blip(blip);
        }
        // Out of the way first, so a car the game is slow to remove isn't left in the lot.
        if let Ok(entity) = g.entity_from_handle(s.handle) {
            let _ = entity.set_position(Vec3::new(0.0, 0.0, GONE_Z));
        }
        if let Err(e) = delete_vehicle(g, s.handle) {
            viper::log!("garage: could not remove the shown car on unload: {e:?}");
        }
    }
}

/// Deletes a vehicle by its handle; a handle whose entity is already gone is fine.
fn delete_vehicle(g: &Game<'_>, handle: ScriptHandle) -> Result<()> {
    let entity = match g.entity_from_handle(handle) {
        Ok(entity) => entity,
        Err(Error::EntityGone) => return Ok(()),
        Err(e) => return Err(e),
    };
    let Some(vehicle) = entity.as_vehicle() else {
        return Ok(());
    };
    match vehicle.delete() {
        Ok(()) => Ok(()),
        Err(Error::EntityGone) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Whether the player is currently sitting in the vehicle behind `handle`.
fn player_driving(g: &Game<'_>, handle: ScriptHandle) -> bool {
    let Ok(me) = g.player() else {
        return false;
    };
    let Ok(Some(vehicle)) = me.vehicle() else {
        return false;
    };
    vehicle.entity().handle().is_ok_and(|current| current == handle)
}
