//! What a house on the map looks like: the kind of place it is, whether the player has it, and
//! the icon they picked for it.
//!
//! A blip is one entry of the game's blip table (its icon) plus any styles layered over it (their
//! colour or flashing). The table's entries are hashes of their `BLIP_STYLE_...` names, and the
//! framework hands out the hashes without those names, so the looks below are built from the
//! entries the SDK names, and every one of them is checked against the table before it is used.
//!
//! The kind of a place is read from the house's own id and name — `Ch.4 Hotel - Suite 701` is a
//! hotel, `Big Day Motel` a motel — so no list of kinds is stored and a house added later is
//! classified the same way.

use alloc::string::String;

use viper::{Blip, BlipType, Game};

use crate::{owned, House};

/// What kind of place a house is, as the map shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A story safehouse: a house the game gives the player.
    Story,
    /// A hotel, such as the Chapter 4 Hotel.
    Hotel,
    /// A motel.
    Motel,
    /// An apartment or private residence.
    Apartment,
    /// A spot the player added themselves.
    Custom,
}

impl Kind {
    /// What the player calls this kind of place in the menu.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Story => "story safehouse",
            Kind::Hotel => "hotel",
            Kind::Motel => "motel",
            Kind::Apartment => "apartment",
            Kind::Custom => "your own spot",
        }
    }

    /// The style layered over the marker for this kind, or `None` for a plain marker.
    ///
    /// Colours only: a kind must not change the icon, because the icon is what the player picks.
    pub fn style(self) -> Option<BlipType> {
        match self {
            Kind::Story => Some(BlipType::FRIENDLY),
            Kind::Hotel => Some(BlipType::BLUE),
            Kind::Motel => Some(BlipType::YELLOW),
            Kind::Apartment => Some(BlipType::PINK),
            Kind::Custom => Some(BlipType::GREEN),
        }
    }
}

/// The kind of place `h` is, from its own id and name.
pub fn kind(h: &House) -> Kind {
    if h.custom {
        return Kind::Custom;
    }
    let text = alloc::format!("{} {}", h.id, h.name).to_ascii_lowercase();
    // Hotel before motel: "hotel" contains "tel", and neither contains the other's word.
    if text.contains("hotel") {
        Kind::Hotel
    } else if text.contains("motel") {
        Kind::Motel
    } else if text.contains("apartment") || text.contains("residence") || text.contains("residential") {
        Kind::Apartment
    } else {
        Kind::Story
    }
}

/// Puts a blip on the car `vehicle`, naming it `name` (a personal garage's summoned car, so it
/// can be found on the map).
pub fn blip_for_vehicle(g: &Game<'_>, name: &str, vehicle: &viper::Vehicle<'_>) -> Option<Blip> {
    let blip = g.add_blip_on_vehicle(BlipType::CAR, vehicle).ok()?;
    let _ = g.set_blip_name(blip, name);
    Some(blip)
}

/// Puts the whole look of a house on its blip: its name, the colour of its kind, flashing while it
/// isn't the player's, and the icon they picked (which wins over the kind's colour).
///
/// Everything is applied in place, so a house whose state changed keeps its blip: claiming a house
/// re-dresses the marker instead of taking the map apart.
pub fn dress(g: &Game<'_>, h: &House, blip: Blip, icon: Option<(BlipType, bool)>) {
    let _ = g.set_blip_name(blip, &h.name);
    // Start from a plain marker, dropping whatever styles it carries now.
    let _ = g.set_blip_type(blip, BlipType::LOCATION);
    for style in g.blip_styles(blip) {
        let _ = g.set_blip_style(blip, style, false);
    }
    match icon {
        // The player's own choice: an icon of its own, or a colour over the marker.
        Some((kind, true)) => {
            let _ = g.set_blip_style(blip, kind, true);
        }
        Some((kind, false)) => {
            if g.set_blip_type(blip, kind).is_err() {
                // A style used as a type is up to the game: keep the marker if it refuses.
                let _ = g.set_blip_type(blip, BlipType::LOCATION);
            }
        }
        None => {
            if let Some(style) = kind(h).style() {
                let _ = g.set_blip_style(blip, style, true);
            }
        }
    }
    if !owned(g, &h.id) {
        // Not the player's yet: it flashes.
        let _ = g.set_blip_style(blip, BlipType::FLASH, true);
    }
}

/// A label for a house's row in the menu, e.g. "motel · yours".
pub fn menu_detail(kind: Kind, claimed: bool) -> String {
    let owner = if claimed { "yours" } else { "not claimed" };
    alloc::format!("{} · {owner}", kind.label())
}

/// What a group of houses of this kind is called in the menu.
pub fn title(kind: Kind) -> &'static str {
    match kind {
        Kind::Story => "Story safehouses",
        Kind::Hotel => "Hotels",
        Kind::Motel => "Motels",
        Kind::Apartment => "Apartments",
        Kind::Custom => "Your own spots",
    }
}

/// Every kind, in the order the menu lists them.
pub const KINDS: [Kind; 5] = [Kind::Story, Kind::Hotel, Kind::Motel, Kind::Apartment, Kind::Custom];
