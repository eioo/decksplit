//! Pure lobby state for DeckSplit M1.
//!
//! No Rune types, filesystem access, process spawning or global state live here. The UI and
//! tests both drive this reducer.

mod assignment;
pub mod fixtures;
pub mod geometry;
mod lobby;
mod model;
mod palette;
mod roster;
mod validation;

pub use geometry::{LayoutChoice, compute_layout};
pub use lobby::LobbyState;
pub use model::*;
pub use palette::{PALETTE_SLOTS, PaletteAssignment};
pub use validation::{ServerDraft, validate_alias, validate_server};
