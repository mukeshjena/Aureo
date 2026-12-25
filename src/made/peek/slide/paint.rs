//! The colours of a slide: its theme, and what fills and frames a shape.

use super::tree::Node;

/// Names a theme has for its colours, and which of them the names used on slides stand for.
#[derive(Default)]
pub struct Theme {
    colours: Vec<(String, [f64; 3])>,
    names: Vec<(String, String)>,
    /// The fonts of headings and of text.
    pub fonts: [String; 2],
}

fn hex(text: &str) -> Option<[f64; 3]> {
    let part = |n: usize| {
        let two = text.get(n * 2..n * 2 + 2)?;
        u8::from_str_radix(two, 16).ok().map(f64::from)
    };
    Some([part(0)?, part(1)?, part(2)?])
}

/// The few colours that are called by a word in practice.
fn word(name: &str) -> Option<[f64; 3]> {
    hex(match name {
        "black" => "000000",
        "white" => "FFFFFF",
        "red" => "FF0000",
        "green" => "008000",
        "blue" => "0000FF",
        "yellow" => "FFFF00",
        "gray" | "grey" => "808080",
        _ => return None,
    })
}

/// How light it is made: its share, and what is added, on the scale of lightness.
fn lighter(rgb: [f64; 3], share: f64, more: f64) -> [f64; 3] {
    let most = rgb.iter().copied().fold(0.0, f64::max) / 255.0;
    let least = rgb.iter().copied().fold(255.0, f64::min) / 255.0;
    let was = f64::midpoint(most, least);
    let now = (was * share + more).clamp(0.0, 1.0);
    let room = |l: f64| 1.0 - (2.0 * l - 1.0).abs();
    let grow = if room(was) > 0.0 {
        room(now) / room(was)
    } else {
        0.0
    };
    rgb.map(|c| ((c / 255.0 - was) * grow + now).clamp(0.0, 1.0) * 255.0)
}

/// As much light as a part of a colour gives, from 0 to 1, and back.
fn light(part: f64) -> f64 {
    (part / 255.0).powf(2.2)
}

fn seen(light: f64) -> f64 {
    light.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0
}

/// A share of the colour, the rest being white light.
pub fn tint(rgb: [f64; 3], share: f64) -> [f64; 3] {
    rgb.map(|c| seen(light(c) * share + 1.0 - share))
}

impl Theme {
    /// From the theme and the master, which says what "text 1" is.
    pub fn read(theme: &Node, master: &Node) -> Self {
        let mut out = Self::default();
        if let Some(all) = theme.deep("clrScheme") {
            for one in &all.kids {
                let own = one.kids.first();
                let code = own.and_then(|c| c.at("lastClr").or_else(|| c.at("val")));
                out.colours
                    .extend(code.and_then(hex).map(|c| (one.name().to_string(), c)));
            }
        }
        for name in [
            "bg1", "tx1", "bg2", "tx2", "accent1", "accent2", "accent3", "accent4", "accent5",
            "accent6", "hlink", "folHlink",
        ] {
            let to = master.deep("clrMap").and_then(|m| m.at(name));
            let usual = match name {
                "bg1" => "lt1",
                "tx1" => "dk1",
                "bg2" => "lt2",
                "tx2" => "dk2",
                same => same,
            };
            out.names.push((name.into(), to.unwrap_or(usual).into()));
        }
        out.fonts = ["majorFont/latin", "minorFont/latin"].map(|p| {
            let fonts = theme.deep("fontScheme");
            let font = fonts.and_then(|f| f.get(p)).and_then(|l| l.at("typeface"));
            font.unwrap_or_default().to_string()
        });
        out
    }

    pub fn named(&self, name: &str) -> Option<[f64; 3]> {
        let to = self.names.iter().find(|(n, _)| n == name);
        let name = to.map_or(name, |(_, to)| to.as_str());
        let mut all = self.colours.iter();
        all.find(|(n, _)| n == name).map(|(_, c)| *c)
    }

