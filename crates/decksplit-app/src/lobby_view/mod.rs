//! Lobby composition: desktop two-column hybrid and narrow single-column scroll.

pub mod connection;
pub mod footer;
pub mod header;
pub mod layout;
pub mod pack;
pub mod players;
pub mod preview;

use crate::model::State;
use crate::ui::{Mode, Ui};
use rune::{El, ScrollSpec, col, row};

use connection::connection_section;
pub use footer::footer;
pub use header::header;
use pack::pack_section;
use players::players_section;
use preview::preview_section;

fn desktop_main(s: &State, ui: &Ui) -> El {
    let gap = ui.gap;
    let content_w = ui.content_width();
    let available = (content_w - gap).max(0.0);
    let left_w = available * 0.58;
    let right_w = available - left_w;
    row()
        .key("lobby-columns")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(gap)
        .child(
            col()
                .key("lobby-left-column")
                .w(left_w)
                .shrink()
                .min_w(0.0)
                .gap(ui.section_gap)
                .justify_between()
                .child(players_section(s, ui))
                .child(connection_section(s, ui)),
        )
        .child(
            col()
                .key("lobby-right-column")
                .w(right_w)
                .shrink()
                .min_w(0.0)
                .gap(ui.section_gap)
                .child(preview_section(s, ui)),
        )
}

/// Non-narrow body: static pack strip above a filling two-column hybrid.
pub fn lobby_desktop(s: &State, ui: &Ui) -> El {
    let pack_gap = if ui.comfortable() { 16.0 } else { 12.0 };
    let inner = col()
        .w(ui.content_width())
        .grow(1.0)
        .min_h(0.0)
        .gap(pack_gap)
        .child(pack_section(s, ui))
        .child(desktop_main(s, ui));
    col()
        .key("lobby-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(if ui.comfortable() { 8.0 } else { 6.0 })
        .items_center()
        .child(inner)
}

/// Narrow body: one vertical scroll area containing pack, players, preview/layout and connection.
pub fn lobby_scroll(s: &State, ui: &Ui) -> El {
    col()
        .key("lobby-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(ui.pad)
        .py(4.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(
            col()
                .key("lobby-scroll-content")
                .w_full()
                .gap(ui.section_gap)
                .child(pack_section(s, ui))
                .child(players_section(s, ui))
                .child(preview_section(s, ui))
                .child(connection_section(s, ui)),
        )
}

pub fn is_narrow(ui: &Ui) -> bool {
    ui.mode == Mode::Narrow
}
