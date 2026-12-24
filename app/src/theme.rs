//! Uygulama temaları ve renk paleti (eski styles.css değerleriyle birebir).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
    Sepia,
    Nord,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 5] = [
        ThemeMode::System,
        ThemeMode::Light,
        ThemeMode::Dark,
        ThemeMode::Sepia,
        ThemeMode::Nord,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::Sepia => "sepia",
            ThemeMode::Nord => "nord",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            "sepia" => Some(ThemeMode::Sepia),
            "nord" => Some(ThemeMode::Nord),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "Sistem",
            ThemeMode::Light => "Açık (Light)",
            ThemeMode::Dark => "Koyu (Dark)",
            ThemeMode::Sepia => "Sepia",
            ThemeMode::Nord => "Nord",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Palette {
    pub bg_primary: u32,
    pub bg_secondary: u32,
    pub bg_tertiary: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub border: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub code_bg: u32,
    pub blockquote_border: u32,
    pub hl_comment: u32,
    pub hl_keyword: u32,
    pub hl_string: u32,
    pub hl_number: u32,
    pub hl_title: u32,
    pub hl_builtin: u32,
    pub hl_tag: u32,
    pub is_dark: bool,
}

pub const LIGHT: Palette = Palette {
    bg_primary: 0xffffff,
    bg_secondary: 0xf6f8fa,
    bg_tertiary: 0xeaeef2,
    text_primary: 0x1f2328,
    text_secondary: 0x656d76,
    border: 0xd0d7de,
    accent: 0x0969da,
    accent_hover: 0x0550ae,
    code_bg: 0xf6f8fa,
    blockquote_border: 0xd0d7de,
    hl_comment: 0x6e7781,
    hl_keyword: 0xcf222e,
    hl_string: 0x0a3069,
    hl_number: 0x0550ae,
    hl_title: 0x8250df,
    hl_builtin: 0x953800,
    hl_tag: 0x116329,
    is_dark: false,
};

pub const DARK: Palette = Palette {
    bg_primary: 0x0d1117,
    bg_secondary: 0x161b22,
    bg_tertiary: 0x21262d,
    text_primary: 0xe6edf3,
    text_secondary: 0x8b949e,
    border: 0x30363d,
    accent: 0x58a6ff,
    accent_hover: 0x79c0ff,
    code_bg: 0x161b22,
    blockquote_border: 0x3b434b,
    hl_comment: 0x8b949e,
    hl_keyword: 0xff7b72,
    hl_string: 0xa5d6ff,
    hl_number: 0x79c0ff,
    hl_title: 0xd2a8ff,
    hl_builtin: 0xffa657,
    hl_tag: 0x7ee787,
    is_dark: true,
};

pub const SEPIA: Palette = Palette {
    bg_primary: 0xfbf0d9,
    bg_secondary: 0xf3e4c6,
    bg_tertiary: 0xe6d3ae,
    text_primary: 0x433422,
    text_secondary: 0x7a654b,
    border: 0xd6c19c,
    accent: 0xa65e2e,
    accent_hover: 0x82461e,
    code_bg: 0xf3e4c6,
    blockquote_border: 0xc9b084,
    hl_comment: 0x8a7458,
    hl_keyword: 0x9c3a1a,
    hl_string: 0x4f6b2a,
    hl_number: 0x8a5a00,
    hl_title: 0x6b4c9a,
    hl_builtin: 0x8a4b08,
    hl_tag: 0x2f6f4f,
    is_dark: false,
};

pub const NORD: Palette = Palette {
    bg_primary: 0x2e3440,
    bg_secondary: 0x3b4252,
    bg_tertiary: 0x434c5e,
    text_primary: 0xeceff4,
    text_secondary: 0xd8dee9,
    border: 0x4c566a,
    accent: 0x88c0d0,
    accent_hover: 0x8fbcbb,
    code_bg: 0x3b4252,
    blockquote_border: 0x5e81ac,
    hl_comment: 0x8a96ad,
    hl_keyword: 0x81a1c1,
    hl_string: 0xa3be8c,
    hl_number: 0xb48ead,
    hl_title: 0x88c0d0,
    hl_builtin: 0xd08770,
    hl_tag: 0x8fbcbb,
    is_dark: true,
};

pub fn palette(mode: ThemeMode, system_dark: bool) -> Palette {
    match mode {
        ThemeMode::System => {
            if system_dark {
                DARK
            } else {
                LIGHT
            }
        }
        ThemeMode::Light => LIGHT,
        ThemeMode::Dark => DARK,
        ThemeMode::Sepia => SEPIA,
        ThemeMode::Nord => NORD,
    }
}

impl Palette {
    /// Görünüm için gpui-component tema modu (açık/koyu taban).
    pub fn gpui_mode(&self) -> gpui_component::ThemeMode {
        if self.is_dark {
            gpui_component::ThemeMode::Dark
        } else {
            gpui_component::ThemeMode::Light
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_roundtrip_and_system_palette() {
        for mode in ThemeMode::ALL {
            assert_eq!(ThemeMode::from_str(mode.as_str()), Some(mode));
        }
        assert_eq!(ThemeMode::from_str("invalid"), None);
        assert_eq!(palette(ThemeMode::System, false), LIGHT);
        assert_eq!(palette(ThemeMode::System, true), DARK);
        assert!(!palette(ThemeMode::Sepia, true).is_dark);
        assert!(palette(ThemeMode::Nord, false).is_dark);
    }
}
