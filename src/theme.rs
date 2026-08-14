use std::{fs, path::Path};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThemePalette {
    pub background: Rgb,
    pub inactive: Rgb,
    pub primary: Rgb,
    pub secondary: Rgb,
    pub foreground: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    #[default]
    TokyoNight,
    CatppuccinMocha,
    Gruvbox,
    Nord,
    Dracula,
}

impl ThemeId {
    pub const fn next(self) -> Self {
        match self {
            Self::TokyoNight => Self::CatppuccinMocha,
            Self::CatppuccinMocha => Self::Gruvbox,
            Self::Gruvbox => Self::Nord,
            Self::Nord => Self::Dracula,
            Self::Dracula => Self::TokyoNight,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::TokyoNight => "TOKYO NIGHT",
            Self::CatppuccinMocha => "CATPPUCCIN MOCHA",
            Self::Gruvbox => "GRUVBOX",
            Self::Nord => "NORD",
            Self::Dracula => "DRACULA",
        }
    }

    pub const fn palette(self) -> ThemePalette {
        match self {
            Self::TokyoNight => ThemePalette {
                background: Rgb(0x1a, 0x1b, 0x26),
                inactive: Rgb(0x41, 0x48, 0x68),
                primary: Rgb(0x7a, 0xa2, 0xf7),
                secondary: Rgb(0xbb, 0x9a, 0xf7),
                foreground: Rgb(0xc0, 0xca, 0xf5),
                muted: Rgb(0x56, 0x5f, 0x89),
                accent: Rgb(0x7d, 0xcf, 0xff),
            },
            Self::CatppuccinMocha => ThemePalette {
                background: Rgb(0x1e, 0x1e, 0x2e),
                inactive: Rgb(0x45, 0x47, 0x5a),
                primary: Rgb(0xcb, 0xa6, 0xf7),
                secondary: Rgb(0x89, 0xb4, 0xfa),
                foreground: Rgb(0xcd, 0xd6, 0xf4),
                muted: Rgb(0x6c, 0x70, 0x86),
                accent: Rgb(0xf5, 0xc2, 0xe7),
            },
            Self::Gruvbox => ThemePalette {
                background: Rgb(0x28, 0x28, 0x28),
                inactive: Rgb(0x50, 0x49, 0x45),
                primary: Rgb(0xfa, 0xbd, 0x2f),
                secondary: Rgb(0xfe, 0x80, 0x19),
                foreground: Rgb(0xeb, 0xdb, 0xb2),
                muted: Rgb(0x92, 0x83, 0x74),
                accent: Rgb(0xb8, 0xbb, 0x26),
            },
            Self::Nord => ThemePalette {
                background: Rgb(0x2e, 0x34, 0x40),
                inactive: Rgb(0x4c, 0x56, 0x6a),
                primary: Rgb(0x88, 0xc0, 0xd0),
                secondary: Rgb(0x81, 0xa1, 0xc1),
                foreground: Rgb(0xec, 0xef, 0xf4),
                muted: Rgb(0x61, 0x6e, 0x88),
                accent: Rgb(0x8f, 0xbc, 0xbb),
            },
            Self::Dracula => ThemePalette {
                background: Rgb(0x28, 0x2a, 0x36),
                inactive: Rgb(0x44, 0x47, 0x5a),
                primary: Rgb(0xbd, 0x93, 0xf9),
                secondary: Rgb(0xff, 0x79, 0xc6),
                foreground: Rgb(0xf8, 0xf8, 0xf2),
                muted: Rgb(0x62, 0x72, 0xa4),
                accent: Rgb(0x8b, 0xe9, 0xfd),
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomTheme {
    pub name: String,
    pub palette: ThemePalette,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    name: String,
    background: String,
    inactive: String,
    primary: String,
    secondary: String,
    foreground: String,
    muted: String,
    accent: String,
}

pub fn load_custom_theme(path: &Path) -> Result<CustomTheme, String> {
    let source = fs::read_to_string(path)
        .map_err(|error| format!("failed to read theme '{}': {error}", path.display()))?;
    custom_theme_from_str(&source)
        .map_err(|error| format!("invalid theme '{}': {error}", path.display()))
}

fn custom_theme_from_str(source: &str) -> Result<CustomTheme, String> {
    let file: ThemeFile =
        serde_json::from_str(source).map_err(|error| format!("invalid JSON: {error}"))?;
    let name = file.name.trim();
    if name.is_empty() || name.chars().count() > 32 {
        return Err("'name' must contain between 1 and 32 characters".into());
    }

    Ok(CustomTheme {
        name: name.to_owned(),
        palette: ThemePalette {
            background: parse_hex("background", &file.background)?,
            inactive: parse_hex("inactive", &file.inactive)?,
            primary: parse_hex("primary", &file.primary)?,
            secondary: parse_hex("secondary", &file.secondary)?,
            foreground: parse_hex("foreground", &file.foreground)?,
            muted: parse_hex("muted", &file.muted)?,
            accent: parse_hex("accent", &file.accent)?,
        },
    })
}

fn parse_hex(field: &str, value: &str) -> Result<Rgb, String> {
    let Some(hex) = value.strip_prefix('#') else {
        return Err(format!("'{field}' must use the #RRGGBB format"));
    };
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("'{field}' must use the #RRGGBB format"));
    }

    let component =
        |range| u8::from_str_radix(&hex[range], 16).expect("validated hexadecimal component");
    Ok(Rgb(component(0..2), component(2..4), component(4..6)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_THEME: &str = r##"{
        "name": "Ocean Test",
        "background": "#010203",
        "inactive": "#111213",
        "primary": "#212223",
        "secondary": "#313233",
        "foreground": "#f1f2f3",
        "muted": "#717273",
        "accent": "#a1a2a3"
    }"##;

    #[test]
    fn parses_custom_theme_colors() {
        let theme = custom_theme_from_str(VALID_THEME).expect("valid theme");
        assert_eq!(theme.name, "Ocean Test");
        assert_eq!(theme.palette.background, Rgb(1, 2, 3));
        assert_eq!(theme.palette.accent, Rgb(0xa1, 0xa2, 0xa3));
    }

    #[test]
    fn rejects_ambiguous_color_formats() {
        let invalid = VALID_THEME.replace("#010203", "rgb(1, 2, 3)");
        let error = custom_theme_from_str(&invalid).expect_err("color must be rejected");
        assert!(error.contains("#RRGGBB"));
    }

    #[test]
    fn built_in_theme_cycle_wraps() {
        let mut theme = ThemeId::TokyoNight;
        for _ in 0..5 {
            theme = theme.next();
        }
        assert_eq!(theme, ThemeId::TokyoNight);
    }
}
