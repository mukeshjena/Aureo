//! Diagrams of boxes and arrows, laid out and drawn by the app, so that they are always right:
//! boxes never overlap, arrows run around them, and a phone gets another layout than a desktop.

mod draw;
mod face;
mod place;
pub mod read;
mod route;

use super::palette::Theme;
use super::svg::{address, Drawing};
use draw::{draw, labels, view, Plan};
use place::{backs, place};
use read::Flow;
use route::routes;

/// The page widths a diagram is laid out for.
const WIDE: f64 = 740.0;
const NARROW: f64 = 328.0;

fn plan(flow: &Flow, room: f64) -> Plan {
    let back = backs(flow);
    let layout = place(flow, &back, room);
    let routes = routes(flow, &back, &layout);
    let labels = labels(flow, &layout, &routes);
    let least = if room == NARROW { 340.0 } else { 0.0 };
    let view = view(&layout, &routes, &labels, least);
    Plan {
        layout,
        routes,
        labels,
        view,
    }
}

/// The diagram for a wide page and for a narrow one.
pub fn drawings(flow: &Flow) -> [Drawing; 2] {
    let alt = flow.told().replace('\n', "; ");
    [WIDE, NARROW].map(|room| {
        let plan = plan(flow, room);
        Drawing {
            src: Theme::BOTH.map(|t| address(&draw(flow, &plan, t))),
            width: plan.view.2,
            height: plan.view.3,
            alt: alt.clone(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::read::read;
    use super::route::hits;
    use super::*;

    const SAMPLES: [&str; 11] = [
        "a = Your .NET API | Producer\ne = Exchange | Routes messages\nq = Queue | Holds them safely\n\
c = Consumer | Reads, sends, acks\nd = Dead-letter | Failed messages\no = Opera PMS | XML over TCP/IP\n\
a -> e -> q -> c -> o\nc -> q: ack: done, remove it\nq --> d",
        "a -> b -> c",
        "o = Order Service\no -> p: pay\no -> i: reserve stock\no -> n\no -> y\np = Payment\ni = Inventory\nn = Notification\ny = Analytics",
        "u = User\nw = Web app\ng = API gateway\na = Auth\ns = Service\nc = Cache\nd = Database\n\
u -> w -> g\ng -> a: check token\na -> g: valid\ng -> s\ns -> c: look first\ns -> d: miss\nd -> c: fill\ns --> u: answer",
        "a1->a2->a3->a4->a5->a6->a7->a8->a9->a10->a11->a12",
        "direction: down\ns = Start\nq = Is it valid?\ny = Save it\nn = Show an error\ne = End\ns -> q\nq -> y: yes\nq -> n: no\nn -> s: try again\ny -> e",
        "a -> b\nb -> a\na -> a: again",
        "a, b, c -> d -> e, f, g\na --> g: straight through\ne -> h\nf -> h\ng -> h",
        "only = One box | alone",
        "e = Evaporation | Sun heats water\nc = Condensation | Clouds form\np = Precipitation | Rain and snow\nr = Runoff | Rivers and streams\no = Collection | Oceans and lakes\ne -> c: rises\nc -> p -> r -> o\no -> e: again",
        "p = Plan | What to build\nd = Design\nb = Build\nt = Test | On the phone\nr = Release\nl = Learn | Read reviews\np -> d -> b: hand over -> t -> r -> l",
    ];

    /// Every picture of every sample.
    fn plans() -> Vec<(Flow, Plan)> {
        let mut out = Vec::new();
        for s in SAMPLES {
            for room in [WIDE, NARROW] {
                let flow = read(s).expect("flow");
                let plan = plan(&flow, room);
                out.push((flow, plan));
            }
        }
        out
    }

    #[test]
    fn boxes_never_overlap_and_all_is_inside_the_picture() {
        for (flow, p) in plans() {
            let s = &p.layout.spots;
            for i in 0..s.len() {
                for j in 0..i {
                    assert!(
                        !s[i].near(&s[j], 8.0),
                        "{:?} {:?}",
                        flow.nodes[i],
                        flow.nodes[j]
                    );
                }
            }
            let (x, y, w, h) = p.view;
            let inside = |px: f64, py: f64| px >= x && px <= x + w && py >= y && py <= y + h;
            let words = p.labels.iter().flatten().map(|l| &l.at);
            for s in s.iter().chain(words) {
                assert!(inside(s.x, s.y) && inside(s.right(), s.bottom()));
            }
            assert!(p.routes.iter().flatten().all(|(a, b)| inside(*a, *b)));
        }
    }

    #[test]
    fn a_picture_fits_its_page() {
        for (i, (_, p)) in plans().iter().enumerate() {
            let most = if i % 2 == 0 { 830.0 } else { 440.0 };
            assert!(p.view.2 <= most, "{i}: {}", p.view.2);
        }
    }

    #[test]
    fn arrows_go_from_edge_to_edge_and_around_the_other_boxes() {
        for (flow, p) in plans() {
            for (a, r) in flow.arrows.iter().zip(&p.routes) {
                assert!(r.len() >= 2);
                for (end, node) in [(r[0], a.from), (r[r.len() - 1], a.to)] {
                    let s = &p.layout.spots[node];
                    let on = |v: f64, e: f64| (v - e).abs() < 0.05;
                    let side = (on(end.0, s.x) || on(end.0, s.right()))
                        && end.1 > s.y
                        && end.1 < s.bottom();
                    let flat = (on(end.1, s.y) || on(end.1, s.bottom()))
                        && end.0 > s.x
                        && end.0 < s.right();
                    assert!(side || flat, "{a:?} ends at {end:?}, not at {s:?}");
                }
                for l in r.windows(2) {
                    let straight = (l[0].0 - l[1].0).abs() < 0.05 || (l[0].1 - l[1].1).abs() < 0.05;
                    assert!(straight, "{a:?} {l:?}");
                    for s in &p.layout.spots {
                        // Inside a box, not just at its edge.
                        assert!(!hits(s, l[0], l[1], -0.1), "{a:?} crosses a box");
                    }
                }
            }
        }
    }

    #[test]
    fn words_beside_arrows_can_be_read() {
        for (flow, p) in plans() {
            for (a, l) in flow.arrows.iter().zip(&p.labels) {
                let Some(l) = l else {
                    assert!(a.label.is_empty());
                    continue;
                };
                assert!(!p.layout.spots.iter().any(|s| s.near(&l.at, 0.0)), "{l:?}");
            }
            let all: Vec<_> = p.labels.iter().flatten().collect();
            for i in 0..all.len() {
                for j in 0..i {
                    assert!(
                        !all[i].at.near(&all[j].at, 0.0),
                        "{:?} {:?}",
                        all[i],
                        all[j]
                    );
                }
            }
        }
    }

    #[test]
    fn a_large_diagram_is_still_drawn() {
        let mut s = String::new();
        for i in 0..60 {
            s.push_str(&format!("n{i} -> n{}\nn{i} -> n{}\n", i + 1, (i * 7) % 30));
        }
        let flow = read(&s).expect("flow");
        assert!(flow.nodes.len() <= 36);
        let [wide, narrow] = drawings(&flow);
        assert!(wide.height > 0.0 && narrow.height > 0.0);
    }

    #[test]
    fn words_cannot_break_the_picture() {
        let flow = read("a = <script>x</script> & \"co\"\na -> b: <b>").expect("flow");
        let svg = draw(&flow, &plan(&flow, WIDE), Theme::Dark);
        assert!(!svg.contains("<script") && !svg.contains("<b>") && svg.contains("&amp;"));
    }
}
