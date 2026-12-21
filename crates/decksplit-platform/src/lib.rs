//! Read-only Linux controller discovery and app-local input monitoring.
//!
//! No dependency on Rune, Prism, legacy DeckSplit state or PartyDeck runtime. Real discovery
//! inspects sysfs/evdev metadata only; input monitoring opens event nodes read-only/nonblocking
//! and never grabs devices, changes permissions or injects global key events.

#![deny(unsafe_op_in_unsafe_fn)]

pub mod fingerprint;
pub mod fixture;
pub mod input;
pub mod model;
pub mod sha256;
pub mod sysfs;

pub use fingerprint::{fingerprint_controller, model_hint};
pub use fixture::{load_fixture, parse_fixture};
pub use input::{
    HatDecoder, PadAxis, PadButton, PadInputEvent, PadSignal, decode_button, decode_evdev_event,
    open_event_reader,
};
pub use model::{
    ControllerInterface, ControllerSnapshot, DeviceClass, IdentityEvidence, PlatformController,
    PlatformIssue,
};
pub use sha256::{HASH_DOMAIN, Sha256, sha256_hex};
pub use sysfs::{scan_host, scan_sysfs};
