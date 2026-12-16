//! The personal garage's Garage face location, kept in this mod's own store keys.
//!
//! `garage.location` holds `x,y,z`, `garage.location.heading` the heading in radians and
//! `garage.location.interior` the game interior id read from the player at recording time
//! (never a hardcoded interior hash). The per-house garage keys are never touched.

use alloc::format;
use viper::{Error, Game, Result, Vec3};

const LOCATION_KEY: &str = "garage.location";
const HEADING_KEY: &str = "garage.location.heading";
const INTERIOR_KEY: &str = "garage.location.interior";

/// A recorded indoor garage spot: position, heading and the interior id read at recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Location {
    pub at: Vec3,
    pub heading: f32,
    pub interior: u32,
}

/// Reads the recorded garage location, or `None` when none is recorded or it is unreadable.
pub fn load(g: &Game<'_>) -> Option<Location> {
    let at = g.store().get_vec3(LOCATION_KEY)?;
    if !(at.x.is_finite() && at.y.is_finite() && at.z.is_finite()) {
        return None;
    }
    let heading = g
        .store()
        .get(HEADING_KEY)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|h| h.is_finite())?;
    let interior = g.store().get(INTERIOR_KEY)?.trim().parse::<u32>().ok()?;
    Some(Location { at, heading, interior })
}

/// Persists the recorded garage location in this mod's own store keys.
pub fn save(g: &Game<'_>, location: &Location) -> Result<()> {
    if !(location.at.x.is_finite()
        && location.at.y.is_finite()
        && location.at.z.is_finite()
        && location.heading.is_finite())
    {
        return Err(Error::InvalidArgument("the garage location must be finite"));
    }
    g.store().set_vec3(LOCATION_KEY, location.at)?;
    g.store().set(HEADING_KEY, format!("{:.4}", location.heading))?;
    g.store().set(INTERIOR_KEY, location.interior)?;
    g.store().save()?;
    Ok(())
}