    /// The colour that stands inside a node, as CSS. `own` is what a style is given to paint with.
    pub fn colour(&self, node: &Node, own: Option<&Node>) -> Option<String> {
        let one = node.kids.iter().find(|k| k.name().ends_with("Clr"))?;
        let val = one.at("val").unwrap_or_default();
        let mut rgb = match one.name() {
            "srgbClr" => hex(val)?,
            "sysClr" => one.at("lastClr").and_then(hex)?,
            "prstClr" => word(val)?,
            "schemeClr" if val == "phClr" => return self.colour(own?, None),
            "schemeClr" => self.named(val)?,
            _ => return None,
        };
        let mut clear = 1.0;
        let part = |k: &Node| k.number("val").unwrap_or(100_000.0) / 100_000.0;
        for k in &one.kids {
            match k.name() {
                "alpha" => clear = part(k),
                "lumMod" => rgb = lighter(rgb, part(k), 0.0),
                "lumOff" => rgb = lighter(rgb, 1.0, part(k)),
                "tint" => rgb = tint(rgb, part(k)),
                "shade" => rgb = rgb.map(|c| seen(light(c) * part(k))),
                _ => {}
            }
        }
        let [r, g, b] = rgb.map(f64::round);
        Some(if clear < 1.0 {
            format!("rgba({r},{g},{b},{clear:.2})")
        } else {
            format!("rgb({r},{g},{b})")
        })
    }

    /// What a shape, a cell or the paper is filled with. `Some(None)` means: with nothing.
    pub fn fill(&self, node: &Node, own: Option<&Node>) -> Option<Option<String>> {
        node.kids.iter().find_map(|k| match k.name() {
            "noFill" => Some(None),
            "solidFill" => Some(self.colour(k, own)),
            "gradFill" => Some(self.gradient(k, own)),
            _ => None,
        })
    }

    fn gradient(&self, node: &Node, own: Option<&Node>) -> Option<String> {
        let stops = node.get("gsLst")?.all("gs").filter_map(|s| {
            let at = s.number("pos").unwrap_or_default() / 1000.0;
            Some((at, self.colour(s, own)?))
        });
        let mut stops: Vec<(f64, String)> = stops.collect();
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let list: Vec<String> = stops.iter().map(|(at, c)| format!("{c} {at}%")).collect();
        let list = match list.len() {
            0 => return None,
            1 => return Some(stops.remove(0).1),
            _ => list.join(","),
        };
        if node.get("path").is_some() {
            return Some(format!("radial-gradient({list})"));
        }
        let angle = node.get("lin").and_then(|l| l.number("ang"));
        // The file counts from the right, CSS from the top.
        let angle = angle.unwrap_or_default() / 60_000.0 + 90.0;
        Some(format!("linear-gradient({angle}deg,{list})"))
    }

    /// The frame of a shape: how thick, in the units of the file, and its colour.
    pub fn line(&self, shape: &Node) -> Option<(f64, String)> {
        let own = shape.get("spPr/ln");
        let style = shape.get("style/lnRef");
        let style = style.filter(|s| s.number("idx").unwrap_or_default() > 0.0);
        let wide = own.and_then(|l| l.number("w"));
        let colour = match own.and_then(|l| self.fill(l, None)) {
            Some(said) => said?,
            None => self.colour(style?, None)?,
        };
        Some((wide.unwrap_or(12_700.0), colour))
    }
}

