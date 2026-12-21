//! Live M5 preparation/launch/running/failure screen using bridge events only.

use crate::lobby_view::preview::preview_canvas;
use crate::model::State;
use crate::session_runtime::{LiveSessionPhase, LiveSessionStage};
use crate::theme::icons;
use crate::ui::{BODY, BODY_MED, BUTTON, CAPTION, CAPTION_MED, SECTION, Ui, icon, primary_button};
use rune::{El, Tx, col, el, row, text};

use super::session::{banner, layout_text};

fn slot_label(slot: &crate::session_runtime::LiveSlotUi) -> String {
    slot.status.label()
}

fn disabled_stop(ui: &Ui) -> El {
    el().key("stop-session")
        .role("button")
        .label("Stopping session — closing owned slots")
        .disabled(true)
        .aria_disabled(true)
        .focusable(false)
        .h(if ui.comfortable() { 52.0 } else { 46.0 })
        .min_w(240.0)
        .px(18.0)
        .center()
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.separator)
        .child(
            text("Stopping session…")
                .font(BUTTON)
                .color(ui.p.text_disabled),
        )
}

pub fn live_session_screen(s: &State, phase: &LiveSessionPhase, ui: &Ui) -> El {
    let live = &s.live_session;
    let (key, banner_label, color, icon_def, title) = match &phase.stage {
        LiveSessionStage::Preparing => (
            "session-live-preparing",
            "PREPARING SESSION — ISOLATED SLOTS",
            ui.p.warning,
            &icons::WARNING,
            "Preparing isolated slots",
        ),
        LiveSessionStage::Launching => (
            "session-live-launching",
            "LAUNCHING MINECRAFT — ISOLATED SLOTS",
            ui.p.warning,
            &icons::WARNING,
            "Launching Minecraft clients",
        ),
        LiveSessionStage::Running => (
            "session-live-running",
            "LIVE SESSION — ISOLATED SLOTS",
            ui.p.success,
            &icons::CHECK,
            "Minecraft session running",
        ),
        LiveSessionStage::Stopping => (
            "session-live-stopping",
            "STOPPING SESSION — CLOSING OWNED SLOTS",
            ui.p.warning,
            &icons::WARNING,
            "Stopping session",
        ),
        LiveSessionStage::Failed { .. } => (
            "session-live-failed",
            "SESSION FAILED — OWNED SLOTS CLEANED UP",
            ui.p.error,
            &icons::ERROR,
            "Session failed to start",
        ),
    };
    let base_w: f32 = if ui.compact() { 300.0 } else { 420.0 };
    let screen_w: f32 = base_w.min(ui.content_width() - 32.0);
    let mut screen = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .py(if ui.comfortable() { 18.0 } else { 8.0 })
        .center()
        .gap(if ui.comfortable() { 10.0 } else { 8.0 })
        .child(banner(banner_label, color, icon_def, ui))
        .child(
            text(title)
                .role("heading")
                .level(1)
                .font(SECTION)
                .color(ui.p.text_primary),
        )
        .child(
            text(format!(
                "{} · {}",
                layout_text(phase.slots, phase.layout),
                phase.summary
            ))
            .key("session-live-summary")
            .font(BODY)
            .color(ui.p.text_secondary)
            .max_w(640.0)
            .wrap(),
        );
    if !live.slots.is_empty() {
        let mut slot_col = col()
            .key("session-live-slots")
            .w_full()
            .max_w(640.0)
            .gap(6.0);
        for slot in &live.slots {
            let tone = match &slot.status {
                crate::session_runtime::LiveSlotStatus::Prepared
                | crate::session_runtime::LiveSlotStatus::Starting
                | crate::session_runtime::LiveSlotStatus::Preparing => ui.p.text_primary,
                crate::session_runtime::LiveSlotStatus::Running { .. } => ui.p.success,
                crate::session_runtime::LiveSlotStatus::Exited {
                    exit_code: Some(0), ..
                } => ui.p.success,
                crate::session_runtime::LiveSlotStatus::Exited { .. }
                | crate::session_runtime::LiveSlotStatus::Failed { .. } => ui.p.error,
            };
            let label = slot_label(slot);
            slot_col = slot_col.child(
                row()
                    .key(format!("session-live-slot:{}", slot.index))
                    .role("status")
                    .label(format!("{}: {label}", slot.display_name))
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .px(12.0)
                    .py(7.0)
                    .radius(9.0)
                    .fill(ui.p.surface_raised)
                    .border(1.0, ui.p.separator)
                    .child(
                        text(slot.display_name.clone())
                            .font(BODY_MED)
                            .color(ui.p.text_primary),
                    )
                    .child(
                        text(label)
                            .font(CAPTION_MED)
                            .color(tone)
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .wrap(),
                    ),
            );
        }
        screen = screen.child(slot_col);
    }
    if !live.warnings.is_empty() {
        let mut warning_col = col()
            .key("session-live-warnings")
            .w_full()
            .max_w(640.0)
            .gap(4.0);
        for (index, warning) in live.warnings.iter().take(3).enumerate() {
            warning_col = warning_col.child(
                row()
                    .key(format!("session-live-warning:{index}"))
                    .role("status")
                    .label(format!("Warning — launch continues: {warning}"))
                    .w_full()
                    .gap(6.0)
                    .center_y()
                    .child(icon(&icons::WARNING, 15.0, ui.p.warning))
                    .child(
                        text(format!("Warning — launch continues: {warning}"))
                            .font(CAPTION)
                            .color(ui.p.warning)
                            .grow(1.0)
                            .shrink()
                            .min_w(0.0)
                            .wrap(),
                    ),
            );
        }
        screen = screen.child(warning_col);
    }
    if !matches!(phase.stage, LiveSessionStage::Failed { .. }) {
        screen = screen.child(preview_canvas(s, ui, screen_w, false));
    }
    match &phase.stage {
        LiveSessionStage::Failed { message } => {
            screen = screen
                .child(
                    col()
                        .key("session-live-error")
                        .role("alert")
                        .w_full()
                        .max_w(640.0)
                        .padding(14.0)
                        .gap(4.0)
                        .radius(12.0)
                        .fill(ui.p.surface)
                        .border(1.0, ui.p.error.alpha(0.5))
                        .child(
                            text(message.clone())
                                .font(BODY_MED)
                                .color(ui.p.text_primary)
                                .w_full()
                                .wrap(),
                        )
                        .child(
                            text("No request from this session is still running; owned slot groups were stopped and reaped. Legacy v4 state and Prism data are preserved.")
                                .font(CAPTION)
                                .color(ui.p.text_secondary)
                                .w_full()
                                .wrap(),
                        ),
                )
                .child(
                    primary_button("session-return-lobby", "Return to lobby", ui)
                        .min_w(240.0)
                        .on_press(|s: &mut State, tx: &mut Tx| s.dismiss_live_failure(tx)),
                );
        }
        LiveSessionStage::Stopping => {
            screen = screen.child(disabled_stop(ui));
        }
        _ => {
            screen = screen.child(
                primary_button(
                    "stop-session",
                    if matches!(phase.stage, LiveSessionStage::Running) {
                        "Stop session"
                    } else {
                        "Cancel session"
                    },
                    ui,
                )
                .min_w(240.0)
                .on_press(|s: &mut State, tx: &mut Tx| s.stop_session(tx)),
            );
        }
    }
    if let Some(log_dir) = &live.log_dir {
        screen = screen.child(
            text(format!("Session logs: {}", log_dir.display()))
                .key("session-live-logs")
                .font(CAPTION)
                .color(ui.p.text_muted)
                .max_w(620.0)
                .wrap(),
        );
    }
    screen
}
