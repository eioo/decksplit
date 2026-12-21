//! Simulated and live session screens.

use decksplit_core::SessionState;
use decksplit_core::geometry::LayoutChoice;

use crate::lobby_view::preview::preview_canvas;
use crate::model::State;
use crate::theme::icons;
use crate::ui::{
    BODY, BODY_MED, CAPTION, CAPTION_MED, SECTION, Ui, icon, primary_button, secondary_button,
};
use rune::{El, Tx, col, row, text};

pub(super) fn banner(
    label: &str,
    color: rune::Color,
    icon_def: &'static rune::Icon,
    ui: &Ui,
) -> El {
    row()
        .gap(8.0)
        .center_y()
        .px(14.0)
        .py(7.0)
        .radius(999.0)
        .fill(ui.p.surface_raised)
        .border(1.0, color.alpha(0.45))
        .child(icon(icon_def, 18.0, color))
        .child(text(label.to_string()).font(CAPTION_MED).color(color))
}

pub(super) fn layout_text(slots: usize, layout: LayoutChoice) -> String {
    match (slots, layout) {
        (4, LayoutChoice::Automatic) => "Automatic 2×2 grid".into(),
        (3, LayoutChoice::Automatic) => "Automatic, large left + two right".into(),
        (_, LayoutChoice::Automatic) => layout.resolve(slots).label().into(),
        _ => layout.label().into(),
    }
}

pub fn session_screen(s: &State, ui: &Ui) -> El {
    if let Some(phase) = &s.live_session.phase {
        return super::live_session::live_session_screen(s, phase, ui);
    }
    match &s.lobby.session {
        SessionState::Idle => col(),
        SessionState::SimulatedRunning {
            slots,
            layout,
            summary,
        } => {
            let base_w: f32 = if ui.compact() { 300.0 } else { 420.0 };
            let screen_w: f32 = base_w.min(ui.content_width() - 32.0);
            col()
                .key("session-running")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .py(if ui.comfortable() { 18.0 } else { 8.0 })
                .center()
                .gap(if ui.comfortable() { 12.0 } else { 8.0 })
                .child(banner(
                    "SIMULATED SESSION — NO GAME LAUNCHED",
                    ui.p.warning,
                    &icons::WARNING,
                    ui,
                ))
                .child(
                    text("Running fixture session")
                        .role("heading")
                        .level(1)
                        .font(SECTION)
                        .color(ui.p.text_primary),
                )
                .child(
                    text(format!("{} · {summary}", layout_text(*slots, *layout)))
                        .font(BODY)
                        .color(ui.p.text_secondary)
                        .max_w(640.0)
                        .wrap(),
                )
                .child(preview_canvas(s, ui, screen_w, false))
                .child(
                    text("Fixture state only: no Minecraft process exists, no files were changed, and no controllers are hidden or masked.")
                        .font(CAPTION)
                        .color(ui.p.text_secondary)
                        .max_w(560.0)
                        .wrap(),
                )
                .child(
                    primary_button("stop-session", "Stop simulated session", ui)
                        .min_w(240.0)
                        .on_press(|s: &mut State, tx: &mut Tx| s.stop_session(tx)),
                )
        }
        SessionState::SimulatedFailed { message } => col()
            .key("session-failed")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .py(if ui.comfortable() { 18.0 } else { 8.0 })
            .center()
            .gap(if ui.comfortable() { 12.0 } else { 8.0 })
            .child(banner(
                "SIMULATED FAILURE — NO GAME LAUNCHED",
                ui.p.error,
                &icons::ERROR,
                ui,
            ))
            .child(
                text("Launch simulation failed")
                    .role("heading")
                    .level(1)
                    .font(SECTION)
                    .color(ui.p.text_primary),
            )
            .child(
                col()
                    .key("launch-failure-message")
                    .role("alert")
                    .w_full()
                    .max_w(620.0)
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
                        text("Deterministic fixture failure. No process was started, nothing was masked, and no user file was touched.")
                            .font(CAPTION)
                            .color(ui.p.text_secondary)
                            .w_full()
                            .wrap(),
                    ),
            )
            .child(
                text("Return to the lobby to change packs or controllers, or retry to clear the one-shot fixture fault and simulate again.")
                    .font(CAPTION)
                    .color(ui.p.text_secondary)
                    .max_w(580.0)
                    .wrap(),
            )
            .child(
                row()
                    .gap(10.0)
                    .child(
                        secondary_button("dismiss-failure", "Return to lobby", ui)
                            .on_press(|s: &mut State, tx: &mut Tx| s.stop_session(tx)),
                    )
                    .child(
                        primary_button("retry-session", "Retry simulation", ui)
                            .on_press(|s: &mut State, tx: &mut Tx| s.retry_after_failure(tx)),
                    ),
            ),
    }
}
