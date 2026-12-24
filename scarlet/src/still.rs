//! Two layouts of Home (owner, 2026-12-24; measures by layouter-2.0). Icon inputs: today's Home, with the inputs as round symbols of which one
//! is open and shows its name. Stillwater: the same symbols and the apps on one plate of glass, so more of the wallpaper is free.
//! One input is always open, also while the focus is elsewhere: the widths of all together stay the same, and nothing else moves.
use super::*;

/// The inputs' measures in a layout: height of a symbol, gap, icon, where the name starts, its size, and the dot from the left and the top.
struct Size {
    h: f32,
    gap: f32,
    icon: f32,
    name: f32,
    text: u16,
    dot: [f32; 3],
    /// Room behind the name, and where the dot stands in an open one: from the right end and from the top.
    tail: f32,
    end: [f32; 2],
    widest: [f32; 2],
}
const PLATE: Size = Size { h: 72., gap: 12., icon: 36., name: 64., text: 20, dot: [50., 50., 10.], tail: 44., end: [36., 31.], widest: [176., 280.] };
const FREE: Size = Size { h: 56., gap: 16., icon: 32., name: 52., text: 18, dot: [40., 40., 8.], tail: 38., end: [28., 24.], widest: [160., 260.] };
impl Size {
    /// How wide the open one is: the same for all of them.
    fn open(&self, g: &mut Gpu, r: &Row) -> f32 {
        let name = r.items.iter().map(|t| g.measure(&t.title, self.text)).fold(0., f32::max);
        ((name + self.name + self.tail).clamp(self.widest[0], self.widest[1]) * 0.5).ceil() * 2.
    }
    fn all(&self, open: f32, n: usize) -> f32 {
        open + (self.h + self.gap) * (n as f32 - 1.)
    }
}
struct Line {
    x: f32,
    y: f32,
    open: f32,
    row: usize,
    focused: bool,
    plated: bool,
}
/// The inputs from the left. The one that opens takes exactly the room the other one leaves.
fn line(g: &mut Gpu, images: &mut Images<'_>, r: &mut Row, s: &Size, l: Line, cfg: &Value, hits: &mut Vec<(Rect, Focus)>, dt: f32) -> bool {
    r.prepare_zoom();
    if r.zoom.iter().all(|z| *z == 0.) {
        // The first picture of the page: nothing opens by itself.
        r.zoom[r.at] = 100.
    }
    let mut moving = false;
    let mut x = l.x;
    let end = l.x + s.all(l.open, r.items.len());
    for (j, t) in r.items.iter().enumerate() {
        moving |= ease(&mut r.zoom[j], if j == r.at { 100. } else { 0. }, dt);
        let z = r.zoom[j] / 100.;
        let mut w = s.h + (l.open - s.h) * z;
        if j + 1 == r.items.len() {
            // Rounding never moves the right end.
            w = end - x
        }
        let on = l.focused && r.at == j;
        let q = [x, l.y, w, s.h];
        surface(g, q, s.h * 0.5, on, l.plated.then_some(z), cfg);
        let c = if on { INK } else { WHITE };
        let live = t.dot.is_some_and(|d| d[1] > d[0]);
        let strength = if on || live || t.dot.is_none() { 1. } else { 0.55 };
        let icon = [x + (s.h - s.icon) * 0.5, l.y + (s.h - s.icon) * 0.5, s.icon, s.icon];
        let whole = g.alpha;
        g.alpha = whole * strength;
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            g.icon(t.glyph, icon, c);
            images.want(&t.icon, 72, 72)
        }
        g.alpha = whole;
        // The name comes once there is room for it.
        let shown = ((z - 0.6) / 0.4).clamp(0., 1.);
        if shown > 0. {
            g.alpha = whole * shown;
            let room = l.open - s.name - s.tail + 2.;
            g.text(&t.title, [x + s.name, l.y, room, s.h], s.text, c, false);
            g.alpha = whole
        }
        if let Some([r, gr, b, _]) = t.dot.filter(|_| live) {
            let k = if on { 0.6 } else { 1. };
            // It rides to the right end as the input opens.
            let [dx, dy, size] = s.dot;
            let (dx, dy) = (dx + (l.open - s.end[0] - dx) * z, dy + (s.end[1] - dy) * z);
            g.rect([x + dx, l.y + dy, size, size], size * 0.5, [r * k, gr * k, b * k, 1.])
        }
        hits.push((q, Focus::Body(l.row, j)));
        x += w + s.gap
    }
    moving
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
    let x = ((1920. - FREE.all(open, r.items.len())) * 0.5).round();
    line(g, images, r, &FREE, Line { x, y: 770., open, row: i, focused, plated: false }, cfg, hits, dt)
}

