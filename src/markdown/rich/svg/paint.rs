//! Puts a drawing into the colours of a theme.
//!
//! - `currentColor` and everything without a colour become the ink of the theme.
//! - The names of the palette, as a colour (`fill="teal"`) or as a class (`class="teal"`), become
//!   its shades: a box gets the quiet fill, its edge the line, words the shade that can be read.
//! - Fixed colours stay, but what was chosen for a white page is turned for a dark one.

use super::super::palette::{
    contrast, hex, known, light, rgb, shade, with_light, Shade, Theme, NAMES,
};
use super::read::{El, Node};

/// Whether a colour is for words, the inside of a shape, or a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Words,
    Inside,
    Line,
}

/// What a part takes over from the parts around it.
#[derive(Clone, Copy)]
struct Around {
    /// The palette colour of a group.
    color: Option<&'static str>,
    /// Inside an arrow head, where fills are lines too.
    head: bool,
    bold: bool,
    /// A line colour is set further out.
    lined: bool,
}

pub struct Painter {
    theme: Theme,
    /// The drawing was made for a dark page.
    night: bool,
    /// The drawing's own styles use the palette's names for something else.
    own_classes: bool,
}

const SHAPES: [&str; 7] = [
    "rect", "circle", "ellipse", "line", "polyline", "polygon", "path",
];

impl Painter {
    pub fn new(theme: Theme, night: bool, root: &El) -> Self {
        let mut own_classes = false;
        each(root, &mut |e| {
            own_classes |= e.name == "style" && {
                let css = e.words();
                NAMES.iter().any(|n| css.contains(&format!(".{n}")))
            };
        });
        Self {
            theme,
            night,
            own_classes,
        }
    }

    pub fn paint(&self, root: &mut El) {
        let around = Around {
            color: None,
            head: false,
            bold: false,
            lined: false,
        };
        self.part(root, around);
        root.set("color", self.theme.ink());
        if root.get("fill").is_none() {
            root.set("fill", "currentColor");
        }
    }

    fn part(&self, el: &mut El, mut around: Around) {
        if el.name == "style" {
            for k in &mut el.kids {
                if let Node::Text(css) = k {
                    *css = self.sheet(css);
                }
            }
            return;
        }
        around.head |= el.name == "marker";
        let own = |el: &El, a: &str| {
            let styled = el.get("style").unwrap_or_default().replace(' ', "");
            el.get(a).is_some()
                || styled.starts_with(&format!("{a}:"))
                || styled.contains(&format!(";{a}:"))
        };
        around.lined |= own(el, "stroke");
        // Letters drawn with a line around them look smeared. A halo says so itself.
        if el.name == "text" && around.lined && !own(el, "paint-order") {
            let style = el.get("style").map(|s| s.trim_end_matches(';').to_string());
            let style = style.filter(|s| !s.is_empty()).map(|s| s + ";");
            el.set("style", style.unwrap_or_default() + "stroke:none");
            around.lined = false;
        }
        let words = matches!(el.name.as_str(), "text" | "tspan" | "textPath");
        if let Some(w) = el.get("font-weight") {
            around.bold = w.starts_with("bold") || w.parse::<u32>().is_ok_and(|w| w >= 500);
        }
        if !self.own_classes {
            let class = el.get("class").unwrap_or_default();
            if let Some(name) = class.split_whitespace().find_map(known) {
                around.color = Some(name);
            }
        }
        let faint = ["fill-opacity", "opacity"]
            .iter()
            .any(|a| el.num(a).is_some_and(|o| o < 0.6));
        let dot = el.name == "circle" && el.num("r").is_some_and(|r| r <= 6.0);
        let solid = faint || dot || around.head;
        if let Some(s) = around.color.and_then(|n| shade(n, self.theme)) {
            self.dress(el, s, words, solid, around.bold);
        }
        let inside = if words { Role::Words } else { Role::Inside };
        for (attr, role) in [
            ("fill", inside),
            ("stroke", Role::Line),
            ("stop-color", Role::Inside),
            ("flood-color", Role::Inside),
            ("color", Role::Words),
        ] {
            if let Some(new) = el
                .get(attr)
                .and_then(|v| self.color(v, role, solid, around.bold))
            {
                el.set(attr, new);
            }
        }
        if let Some(css) = el.get("style") {
            let css = self.rules(css, inside, solid, around.bold);
            el.set("style", css);
        }
        for k in &mut el.kids {
            if let Node::El(e) = k {
                self.part(e, around);
            }
        }
    }

