//! Root view composition: neutral shell, responsive body, footer, modal layer and session mode.

use decksplit_core::SessionState;
use rune::{Cx, El, Key, KeyEvent, Tx, col, row};

use crate::lobby_view::{footer, header, is_narrow, lobby_desktop, lobby_scroll};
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
        .fill(ui.p.canvas)
        .directional_focus()
        .on_key(|s: &mut State, ev: &KeyEvent, tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            match &ev.key {
                Key::Escape
                    if s.overlay.is_none()
                        && (s.live_session.is_active()
                            || !matches!(s.lobby.session, SessionState::Idle)) =>
                {
                    s.stop_session(tx);
                    true
                }
                _ => false,
            }
        })
        .child(header(s, &ui));

    if matches!(s.lobby.session, SessionState::Idle) && !s.live_session.is_active() {
        if is_narrow(&ui) {
            root = root.child(lobby_scroll(s, &ui));
        } else {
            root = root.child(lobby_desktop(s, &ui));
        }
        root = root.child(footer(s, &ui));
    } else {
        root = root.child(
            row().w_full().grow(1.0).min_h(0.0).justify_center().child(
                col()
                    .w(ui.content_width())
                    .grow(1.0)
                    .min_h(0.0)
                    .child(session_screen(s, &ui)),
            ),
        );
    }

    if let Some(modal) = overlay(s, &ui) {
        root = root.child(modal);
    }
    root
}
