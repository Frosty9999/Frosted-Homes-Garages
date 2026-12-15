//! Garages: the cars a safehouse keeps, and the spaces it keeps them in.
//!
//! A house holds up to [`BAYS`] cars, one per space of a small lot that runs around it. Each space
//! has a fixed position and heading a few metres apart, so two kept cars can never come back on
//! top of each other, and a car always returns to its own space rather than to wherever it was
//! left (which for two cars in the same driveway was often the same spot).
//!
//! A car keeps what it takes to come back looking like it was left: its model, the space it has,
//! its tint, how dirty it was, and the customisation items it had installed.
//!
//! Records live in the mod's store, one key per car (`car.<house_id>.<id>`), with the fields in one
//! line so a value stays readable in `store.txt`:
//!
//! ```text
//! v2 <model hex> <x> <y> <z> <heading> <space> <tint|-> <dirt|-> <item,...|-> <name>
//! ```
//!
//! Two older forms are still read, so no save loses a car:
//!
//! - the garage's first version (`<model> <x> <y> <z> <heading> <tint> <dirt> <items> <name>`), whose
//!   cars are given a free space as they are read;
//! - the single driveway car before that (`drive.<house_id>`, `<model> <x> <y> <z> <heading>`).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::{Game, Model, Result, Vec3, Vehicle};

/// The spaces one house's lot has, and so the cars it may keep: one car per space.
pub const BAYS: usize = 16;

/// How far from the house the lot's spaces sit, in metres.
const LOT_RADIUS: f32 = 15.0;

/// A space with no car in it, as stored in a record read from an older form.
const NO_SPACE: u8 = u8::MAX;

const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const STEP: f32 = TAU / BAYS as f32;

/// Unit vectors from the house to each space, one per 22.5°: the lot runs counter-clockwise from
/// east. Written out because `no_std` has no sine or cosine, and a table is exact.
const RING: [(f32, f32); BAYS] = [
    (1.0000, 0.0000),
    (0.9239, 0.3827),
    (0.7071, 0.7071),
    (0.3827, 0.9239),
    (0.0000, 1.0000),
    (-0.3827, 0.9239),
    (-0.7071, 0.7071),
    (-0.9239, 0.3827),
    (-1.0000, 0.0000),
    (-0.9239, -0.3827),
    (-0.7071, -0.7071),
    (-0.3827, -0.9239),
    (0.0000, -1.0000),
    (0.3827, -0.9239),
    (0.7071, -0.7071),
    (0.9239, -0.3827),
];

/// Where space `space` of the lot around `house_at` is, and which way a car in it faces (outward).
///
/// Spaces are `2 * π * 15 m / 16 ≈ 5.9 m` apart along the ring: wider than any car, so two kept
/// cars never overlap.
pub fn space_spot(house_at: Vec3, space: u8) -> (Vec3, f32) {
    let (dx, dy) = RING[space as usize % BAYS];
    let at = Vec3::new(
        house_at.x + dx * LOT_RADIUS,
        house_at.y + dy * LOT_RADIUS,
        house_at.z,
    );
    // The ring runs from east counter-clockwise; a heading of 0 faces north and turns the same way,
    // so the outward heading is a quarter turn before the space's angle.
    let mut heading = HALF_PI - space as f32 * STEP;
    while heading < 0.0 {
        heading += TAU;
    }
    (at, heading)
}

/// A car a house keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    /// The name the player gave it.
    pub name: String,
    /// The record's key within the house's garage, unique per car whatever it is called.
    pub id: String,
    /// The space of the lot the car belongs to.
    pub space: u8,
    pub model: u64,
    /// Where the car was left; its space decides where it comes back.
    pub at: Vec3,
    pub heading: f32,
    /// Tint colour, when the car has one to keep.
    pub tint: Option<(u8, u8, u8)>,
    /// Dirt level (0 clean, 1 filthy), when it could be read.
    pub dirt: Option<f32>,
    /// Hashes of the customisation items installed on it.
    pub items: Vec<u32>,
}

impl Car {
    /// "Infernus · 2 mods · space 3", the right-hand side of the car's menu row.
    pub fn detail(&self, model_name: Option<&str>) -> String {
        let label = model_name.map_or_else(|| format!("model {:x}", self.model), ToString::to_string);
        let mods = if self.items.is_empty() {
            String::new()
        } else {
            format!(" · {} mod(s)", self.items.len())
        };
        format!("{label}{mods} · space {}", self.space + 1)
    }
}

/// A name made safe for a store key: letters and digits kept, everything else `_`.
fn slug(name: &str) -> String {
    let s: String = name
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        String::from("car")
    } else {
        trimmed.to_string()
    }
}

