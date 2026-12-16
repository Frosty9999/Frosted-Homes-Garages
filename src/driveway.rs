//! The personal garage's Driveway face at each claimed safehouse.
//!
//! The lot used to be a fixed ring drawn 15 m around the safehouse's centre, which put cars in
//! yards, on lawns or through fences. A driveway is now a spot the player records per safehouse,
//! the same way the Garage face records its indoor spot: stand where the cars should stand and use
//! *Set driveway here*.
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

/// The spaces of the driveway lot, one per personal garage slot.
pub const SPACES: usize = 10;

/// How far apart two spaces of a recorded driveway are, along the driveway's own line.
const SPACE_GAP: f32 = 6.0;

const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;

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
    g.store().set(&heading_key, format!("{:.4}", spot.heading))?;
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

/// Where space `space` of a recorded driveway is, and which way a car in it faces.
///
/// The first space is the recorded spot itself. The others stand side by side along the driveway's
/// line, 6 m apart, alternating to either side of the recorded car: two spaces are never closer
/// than a car is wide, and none leaves the ground the player chose.
pub fn space_spot(spot: Spot, space: u8) -> (Vec3, f32) {
    let index = space as usize % SPACES;
    if index == 0 {
        return (spot.at, spot.heading);
    }
    // The right-hand vector of the recorded heading: sideways along the driveway's line, without
    // needing sine or cosine (which `no_std` doesn't have).
    let right = viper_rt::math::basis(spot.heading)[0];
    // `left` and `right` alternate: 1, -1, 2, -2, ...
    let step = ((index + 1) / 2) as f32;
    let sign = if index % 2 == 1 { 1.0 } else { -1.0 };
    let offset = step * SPACE_GAP * sign;
    let at = Vec3::new(spot.at.x + right.x * offset, spot.at.y + right.y * offset, spot.at.z);
    (at, spot.heading)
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
    fn the_first_space_is_the_recorded_spot() {
        let (at, heading) = space_spot(spot(), 0);
        assert_eq!(at, spot().at);
        assert_eq!(heading, spot().heading);
    }

    #[test]
    fn the_other_spaces_sit_alongside_without_overlapping() {
        let mut seen: Vec<Vec3> = Vec::new();
        for space in 0..SPACES as u8 {
            let (at, heading) = space_spot(spot(), space);
            assert!((at.z - spot().at.z).abs() < 0.001, "spaces stay on the recorded ground");
            assert_eq!(heading, spot().heading, "every car faces along the driveway");
            for other in &seen {
                assert!(at.distance(*other) >= 5.9, "spaces are further apart than a car");
            }
            seen.push(at);
        }
    }

    #[test]
    fn spaces_alternate_either_side_of_the_first() {
        // Facing north: space 1 is to the east, space 2 to the west, space 3 further east.
        let spot = Spot { heading: 0.0, ..spot() };
        let (one, _) = space_spot(spot, 1);
        let (two, _) = space_spot(spot, 2);
        let (three, _) = space_spot(spot, 3);
        assert!((one.x - (spot.at.x + SPACE_GAP)).abs() < 0.01);
        assert!((two.x - (spot.at.x - SPACE_GAP)).abs() < 0.01);
        assert!((three.x - (spot.at.x + 2.0 * SPACE_GAP)).abs() < 0.01);
    }

    #[test]
    fn a_turned_driveway_turns_its_spaces() {
        // Facing west (heading a quarter turn): the line of spaces runs north to south.
        let spot = Spot { heading: HALF_PI, ..spot() };
        let (one, _) = space_spot(spot, 1);
        assert!((one.x - spot.at.x).abs() < 0.01);
        assert!((one.y - (spot.at.y + SPACE_GAP)).abs() < 0.01);
    }

    #[test]
    fn keys_are_per_house() {
        let (a, _, _) = keys("jason_house");
        let (b, _, _) = keys("sunlite");
        assert_eq!(a, "garage.driveway.jason_house");
        assert_eq!(b, "garage.driveway.sunlite");
    }
}
