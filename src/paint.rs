//! Paint kept as typed customisation-item hashes.
//!
//! VIper's typed customisation calls (`Vehicle::custom_items`, `remove_custom_item`,
//! `add_custom_item`) cover the vehicle's appearance component, including paint items. The
//! primary paint, secondary paint and pearl colour are kept as the installed paint item hashes
//! for their appearance slots. No raw game offsets are read or written.

use viper::{Result, Vehicle};

/// A car's kept paint: primary, secondary and pearl item hashes, when installed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paints {
    pub primary: Option<u32>,
    pub secondary: Option<u32>,
    pub pearl: Option<u32>,
}

/// Appearance slot/type ids of the three paint items (primary, secondary, pearlescent).
const PRIMARY_PAINT_SLOT: u32 = 66;
const SECONDARY_PAINT_SLOT: u32 = 67;
const PEARL_PAINT_SLOT: u32 = 71;

/// Reads the paint items currently installed on `vehicle`.
pub fn capture(vehicle: &Vehicle<'_>) -> Result<Paints> {
    let mut paints = Paints::default();
    for item in vehicle.custom_items()? {
        if !item.installed {
            continue;
        }
        match item.slot {
            PRIMARY_PAINT_SLOT => paints.primary = Some(item.hash),
            SECONDARY_PAINT_SLOT => paints.secondary = Some(item.hash),
            PEARL_PAINT_SLOT => paints.pearl = Some(item.hash),
            _ => {}
        }
    }
    Ok(paints)
}

/// Puts the saved primary paint, secondary paint and pearl back on `vehicle`.
pub fn apply(vehicle: &Vehicle<'_>, paints: &Paints) -> Result<()> {
    apply_slot(vehicle, PRIMARY_PAINT_SLOT, paints.primary)?;
    apply_slot(vehicle, SECONDARY_PAINT_SLOT, paints.secondary)?;
    apply_slot(vehicle, PEARL_PAINT_SLOT, paints.pearl)?;
    Ok(())
}

/// Puts the paint item `wanted` in `slot`, replacing any item installed in that slot.
fn apply_slot(vehicle: &Vehicle<'_>, slot: u32, wanted: Option<u32>) -> Result<()> {
    let Some(hash) = wanted else {
        return Ok(());
    };
    let items = vehicle.custom_items()?;
    let mut installed = None;
    for item in &items {
        if item.slot == slot && item.installed {
            if item.hash == hash {
                return Ok(());
            }
            installed = Some(item.hash);
        }
    }
    if let Some(old) = installed {
        vehicle.remove_custom_item(old)?;
    }
    vehicle.add_custom_item(hash)?;
    Ok(())
}
