//! The personal garage's Driveway face: a 10-space lot in front of the player's nearest claimed
//! safehouse.
//!
//! The claimed safehouse comes from this mod's own house list (`nearest_owned` in `lib.rs`). The lot
//! mirrors the per-house garage's 16-space driveway ring (`garage::space_spot`), with its own 10
//! spaces at 24 m instead of 15 m, half a step (18°) between the per-house spaces, so the two
//! garages' cars never share a spot.

use alloc::string::String;

use viper::{Game, Vec3};

/// The spaces of the driveway lot: one per personal garage slot.
pub const SPACES: usize = 10;

/// How far from the safehouse the lot's spaces sit, in metres: outside the per-house garage's
/// 15 m ring, so the two garages' cars never share a spot.
const LOT_RADIUS: f32 = 24.0;

const TAU: f32 = core::f32::consts::TAU;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const STEP: f32 = TAU / SPACES as f32;

/// Unit vectors from the safehouse to each space, one per 36°, starting half a step (18°) past
/// east: half way between the per-house garage's 16 spaces (22.5° apart from east). Written out
/// because `no_std` has no sine or cosine, and a table is exact.
const RING: [(f32, f32); SPACES] = [
    (0.9511, 0.3090),
    (0.5878, 0.8090),
    (0.0000, 1.0000),
    (-0.5878, 0.8090),
    (-0.9511, 0.3090),
    (-0.9511, -0.3090),
    (-0.5878, -0.8090),
    (0.0000, -1.0000),
    (0.5878, -0.8090),
    (0.9511, -0.3090),
];

/// A claimed safehouse, as this mod's house list reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Safehouse {
    pub name: String,
    pub at: Vec3,
}

/// Where space `space` of the lot around `house_at` is, and which way a car in it faces.
///
/// Spaces are `2 * π * 24 m / 10 ≈ 15.1 m` apart along the ring: wider than any car, so two kept
/// cars never overlap, and clear of the per-house garage's ring.
pub fn space_spot(house_at: Vec3, space: u8) -> (Vec3, f32) {
    let index = space as usize % SPACES;
    let (dx, dy) = RING[index];
    let at = Vec3::new(
        house_at.x + dx * LOT_RADIUS,
        house_at.y + dy * LOT_RADIUS,
        house_at.z,
    );
    // The ring runs counter-clockwise from 18° past east; a heading of 0 faces north and turns the
    // same way, so the outward heading is a quarter turn before the space's angle.
    let angle = STEP / 2.0 + index as f32 * STEP;
    let mut heading = HALF_PI - angle;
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
        // Space 2 is due north of the house and its car faces north.
        let (at2, head2) = space_spot(house, 2);
        assert!((at2.y - (house.y + LOT_RADIUS)).abs() < 0.05);
        assert!(head2.abs() < 0.001 || (head2 - TAU).abs() < 0.001);
    }

    #[test]
    fn the_lot_keeps_clear_of_the_per_house_garage() {
        // The per-house garage's 16 spaces sit on a 15 m ring; every personal space is far
        // enough from all of them that two cars never share a spot.
        let house = Vec3::new(100.0, 200.0, 5.0);
        for space in 0..SPACES as u8 {
            let (at, _) = space_spot(house, space);
            for bay in 0..crate::garage::BAYS as u8 {
                let (other, _) = crate::garage::space_spot(house, bay);
                assert!(
                    at.distance(other) > 6.0,
                    "personal space {space} is near per-house space {bay}"
                );
            }
        }
    }
}