/* ---- Stillwater ---- */
const TOP: f32 = 880.;
const HIGH: f32 = 152.;
const TILE: [f32; 2] = [200., 112.];
const PITCH: f32 = 220.;
const WIDEST: f32 = 1768.;
pub(super) struct Water<'a> {
    pub at: usize,
    pub open: bool,
    pub editing: bool,
    pub named: bool,
    pub cfg: &'a Value,
}
pub(super) fn water(g: &mut Gpu, images: &mut Images<'_>, rows: &mut [Row], w: Water, hits: &mut Vec<(Rect, Focus)>, dt: f32) -> bool {
    let dock = rows.len() - 1;
    let open = if dock == 2 { PLATE.open(g, &rows[1]) } else { 0. };
    let start = if dock == 2 { 24. + PLATE.all(open, rows[1].items.len()) + 50. } else { 20. };
    let n = rows[dock].items.len() as f32;
    let width = (start + PITCH * n).min(WIDEST);
    let x = 960. - width * 0.5;
    let from = x + start;
    let room = width - start - 20.;
    home::surface(g, [x, TOP, width, HIGH], 40.);
    let mut moving = false;
    if dock == 2 {
        let l = Line { x: x + 24., y: TOP + 40., open, row: 1, focused: w.open && w.at == 1, plated: true };
        moving |= line(g, images, &mut rows[1], &PLATE, l, w.cfg, hits, dt);
        let c = g.line(0.16);
        g.rect([from - 26., TOP + 40., 2., 72.], 1., c)
    }
    let r = &mut rows[dock];
    let focused = w.open && w.at == dock;
    let over = (PITCH * n - 20. - room).max(0.);
    let left = PITCH * r.at as f32;
    if focused {
        r.target = r.target.min(left - 60.).max(left + 260. - room)
    }
    r.target = r.target.clamp(0., over);
    moving |= ease(&mut r.scroll, r.target, dt);
    r.prepare_zoom();
    let edge = [from - 14., from + room + 12.];
    if over > 0. {
        g.clip(Some([edge[0], 850., edge[1] - edge[0], 200.]))
    }
    let at = r.at;
    // The one in focus last: its ring and shadow lie over the ones beside it.
    for j in (0..r.items.len()).filter(|j| *j != at).chain([at]) {
        let on = focused && at == j;
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let l = from + PITCH * j as f32 - r.scroll;
        let shown = ((l + TILE[0]).min(edge[1]) - l.max(edge[0])) / TILE[0];
        if shown <= 0. {
            continue;
        }
        let t = &r.items[j];
        let k = 1. + r.zoom[j] * 0.0006;
        let lift = if on && w.editing { 10. } else { 0. };
        let mut q = home::grow_by([l, TOP + 20., TILE[0], TILE[1]], k);
        q[1] -= lift;
        if r.zoom[j] == 0. {
            q[0] = q[0].round()
        }
        let whole = g.alpha;
        g.alpha = whole * (shown * 1.6).min(1.);
        if matches!(t.action, PickApps) {
            surface(g, q, 20. * k, on, Some(0.), w.cfg);
            let c = if on { INK } else { WHITE };
            g.icon("add", [l + 82., TOP + 36., 36., 36.], c);
            g.text("Add apps", [l, TOP + 82., TILE[0], 28.], 20, c, true)
        } else {
            if on && w.editing {
                g.shadow(q, 20. * k, 18., 36., 0.6);
                g.rect(grow(q, 5.), 20. * k + 5., [0.5, 0.7, 1., 1.])
            }
            // One picture for both sizes, so nothing is sent to the GPU while a tile grows.
            if !g.cached(&t.icon) {
                images.want(&t.icon, 240, 135)
            }
            (images.scale, images.bare) = (k, on && w.editing);
            images.card(g, q, t, on && !w.editing, false, 20. * k);
            (images.scale, images.bare) = (1., false)
        }
        g.alpha = whole;
        // Only what is seen can be pointed at: a tile that scrolled away must not take the clicks on the inputs.
        let (a, b) = (q[0].max(edge[0]), (q[0] + q[2]).min(edge[1]));
        hits.push((if over > 0. { [a, q[1], b - a, q[3]] } else { q }, Focus::Body(dock, j)))
    }
    if over > 0. {
        g.clip(None)
    }
    // It goes on from full strength when Quick Settings close, and fades with its app when the focus leaves.
    let shown = if w.named && w.at == dock { 1. } else { r.zoom[at] / 100. };
    if shown > 0. && !w.editing {
        if let Some(t) = r.selected().filter(|t| matches!(t.action, Launch(_))) {
            let name = if t.icon == "@youtube" { "YouTube" } else { &t.title };
            let wide = g.measure(name, 20).min(320.);
            let middle = (from + left - r.scroll + TILE[0] * 0.5).clamp(96. + wide * 0.5, 1824. - wide * 0.5);
            g.shadow_of([middle - wide * 0.5, 844., wide, 16.], 8., 0., 20., [0., 0., 0., 0.45 * shown]);
            g.text(name, [middle - 160., 838., 320., 28.], 20, [1., 1., 1., shown], true)
        }
    }
    moving
}
