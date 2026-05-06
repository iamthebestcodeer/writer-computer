use iced::widget::{button, container, scrollable, text_editor, text_input};
use iced::{Background, Border, Color, Theme, Vector};

// ---------------------------------------------------------------------------
// Primitive tokens — lifted directly from the old React CSS-var system.
// ---------------------------------------------------------------------------
pub const ACCENT: Color = Color::from_rgb(1.0, 0.4157, 0.0); // #ff6a00
pub const BG_BASE: Color = Color::from_rgb8(0x11, 0x11, 0x11); // #111111
pub const FG_BASE: Color = Color::from_rgb8(0xfc, 0xfc, 0xfc); // #fcfcfc

// Approximate derived tokens (old UI used color-mix with alpha; we use solid
// approximations since Iced does not support translucent surfaces).
pub const BG: Color = Color::from_rgb8(0x17, 0x17, 0x17); // ~71.5% #111 on black
pub const TEXT_PRIMARY: Color = FG_BASE;
pub const TEXT_SECONDARY: Color = Color::from_rgb8(0xcc, 0xcc, 0xcc);
pub const TEXT_MUTED: Color = Color::from_rgb8(0x88, 0x88, 0x88);
pub const TEXT_ICON_MUTED: Color = Color::from_rgb8(0x99, 0x99, 0x99);

pub const BORDER: Color = Color::from_rgb8(0x22, 0x22, 0x22);
pub const LINE_SUBTLE: Color = BORDER;
pub const LINE_SUBTLER: Color = Color::from_rgb8(0x1a, 0x1a, 0x1a);

pub const SURFACE_SUBTLE: Color = Color::from_rgb8(0x1c, 0x1c, 0x1c);
pub const SURFACE_SELECTED: Color = Color::from_rgb8(0x22, 0x22, 0x22);
pub const SURFACE_INPUT: Color = Color::from_rgb8(0x24, 0x24, 0x24);
pub const TAB_ACTIVE_BG: Color = Color::from_rgb8(0x22, 0x22, 0x22);
pub const ITEM_HOVER_BG: Color = Color::from_rgb8(0x1c, 0x1c, 0x1c);
pub const ITEM_ACTIVE_BG: Color = Color::from_rgb8(0x22, 0x22, 0x22);

pub const CODE_BG: Color = Color::from_rgb8(0x1c, 0x1c, 0x1c);
pub const KBD_BG: Color = CODE_BG;
pub const SCROLLBAR_THUMB: Color = Color::from_rgb8(0x55, 0x55, 0x55);
pub const LINK: Color = ACCENT;
pub const EDITOR_SELECTION: Color = Color::from_rgb8(0x66, 0x33, 0x00); // #ff6a00 @ 30%

pub const SIDEBAR_WIDTH: f32 = 260.0;
pub const CHROME_CONTROL_HEIGHT: f32 = 32.0;
pub const CHROME_CONTROL_PADDING: f32 = 12.0;
pub const CHROME_DRAG_HEIGHT: f32 = 72.0;
pub const EDITOR_MAX_WIDTH: f32 = 734.0;
pub const EDITOR_SIDE_PADDING: f32 = 64.0;
pub const TAB_HEIGHT: f32 = 32.0;
pub const TAB_RADIUS: f32 = 8.0;
pub const NODE_HEIGHT: f32 = 32.0;
pub const NODE_RADIUS: f32 = 8.0;

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------
pub fn writer_theme() -> Theme {
    Theme::custom(
        "Writer".to_string(),
        iced::theme::Palette {
            background: BG,
            text: TEXT_PRIMARY,
            primary: ACCENT,
            success: Color::from_rgb8(0x4c, 0xc3, 0x8a),
            danger: Color::from_rgb8(0xff, 0x44, 0x44),
            warning: ACCENT,
        },
    )
}

// ---------------------------------------------------------------------------
// Container styles
// ---------------------------------------------------------------------------
pub fn app_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        ..container::Style::default()
    }
}

pub fn sidebar_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BASE)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

pub fn tab_bar_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        ..container::Style::default()
    }
}

pub fn editor_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        ..container::Style::default()
    }
}

pub fn welcome_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        ..container::Style::default()
    }
}

pub fn settings_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG)),
        ..container::Style::default()
    }
}

// ---------------------------------------------------------------------------
// Button helpers
// ---------------------------------------------------------------------------
fn btn_base(bg: Option<Background>, text: Color, radius: f32) -> button::Style {
    button::Style {
        background: bg,
        text_color: text,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        shadow: iced::Shadow {
            color: Color::TRANSPARENT,
            offset: Vector::new(0.0, 0.0),
            blur_radius: 0.0,
        },
        snap: false,
    }
}

pub fn primary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => btn_base(Some(Background::Color(ACCENT)), BG_BASE, 8.0),
        button::Status::Pressed => btn_base(
            Some(Background::Color(Color::from_rgb8(0xcc, 0x55, 0x00))),
            BG_BASE,
            8.0,
        ),
        _ => btn_base(Some(Background::Color(ACCENT)), BG_BASE, 8.0),
    }
}

