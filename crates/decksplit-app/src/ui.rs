//! Visual tokens and small reusable widgets for the original DeckSplit lobby.

use rune::{Color, Cursor, El, TextStyle, col, el, text};

pub const BRAND: TextStyle = TextStyle::new(27.0, 700.0);
pub const HEADING: TextStyle = TextStyle::new(19.0, 650.0);
pub const PLAY: TextStyle = TextStyle::new(20.0, 700.0);
pub const BODY: TextStyle = TextStyle::new(16.0, 450.0);
pub const BODY_MED: TextStyle = TextStyle::new(16.0, 600.0);
pub const LABEL: TextStyle = TextStyle::new(14.0, 500.0);
pub const BUTTON: TextStyle = TextStyle::new(15.0, 600.0);
pub const SMALL: TextStyle = TextStyle::new(13.0, 450.0);
pub const TINY: TextStyle = TextStyle::new(12.0, 550.0);
pub const ID: TextStyle = TextStyle::new(12.0, 500.0).mono();

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub elevated: Color,
    pub hover: Color,
    pub press: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_bright: Color,
    pub focus: Color,
    pub warn: Color,
    pub warn_bg: Color,
    pub danger: Color,
    pub danger_bg: Color,
    pub success_bg: Color,
    pub on_accent: Color,
}

pub fn palette() -> Palette {
    Palette {
        bg: Color::srgb(0x101512),
        surface: Color::srgb(0x19221c),
        elevated: Color::srgb(0x222d25),
        hover: Color::srgb(0x2b3a30),
        press: Color::srgb(0x34473a),
        border: Color::srgb(0x2b3a31),
        text: Color::srgb(0xf0f3f0),
        muted: Color::srgb(0x9daea2),
        faint: Color::srgb(0x73867a),
        accent: Color::srgb(0x36a269),
        accent_bright: Color::srgb(0x48b77c),
        focus: Color::srgb(0x8ee6a9),
        warn: Color::srgb(0xf2bf6a),
        warn_bg: Color::srgb(0x3a3020),
        danger: Color::srgb(0xef7777),
        danger_bg: Color::srgb(0x3d2424),
        success_bg: Color::srgb(0x1c3326),
        on_accent: Color::srgb(0x08130d),
    }
}

#[derive(Clone, Copy)]
pub struct Ui {
    pub compact: bool,
    pub short: bool,
    pub gap: f32,
    pub pad: f32,
    pub p: Palette,
}

impl Ui {
    pub fn new(w: f32, h: f32) -> Self {
        Self {
            compact: w < 1000.0,
            short: h < 720.0,
            gap: if w < 1000.0 { 12.0 } else { 16.0 },
            pad: if w < 1000.0 { 20.0 } else { 28.0 },
            p: palette(),
        }
    }
}

pub fn card(key: impl Into<String>, ui: &Ui) -> El {
    let key = key.into();
    col()
        .key(key)
        .w_full()
        .shrink()
        .padding(if ui.compact { 14.0 } else { 16.0 })
        .gap(if ui.compact { 10.0 } else { 12.0 })
        .radius(14.0)
        .fill(ui.p.surface)
        .border(1.0, ui.p.border)
}

pub fn section_title(title: &str, ui: &Ui) -> El {
    text(title)
        .role("heading")
        .level(2)
        .font(HEADING)
        .color(ui.p.text)
}

pub fn badge(label: impl Into<String>, fg: Color, bg: Color) -> El {
    el().px(8.0)
        .py(3.0)
        .radius(999.0)
        .fill(bg)
        .child(text(label.into()).font(TINY).color(fg))
}

pub fn focusable(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let key = key.into();
    let scroll_key = key.clone();
    let label = label.into();
    el().key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .focus_on_press()
        .press_on_return()
        .cursor(Cursor::Pointer)
        .focus_border(ui.p.focus)
        .focus_ring(3.0, 2.0, ui.p.focus)
        .on_focus_change_any(move |focused, tx| {
            if focused {
                tx.scroll_into_view(scroll_key.clone());
            }
        })
}

pub fn primary_button(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let label = label.into();
    focusable(key, label.clone(), ui)
        .h(46.0)
        .px(16.0)
        .center()
        .radius(10.0)
        .fill(ui.p.accent)
        .border(1.0, ui.p.accent_bright)
        .hover_fill(ui.p.accent_bright)
        .press_fill(ui.p.accent)
        .child(text(label).font(BUTTON).color(ui.p.on_accent))
}

pub fn secondary_button(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let label = label.into();
    focusable(key, label.clone(), ui)
        .h(44.0)
        .px(14.0)
        .center()
        .radius(10.0)
        .fill(ui.p.elevated)
        .border(1.0, ui.p.border)
        .hover_fill(ui.p.hover)
        .press_fill(ui.p.press)
        .child(text(label).font(BUTTON).color(ui.p.text))
}

pub fn ghost_button(key: impl Into<String>, label: impl Into<String>, ui: &Ui) -> El {
    let label = label.into();
    focusable(key, label.clone(), ui)
        .h(38.0)
        .px(12.0)
        .center()
        .radius(9.0)
        .fill(Color::TRANSPARENT)
        .border(1.0, Color::TRANSPARENT)
        .hover_fill(ui.p.elevated)
        .press_fill(ui.p.hover)
        .child(text(label).font(LABEL).color(ui.p.muted))
}
