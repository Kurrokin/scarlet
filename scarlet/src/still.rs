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
const PLATE: Size = Size { h: 72., gap: 12., icon: 36., name: 64., text: 20, dot: [31.5, 57., 9.], lift: 0., tail: 52., end: [36., 31.], widest: [176., 280.] };
const FREE: Size = Size { h: 56., gap: 16., icon: 32., name: 52., text: 18, dot: [24.5, 44., 7.], lift: 0., tail: 44., end: [28., 24.], widest: [160., 260.] };
/// In one line with the clock or the button: as high as their glass.
const LINE: Size = Size { h: 52., gap: 12., icon: 30., name: 50., text: 18, dot: [22.5, 41., 7.], lift: 0., tail: 42., end: [27., 22.5], widest: [156., 256.] };
impl Size {
    /// How wide the open one is: the same for all of them.
    fn open(&self, g: &mut Gpu, r: &Row) -> f32 {
        let name = r.items.iter().map(|t| g.measure(&t.title, self.text)).fold(0., f32::max);
        ((name + self.name + self.tail).clamp(self.widest[0], self.widest[1]) * 0.5).ceil() * 2.
    }
}
/// How wide all inputs are together in this moment. Only the one under focus opens, unless the viewer wants them all small or open.
fn settle(r: &mut Row, s: &Size, open: f32, focused: bool, way: &str, dt: f32) -> (f32, bool) {
    r.prepare_zoom();
    let mut moving = false;
    for j in 0..r.items.len() {
        let wide = match way {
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
    /// One under the other; and from the right edge `x`, growing to the left.
    upright: bool,
    back: bool,
    /// Where the name of a closed one stands when it has the focus: from its own top left corner; none when it opens instead.
    name: Option<[f32; 2]>,
    /// That name lies over the dock: on a capsule.
    badge: bool,
}
/// The inputs from the left, or from the top.
fn line(g: &mut Gpu, images: &mut Images<'_>, r: &Row, s: &Size, l: Line, cfg: &Value, hits: &mut Vec<(Rect, Focus)>) {
    let wide = |z: f32| s.h + (l.open - s.h) * z / 100.;
    let mut x = l.x;
    if l.back && !l.upright {
        x -= r.zoom.iter().map(|z| wide(*z) + s.gap).sum::<f32>() - s.gap
    }
    let mut y = l.y;
    for (j, t) in r.items.iter().enumerate() {
        let z = r.zoom[j] / 100.;
        let w = s.h + (l.open - s.h) * z;
        let x0 = if l.upright && l.back { x - w } else { x };
        let on = l.focused && r.at == j && !g.unlit;
        // At rest on whole pixels.
        let left = if z == 0. || z == 1. { x0.round() } else { x0 };
        let q = [left, y, w, s.h];
        if !home::state_face(g, q, s.h * 0.5, t, on) {
            surface(g, q, s.h * 0.5, on, l.plated.then_some(z), cfg)
        }
        let c = if on { INK } else { WHITE };
        let live = t.dot.is_some_and(|d| d[1] > d[0]);
        let strength = if on || live || t.waits || t.dot.is_none() { 1. } else { 0.55 };
        let lift = if t.dot.is_some() { s.lift * (1. - z) } else { 0. };
        // Where the colour is the whole button there is no dot at its end: the icon and the name stand in the middle.
        let slack = if t.dot.is_none() && z > 0. { ((l.open - s.name - g.measure(&t.title, s.text).min(l.open - s.name - s.tail + 2.) - (s.h - s.icon) * 0.5) * 0.5).max(0.) * z } else { 0. };
        let icon = [left + slack + (s.h - s.icon) * 0.5, y + (s.h - s.icon) * 0.5 - lift, s.icon, s.icon];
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
            g.text(&t.title, [left + slack + s.name, y, room, s.h], s.text, c, false);
            g.alpha = whole
        }
        if let Some([r, gr, b, _]) = t.dot {
            let k = if on { 0.6 } else { 1. };
            // From under the icon it goes to the right end as the input opens.
            let [dx, dy, size] = s.dot;
            let (dx, dy) = (dx + (l.open - s.end[0] - dx) * z, dy + (s.end[1] - dy) * z);
            g.rect([left + dx, y + dy, size, size], size * 0.5, [r * k, gr * k, b * k, 1.])
        }
        if let Some([dx, dy]) = l.name.filter(|_| on) {
            // Around the middle of its circle, whole on the screen; over a column it stands at the column's top.
            let w = g.measure(&t.title, 20) + 2.;
            let top = if l.upright && dy < 0. { l.y } else { y };
            let q = [(left + dx + (s.h - w) * 0.5).clamp(24., 1896. - w), top + dy, w, 28.];
            if l.badge {
                // It belongs to the white circle beside it, and nothing of the app under it shows through.
                let c = [q[0] - 16., q[1] - 6., w + 32., 40.];
                g.shadow(c, 20., 4., 16., 0.35);
                g.rect(c, 20., [0.96, 0.97, 0.97, 1.])
            } else {
                // The dock's own shadow under a name: the wallpaper can be a bright sky.
                for (radius, dark) in [(4., 0.05), (8., 0.03)] {
                    for i in 0..8 {
                        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        g.text(&t.title, [q[0] + radius * cos, q[1] + 1. + radius * sin, w, 28.], 20, [0., 0., 0., dark], true)
                    }
                }
            }
            g.text(&t.title, q, 20, if l.badge { INK } else { WHITE }, true)
        }
        hits.push((q, Focus::Body(l.row, j)));
        if l.upright { y += s.h + s.gap } else { x += w + s.gap }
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
/// Where Icon inputs has the inputs (the owner, 2026-12-25).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::shell) enum Spot {
    /// In the middle above the dock.
    Above,
    /// In a column beside the dock.
    Dock { left: bool },
    /// Under the clock or the Quick Settings button, or in one line with them.
    Clock { under: bool },
    Button { under: bool },
}
pub(in crate::shell) fn spot(cfg: &Value) -> Spot {
    if layout_of(cfg, "home") != "icons" {
        return Spot::Above;
    }
    match strv(&cfg["hdmiPlace"]) {
        "dock-left" => Spot::Dock { left: true },
        "dock-right" => Spot::Dock { left: false },
        "clock-under" => Spot::Clock { under: true },
        "clock-beside" => Spot::Clock { under: false },
        "button-under" => Spot::Button { under: true },
        "button-beside" => Spot::Button { under: false },
        _ => Spot::Above,
    }
}
impl Spot {
    /// Room the dock leaves for a column beside it (home::dock_place).
    pub fn room(self) -> f32 {
        match self {
            Spot::Dock { left: true } => FREE.h + 24.,
            Spot::Dock { left: false } => -(FREE.h + 24.),
            _ => 0.,
        }
    }
}
/// What stands in the header: the clock (none where it is in one piece with the button, and its corner empty), the button, and from where to
/// where the words go.
#[derive(Clone, Copy, Debug)]
pub(in crate::shell) struct Corners {
    pub clock: Option<Rect>,
    pub button: Rect,
    /// The round end of the button, which its column stands under.
    pub knob: f32,
    pub words: [f32; 2],
    pub middle: f32,
    /// The button is at the left, the clock's corner at the right.
    pub left: bool,
}
/// How the inputs stand for a spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::shell) struct Stand {
    pub x: f32,
    pub y: f32,
    pub upright: bool,
    pub back: bool,
    pub name: Option<[f32; 2]>,
    /// Never open, whatever the setting says: there is no room for a name in the line.
    pub closed: bool,
    /// In the header's line, with its smaller circles.
    pub line: bool,
}
impl Stand {
    fn size(&self) -> &'static Size {
        if self.line { &LINE } else { &FREE }
    }
}
/// The margin of the header: what stands in an empty corner stands on the same line as the clock and the button do in theirs.
const EDGE: f32 = 56.;
pub(in crate::shell) fn stand(spot: Spot, n: usize, open: f32, way: &str, c: &Corners, dock: [f32; 4]) -> Stand {
    let (h, gap) = (FREE.h, FREE.gap);
    let n = n as f32;
    let row = n * h + (n - 1.) * gap;
    let more = (open - h) * match way {
        "small" => 0.,
        "open" => n,
        _ => 1.,
    };
    let above = Some([0., -36.]);
    let small = way == "small";
    match spot {
        Spot::Above => Stand { x: 960., y: 770., upright: false, back: false, name: above.filter(|_| small), closed: false, line: false },
        Spot::Dock { left } => {
            let [x, w, high, cy] = dock;
            // Around the dock's middle; a column higher than the dock ends where the dock ends. The name lies over the dock, beside its circle.
            let y = if row <= high { cy - row * 0.5 } else { cy + high * 0.5 - row };
            Stand { x: if left { x - 24. - h } else { x + w + 24. + h }, y: y.round(), upright: true, back: !left, name: Some([0., h * 0.5 - 14.]), closed: true, line: false }
        }
        Spot::Clock { under } | Spot::Button { under } => {
            let clock = matches!(spot, Spot::Clock { .. });
            let at_left = clock != c.left;
            let there = if clock { c.clock } else { Some(c.button) };
            // In one line with it, up to the words; where even closed ones do not fit they go under it.
            if !under {
                let (h, gap) = (LINE.h, LINE.gap);
                let row = n * h + (n - 1.) * gap;
                let from = match there {
                    Some([x, _, w, _]) => if at_left { x + w + gap } else { x - gap },
                    None => if at_left { EDGE } else { 1920. - EDGE },
                };
                let room = if at_left { c.words[0] - gap - from } else { from - c.words[1] - gap };
                if row <= room {
                    let closed = row + more > room;
                    let below = Some([0., h + 8.]);
                    return Stand { x: from, y: (c.middle - h * 0.5).round(), upright: false, back: !at_left, name: below.filter(|_| closed || small), closed, line: true };
                }
            }
            let (x, y) = match there {
                // Under the round end of the button, and flush with the clock's own edge.
                Some([_, y, _, high]) if !clock => (if at_left { c.knob - h * 0.5 } else { c.knob + h * 0.5 }, y + high + gap),
                Some([x, y, w, high]) => (if at_left { x } else { x + w }, y + high + gap),
                // The corner is empty: they stand in it, as the clock would.
                None => (if at_left { EDGE } else { 1920. - EDGE }, c.middle - h * 0.5),
            };
            let beside = Some([0., h * 0.5 - 14.]);
            // A closed one says its name beside it, towards the middle of the screen.
            Stand { x, y: y.round(), upright: true, back: !at_left, name: beside.filter(|_| small), closed: false, line: false }
        }
    }
}
/// The inputs of Icon inputs where the viewer wants them.
#[allow(clippy::too_many_arguments)]
pub(super) fn ports(g: &mut Gpu, images: &mut Images<'_>, r: &mut Row, (i, focused): (usize, bool), cfg: &Value, (c, dock): (&Corners, [f32; 4]), hits: &mut Vec<(Rect, Focus)>, dt: f32) -> bool {
    let open = FREE.open(g, r);
    let way = strv(&cfg["hdmiButtons"]);
    let s = stand(spot(cfg), r.items.len(), open, way, c, dock);
    let size = s.size();
    let open = size.open(g, r);
    let (all, moving) = settle(r, size, open, focused, if s.closed { "small" } else { way }, dt);
    let x = if s.upright || spot(cfg) != Spot::Above { s.x } else { s.x - all * 0.5 };
    // Over the dock the name has a capsule, which stands clear of the circle.
    let badge = matches!(spot(cfg), Spot::Dock { .. });
    let name = s.name.map(|[dx, dy]| {
        // Beside a circle of a column: past it, by half the name.
        if s.upright && dy > 0. {
            let half = r.selected().map_or(0., |t| g.measure(&t.title, 20)) * 0.5 + FREE.h * 0.5 + if badge { 28. } else { 12. };
            [if s.back { -half } else { half }, dy]
        } else {
            [dx, dy]
        }
    });
    line(g, images, r, size, Line { x, y: s.y, open, row: i, focused, plated: false, upright: s.upright, back: s.back, name, badge }, cfg, hits);
    moving
}

