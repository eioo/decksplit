//! Responsive metrics and reusable neutral widgets for the DeckSplit lobby.

use rune::{Color, Cursor, El, Image, SurfaceFit, TextStyle, el, icon as rune_icon, row, text};

use crate::theme::{self, Palette};

pub use crate::theme::{
    BODY, BODY_MED, BUTTON, BUTTON_SMALL, CAPTION, CAPTION_MED, DIALOG_TITLE, LABEL, MONO,
    PACK_TITLE, PLAYER_NAME, PLAYER_NAME_COMPACT, PREVIEW_NAME, PREVIEW_NAME_SMALL, PRIMARY_LABEL,
    SECTION, WORDMARK,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Comfortable,
    WideCompact,
    Narrow,
}

#[derive(Clone, Copy)]
pub struct Ui {
    pub mode: Mode,
    pub width: f32,
    pub height: f32,
    pub pad: f32,
    pub gap: f32,
    pub section_gap: f32,
    pub preview_screen_w: f32,
    pub p: Palette,
}

impl Ui {
    pub fn new(width: f32, height: f32) -> Self {
        let mode = if width >= 1200.0 && height >= 750.0 {
            Mode::Comfortable
        } else if width >= 1000.0 && height >= 600.0 {
            Mode::WideCompact
        } else {
            Mode::Narrow
        };
        let (pad, gap, section_gap, preview_screen_w) = match mode {
            Mode::Comfortable => (32.0, 24.0, 12.0, 456.0),
            Mode::WideCompact => (24.0, 16.0, 10.0, 384.0),
            Mode::Narrow => (16.0, 12.0, 8.0, 352.0),
        };
        Self {
            mode,
            width,
            height,
            pad,
            gap,
            section_gap,
            preview_screen_w,
            p: Palette::dark(),
        }
    }

    pub fn compact(&self) -> bool {
        self.mode == Mode::Narrow
    }

    pub fn short(&self) -> bool {
        self.mode == Mode::WideCompact
    }

    pub fn comfortable(&self) -> bool {
        self.mode == Mode::Comfortable
    }

    pub fn card_height(&self, compact_cards: bool) -> f32 {
        match (self.mode, compact_cards) {
            (Mode::Comfortable, false) => 228.0,
            (Mode::Comfortable, true) => 146.0,
            (Mode::WideCompact, false) => 194.0,
            (Mode::WideCompact, true) => 132.0,
            (Mode::Narrow, false) => 172.0,
            (Mode::Narrow, true) => 124.0,
        }
    }

    pub fn content_width(&self) -> f32 {
        (self.width - 2.0 * self.pad).min(1520.0)
    }

    pub fn preview_column_width(&self) -> f32 {
        (self.content_width() - self.gap) * 0.42
    }
}

pub fn focusable(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    focusable_with(el(), key, label, ui)
}

pub fn focusable_with(base: El, key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let key = key.into();
    let scroll_key = key.clone();
    let label = label.into();
    base.key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .focus_on_press()
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_ring(3.0, 2.0, ui.p.focus)
        .on_focus_change_any(move |focused, tx| {
            if focused {
                tx.scroll_into_view(scroll_key.clone());
            }
        })
}

pub fn section_title(title: impl Into<String>, ui: &Ui) -> El {
    text(title.into())
        .role("heading")
        .level(2)
        .font(SECTION)
        .color(ui.p.text_primary)
}

pub fn icon(icon_def: &'static rune::Icon, size: f32, color: Color) -> El {
    rune_icon(icon_def, size).color(color)
}

pub fn primary_button(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let label = label.into();
    focusable(key, label.clone(), ui)
        .h(if ui.comfortable() { 52.0 } else { 46.0 })
        .px(18.0)
        .center()
        .radius(10.0)
        .fill(ui.p.action)
        .border(1.0, ui.p.action)
        .hover_fill(ui.p.action_hover)
        .press_fill(ui.p.action)
        .child(text(label).font(BUTTON).color(ui.p.on_action))
}

pub fn secondary_button(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let label = label.into();
    focusable(key, label.clone(), ui)
        .h(if ui.comfortable() { 48.0 } else { 44.0 })
        .px(16.0)
        .center()
        .radius(10.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.border_subtle)
        .hover_fill(ui.p.surface_hover)
        .press_fill(ui.p.surface_pressed)
        .child(text(label).font(BUTTON_SMALL).color(ui.p.text_primary))
}

pub fn brand_mark(ui: &Ui, size: f32) -> El {
    let scale = size / 38.0;
    el().key("brand-mark")
        .size(size, size)
        .radius(11.0 * scale)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.border_subtle)
        .child(
            el().absolute(8.0 * scale, 8.0 * scale)
                .size(9.0 * scale, 22.0 * scale)
                .radius(3.0 * scale)
                .fill(ui.p.action),
        )
        .child(
            el().absolute(21.0 * scale, 8.0 * scale)
                .size(9.0 * scale, 10.0 * scale)
                .radius(3.0 * scale)
                .fill(ui.p.focus),
        )
        .child(
            el().absolute(21.0 * scale, 20.0 * scale)
                .size(9.0 * scale, 10.0 * scale)
                .radius(3.0 * scale)
                .fill(ui.p.text_muted),
        )
}

pub fn pack_icon(name: &str, image: Option<&Image>, ui: &Ui, size: f32) -> El {
    if let Some(image) = image {
        return el()
            .size(size, size)
            .radius(14.0)
            .fill(ui.p.surface_raised)
            .border(1.0, ui.p.border_subtle)
            .pixels_fit(image.pixels(), SurfaceFit::Fit);
    }
    let initial = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "M".into());
    let inner = (size * 0.56).round();
    el().size(size, size)
        .center()
        .radius(14.0)
        .fill(ui.p.surface_raised)
        .border(1.0, ui.p.border_subtle)
        .child(
            el().size(inner, inner)
                .center()
                .radius(9.0)
                .fill(theme::player_color(0).tint)
                .border(1.0, theme::player_color(0).accent.alpha(0.65))
                .child(
                    text(initial)
                        .font(if size >= 50.0 { PACK_TITLE } else { BUTTON })
                        .color(ui.p.text_primary),
                ),
        )
}

pub fn avatar(name: &str, color: theme::PlayerColor, size: f32, compact: bool, ui: &Ui) -> El {
    let initial = name
        .chars()
        .find(|c| !c.is_whitespace())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    el().size(size, size)
        .center()
        .radius(size / 2.0)
        .fill(color.avatar)
        .border(1.5, color.accent)
        .child(
            text(initial)
                .font(if compact {
                    TextStyle::new(20.0, 600.0)
                } else {
                    PLAYER_NAME
                })
                .color(ui.p.text_primary),
        )
}

pub fn status_line(
    icon_def: Option<&'static rune::Icon>,
    label: &str,
    color: Color,
    _ui: &Ui,
) -> El {
    let mut line = row().gap(6.0).center_y();
    if let Some(def) = icon_def {
        line = line.child(self::icon(def, 16.0, color));
    }
    line.child(text(label.to_string()).font(CAPTION_MED).color(color))
}
