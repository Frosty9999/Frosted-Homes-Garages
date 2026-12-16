//! The VIper Garage, moved into this mod: a personal 10-slot garage, one system with two faces.
//!
//! Cars are stored as data in this mod's own store keys (`garage.slot.<0..9>`, see [`crate::slots`]),
//! never as parked entities: each occupied slot keeps its model hash (u64), the player-assigned name
//! and the primary, secondary and pearl paint item hashes. Only a summoned car physically exists;
//! Retrieve spawns it at the face's spot, and Store asks for a name, writes the slot data and
//! removes the car entity.
//!
//! Both faces (Driveway and Garage) show one car at a time plus a 10-card dropdown; every dropdown
//! row list always has all 10 slots, with empty rows reading `Empty` and staying selectable so the
//! menu never reflows.
//!
//! - **Driveway face** ([`crate::driveway`]): a 10-space lot in front of the nearest claimed
//!   safehouse, from this mod's own house list.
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
use crate::paint::{self, Paints};
use crate::slots;
use crate::slots::{SlotCar, SLOTS};

/// How long Retrieve waits for a car's model hash to stream in before giving up.
const MODEL_WAIT_MS: u64 = 5000;

pub const PAGE_HOME: u32 = 8;
pub const PAGE_DRIVEWAY: u32 = 9;
pub const PAGE_GARAGE: u32 = 10;
pub const PAGE_PICK: u32 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Driveway,
    Garage,
}

/// The one summoned car this mod tracks: its slot, the entity's script handle, and the blip that
/// follows it on the map (so it can be found).
#[derive(Clone, Copy)]
struct Summoned {
    slot: u8,
    handle: ScriptHandle,
    blip: Option<Blip>,
}

