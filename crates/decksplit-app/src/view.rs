//! Root view composition for the DeckSplit fixture lobby.

use decksplit_core::SessionState;
use rune::{Cx, El, Key, KeyEvent, Tx, col};

use crate::lobby_view::{footer, header, lobby_body};
use crate::modals::{overlay, session_screen};
use crate::model::State;
use crate::ui::Ui;

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let ui = Ui::new(w, h);
    cx.focus_ring(3.0, 2.0, ui.p.focus);

    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(ui.p.bg)
        .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            match &ev.key {
                Key::Escape
                    if s.overlay.is_none() && !matches!(s.lobby.session, SessionState::Idle) =>
                {
                    s.stop_session(tx);
                    true
                }
                _ => false,
            }
        })
        .child(header(s, &ui));

    if matches!(s.lobby.session, SessionState::Idle) {
        root = root.child(lobby_body(s, &ui)).child(footer(s, &ui));
    } else {
        root = root.child(session_screen(s, &ui));
    }

    if let Some(overlay) = overlay(s, &ui) {
        root = root.child(overlay);
    }
    root
}
