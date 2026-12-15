//! Named clothing: what the wardrobe editor shows for each piece an outfit holds.
//!
//! An outfit is a list of [`Item`]s (`hash` + `variant`), and on its own a hash tells the player
//! nothing. Two things are read from the game here:
//!
//! - **The name** from the item definition behind the hash (`g.item_info`), the same definitions
//!   the game's inventory and menus name their items with.
//! - **The body slot** from the ped's own render data (`outfit_drawables::ped_component_streams`),
//!   which lists the item hash worn on each component index. The framework exposes the index but
//!   no names for the components, so a slot is shown by its number rather than guessed at.
//!
//! Where the game has no name for an item, or the player's components can't be read, the hash is
//! shown instead: a piece is never left without something to identify it.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::appearance::Item;
use viper::items::Item as InventoryItem;
use viper::outfit_drawables::ped_component_streams;
use viper::{Game, Ped};

/// The slot of a piece whose component index can't be read.
pub const SLOT_UNKNOWN: u16 = u16::MAX;

/// One piece of clothing as the editor shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub item: Item,
    /// The name the game gives this item, when it has one.
    pub name: Option<String>,
    /// The component index the ped wears it on, or [`SLOT_UNKNOWN`].
    pub slot: u16,
}

impl Piece {
    /// What the piece's row is called: the game's own name, else its hash.
    pub fn label(&self) -> String {
        match self.name.as_deref().map(str::trim) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => format!("Item {:08X}", self.item.hash),
        }
    }

    /// The right-hand side of the piece's row: where it sits and which style it is.
    pub fn detail(&self) -> String {
        format!("{} · style {:08X}", slot_label(self.slot), self.item.variant)
    }
}

/// What a slot is called in the menu: its component number, or "Other" when it can't be read.
pub fn slot_label(slot: u16) -> String {
    if slot == SLOT_UNKNOWN {
        String::from("Other")
    } else {
        format!("Slot {slot}")
    }
}

/// The heading of a slot's group of pieces.
pub fn group_label(slot: u16, count: usize) -> String {
    let pieces = if count == 1 { "piece" } else { "pieces" };
    format!("{} · {count} {pieces}", slot_label(slot))
}

/// Describes `items` (as read from an outfit) with the name the game gives each one and the body
/// slot the ped wears it on, ordered by slot so pieces of the same part sit together.
///
/// Reading the ped's components is a game-memory read per component; it is done once here, when the
/// Clothes page is built, not on a timer.
pub fn describe(g: &Game<'_>, me: &Ped<'_>, items: &[Item]) -> Vec<Piece> {
    let slots = component_slots(me, items);
    let mut pieces: Vec<Piece> = items
        .iter()
        .map(|&item| Piece {
            item,
            name: game_name(g, item.hash),
            slot: slots
                .iter()
                .find(|(hash, _)| *hash == item.hash)
                .map_or(SLOT_UNKNOWN, |&(_, slot)| slot),
        })
        .collect();
    pieces.sort_by_key(|p| (p.slot, p.item.hash));
    pieces
}

/// The game's own name for the item definition behind `hash`, if it has one.
fn game_name(g: &Game<'_>, hash: u32) -> Option<String> {
    g.item_info(InventoryItem::from_hash(hash))
        .and_then(|info| info.name)
        .filter(|name| !name.trim().is_empty())
}

/// The component index the ped wears each of `items`' hashes on.
fn component_slots(me: &Ped<'_>, items: &[Item]) -> Vec<(u32, u16)> {
    if items.is_empty() {
        return Vec::new();
    }
    ped_component_streams(me)
        .into_iter()
        .enumerate()
        .filter(|(_, (hash, _, _, _))| items.iter().any(|i| i.hash == *hash))
        .map(|(index, (hash, _, _, _))| (hash, index as u16))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(hash: u32, variant: u32, name: Option<&str>, slot: u16) -> Piece {
        Piece { item: Item { hash, variant }, name: name.map(ToString::to_string), slot }
    }

    #[test]
    fn a_named_piece_shows_its_name_and_slot() {
        let p = piece(0x0AF0_0E45, 0xC1, Some("Crew Jacket"), 3);
        assert_eq!(p.label(), "Crew Jacket");
        assert_eq!(p.detail(), "Slot 3 · style 000000C1");
    }

    #[test]
    fn an_unnamed_piece_falls_back_to_its_hash() {
        for name in [None, Some(""), Some("   ")] {
            let p = piece(0x0AF0_0E45, 1, name, SLOT_UNKNOWN);
            assert_eq!(p.label(), "Item 0AF00E45");
            assert_eq!(p.detail(), "Other · style 00000001");
        }
    }

    #[test]
    fn groups_read_as_a_heading() {
        assert_eq!(group_label(3, 1), "Slot 3 · 1 piece");
        assert_eq!(group_label(3, 2), "Slot 3 · 2 pieces");
        assert_eq!(group_label(SLOT_UNKNOWN, 4), "Other · 4 pieces");
    }
}