pub struct State {
    selected: u8,
    face: Face,
    /// The selected slot whose second swap slot is being chosen from the 10-card dropdown.
    swapping: Option<u8>,
    summoned: Option<Summoned>,
    /// The slot being retrieved while its model streams in, and when that started.
    pending: Option<u8>,
    pending_at: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            selected: 0,
            face: Face::Driveway,
            swapping: None,
            summoned: None,
            pending: None,
            pending_at: 0,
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

/// The personal garage's home page: its two faces.
pub fn home_page(g: &Game<'_>, state: &Shared) -> Page {
    let detail = detail(g, state);
    let rows = vec![
        Row::submenu("Driveway face")
            .detail(detail.clone())
            .description("10-space lot in front of your claimed safehouse; one car at a time plus the 10-card dropdown"),
        Row::submenu("Garage face")
            .detail(detail)
            .description("Indoor spot you record with Set garage location here; one car at a time plus the 10-card dropdown"),
    ];
    Page::new(PAGE_HOME, "VIper Garage", rows)
}

/// One of the two faces: the selected slot's car, retrieve, store, forget, swap and (on the
/// Garage face) recording the spot.
pub fn face_page(g: &Game<'_>, state: &Shared, face: Face) -> Result<Page> {
    let selected = state.borrow().selected;
    let car = slots::load(g, selected);
    let label = match &car {
        Some(c) => format!("Car: {}", c.name),
        None => String::from("Empty"),
    };
    let store_detail = if car.is_some() { "name it, then remove" } else { "car you're in" };
    let store_desc = "Stores the shown car (or the car you're driving) as data, then deletes the car";
    let forget_detail = if car.is_some() { "delete slot data" } else { "Empty" };
    let forget_desc = "Removes only this slot's data (and its shown car first, never the car you're driving); the slot stays Empty and selectable";
    let swap_detail = if car.is_some() { "choose a slot" } else { "Empty" };
    let swap_desc = "Choose a second slot from the 10-card dropdown to exchange the cars, or move this car into an Empty slot";
    match face {
        Face::Driveway => {
            let claimed = driveway::claimed(g);
            let (title, pick_detail, pick_desc, retrieve_detail, retrieve_desc) = match &claimed {
                None => (
                    String::from("Driveway · no claimed safehouse"),
                    format!("slot {} · no claimed safehouse", selected as usize + 1),
                    "No claimed safehouse: claim one first; the Driveway lot is unavailable",
                    String::from("no claimed safehouse"),
                    "Claim a safehouse first; the Driveway lot is unavailable",
                ),
                Some(safe) => {
                    let pick_detail = match &car {
                        Some(c) => {
                            format!("slot {} · {} · {}", selected as usize + 1, c.name, safe.name)
                        }
                        None => format!("slot {} · Empty · {}", selected as usize + 1, safe.name),
                    };
                    let (retrieve_detail, retrieve_desc) = if car.is_some() {
                        (
                            String::from("spawns at its space"),
                            "Summons the selected slot's car at its space in front of the claimed safehouse",
                        )
                    } else {
                        (
                            String::from("Empty"),
                            "This slot is Empty; select another slot from the 10-card dropdown",
                        )
                    };
                    (
                        format!("Driveway · {}", safe.name),
                        pick_detail,
                        "Pick any other slot from the 10-card dropdown; empty slots stay in the list",
                        retrieve_detail,
                        retrieve_desc,
                    )
                }
            };
            let rows = vec![
                Row::submenu(label).detail(pick_detail).description(pick_desc),
                Row::action("Retrieve this car")
                    .detail(retrieve_detail)
                    .description(retrieve_desc),
                Row::action("Store this car")
                    .detail(store_detail)
                    .description(store_desc),
                Row::action("Forget this car")
                    .detail(forget_detail)
                    .description(forget_desc),
                Row::action("Swap this slot")
                    .detail(swap_detail)
                    .description(swap_desc),
            ];
            Ok(Page::new(PAGE_DRIVEWAY, title, rows))
        }
        Face::Garage => {
            let location = indoor::load(g);
            let (title, pick_detail, pick_desc, retrieve_detail, retrieve_desc, record_detail) =
                match &location {
                    None => (
                        String::from("Garage · no location recorded"),
                        format!("slot {} · no garage location", selected as usize + 1),
                        "No garage location recorded: stand indoors and use Set garage location here",
                        String::from("no garage location"),
                        "Record an indoor spot with Set garage location here first",
                        String::from("not set"),
                    ),
                    Some(loc) => {
                        let pick_detail = match &car {
                            Some(c) => format!("slot {} · {}", selected as usize + 1, c.name),
                            None => format!("slot {} · Empty", selected as usize + 1),
                        };
                        let (retrieve_detail, retrieve_desc) = if car.is_some() {
                            (
                                String::from("spawns at the garage spot"),
                                "Summons the selected slot's car at the recorded indoor garage location",
                            )
                        } else {
                            (
                                String::from("Empty"),
                                "This slot is Empty; select another slot from the 10-card dropdown",
                            )
                        };
                        (
                            format!("Garage · interior {}", loc.interior),
                            pick_detail,
                            "Pick any other slot from the 10-card dropdown; empty slots stay in the list",
                            retrieve_detail,
                            retrieve_desc,
                            format!("interior {}", loc.interior),
                        )
                    }
                };
            let rows = vec![
                Row::submenu(label).detail(pick_detail).description(pick_desc),
                Row::action("Retrieve this car")
                    .detail(retrieve_detail)
                    .description(retrieve_desc),
                Row::action("Store this car")
                    .detail(store_detail)
                    .description(store_desc),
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

/// The 10-card dropdown: always all 10 slots, in fixed order, empty ones selectable.
fn pick_page(g: &Game<'_>, state: &Shared, swapping: bool) -> Page {
    let source = state.borrow().swapping;
    let mut rows: Vec<Row> = Vec::with_capacity(SLOTS);
    for i in 0..SLOTS {
        let car = slots::load(g, i as u8);
        let (label, detail, description) = match car {
            Some(c) => (
                c.name,
                format!("slot {} · select", i + 1),
                "Select this car for the face",
            ),
            None => (
                String::from("Empty"),
                format!("slot {}", i + 1),
                "Empty slot; still selectable",
            ),
        };
        let description = match (swapping, source) {
            (true, Some(slot)) if i as u8 == slot => {
                String::from("Current slot; pick another slot to swap with")
            }
            (true, Some(slot)) => format!("Choose this slot for the swap with slot {}", slot as usize + 1),
            (true, None) => String::from(description),
            (false, _) => String::from(description),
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

/// Rebuilds the open page's rows after the store or the summoned car changed.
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

/// The menu opened: forget any half-started swap.
pub fn opened(state: &Shared) {
    state.borrow_mut().swapping = None;
}

/// The menu closed: forget any half-started swap.
pub fn closed(state: &Shared) {
    state.borrow_mut().swapping = None;
}

/// Handles a selected row on one of the personal garage's pages.
pub fn selected(g: &Game<'_>, menu: &mut Menu, state: &Shared, page: u32, row: usize) -> Result<()> {
    match page {
        PAGE_HOME => match row {
            0 => {
                state.borrow_mut().face = Face::Driveway;
                sync_face(g, state)?;
                let page = face_page(g, state, Face::Driveway)?;
                menu.push(page);
            }
            1 => {
                state.borrow_mut().face = Face::Garage;
                sync_face(g, state)?;
                let page = face_page(g, state, Face::Garage)?;
                menu.push(page);
            }
            _ => {}
        },
        PAGE_DRIVEWAY | PAGE_GARAGE => {
            if row != 4 {
                state.borrow_mut().swapping = None;
            }
            match row {
                0 => menu.push(pick_page(g, state, false)),
                1 => {
                    retrieve(g, state)?;
                    refresh(g, state, menu)?;
                }
                2 => {
                    // The text prompt can't be shown while the mod's menu is open: close it
                    // first, then ask for the name.
                    menu.close();
                    return store(g, state);
                }
                3 => {
                    forget_selected(g, state)?;
                    refresh(g, state, menu)?;
                }
                4 => {
                    start_swap(g, state)?;
                    menu.push(pick_page(g, state, true));
                }
                5 if page == PAGE_GARAGE => {
                    record_garage_location(g, state)?;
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
                    refresh(g, state, menu)?;
                    result?;
                } else {
                    let current = state.borrow().selected;
                    if target != current {
                        // Swapping the dropdown removes the shown car before the new one is
                        // summoned at the face's location.
                        state.borrow_mut().pending = None;
                        despawn_summoned(g, state)?;
                        state.borrow_mut().selected = target;
                        sync_face(g, state)?;
                    } else {
                        state.borrow_mut().selected = target;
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

// ---- Actions ------------------------------------------------------------------------------------

/// Retrieves the selected slot's car: at its space in front of the claimed safehouse on the
/// Driveway face, or at the recorded indoor spot on the Garage face; only one summoned car exists.
fn retrieve(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    let face = state.borrow().face;
    let Some(car) = slots::load(g, selected) else {
        return Err(Error::Refused("this slot is Empty"));
    };
    if state.borrow().pending.is_some() {
        return Err(Error::Refused("a car is already being retrieved"));
    }
    if face == Face::Driveway {
        if driveway::claimed(g).is_none() {
            return Err(Error::Refused("no claimed safehouse for the Driveway face"));
        }
    } else if indoor::load(g).is_none() {
        return Err(Error::Refused(
            "no garage location recorded (stand indoors and use Set garage location here)",
        ));
    }
    despawn_summoned(g, state)?;
    g.notify(&format!("Retrieving {}...", car.name))?;
    {
        let mut st = state.borrow_mut();
        st.pending = Some(selected);
        st.pending_at = g.now_ms();
    }
    let shared = Rc::clone(state);
    g.after(0, move |g| {
        let result = finish_retrieve(g, &shared, selected, face);
        if result.is_err() {
            shared.borrow_mut().pending = None;
        }
        result
    });
    Ok(())
}

/// Keeps the face showing the selected slot's car: the previously shown car is removed and, when
/// the slot is occupied and the face's location exists, the selected car is summoned there. An
/// empty slot or a missing location leaves the face empty.
fn sync_face(g: &Game<'_>, state: &Shared) -> Result<()> {
    let face = state.borrow().face;
    state.borrow_mut().pending = None;
    despawn_summoned(g, state)?;
    let has_location = match face {
        Face::Driveway => driveway::claimed(g).is_some(),
        Face::Garage => indoor::load(g).is_some(),
    };
    if !has_location {
        return Ok(());
    }
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_none() {
        return Ok(());
    }
    {
        let mut st = state.borrow_mut();
        st.pending = Some(selected);
        st.pending_at = g.now_ms();
    }
    let shared = Rc::clone(state);
    g.after(0, move |g| {
        let result = finish_retrieve(g, &shared, selected, face);
        if result.is_err() {
            shared.borrow_mut().pending = None;
        }
        result
    });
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
    let at = me.position()?;
    let heading = me.heading()?;
    let location = indoor::Location { at, heading, interior };
    indoor::save(g, &location)?;
    sync_face(g, state)?;
    g.notify(&format!("Garage location recorded (interior {interior})"))?;
    Ok(())
}

/// Forgets the selected occupied slot: deletes its summoned entity first when that car is shown
/// (never the car the player is driving), then deletes only that slot's data so its row reads
/// `Empty` again and stays selectable.
fn forget_selected(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    if slots::load(g, selected).is_none() {
        return Err(Error::Refused("this slot is Empty"));
    }
    let summoned = state.borrow().summoned;
    if let Some(s) = summoned {
        if s.slot == selected {
            if player_driving(g, s.handle) {
                return Err(Error::Refused("get out of the shown car before forgetting it"));
            }
            delete_vehicle(g, s.handle)?;
            if let Some(blip) = s.blip {
                let _ = g.remove_blip(blip);
            }
            clear_if(state, s.handle);
        }
    }
    let pending = state.borrow().pending;
    if pending == Some(selected) {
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

/// Exchanges the two slots' car data, removing a summoned car first if either slot's car is shown;
/// both Empty slots are refused cleanly.
fn finish_swap(g: &Game<'_>, state: &Shared, source: u8, target: u8) -> Result<()> {
    if source == target {
        return Ok(());
    }
    let summoned = state.borrow().summoned;
    if let Some(s) = summoned {
        if s.slot == source || s.slot == target {
            if player_driving(g, s.handle) {
                return Err(Error::Refused("get out of the shown car before swapping"));
            }
            delete_vehicle(g, s.handle)?;
            if let Some(blip) = s.blip {
                let _ = g.remove_blip(blip);
            }
            clear_if(state, s.handle);
        }
    }
    let pending = state.borrow().pending;
    if let Some(pending) = pending {
        if pending == source || pending == target {
            state.borrow_mut().pending = None;
        }
    }
    slots::swap(g, source, target)?;
    g.notify(&format!(
        "Slots {} and {} swapped",
        source as usize + 1,
        target as usize + 1
    ))?;
    Ok(())
}

/// Where the selected car appears: its space in front of the claimed safehouse on the Driveway
/// face, or at the recorded indoor spot on the Garage face.
fn spawn_spot(g: &Game<'_>, face: Face, slot: u8) -> Result<(Vec3, f32)> {
    match face {
        Face::Driveway => {
            let Some(safe) = driveway::claimed(g) else {
                return Err(Error::Refused("no claimed safehouse for the Driveway face"));
            };
            Ok(driveway::space_spot(safe.at, slot))
        }
        Face::Garage => {
            let Some(location) = indoor::load(g) else {
                return Err(Error::Refused(
                    "no garage location recorded (stand indoors and use Set garage location here)",
                ));
            };
            Ok((location.at, location.heading))
        }
    }
}

/// Spawns the saved car once its model has streamed in, then re-applies its paints shortly after.
fn finish_retrieve(g: &Game<'_>, state: &Shared, slot: u8, face: Face) -> Result<()> {
    if state.borrow().pending != Some(slot) {
        return Ok(());
    }
    let Some(car) = slots::load(g, slot) else {
        state.borrow_mut().pending = None;
        return Err(Error::Refused("this slot is Empty"));
    };
    let (at, heading) = spawn_spot(g, face, slot)?;
    let vehicle = match g.spawn_vehicle(Model::from_hash(car.model), at, heading) {
        Ok(vehicle) => vehicle,
        Err(Error::ModelStreaming) => {
            let started = state.borrow().pending_at;
            if g.now_ms().saturating_sub(started) < MODEL_WAIT_MS {
                let shared = Rc::clone(state);
                g.after(250, move |g| {
                    let result = finish_retrieve(g, &shared, slot, face);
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
    // A blip that follows the car, so it can be found on the map.
    let blip = crate::blips::blip_for_vehicle(g, &format!("{} · personal garage", car.name), &vehicle);
    {
        let mut st = state.borrow_mut();
        st.pending = None;
        st.summoned = Some(Summoned { slot, handle, blip });
    }
    let paints = car.paints;
    g.after(600, move |g| {
        if let Ok(entity) = g.entity_from_handle(handle) {
            if let Some(vehicle) = entity.as_vehicle() {
                if let Err(e) = paint::apply(&vehicle, &paints) {
                    viper::log!("garage: re-applying paint failed: {e:?}");
                }
            }
        }
        Ok(())
    });
    g.notify(&format!("{} retrieved", car.name))?;
    Ok(())
}

/// Stores the selected summoned car (or the car the player is driving), asks its name, writes the
/// slot data, then removes the car entity so only data remains — except the first car a garage
/// takes: it stays displayed (the face always shows one car).
fn store(g: &Game<'_>, state: &Shared) -> Result<()> {
    let selected = state.borrow().selected;
    let (model, paints, handle) = capture_source(g, state, selected)?;
    let suggested = slots::model_name(g, model).unwrap_or_else(|| String::from("My car"));
    let shared = Rc::clone(state);
    g.ask_text("Name this car", &suggested, move |g, answer| {
        let Some(name) = answer.map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) else {
            return Ok(());
        };
        let car = SlotCar { model, name, paints };
        // The face always shows one car: the first car the garage takes is kept (not removed),
        // tracked like a summoned car so it stays in the area.
        let first = (0..SLOTS as u8).all(|i| slots::load(g, i).is_none());
        slots::save(g, selected, &car)?;
        if first {
            let blip = match g.entity_from_handle(handle) {
                Ok(entity) => entity.as_vehicle().and_then(|vehicle| {
                    crate::blips::blip_for_vehicle(
                        g,
                        &format!("{} · personal garage", car.name),
                        &vehicle,
                    )
                }),
                Err(_) => None,
            };
            shared.borrow_mut().summoned = Some(Summoned { slot: selected, handle, blip });
        } else {
            release_stored(g, &shared, selected, handle)?;
        }
        g.notify(&format!("{} stored in slot {}", car.name, selected as usize + 1))?;
        Ok(())
    })
}

/// The car to store: the selected slot's summoned car, otherwise the car the player is in.
fn capture_source(g: &Game<'_>, state: &Shared, slot: u8) -> Result<(u64, Paints, ScriptHandle)> {
    let summoned = state.borrow().summoned;
    if let Some(s) = summoned {
        if s.slot == slot {
            match g.entity_from_handle(s.handle) {
                Ok(entity) => {
                    if let Some(vehicle) = entity.as_vehicle() {
                        let model = vehicle.model()?.hash();
                        let paints = paint::capture(&vehicle)?;
                        return Ok((model, paints, s.handle));
                    }
                    if let Some(blip) = s.blip {
                        let _ = g.remove_blip(blip);
                    }
                    state.borrow_mut().summoned = None;
                }
                Err(Error::EntityGone) => {
                    if let Some(blip) = s.blip {
                        let _ = g.remove_blip(blip);
                    }
                    state.borrow_mut().summoned = None;
                }
                Err(e) => return Err(e),
            }
        }
    }
    let me = g.player()?;
    let vehicle = me
        .vehicle()?
        .ok_or(Error::Refused("retrieve a car, or get in the car you want to store"))?;
    let model = vehicle.model()?.hash();
    let paints = paint::capture(&vehicle)?;
    let handle = vehicle.entity().handle()?;
    Ok((model, paints, handle))
}

/// Removes the stored car's entity now, or once the player gets out of it, clearing its tracking.
fn release_stored(g: &Game<'_>, state: &Shared, slot: u8, handle: ScriptHandle) -> Result<()> {
    let current = state.borrow().summoned;
    let tracking = current.map_or(true, |s| s.handle == handle);
    if tracking {
        let blip = current.and_then(|s| s.blip);
        state.borrow_mut().summoned = Some(Summoned { slot, handle, blip });
    }
    match delete_vehicle(g, handle) {
        Ok(()) => {
            clear_if(state, handle);
            Ok(())
        }
        Err(Error::Refused(_)) if player_driving(g, handle) => {
            let shared = Rc::clone(state);
            g.every(250, move |g| match delete_vehicle(g, handle) {
                Ok(()) => {
                    clear_if(&shared, handle);
                    Ok(Flow::Stop)
                }
                Err(Error::Refused(_)) if player_driving(g, handle) => Ok(Flow::Continue),
                Err(Error::Refused(_)) => {
                    clear_if(&shared, handle);
                    viper::log!("garage: stored car could not be removed");
                    Ok(Flow::Stop)
                }
                Err(Error::EntityGone) => {
                    clear_if(&shared, handle);
                    Ok(Flow::Stop)
                }
                Err(e) => {
                    clear_if(&shared, handle);
                    viper::log!("garage: stored car removal failed: {e:?}");
                    Ok(Flow::Stop)
                }
            });
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// Removes the tracked summoned car before spawning another one.
fn despawn_summoned(g: &Game<'_>, state: &Shared) -> Result<()> {
    let summoned = state.borrow().summoned;
    let Some(s) = summoned else {
        return Ok(());
    };
    delete_vehicle(g, s.handle)?;
    if let Some(blip) = s.blip {
        let _ = g.remove_blip(blip);
    }
    clear_if(state, s.handle);
    Ok(())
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

fn clear_if(state: &Shared, handle: ScriptHandle) {
    let mut st = state.borrow_mut();
    if st.summoned.is_some_and(|s| s.handle == handle) {
        st.summoned = None;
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
    vehicle
        .entity()
        .handle()
        .map_or(false, |current| current == handle)
}

/// Removes the summoned car entity on unload (hot reload).
pub fn cleanup(g: &Game<'_>, state: &Shared) {
    state.borrow_mut().pending = None;
    state.borrow_mut().pending_at = 0;
    state.borrow_mut().swapping = None;
    let summoned = state.borrow_mut().summoned.take();
    if let Some(s) = summoned {
        if let Some(blip) = s.blip {
            let _ = g.remove_blip(blip);
        }
        if let Err(e) = delete_vehicle(g, s.handle) {
            viper::log!("garage: could not remove the summoned car on unload: {e:?}");
        }
    }
}
