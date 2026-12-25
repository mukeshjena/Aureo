//! Slides as they look: every shape, picture, table and chart in its place, with the colours and
//! sizes of the file. It is drawn as HTML whose lengths are shares of the slide's width, so the
//! same drawing serves as a small card and as a page.

mod figures;
mod paint;
mod shape;
mod text;
mod tree;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use super::office;
use super::zip::Zip;
use super::Room;
use paint::Theme;
use shape::{Layer, Scene};
use tree::Node;

/// Bytes of pictures in all slides together that are shown.
const PICTURES: usize = 14 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Slide {
    pub html: String,
    /// What is written on it, for those who do not see it.
    pub words: String,
}

/// What a file of the archive points to: a name of its own, the kind, and the file.
struct Link {
    id: String,
    kind: String,
    to: String,
}

fn links(zip: &Zip, file: &str) -> Vec<Link> {
    let Some((folder, short)) = file.rsplit_once('/') else {
        return Vec::new();
    };
    let xml = zip.read(&format!("{folder}/_rels/{short}.rels"));
    let tree = Node::read(&xml.unwrap_or_default());
    let all = tree.kids.iter().flat_map(|k| k.kids.iter());
    let link = |l: &Node| {
        let target = l.at("Target")?;
        let mut path: Vec<&str> = match target.strip_prefix('/') {
            Some(_) => Vec::new(),
            None => folder.split('/').collect(),
        };
        for part in target.split('/') {
            match part {
                "" | "." => {}
                ".." => drop(path.pop()),
                name => path.push(name),
            }
        }
        Some(Link {
            id: l.at("Id")?.to_string(),
            kind: l.at("Type")?.rsplit('/').next()?.to_string(),
            to: path.join("/"),
        })
    };
    all.filter_map(link).collect()
}

fn of_kind<'a>(links: &'a [Link], kind: &str) -> &'a str {
    let found = links.iter().find(|l| l.kind == kind);
    found.map_or("", |l| l.to.as_str())
}

/// The files of the slides in the order they are shown in.
fn order(zip: &Zip, show: &Node) -> Vec<String> {
    let links = links(zip, "ppt/presentation.xml");
    let list = show.deep("sldIdLst");
    let ids = list.into_iter().flat_map(|l| l.kids.iter());
    let named: Vec<String> = ids
        .filter_map(|s| {
            let id = s.at("r:id")?;
            Some(links.iter().find(|l| l.id == id)?.to.clone())
        })
        .collect();
    if !named.is_empty() {
        return named;
    }
    let number = |n: &String| {
        let n = n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?;
        n.parse::<u32>().ok()
    };
    let all = zip.names().into_iter();
    let mut all: Vec<(u32, String)> = all.filter_map(|n| Some((number(&n)?, n))).collect();
    all.sort_unstable();
    all.into_iter().map(|(_, n)| n).collect()
}

/// Files read once: all slides share a few layouts.
struct Shelf<'a> {
    zip: &'a Zip,
    read: HashMap<String, Rc<Node>>,
}

impl Shelf<'_> {
    fn take(&mut self, file: &str) -> Rc<Node> {
        let zip = self.zip;
        let new = || Rc::new(Node::read(&zip.read(file).unwrap_or_default()));
        self.read
            .entry(file.to_string())
            .or_insert_with(new)
            .clone()
    }
}

