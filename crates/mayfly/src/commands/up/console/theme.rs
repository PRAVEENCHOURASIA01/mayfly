use std::env;

use clap::ValueEnum;
use ratatui::style::{Color, Modifier, Style};
use serde::{Deserialize, Serialize};

type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeName {
    #[default]
    #[value(help = "The river after sunset")]
    Dusk,
    #[value(help = "Under the water, before the wings")]
    Nymph,
    #[value(help = "The morning after, for light terminals")]
    Dawn,
}

impl ThemeName {
    pub fn next(self) -> Self {
        match self {
            ThemeName::Dusk => ThemeName::Nymph,
            ThemeName::Nymph => ThemeName::Dawn,
            ThemeName::Dawn => ThemeName::Dusk,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeName::Dusk => "dusk",
            ThemeName::Nymph => "nymph",
            ThemeName::Dawn => "dawn",
        }
    }

    fn palette(self) -> &'static Palette {
        match self {
            ThemeName::Dusk => &DUSK,
            ThemeName::Nymph => &NYMPH,
            ThemeName::Dawn => &DAWN,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Plain,
    Indexed,
    Full,
}

impl Depth {
    pub fn detect() -> Self {
        let set = |name: &str| env::var_os(name).is_some_and(|value| !value.is_empty());
        let full = env::var("COLORTERM")
            .is_ok_and(|value| matches!(value.as_str(), "truecolor" | "24bit"));
        if set("NO_COLOR") {
            Depth::Plain
        } else if full || set("WT_SESSION") {
            Depth::Full
        } else {
            Depth::Indexed
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Text,
    Muted,
    Line,
    Lamp,
    Wing,
    Warn,
    Alarm,
}

#[derive(Debug)]
struct Palette {
    ground: Rgb,
    panel: Rgb,
    line: Rgb,
    text: Rgb,
    muted: Rgb,
    lamp: Rgb,
    wing: Rgb,
    warn: Rgb,
    alarm: Rgb,
}

const DUSK: Palette = Palette {
    ground: [0x14, 0x10, 0x1C],
    panel: [0x1E, 0x18, 0x29],
    line: [0x4A, 0x3F, 0x5E],
    text: [0xF1, 0xE8, 0xDC],
    muted: [0xA4, 0x99, 0xB5],
    lamp: [0xFF, 0xB4, 0x54],
    wing: [0x8F, 0xE3, 0xD0],
    warn: [0xFF, 0xD2, 0x3F],
    alarm: [0xFF, 0x6B, 0x78],
};

const NYMPH: Palette = Palette {
    ground: [0x07, 0x16, 0x1B],
    panel: [0x0D, 0x22, 0x29],
    line: [0x2C, 0x4E, 0x57],
    text: [0xDD, 0xEB, 0xE6],
    muted: [0x86, 0xA3, 0xA6],
    lamp: [0xF2, 0xA6, 0x5A],
    wing: [0x7C, 0xC7, 0xF2],
    warn: [0xFF, 0xD2, 0x3F],
    alarm: [0xFF, 0x7A, 0x7A],
};

const DAWN: Palette = Palette {
    ground: [0xF6, 0xEF, 0xE6],
    panel: [0xEB, 0xE0, 0xD3],
    line: [0xB9, 0xA8, 0x97],
    text: [0x24, 0x1B, 0x2F],
    muted: [0x62, 0x56, 0x6F],
    lamp: [0x9A, 0x4A, 0x00],
    wing: [0x00, 0x6B, 0x5E],
    warn: [0x7A, 0x56, 0x00],
    alarm: [0xB3, 0x14, 0x2B],
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub name: ThemeName,
    pub depth: Depth,
}

impl Theme {
    pub fn ink(self, ink: Ink) -> Style {
        let palette = self.name.palette();
        let color = match ink {
            Ink::Text => palette.text,
            Ink::Muted => palette.muted,
            Ink::Line => palette.line,
            Ink::Lamp => palette.lamp,
            Ink::Wing => palette.wing,
            Ink::Warn => palette.warn,
            Ink::Alarm => palette.alarm,
        };
        if let Some(color) = self.color(color) {
            return Style::new().fg(color);
        }
        match ink {
            Ink::Text => Style::new(),
            Ink::Muted | Ink::Line => Style::new().add_modifier(Modifier::DIM),
            Ink::Lamp | Ink::Wing | Ink::Warn => Style::new().add_modifier(Modifier::BOLD),
            Ink::Alarm => Style::new().add_modifier(Modifier::BOLD | Modifier::REVERSED),
        }
    }

    pub fn ground(self) -> Style {
        self.on(self.name.palette().ground)
    }

    pub fn panel(self) -> Style {
        self.on(self.name.palette().panel)
    }

    fn on(self, ground: Rgb) -> Style {
        self.color(ground)
            .map_or(self.ink(Ink::Text), |color| self.ink(Ink::Text).bg(color))
    }

    fn color(self, [red, green, blue]: Rgb) -> Option<Color> {
        match self.depth {
            Depth::Plain => None,
            Depth::Indexed => Some(Color::Indexed(nearest([red, green, blue]).0)),
            Depth::Full => Some(Color::Rgb(red, green, blue)),
        }
    }
}

fn nearest(wanted: Rgb) -> (u8, Rgb) {
    (16..=255)
        .map(|index| (index, standard(index)))
        .min_by_key(|(_, color)| distance(wanted, *color))
        .unwrap_or((15, [255; 3]))
}

fn standard(index: u8) -> Rgb {
    if index >= 232 {
        return [8 + 10 * (index - 232); 3];
    }
    let level = |step: u8| if step == 0 { 0 } else { 55 + 40 * step };
    let place = index.saturating_sub(16);
    [level(place / 36), level(place / 6 % 6), level(place % 6)]
}

fn distance(a: Rgb, b: Rgb) -> u32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| u32::from(a.abs_diff(b)).pow(2))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [ThemeName; 3] = [ThemeName::Dusk, ThemeName::Nymph, ThemeName::Dawn];