    /// Gives a part of a coloured group its shades, where it has no colour of its own.
    fn dress(&self, el: &mut El, s: Shade, words: bool, solid: bool, bold: bool) {
        let styled = el.get("style").unwrap_or_default().to_string();
        let free = |el: &El, a: &str| el.get(a).is_none() && !styled.contains(&format!("{a}:"));
        if words {
            if free(el, "fill") {
                el.set("fill", if bold { s.title } else { s.words });
            }
            return;
        }
        if !SHAPES.contains(&el.name.as_str()) {
            return;
        }
        let open =
            matches!(el.name.as_str(), "line" | "polyline") || el.get("fill") == Some("none");
        if free(el, "fill") {
            let fill = match (open, solid) {
                (true, _) => "none",
                (_, true) => s.line,
                _ => s.fill,
            };
            el.set("fill", fill);
        }
        if free(el, "stroke") && !(solid && !open) {
            el.set("stroke", s.line);
        }
    }

    /// The colour to use for a written one; `None` leaves it as it is.
    fn color(&self, value: &str, role: Role, solid: bool, bold: bool) -> Option<String> {
        if let Some(s) = known(value).and_then(|n| shade(n, self.theme)) {
            let c = match role {
                Role::Words if bold => s.title,
                Role::Words => s.words,
                Role::Line => s.line,
                Role::Inside if solid => s.pure,
                Role::Inside => s.fill,
            };
            return Some(c.to_string());
        }
        let (r, g, b, a) = rgb(value)?;
        let was = (r, g, b);
        let l = light(was);
        let (now, page) = (self.theme, self.theme.page());
        // What can already be seen on the page keeps its colour.
        let least = if role == Role::Words { 4.5 } else { 3.0 };
        let lost = contrast(was, page) < least;
        let turned = match (now, self.night, role) {
            // Pale boxes become deep ones, dark words and lines become light.
            (Theme::Dark, false, Role::Inside) if l > 0.72 && !solid => (1.0 - l).max(0.16),
            (Theme::Dark, false, Role::Words | Role::Line) if l < 0.4 && lost => 1.0 - l,
            (Theme::Light, true, Role::Inside) if l < 0.3 && !solid => (1.0 - l).min(0.95),
            (Theme::Light, true, Role::Words | Role::Line) if l > 0.6 && lost => 1.0 - l,
            _ => l,
        };
        let mut new = with_light(was, turned);
        // Middle tones are fine for shapes, but words must stand out from the page.
        if role == Role::Words && (0.12..0.88).contains(&turned) {
            let step = if now == Theme::Dark { 0.05 } else { -0.05 };
            let mut l = turned;
            while contrast(new, page) < 4.5 && (0.05..0.95).contains(&l) {
                l += step;
                new = with_light(was, l);
            }
        }
        if new == was {
            return None;
        }
        Some(if a < 1.0 {
            format!("rgba({},{},{},{a})", new.0, new.1, new.2)
        } else {
            hex(new)
        })
    }

