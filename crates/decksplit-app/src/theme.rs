//! Central design tokens for DeckSplit M1.5.
//!
//! Seed values from `docs/redesign/01-VISUAL-DESIGN-SYSTEM.md`. Views must use these tokens rather
//! than scattering colour literals.

use rune::{Color, TextStyle};

pub const CANVAS: u32 = 0x141619;
pub const SURFACE: u32 = 0x202328;
pub const SURFACE_RAISED: u32 = 0x292D33;
pub const SURFACE_HOVER: u32 = 0x32373F;
pub const SURFACE_PRESSED: u32 = 0x353D43;
pub const PREVIEW_FRAME: u32 = 0x0C0E11;
pub const BORDER_SUBTLE: u32 = 0x343941;
pub const SEPARATOR: u32 = 0x34373D;
pub const TEXT_PRIMARY: u32 = 0xF2F3F5;
pub const TEXT_SECONDARY: u32 = 0xBBC1C9;
pub const TEXT_MUTED: u32 = 0x959DA8;
pub const TEXT_DISABLED: u32 = 0x89919B;
pub const ACTION: u32 = 0xA2E3B2;
pub const ACTION_HOVER: u32 = 0xB9EEC5;
pub const ON_ACTION: u32 = 0x142D1D;
pub const SELECTION_BORDER: u32 = 0x7FB88D;
pub const FOCUS: u32 = 0xF6DC99;
pub const SUCCESS: u32 = 0xA2DBAB;
pub const WARNING: u32 = 0xF3C579;
pub const ERROR: u32 = 0xF5A2A5;

pub const WORDMARK: TextStyle = TextStyle::new(27.0, 600.0).lh(32.0);
pub const SECTION: TextStyle = TextStyle::new(22.0, 600.0).lh(28.0);
pub const PACK_TITLE: TextStyle = TextStyle::new(22.0, 600.0).lh(28.0);
pub const PLAYER_NAME: TextStyle = TextStyle::new(26.0, 600.0).lh(32.0);
pub const PLAYER_NAME_COMPACT: TextStyle = TextStyle::new(21.0, 600.0).lh(26.0);
pub const PREVIEW_NAME: TextStyle = TextStyle::new(18.0, 600.0).lh(24.0);
pub const PREVIEW_NAME_SMALL: TextStyle = TextStyle::new(16.0, 600.0).lh(20.0);
pub const PRIMARY_LABEL: TextStyle = TextStyle::new(20.0, 600.0).lh(24.0);
pub const BUTTON: TextStyle = TextStyle::new(17.0, 600.0).lh(23.0);
pub const BUTTON_SMALL: TextStyle = TextStyle::new(15.0, 600.0).lh(20.0);
pub const BODY: TextStyle = TextStyle::new(16.0, 450.0).lh(22.0);
pub const BODY_MED: TextStyle = TextStyle::new(16.0, 600.0).lh(22.0);
pub const LABEL: TextStyle = TextStyle::new(15.0, 500.0).lh(20.0);
pub const CAPTION: TextStyle = TextStyle::new(14.0, 450.0).lh(20.0);
pub const CAPTION_MED: TextStyle = TextStyle::new(14.0, 600.0).lh(20.0);
pub const DIALOG_TITLE: TextStyle = TextStyle::new(24.0, 600.0).lh(30.0);
pub const MONO: TextStyle = TextStyle::new(14.0, 450.0).lh(20.0).mono();

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub canvas: Color,
    pub surface: Color,
    pub surface_raised: Color,
    pub surface_hover: Color,
    pub surface_pressed: Color,
    pub preview_frame: Color,
    pub border_subtle: Color,
    pub separator: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_disabled: Color,
    pub action: Color,
    pub action_hover: Color,
    pub on_action: Color,
    pub selection_border: Color,
    pub focus: Color,
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    pub scrim: Color,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            canvas: Color::srgb(CANVAS),
            surface: Color::srgb(SURFACE),
            surface_raised: Color::srgb(SURFACE_RAISED),
            surface_hover: Color::srgb(SURFACE_HOVER),
            surface_pressed: Color::srgb(SURFACE_PRESSED),
            preview_frame: Color::srgb(PREVIEW_FRAME),
            border_subtle: Color::srgb(BORDER_SUBTLE),
            separator: Color::srgb(SEPARATOR),
            text_primary: Color::srgb(TEXT_PRIMARY),
            text_secondary: Color::srgb(TEXT_SECONDARY),
            text_muted: Color::srgb(TEXT_MUTED),
            text_disabled: Color::srgb(TEXT_DISABLED),
            action: Color::srgb(ACTION),
            action_hover: Color::srgb(ACTION_HOVER),
            on_action: Color::srgb(ON_ACTION),
            selection_border: Color::srgb(SELECTION_BORDER),
            focus: Color::srgb(FOCUS),
            success: Color::srgb(SUCCESS),
            warning: Color::srgb(WARNING),
            error: Color::srgb(ERROR),
            scrim: Color::srgb(0x000000).alpha(0.58),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerColor {
    pub accent: Color,
    pub tint: Color,
    pub avatar: Color,
}

