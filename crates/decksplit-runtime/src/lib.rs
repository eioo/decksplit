//! DeckSplit runtime extraction (M4): pure Gamescope/Bubblewrap command planning, process
//! supervision and KWin integration, independently of Rune.
//!
//! Extracted command contract source: PartyDeck `v0.8.7-f` (`src/launch.rs`, `res/splitscreen_kwin*.js`,
//! MIT). This crate launches only explicitly supplied harmless programs and hooks no game,
//! account, system configuration or global input state.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod cli;
pub mod error;
pub mod kwin;
pub mod plan;
pub mod process;
pub mod session;
pub mod session_cli;
pub mod supervisor;
pub mod validate;

pub use kwin::{
    CommandSpec, KwinScriptKind, find_kwin_dbus_tool, gaming_mode_plan, kwin_kind_for_layout,
    start_kwin_commands, start_kwin_script, stop_kwin_commands, stop_kwin_script, write_script,
};
pub use plan::{
    DeviceNode, DisplayBackend, PadFilter, PlannedSlot, RuntimeConfig, RuntimeDevice, RuntimeError,
    RuntimePlan, RuntimeRequest, SlotRequest, build_plan, find_executable, is_executable,
    sanitized_summary, select_bwrap, validate_plan,
};
pub use session::{
    BridgeEvent, SessionPlan, SessionRequest, SessionSlotIdentity, SessionSlotSpec,
    build_session_plan, parse_bridge_events, read_bridge_events,
};
pub use supervisor::{SessionSupervisor, SlotOutcome, StartOptions, StopTimings};
