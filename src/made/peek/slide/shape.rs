//! What stands on a slide, one thing after the other, as boxes at their places.

use std::cell::Cell;
use std::fmt::Write;

use base64::Engine;

use super::super::zip::Zip;
use super::paint::{corners, room, Theme};
use super::text::Look;
use super::tree::Node;
use super::{figures, Link};

#[derive(Clone, Copy, PartialEq)]
pub enum Layer {
    /// The master and the layout, whose places for text are empty.
    Below,
    Slide,
}

pub struct Scene<'a> {
    pub zip: &'a Zip,
    pub theme: &'a Theme,
    pub wide: f64,
    pub master: &'a Node,
    pub layout: &'a Node,
    /// Styles of text nothing else is said about.
    pub usual: &'a Node,
    pub number: usize,
    /// What is left for pictures.
    pub bytes: &'a Cell<usize>,
}

/// A place on the slide: left, top, width, height.
#[derive(Clone, Copy)]
struct Place([f64; 4]);

/// How the places in a group become places on the slide.
#[derive(Clone, Copy)]
struct Frame {
    from: Place,
    to: Place,
}

impl Place {
    fn read(xfrm: &Node, off: &str, ext: &str) -> Option<Self> {
        let (off, ext) = (xfrm.get(off)?, xfrm.get(ext)?);
        Some(Self([
            off.number("x")?,
            off.number("y")?,
            ext.number("cx")?,
            ext.number("cy")?,
        ]))
    }

    fn inside(self, frame: Option<Frame>) -> Self {
        let Some(Frame { from, to }) = frame else {
            return self;
        };
        let by = |n: usize| {
            if from.0[n] > 0.0 {
                to.0[n] / from.0[n]
            } else {
                1.0
            }
        };
        let (across, down) = (by(2), by(3));
        let [x, y, w, h] = self.0;
        Self([
            (x - from.0[0]) * across + to.0[0],
            (y - from.0[1]) * down + to.0[1],
            w * across,
            h * down,
        ])
    }
}

