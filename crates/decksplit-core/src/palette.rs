//! Stable session-local player colour slots, keyed by `PlayerId`.
//!
//! Presentation only: no Rune colours live here. Surviving players keep their slot across reorder,
//! layout changes and controller reconnects. A released slot is reused only after its owner is
//! removed.

pub const PALETTE_SLOTS: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteAssignment {
    entries: Vec<(String, u8)>,
}

impl PaletteAssignment {
    pub fn from_players<'a>(players: impl IntoIterator<Item = &'a str>) -> Self {
        let mut out = Self::default();
        for id in players {
            out.ensure(id);
        }
        out
    }

    pub fn slot_for(&self, player_id: &str) -> Option<usize> {
        self.entries
            .iter()
            .find(|(id, _)| id == player_id)
            .map(|(_, slot)| usize::from(*slot))
    }

    /// Assign the lowest free slot, or keep the existing one. Returns the slot.
    pub fn ensure(&mut self, player_id: &str) -> usize {
        if let Some(slot) = self.slot_for(player_id) {
            return slot;
        }
        let slot = (0..PALETTE_SLOTS)
            .find(|candidate| {
                !self
                    .entries
                    .iter()
                    .any(|(_, used)| usize::from(*used) == *candidate)
            })
            .unwrap_or(self.entries.len() % PALETTE_SLOTS);
        self.entries.push((player_id.to_owned(), slot as u8));
        slot
    }

    /// Release a removed player's slot so it can be reused. Surviving players are untouched.
    pub fn release(&mut self, player_id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|(id, _)| id != player_id);
        self.entries.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_stable_across_order_and_reuse_only_after_release() {
        let mut palette = PaletteAssignment::from_players(["b", "a", "c"]);
        assert_eq!(palette.slot_for("b"), Some(0));
        assert_eq!(palette.slot_for("a"), Some(1));
        assert_eq!(palette.slot_for("c"), Some(2));

        // Reordering / reconnecting players does not change any surviving slot.
        let before = palette.clone();
        for id in ["c", "b", "a"] {
            palette.ensure(id);
        }
        assert_eq!(palette, before);

        assert!(palette.release("a"));
        assert_eq!(palette.slot_for("a"), None);
        // Released slot 1 is reused; b and c stay on 0 and 2.
        assert_eq!(palette.ensure("d"), 1);
        assert_eq!(palette.slot_for("b"), Some(0));
        assert_eq!(palette.slot_for("c"), Some(2));
        assert_eq!(palette.slot_for("d"), Some(1));
    }

    #[test]
    fn caps_at_palette_size_without_recolouring_existing_players() {
        let mut palette = PaletteAssignment::default();
        for (i, id) in ["a", "b", "c", "d"].into_iter().enumerate() {
            assert_eq!(palette.ensure(id), i);
        }
        assert_eq!(palette.ensure("e"), 0);
        assert_eq!(palette.slot_for("a"), Some(0));
    }
}
