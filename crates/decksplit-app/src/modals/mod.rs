//! Shared modal shell, scrim and overlay dispatch.

pub mod connection;
mod controllers_card;
pub mod details_assign;
pub mod details_swap;
pub mod issues;
pub mod join;
pub mod live_session;
pub mod logs_about;
pub mod pack_picker;
pub mod player_details;
pub mod session;
pub mod settings;

use crate::model::{Overlay, State};
use crate::ui::{CAPTION_MED, DIALOG_TITLE, Ui, focusable};
use rune::{Color, El, Tx, col, el, row, text};

pub use session::session_screen;

pub(crate) fn modal_backdrop(key: &str, ui: &Ui, dialog: El) -> El {
    el().key(key)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .padding(if ui.compact() { 10.0 } else { 16.0 })
        .fill(ui.p.scrim)
        .child(dialog)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn dialog_shell(
    key: &str,
    title_key: &str,
    title: impl Into<String>,
    width: f32,
    focus_return: impl Into<String>,
    close_key: &str,
    close_label: &str,
    ui: &Ui,
) -> El {
    let title = title.into();
    col()
        .key(key)
        .role("dialog")
        .labelled_by(title_key)
        .w(width)
        .max_w_frac(0.94)
        .max_h_frac(0.92)
        .padding(if ui.compact() { 18.0 } else { 24.0 })
        .gap(if ui.compact() { 12.0 } else { 16.0 })
        .radius(16.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.separator)
        .shadow(14.0, 30.0, Color::BLACK.alpha(0.55))
        .modal_tx(true, State::close_overlay)
        .on_escape(State::close_overlay)
        .focus_return(focus_return)
        .directional_focus()
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(
                    text(title)
                        .key(title_key)
                        .role("heading")
                        .level(2)
                        .font(DIALOG_TITLE)
                        .color(ui.p.text_primary)
                        .grow(1.0)
                        .shrink()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(
                    focusable(close_key, close_label, ui)
                        .h(40.0)
                        .px(12.0)
                        .center()
                        .radius(9.0)
                        .fill(Color::TRANSPARENT)
                        .border(1.0, Color::TRANSPARENT)
                        .hover_fill(ui.p.surface_hover)
                        .press_fill(ui.p.surface_pressed)
                        .on_press(|s: &mut State, tx: &mut Tx| s.close_overlay(tx))
                        .child(
                            text(close_label.to_string())
                                .font(CAPTION_MED)
                                .color(ui.p.text_secondary),
                        ),
                ),
        )
}

pub fn overlay(s: &State, ui: &Ui) -> Option<El> {
    match s.overlay.as_ref()? {
        Overlay::Menu => Some(settings::menu_modal(s, ui)),
        Overlay::Settings => Some(settings::settings_modal(s, ui)),
        Overlay::Logs => Some(logs_about::logs_modal(s, ui)),
        Overlay::About => Some(logs_about::about_modal(s, ui)),
        Overlay::OpenPrism => Some(crate::lobby_view::pack::open_prism_modal(s, ui)),
        Overlay::Issues => Some(issues::issues_modal(s, ui)),
        Overlay::PackPicker => Some(pack_picker::pack_picker(s, ui)),
        Overlay::Connection => Some(connection::connection_modal(s, ui)),
        Overlay::Join => Some(join::join_modal(s, ui)),
        Overlay::PlayerDetails { .. } => Some(player_details::player_details_modal(s, ui)),
    }
}