impl Scene<'_> {
    pub fn long(&self, units: f64) -> String {
        format!("{:.3}cqw", units / self.wide * 100.0)
    }

    fn at(&self, place: Place) -> String {
        let [x, y, w, h] = place.0.map(|n| self.long(n));
        format!("left:{x};top:{y};width:{w};height:{h}")
    }

    pub fn draw(&self, file: &Node, links: &[Link], layer: Layer) -> String {
        let mut out = String::new();
        if let Some(tree) = file.deep("spTree") {
            self.all(tree, links, None, layer, &mut out);
        }
        out
    }

    /// What the slide is painted with behind everything.
    pub fn paper(&self, file: &Node, links: &[Link]) -> Option<String> {
        let back = file.kids.first()?.get("cSld/bg")?;
        if let Some(own) = back.get("bgPr") {
            if let Some(blip) = own.get("blipFill/blip") {
                let src = self.picture(blip, links)?;
                return Some(format!("background:url({src}) center/cover"));
            }
            return Some(format!("background:{}", self.theme.fill(own, None)??));
        }
        Some(format!(
            "background:{}",
            self.theme.colour(back.get("bgRef")?, None)?
        ))
    }

    fn all(
        &self,
        tree: &Node,
        links: &[Link],
        frame: Option<Frame>,
        layer: Layer,
        out: &mut String,
    ) {
        for node in &tree.kids {
            match node.name() {
                "sp" => self.shape(node, frame, layer, out),
                "cxnSp" => self.line(node, frame, out),
                "pic" => self.pic(node, links, frame, out),
                "graphicFrame" => self.graphic(node, links, frame, out),
                "grpSp" => {
                    let xfrm = node.get("grpSpPr/xfrm");
                    let read = |a, b| xfrm.and_then(|x| Place::read(x, a, b));
                    let inner = read("chOff", "chExt").zip(read("off", "ext"));
                    let inner = inner.map(|(from, to)| Frame {
                        from,
                        to: to.inside(frame),
                    });
                    self.all(node, links, inner.or(frame), layer, out);
                }
                "AlternateContent" => {
                    let kid = node.get("Fallback").filter(|f| !f.kids.is_empty());
                    if let Some(kid) = kid.or_else(|| node.get("Choice")) {
                        self.all(kid, links, frame, layer, out);
                    }
                }
                _ => {}
            }
        }
    }

    /// The same place for text on the layout or the master.
    fn origin<'b>(file: &'b Node, mark: &Node, master: bool) -> Option<&'b Node> {
        let kind = mark.at("type").unwrap_or("body");
        let kind = match kind {
            "ctrTitle" if master => "title",
            "subTitle" | "obj" if master => "body",
            same => same,
        };
        let marked = |n: &'b Node| Some((n, n.get("nvSpPr/nvPr/ph")?));
        let all = || {
            file.deep("spTree")
                .into_iter()
                .flat_map(|t| t.all("sp"))
                .filter_map(marked)
        };
        let same = all()
            .find(|(_, m)| !master && mark.at("idx").is_some() && m.at("idx") == mark.at("idx"));
        let found = same.or_else(|| all().find(|(_, m)| m.at("type").unwrap_or("body") == kind));
        found.map(|(n, _)| n)
    }

    fn shape(&self, node: &Node, frame: Option<Frame>, layer: Layer, out: &mut String) {
        let mark = node.get("nvSpPr/nvPr/ph");
        if mark.is_some() && layer == Layer::Below {
            return;
        }
        let mut chain = vec![node];
        if let Some(mark) = mark {
            chain.extend(Self::origin(self.layout, mark, false));
            chain.extend(Self::origin(self.master, mark, true));
        }
        let Some(xfrm) = chain.iter().find_map(|n| n.get("spPr/xfrm")) else {
            return;
        };
        let Some(place) = Place::read(xfrm, "off", "ext").map(|p| p.inside(frame)) else {
            return;
        };
        let geometry = node.get("spPr/prstGeom").and_then(|g| g.at("prst"));
        if geometry.is_some_and(|g| g == "line" || g.contains("Connector")) {
            return self.line(node, frame, out);
        }
        let turn = xfrm.number("rot").unwrap_or_default() / 60_000.0;
        let turn = if turn == 0.0 {
            String::new()
        } else {
            format!(";transform:rotate({turn}deg)")
        };
        let _ = write!(out, "<div style=\"{}{turn}\">", self.at(place));
        self.body(&chain, geometry.unwrap_or("rect"), place, out);
        self.words(&chain, mark, out);
        out.push_str("</div>");
    }

    /// What a shape is filled and framed with.
    fn body(&self, chain: &[&Node], geometry: &str, place: Place, out: &mut String) {
        let node = chain[0];
        let style = node.get("style/fillRef");
        let style = style.filter(|s| s.number("idx").unwrap_or_default() > 0.0);
        let said = chain
            .iter()
            .find_map(|n| self.theme.fill(n.get("spPr")?, style));
        let fill = said.unwrap_or_else(|| self.theme.colour(style?, None));
        let line = chain.iter().find_map(|n| self.theme.line(n));
        if fill.is_none() && line.is_none() {
            return;
        }
        if let Some(own) = node.get("spPr/custGeom") {
            return self.drawn(own, fill, line, out);
        }
        let mut css = fill.map(|f| format!("background:{f};")).unwrap_or_default();
        if let Some((thick, colour)) = line {
            let _ = write!(css, "border:max(1px,{}) solid {colour};", self.long(thick));
        }
        if let Some(points) = corners(geometry) {
            let _ = write!(css, "clip-path:polygon({points});");
        }
        let [_, _, w, h] = place.0;
        let own = node
            .get("spPr/prstGeom/avLst/gd")
            .and_then(|g| g.at("fmla"));
        let own = own.and_then(|f| f.strip_prefix("val ")?.parse::<f64>().ok());
        let bend = self.long(w.min(h) * own.unwrap_or(16_667.0).clamp(0.0, 50_000.0) / 100_000.0);
        match geometry {
            "roundRect" | "flowChartAlternateProcess" | "wedgeRoundRectCallout" => {
                let _ = write!(css, "border-radius:{bend};");
            }
            "round2SameRect" => {
                let _ = write!(css, "border-radius:{bend} {bend} 0 0;");
            }
            "ellipse" | "donut" | "flowChartConnector" | "pie" => {
                css.push_str("border-radius:50%;")
            }
            "flowChartTerminator" => css.push_str("border-radius:999px;"),
            _ => {}
        }
        if node.get("spPr/effectLst/outerShdw").is_some() {
            css.push_str("box-shadow:0 .25cqw 1cqw rgba(0,0,0,.2);");
        }
        let _ = write!(out, "<i style=\"{css}\"></i>");
    }

    /// A shape with an outline of its own.
    fn drawn(
        &self,
        own: &Node,
        fill: Option<String>,
        line: Option<(f64, String)>,
        out: &mut String,
    ) {
        for path in own.get("pathLst").into_iter().flat_map(|l| l.all("path")) {
            let mut d = String::new();
            for step in &path.kids {
                let sign = match step.name() {
                    "moveTo" => "M",
                    "lnTo" => "L",
                    "cubicBezTo" => "C",
                    "quadBezTo" => "Q",
                    "close" => "Z",
                    _ => continue,
                };
                d.push_str(sign);
                for pt in step.all("pt") {
                    let at = |n| pt.number(n).unwrap_or_default();
                    let _ = write!(d, "{} {} ", at("x"), at("y"));
                }
            }
            let side = |n| path.number(n).unwrap_or(1.0).max(1.0);
            let fill = fill
                .as_deref()
                .filter(|f| !f.contains("gradient"))
                .unwrap_or("none");
            let (thick, colour) = line.clone().unwrap_or((0.0, "none".into()));
            let _ = write!(out, "<svg viewBox=\"0 0 {} {}\" preserveAspectRatio=\"none\"><path d=\"{d}\" fill=\"{fill}\" stroke=\"{colour}\" vector-effect=\"non-scaling-stroke\" stroke-width=\"{}\"/></svg>", side("w"), side("h"), self.long(thick));
        }
    }

    fn words(&self, chain: &[&Node], mark: Option<&Node>, out: &mut String) {
        let Some(body) = chain[0].get("txBody") else {
            return;
        };
        let written = |p: &Node| p.deep("t").is_some_and(|t| !t.text.is_empty());
        if !body.all("p").any(written) {
            return;
        }
        let kind = mark.map(|m| m.at("type").unwrap_or("body"));
        let title = matches!(kind, Some("title" | "ctrTitle"));
        let mut levels: Vec<&Node> = chain
            .iter()
            .filter_map(|n| n.get("txBody/lstStyle"))
            .collect();
        let style = match kind {
            Some("title" | "ctrTitle") => "titleStyle",
            Some("body" | "subTitle" | "obj") => "bodyStyle",
            _ => "otherStyle",
        };
        levels.extend(self.master.deep("txStyles").and_then(|t| t.get(style)));
        levels.push(self.usual);
        let said = chain[0].get("style/fontRef");
        let look = Look {
            theme: self.theme,
            levels,
            wide: self.wide,
            colour: said.and_then(|s| self.theme.colour(s, None)),
            bold: false,
            title,
            number: self.number,
        };
        let boxes: Vec<&Node> = chain
            .iter()
            .filter_map(|n| n.get("txBody/bodyPr"))
            .collect();
        let at = |name: &str| boxes.iter().find_map(|b| b.at(name));
        let edge = |name, usual| self.long(at(name).and_then(|v| v.parse().ok()).unwrap_or(usual));
        let mut css = format!(
            "padding:{} {} {} {}",
            edge("tIns", 45_720.0),
            edge("rIns", 91_440.0),
            edge("bIns", 45_720.0),
            edge("lIns", 91_440.0)
        );
        let shape = chain[0].get("spPr/prstGeom").and_then(|g| g.at("prst"));
        css += room(shape.unwrap_or_default());
        match at("anchor") {
            Some("ctr") => css += ";justify-content:center",
            Some("b") => css += ";justify-content:flex-end",
            _ => {}
        }
        if at("wrap") == Some("none") {
            css += ";white-space:nowrap";
        }
        let _ = write!(
            out,
            "<div class=\"slide-text\" style=\"{css}\">{}</div>",
            look.paragraphs(body)
        );
    }

    fn line(&self, node: &Node, frame: Option<Frame>, out: &mut String) {
        let Some(xfrm) = node.get("spPr/xfrm") else {
            return;
        };
        let Some(place) = Place::read(xfrm, "off", "ext") else {
            return;
        };
        let Some((thick, colour)) = self.theme.line(node) else {
            return;
        };
        let [x, y, w, h] = place.inside(frame).0;
        let turned = |name| xfrm.is_on(name) == Some(true);
        let (from, to) = if turned("flipH") {
            (x + w, x)
        } else {
            (x, x + w)
        };
        let (top, end) = if turned("flipV") {
            (y + h, y)
        } else {
            (y, y + h)
        };
        let shape = node.get("spPr/prstGeom").and_then(|g| g.at("prst"));
        let middle = f64::midpoint(from, to);
        let points = match shape {
            Some(s) if s.starts_with("bentConnector") && w > 0.0 && h > 0.0 => {
                vec![(from, top), (middle, top), (middle, end), (to, end)]
            }
            _ => vec![(from, top), (to, end)],
        };
        let dots = node.get("spPr/ln/prstDash").and_then(|d| d.at("val"));
        let dots = dots.is_some_and(|d| d != "solid");
        let thick = thick.max(self.wide / 1400.0);
        for two in points.windows(2) {
            let ((x, y), (a, b)) = (two[0], two[1]);
            let angle = (b - y).atan2(a - x).to_degrees();
            let paint = if dots {
                format!(
                    "repeating-linear-gradient(90deg,{colour} 0 .6cqw,transparent .6cqw 1.1cqw)"
                )
            } else {
                colour.clone()
            };
            let place = self.at(Place([x, y - thick / 2.0, (a - x).hypot(b - y), thick]));
            let _ = write!(out, "<div style=\"{place};background:{paint};transform-origin:0 50%;transform:rotate({angle:.2}deg)\"></div>");
        }
        let ends = [
            ("headEnd", 0, 1),
            ("tailEnd", points.len() - 1, points.len() - 2),
        ];
        for (name, at, before) in ends {
            let end = node.get("spPr/ln").and_then(|l| l.get(name));
            if end.and_then(|e| e.at("type")).is_none_or(|t| t == "none") {
                continue;
            }
            let ((x, y), (a, b)) = (points[at], points[before]);
            let angle = (y - b).atan2(x - a).to_degrees();
            let size = (thick * 4.0).max(self.wide / 110.0);
            let place = self.at(Place([x - size, y - size / 2.0, size, size]));
            let _ = write!(out, "<div style=\"{place};background:{colour};clip-path:polygon(0 0,100% 50%,0 100%);transform-origin:100% 50%;transform:rotate({angle:.2}deg)\"></div>");
        }
    }

    /// A picture of the file as an address that holds it.
    fn picture(&self, blip: &Node, links: &[Link]) -> Option<String> {
        let id = blip.at("r:embed")?;
        let file = &links.iter().find(|l| l.id == id)?.to;
        let kind = match file.rsplit('.').next()?.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpeg",
            "gif" => "gif",
            "webp" => "webp",
            "svg" => "svg+xml",
            _ => return None,
        };
        let bytes = self.zip.bytes(file)?;
        self.bytes.set(self.bytes.get().checked_sub(bytes.len())?);
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        Some(format!("data:image/{kind};base64,{data}"))
    }

    fn pic(&self, node: &Node, links: &[Link], frame: Option<Frame>, out: &mut String) {
        let place = node
            .get("spPr/xfrm")
            .and_then(|x| Place::read(x, "off", "ext"));
        let src = node
            .get("blipFill/blip")
            .and_then(|b| self.picture(b, links));
        let (Some(place), Some(src)) = (place, src) else {
            return;
        };
        let place = place.inside(frame);
        let shape = node.get("spPr/prstGeom").and_then(|g| g.at("prst"));
        let round = match shape {
            Some("ellipse") => ";border-radius:50%".to_string(),
            Some("roundRect") => format!(
                ";border-radius:{}",
                self.long(place.0[2].min(place.0[3]) / 8.0)
            ),
            _ => String::new(),
        };
        let cut = node.get("blipFill/srcRect");
        let [l, t, r, b] = ["l", "t", "r", "b"].map(|n| {
            let cut = cut.and_then(|c| c.number(n)).unwrap_or_default();
            (cut / 100_000.0).clamp(-0.9, 0.9)
        });
        let (w, h) = ((1.0 - l - r).max(0.05), (1.0 - t - b).max(0.05));
        let _ = write!(
            out,
            "<div style=\"{};overflow:hidden{round}\"><img alt=\"\" src=\"{src}\" style=\"left:{:.2}%;top:{:.2}%;width:{:.2}%;height:{:.2}%\"></div>",
            self.at(place), -l / w * 100.0, -t / h * 100.0, 100.0 / w, 100.0 / h
        );
    }

    fn graphic(&self, node: &Node, links: &[Link], frame: Option<Frame>, out: &mut String) {
        let Some(data) = node.get("graphic/graphicData") else {
            return;
        };
        let Some(place) = node.get("xfrm").and_then(|x| Place::read(x, "off", "ext")) else {
            return;
        };
        let place = place.inside(frame);
        if let Some(table) = data.get("tbl") {
            let _ = write!(out, "<div style=\"{}\">", self.at(place));
            self.table(table, out);
            out.push_str("</div>");
        } else if let Some(id) = data.get("chart").and_then(|c| c.at("r:id")) {
            let file = links.iter().find(|l| l.id == id);
            let xml = file.and_then(|l| self.zip.read(&l.to));
            let ratio = place.0[3] / place.0[2].max(1.0);
            let drawing = xml.and_then(|x| figures::draw(&Node::read(&x), self.theme, ratio));
            if let Some(svg) = drawing {
                let _ = write!(
                    out,
                    "<div class=\"slide-chart\" style=\"{}\">{svg}</div>",
                    self.at(place)
                );
            }
        }
    }
}
