//! One header for the launcher and its PC, TV and Anime pages (the owner, 2026-12-23: the dynamic header). "Home" and the button
//! at the edge never move. Going into a page swaps the other words for the page's own, lets an arrow back up slide in before Home,
//! turns the Quick Settings button into the page's settings and opens it for search and refresh, and takes the clock away. Going
//! back plays the same the other way. The words fade over each other, a little apart in time.
use super::*;
use crate::gl::Color;
use crate::model::Page;

/// Seconds from one page's header to the next one's: quick at first, about 0.32 in all.
const TIME: f32 = 0.31;
/// Search and refresh, beside the settings button.
const STEP: f32 = 50.;
const BUTTON: f32 = 46.;

/// The header's measures in each layout of Home.
#[derive(Clone, Copy, Default, PartialEq)]
struct Size {
    y: f32,
    h: f32,
    text: u16,
    pad: f32,
    inset: f32,
    /// Where the button at the right ends; at the left it starts as far from that edge.
    edge: f32,
    /// A line under the tab that is on, not a lighter field behind it.
    line: bool,
}
fn size(layout: &str, glass: bool) -> Size {
    let (y, h, text, pad, inset, edge, line) = match layout {
        "crimson" => (44., 60., 22, 24., 6., 1824., true),
        "tempest" => (48., 56., 20, 22., 6., 1824., true),
        _ if glass => (34., 52., 20, 22., 6., 1864., false),
        _ => (34., 60., 20, 26., 7., 1864., false),
    };
    Size { y, h, text, pad, inset, edge, line }
}
/// A word after Home: its text, where it starts from Home's left edge, and its width.
#[derive(Clone, PartialEq)]
struct Word(String, f32, f32);
#[derive(Clone, Default, PartialEq)]
struct Shape {
    words: Vec<Word>,
    /// One of the pages behind the launcher.
    sub: bool,
    /// It starts with the arrow.
    arrow: bool,
    /// Header mode Blend: without glass.
    plain: bool,
    line: bool,
    home: bool,
    /// The button for the hidden apps.
    extra: bool,
    /// The word that is on: 0 for Home, then the others.
    chosen: Option<usize>,
}
impl Shape {
    fn end(&self, home: f32) -> f32 {
        self.words.last().map_or(home, |w| w.1 + w.2)
    }
}
#[derive(Default)]
pub(in crate::shell) struct Bar {
    size: Size,
    /// Where Home starts and how wide it is.
    home: (f32, f32),
    button: Rect,
    left: bool,
    merged: bool,
    clock: f32,
    now: Shape,
    old: Shape,
    /// From the old header (0) to the new one (1).
    t: f32,
    started: bool,
    /// How far the words of a page with many of them are moved, so the one under focus shows.
    shift: f32,
}
/// How the large clock stands while it comes or goes: its strength, that of its small line, which leaves first, and its place.
#[derive(Clone, Copy)]
pub(in crate::shell) struct Large {
    pub alpha: f32,
    pub line: f32,
    pub aside: f32,
    pub right: bool,
}
impl Large {
    pub(super) const REST: Self = Self { alpha: 1., line: 1., aside: 0., right: false };
}
/// How the page that draws the header looks, and what else stands in it.
#[derive(Clone, Copy)]
pub(in crate::shell) struct Dress<'a> {
    pub bar: &'a Bar,
    pub cfg: &'a Value,
    pub clock: &'a clock::Clock,
    /// The page's own letters, chosen again afterwards: the header has the launcher's.
    pub font: &'a str,
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn part(t: f32, from: f32, to: f32) -> f32 {
    smooth((t - from) / (to - from))
}
/// How far the word `i` has come at this point; one that leaves goes the same way backwards.
fn turn(t: f32, i: usize) -> f32 {
    let from = 0.34 + 0.03 * i.min(6) as f32;
    part(t, from, from + 0.42)
}
/// The hidden apps stand beside the Quick Settings button.
fn extra(row: &Row) -> bool {
    row.items.len() > 2 && row.items[row.items.len() - 2].glyph == "hidden"
}
/// The launcher's words end here.
pub(in crate::shell) fn words(row: &Row) -> usize {
    row.items.len() - 1 - usize::from(extra(row))
}
/// Where in the row its three buttons start: after the words, before a layout's own chips.
fn tools(row: &Row) -> usize {
    row.items.iter().position(|t| matches!(t.action, Channel(_))).unwrap_or(row.items.len()).saturating_sub(3)
}
/// The next place to the left or right as the viewer sees them: with the button at the left the row starts there.
pub(in crate::shell) fn beside(row: &Row, sub: bool, left: bool, dir: i32) -> usize {
    let words = if sub { tools(row) } else { words(row) };
    let end = if sub { words + 3 } else { row.items.len() };
    // A layout's own chips stand in a line below.
    if row.at >= end {
        return step(row.at, dir, row.items.len());
    }
    if !left {
        return step(row.at, dir, end);
    }
    let order: Vec<usize> = if sub { [words + 2, words, words + 1].into_iter().chain(0..words).collect() } else { (words..end).rev().chain(0..words).collect() };
    let at = order.iter().position(|i| *i == row.at).unwrap_or(0);
    order[step(at, dir, order.len())]
}

