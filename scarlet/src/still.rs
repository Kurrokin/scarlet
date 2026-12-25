//! Two layouts of Home (owner, 2026-12-24; measures by layouter-2.0). Icon inputs: today's Home, with the inputs as round symbols; the one
//! under focus opens and shows its name. Stillwater: the same symbols on the dock's own plate, left of the apps, so more of the wallpaper
//! is free. The dock and its apps stand where they stand in the other layouts; the plate grows to the left as an input opens.
use super::*;

/// The inputs' measures in a layout: height of a symbol, gap, icon, where the name starts, its size, and the dot under a closed one's icon.
struct Size {
    h: f32,
    gap: f32,
    icon: f32,
    name: f32,
    text: u16,
    /// From the left, from the top, and how large.
    dot: [f32; 3],
    /// How much higher the icon stands than the middle, to make room for it.
    lift: f32,
    /// Room behind the name, and where the dot stands in an open one: from the right end and from the top.
    tail: f32,
    end: [f32; 2],
    widest: [f32; 2],
}
const PLATE: Size = Size { h: 72., gap: 12., icon: 36., name: 64., text: 20, dot: [31., 52., 10.], lift: 8., tail: 52., end: [36., 31.], widest: [176., 280.] };
const FREE: Size = Size { h: 56., gap: 16., icon: 30., name: 52., text: 18, dot: [24., 42., 8.], lift: 6., tail: 44., end: [28., 24.], widest: [160., 260.] };
impl Size {
    /// How wide the open one is: the same for all of them.
    fn open(&self, g: &mut Gpu, r: &Row) -> f32 {
        let name = r.items.iter().map(|t| g.measure(&t.title, self.text)).fold(0., f32::max);
        ((name + self.name + self.tail).clamp(self.widest[0], self.widest[1]) * 0.5).ceil() * 2.
    }
}
/// How wide all inputs are together in this moment. Only the one under focus opens, unless the viewer wants them all small or open.
fn settle(r: &mut Row, s: &Size, open: f32, focused: bool, cfg: &Value, dt: f32) -> (f32, bool) {
    r.prepare_zoom();
    let mut moving = false;
    for j in 0..r.items.len() {
        let wide = match strv(&cfg["hdmiButtons"]) {
            "small" => false,
            "open" => true,
            _ => focused && j == r.at,
        };
        moving |= ease(&mut r.zoom[j], if wide { 100. } else { 0. }, dt)
    }
    let n = r.items.len() as f32;
    (n * s.h + (n - 1.) * s.gap + r.zoom.iter().map(|z| (open - s.h) * z / 100.).sum::<f32>(), moving)
}
struct Line {
    x: f32,
    y: f32,
    open: f32,
    row: usize,
    focused: bool,
    plated: bool,
}
/// The inputs from the left.
fn line(g: &mut Gpu, images: &mut Images<'_>, r: &Row, s: &Size, l: Line, cfg: &Value, hits: &mut Vec<(Rect, Focus)>) {
    let mut x = l.x;
    for (j, t) in r.items.iter().enumerate() {
        let z = r.zoom[j] / 100.;
        let w = s.h + (l.open - s.h) * z;
        let on = l.focused && r.at == j;
        // At rest on whole pixels.
        let left = if z == 0. || z == 1. { x.round() } else { x };
        let q = [left, l.y, w, s.h];
        if !home::state_face(g, q, s.h * 0.5, t, on) {
            surface(g, q, s.h * 0.5, on, l.plated.then_some(z), cfg)
        }
        let c = if on { INK } else { WHITE };
        let live = t.dot.is_some_and(|d| d[1] > d[0]);
        let strength = if on || live || t.waits || t.dot.is_none() { 1. } else { 0.55 };
        let lift = if t.dot.is_some() { s.lift * (1. - z) } else { 0. };
        // Where the colour is the whole button there is no dot at its end: the icon and the name stand in the middle.
        let slack = if t.dot.is_none() && z > 0. { ((l.open - s.name - g.measure(&t.title, s.text).min(l.open - s.name - s.tail + 2.) - (s.h - s.icon) * 0.5) * 0.5).max(0.) * z } else { 0. };
        let icon = [left + slack + (s.h - s.icon) * 0.5, l.y + (s.h - s.icon) * 0.5 - lift, s.icon, s.icon];
        let whole = g.alpha;
        g.alpha = whole * strength;
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            g.icon(t.glyph, icon, home::state_ink(t, c, on));
            images.want(&t.icon, 72, 72)
        }
        g.alpha = whole;
        // The name comes once there is room for it.
        let shown = ((z - 0.6) / 0.4).clamp(0., 1.);
        if shown > 0. {
            g.alpha = whole * shown;
            let room = l.open - s.name - s.tail + 2.;
            g.text(&t.title, [left + slack + s.name, l.y, room, s.h], s.text, c, false);
            g.alpha = whole
        }
        if let Some([r, gr, b, _]) = t.dot {
            let k = if on { 0.6 } else { 1. };
            // From under the icon it goes to the right end as the input opens.
            let [dx, dy, size] = s.dot;
            let (dx, dy) = (dx + (l.open - s.end[0] - dx) * z, dy + (s.end[1] - dy) * z);
            g.rect([left + dx, l.y + dy, size, size], size * 0.5, [r * k, gr * k, b * k, 1.])
        }
        // Always small: the name of the one under focus stands above it.
        if on && cfg["hdmiButtons"] == "small" {
            let w = g.measure(&t.title, 20) + 2.;
            let up = if l.plated { 82. } else { 36. };
            g.text(&t.title, [(left + (s.h - w) * 0.5).max(24.), l.y - up, w, 28.], 20, WHITE, true)
        }
        hits.push((q, Focus::Body(l.row, j)));
        x += w + s.gap
    }
}
/// `plated`: on the plate, and how far it is open. An open one has less white in it: its white name stays readable on a bright wallpaper.
fn surface(g: &mut Gpu, q: Rect, r: f32, on: bool, plated: Option<f32>, cfg: &Value) {
    if on {
        g.focus(q, r)
    } else if let Some(z) = plated {
        let mut c = g.soft();
        if !g.midnight && g.look.skin.is_none() {
            c[3] *= 1. - 0.55 * z
        }
        g.leaf_of(q, r, c)
    } else if g.midnight {
        home::surface(g, q, r)
    } else if cfg["hdmiStyle"] == "glass" {
        g.glass(q, r)
    } else {
        g.rect(q, r, [0.039, 0.039, 0.039, 0.72]);
        g.outline(q, r, [1., 1., 1., if g.liquid { 0.24 } else { 0.12 }], if g.liquid { 0.14 } else { 0. })
    }
}
/// Icon inputs: in the middle above the dock.
pub(super) fn ports(g: &mut Gpu, images: &mut Images<'_>, r: &mut Row, (i, focused): (usize, bool), cfg: &Value, hits: &mut Vec<(Rect, Focus)>, dt: f32) -> bool {
    let open = FREE.open(g, r);
    let (all, moving) = settle(r, &FREE, open, focused, cfg, dt);
    line(g, images, r, &FREE, Line { x: (1920. - all) * 0.5, y: 770., open, row: i, focused, plated: false }, cfg, hits);
    moving
}

