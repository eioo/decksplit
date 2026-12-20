//! Modal overlays and fixture session screens.

mod assignment;
mod logs_about;
mod pack_picker;
mod session;
mod settings;

use crate::model::{Overlay, State};
use crate::ui::{HEADING, Ui, ghost_button};
use rune::{Color, El, Tx, col, el, row, text};

use assignment::assignment_modal;
use logs_about::{about_modal, logs_modal};
use pack_picker::pack_picker;
pub use session::session_screen;
use settings::settings_modal;

pub(crate) fn modal_backdrop(key: &str, _ui: &Ui, dialog: El) -> El {
    el().key(key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .padding(16.0)
        .fill(Color::srgb(0x040706).alpha(0.72))
        .child(dialog)
}

pub(crate) fn dialog_shell(
    key: &str,
    title_key: &str,
    title: &str,
    width: f32,
    focus_return: impl Into<String>,
    ui: &Ui,
) -> El {
    col()
        .key(key)
        .role("dialog")
        .labelled_by(title_key)
        .w(width)
        .max_w_frac(0.94)
        .max_h_frac(0.92)
        .padding(20.0)
        .gap(12.0)
        .radius(16.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.border)
        .shadow(12.0, 28.0, Color::BLACK.alpha(0.55))
        .modal_tx(true, State::close_overlay)
        .on_escape(State::close_overlay)
        .focus_return(focus_return)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(10.0)
                .child(
                    text(title)
                        .key(title_key)
                        .role("heading")
                        .level(2)
                        .font(HEADING)
                        .color(ui.p.text),
                )
                .child(
                    ghost_button("modal-close", "Close", ui)
                        .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx)),
                ),
        )
}

pub fn overlay(s: &State, ui: &Ui) -> Option<El> {
    match s.overlay? {
        Overlay::PackPicker => Some(pack_picker(s, ui)),
        Overlay::Assignment => Some(assignment_modal(s, ui)),
        Overlay::Settings => Some(settings_modal(s, ui)),
        Overlay::Logs => Some(logs_modal(s, ui)),
        Overlay::About => Some(about_modal(ui)),
    }
}