/// As many slides as there is room for, and how many there are.
pub fn slides(zip: &Zip, room: &Room) -> Option<(Vec<Slide>, usize)> {
    let mut shelf = Shelf {
        zip,
        read: HashMap::new(),
    };
    let show = shelf.take("ppt/presentation.xml");
    let size = show.deep("sldSz");
    let side = |name: &str, usual: f64| {
        let said = size.and_then(|s| s.number(name));
        said.filter(|n| *n > 1000.0).unwrap_or(usual)
    };
    let (wide, high) = (side("cx", 12_192_000.0), side("cy", 6_858_000.0));
    let files = order(zip, &show);
    let (none, bytes) = (Node::default(), Cell::new(PICTURES));
    let mut out = Vec::new();
    for (n, file) in files.iter().take(room.pages).enumerate() {
        let slide = shelf.take(file);
        if slide.kids.is_empty() {
            continue;
        }
        let own = links(zip, file);
        let layout_file = of_kind(&own, "slideLayout").to_string();
        let layout = shelf.take(&layout_file);
        let layout_links = links(zip, &layout_file);
        let master_file = of_kind(&layout_links, "slideMaster").to_string();
        let master = shelf.take(&master_file);
        let master_links = links(zip, &master_file);
        let theme = shelf.take(of_kind(&master_links, "theme"));
        let theme = Theme::read(&theme, &master);
        let scene = Scene {
            zip,
            theme: &theme,
            wide,
            master: &master,
            layout: &layout,
            usual: show.deep("defaultTextStyle").unwrap_or(&none),
            number: n + 1,
            bytes: &bytes,
        };
        let shown = |node: &Node| node.kids.first().and_then(|s| s.is_on("showMasterSp"));
        let mut inside = String::new();
        if shown(&slide) != Some(false) {
            if shown(&layout) != Some(false) {
                inside += &scene.draw(&master, &master_links, Layer::Below);
            }
            inside += &scene.draw(&layout, &layout_links, Layer::Below);
        }
        inside += &scene.draw(&slide, &own, Layer::Slide);
        let papers = [
            (&slide, &own),
            (&layout, &layout_links),
            (&master, &master_links),
        ];
        let paper = papers
            .iter()
            .find_map(|(node, links)| scene.paper(node, links));
        let paper = paper.unwrap_or_else(|| "background:#fff".into());
        out.push(Slide {
            html: format!(
                "<div class=\"slide-page\" style=\"aspect-ratio:{wide}/{high};{paper}\">{inside}</div>"
            ),
            words: office::written(&zip.read(file)?, 'a', room),
        });
    }
    (!out.is_empty()).then_some((out, files.len()))
}

#[cfg(test)]
mod tests {
    use super::super::zip::pack;
    use super::super::{CARD, WHOLE};
    use super::*;

    /// Writes the drawings of the file named in `AUREO_FILE` next to it, as a page to look at.
    #[test]
    #[ignore = "needs a file"]
    fn slides_from_outside() {
        let file = std::env::var("AUREO_FILE").expect("AUREO_FILE");
        let zip = Zip::open(std::path::Path::new(&file)).expect("zip");
        let (all, count) = slides(&zip, &WHOLE).expect("slides");
        let css = include_str!("../../../../assets/files.css");
        let pages = all.iter().map(|s| {
            format!(
                "<div class=\"viewer-slide\" style=\"border-radius:0;width:{}px\">{}</div>",
                700, s.html
            )
        });
        let page = format!("<meta charset=utf-8><style>{css} body{{margin:0;background:gray;display:grid;grid-template-columns:700px 700px;gap:8px;align-content:start}}</style>{}", pages.collect::<String>());
        std::fs::write(format!("{file}.html"), page).expect("page");
        println!("{count} slides");
    }

    const LINK: &str = "<Relationships><Relationship Id=\"r1\" Type=\"x/";

    fn show(slide: &str) -> Vec<Slide> {
        let to = |kind: &str, file: &str| {
            format!("{LINK}{kind}\" Target=\"../{file}\"/></Relationships>")
        };
        let slide = format!("<p:sld><p:cSld><p:spTree>{slide}</p:spTree></p:cSld></p:sld>");
        let list = "<p:presentation><p:sldIdLst><p:sldId id=\"256\" r:id=\"r2\"/><p:sldId id=\"257\" r:id=\"r1\"/></p:sldIdLst><p:sldSz cx=\"10000\" cy=\"5000\"/></p:presentation>";
        let order = "<Relationships><Relationship Id=\"r1\" Type=\"x/slide\" Target=\"slides/slide1.xml\"/><Relationship Id=\"r2\" Type=\"x/slide\" Target=\"/ppt/slides/slide7.xml\"/></Relationships>";
        let layout = "<p:sldLayout><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"1000\" y=\"500\"/><a:ext cx=\"8000\" cy=\"1000\"/></a:xfrm></p:spPr><p:txBody><a:p><a:r><a:t>Click here</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sldLayout>";
        let master = "<p:sldMaster><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val=\"bg1\"/></a:solidFill></p:bgPr></p:bg><p:spTree/></p:cSld><p:clrMap bg1=\"dk1\" tx1=\"lt1\"/><p:txStyles><p:titleStyle><a:lvl1pPr algn=\"ctr\"><a:defRPr sz=\"4400\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill></a:defRPr></a:lvl1pPr></p:titleStyle></p:txStyles></p:sldMaster>";
        let theme = "<a:theme><a:clrScheme><a:dk1><a:srgbClr val=\"111111\"/></a:dk1><a:lt1><a:srgbClr val=\"EEEEEE\"/></a:lt1></a:clrScheme></a:theme>";
        let z = Zip::read_all(pack(&[
            ("ppt/presentation.xml", list),
            ("ppt/_rels/presentation.xml.rels", order),
            ("ppt/slides/slide7.xml", &slide),
            (
                "ppt/slides/slide1.xml",
                "<p:sld><p:cSld><p:spTree/></p:cSld></p:sld>",
            ),
            (
                "ppt/slides/_rels/slide7.xml.rels",
                &to("slideLayout", "slideLayouts/l.xml"),
            ),
            ("ppt/slideLayouts/l.xml", layout),
            (
                "ppt/slideLayouts/_rels/l.xml.rels",
                &to("slideMaster", "slideMasters/m.xml"),
            ),
            ("ppt/slideMasters/m.xml", master),
            (
                "ppt/slideMasters/_rels/m.xml.rels",
                &to("theme", "theme/t.xml"),
            ),
            ("ppt/theme/t.xml", theme),
        ]));
        let z = z.expect("zip");
        assert_eq!(slides(&z, &CARD).expect("card").0.len(), 1);
        let (all, count) = slides(&z, &WHOLE).expect("slides");
        assert_eq!(count, 2);
        all
    }