/* ---- Stillwater ---- */
pub(super) struct Water<'a> {
    pub at: usize,
    pub open: bool,
    pub editing: bool,
    pub named: bool,
    pub cfg: &'a Value,
}
/// From the plate's left end to the first input, and from the last one to the line before the apps.
const ROOM: [f32; 2] = [24., 24.];
pub(super) fn water(g: &mut Gpu, images: &mut Images<'_>, rows: &mut [Row], w: Water, hits: &mut Vec<(Rect, Focus)>, dt: f32) -> bool {
    let dock = rows.len() - 1;
    let ports = dock == 2;
    let focused = w.open && w.at == 1 && ports;
    let (open, all, mut moving) = if ports {
        let mut open = PLATE.open(g, &rows[1]);
        if w.cfg["hdmiButtons"] == "open" {
            // All of them open: at least half of the dock is left to the apps.
            let n = rows[1].items.len().max(1) as f32;
            open = open.min(((820. - (n - 1.) * PLATE.gap) / n).floor())
        }
        let (all, moving) = settle(&mut rows[1], &PLATE, open, focused, w.cfg, dt);
        (open, all, moving)
    } else {
        (0., 0., false)
    };
    let n = if ports { rows[1].items.len() as f32 } else { 0. };
    let beside = |all: f32| if ports { ROOM[0] + all + ROOM[1] } else { 0. };
    // The apps never give way while an input opens: its room is kept.
    let most = match strv(&w.cfg["hdmiButtons"]) {
        "small" => 0.,
        "open" => n,
        _ => 1.,
    };
    let beside = [beside(all), beside(n * PLATE.h + (n - 1.) * PLATE.gap + most * (open - PLATE.h))];
    let [x, _, _, cy] = home::dock_place(g, rows[dock].items.len(), beside[1]);
    let focus = home::DockFocus { focused: w.open && w.at == dock, editing: w.editing, named: w.named && w.at == dock, beside };
    moving |= home::dock(g, images, &mut rows[dock], dock, focus, hits, dt);
    if ports {
        let l = Line { x: x - ROOM[1] - all, y: (cy - PLATE.h * 0.5).round(), open, row: 1, focused, plated: true };
        line(g, images, &rows[1], &PLATE, l, w.cfg, hits);
        let c = g.line(0.16);
        g.rect([x, (cy - 36.).round(), 2., 72.], 1., c)
    }
    moving
}