impl Bar {
    /// Measures the header of this page and moves on from the one before.
    pub(super) fn aim(&mut self, g: &mut Gpu, row: &mut Row, data: &Data, page: Page, clock: &clock::Clock, (plain, line, focused): (bool, bool, bool), dt: f32) -> bool {
        let cfg = get(data, "settings");
        let layout = layout_of(cfg, "home");
        let s = size(layout, glass_layout(look(data, "home")));
        let sub = crate::model::subpage(cfg, page);
        self.left = crate::model::bar_left(cfg);
        self.merged = cfg["clockMerged"] == true;
        g.select_font("");
        let wide = |g: &mut Gpu, text: &str| g.measure(text, s.text) + 2. * s.pad;
        let tabs = crate::model::header(cfg);
        let tabs = &tabs.items[..tabs.items.len() - 1];
        let total: f32 = tabs.iter().map(|t| wide(g, &t.title) + 4.).sum::<f32>() - 4. + 2. * s.inset;
        self.button = [if self.left { 1920. - s.edge } else { s.edge - s.h }, s.y, s.h, s.h];
        self.clock = if self.merged { home::clock_width(g, cfg, clock) - if self.left { 6. } else { 10. } } else { 0. };
        let mut x = if layout == "tempest" && !crate::model::dynamic(cfg) {
            let end = if self.left { s.edge } else { self.button[0] - 16. };
            let room = if self.merged && !self.left { self.clock + total } else { total };
            end - total.max(room)
        } else {
            (1920. - total) * 0.5
        };
        if self.merged && self.left {
            x = x.max(self.button[0] + s.h + self.clock + 16.)
        }
        let first = wide(g, "Home");
        self.home = (x + s.inset, first);
        self.size = s;
        let arrow = sub && crate::model::arrow(row);
        let skip = usize::from(arrow) + 1;
        let words = if sub { skip..tools(row).max(skip) } else { 1..words(row) };
        let on = |t: &Tile| if sub { t.checked } else { matches!(t.action, Go(p) if p == page) };
        let chosen = row.items[words.start - 1..words.end].iter().position(on);
        let mut at = first + 4.;
        let words = words
            .map(|j| {
                let w = wide(g, &row.items[j].title);
                let word = Word(row.items[j].title.clone(), at, w);
                at += w + 4.;
                word
            })
            .collect();
        let next = Shape { words, sub, arrow, plain, line: if sub { line } else { s.line }, home: page == Page::Home, extra: !sub && extra(row), chosen };
        if !self.started {
            (self.started, self.t) = (true, 1.);
            self.old = next.clone();
            self.now = next
        } else if next != self.now {
            // Turning round half way goes back the same way.
            if self.t < 1. && next == self.old {
                std::mem::swap(&mut self.old, &mut self.now);
                self.t = 1. - self.t
            } else {
                self.old = std::mem::replace(&mut self.now, next);
                self.t = 0.
            }
        } else if self.t < 1. {
            // A slow first frame of a page must not eat the movement.
            self.t = (self.t + dt.min(1. / 30.) / TIME * (1.9 - 1.5 * self.t)).min(1.)
        }
        let mut moving = self.t < 1.;
        row.prepare_zoom();
        for j in 0..row.zoom.len() {
            moving |= ease(&mut row.zoom[j], if focused && j == row.at { 100. } else { 0. }, dt)
        }
        // More words than fit pass under the tools; the one under focus shows whole.
        let over = (self.now.end(first) - self.room()).max(0.);
        let goal = match row.at.checked_sub(skip).and_then(|i| self.now.words.get(i)) {
            Some(w) if over > 0. && focused => self.shift.max(w.1 + w.2 + 40. - self.room()).min(w.1 - first - 40.).clamp(0., over),
            _ if focused || over == 0. => 0.,
            _ => self.shift.min(over),
        };
        moving | ease(&mut self.shift, goal, dt)
    }
    /// How wide Home and the words may be before the tools begin.
    fn room(&self) -> f32 {
        let end = if self.left { self.size.edge } else { self.button[0] - if self.now.sub { 2. * STEP } else { self.clock } - 14. };
        end - self.size.inset - self.home.0
    }
    /// What the header leaves free for the name of a list: left of the words.
    pub(super) fn beside(&self) -> (f32, f32) {
        let start = if self.left { self.button[0] + self.size.h + 2. * STEP + 24. } else { 96. };
        (start, self.home.0 - self.size.inset - BUTTON - 32.)
    }
    /// How much of a page behind the launcher the header is by now.
    fn sub(&self) -> f32 {
        mix(f32::from(self.old.sub), f32::from(self.now.sub), smooth(self.t))
    }
    /// How much of the arrow back to the launcher shows.
    fn arrow(&self) -> f32 {
        mix(f32::from(self.old.arrow), f32::from(self.now.arrow), smooth(self.t))
    }
    /// How much of the clock still shows, and how far it has moved towards its edge of the screen.
    fn time(&self) -> (f32, f32) {
        let gone = part(self.sub(), 0., 1.);
        (1. - gone, 22. * gone * if self.left { 1. } else { -1. })
    }
    /// Where a word stands now (from Home's left edge), how strong it is and how far off its line: `now` for the header that comes.
    fn place(&self, now: bool, i: usize) -> (f32, f32, f32) {
        // They come from below on the way in, and from above on the way back up.
        let way = if self.now.sub { 12. } else { -12. };
        let (own, other) = if now { (&self.now, &self.old) } else { (&self.old, &self.now) };
        let w = &own.words[i];
        if let Some(o) = other.words.iter().find(|o| o.0 == w.0) {
            return (mix(w.1, o.1, if now { 1. - smooth(self.t) } else { smooth(self.t) }), 1., 0.);
        }
        let alpha = turn(if now { self.t } else { 1. - self.t }, i);
        (w.1, alpha, if now { way } else { -way } * (1. - alpha))
    }
    /// Every word on screen, for the check that turning round moves none of them.
    #[cfg(feature = "diagnostics")]
    pub(in crate::shell) fn words(&self) -> Vec<(String, [f32; 3])> {
        let all = |now: bool, s: &Shape| (0..s.words.len()).map(|i| (s.words[i].0.clone(), self.place(now, i).into())).collect::<Vec<_>>();
        let mut v = all(true, &self.now);
        v.extend(all(false, &self.old).into_iter().filter(|w| !self.now.words.iter().any(|n| n.0 == w.0)));
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v.push(("end".into(), [mix(self.old.end(self.home.1), self.now.end(self.home.1), smooth(self.t)), self.sub(), 0.]));
        v
    }
    /// How much of a launcher page's name shows, which stands where the large clock did.
    pub(super) fn name(&self) -> f32 {
        if self.t < 1. && self.old.home && self.size.line && !self.merged { part(self.t, 0.5, 1.) } else { 1. }
    }
    #[cfg(feature = "diagnostics")]
    pub(in crate::shell) fn on_glass(&self) -> bool {
        self.t >= 1. && !self.now.plain
    }
    /// Where the clock and the button stand on Home, for the inputs beside them.
    pub(super) fn corners(&self, g: &mut Gpu, cfg: &Value, clock: &clock::Clock) -> still::Corners {
        let (s, b) = (self.size, self.button);
        g.select_font("");
        let w = home::clock_room(g, cfg, clock);
        // In one piece with the button its place changes with the digits as well.
        let more = if self.merged { w - home::clock_width(g, cfg, clock) } else { 0. };
        let clock = (!self.merged).then_some([if self.left { s.edge - w } else { 1920. - s.edge }, s.y, w, s.h]);
        let hidden = if self.now.extra { STEP + 8. } else { 0. };
        let wide = s.h + self.clock;
        let wide = wide + hidden + more;
        let button = [if self.left { b[0] } else { b[0] - self.clock - hidden - more }, s.y, wide, s.h];
        let start = self.home.0 - s.inset;
        still::Corners { clock, button, knob: b[0] + s.h * 0.5, words: [start, self.home.0 + self.now.end(self.home.1) + s.inset], middle: self.middle(), left: self.left }
    }
    /// The middle of its line.
    pub(super) fn middle(&self) -> f32 {
        self.size.y + self.size.h * 0.5
    }
    /// The large clock of Blue Crimson's and Tempest's Home: how much of it shows, and whether it stands at the right.
    pub(super) fn large_clock(&self) -> Option<Large> {
        let shown = self.now.home || self.t < 1. && self.old.home;
        let (mut alpha, aside) = self.time();
        // To Apps the header stays the launcher's: the clock goes first, then the page's name comes.
        if !self.old.sub && !self.now.sub && self.old.home != self.now.home {
            alpha *= part(if self.now.home { self.t } else { 1. - self.t }, 0.5, 1.)
        }
        let line = 1. - part(self.sub(), 0., 0.3);
        (self.size.line && !self.merged && shown && alpha > 0.).then_some(Large { alpha, line, aside, right: self.left })
    }
}
impl Dress<'_> {
    /// In Blend, over a picture: the words need a shade. It goes under the large clock, which is drawn before the header.
    pub(super) fn shade(&self, g: &mut Gpu) {
        let bar = self.bar;
        let plain = mix(f32::from(bar.old.plain), f32::from(bar.now.plain), smooth(bar.t));
        if plain > 0. {
            let whole = g.alpha;
            g.alpha = whole * plain;
            if bar.now.home { g.wall_shade() } else { g.top_shade() }
            g.alpha = whole
        }
    }
    /// `accent` marks the tab that is on in the text header of a catalog.
    pub(super) fn paint(self, g: &mut Gpu, row: &Row, focused: bool, accent: Color, hits: &mut Vec<(Rect, Focus)>) {
        let Self { bar, cfg, clock, font } = self;
        let (whole, s) = (g.alpha, bar.size);
        let (e, sub) = (smooth(bar.t), bar.sub());
        let plain = mix(f32::from(bar.old.plain), f32::from(bar.now.plain), e);
        let glass = 1. - plain;
        let (home, first) = bar.home;
        g.select_font("");
        // The words' own glass: it opens to the left for the arrow and to the right for the words.
        let arrow = bar.arrow();
        let left = home - s.inset - arrow * (BUTTON + 4.);
        let room = bar.room();
        let end = mix(bar.old.end(first), bar.now.end(first), e).min(room);
        if glass > 0. {
            g.alpha = whole * glass;
            home::surface(g, [left, s.y, home + end + s.inset - left, s.h], s.h * 0.5)
        }
        let r = s.h * 0.5 - s.inset;
        let inside = |x: f32, w: f32| [x, s.y + s.inset, w, s.h - 2. * s.inset];
        let top = s.y + (s.h - BUTTON) * 0.5;
        let kind = |s: &Shape| f32::from(s.line || s.plain);
        let lined = mix(kind(&bar.old), kind(&bar.now), e);
        // One word: its field or line, and its letters.
        let word = |g: &mut Gpu, text: &str, [x, w]: [f32; 2], (alpha, lift): (f32, f32), at: Option<usize>, chosen: f32| {
            if alpha <= 0. && !g.dry {
                return;
            }
            let on = focused && at == Some(row.at);
            let k = 1. + at.and_then(|j| row.zoom.get(j)).map_or(0., |z| z * 0.0004);
            let mut q = inside(x, w);
            q[1] += lift;
            g.alpha = whole * alpha;
            g.zoom = [k, x + w * 0.5, q[1] + q[3] * 0.5, 1.04];
            if on && plain > 0.5 {
                g.rect(q, r, [1., 1., 1., 0.94])
            } else if on {
                g.lit(home::grow_by(q, k), r * k)
            } else if chosen > 0. {
                // A lighter field on the launcher, a line on the pages: one goes as the other comes.
                if lined > 0. {
                    g.alpha = whole * alpha * chosen * lined;
                    g.rect([x + w * 0.5 - 12., q[1] + q[3] - 5., 24., 3.], 1.5, accent)
                }
                if lined < 1. {
                    g.alpha = whole * alpha * chosen * (1. - lined);
                    g.picked(q, r, [1., 1., 1., if g.liquid { 0.20 } else { 0.18 }])
                }
                g.alpha = whole * alpha
            }
            g.text(text, q, s.text, if on { INK } else if chosen > 0.5 { WHITE } else { [1., 1., 1., 0.82] }, true);
            g.zoom = crate::gl::PLAIN_ZOOM
        };
        // Whether a word is on, in the header before and in this one: by its place in each.
        let chosen = |was: Option<usize>, is: Option<usize>| {
            let on = |s: &Shape, i: Option<usize>| f32::from(i.is_some() && s.chosen == i);
            mix(on(&bar.old, was), on(&bar.now, is), e)
        };
        let base = usize::from(bar.now.arrow);
        // The arrow slides out from behind Home.
        let shown = part(arrow, 0.25, 1.);
        if shown > 0. {
            let q = [home - 4. - BUTTON + 16. * (1. - shown), top, BUTTON, BUTTON];
            let on = focused && bar.now.arrow && row.at == 0;
            g.alpha = whole * shown;
            if on {
                g.lit(q, BUTTON * 0.5)
            }
            // It points up: the launcher lies above its pages.
            g.icon("up", [q[0] + 8., q[1] + 7. + 8. * (1. - shown), 30., 30.], if on { INK } else { WHITE });
            if bar.now.arrow {
                hits.push((q, Focus::Body(0, 0)))
            }
        }
        word(g, "Home", [home, first], (1., 0.), Some(base), chosen(Some(0), Some(0)));
        hits.push((inside(home, first), Focus::Body(0, base)));
        // Words of a long row pass under Home and the tools.
        // While they change none stands outside the glass.
        let crowded = bar.t < 1. || bar.now.end(first) > room;
        if crowded {
            g.clip(Some([home + first + 2., s.y - 6., (end - first).max(0.), s.h + 12.]))
        }
        if bar.t < 1. {
            for (i, w) in bar.old.words.iter().enumerate().filter(|(_, w)| !bar.now.words.iter().any(|n| n.0 == w.0)) {
                let (x, alpha, lift) = bar.place(false, i);
                word(g, &w.0, [home + x, w.2], (alpha, lift), None, chosen(Some(i + 1), None))
            }
        }
        for (i, w) in bar.now.words.iter().enumerate() {
            let j = base + 1 + i;
            let was = bar.old.words.iter().position(|o| o.0 == w.0);
            let (x, alpha, lift) = bar.place(true, i);
            let x = home + x - bar.shift;
            word(g, &w.0, [x, w.2], (alpha, lift), Some(j), chosen(was.map(|o| o + 1), Some(i + 1)));
            let (from, to) = (x.max(home + first + 2.), (x + w.2).min(home + room));
            if to > from {
                hits.push((inside(from, to - from), Focus::Body(0, j)))
            }
        }
        if crowded {
            g.clip(None)
        }
        // The clock: beside the words, or in one piece with the button.
        let (time, aside) = bar.time();
        let b = bar.button;
        if !bar.merged && !s.line && time > 0. {
            let w = home::clock_width(g, cfg, clock);
            let x = if bar.left { s.edge - w } else { 1920. - s.edge } + aside;
            if glass > 0. {
                g.alpha = whole * time * glass;
                home::surface(g, [x, s.y, w, s.h], s.h * 0.5)
            }
            g.alpha = whole * time;
            home::clock_in(g, cfg, clock, [x, s.y, s.h])
        }
        // The button: it opens for search and refresh, and closes round the clock again.
        let more = mix(bar.clock, 2. * STEP, sub);
        let pill = [if bar.left { b[0] } else { b[0] - more }, s.y, s.h + more, s.h];
        g.alpha = whole * glass;
        if glass > 0. {
            home::surface(g, pill, s.h * 0.5)
        }
        if bar.merged && time > 0. {
            // The glass closes over it.
            g.alpha = whole * (1. - part(sub, 0., 0.45));
            g.clip(Some([pill[0] + 2., s.y, pill[2] - 4., s.h]));
            home::clock_in(g, cfg, clock, [if bar.left { b[0] + s.h - 6. } else { b[0] - bar.clock }, s.y, s.h]);
            g.clip(None)
        }
        let start = if bar.now.sub { tools(row) } else { row.items.len() - 1 };
        let last = if bar.now.sub { start + 2 } else { start };
        let on = focused && row.at == last;
        let within = if bar.merged { 1. } else { sub };
        g.alpha = whole;
        if on {
            let q = grow(b, mix(2.4, -(s.h - BUTTON) * 0.5, within));
            g.lit(q, q[3] * 0.5)
        }
        let ink = if on { INK } else { WHITE };
        let centre = [b[0] + s.h * 0.5, s.y + s.h * 0.5];
        let glyph = |g: &mut Gpu, name: &str, x: f32, wide: f32, c: Color| g.icon(name, [x - wide * 0.5, centre[1] - wide * 0.5, wide, wide], c);
        // Quick Settings' sliders become the page's own, turning small as they pass.
        g.alpha = whole * (1. - part(sub, 0.3, 0.7));
        glyph(g, "sliders", centre[0], 27. - 5. * sub, ink);
        g.alpha = whole * part(sub, 0.2, 0.6);
        glyph(g, "media-settings", centre[0], 25. + 5. * sub, ink);
        // Beside search and refresh it is one of three.
        hits.push((if bar.now.sub { grow(b, -(s.h - BUTTON) * 0.5) } else { b }, Focus::Body(0, last)));
        // The hidden apps have a button of their own beside it.
        let shown = mix(f32::from(bar.old.extra), f32::from(bar.now.extra), e);
        if shown > 0. {
            let away = (s.h + 10. + more) * if bar.left { 1. } else { -1. };
            let q = [b[0] + away * mix(0.6, 1., shown), s.y, s.h, s.h];
            let on = focused && bar.now.extra && row.at + 1 == last;
            g.alpha = whole * shown;
            if on {
                let q = grow(q, 2.4);
                g.lit(q, q[3] * 0.5)
            } else if glass > 0. {
                g.alpha = whole * shown * glass;
                home::surface(g, q, s.h * 0.5);
                g.alpha = whole * shown
            }
            glyph(g, "hidden", q[0] + s.h * 0.5, 28., if on { INK } else { WHITE });
            if bar.now.extra {
                hits.push((q, Focus::Body(0, last - 1)))
            }
        }
        for (name, j, place) in [("media-refresh", 1, if bar.left { 2. } else { 1. }), ("media-search", 0, if bar.left { 1. } else { 2. })] {
            let come = part(sub, 0.55, 1.);
            if come <= 0. {
                continue;
            }
            // They ride on the edge of the glass as it opens.
            let x = centre[0] + place * STEP * sub * if bar.left { 1. } else { -1. };
            let on = focused && bar.now.sub && row.at == start + j;
            g.alpha = whole * come;
            if on {
                g.lit([x - BUTTON * 0.5, top, BUTTON, BUTTON], BUTTON * 0.5)
            }
            glyph(g, name, x, 30., if on { INK } else { WHITE });
            if bar.now.sub {
                hits.push(([x - BUTTON * 0.5, top, BUTTON, BUTTON], Focus::Body(0, start + j)))
            }
        }
        g.alpha = whole;
        g.select_font(font)
    }
}
