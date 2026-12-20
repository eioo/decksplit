//! Lobby screen composition: header, content columns, compact scroll body and sticky footer.

mod layout;
mod pack;
mod players;
mod preflight;
mod server;

use crate::model::{Overlay, State};
use crate::ui::{BRAND, HEADING, PLAY, SMALL, TINY, Ui, badge, focusable, ghost_button};
use rune::{El, ScrollSpec, Tx, col, el, row, text};

use layout::layout_card;
use pack::pack_card;
use players::players_card;
use preflight::validation_card;
use server::server_card;

pub fn header(_s: &State, ui: &Ui) -> El {
    let mark = el()
        .size(38.0, 38.0)
        .radius(11.0)
        .fill(ui.p.elevated)
        .border(1.0, ui.p.border)
        .child(
            el().absolute(8.0, 8.0)
                .size(9.0, 22.0)
                .radius(3.0)
                .fill(ui.p.accent),
        )
        .child(
            el().absolute(21.0, 8.0)
                .size(9.0, 10.0)
                .radius(3.0)
                .fill(ui.p.focus),
        )
        .child(
            el().absolute(21.0, 20.0)
                .size(9.0, 10.0)
                .radius(3.0)
                .fill(ui.p.accent_bright),
        );

    let mut title_block = row().gap(12.0).center_y().child(mark).child(
        col()
            .gap(1.0)
            .child(text("DeckSplit").font(BRAND).color(ui.p.text))
            .child(
                text(if ui.compact {
                    "Fixture lobby"
                } else {
                    "Local split-screen lobby"
                })
                .font(SMALL)
                .color(ui.p.muted),
            ),
    );
    if !ui.compact {
        title_block = title_block.child(badge("FIXTURE SIMULATION", ui.p.warn, ui.p.warn_bg));
    }

    let actions = row()
        .gap(4.0)
        .center_y()
        .child(
            ghost_button("open-settings", "Settings", ui)
                .on_press(|s: &mut State| s.open_overlay(Overlay::Settings)),
        )
        .child(
            ghost_button("open-logs", "Logs", ui)
                .on_press(|s: &mut State| s.open_overlay(Overlay::Logs)),
        )
        .child(
            ghost_button("open-about", "About", ui)
                .on_press(|s: &mut State| s.open_overlay(Overlay::About)),
        );

    row()
        .key("header")
        .w_full()
        .px(ui.pad)
        .py(if ui.compact { 10.0 } else { 12.0 })
        .center_y()
        .justify_between()
        .gap(10.0)
        .child(title_block)
        .child(actions)
}

pub fn lobby_content(s: &State, ui: &Ui) -> El {
    if ui.compact {
        col()
            .key("lobby-scroll-content")
            .w_full()
            .gap(ui.gap)
            .child(pack_card(s, ui))
            .child(players_card(s, ui))
            .child(layout_card(s, ui))
            .child(server_card(s, ui))
            .child(validation_card(s, ui))
    } else {
        row()
            .key("lobby-columns")
            .w_full()
            .gap(ui.gap)
            .items_start()
            .child(
                col()
                    .key("lobby-left-column")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(ui.gap)
                    .child(pack_card(s, ui))
                    .child(layout_card(s, ui))
                    .child(server_card(s, ui)),
            )
            .child(
                col()
                    .key("lobby-right-column")
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(ui.gap)
                    .child(players_card(s, ui))
                    .child(validation_card(s, ui)),
            )
    }
}

pub fn lobby_body(s: &State, ui: &Ui) -> El {
    if ui.compact {
        col()
            .key("lobby-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(ui.pad)
            .py(4.0)
            .scroll_margin(8.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .child(lobby_content(s, ui))
    } else {
        col()
            .key("lobby-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .px(ui.pad)
            .py(4.0)
            .child(lobby_content(s, ui))
    }
}

pub fn footer(s: &State, ui: &Ui) -> El {
    let validation = s.lobby.validate();
    let ready = validation.is_ready();
    let slots = s.lobby.active_slot_count();
    let summary = if ready {
        format!("Ready to simulate · {slots} active slot(s) · no launch occurs")
    } else {
        format!(
            "{} blocker(s) must be resolved before Play can simulate",
            validation.blockers.len()
        )
    };

    let status_col = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(2.0)
        .child(
            text("FIXTURE MODE — no game launches, no input masking.")
                .font(TINY)
                .color(ui.p.warn)
                .truncate(),
        )
        .child(
            text(summary)
                .font(SMALL)
                .color(if ready { ui.p.text } else { ui.p.muted })
                .truncate(),
        )
        .child(
            text("Tab / Arrows move · Enter select · Esc back")
                .font(TINY)
                .color(ui.p.faint)
                .truncate(),
        );

    let play_label = if ui.compact {
        "PLAY (FIXTURE)"
    } else {
        "PLAY MINECRAFT"
    };
    let play = focusable("play", "Play Minecraft — fixture simulation only", ui)
        .h(if ui.short { 58.0 } else { 62.0 })
        .min_w(if ui.compact { 176.0 } else { 252.0 })
        .px(20.0)
        .center()
        .radius(12.0)
        .fill(ui.p.accent)
        .border(1.5, ui.p.accent_bright)
        .hover_fill(ui.p.accent_bright)
        .press_fill(ui.p.accent)
        .on_press(|s: &mut State, tx: &mut Tx| s.play_fixture(tx))
        .child(
            col()
                .center()
                .gap(1.0)
                .child(
                    text(play_label)
                        .font(if ui.compact { HEADING } else { PLAY })
                        .color(ui.p.on_accent),
                )
                .child(
                    text("SIMULATION ONLY")
                        .font(TINY)
                        .color(ui.p.on_accent.alpha(0.78)),
                ),
        );

    col()
        .key("footer")
        .w_full()
        .px(ui.pad)
        .pt(8.0)
        .pb(if ui.compact { 12.0 } else { 14.0 })
        .gap(8.0)
        .child(col().w_full().h(1.0).fill(ui.p.border))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(status_col)
                .child(play),
        )
}