pub fn secondary_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        text_color: TEXT_SECONDARY,
        border: Border {
            color: LINE_SUBTLE,
            width: 1.0,
            radius: 8.0.into(),
        },
        shadow: iced::Shadow {
            color: Color::TRANSPARENT,
            offset: Vector::new(0.0, 0.0),
            blur_radius: 0.0,
        },
        snap: false,
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(SURFACE_SUBTLE)),
            text_color: TEXT_SECONDARY,
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(SURFACE_SELECTED)),
            text_color: TEXT_PRIMARY,
            ..base
        },
        _ => base,
    }
}

pub fn ghost_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = btn_base(None, TEXT_MUTED, 8.0);
    match status {
        button::Status::Hovered => {
            btn_base(Some(Background::Color(SURFACE_SUBTLE)), TEXT_SECONDARY, 8.0)
        }
        button::Status::Pressed => {
            btn_base(Some(Background::Color(SURFACE_SELECTED)), TEXT_PRIMARY, 8.0)
        }
        _ => base,
    }
}

pub fn toolbar_button_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = btn_base(None, TEXT_ICON_MUTED, 8.0);
    match status {
        button::Status::Hovered => {
            btn_base(Some(Background::Color(SURFACE_SUBTLE)), TEXT_SECONDARY, 8.0)
        }
        button::Status::Pressed => {
            btn_base(Some(Background::Color(SURFACE_SELECTED)), TEXT_PRIMARY, 8.0)
        }
        _ => base,
    }
}

pub fn active_tab_style(_theme: &Theme, _status: button::Status) -> button::Style {
    btn_base(
        Some(Background::Color(TAB_ACTIVE_BG)),
        TEXT_SECONDARY,
        TAB_RADIUS,
    )
}

pub fn inactive_tab_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = btn_base(None, TEXT_MUTED, TAB_RADIUS);
    match status {
        button::Status::Hovered => btn_base(
            Some(Background::Color(TAB_ACTIVE_BG)),
            TEXT_SECONDARY,
            TAB_RADIUS,
        ),
        _ => base,
    }
}

pub fn tree_node_active_style(_theme: &Theme, _status: button::Status) -> button::Style {
    btn_base(
        Some(Background::Color(SURFACE_SUBTLE)),
        TEXT_SECONDARY,
        NODE_RADIUS,
    )
}

pub fn tree_node_selected_style(_theme: &Theme, _status: button::Status) -> button::Style {
    btn_base(
        Some(Background::Color(SURFACE_SELECTED)),
        TEXT_SECONDARY,
        NODE_RADIUS,
    )
}

pub fn tree_node_inactive_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = btn_base(None, TEXT_MUTED, NODE_RADIUS);
    match status {
        button::Status::Hovered => btn_base(
            Some(Background::Color(ITEM_HOVER_BG)),
            TEXT_SECONDARY,
            NODE_RADIUS,
        ),
        _ => base,
    }
}

pub fn search_result_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = btn_base(None, TEXT_SECONDARY, NODE_RADIUS);
    match status {
        button::Status::Hovered => btn_base(
            Some(Background::Color(SURFACE_SUBTLE)),
            TEXT_PRIMARY,
            NODE_RADIUS,
        ),
        _ => base,
    }
}

pub fn workspace_switcher_style(_theme: &Theme, status: button::Status) -> button::Style {
    let base = btn_base(None, TEXT_MUTED, NODE_RADIUS);
    match status {
        button::Status::Hovered => btn_base(
            Some(Background::Color(SURFACE_SUBTLE)),
            TEXT_SECONDARY,
            NODE_RADIUS,
        ),
        _ => base,
    }
}

// ---------------------------------------------------------------------------
// Editor style
// ---------------------------------------------------------------------------
pub fn editor_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: Background::Color(BG),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: EDITOR_SELECTION,
    }
}

// ---------------------------------------------------------------------------
// Text input style
// ---------------------------------------------------------------------------
pub fn search_input_style(_theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(SURFACE_INPUT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 8.0.into(),
        },
        icon: TEXT_ICON_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: EDITOR_SELECTION,
    }
}

pub fn settings_input_style(_theme: &Theme, _status: text_input::Status) -> text_input::Style {
    text_input::Style {
        background: Background::Color(SURFACE_INPUT),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: 6.0.into(),
        },
        icon: TEXT_ICON_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: EDITOR_SELECTION,
    }
}

// ---------------------------------------------------------------------------
// Scrollable style helper
// ---------------------------------------------------------------------------
pub fn scrollbar_style(_theme: &Theme, _status: scrollable::Status) -> scrollable::Style {
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: scrollable::Rail {
            background: None,
            scroller: scrollable::Scroller {
                background: Background::Color(SCROLLBAR_THUMB),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 9.0.into(),
                },
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
        },
        horizontal_rail: scrollable::Rail {
            background: None,
            scroller: scrollable::Scroller {
                background: Background::Color(SCROLLBAR_THUMB),
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 0.0,
                    radius: 9.0.into(),
                },
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
        },
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(Color::TRANSPARENT),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
            shadow: iced::Shadow {
                color: Color::TRANSPARENT,
                offset: Vector::new(0.0, 0.0),
                blur_radius: 0.0,
            },
            icon: Color::TRANSPARENT,
        },
    }
}