    /// `a: b; c: d` with its colours changed.
    fn rules(&self, css: &str, inside: Role, solid: bool, bold: bool) -> String {
        css.split(';')
            .map(|rule| {
                let Some((name, value)) = rule.split_once(':') else {
                    return rule.to_string();
                };
                let role = match name.trim() {
                    "fill" | "stop-color" => inside,
                    "stroke" => Role::Line,
                    "color" => Role::Words,
                    _ => return rule.to_string(),
                };
                match self.color(value, role, solid, bold) {
                    Some(new) => format!("{name}:{new}"),
                    None => rule.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(";")
    }

    /// A style sheet with its colours changed. What a rule is for is seen by its name or by
    /// whether it speaks about letters.
    fn sheet(&self, css: &str) -> String {
        let mut out = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(open) = rest.find('{') {
            let Some(end) = rest[open..].find('}').map(|e| open + e) else {
                break;
            };
            let (picks, rules) = (&rest[..open], &rest[open + 1..end]);
            let words = rules.contains("font")
                || ["text", "title", "label"].iter().any(|w| picks.contains(w));
            let role = if words { Role::Words } else { Role::Inside };
            out.push_str(picks);
            out.push('{');
            out.push_str(&self.rules(rules, role, false, false));
            out.push('}');
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        out
    }
}

/// Does something with every part.
pub fn each(el: &El, work: &mut impl FnMut(&El)) {
    work(el);
    for e in el.els() {
        each(e, work);
    }
}

#[cfg(test)]
mod tests {
    use super::super::read::{read, write};
    use super::*;

    fn painted(source: &str, theme: Theme) -> String {
        let mut root = read(source).expect("drawing");
        Painter::new(theme, false, &root).paint(&mut root);
        let mut out = String::new();
        write(&root, &mut out);
        out
    }

    #[test]
    fn letters_have_no_line_around_them() {
        let s = "<svg><g stroke=\"teal\"><line x2=\"9\"/><text>A</text></g><text stroke=\"red\" style=\"font-size:9px\">B</text>\
<text stroke=\"white\" paint-order=\"stroke\">C</text><text>D</text></svg>";
        let got = painted(s, Theme::Dark);
        assert!(got.contains("<text style=\"stroke:none\">A<"), "{got}");
        assert!(got.contains("font-size:9px;stroke:none\">B<"), "{got}");
        assert!(
            !got.contains("stroke:none\">C<") && got.contains("<text>D<"),
            "{got}"
        );
    }

    #[test]
    fn palette_names_work_as_class_and_as_colour() {
        let s = "<svg><g class=\"teal\"><rect width=\"9\"/><text font-weight=\"600\">T</text><text>w</text></g>\
<line stroke=\"purple\"/><circle r=\"3\" class=\"red\"/></svg>";
        let dark = painted(s, Theme::Dark);
        assert!(dark.contains("<rect width=\"9\" fill=\"#085041\" stroke=\"#5dcaa5\"/>"));
        assert!(dark.contains("fill=\"#9fe1cb\">T<") && dark.contains("fill=\"#5dcaa5\">w<"));
        assert!(dark.contains("<line stroke=\"#afa9ec\"/>"));
        assert!(dark.contains("<circle r=\"3\" class=\"red\" fill=\"#f09595\"/>"));
        assert!(painted(s, Theme::Light).contains("fill=\"#e1f5ee\" stroke=\"#0f6e56\""));
    }

    #[test]
    fn colours_for_a_white_page_are_turned_for_a_dark_one() {
        let s = "<svg><rect fill=\"#f0fdfa\" stroke=\"#0d9488\"/><text fill=\"#111827\">a</text>\
<text fill=\"#fff\">b</text><rect fill=\"#16a34a\" fill-opacity=\".12\"/></svg>";
        let dark = painted(s, Theme::Dark);
        assert!(!dark.contains("#f0fdfa") && !dark.contains("#111827"));
        for kept in ["#0d9488", "\"#ffffff\"", "#fff", "#16a34a"] {
            assert!(
                kept == "\"#ffffff\"" || dark.contains(kept),
                "{kept}: {dark}"
            );
        }
        let light = painted(s, Theme::Light);
        assert!(light.contains("#f0fdfa") && light.contains("#111827"));
    }

    #[test]
    fn styles_are_painted_too() {
        let s = "<svg><style>.t{font-size:12px;fill:#222}.b{fill:#fff;stroke:teal}</style>\
<rect class=\"b\" style=\"fill:purple;rx:4\"/></svg>";
        let dark = painted(s, Theme::Dark);
        assert!(dark.contains("fill:#dddddd") && dark.contains("stroke:#5dcaa5"));
        assert!(dark.contains("fill:#3c3489;rx:4") && !dark.contains("fill:#fff;"));
        assert!(dark.contains("color=\"#ececec\" fill=\"currentColor\""));
    }

    #[test]
    fn words_can_always_be_read() {
        let dark = painted("<svg><text fill=\"#7f1d1d\">x</text></svg>", Theme::Dark);
        let at = dark.find("fill=\"#").expect("fill") + 6;
        let (r, g, b, _) = rgb(&dark[at..at + 7]).expect("colour");
        assert!(contrast((r, g, b), Theme::Dark.page()) >= 4.5);
    }
}
