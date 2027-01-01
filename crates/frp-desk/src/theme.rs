use cpui::{Appearance, Color, Theme};
use frp_core::{AccentPreset, ThemeMode};

pub fn rgb_to_color(rgb: (u8, u8, u8)) -> Color {
    let val = ((rgb.0 as u32) << 16) | ((rgb.1 as u32) << 8) | (rgb.2 as u32);
    Color::hex(val)
}

pub fn appearance_from_mode(mode: ThemeMode) -> Appearance {
    match mode {
        ThemeMode::System => Appearance::System,
        ThemeMode::Light => Appearance::Light,
        ThemeMode::Dark => Appearance::Dark,
    }
}

/// FlClash-inspired soft Material 3 light & dark themes paired with user accent.
pub fn build_themes(accent: AccentPreset) -> (Theme, Theme) {
    let accent_color = rgb_to_color(accent.rgb());

    let light_base = Theme::light().with_accent(accent_color);
    let light = Theme {
        background: Color::hex(0xf4f6fb),
        surface: Color::hex(0xffffff),
        muted: Color::hex(0xebeff6),
        muted_foreground: Color::hex(0x64748b),
        border: Color::hex(0xe2e8f0),
        border_strong: Color::hex(0xcbd5e1),
        foreground: Color::hex(0x0f172a),
        success: Color::hex(0x16a34a),
        warning: Color::hex(0xd97706),
        danger: Color::hex(0xdc2626),
        radius_sm: 6.0,
        radius: 10.0,
        radius_lg: 14.0,
        ..light_base
    };

    let dark_base = Theme::dark().with_accent(accent_color.mix(Color::hex(0xffffff), 0.16));
    let dark = Theme {
        background: Color::hex(0x0f141d),
        surface: Color::hex(0x161d29),
        muted: Color::hex(0x1e2736),
        muted_foreground: Color::hex(0x94a3b8),
        border: Color::hex(0x263143),
        border_strong: Color::hex(0x3a485f),
        foreground: Color::hex(0xf1f5f9),
        success: Color::hex(0x22c55e),
        warning: Color::hex(0xf59e0b),
        danger: Color::hex(0xef4444),
        radius_sm: 6.0,
        radius: 10.0,
        radius_lg: 14.0,
        ..dark_base
    };

    (light, dark)
}
