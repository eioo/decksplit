//! Deterministic synthetic previews of live M5 session screens (no processes launch).

use std::path::PathBuf;

use decksplit_core::geometry::LayoutChoice;
use decksplit_prism::InstallPhase;

use crate::catalog::CatalogStatus;
use crate::catalog_install::PrismInstallState;
use crate::model::State;
use crate::scenes::{synthetic_catalog_ready, synthetic_catalog_unavailable};
use crate::session_runtime::{LiveSessionPhase, LiveSessionStage, LiveSlotStatus, LiveSlotUi};

fn synthetic_live_session(stage: LiveSessionStage, slot_statuses: [LiveSlotStatus; 2]) -> State {
    let mut s = synthetic_catalog_ready(false);
    s.live_session.phase = Some(LiveSessionPhase {
        stage,
        slots: 2,
        layout: LayoutChoice::TopBottom,
        summary: "2 isolated slot(s) · 1280×800".into(),
    });
    s.live_session.slots = vec![
        LiveSlotUi {
            index: 0,
            player_id: "player-kalle".into(),
            display_name: "Kalle".into(),
            alias: "Kalle".into(),
            status: slot_statuses[0].clone(),
            controlify: Some(false),
            warnings: vec![
                "Fabulously Optimized - Kalle: Controlify not detected. Install or enable Controlify in Prism for controller support. Launch can continue.".into(),
            ],
        },
        LiveSlotUi {
            index: 1,
            player_id: "player-alina".into(),
            display_name: "Alina".into(),
            alias: "Alina".into(),
            status: slot_statuses[1].clone(),
            controlify: Some(false),
            warnings: vec![
                "Fabulously Optimized - Alina: Controlify not detected. Install or enable Controlify in Prism for controller support. Launch can continue.".into(),
            ],
        },
    ];
    s.live_session.log_dir = Some(PathBuf::from(
        "/home/deck/DeckSplit/partydeck-minecraft/v4-logs/decksplit-session",
    ));
    s.log("Synthetic live session preview — no process or slot was launched");
    s
}

pub fn scene_live_preparing(s: &mut State) {
    *s = synthetic_live_session(
        LiveSessionStage::Preparing,
        [LiveSlotStatus::Preparing, LiveSlotStatus::Prepared],
    );
    s.live_session.warnings.push(
        "Fabulously Optimized - Kalle: Controlify not detected. Install or enable Controlify in Prism for controller support. Launch can continue."
            .into(),
    );
}

pub fn scene_live_running(s: &mut State) {
    *s = synthetic_live_session(
        LiveSessionStage::Running,
        [
            LiveSlotStatus::Running { pid: Some(4101) },
            LiveSlotStatus::Running { pid: Some(4102) },
        ],
    );
    s.live_session.warnings = vec![
        "Fabulously Optimized - Kalle: Controlify not detected. Install or enable Controlify in Prism for controller support. Launch can continue.".into(),
        "Fabulously Optimized - Alina: Controlify not detected. Install or enable Controlify in Prism for controller support. Launch can continue.".into(),
    ];
}

pub fn scene_live_failed(s: &mut State) {
    *s = synthetic_live_session(
        LiveSessionStage::Failed {
            message: "slot 0 stale evdev path: /dev/input/event10".into(),
        },
        [LiveSlotStatus::Preparing, LiveSlotStatus::Preparing],
    );
    s.live_session.warnings.clear();
}

pub fn scene_catalog_installing(s: &mut State) {
    *s = synthetic_catalog_unavailable(CatalogStatus::Installing);
    s.catalog.install.state = PrismInstallState::Installing {
        phase: InstallPhase::Downloading {
            release: "12.0.0".into(),
            asset: "PrismLauncher-Linux-Qt6-Portable-12.0.0.tar.gz".into(),
            downloaded: 26_000_000,
            total: Some(54_091_075),
        },
    };
    s.log("Synthetic Prism install progress preview — no network or file access");
}

pub fn scene_catalog_install_failed(s: &mut State) {
    let message = "GitHub download failed: network unavailable".to_string();
    *s = synthetic_catalog_unavailable(CatalogStatus::InstallFailed(message.clone()));
    s.catalog.install.state = PrismInstallState::Failed {
        message: message.clone(),
    };
    s.catalog.install.auto_attempted = true;
    s.log("Synthetic Prism install failure preview — Retry available; no file or network access");
}