pub(super) fn open(g: &mut Gpu, r: &Row) -> f32 {
    FREE.open(g, r)
}
/// The same inputs while they leave: closed where they stood, and nothing to press.
pub(super) fn leave(g: &mut Gpu, images: &mut Images<'_>, r: &mut Row, s: Stand, cfg: &Value, dt: f32) {
    let size = s.size();
    let open = size.open(g, r);
    let (all, _) = settle(r, size, open, false, "small", dt);
    let x = if s.upright || spot(cfg) != Spot::Above { s.x } else { s.x - all * 0.5 };
    line(g, images, r, size, Line { x, y: s.y, open, row: 1, focused: false, plated: false, upright: s.upright, back: s.back, name: None, badge: false }, cfg, &mut vec![]);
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
    let focused = w.open && w.at == 1 && ports && !g.unlit;
    let (open, all, mut moving) = if ports {
        let mut open = PLATE.open(g, &rows[1]);
        if w.cfg["hdmiButtons"] == "open" {
            // All of them open: at least half of the dock is left to the apps.
            let n = rows[1].items.len().max(1) as f32;
            open = open.min(((820. - (n - 1.) * PLATE.gap) / n).floor())
        }
        let (all, moving) = settle(&mut rows[1], &PLATE, open, focused, strv(&w.cfg["hdmiButtons"]), dt);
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
    let right = w.cfg["hdmiSide"] == "right";
    let way = if right { -1. } else { 1. };
    let beside = [way * beside(all), way * beside(n * PLATE.h + (n - 1.) * PLATE.gap + most * (open - PLATE.h))];
    let [x, wide, _, cy] = home::dock_place(g, rows[dock].items.len(), beside[1]);
    let focus = home::DockFocus { focused: w.open && w.at == dock && !g.unlit, editing: w.editing, named: w.named && w.at == dock, beside };
    moving |= home::dock(g, images, &mut rows[dock], dock, focus, hits, dt);
    if ports {
        let name = (w.cfg["hdmiButtons"] == "small").then_some([0., -82.]);
        let from = if right { x + wide + ROOM[1] } else { x - ROOM[1] - all };
        let l = Line { x: from, y: (cy - PLATE.h * 0.5).round(), open, row: 1, focused, plated: true, upright: false, back: false, name, badge: false };
        line(g, images, &rows[1], &PLATE, l, w.cfg, hits);
        let c = g.line(0.16);
        g.rect([if right { x + wide - 2. } else { x }, (cy - 36.).round(), 2., 72.], 1., c)
    }
    moving
}
