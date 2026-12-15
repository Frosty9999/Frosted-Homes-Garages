//! Garages: the cars a safehouse keeps.
//!
//! A house holds several named cars instead of the single driveway car it used to. Each one keeps
//! what it takes for the car to come back looking like it was left: its model, where it stood and
//! which way it faced, its tint, how dirty it was, and the customisation items it had installed.
//!
//! The records live in the mod's store, one key per car (`car.<house_id>.<name>`), with the fields
//! in one line so a value stays readable in `store.txt`:
//!
//! ```text
//! <model hex> <x> <y> <z> <heading> <tint|-> <dirt|-> <item,item,...|-> <name>
//! ```
//!
//! The old single-car record (`drive.<house_id>`, `<model> <x> <y> <z> <heading>`) is still read,
//! so a save from before garages keeps its car instead of losing it.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::{Game, Model, Result, Vec3, Vehicle};

/// The most cars one house may keep.
pub const MAX_CARS: usize = 10;

/// A car a house keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    /// The name the player gave it.
    pub name: String,
    /// The store key's last part: the name made safe for a key.
    pub key: String,
    pub model: u64,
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
    /// "Infernus · 2 mods", the right-hand side of the car's menu row.
    pub fn detail(&self, model_name: Option<&str>) -> String {
        let label = model_name.map_or_else(|| format!("model {:x}", self.model), ToString::to_string);
        if self.items.is_empty() {
            label
        } else {
            format!("{label} · {} mod(s)", self.items.len())
        }
    }
}

/// The store key for a car: the house's key prefix plus the name made safe for a key.
fn key_of(house_id: &str, name: &str) -> String {
    format!("car.{house_id}.{}", slug(name))
}

/// The key a car kept under `name` in `house_id`'s garage would have.
pub fn key_for(house_id: &str, name: &str) -> String {
    slug(name)
}

/// A name made safe for a store key: letters and digits kept, everything else `_`.
///
/// The name itself is stored in the value, so a key only has to be unique per house.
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

/// Every car a house keeps, in the order they were named.
pub fn cars(g: &Game<'_>, house_id: &str) -> Vec<Car> {
    let prefix = format!("car.{house_id}.");
    let mut out: Vec<Car> = g
        .store()
        .with_prefix(&prefix)
        .into_iter()
        .filter_map(|(key, value)| decode(&key[prefix.len()..], &value))
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    if out.is_empty() {
        // A save from before garages: its one driveway car becomes the first car of the garage.
        if let Some(car) = legacy(g, house_id) {
            out.push(car);
        }
    }
    out
}

/// One car by the key its name makes.
pub fn car(g: &Game<'_>, house_id: &str, key: &str) -> Option<Car> {
    cars(g, house_id).into_iter().find(|c| c.key == key)
}

/// The car kept under the old single-car key, read as a garage car.
fn legacy(g: &Game<'_>, house_id: &str) -> Option<Car> {
    let value = g.store().get(&format!("drive.{house_id}"))?;
    let car = decode("driveway", &value)?;
    Some(car)
}

/// Saves `car` as the house's car under its name, replacing a car of the same name.
pub fn save(g: &Game<'_>, house_id: &str, car: &Car) -> Result<()> {
    g.store().set(&format!("car.{house_id}.{}", car.key), encode(car))
}