/// A key no other car of this house uses: the name's own, or the name with a number added.
///
/// Two cars may be called the same thing ("my car", "my car"): they get separate records, so
/// parking the second never overwrites the first.
pub fn unique_id(kept: &[Car], name: &str) -> String {
    let base = slug(name);
    if !kept.iter().any(|c| c.id == base) {
        return base;
    }
    for n in 2..=kept.len() + 2 {
        let id = format!("{base}_{n}");
        if !kept.iter().any(|c| c.id == id) {
            return id;
        }
    }
    format!("{base}_{}", kept.len() + 3)
}

/// The lowest space of the lot with no car in it, if the lot has one free.
pub fn free_space(kept: &[Car]) -> Option<u8> {
    (0..BAYS as u8).find(|space| !kept.iter().any(|c| c.space == *space))
}

/// Every car a house keeps, in the order of its spaces.
pub fn cars(g: &Game<'_>, house_id: &str) -> Vec<Car> {
    let prefix = format!("car.{house_id}.");
    let mut out: Vec<Car> = g
        .store()
        .with_prefix(&prefix)
        .into_iter()
        .filter_map(|(key, value)| decode(&key[prefix.len()..], &value))
        .collect();
    if out.is_empty() {
        // A save from before garages: its one driveway car becomes the first car of the lot.
        if let Some(car) = legacy(g, house_id) {
            out.push(car);
        }
    }
    // Records from the older forms carry no space: give each the first free one, so every car has
    // a spot of its own.
    let mut used: Vec<u8> = out.iter().map(|c| c.space).filter(|s| *s != NO_SPACE).collect();
    for car in out.iter_mut() {
        if car.space == NO_SPACE {
            car.space = (0..BAYS as u8).find(|s| !used.contains(s)).unwrap_or(0);
            used.push(car.space);
        }
    }
    out.sort_by_key(|c| c.space);
    out
}

/// One car by the key its record is kept under.
pub fn car(g: &Game<'_>, house_id: &str, id: &str) -> Option<Car> {
    cars(g, house_id).into_iter().find(|c| c.id == id)
}

/// The car kept under the old single-car key, read as a garage car.
fn legacy(g: &Game<'_>, house_id: &str) -> Option<Car> {
    let value = g.store().get(&format!("drive.{house_id}"))?;
    decode("driveway", &value)
}

/// Saves `car` under its id, replacing the car kept there.
pub fn save(g: &Game<'_>, house_id: &str, car: &Car) -> Result<()> {
    g.store().set(&format!("car.{house_id}.{}", car.id), encode(car))
}

/// Forgets the car kept under `id`, and the old single-car record if that is what it was.
pub fn forget(g: &Game<'_>, house_id: &str, id: &str) -> Result<()> {
    if id == "driveway" {
        g.store().remove(&format!("drive.{house_id}"));
        return Ok(());
    }
    g.store().remove(&format!("car.{house_id}.{id}"));
    Ok(())
}

/// Forgets every car of a house.
pub fn clear(g: &Game<'_>, house_id: &str) {
    let prefix = format!("car.{house_id}.");
    let keys: Vec<String> = g.store().with_prefix(&prefix).into_iter().map(|(k, _)| k).collect();
    for key in keys {
        g.store().remove(&key);
    }
    g.store().remove(&format!("drive.{house_id}"));
}

/// The car of `kept` that `model` at `at` already is, when the player parks the same car twice.
pub fn same_car<'a>(kept: &'a [Car], model: u64, at: Vec3) -> Option<&'a Car> {
    kept.iter()
        .find(|c| c.model == model && c.at.distance(at) < 2.5)
}

/// Reads the car the player is in, ready to be kept under `name` in `space`.
pub fn capture(vehicle: &Vehicle<'_>, name: &str, id: &str, space: u8) -> Result<Car> {
    let items = vehicle
        .custom_items()
        .map(|list| list.into_iter().filter(|i| i.installed).map(|i| i.hash).collect())
        .unwrap_or_default();
    Ok(Car {
        name: name.trim().to_string(),
        id: id.to_string(),
        space,
        model: vehicle.model()?.hash(),
        at: vehicle.position()?,
        heading: vehicle.heading()?,
        tint: vehicle.tint().ok(),
        dirt: vehicle.dirt().ok(),
        items,
    })
}

/// Puts a kept car back in its space of the lot around `house_at`, with the look it had.
pub fn restore<'g>(g: &'g Game<'g>, car: &Car, house_at: Vec3) -> Result<Vehicle<'g>> {
    let (at, heading) = space_spot(house_at, car.space);
    let vehicle = g.spawn_vehicle(Model::from_hash(car.model), at, heading)?;
    apply_look(&vehicle, car);
    Ok(vehicle)
}

