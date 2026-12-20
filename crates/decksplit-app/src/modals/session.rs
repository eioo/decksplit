//! Fixture-only running and failure session screens.

use decksplit_core::SessionState;
use decksplit_core::geometry::compute_layout;

use crate::model::State;
use crate::ui::{BODY, BRAND, LABEL, SMALL, TINY, Ui, badge, primary_button, secondary_button};
use rune::{El, Tx, col, el, row, text};

fn session_preview(s: &State, ui: &Ui) -> El {
    let slots = s.lobby.active_slot_count();
    let active = s.lobby.active_slots();
    let layout = s.lobby.layout.resolve(slots.max(1));
    let rects = compute_layout(1280, 800, slots.max(1), layout);
    let width = if ui.compact { 300.0 } else { 380.0 };
    let height = width * 800.0 / 1280.0;
    let mut preview = el()
        .key("session-layout-preview")
        .size(width, height)
        .radius(10.0)
        .fill(ui.p.bg)
        .border(1.0, ui.p.border);

    for (i, rect) in rects.iter().enumerate() {
        let x = rect.x as f32 / 1280.0 * width;
        let y = rect.y as f32 / 800.0 * height;
        let w = rect.w as f32 / 1280.0 * width;
        let h = rect.h as f32 / 800.0 * height;
        let name = active
            .get(i)
            .map(|slot| slot.display_name.clone())
            .unwrap_or_else(|| format!("Slot {}", i + 1));
        preview = preview.child(
            el().absolute(x + 3.0, y + 3.0)
                .size(w - 6.0, h - 6.0)
                .center()
                .gap(4.0)
                .radius(6.0)
                .fill(if i == 0 {
                    ui.p.success_bg
                } else {
                    ui.p.elevated
                })
                .border(1.0, ui.p.accent.alpha(0.8))
                .child(
                    text(format!("Slot {}", i + 1))
                        .font(TINY)
                        .color(ui.p.accent_bright),
                )
                .child(text(name).font(LABEL).color(ui.p.text).truncate()),
        );
    }
    preview
}

pub fn session_screen(s: &State, ui: &Ui) -> El {
    match &s.lobby.session {
        SessionState::Idle => col(),
        SessionState::SimulatedRunning {
            slots,
            layout,
            summary,
        } => {
            let layout_text = if *layout == decksplit_core::geometry::LayoutChoice::Automatic {
                if *slots == 4 {
                    "Automatic 2×2 grid".to_string()
                } else if *slots == 3 {
                    "Automatic, large left + two right".to_string()
                } else {
                    layout.label().to_string()
                }
            } else {
                layout.label().to_string()
            };
            col()
                .key("session-running")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(ui.pad)
                .py(8.0)
                .center()
                .gap(if ui.short { 8.0 } else { 12.0 })
                .child(badge(
                    "SIMULATED SESSION — NO GAME LAUNCHED",
                    ui.p.warn,
                    ui.p.warn_bg,
                ))
                .child(
                    text("Running fixture session")
                        .role("heading")
                        .level(1)
                        .font(BRAND)
                        .color(ui.p.text),
                )
                .child(
                    text(format!("{layout_text} · {summary}"))
                    .font(SMALL)
                    .color(ui.p.muted)
                    .max_w(620.0)
                    .wrap(),
                )
                .child(session_preview(s, ui))
                .child(
                    text("Fixture state only: no Minecraft process exists, no files were changed, and no controllers are hidden or masked.")
                        .font(SMALL)
                        .color(ui.p.muted)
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
            .px(ui.pad)
            .py(8.0)
            .center()
            .gap(if ui.short { 10.0 } else { 14.0 })
            .child(badge(
                "SIMULATED FAILURE — NO GAME LAUNCHED",
                ui.p.danger,
                ui.p.danger_bg,
            ))
            .child(
                text("Launch simulation failed")
                    .role("heading")
                    .level(1)
                    .font(BRAND)
                    .color(ui.p.text),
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
                    .fill(ui.p.danger_bg)
                    .border(1.0, ui.p.danger.alpha(0.65))
                    .child(
                        text(message.clone())
                            .font(BODY)
                            .color(ui.p.text)
                            .w_full()
                            .wrap(),
                    )
                    .child(
                        text("Deterministic fixture failure. No process was started, nothing was masked, and no user file was touched.")
                            .font(SMALL)
                            .color(ui.p.muted)
                            .w_full()
                            .wrap(),
                    ),
            )
            .child(
                text("Return to the lobby to change packs or controllers, or retry to clear the one-shot fixture fault and simulate again.")
                    .font(SMALL)
                    .color(ui.p.muted)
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
