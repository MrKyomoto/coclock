use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum ClockRenderer {
    #[default]
    Auto,
    Braille,
    Compact,
}

impl ClockRenderer {
    pub const fn next(self) -> Self {
        match self {
            Self::Auto => Self::Braille,
            Self::Braille => Self::Compact,
            Self::Compact => Self::Auto,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Braille => "BRAILLE",
            Self::Compact => "COMPACT",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum DigitSpacing {
    Tight,
    #[default]
    Normal,
    Wide,
}

impl DigitSpacing {
    pub const fn next(self) -> Self {
        match self {
            Self::Tight => Self::Normal,
            Self::Normal => Self::Wide,
            Self::Wide => Self::Tight,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Tight => "TIGHT",
            Self::Normal => "NORMAL",
            Self::Wide => "WIDE",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayLayout {
    pub show_seconds: bool,
    pub renderer: ClockRenderer,
    pub digit_spacing: DigitSpacing,
    pub show_inactive_hands: bool,
}

impl Default for DisplayLayout {
    fn default() -> Self {
        Self {
            show_seconds: true,
            renderer: ClockRenderer::Auto,
            digit_spacing: DigitSpacing::Normal,
            show_inactive_hands: true,
        }
    }
}

impl DisplayLayout {
    pub fn toggle_seconds(&mut self) {
        self.show_seconds = !self.show_seconds;
    }

    pub fn cycle_renderer(&mut self) {
        self.renderer = self.renderer.next();
    }

    pub fn cycle_digit_spacing(&mut self) {
        self.digit_spacing = self.digit_spacing.next();
    }

    pub fn toggle_inactive_hands(&mut self) {
        self.show_inactive_hands = !self.show_inactive_hands;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_and_spacing_cycles_wrap() {
        let mut layout = DisplayLayout::default();
        for _ in 0..3 {
            layout.cycle_renderer();
            layout.cycle_digit_spacing();
        }
        assert_eq!(layout, DisplayLayout::default());
    }
}