/// Gives `vehicle` the tint, dirt and customisation items of `car`.
///
/// A vehicle spawned in the same call isn't set up yet: the look is re-applied from a short timer
/// too, and items the game doesn't list for it yet are simply skipped.
pub fn apply_look(vehicle: &Vehicle<'_>, car: &Car) {
    if let Some((r, gr, b)) = car.tint {
        let _ = vehicle.set_tint(r, gr, b);
    }
    if let Some(dirt) = car.dirt {
        let _ = vehicle.set_dirt(dirt);
    }
    for &hash in &car.items {
        let _ = vehicle.add_custom_item(hash);
    }
}

/// Runs the look again a moment after the car spawns, when the game has finished setting it up.
pub fn reapply_look(g: &Game<'_>, handle: viper::ScriptHandle, car: Car) {
    g.after(600, move |g| {
        if let Some(vehicle) = g.vehicle_from_handle(handle) {
            apply_look(&vehicle, &car);
        }
        Ok(())
    });
}

/// The name the game shows for a car's model, when it has one.
pub fn model_name(g: &Game<'_>, model: u64) -> Option<String> {
    let wanted = Model::from_hash(model);
    g.vehicle_models()
        .into_iter()
        .find(|m| m.model == wanted && !m.name.is_empty())
        .map(|m| m.name)
}

/// One car as it is written to the store.
fn encode(car: &Car) -> String {
    let tint = car
        .tint
        .map_or_else(|| String::from("-"), |(r, g, b)| format!("{r:02x}{b:02x}{g:02x}"));
    let dirt = car.dirt.map_or_else(|| String::from("-"), |d| format!("{d:.3}"));
    let items = if car.items.is_empty() {
        String::from("-")
    } else {
        car.items.iter().map(|h| format!("{h:x}")).collect::<Vec<String>>().join(",")
    };
    format!(
        "v2 {:x} {:.2} {:.2} {:.2} {:.4} {} {tint} {dirt} {items} {}",
        car.model, car.at.x, car.at.y, car.at.z, car.heading, car.space, car.name
    )
}

/// A car read back from the store, or `None` when the line isn't a car.
fn decode(id: &str, value: &str) -> Option<Car> {
    let (rest, with_space) = match value.strip_prefix("v2 ") {
        Some(rest) => (rest, true),
        None => (value, false),
    };
    let (model, at, heading, tail) = parse_head(rest)?;
    let mut fields = tail.splitn(if with_space { 6 } else { 5 }, ' ');
    let space = if with_space {
        fields.next()?.parse::<u8>().ok().filter(|s| (*s as usize) < BAYS).unwrap_or(NO_SPACE)
    } else {
        NO_SPACE
    };
    let tint = fields.next().and_then(parse_tint);
    let dirt = fields.next().and_then(|d| d.parse::<f32>().ok()).filter(|d| d.is_finite());
    let items = fields
        .next()
        .map(|list| list.split(',').filter_map(|h| u32::from_str_radix(h, 16).ok()).collect())
        .unwrap_or_default();
    let name = fields.next().map(str::trim).unwrap_or("").to_string();
    let name = if name.is_empty() { id.replace('_', " ") } else { name };
    Some(Car { name, id: id.to_string(), space, model, at, heading, tint, dirt, items })
}

/// The fields every form starts with: model, position and heading.
fn parse_head(rest: &str) -> Option<(u64, Vec3, f32, &str)> {
    let mut head = rest.splitn(6, ' ');
    let model = u64::from_str_radix(head.next()?.trim_start_matches("0x"), 16).ok()?;
    let x = head.next()?.parse::<f32>().ok()?;
    let y = head.next()?.parse::<f32>().ok()?;
    let z = head.next()?.parse::<f32>().ok()?;
    let heading = head.next()?.parse::<f32>().ok()?;
    if !(x.is_finite() && y.is_finite() && z.is_finite() && heading.is_finite()) {
        return None;
    }
    // The fields after the heading: empty for the oldest record, which had none.
    Some((model, Vec3::new(x, y, z), heading, head.next().unwrap_or("")))
}