/// The corners of shapes that are neither boxes nor round, in percent.
pub fn corners(shape: &str) -> Option<&'static str> {
    Some(match shape {
        "triangle" | "isosTriangle" => "50% 0,100% 100%,0 100%",
        "rtTriangle" => "0 0,100% 100%,0 100%",
        "diamond" | "flowChartDecision" => "50% 0,100% 50%,50% 100%,0 50%",
        "parallelogram" => "20% 0,100% 0,80% 100%,0 100%",
        "trapezoid" => "20% 0,80% 0,100% 100%,0 100%",
        "pentagon" => "50% 0,100% 38%,82% 100%,18% 100%,0 38%",
        "hexagon" => "20% 0,80% 0,100% 50%,80% 100%,20% 100%,0 50%",
        "octagon" => "29% 0,71% 0,100% 29%,100% 71%,71% 100%,29% 100%,0 71%,0 29%",
        "chevron" => "0 0,75% 0,100% 50%,75% 100%,0 100%,25% 50%",
        "homePlate" => "0 0,80% 0,100% 50%,80% 100%,0 100%",
        "rightArrow" => "0 25%,60% 25%,60% 0,100% 50%,60% 100%,60% 75%,0 75%",
        "leftArrow" => "100% 25%,40% 25%,40% 0,0 50%,40% 100%,40% 75%,100% 75%",
        "upArrow" => "25% 100%,25% 40%,0 40%,50% 0,100% 40%,75% 40%,75% 100%",
        "downArrow" => "25% 0,25% 60%,0 60%,50% 100%,100% 60%,75% 60%,75% 0",
        "star5" => "50% 0,62% 38%,100% 38%,69% 62%,81% 100%,50% 76%,19% 100%,31% 62%,0 38%,38% 38%",
        "plus" | "mathPlus" => "35% 0,65% 0,65% 35%,100% 35%,100% 65%,65% 65%,65% 100%,35% 100%,35% 65%,0 65%,0 35%,35% 35%",
        _ => return None,
    })
}

/// Where the outline of a shape leaves room for words.
pub fn room(shape: &str) -> &'static str {
    match shape {
        "ellipse" | "donut" => ";inset:14.6%",
        "triangle" | "isosTriangle" => ";inset:50% 25% 0",
        "diamond" | "flowChartDecision" => ";inset:25%",
        "chevron" => ";inset:0 25%",
        "hexagon" | "parallelogram" | "trapezoid" => ";inset:8% 14%",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_come_from_the_theme() {
        let theme = Node::read("<a:theme><a:clrScheme><a:dk1><a:sysClr val=\"windowText\" lastClr=\"101112\"/></a:dk1><a:accent1><a:srgbClr val=\"336699\"/></a:accent1></a:clrScheme></a:theme>");
        let t = Theme::read(&theme, &Node::default());
        let of = |xml: &str| {
            let node = Node::read(xml);
            t.fill(&node, None)
        };
        let scheme = |more: &str| {
            format!("<a:solidFill><a:schemeClr val=\"accent1\">{more}</a:schemeClr></a:solidFill>")
        };
        assert_eq!(of("<a:noFill/>"), Some(None));
        assert_eq!(of("<a:x/>"), None);
        let tx = "<a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill>";
        assert_eq!(of(tx), Some(Some("rgb(16,17,18)".into())));
        assert_eq!(of(&scheme("")), Some(Some("rgb(51,102,153)".into())));
        let light = scheme("<a:lumMod val=\"40000\"/><a:lumOff val=\"60000\"/>");
        assert_eq!(of(&light), Some(Some("rgb(163,194,224)".into())));
        let clear = scheme("<a:alpha val=\"50000\"/>");
        assert_eq!(of(&clear), Some(Some("rgba(51,102,153,0.50)".into())));
        let grey = "<a:solidFill><a:srgbClr val=\"000000\"><a:tint val=\"75000\"/></a:srgbClr></a:solidFill>";
        assert_eq!(of(grey), Some(Some("rgb(136,136,136)".into())));
        let two = "<a:gradFill><a:gsLst><a:gs pos=\"100000\"><a:srgbClr val=\"000000\"/></a:gs><a:gs pos=\"0\"><a:srgbClr val=\"FFFFFF\"/></a:gs></a:gsLst><a:lin ang=\"5400000\"/></a:gradFill>";
        let want = "linear-gradient(180deg,rgb(255,255,255) 0%,rgb(0,0,0) 100%)";
        assert_eq!(of(two), Some(Some(want.into())));
    }
}