/// Stable presentation slot order: Blue, Violet, Amber, Teal.
pub fn player_color(slot: usize) -> PlayerColor {
    match slot % decksplit_core::PALETTE_SLOTS {
        0 => PlayerColor {
            accent: Color::srgb(0x80B8ED),
            tint: Color::srgb(0x223545),
            avatar: Color::srgb(0x364D63),
        },
        1 => PlayerColor {
            accent: Color::srgb(0xBE9DE8),
            tint: Color::srgb(0x352B42),
            avatar: Color::srgb(0x4E3D60),
        },
        2 => PlayerColor {
            accent: Color::srgb(0xE5B577),
            tint: Color::srgb(0x3C3024),
            avatar: Color::srgb(0x5B4832),
        },
        _ => PlayerColor {
            accent: Color::srgb(0x83C9AA),
            tint: Color::srgb(0x243A34),
            avatar: Color::srgb(0x35554A),
        },
    }
}

/// Shared small SVG glyphs in the 16-point stroke style used by the pinned Rune examples.
pub mod icons {
    use rune::Icon;

    pub static CHECK: Icon = Icon {
        name: "deck-check",
        view: 16.0,
        body: r#"<path d="M3 8.5L6.5 12L13 4.5" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    pub static WARNING: Icon = Icon {
        name: "deck-warning",
        view: 16.0,
        body: r#"<path d="M8 2.2L14.2 13H1.8L8 2.2Z" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6V9.3M8 11.2V11.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
    };
    pub static ERROR: Icon = Icon {
        name: "deck-error",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.5"/><path d="M5.6 5.6L10.4 10.4M10.4 5.6L5.6 10.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
    };
    pub static GEAR: Icon = Icon {
        name: "deck-gear",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="2.4" stroke="currentColor" stroke-width="1.5"/><path d="M8 1.8V3M8 13V14.2M1.8 8H3M13 8H14.2M3.6 3.6L4.5 4.5M11.5 11.5L12.4 12.4M3.6 12.4L4.5 11.5M11.5 4.5L12.4 3.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
    };
    pub static CHEVRON_DOWN: Icon = Icon {
        name: "deck-chevron-down",
        view: 16.0,
        body: r#"<path d="M4 6.2L8 10.2L12 6.2" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    pub static CLOSE: Icon = Icon {
        name: "deck-close",
        view: 16.0,
        body: r#"<path d="M4 4L12 12M12 4L4 12" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/>"#,
    };
    pub static PLAY: Icon = Icon {
        name: "deck-play",
        view: 16.0,
        body: r#"<path d="M5 3.2L12.8 8L5 12.8V3.2Z" fill="currentColor"/>"#,
    };
    pub static CONTROLLER: Icon = Icon {
        name: "deck-controller",
        view: 16.0,
        body: r#"<path d="M4.2 4.5H11.8C13.4 4.5 14.5 6 14.2 8.4L13.8 11.2C13.6 12.5 12.2 13.1 11.2 12.2L9.8 10.9H6.2L4.8 12.2C3.8 13.1 2.4 12.5 2.2 11.2L1.8 8.4C1.5 6 2.6 4.5 4.2 4.5Z" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/><path d="M5 7.4V9.4M4 8.4H6M10.2 7.8H10.3M12 9.2H12.1" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
    };
    pub static NETWORK: Icon = Icon {
        name: "deck-network",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.4"/><path d="M2.3 8H13.7M8 2.2C6.2 4 5.4 5.9 5.4 8C5.4 10.1 6.2 12 8 13.8M8 2.2C9.8 4 10.6 5.9 10.6 8C10.6 10.1 9.8 12 8 13.8" stroke="currentColor" stroke-width="1.2"/>"#,
    };
    pub static SWAP: Icon = Icon {
        name: "deck-swap",
        view: 16.0,
        body: r#"<path d="M3 5.5H12M9.5 3L12 5.5L9.5 8M13 10.5H4M6.5 8L4 10.5L6.5 13" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    pub static LOGS: Icon = Icon {
        name: "deck-logs",
        view: 16.0,
        body: r#"<path d="M3 4H13M3 8H13M3 12H9.5" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>"#,
    };
    pub static INFO: Icon = Icon {
        name: "deck-info",
        view: 16.0,
        body: r#"<circle cx="8" cy="8" r="6" stroke="currentColor" stroke-width="1.4"/><path d="M8 7.2V11M8 4.8V5" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>"#,
    };
    pub static REFRESH: Icon = Icon {
        name: "deck-refresh",
        view: 16.0,
        body: r#"<path d="M13 8A5 5 0 1 1 11.4 4.3M13 2.8V5.2H10.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"#,
    };
    pub static USER_PLUS: Icon = Icon {
        name: "deck-user-plus",
        view: 16.0,
        body: r#"<circle cx="6.2" cy="5.2" r="2.4" stroke="currentColor" stroke-width="1.4"/><path d="M1.8 13C1.8 10.4 3.6 8.8 6.2 8.8C7.6 8.8 8.8 9.3 9.6 10.1M12 9.2V13.6M10.2 11.4H13.8" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"/>"#,
    };
}