    #[test]
    fn a_title_takes_its_place_and_look_from_the_layout() {
        let title = "<p:sp><p:nvSpPr><p:nvPr><p:ph type=\"title\"/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:p><a:r><a:rPr b=\"1\"/><a:t>Trees &lt;b&gt; &amp; rain</a:t></a:r></a:p></p:txBody></p:sp>";
        let all = show(title);
        let html = &all[0].html;
        assert_eq!(all[0].words, "Trees <b> & rain");
        assert!(html.contains("aspect-ratio:10000/5000;background:rgb(17,17,17)"));
        assert!(
            html.contains("left:10.000cqw;top:5.000cqw;width:80.000cqw"),
            "{html}"
        );
        assert!(html.contains("text-align:center") && html.contains("color:rgb(238,238,238)"));
        assert!(html.contains("font-weight:700") && html.contains("Trees &lt;b&gt; &amp; rain"));
        // What a layout says in its empty places is not on the slide.
        assert!(!html.contains("Click here"));
    }

    #[test]
    fn groups_tables_and_lines_are_drawn() {
        let at = |x: u32, y: u32, w: u32, h: u32| {
            format!("<a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/>")
        };
        let group = format!("<p:grpSp><p:grpSpPr><a:xfrm>{}<a:chOff x=\"100\" y=\"0\"/><a:chExt cx=\"100\" cy=\"100\"/></a:xfrm></p:grpSpPr><p:sp><p:spPr><a:xfrm>{}</a:xfrm><a:prstGeom prst=\"ellipse\"/><a:solidFill><a:srgbClr val=\"FF0000\"/></a:solidFill></p:spPr></p:sp></p:grpSp>", at(1000, 1000, 1000, 1000), at(150, 0, 50, 100));
        let table = format!("<p:graphicFrame><p:xfrm>{}</p:xfrm><a:graphic><a:graphicData><a:tbl><a:tblGrid><a:gridCol w=\"3000\"/><a:gridCol w=\"1000\"/></a:tblGrid><a:tr h=\"400\"><a:tc gridSpan=\"2\"><a:txBody><a:p><a:r><a:t>Head</a:t></a:r></a:p></a:txBody></a:tc><a:tc hMerge=\"1\"/></a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>", at(0, 3000, 4000, 400));
        let line = format!("<p:cxnSp><p:spPr><a:xfrm flipV=\"1\">{}</a:xfrm><a:prstGeom prst=\"line\"/><a:ln w=\"100\"><a:solidFill><a:srgbClr val=\"00FF00\"/></a:solidFill></a:ln></p:spPr></p:cxnSp>", at(0, 0, 1000, 1000));
        let html = show(&(group + &table + &line)).remove(0).html;
        assert!(html.contains("left:15.000cqw;top:10.000cqw;width:5.000cqw;height:10.000cqw"));
        assert!(html.contains("border-radius:50%") && html.contains("background:rgb(255,0,0)"));
        assert!(html.contains("colspan=\"2\"") && html.contains("Head"));
        assert!(html.contains("rotate(-45.00deg)") && html.contains("rgb(0,255,0)"));
    }
}