/// Forgets the car kept under `key`, and the old single-car record if that is what it was.
pub fn forget(g: &Game<'_>, house_id: &str, key: &str) -> Result<()> {
    if key == "driveway" {
        g.store().remove(&format!("drive.{house_id}"));
    }
    g.store().remove(&format!("car.{house_id}.{key}"));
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

/// Reads the car the player is in, ready to be kept by `house_id` under `name`.
pub fn capture(g: &Game<'_>, vehicle: &Vehicle<'_>, house_id: &str, name: &str) -> Result<Car> {
    let items = vehicle
        .custom_items()
        .map(|list| list.into_iter().filter(|i| i.installed).map(|i| i.hash).collect())
        .unwrap_or_default();
    Ok(Car {
        name: name.trim().to_string(),
        key: key_of(house_id, name),
        model: vehicle.model()?.hash(),
        at: vehicle.position()?,
        heading: vehicle.heading()?,
        tint: vehicle.tint().ok(),
        dirt: vehicle.dirt().ok(),
        items,
    })
}

/// Puts a kept car back in the world where it was left, with the look it had.
pub fn restore(g: &Game<'_>, car: &Car) -> Result<Vehicle<'_>> {
    let vehicle = g.spawn_vehicle(Model::from_hash(car.model), car.at, car.heading)?;
    apply_look(g, &vehicle, car);
    Ok(vehicle)
}

/// Gives `vehicle` the tint, dirt and customisation items of `car`.
///
/// A vehicle spawned in the same call isn't set up yet: the tint and dirt are re-applied from a
/// short timer too, and items the game doesn't list for it yet are simply skipped.
pub fn apply_look(g: &Game<'_>, vehicle: &Vehicle<'_>, car: &Car) {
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
            apply_look(g, &vehicle, &car);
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
        "{:x} {:.2} {:.2} {:.2} {:.4} {tint} {dirt} {items} {}",
        car.model, car.at.x, car.at.y, car.at.z, car.heading, car.name
    )
}

/// A car read back from the store, or `None` when the line isn't a car.
fn decode(key: &str, value: &str) -> Option<Car> {
    let mut parts = value.splitn(9, ' ');
    let model = u64::from_str_radix(parts.next()?.trim_start_matches("0x"), 16).ok()?;
    let x = parts.next()?.parse::<f32>().ok()?;
    let y = parts.next()?.parse::<f32>().ok()?;
    let z = parts.next()?.parse::<f32>().ok()?;
    let heading = parts.next()?.parse::<f32>().ok()?;
    if !(x.is_finite() && y.is_finite() && z.is_finite() && heading.is_finite()) {
        return None;
    }
    // Fields added after the old single-car record: missing ones simply mean "don't know".
    let tint = parts.next().and_then(parse_tint);
    let dirt = parts.next().and_then(|d| d.parse::<f32>().ok()).filter(|d| d.is_finite());
    let items = parts
        .next()
        .map(|list| list.split(',').filter_map(|h| u32::from_str_radix(h, 16).ok()).collect())
        .unwrap_or_default();
    let name = parts.next().map(str::trim).unwrap_or("").to_string();
    let name = if name.is_empty() { key.replace('_', " ") } else { name };
    Some(Car { name, key: key.to_string(), model, at: Vec3::new(x, y, z), heading, tint, dirt, items })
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
            key: "blue_banshee".to_string(),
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
        assert_eq!(back.model, 0x4892_be1f_9e76_de37);
        assert!((back.at.x - -2351.63).abs() < 0.01 && (back.at.z - 8.42).abs() < 0.01);
        assert!((back.heading - 1.5708).abs() < 0.001);
        assert_eq!(back.tint, Some((12, 200, 250)));
        assert!((back.dirt.unwrap() - 0.25).abs() < 0.001);
        assert_eq!(back.items, alloc::vec![0x1234, 0xabcd]);
    }

    #[test]
    fn names_with_spaces_are_kept_and_keyed() {
        let c = car();
        assert_eq!(key_of("jason_house", &c.name), "car.jason_house.blue_banshee");
        assert_eq!(key_of("jason_house", "  "), "car.jason_house.car");
        let back = decode("blue_banshee", &encode(&Car { name: "Jason's truck (2)".to_string(), ..car() }))
            .expect("decodes");
        assert_eq!(back.name, "Jason's truck (2)");
    }

    #[test]
    fn the_old_single_car_record_still_reads() {
        // What v0.3.x wrote: model, position, heading and nothing else.
        let back = decode("driveway", "4892be1f9e76de37 -2351.63 -5522.83 8.42 1.5708").expect("decodes");
        assert_eq!(back.model, 0x4892_be1f_9e76_de37);
        assert_eq!(back.name, "driveway");
        assert!(back.tint.is_none() && back.dirt.is_none() && back.items.is_empty());
    }

    #[test]
    fn unknown_look_fields_are_skipped() {
        let back = decode("car_1", "abc 1.00 2.00 3.00 0.0000 - - - Car 1").expect("decodes");
        assert!(back.tint.is_none() && back.dirt.is_none() && back.items.is_empty());
        assert_eq!(back.name, "Car 1");
    }

    #[test]
    fn broken_lines_are_ignored() {
        for value in ["", "zzz 1 2 3 0", "abc 1 2 3", "abc 1 2 3 nan"] {
            assert!(decode("k", value).is_none(), "{value:?} should not decode");
        }
    }

    #[test]
    fn detail_counts_the_mods() {
        assert_eq!(car().detail(Some("Banshee")), "Banshee · 2 mod(s)");
        assert_eq!(car().detail(None), "model 4892be1f9e76de37 · 2 mod(s)");
        let plain = Car { items: Vec::new(), ..car() };
        assert_eq!(plain.detail(Some("Banshee")), "Banshee");
    }
}
