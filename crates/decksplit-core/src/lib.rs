//! Pure lobby state for DeckSplit M1.
//!
//! No Rune types, filesystem access, process spawning or global state live here. The UI and
//! tests both drive this reducer.

mod assignment;
pub mod controller_nav;
pub mod fixtures;
pub mod geometry;
mod lobby;
mod matching;
mod model;
mod palette;
mod roster;
mod validation;

pub use controller_nav::{
    ControllerNav, NavAction, NavConfig, NavUpdate, PadAxis, PadButton, PadInput,
};
pub use geometry::{LayoutChoice, compute_layout};
pub use lobby::LobbyState;
pub use matching::{MatchConfidence, binding_key, split_binding_key};
pub use model::*;
pub use palette::{PALETTE_SLOTS, PaletteAssignment};
pub use validation::{ServerDraft, validate_alias, validate_server};