/// A `rggbb`-packed tint (`rrgbb` order: red, blue, green written back as red, green, blue).
fn parse_tint(text: &str) -> Option<(u8, u8, u8)> {
    if text == "-" || text.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&text[0..2], 16).ok()?;
    let b = u8::from_str_radix(&text[2..4], 16).ok()?;
    let g = u8::from_str_radix(&text[4..6], 16).ok()?;
    Some((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> Car {
        Car {
            name: "Blue Banshee".to_string(),
            id: "blue_banshee".to_string(),
            space: 2,
            model: 0x4892_be1f_9e76_de37,
            at: Vec3::new(-2351.63, -5522.83, 8.42),
            heading: 1.5708,
            tint: Some((12, 200, 250)),
            dirt: Some(0.25),
            items: alloc::vec![0x1234, 0xabcd],
        }
    }

    #[test]
    fn a_car_survives_a_round_trip() {
        let text = encode(&car());
        let back = decode("blue_banshee", &text).expect("decodes");
        assert_eq!(back.name, "Blue Banshee");
        assert_eq!(back.space, 2);
        assert_eq!(back.model, 0x4892_be1f_9e76_de37);
        assert!((back.at.x - -2351.63).abs() < 0.01 && (back.at.z - 8.42).abs() < 0.01);
        assert!((back.heading - 1.5708).abs() < 0.001);
        assert_eq!(back.tint, Some((12, 200, 250)));
        assert!((back.dirt.unwrap() - 0.25).abs() < 0.001);
        assert_eq!(back.items, alloc::vec![0x1234, 0xabcd]);
    }

    #[test]
    fn two_cars_may_share_a_name_without_sharing_a_record() {
        let kept = alloc::vec![Car { id: "my_car".to_string(), ..car() }];
        assert_eq!(unique_id(&kept, "My car"), "my_car_2");
        let kept = alloc::vec![
            Car { id: "my_car".to_string(), ..car() },
            Car { id: "my_car_2".to_string(), ..car() },
        ];
        assert_eq!(unique_id(&kept, "my car"), "my_car_3");
        assert_eq!(unique_id(&[], "My Car"), "my_car");
    }

    #[test]
    fn spaces_are_one_per_car_and_never_shared() {
        let mut kept = Vec::new();
        for i in 0..BAYS {
            let space = free_space(&kept).expect("a free space");
            assert_eq!(space as usize, i, "the lowest free space is taken next");
            kept.push(Car { id: format!("c{i}"), space, ..car() });
        }
        assert_eq!(free_space(&kept), None, "a full lot has no free space");
    }

    #[test]
    fn space_spots_are_a_lot_apart_and_face_outwards() {
        let house = Vec3::new(100.0, 200.0, 5.0);
        let mut seen: Vec<Vec3> = Vec::new();
        for space in 0..BAYS as u8 {
            let (at, _) = space_spot(house, space);
            assert!((at.z - house.z).abs() < 0.001, "spaces stay on the house's ground");
            assert!((at.distance(house) - LOT_RADIUS).abs() < 0.05, "every space is on the ring");
            for other in &seen {
                assert!(at.distance(*other) > 3.0, "spaces are further apart than any car");
            }
            seen.push(at);
        }
        // Space 0 is due east of the house and its car faces east.
        let (at0, head0) = space_spot(house, 0);
        assert!((at0.x - (house.x + LOT_RADIUS)).abs() < 0.05);
        assert!((head0 - HALF_PI).abs() < 0.001);
        // Space 4 is due north and its car faces north.
        let (at4, head4) = space_spot(house, 4);
        assert!((at4.y - (house.y + LOT_RADIUS)).abs() < 0.05);
        assert!(head4.abs() < 0.001 || (head4 - TAU).abs() < 0.001);
    }

    #[test]
    fn names_with_spaces_are_kept() {
        let back = decode("blue_banshee", &encode(&Car { name: "Jason's truck (2)".to_string(), ..car() }))
            .expect("decodes");
        assert_eq!(back.name, "Jason's truck (2)");
    }

    #[test]
    fn the_first_garage_format_still_reads_and_gets_a_space() {
        let back = decode("driveway", "4892be1f9e76de37 -2351.63 -5522.83 8.42 1.5708 - - - Old Car")
            .expect("decodes");
        assert_eq!(back.name, "Old Car");
        assert_eq!(back.space, NO_SPACE, "no space is assigned until it is read by cars()");
        assert!(back.tint.is_none() && back.dirt.is_none() && back.items.is_empty());
    }

    #[test]
    fn the_old_single_car_record_still_reads() {
        let back = decode("driveway", "4892be1f9e76de37 -2351.63 -5522.83 8.42 1.5708").expect("decodes");
        assert_eq!(back.name, "driveway");
        assert_eq!(back.space, NO_SPACE);
        assert_eq!(back.model, 0x4892_be1f_9e76_de37);
    }

    #[test]
    fn broken_lines_are_ignored() {
        for value in ["", "zzz 1 2 3 0", "abc 1 2 3", "abc 1 2 3 nan", "v2 abc 1 2 3"] {
            assert!(decode("k", value).is_none(), "{value:?} should not decode");
        }
    }

    #[test]
    fn detail_names_the_space() {
        assert_eq!(car().detail(Some("Banshee")), "Banshee · 2 mod(s) · space 3");
        let plain = Car { items: Vec::new(), ..car() };
        assert_eq!(plain.detail(Some("Banshee")), "Banshee · space 3");
    }
}
