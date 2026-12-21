//! Original DeckSplit fixture data. All names, controllers and endpoints are synthetic.
//!
//! These fixtures stand in for real Prism discovery (M2) and real controller discovery (M3).
//! Nothing here reads or writes user data.

use serde::Deserialize;

fn default_started() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FixturePack {
    pub id: String,
    pub name: String,
    pub minecraft: String,
    pub loader: String,
    pub controlify: Option<bool>,
    #[serde(default = "default_started")]
    pub started: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FixturePlayer {
    pub id: String,
    pub display_name: String,
    pub alias: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FixtureController {
    pub live_id: String,
    pub name: String,
    pub identity_kind: String,
    pub identity_key: Option<String>,
    pub connected: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct FixtureBinding {
    pub key: String,
    pub player_id: String,
    #[serde(default)]
    pub persistent: bool,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LobbyFixture {
    pub packs: Vec<FixturePack>,
    pub players: Vec<FixturePlayer>,
    pub controllers: Vec<FixtureController>,
    #[serde(default)]
    pub bindings: Vec<FixtureBinding>,
    pub selected_pack: Option<String>,
    pub layout: crate::LayoutChoice,
    #[serde(default)]
    pub server: String,
}

/// Base two-player fixture embedded in the binary, so the app has no runtime dependency on `ref/`
/// or any user data directory.
pub const LOBBY_JSON: &str = include_str!("../../../fixtures/lobby.json");

pub fn lobby() -> crate::LobbyState {
    let raw: LobbyFixture = serde_json::from_str(LOBBY_JSON).expect("valid embedded lobby fixture");
    crate::LobbyState::from_fixture(raw)
}
