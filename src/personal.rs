//! The Vehicle Garage: a personal 10-slot garage with two faces (Driveway and Garage).
//!
//! Cars are stored as data in this mod's own store keys (`garage.slot.<0..9>`, see [`crate::slots`]),
//! never as parked entities. Each occupied slot keeps its model hash (u64), the player-assigned name
//! and the primary, secondary and pearl paint item hashes.
//!
//! The lot always shows **one** car: the one belonging to the selected slot. The picker lists only
//! stored vehicles; selecting one replaces the car in the lot. New vehicles fill the lowest-numbered
//! open slot, up to the 10-car capacity.
//!
//! A parked preview the player never entered returns to the garage when they leave [`LEAVE_RADIUS`].
//! A car they drive off its spot is marked **In Use**: it stays saved in its slot, stays in the
//! world as their own car, and is never put out a second time — picking its slot again brings that
//! same car back to the lot, and picking another slot removes it first. Opening the menu never
//! removes a car.
//!
//! - **Driveway face** ([`crate::driveway`]): one spot at the nearest claimed safehouse's recorded
//!   driveway, from this mod's own house list. Every slot stands in that same spot, so switching
//!   slots replaces the car there.
//! - **Garage face** ([`crate::indoor`]): an indoor spot the player records with *Set garage
//!   location here*.
//!
//! All state goes through one `RefCell`. In Rust 2021 a borrow written in an `if let` or `match`
//! head stays alive through the whole branch, so a call below it that borrows the state again
//! aborts the mod (`RefCell already borrowed`). Read the value into a local first, then branch.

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

/// How far a car has to move from the spot it was put on, under the player's own command, before
/// it stops being a preview and becomes theirs (In Use).
const DRIVE_OFF_RADIUS: f32 = 12.0;

/// How far from where it was last seen an In Use car whose handle the game took back is looked for
/// again, so bringing it back re-uses the car that is already out there instead of adding another.
const ADOPT_RADIUS: f32 = 60.0;

/// A car of the same model standing this close to the lot spot is taken back rather than spawned
/// over. Two copies of one slot's car are never allowed to stand in the lot.
const LOT_BLOCK_RADIUS: f32 = 12.0;

pub const PAGE_HOME: u32 = 8;
pub const PAGE_DRIVEWAY: u32 = 9;
pub const PAGE_GARAGE: u32 = 10;
pub const PAGE_PICK: u32 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Driveway,
    Garage,
}

/// The one car the lot has out: which slot it belongs to, which face's lot it stands in, its
/// script handle and the blip that follows it on the map.
///
/// Exactly one car is tracked at a time, and it is always the car that is physically out — so
/// storing or forgetting another slot can never leave a displayed car untracked, and picking a slot
/// whose car is already out can never put a second copy of it on the ground.
#[derive(Clone, Copy)]
struct Shown {
    slot: u8,
    face: Face,
    /// The car's handle, or [`ScriptHandle::NONE`] once the game took the handle back while the
    /// car itself is still out there (its record is kept so it is found again, not duplicated).
    handle: ScriptHandle,
    blip: Option<Blip>,
    /// The player drove it off the spot it was put on: it is their car now, not a preview. It
    /// stays saved in its slot and stays in the world until another slot is picked.
    in_use: bool,
    /// Where it was last seen, so a car with a lost handle can still be found and removed.
    last_at: Vec3,
}

