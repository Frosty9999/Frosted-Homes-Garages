//! The personal garage's Driveway face: a 10-space lot in front of the player's nearest claimed
//! safehouse.
//!
//! The claimed safehouse comes from this mod's own house list (`nearest_owned` in `lib.rs`). The lot
//! has the ten spaces of the personal garage, and no others: the space of a slot is its own.

use alloc::string::String;

use viper::{Game, Vec3};

/// The spaces of the driveway lot: one per personal garage slot.
pub const SPACES: usize = 10;

/// How far from the safehouse the lot's spaces sit, in metres.
const LOT_RADIUS: f32 = 15.0;

const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const STEP: f32 = TAU / SPACES as f32;

/// Unit vectors from the safehouse to each space, one per 36°: the lot runs counter-clockwise
/// from east. Written out because `no_std` has no sine or cosine, and a table is exact.
const RING: [(f32, f32); SPACES] = [
    (1.0000, 0.0000),
    (0.8090, 0.5878),
    (0.3090, 0.9511),
    (-0.3090, 0.9511),
    (-0.8090, 0.5878),
    (-1.0000, 0.0000),
    (-0.8090, -0.5878),
    (-0.3090, -0.9511),
    (0.3090, -0.9511),
    (0.8090, -0.5878),
];

/// A claimed safehouse, as this mod's house list reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Safehouse {
    pub name: String,
    pub at: Vec3,
}

/// Where space `space` of the lot around `house_at` is, and which way a car in it faces.
///
/// Spaces are `2 * π * 15 m / 10 ≈ 9.4 m` apart along the ring: wider than any car, so two kept
/// cars never overlap.
pub fn space_spot(house_at: Vec3, space: u8) -> (Vec3, f32) {
    let index = space as usize % SPACES;
    let (dx, dy) = RING[index];
    let at = Vec3::new(
        house_at.x + dx * LOT_RADIUS,
        house_at.y + dy * LOT_RADIUS,
        house_at.z,
    );
    // The ring runs counter-clockwise from east; a heading of 0 faces north and turns the same way,
    // so the outward heading is a quarter turn before the space's angle.
    let mut heading = HALF_PI - index as f32 * STEP;
    while heading < 0.0 {
        heading += TAU;
    }
    (at, heading)
}

/// The player's claimed safehouse nearest them, from this mod's own house list.
pub fn claimed(g: &Game<'_>) -> Option<Safehouse> {
    let me = g.player().ok()?;
    let at = me.position().ok()?;
    crate::nearest_owned(g, at, f32::MAX).map(|h| Safehouse { name: h.name, at: h.at })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lot_has_ten_spaces_in_a_ring() {
        let house = Vec3::new(100.0, 200.0, 5.0);
        let mut seen: Vec<Vec3> = Vec::new();
        for space in 0..SPACES as u8 {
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
    }
}
