//! The personal garage's Driveway face at each claimed safehouse.
//!
//! The lot used to be a fixed ring drawn 15 m around the safehouse's centre, which put cars in
//! yards, on lawns or through fences. A driveway is now a spot the player records per safehouse,
//! the same way the Garage face records its indoor spot: stand where the cars should stand and use
//! *Set driveway here*. The spot is the player's own position and heading, taken as they stand.
//!
//! **One spot for all ten slots.** Only one car is ever out, so every slot spawns at the same
//! recorded spot: picking another slot in the dropdown replaces the car in that spot with the newly
//! selected one, rather than spreading ten cars over ten places.
//!
//! `garage.driveway.<house id>` holds `x,y,z`, `garage.driveway.<house id>.heading` the heading in
//! radians, and `garage.driveway.<house id>.interior` the game interior id (0 for outside), so a
//! house whose driveway is recorded and one that isn't are told apart.
//!
//! A house with no driveway recorded has no lot: the Driveway face says so and puts no car out,
//! rather than dropping one on the ground where it guesses.

use alloc::format;
use alloc::string::String;

use viper::{Error, Game, Result, Vec3};

/// A claimed safehouse, as this mod's house list reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Safehouse {
    pub id: String,
    pub name: String,
    pub at: Vec3,
}

/// A recorded driveway: where the first car stands, which way it faces, and the interior it is in
/// (0 when it is outside).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec3,
    pub heading: f32,
    pub interior: u32,
}

/// The store keys of a house's driveway.
fn keys(house_id: &str) -> (String, String, String) {
    (
        format!("garage.driveway.{house_id}"),
        format!("garage.driveway.{house_id}.heading"),
        format!("garage.driveway.{house_id}.interior"),
    )
}

/// Reads the driveway recorded for `house_id`, if there is one.
pub fn load(g: &Game<'_>, house_id: &str) -> Option<Spot> {
    let (at_key, heading_key, interior_key) = keys(house_id);
    let at = g.store().get_vec3(&at_key)?;
    if !(at.x.is_finite() && at.y.is_finite() && at.z.is_finite()) {
        return None;
    }
    let heading = g
        .store()
        .get(&heading_key)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|h| h.is_finite())?;
    // Absent for outside driveways, which is fine: 0 means outside.
    let interior = g
        .store()
        .get(&interior_key)
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(0);
    Some(Spot { at, heading, interior })
}

/// Records `spot` as `house_id`'s driveway.
pub fn save(g: &Game<'_>, house_id: &str, spot: &Spot) -> Result<()> {
    if !(spot.at.x.is_finite() && spot.at.y.is_finite() && spot.at.z.is_finite() && spot.heading.is_finite()) {
        return Err(Error::InvalidArgument("the driveway has to be on the map"));
    }
    let (at_key, heading_key, interior_key) = keys(house_id);
    g.store().set_vec3(&at_key, spot.at)?;
    g.store().set(&heading_key, format!("{}", spot.heading))?;
    g.store().set(&interior_key, spot.interior)?;
    g.store().save()?;
    Ok(())
}

/// Forgets `house_id`'s driveway, so the Driveway face asks for one again.
pub fn clear(g: &Game<'_>, house_id: &str) {
    let (at_key, heading_key, interior_key) = keys(house_id);
    g.store().remove(&at_key);
    g.store().remove(&heading_key);
    g.store().remove(&interior_key);
}

/// Where a car stands for a driveway: the one recorded spot, whichever slot it belongs to.
///
/// Every slot shares the spot, because only one car is out at a time: a different slot replaces the
/// car standing there instead of being given a place of its own.
pub fn space_spot(spot: Spot, _slot: u8) -> (Vec3, f32) {
    (spot.at, spot.heading)
}

/// Points a driveway to the player's current position and heading.
pub fn spot_here(g: &Game<'_>, house_id: &str) -> Result<Spot> {
    let me = g.player()?;
    let spot = Spot {
        at: me.position()?,
        heading: me.heading()?,
        interior: me.interior()?.unwrap_or(0),
    };
    save(g, house_id, &spot)?;
    Ok(spot)
}

/// The player's claimed safehouse nearest them, from this mod's own house list.
pub fn claimed(g: &Game<'_>) -> Option<Safehouse> {
    let me = g.player().ok()?;
    let at = me.position().ok()?;
    crate::nearest_owned(g, at, f32::MAX).map(|h| Safehouse {
        id: h.id,
        name: h.name,
        at: h.at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot() -> Spot {
        Spot {
            at: Vec3::new(100.0, 200.0, 5.0),
            heading: 0.0,
            interior: 0,
        }
    }

    #[test]
    fn every_slot_stands_in_the_one_recorded_spot() {
        let spot = spot();
        for slot in 0..10u8 {
            let (at, heading) = space_spot(spot, slot);
            assert_eq!(at, spot.at, "slot {slot} uses the recorded spot");
            assert_eq!(heading, spot.heading, "slot {slot} faces the recorded way");
        }
    }

    #[test]
    fn a_turned_driveway_keeps_its_heading() {
        let spot = Spot { heading: 1.25, ..spot() };
        let (at, heading) = space_spot(spot, 7);
        assert_eq!(at, spot.at);
        assert_eq!(heading, 1.25);
    }

    #[test]
    fn keys_are_per_house() {
        let (a, _, _) = keys("jason_house");
        let (b, _, _) = keys("sunlite");
        assert_eq!(a, "garage.driveway.jason_house");
        assert_eq!(b, "garage.driveway.sunlite");
    }
}