pub struct State {
    selected: u8,
    face: Face,
    /// The selected slot whose swap target is being chosen from the stored-vehicle picker.
    swapping: Option<u8>,
    /// The car in the lot, if one is out.
    shown: Option<Shown>,
    /// The slot being spawned while its model streams in, and when that started.
    pending: Option<u8>,
    pending_at: u64,
    /// Vehicles awaiting asynchronous deletion after a slot switch or store, with when removal
    /// started. A replacement does not spawn until the old entity is gone.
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

/// The main page rows' detail: how many vehicles are stored out of the 10-slot capacity.
pub fn detail(g: &Game<'_>) -> String {
    format!("{}/{} stored", slots::occupied(g).len(), SLOTS)
}

/// The garage's home page: its two faces.
pub fn home_page(g: &Game<'_>, _state: &Shared) -> Page {
    let detail = detail(g);
    let rows = vec![
        Row::submenu("Driveway face")
            .detail(detail.clone())
            .description("One spot at your claimed safehouse's recorded driveway. Store up to 10 vehicles; the picker lists saved vehicles only."),
        Row::submenu("Garage face")
            .detail(detail)
            .description("Indoor spot you record with Set garage location here. Store up to 10 vehicles; the picker lists saved vehicles only."),
    ];
    Page::new(PAGE_HOME, "Vehicle Garage", rows)
}

/// One of the two faces: the shown car, the slot picker, store, forget, swap and (on the Garage
/// face) recording the spot. There is no separate retrieve row: picking a slot brings its car out.
pub fn face_page(g: &Game<'_>, state: &Shared, face: Face) -> Result<Page> {
    let selected = state.borrow().selected;
    let car = slots::load(g, selected);
    let count = slots::occupied(g).len();
    let label = match &car {
        Some(c) => crate::menu_cell(&c.name),
        None => String::from("Choose vehicle"),
    };
    let shown_here = state.borrow().shown.filter(|s| s.slot == selected);
    let picker_detail = match shown_here {
        Some(s) if s.in_use => format!("{count}/{SLOTS} · in use"),
        Some(_) => format!("{count}/{SLOTS} · in lot"),
        None => format!("{count}/{SLOTS} stored"),
    };
    let picker_desc = if count == 0 {
        "No vehicles stored. Store a car to start; the garage holds up to 10."
    } else {
        "Pick from saved vehicles only; the garage holds up to 10. One car is out at a time."
    };
    let store_detail = match slots::first_empty(g) {
        Some(slot) => format!("{count}/{SLOTS} · next {}", slot as usize + 1),
        None => format!("{SLOTS}/{SLOTS} full"),
    };
    let store_desc = if count < SLOTS {
        "Saves your car in the lowest-numbered open slot without replacing a saved vehicle."
    } else {
        "All 10 slots are full. Forget a vehicle before storing another."
    };
    let forget_detail = if car.is_some() { "remove save" } else { "none selected" };
    let forget_desc = "Removes the selected vehicle's saved data and its shown car, never the car you're driving";
    let swap_detail = if car.is_some() { "choose saved car" } else { "none selected" };
    let swap_desc = "Choose another saved vehicle to exchange slots, or move this vehicle into the next open slot";
    match face {
        Face::Driveway => {
            let claimed = driveway::claimed(g);
            let record_detail = match &claimed {
                None => String::from("no house"),
                Some(safe) => match driveway::load(g, &safe.id) {
                    None => String::from("not set"),
                    Some(spot) if spot.interior == 0 => String::from("outside"),
                    Some(_) => String::from("inside"),
                },
            };
            let rows = vec![
                Row::submenu(label).detail(picker_detail.clone()).description(picker_desc),
                Row::action("Store driven car")
                    .detail(store_detail.clone())
                    .description(store_desc),
                Row::action("Forget car")
                    .detail(forget_detail)
                    .description(forget_desc),
                Row::action("Swap slot")
                    .detail(swap_detail)
                    .description(swap_desc),
                Row::action("Set driveway")
                    .detail(record_detail)
                    .description("Records your current position and heading as this safehouse's driveway, where its cars stand"),
            ];
            Ok(Page::new(PAGE_DRIVEWAY, "Driveway", rows))
        }
        Face::Garage => {
            let location = indoor::load(g);
            let record_detail = match &location {
                None => String::from("not set"),
                Some(loc) => format!("inside {}", loc.interior),
            };
            let rows = vec![
                Row::submenu(label).detail(picker_detail).description(picker_desc),
                Row::action("Store driven car")
                    .detail(store_detail)
                    .description(store_desc),
                Row::action("Forget car")
                    .detail(forget_detail)
                    .description(forget_desc),
                Row::action("Swap slot")
                    .detail(swap_detail)
                    .description(swap_desc),
                Row::action("Set garage here")
                    .detail(record_detail)
                    .description("Records your current indoor position and heading for the Garage face"),
            ];
            Ok(Page::new(PAGE_GARAGE, "Garage", rows))
        }
    }
}

/// The vehicle picker lists stored cars only, in slot order; empty slots are never shown.
fn pick_page(g: &Game<'_>, state: &Shared, swapping: bool) -> Page {
    let source = state.borrow().swapping;
    let selected = state.borrow().selected;
    let shown = state.borrow().shown;
    let occupied = slots::occupied(g);
    let mut rows: Vec<Row> = Vec::with_capacity(occupied.len() + 1);
    for slot in occupied.iter().copied() {
        let Some(car) = slots::load(g, slot) else {
            continue;
        };
        let slot_no = slot as usize + 1;
        let out = shown.filter(|s| s.slot == slot);
        let detail = if let Some(s) = out {
            if s.in_use {
                format!("slot {slot_no} · in use")
            } else {
                format!("slot {slot_no} · in lot")
            }
        } else if slot == selected {
            format!("slot {slot_no} · selected")
        } else {
            format!("slot {slot_no}")
        };
        let description = match (swapping, source) {
            (true, Some(src)) if slot == src => {
                String::from("Selected vehicle; choose another saved vehicle or move it to the next open slot")
            }
            (true, Some(src)) => format!("Exchange this vehicle with slot {}", src as usize + 1),
            _ if out.is_some() => {
                String::from("This car is already out; picking it brings the same car back, never a second copy")
            }
            _ => String::from("Put this saved vehicle in the lot, taking the one that is out back in"),
        };
        rows.push(Row::action(crate::menu_cell(&car.name)).detail(crate::menu_cell(&detail)).description(description));
    }
    if occupied.is_empty() {
        rows.push(
            Row::action("Garage empty")
                .detail(format!("0/{SLOTS} stored"))
                .description("Store a vehicle to fill the first open slot. Capacity: 10 vehicles."),
        );
    }
    if swapping && source.is_some() {
        if let Some(slot) = slots::first_empty(g) {
            rows.push(
                Row::action("Move to next slot")
                    .detail(format!("slot {}", slot as usize + 1))
                    .description("Moves the selected vehicle into the first open slot without showing empty slots"),
            );
        }
    }
    let title = if swapping {
        format!("Swap {}/{}", occupied.len(), SLOTS)
    } else {
        format!("Vehicles {}/{}", occupied.len(), SLOTS)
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
            let occupied = slots::occupied(g);
            let swapping = state.borrow().swapping;
            if let Some(source) = swapping {
                let target = occupied.get(row).copied().or_else(|| {
                    (row == occupied.len()).then(|| slots::first_empty(g)).flatten()
                });
                if let Some(target) = target {
                    let result = finish_swap(g, state, source, target);
                    state.borrow_mut().swapping = None;
                    let _ = menu.input(Input::Back);
                    if result.is_ok() {
                        let _ = sync(g, state);
                    }
                    refresh(g, state, menu)?;
                    result?;
                }
            } else if let Some(target) = occupied.get(row).copied() {
                let previous = state.borrow().selected;
                let face = state.borrow().face;
                // Read the copy first: a borrow held by an `if let` or `match` head stays alive
                // through the whole if/else chain, and the calls below borrow the state again.
                let shown = state.borrow().shown;
                if let Some(out) = shown.filter(|s| s.slot == target) {
                    // That car is already out, maybe driven off. The same car comes back to the
                    // lot; a second copy of it is never put on the ground.
                    state.borrow_mut().selected = target;
                    recall(g, state, out, face)?;
                } else if target != previous {
                    state.borrow_mut().selected = target;
                    // The lot shows the picked vehicle; whatever was out (a preview or a car the
                    // player drove away) goes back in first.
                    if let Err(e) = sync(g, state) {
                        state.borrow_mut().selected = previous;
                        return Err(e);
                    }
                }
                let _ = menu.input(Input::Back);
                refresh(g, state, menu)?;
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

/// Keeps the selected slot on an occupied vehicle where possible, falling back to the first stored
/// vehicle when a selected car was removed.
fn normalized_selection(g: &Game<'_>, state: &Shared) -> u8 {
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_some() {
        return selected;
    }
    let selected = slots::occupied(g).first().copied().unwrap_or(0);
    state.borrow_mut().selected = selected;
    selected
}

/// Keeps the lot showing the selected slot's car, with never more than one car out.
///
/// The car that is already out is left exactly as it is when it belongs to the slot being asked
/// for: opening the menu, entering a face or re-reading a page must never put a second copy of it
/// on the ground. Any other car that is out — a preview, or one the player drove away — goes back
/// in before the new one appears.
fn sync(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = normalized_selection(g, state);
    let face = state.borrow().face;
    let shown = state.borrow().shown;
    if let Some(s) = shown {
        if g.entity_from_handle(s.handle).is_err() {
            forget_tracking(g, state, s);
        } else if s.slot == selected {
            // That car is the one being asked for, so it is never spawned again. If the player
            // moved to the other lot, the same car is moved over; a car in use stays put.
            if s.face != face && !s.in_use && !player_driving(g, s.handle) {
                let _ = recall(g, state, s, face);
            }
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

/// Stops following a car whose handle the game has taken back, and removes its map marker.
///
/// A car the player was using keeps its slot marked In Use with an empty handle: the car is very
/// likely still out there under a handle we no longer hold, and picking that slot looks for it
/// rather than adding a copy. A car that was only a preview is simply forgotten.
fn forget_tracking(g: &Game<'_>, state: &Shared, gone: Shown) {
    if let Some(blip) = gone.blip {
        let _ = g.remove_blip(blip);
    }
    let mut st = state.borrow_mut();
    if let Some(current) = st.shown.as_mut() {
        if current.slot != gone.slot {
            return;
        }
        if gone.in_use {
            current.handle = ScriptHandle::NONE;
            current.blip = None;
        } else {
            st.shown = None;
        }
    }
}

/// Where the face's lot puts its cars, and which way they stand.
///
/// Every slot of a face shares this one place, because only one car is out at a time: selecting a
/// different slot takes back the car that is out instead of being given a place of its own.
fn lot_spot(g: &Game<'_>, face: Face) -> Result<(Vec3, f32)> {
    match face {
        Face::Driveway => {
            let Some(safe) = driveway::claimed(g) else {
                return Err(Error::Refused("no claimed safehouse for the Driveway lot"));
            };
            let Some(spot) = driveway::load(g, &safe.id) else {
                return Err(Error::Refused(
                    "no driveway recorded for this house (stand where the cars should stand and use Set driveway here)",
                ));
            };
            // A recorded driveway outside is the player's own position, which sits above the road;
            // drop it onto the ground. Inside an interior the floor is already under it.
            let at = if spot.interior == 0 { driveway::on_ground(spot.at) } else { spot.at };
            Ok((at, spot.heading))
        }
        Face::Garage => match indoor::load(g) {
            Some(location) => {
                // An older record kept the ped's origin; make sure the car rests on the floor.
                Ok((driveway::on_ground(location.at), location.heading))
            }
            None => Err(Error::Refused(
                "no garage location recorded (stand indoors and use Set garage location here)",
            )),
        },
    }
}

/// The live vehicles of `model` within `radius` of `at`, closest first, keeping the game's own
/// traffic last. Used to take back a car that is already out instead of putting out a copy of it.
fn same_model_near(g: &Game<'_>, model: u64, at: Vec3, radius: f32) -> Vec<ScriptHandle> {
    let Ok(near) = g.entities_near(viper::EntityKind::Vehicle, at, radius) else {
        return Vec::new();
    };
    let mut ours: Vec<ScriptHandle> = Vec::new();
    let mut traffic: Vec<ScriptHandle> = Vec::new();
    for entity in near {
        let Some(vehicle) = entity.as_vehicle() else {
            continue;
        };
        if vehicle.model().map(|m| m.hash()) != Ok(model) {
            continue;
        }
        let Ok(handle) = entity.handle() else {
            continue;
        };
        if entity.is_ambient().unwrap_or(false) {
            traffic.push(handle);
        } else {
            ours.push(handle);
        }
    }
    ours.extend(traffic);
    ours
}

/// Hands a car that is already in the world back to the lot: it moves to the spot, gets its paints
/// and marker back, and is tracked as the shown car. This stands in for spawning, so one slot can
/// never have two cars out.
fn claim_car(
    g: &Game<'_>,
    state: &Shared,
    car: &SlotCar,
    slot: u8,
    face: Face,
    handle: ScriptHandle,
    at: Vec3,
    heading: f32,
) -> Result<()> {
    let entity = g.entity_from_handle(handle)?;
    if let Err(e) = entity.set_position(at) {
        viper::log!("garage: could not bring the car back to its spot: {e:?}");
    }
    let _ = entity.set_heading(heading);
    let mut blip = None;
    if let Some(vehicle) = entity.as_vehicle() {
        if let Err(e) = paint::apply(&vehicle, &car.paints) {
            viper::log!("garage: re-applying paint to the car brought back failed: {e:?}");
        }
        blip = crate::blips::blip_for_vehicle(g, &format!("{} · garage", car.name), &vehicle);
        // A car moved a long way settles onto its wheels the same way a newly spawned one does.
        if face == Face::Driveway {
            let _ = vehicle.flip_upright();
        }
    }
    state.borrow_mut().shown =
        Some(Shown { slot, face, handle, blip, in_use: false, last_at: at });
    Ok(())
}

/// The picked slot's car is already out, parked or driven away: bring that same car back to the lot.
/// A second copy of it is never put on the ground.
fn recall(g: &Game<'_>, state: &Shared, out: Shown, face: Face) -> Result<()> {
    let Some(car) = slots::load(g, out.slot) else {
        return Ok(());
    };
    if player_driving(g, out.handle) {
        g.notify(&format!("You are already in the {}", car.name))?;
        return Ok(());
    }
    let (at, heading) = lot_spot(g, face)?;
    // Losing the handle does not mean losing the car: look for it where it was last seen, then in
    // the lot. Only when it is nowhere to be found is a fresh one put out.
    if g.entity_from_handle(out.handle).is_err() {
        let found = same_model_near(g, car.model, out.last_at, ADOPT_RADIUS)
            .into_iter()
            .next()
            .or_else(|| same_model_near(g, car.model, at, LOT_BLOCK_RADIUS).into_iter().next());
        let Some(found) = found else {
            if let Some(blip) = out.blip {
                let _ = g.remove_blip(blip);
            }
            state.borrow_mut().shown = None;
            g.notify(&format!("{} is gone; bringing it out again", car.name))?;
            {
                let mut st = state.borrow_mut();
                st.pending = Some(out.slot);
                st.pending_at = g.now_ms();
            }
            return finish_spawn(g, state, out.slot, face);
        };
        if let Some(blip) = out.blip {
            let _ = g.remove_blip(blip);
        }
        claim_car(g, state, &car, out.slot, face, found, at, heading)?;
        return g.notify(&format!("{} back in the lot", car.name));
    }
    if let Some(blip) = out.blip {
        let _ = g.remove_blip(blip);
    }
    claim_car(g, state, &car, out.slot, face, out.handle, at, heading)?;
    g.notify(&format!("{} back in the lot", car.name))
}

/// Takes the car that is out back in — a preview, or one the player drove away — and stops
/// tracking it.
///
/// Leave it where the player parked it; moving it to a fixed world position can make it appear on
/// top of the replacement. Track the handle until the game has actually deleted it before spawning
/// another car.
fn put_away(g: &Game<'_>, state: &Shared) -> Result<()> {
    let Some(shown) = state.borrow().shown else {
        return Ok(());
    };
    if player_driving(g, shown.handle) {
        return Err(Error::Refused(
            "get out of the car you are using before switching to another slot",
        ));
    }
    if let Some(blip) = shown.blip {
        let _ = g.remove_blip(blip);
    }
    state.borrow_mut().shown = None;
    // A car whose handle the game took back is still out there: find it by model where it was last
    // seen, so picking another slot cannot leave a second car standing.
    let handles = if shown.handle.is_none() {
        match slots::load(g, shown.slot) {
            Some(car) => same_model_near(g, car.model, shown.last_at, ADOPT_RADIUS),
            None => Vec::new(),
        }
    } else {
        vec![shown.handle]
    };
    for handle in handles {
        if delete_vehicle(g, handle).is_err() {
            viper::log!("garage: the game would not remove the car leaving the lot");
        }
        state.borrow_mut().clearing.push((handle, g.now_ms()));
    }
    Ok(())
}

/// How far below the map a vehicle is moved during unload cleanup.
const GONE_Z: f32 = -1000.0;

/// How long to wait for the game to remove a vehicle before cancelling the replacement spawn.
const CLEAR_WAIT_MS: u64 = 5000;

/// Whether every vehicle sent away has actually been deleted.
fn spot_is_clear(g: &Game<'_>, state: &Shared) -> bool {
    let mut st = state.borrow_mut();
    st.clearing
        .retain(|&(handle, _)| g.entity_from_handle(handle).is_ok());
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
        let now = g.now_ms();
        let blocked_since = state
            .borrow()
            .clearing
            .iter()
            .map(|&(_, at)| at)
            .min()
            .unwrap_or(now);
        if now.saturating_sub(blocked_since) >= CLEAR_WAIT_MS {
            state.borrow_mut().pending = None;
            let _ = g.notify("The previous vehicle is still present; no replacement was spawned.");
            return Err(Error::Refused("the previous vehicle is still being removed"));
        }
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
        return Err(Error::Refused("this vehicle is no longer stored"));
    };
    let (at, heading) = match lot_spot(g, face) {
        Ok(spot) => spot,
        Err(e) => {
            state.borrow_mut().pending = None;
            return Err(e);
        }
    };
    // A car of this model is already standing in the lot: it is the slot's car, whatever happened
    // to the handle we had for it. Take it back rather than spawn a copy on top of it.
    if let Some(existing) = same_model_near(g, car.model, at, LOT_BLOCK_RADIUS).into_iter().next() {
        state.borrow_mut().pending = None;
        return claim_car(g, state, &car, slot, face, existing, at, heading);
    }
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
        st.shown = Some(Shown { slot, face, handle, blip, in_use: false, last_at: at });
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

/// Keeps the lot honest: a preview the player never entered is put away when they walk off, while a
/// car they drive off its spot becomes theirs (In Use), stays saved in its slot, and is never
/// duplicated or quietly removed — only picking another slot takes it back in.
pub fn tick(g: &Game<'_>, state: &Shared) {
    // Retry deletion while an old vehicle is pending. Leave it where the player parked it, and
    // don't spawn its replacement until the entity is actually gone.
    let clearing: Vec<ScriptHandle> = state.borrow().clearing.iter().map(|&(h, _)| h).collect();
    for handle in clearing {
        let _ = delete_vehicle(g, handle);
    }
    let Some(shown) = state.borrow().shown else {
        return;
    };
    let Ok(entity) = g.entity_from_handle(shown.handle) else {
        // The handle is gone. A car the player was using keeps its slot marked In Use, so picking
        // that slot looks for the car that is still out there instead of adding another; a car that
        // was only ever a preview is forgotten.
        forget_tracking(g, state, shown);
        return;
    };
    let at = entity.position().ok();
    let anchor = face_anchor(g, shown.face);
    let driving = player_driving(g, shown.handle);
    // Off the spot it was put on under the player's own command: from here on it is their car.
    let off_the_spot = match (at, anchor) {
        (Some(at), Some(anchor)) => at.distance(anchor) > DRIVE_OFF_RADIUS,
        _ => shown.in_use,
    };
    let in_use = shown.in_use || (driving && off_the_spot);
    {
        let mut st = state.borrow_mut();
        if let Some(current) = st.shown.as_mut() {
            if current.slot == shown.slot {
                current.in_use = in_use;
                if let Some(at) = at {
                    current.last_at = at;
                }
            }
        }
    }
    if !in_use {
        // A preview nobody drove: it goes back in when the player leaves the lot.
        let player_near = anchor.is_some_and(|anchor| {
            g.player()
                .ok()
                .and_then(|p| p.position().ok())
                .map_or(true, |at| at.distance(anchor) <= LEAVE_RADIUS)
        });
        if !player_near {
            if let Err(e) = put_away(g, state) {
                viper::log!("garage: putting the shown car away failed: {e:?}");
            }
        }
        return;
    }
    if !shown.in_use {
        // The moment the player drives it away, say so: the slot keeps its car, marked In Use.
        let name = slots::load(g, shown.slot)
            .map(|car| car.name)
            .unwrap_or_else(|| String::from("Vehicle"));
        let _ = g.notify(&format!("{} is in use (slot {})", name, shown.slot as usize + 1));
    }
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
    let at = driveway::on_ground(me.position()?);
    let heading = me.heading()?;
    let location = indoor::Location { at, heading, interior };
    indoor::save(g, &location)?;
    sync(g, state)?;
    g.notify(&format!("Garage location recorded (interior {interior})"))?;
    Ok(())
}

/// Forgets the selected vehicle: its shown car goes first (never the car the player is driving),
/// then the selection moves to another stored vehicle if one remains.
fn forget_selected(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_none() {
        return Err(Error::Refused("no vehicle is selected"));
    }
    if state.borrow().shown.is_some_and(|s| s.slot == selected) {
        put_away(g, state)?;
    }
    if state.borrow().pending == Some(selected) {
        state.borrow_mut().pending = None;
    }
    if !slots::forget(g, selected)? {
        return Err(Error::Refused("no vehicle is selected"));
    }
    let next = slots::occupied(g).first().copied().unwrap_or(selected);
    state.borrow_mut().selected = next;
    sync(g, state)?;
    g.notify(&format!("Vehicle in slot {} forgotten", selected as usize + 1))?;
    Ok(())
}

/// Starts a swap from the selected occupied slot: the stored-vehicle picker then chooses a target.
fn start_swap(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_none() {
        return Err(Error::Refused("no vehicle is selected"));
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
    let target_was_empty = slots::load(g, target).is_none();
    slots::swap(g, source, target)?;
    let selected = if slots::load(g, source).is_some() { source } else { target };
    state.borrow_mut().selected = selected;
    if target_was_empty {
        g.notify(&format!("Vehicle moved to slot {}", target as usize + 1))?;
    } else {
        g.notify(&format!(
            "Slots {} and {} swapped",
            source as usize + 1,
            target as usize + 1
        ))?;
    }
    Ok(())
}

/// Stores the car the player is driving in the lowest-numbered open slot.
///
/// The car keeps running while they are in it; once they step out it is despawned and the saved
/// vehicle is placed in the lot in its place. A full garage never overwrites an existing vehicle.
fn store(g: &Game<'_>, state: &Shared) -> Result<()> {
    if slots::first_empty(g).is_none() {
        g.notify("Vehicle Garage full (10/10). Forget a vehicle before storing another.")?;
        return Ok(());
    }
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
        let Some(selected) = slots::first_empty(g) else {
            g.notify("Vehicle Garage full (10/10). Forget a vehicle before storing another.")?;
            return Ok(());
        };
        let car = SlotCar { model, name, paints };
        // A car the lot was showing leaves now; the driven car takes its place once they step out.
        if shared.borrow().shown.is_some() {
            put_away(g, &shared)?;
        }
        slots::save(g, selected, &car)?;
        shared.borrow_mut().selected = selected;
        let count = slots::occupied(g).len();
        g.notify(&format!(
            "{} stored in slot {} ({}/{})",
            car.name,
            selected as usize + 1,
            count,
            SLOTS
        ))?;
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
            // They stepped out: remove the driven entity before its saved copy takes the spot.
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

/// Removes the tracked preview car and every map marker on unload (hot reload). A car the player
/// is using stays with them: reloading the mod must not take their car away.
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
        if s.in_use {
            return;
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
