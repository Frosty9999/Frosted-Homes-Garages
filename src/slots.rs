//! The 10 fixed personal garage slots, kept as data in this mod's own store.
//!
//! Each occupied slot lives under its own key `garage.slot.<0..9>` in this mod's store
//! (`mods/viper-frosted-homes-garages/store.txt`). The line `v1 <model hex> <primary|-> <secondary|->
//! <pearl|-> <name>` keeps the model hash (u64), the player-assigned name and the paint item
//! hashes.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::{Error, Game, Model, Result};

use crate::paint::Paints;

/// The fixed number of personal garage slots, always listed in this order.
pub const SLOTS: usize = 10;

/// Prefix of this mod's own store keys.
const KEY_PREFIX: &str = "garage.slot.";

/// A car kept in one fixed slot: model hash, player-assigned name and paints.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotCar {
    pub model: u64,
    pub name: String,
    pub paints: Paints,
}

/// The store key for `slot` (0..=9).
pub fn key(slot: u8) -> String {
    format!("{KEY_PREFIX}{slot}")
}

/// Reads the car kept in `slot`, or `None` when the slot is empty (or its line is unreadable).
pub fn load(g: &Game<'_>, slot: u8) -> Option<SlotCar> {
    if slot as usize >= SLOTS {
        return None;
    }
    let value = g.store().get(&key(slot))?;
    decode(slot, &value)
}

/// The occupied slots in their fixed display order.
pub fn occupied(g: &Game<'_>) -> Vec<u8> {
    (0..SLOTS)
        .filter_map(|slot| {
            let slot = slot as u8;
            load(g, slot).map(|_| slot)
        })
        .collect()
}

/// The lowest-numbered slot that can accept another car, or `None` when all 10 are occupied.
pub fn first_empty(g: &Game<'_>) -> Option<u8> {
    first_empty_from(|slot| load(g, slot).is_some())
}

fn first_empty_from(mut is_occupied: impl FnMut(u8) -> bool) -> Option<u8> {
    (0..SLOTS as u8).find(|&slot| !is_occupied(slot))
}

/// Writes `car` into `slot` in this mod's store.
pub fn save(g: &Game<'_>, slot: u8, car: &SlotCar) -> Result<()> {
    if slot as usize >= SLOTS {
        return Err(Error::InvalidArgument("the garage slot is 0 to 9"));
    }
    g.store().set(&key(slot), encode(car))
}

/// Deletes only `slot`'s data from this mod's store; returns whether it had any.
pub fn forget(g: &Game<'_>, slot: u8) -> Result<bool> {
    if slot as usize >= SLOTS {
        return Err(Error::InvalidArgument("the garage slot is 0 to 9"));
    }
    let removed = g.store().remove(&key(slot));
    if removed {
        g.store().save()?;
    }
    Ok(removed)
}

/// Exchanges the cars of slots `a` and `b` in this mod's store keys; an occupied slot and an
/// Empty slot move the car into the Empty slot. Refuses cleanly when both are Empty.
pub fn swap(g: &Game<'_>, a: u8, b: u8) -> Result<()> {
    if a as usize >= SLOTS || b as usize >= SLOTS {
        return Err(Error::InvalidArgument("the garage slot is 0 to 9"));
    }
    if a == b {
        return Ok(());
    }
    let first = load(g, a);
    let second = load(g, b);
    match (first, second) {
        (None, None) => Err(Error::Refused("both slots are Empty")),
        (None, Some(car)) => {
            save(g, a, &car)?;
            forget(g, b)?;
            Ok(())
        }
        (Some(car), None) => {
            save(g, b, &car)?;
            forget(g, a)?;
            Ok(())
        }
        (Some(one), Some(two)) => {
            save(g, a, &two)?;
            save(g, b, &one)?;
            g.store().save()?;
            Ok(())
        }
    }
}

/// The display name the game gives for `hash`, when it has one.
pub fn model_name(g: &Game<'_>, hash: u64) -> Option<String> {
    let wanted = Model::from_hash(hash);
    g.vehicle_models()
        .into_iter()
        .find(|m| m.model == wanted && !m.name.is_empty())
        .map(|m| m.name)
}

fn encode(car: &SlotCar) -> String {
    format!(
        "v1 {:x} {} {} {} {}",
        car.model,
        encode_paint(car.paints.primary),
        encode_paint(car.paints.secondary),
        encode_paint(car.paints.pearl),
        car.name
    )
}

fn encode_paint(paint: Option<u32>) -> String {
    match paint {
        Some(hash) => format!("{hash:x}"),
        None => String::from("-"),
    }
}

fn decode(slot: u8, value: &str) -> Option<SlotCar> {
    let rest = value.strip_prefix("v1 ")?;
    // Five fields follow the header, and the name is the last one: split into at most five so a
    // name with spaces stays whole. A missing field is a broken line, not an unnamed car.
    let mut fields = rest.splitn(5, ' ');
    let model = u64::from_str_radix(fields.next()?, 16).ok()?;
    let primary = decode_paint(fields.next()?)?;
    let secondary = decode_paint(fields.next()?)?;
    let pearl = decode_paint(fields.next()?)?;
    let name = fields.next()?.trim();
    let name = if name.is_empty() {
        format!("Slot {}", slot as usize + 1)
    } else {
        name.to_string()
    };
    Some(SlotCar {
        model,
        name,
        paints: Paints { primary, secondary, pearl },
    })
}

fn decode_paint(text: &str) -> Option<Option<u32>> {
    if text == "-" {
        return Some(None);
    }
    u32::from_str_radix(text, 16).ok().map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> SlotCar {
        SlotCar {
            model: 0x4892_be1f_9e76_de37,
            name: String::from("Blue Banshee"),
            paints: Paints {
                primary: Some(0x12ab),
                secondary: Some(0x34cd),
                pearl: Some(0x56ef),
            },
        }
    }

    #[test]
    fn first_empty_chooses_the_lowest_available_slot() {
        assert_eq!(first_empty_from(|slot| slot < 3 || slot > 4), Some(3));
        assert_eq!(first_empty_from(|_| false), Some(0));
        assert_eq!(first_empty_from(|_| true), None);
    }

    #[test]
    fn a_car_round_trips() {
        let back = decode(2, &encode(&car())).expect("decodes");
        assert_eq!(back, car());
    }

    #[test]
    fn paint_fields_can_be_empty() {
        let plain = SlotCar { paints: Paints::default(), ..car() };
        let back = decode(0, &encode(&plain)).expect("decodes");
        assert_eq!(back.paints, Paints::default());
    }

    #[test]
    fn a_name_with_spaces_is_kept() {
        let named = SlotCar { name: String::from("Jason's truck (2)"), ..car() };
        let back = decode(1, &encode(&named)).expect("decodes");
        assert_eq!(back.name, "Jason's truck (2)");
    }

    #[test]
    fn broken_lines_are_ignored() {
        for value in [
            "",
            "v1",
            "v1 zzz 1 2 3 name",
            "v1 abc 1 2",
            "v1 abc zz - - name",
            "v1 abc - - -",
            "abc 1 - - - name",
        ] {
            assert!(decode(0, value).is_none(), "{value:?} should not decode");
        }
    }

    #[test]
    fn keys_stay_in_this_mods_store() {
        assert_eq!(key(0), "garage.slot.0");
        assert_eq!(key(9), "garage.slot.9");
    }
}
