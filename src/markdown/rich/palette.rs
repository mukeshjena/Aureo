//! The colours of drawings: seven names, each with a shade for boxes, lines, titles and words in
//! both themes. Drawings, our own diagrams and examples all use the same ones.

/// Which theme a drawing is made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub const BOTH: [Self; 2] = [Self::Light, Self::Dark];

    /// Words and lines without a colour of their own.
    pub fn ink(self) -> &'static str {
        match self {
            Self::Light => "#0d0d0d",
            Self::Dark => "#ececec",
        }
    }

    /// Arrows between boxes.
    pub fn arrow(self) -> &'static str {
        match self {
            Self::Light => "#7a7a76",
            Self::Dark => "#96968f",
        }
    }

    /// Words beside arrows.
    pub fn quiet(self) -> &'static str {
        match self {
            Self::Light => "#5c5c59",
            Self::Dark => "#b9b9b4",
        }
    }

    /// The page a drawing stands on.
    pub fn page(self) -> (u8, u8, u8) {
        match self {
            Self::Light => (255, 255, 255),
            Self::Dark => (0, 0, 0),
        }
    }
}

/// One colour in one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shade {
    /// The inside of a box.
    pub fill: &'static str,
    /// Its edge, and any line.
    pub line: &'static str,
    /// The title in a box.
    pub title: &'static str,
    /// Smaller words.
    pub words: &'static str,
    /// The pure colour, for see-through fills, dots and bars.
    pub pure: &'static str,
}

/// The names a model can use. The order is also the one charts take their colours in.
pub const NAMES: [&str; 7] = ["teal", "purple", "blue", "amber", "red", "green", "grey"];

/// The palette's own name for a colour word, if it stands for one.
pub fn known(word: &str) -> Option<&'static str> {
    let word = word.trim().to_ascii_lowercase();
    let word = match word.as_str() {
        "gray" | "slate" => "grey",
        "orange" | "yellow" => "amber",
        "violet" | "indigo" => "purple",
        "cyan" => "teal",
        "pink" => "red",
        other => other,
    };
    NAMES.into_iter().find(|n| *n == word)
}

/// A colour of the palette in a theme.
pub fn shade(name: &str, theme: Theme) -> Option<Shade> {
    // From pale to deep: box in light, title in dark, line in dark, pure, line in light, box in dark.
    let [p50, p100, p200, p400, p600, p800] = match known(name)? {
        "teal" => [
            "#e1f5ee", "#9fe1cb", "#5dcaa5", "#1d9e75", "#0f6e56", "#085041",
        ],
        "purple" => [
            "#eeedfe", "#cecbf6", "#afa9ec", "#7f77dd", "#534ab7", "#3c3489",
        ],
        "blue" => [
            "#e6f1fb", "#b5d4f4", "#85b7eb", "#378add", "#185fa5", "#0c447c",
        ],
        "amber" => [
            "#faeeda", "#fac775", "#ef9f27", "#ba7517", "#854f0b", "#633806",
        ],
        "red" => [
            "#fcebeb", "#f7c1c1", "#f09595", "#e24b4a", "#a32d2d", "#791f1f",
        ],
        "green" => [
            "#eaf3de", "#c0dd97", "#97c459", "#639922", "#3b6d11", "#27500a",
        ],
        _ => [
            "#f1efe8", "#d3d1c7", "#b4b2a9", "#888780", "#5f5e5a", "#444441",
        ],
    };
    Some(match theme {
        Theme::Light => Shade {
            fill: p50,
            line: p600,
            title: p800,
            words: p600,
            pure: p400,
        },
        Theme::Dark => Shade {
            fill: p800,
            line: p200,
            title: p100,
            words: p200,
            pure: p400,
        },
    })
}

/// The palette as CSS variables: `--teal` for lines and words, `--teal-bg` for boxes, `--teal-fg`
/// for titles in them.
pub fn variables(theme: Theme) -> String {
    NAMES
        .iter()
        .filter_map(|n| Some((n, shade(n, theme)?)))
        .map(|(n, s)| format!("--{n}:{};--{n}-bg:{};--{n}-fg:{};", s.line, s.fill, s.title))
        .collect()
}