    fn brightness(color: Rgb) -> f64 {
        let [red, green, blue] = color.map(|part| {
            let part = f64::from(part) / 255.0;
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * red + 0.7152 * green + 0.0722 * blue
    }

    fn contrast(a: Rgb, b: Rgb) -> f64 {
        let (a, b) = (brightness(a), brightness(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn lowest(change: impl Fn(Rgb) -> Rgb) -> f64 {
        ALL.iter()
            .map(|name| name.palette())
            .flat_map(|palette| {
                let inks = [
                    palette.text,
                    palette.muted,
                    palette.lamp,
                    palette.wing,
                    palette.warn,
                    palette.alarm,
                ];
                [palette.ground, palette.panel]
                    .into_iter()
                    .flat_map(move |ground| inks.map(|ink| (ink, ground)))
            })
            .map(|(ink, ground)| contrast(change(ink), change(ground)))
            .fold(f64::MAX, f64::min)
    }

    fn guest(path: &str) -> String {
        let tree = concat!(env!("CARGO_MANIFEST_DIR"), "/../../images/desktop/tree/");
        std::fs::read_to_string(format!("{tree}{path}")).unwrap()
    }

    fn colors(text: &str) -> Vec<Rgb> {
        text.split(|symbol: char| !symbol.is_ascii_alphanumeric())
            .filter(|word| matches!(word.len(), 6 | 8))
            .filter_map(|word| u32::from_str_radix(&word[..6], 16).ok())
            .map(|value| [16, 8, 0].map(|shift| (value >> shift) as u8))
            .collect()
    }

    #[test]
    fn the_guest_desktop_uses_the_default_theme() {
        let palette = [
            DUSK.ground,
            DUSK.panel,
            DUSK.line,
            DUSK.text,
            DUSK.muted,
            DUSK.lamp,
            DUSK.wing,
            DUSK.warn,
            DUSK.alarm,
        ];
        for path in [
            "etc/imv_config",
            "etc/xdg/fuzzel/fuzzel.ini",
            "etc/xdg/labwc/autostart",
            "etc/xdg/waybar/style.css",
            "etc/zathurarc",
            "usr/share/gtksourceview-4/styles/mayfly.xml",
            "usr/share/mayfly/wing.svg",
            "usr/share/themes/Mayfly/gtk-3.0/gtk.css",
            "usr/share/themes/Mayfly/labwc/themerc",
        ] {
            let used = colors(&guest(path));
            assert!(!used.is_empty(), "{path}");
            for color in used {
                assert!(palette.contains(&color), "{path}: {color:02x?}");
            }
        }
    }

    #[test]
    fn the_guest_terminal_is_readable() {
        let text = guest("etc/xdg/foot/foot.ini");
        let inks: Vec<Rgb> = text
            .lines()
            .filter(|line| line.starts_with("regular") || line.starts_with("bright"))
            .filter(|line| !line.starts_with("regular0"))
            .flat_map(|line| colors(line.split_once('=').unwrap().1))
            .collect();
        assert_eq!(inks.len(), 15);
        assert!(inks.iter().all(|ink| contrast(*ink, DUSK.ground) >= 4.5));
    }

    #[test]
    fn every_text_color_is_readable_with_full_color() {
        assert!(lowest(|color| color) >= 4.5);
    }

    #[test]
    fn every_text_color_is_readable_with_256_colors() {
        let lowest = lowest(|color| nearest(color).1);
        assert!(lowest >= 4.5, "{lowest}");
    }

    #[test]
    fn standard_colors_match_the_terminal_table() {
        assert_eq!(standard(16), [0, 0, 0]);
        assert_eq!(standard(196), [255, 0, 0]);
        assert_eq!(standard(231), [255, 255, 255]);
        assert_eq!(standard(232), [8, 8, 8]);
        assert_eq!(standard(255), [238, 238, 238]);
    }

    #[test]
    fn no_color_means_no_color() {
        let theme = Theme {
            name: ThemeName::Dusk,
            depth: Depth::Plain,
        };
        for ink in [Ink::Text, Ink::Muted, Ink::Lamp, Ink::Alarm] {
            assert_eq!((theme.ink(ink).fg, theme.ink(ink).bg), (None, None));
        }
        assert_eq!(theme.ground().bg, None);
    }
}
