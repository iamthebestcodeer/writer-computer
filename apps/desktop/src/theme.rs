use iced::widget::{button, container, text_editor};
use iced::{Border, Color, Theme};

pub fn writer_theme() -> Theme {
    Theme::custom(
        "Writer".to_string(),
        iced::theme::Palette {
            background: Color::from_rgb8(0x1a, 0x1a, 0x1a),
            text: Color::from_rgb8(0xe0, 0xe0, 0xe0),
            primary: Color::from_rgb8(0xff, 0x88, 0x33),
            success: Color::from_rgb8(0x4c, 0xc3, 0x8a),
            danger: Color::from_rgb8(0xff, 0x44, 0x44),
            warning: Color::from_rgb8(0xff, 0x88, 0x33),
        },
    )
}

pub fn sidebar_style(theme: &Theme) -> container::Style {
    let _palette = theme.palette();
    container::Style {
        background: Some(iced::Background::Color(Color::from_rgb8(0x14, 0x14, 0x14))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

pub fn tab_bar_style(theme: &Theme) -> container::Style {
    let _palette = theme.palette();
    container::Style {
        background: Some(iced::Background::Color(Color::from_rgb8(0x1a, 0x1a, 0x1a))),
        border: Border {
            color: Color::from_rgb8(0x2a, 0x2a, 0x2a),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

pub fn active_tab_style(theme: &Theme) -> button::Style {
    let palette = theme.palette();
    button::Style {
        background: Some(iced::Background::Color(Color::from_rgb8(0x2a, 0x2a, 0x2a))),
        text_color: palette.text,
        border: Border {
            color: palette.primary,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn inactive_tab_style(theme: &Theme) -> button::Style {
    let _palette = theme.palette();
    button::Style {
        background: Some(iced::Background::Color(Color::from_rgb8(0x1a, 0x1a, 0x1a))),
        text_color: Color::from_rgb8(0x88, 0x88, 0x88),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        ..button::Style::default()
    }
}

pub fn editor_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    text_editor::Style {
        background: iced::Background::Color(Color::from_rgb8(0x1a, 0x1a, 0x1a)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        placeholder: Color::from_rgb8(0x66, 0x66, 0x66),
        value: Color::from_rgb8(0xe0, 0xe0, 0xe0),
        selection: Color::from_rgb8(0x33, 0x66, 0x99),
    }
}