/// Red, green and blue of a written colour, and how solid it is. Unknown ways of writing are `None`.
pub fn rgb(text: &str) -> Option<(u8, u8, u8, f64)> {
    let t = text.trim().to_ascii_lowercase();
    let named = match t.as_str() {
        "white" => "#ffffff",
        "black" => "#000000",
        "whitesmoke" | "ghostwhite" | "snow" => "#f8f8f8",
        "lightgray" | "lightgrey" | "silver" => "#cccccc",
        "darkgray" | "darkgrey" => "#a0a0a0",
        "lightblue" | "aliceblue" | "azure" => "#dbeafe",
        "lightgreen" | "honeydew" | "mintcream" => "#dcfce7",
        "lightyellow" | "ivory" | "beige" => "#fef9c3",
        "mistyrose" | "lavenderblush" => "#fee2e2",
        "lavender" => "#e0e7ff",
        "navy" | "darkblue" => "#1e3a8a",
        "darkgreen" => "#14532d",
        "darkred" | "maroon" => "#7f1d1d",
        other => other,
    };
    if let Some(hex) = named.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let two = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        let one = |i: usize| u8::from_str_radix(&hex[i..=i], 16).ok().map(|v| v * 17);
        return match hex.len() {
            3 => Some((one(0)?, one(1)?, one(2)?, 1.0)),
            4 => Some((one(0)?, one(1)?, one(2)?, f64::from(one(3)?) / 255.0)),
            6 => Some((two(0)?, two(2)?, two(4)?, 1.0)),
            8 => Some((two(0)?, two(2)?, two(4)?, f64::from(two(6)?) / 255.0)),
            _ => None,
        };
    }
    let inner = named
        .strip_prefix("rgba(")
        .or_else(|| named.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let mut parts = inner
        .split([',', ' ', '/'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| match p.strip_suffix('%') {
            Some(p) => p.parse::<f64>().ok().map(|v| v / 100.0),
            None => p.parse::<f64>().ok(),
        });
    // Casting cuts values that are out of range.
    let mut channel = || parts.next().flatten().map(|v| v as u8);
    let (r, g, b) = (channel()?, channel()?, channel()?);
    Some((r, g, b, parts.next().flatten().unwrap_or(1.0)))
}

/// How light a colour looks, from 0 to 1.
pub fn light((r, g, b): (u8, u8, u8)) -> f64 {
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    f64::from(u16::from(high) + u16::from(low)) / 510.0
}

/// The same hue with another lightness. A pale colour keeps its hue when it gets deep, while what
/// is nearly grey stays grey.
pub fn with_light((r, g, b): (u8, u8, u8), l: f64) -> (u8, u8, u8) {
    let now = light((r, g, b));
    if (now - l).abs() < 1e-6 {
        return (r, g, b);
    }
    let parts = [r, g, b].map(|c| f64::from(c) / 255.0 - now);
    let chroma = 2.0 * parts.iter().fold(0.0, |m: f64, p| m.max(p.abs()));
    let most = |l: f64| 1.0 - (2.0 * l - 1.0).abs();
    let strong = (chroma / 0.08).min(1.0);
    // How much of the possible colour there may be at that lightness.
    let grow = if most(now) > 0.0 {
        most(l) / most(now) * strong
    } else {
        0.0
    };
    let [r, g, b] = parts.map(|p| ((l + p * grow).clamp(0.0, 1.0) * 255.0).round() as u8);
    (r, g, b)
}

/// The contrast of two colours as the accessibility rules measure it, from 1 to 21.
pub fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let lum = |(r, g, b): (u8, u8, u8)| {
        let part = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b)
    };
    let (a, b) = (lum(a), lum(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

pub fn hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_can_be_read_in_both_themes() {
        for theme in Theme::BOTH {
            for name in NAMES {
                let s = shade(name, theme).expect("known");
                let c = |t: &str| rgb(t).map(|(r, g, b, _)| (r, g, b)).expect("colour");
                assert!(contrast(c(s.title), c(s.fill)) >= 4.5, "{name} {theme:?}");
                assert!(contrast(c(s.words), c(s.fill)) >= 4.5, "{name} {theme:?}");
                assert!(
                    contrast(c(s.words), theme.page()) >= 4.5,
                    "{name} {theme:?}"
                );
            }
        }
    }

    #[test]
    fn colours_are_read_in_every_usual_way() {
        assert_eq!(rgb("#fff"), Some((255, 255, 255, 1.0)));
        assert_eq!(rgb("rgb(13, 148, 136)"), Some((13, 148, 136, 1.0)));
        assert_eq!(rgb("rgba(0,0,0,.5)"), Some((0, 0, 0, 0.5)));
        assert_eq!(rgb("url(#g)"), None);
        assert_eq!(rgb("#ggg"), None);
        assert_eq!((known("Gray"), known("chartreuse")), (Some("grey"), None));
    }

    #[test]
    fn lightness_can_be_changed_without_the_hue() {
        assert_eq!(with_light((0, 0, 0), 1.0), (255, 255, 255));
        let (r, g, b) = with_light((220, 38, 38), 0.7);
        assert!(r > g && g == b);
        assert!((light((r, g, b)) - 0.7).abs() < 0.02);
        let (r, _, b) = with_light((224, 242, 254), 0.14);
        assert!(b > r + 40, "a pale blue becomes a deep one");
        let (r, _, b) = with_light((255, 255, 253), 0.14);
        assert!(r.abs_diff(b) < 12, "nearly white becomes nearly black");
    }
}
