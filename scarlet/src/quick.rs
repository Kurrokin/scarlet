use crate::marks::TabStyle;
use super::*;
use crate::shell::drawer::Drawer;
/// A round button, not a tile.
fn circle(b: &drawer::Button) -> bool {
    b.q[2] == b.q[3]
}

/// The top of Quick Settings without the time: what is left of the date, the weather and the other city stands in lines, the first
/// one larger. With all of them off it is the panel's name.
pub(super) fn untimed(g: &mut Gpu, clock: &clock::Clock, x: f32, mid: f32, room: f32) {
    let mut lines: Vec<(&str, bool)> = [(&clock.quick_date, false), (&clock.quick_temp, !clock.icon.is_empty()), (&clock.quick, false)]
        .into_iter().filter(|l| !l.0.is_empty()).map(|(t, icon)| (t.as_str(), icon)).collect();
    if lines.is_empty() {
        lines.push(("Quick Settings", false))
    }
    // Every further line lifts the block a little off the tiles below.
    let n = (lines.len() - 1) as f32;
    let mut y = mid - 1.5 * n - (32. + 21. * n) * 0.5;
    for (i, (text, icon)) in lines.into_iter().enumerate() {
        let c = [1., 1., 1., if i == 0 { 1. } else { 0.8 }];
        let h = if i == 0 { 32. } else { 21. };
        let side = if i == 0 { 26. } else { 21. };
        let left = if icon { side + 8. } else { 0. };
        if icon {
            g.icon(clock.icon, [x, y + (h - side) * 0.5, side, side], c)
        }
        let size = if i > 0 { 18 } else if g.measure(text, 26) + left > room { 21 } else { 26 };
        g.text(text, [x + left, y, room - left, h], size, c, false);
        y += h
    }
}
/// The widths of tabs that grow and shrink: every one keeps room for its logo, and what is left goes to those that have grown.
pub(in crate::shell) fn spread([x, y, w, h]: Rect, grown: &[f32]) -> Vec<Rect> {
    let n = grown.len();
    // Closed: as wide as the panel's share allows, by how many there are.
    let k = (w / 394.).min(1.9);
    let small = ([w, 96., 64., 56.][n.clamp(1, 4) - 1] * if n == 1 { 1. } else { k.powf(0.9) }).round();
    let free = w - 12. * (n - 1) as f32 - small * n as f32;
    let all = grown.iter().sum::<f32>();
    let mut left = x;
    grown.iter().enumerate().map(|(i, z)| {
        let share = if all > 0.01 { z / all } else { 1. / n as f32 };
        let wide = if i + 1 == n { x + w - left } else { (small + free * share).round() };
        let q = [left, y, wide, h];
        left += wide + 12.;
        q
    }).collect()
}
/// One tab of an input: its logo on a chip of glass, the name where every tab of the row has room for it, and the dot.
pub(super) struct TabLook {
    pub style: TabStyle,
    /// All tabs of the row show their names.
    pub named: bool,
    pub coloured: bool,
    /// It opens the menu that is open now.
    pub open: bool,
    pub on: bool,
}
/// Whether every tab of a row has room for its name.
pub(super) fn named(g: &mut Gpu, tabs: &[(Rect, &drawer::Tab)]) -> bool {
    tabs.iter().all(|(q, t)| {
        let chip = chip(q[3]).0;
        q[2] >= 150. && g.measure(&t.name, if q[3] > 70. { 20 } else { 18 }) + (q[3] - chip) * 0.5 + chip + 10. + 30. <= q[2]
    })
}
/// The logo in a tab of this height: its side and corner.
fn chip(h: f32) -> (f32, f32) {
    if h >= 80. { (44., 14.) } else if h >= 70. { (52., 14.) } else if h >= 62. { (46., 13.) } else if h >= 54. { (42., 12.) } else { (32., 10.) }
}
pub(super) fn tab(g: &mut Gpu, images: &mut Images<'_>, q: Rect, t: &drawer::Tab, l: TabLook) {
    let [x, y, w, h] = q;
    let r = if h >= 80. { 22. } else if h >= 70. { 20. } else if h >= 54. { 18. } else { 16. };
    let c = if l.on { INK } else { WHITE };
    // A picture of the owner's own is no logo that could fill anything.
    let logo = t.art.is_empty() && l.coloured && !t.logo.is_empty();
    if logo && matches!(l.style, TabStyle::Glass | TabStyle::Fill) {
        return filled(g, q, r, t, &l);
    }
    let bare = l.style == TabStyle::Mark;
    let l = TabLook { named: l.named && l.style.names(), ..l };
    if bare && !l.on && !t.here && !l.open {
        // Nothing behind it.
    } else if l.on {
        g.focus(grow(q, 3.), r + 3.)
    } else if t.here || l.open {
        g.switched_on(q, r, [1., 1., 1., 0.26])
    } else {
        g.leaf(q, r)
    }
    let (side, round) = chip(h);
    // Under the logo there is room for a short name only in the highest ones; where names are wanted, in all but the slim ones.
    let always = l.style == TabStyle::Name && !l.named && t.grown < 0.5;
    if always && h < 54. {
        // The dot is above the line of the letters.
        g.text(&t.name, [x + 5., y + 2., w - 10., h], 17, c, true);
        return tail(g, q, t, &l, 0., t.dot.is_some());
    }
    let below = !l.named && l.style.names() && t.grown < 0.5 && (always || h >= 80. && w < 150. && g.measure(&t.name, 16) < w - 14.);
    let (side, round) = if below && h < 80. { if h < 70. { (28., 8.) } else { (40., 12.) } } else { (side, round) };
    // From the middle to the left end as the tab grows.
    let z = if l.named { 1. } else if !l.style.names() { 0. } else { ((t.grown - 0.15) / 0.6).clamp(0., 1.) };
    let left = (h - side) * 0.5;
    // In the narrowest ones the logo makes room for the dot.
    let tight = if w < 70. && t.dot.is_some() { 4. } else { 0. };
    let at = [x + ((w - side) * 0.5 - tight) * (1. - z) + left * z, if !below { y + (h - side) * 0.5 } else if h < 70. { y + 5. } else if h < 80. { y + 6. } else { y + 9. }, side, side];
    if logo && bare {
        if !l.on && !g.black() && !t.here && !l.open {
            // The colours of the brands are close to the glass: a soft shade lifts them off it.
            g.shadow(grow(at, -2.), side * 0.5, 1., 16., 0.42)
        }
        crate::marks::bare(g, t.logo, grow(at, 3.), l.on && !g.black())
    } else if logo {
        crate::marks::draw(g, t.logo, at, round)
    } else {
        let small = grow(at, -side * 0.125);
        if t.art.is_empty() || !g.image(&t.art, small, 0., false) {
            g.icon(t.glyph, small, c);
            images.want(&t.art, 72, 72)
        }
    }
    let seen = if l.named { 1. } else if !l.style.names() { 0. } else { ((t.grown - 0.6) / 0.4).clamp(0., 1.) };
    if seen > 0. {
        let whole = g.alpha;
        g.alpha *= seen;
        let from = x + left + side + 10.;
        let room = (x + w - 30. - from).max(0.);
        let two = h >= 54.;
        g.text(&t.name, [from, if two { y + h * 0.5 - 23. } else { y }, room, if two { 24. } else { h }], if h > 70. { 20 } else { 18 }, c, false);
        if two {
            g.text(&t.state, [from, y + h * 0.5 + 1., room, 20.], 16, if l.on { INK } else { [1., 1., 1., 0.78] }, false)
        }
        g.alpha = whole
    }
    if below {
        let low = if h < 70. { 33. } else if h < 80. { 47. } else { 58. };
        g.text(&t.name, [x + 4., y + low, w - 8., 20.], 16, c, true)
    }
    tail(g, q, t, &l, z, tight > 0.)
}
/// The dot of a tab, and the line under the one whose menu is open.
fn tail(g: &mut Gpu, [x, y, w, h]: Rect, t: &drawer::Tab, l: &TabLook, z: f32, tight: bool) {
    if let Some([red, green, blue, _]) = t.dot {
        let k = if l.on && !g.black() { 0.6 } else { 1. };
        let size = 8. + 2. * z;
        // From the corner to the right end.
        let edge = if tight { 5. } else { 9. };
        let q = [x + w - (edge + (12. - edge) * z) - size, y + edge + (h * 0.5 - size * 0.5 - edge) * z, size, size];
        g.rect(q, size * 0.5, [red * k, green * k, blue * k, 1.])
    }
    if l.open {
        let c = if l.on && !g.black() { INK } else { g.accent() };
        g.rect([x + (w - 28.) * 0.5, y + h - 4., 28., 3.], 1.5, c)
    }
}
/// A tab that is the logo's own tile from edge to edge, as glass or in plain colour. A frame around it is the focus.
fn filled(g: &mut Gpu, q: Rect, r: f32, t: &drawer::Tab, l: &TabLook) {
    let [x, y, w, h] = q;
    if l.on {
        g.focus(grow(q, 4.), r + 4.)
    }
    let glass = l.style == TabStyle::Glass;
    crate::marks::fill(g, t.logo, q, r, glass, l.on);
    if let Some(c) = t.dot {
        let (s, edge) = if w < 70. { (8., 5.) } else { (9., 8.) };
        let at = [x + w - edge - s, y + edge, s, s];
        // A dark ring: green stands on green too.
        g.coloured(|g| {
            g.rect(grow(at, 2.), s * 0.5 + 2., [0., 0., 0., 0.62]);
            g.rect(at, s * 0.5, c)
        })
    }
    if l.open {
        let c = if crate::marks::pale(t.logo) { INK } else { WHITE };
        g.coloured(|g| g.rect([x + (w - 28.) * 0.5, y + h - 6., 28., 3.], 1.5, c))
    }
}
/// The way back, at the top left of what was opened from Quick Settings (Launcher settings > Quick Settings > Back arrow).
pub(super) fn arrow(g: &mut Gpu, q: Rect, icon: f32, on: bool) {
    let r = q[2] * 0.5;
    if on { g.focus(grow(q, 2.9), r + 2.9) } else { g.leaf(q, r) }
    let c = if on { INK } else { WHITE };
    g.icon("media-back", [q[0] + (q[2] - icon) * 0.5, q[1] + (q[3] - icon) * 0.5, icon, icon], c)
}
/// The five steps of the size of Quick Settings, in one of three styles.
fn steps(g: &mut Gpu, [x, y, w, h]: Rect, step: usize, style: &str, on: bool, held: bool) {
    let (rest, full) = if held { ([1., 1., 1., 0.34], WHITE) } else { g.track(on) };
    let mid = y + h * 0.5;
    let at = |i: usize| x + (w - 12.) * i as f32 / 4. + 6.;
    match style {
        // Five bars that rise, as the signal of a network.
        "steps" => {
            let wide = (w - 4. * 8.) / 5.;
            for i in 0..5 {
                let high = 10. + 5. * i as f32;
                g.rect([x + i as f32 * (wide + 8.), mid + 15. - high, wide, high], 4., if i < step { full } else { rest })
            }
        }
        // Five beads on a string; the one in use is large.
        "beads" => {
            g.rect([x + 6., mid - 1.5, w - 12., 3.], 1.5, rest);
            g.rect([x + 6., mid - 1.5, at(step - 1) - x - 6., 3.], 1.5, full);
            for i in 0..5 {
                let r = if i + 1 == step { 11. } else { 5. };
                g.rect([at(i) - r, mid - r, 2. * r, 2. * r], r, if i < step { full } else { rest })
            }
        }
        // A bar with a knob, and a mark for each step.
        _ => {
            g.rect([x, mid - 6., w, 12.], 6., rest);
            g.rect([x, mid - 6., at(step - 1) - x + 6., 12.], 6., full);
            for i in (0..5).filter(|i| i + 1 != step) {
                g.rect([at(i) - 2., mid - 2., 4., 4.], 2., if i < step { rest } else { full })
            }
            let k = at(step - 1);
            if !on && !held {
                g.shadow([k - 13., mid - 13., 26., 26.], 13., 2., 6., 0.3)
            }
            g.rect([k - 13., mid - 13., 26., 26.], 13., if on && !held { full } else { WHITE })
        }
    }
}
const DOT: &str = " · ";
/// The sizes of that line: larger in the original menu, which has the room.
struct Strip {
    size: u16,
    small: u16,
    round: f32,
    pad: f32,
    gap: f32,
}
impl Strip {
    fn of(high: f32) -> Self {
        if high > 30. {
            Self { size: 20, small: 19, round: 10., pad: 10., gap: 7. }
        } else {
            Self { size: 17, small: if high > 27. { 16 } else { 15 }, round: 8., pad: 8., gap: 5. }
        }
    }
    /// Without boxes a dot stands between the words, as in the words before them.
    fn plain(mut self, g: &mut Gpu, line: &crate::shell::signal::Line) -> Self {
        if !line.boxes {
            (self.pad, self.small, self.gap) = (0., self.size, g.measure(DOT, self.size))
        }
        self
    }
    fn lead(&self, line: &crate::shell::signal::Line) -> f32 {
        if line.boxes { 12. } else { self.gap }
    }
    fn mark(&self, g: &mut Gpu, m: &crate::shell::signal::Mark, short: bool) -> f32 {
        let words = if short { &m.short } else { &m.text };
        let icon = if m.glyph.is_empty() { 0. } else { 20. };
        let text = if words.is_empty() { 0. } else { g.measure(words, self.small) + if icon > 0. { 6. } else { 0. } };
        icon + text + 2. * self.pad
    }
    /// Shorter words, one after another, until all have room; then the last ones go. Never a cut one. With them: how many are shown,
    /// and how wide the line gets.
    fn fit(&self, g: &mut Gpu, line: &crate::shell::signal::Line, room: f32) -> (Vec<bool>, usize, f32) {
        let start = if line.text.is_empty() { 0. } else { g.measure(&line.room, self.size) + self.lead(line) };
        let mut short = vec![false; line.marks.len()];
        let mut shown = line.marks.len();
        loop {
            let mut wide = start;
            for (i, m) in line.marks.iter().take(shown).enumerate() {
                wide += self.mark(g, m, short[i]) + self.gap
            }
            wide -= if shown > 0 { self.gap } else { self.lead(line).min(start) };
            // Half a pixel is the rounding of who measured it before.
            if wide - 0.5 <= room || shown == 0 {
                return (short, shown, wide);
            }
            match line.order.iter().find(|i| !short[**i]) {
                Some(i) => short[*i] = true,
                None => shown -= 1,
            }
        }
    }
}
/// How wide the line is that `strip` draws, up to `room`.
pub(super) fn strip_width(g: &mut Gpu, line: &crate::shell::signal::Line, room: f32, high: f32) -> f32 {
    Strip::of(high).plain(g, line).fit(g, line, room).2.min(room)
}
/// One line about the picture on the screen. Its numbers keep their room, so the marks after them stand still.
pub(super) fn strip(g: &mut Gpu, q: Rect, line: &crate::shell::signal::Line) {
    let s = Strip::of(q[3]).plain(g, line);
    let (size, small) = (s.size, s.small);
    if !line.text.is_empty() {
        let c = if line.boxes || line.marks.is_empty() { [1., 1., 1., if line.marks.is_empty() { 0.84 } else { 0.95 }] } else { crate::shell::signal::PLAIN };
        g.text(&line.text, q, size, c, false)
    }
    let mut x = q[0] + if line.text.is_empty() { 0. } else { g.measure(&line.room, size) + s.lead(line) };
    // Where the words before end: a dot stands in the middle, also where a number leaves a little room.
    let mut end = q[0] + g.measure(&line.text, size);
    let (short, shown, _) = s.fit(g, line, q[2]);
    for (i, m) in line.marks.iter().take(shown).enumerate() {
        let w = s.mark(g, m, short[i]);
        let c = [x, q[1] + 0.5, w, q[3] - 1.];
        let [r, gr, b, _] = m.colour;
        if !line.boxes {
            if i > 0 || !line.text.is_empty() {
                g.text("·", [end, q[1], x - end, q[3]], size, m.colour, true)
            }
            end = x + w
        } else {
            if q[3] > 30. {
                g.coloured(|g| g.rect(c, s.round, [r, gr, b, 0.12]))
            } else {
                g.rect(c, s.round, [0., 0., 0., 0.30])
            }
            g.outline(c, s.round, [r, gr, b, 0.42], 0.)
        }
        let mut left = x + s.pad;
        if !m.glyph.is_empty() {
            g.icon(m.glyph, [left, c[1] + (c[3] - 20.) * 0.5, 20., 20.], m.colour);
            left += 26.
        }
        g.text(if short[i] { &m.short } else { &m.text }, [left, c[1], w, c[3]], small, m.colour, false);
        x += w + s.gap
    }
}
fn surface(g: &mut Gpu, images: &mut Images<'_>, d: &Drawer, clock: &clock::Clock, (x, from): (f32, f32)) {
    let [_, _, width, height] = d.place();
    g.glass([x, from, width, height], if d.deck { 36. } else { 34. });
    let pinned = d.pinned();
    g.clip(Some([x, from + 1., width, height - 2. - pinned]));
    // The clock stands; what scrolls has its own place.
    let y = from;
    let body = from - d.offset;
    if d.deck && clock.quick_time.is_empty() {
        untimed(g, clock, x + 28., y + 68., 290.)
    } else if d.deck {
        g.text(&clock.quick_time, [x + 28., y + 24., 290., 60.], 56, WHITE, false);
        g.text(&clock.quick_date, [x + 28., y + 88., 290., 26.], 20, WHITE, false);
        let mut top = y + if clock.quick_date.is_empty() { 88. } else { 116. };
        if !clock.quick_temp.is_empty() {
            let icon = !clock.icon.is_empty();
            if icon {
                g.icon(clock.icon, [x + 28., top + 1., 22., 22.], [1., 1., 1., 0.8])
            }
            g.text(&clock.quick_temp, [x + if icon { 58. } else { 28. }, top, 200., 24.], 18, [1., 1., 1., 0.8], false);
            top += 24.
        }
        g.text(&clock.quick, [x + 28., top, 290., 24.], 18, [1., 1., 1., 0.8], false)
    } else if y + 95. > 28. && clock.quick_time.is_empty() {
        untimed(g, clock, x + 29., y + 52., d.buttons.first().map_or(330., |b| b.q[0]) - 41.)
    } else if y + 95. > 28. {
        // Three buttons share this line: a second city stands below it, where its name has room.
        let mid = y + if clock.quick.is_empty() { 52. } else { 42. };
        let cw = g.measure(&clock.quick_time, 40);
        g.text(
            &clock.quick_time,
            [x + 29., mid - 29., cw + 1., 58.],
            40,
            WHITE,
            false,
        );
        g.text(&clock.quick, [x + 29., y + 68., 388., 22.5], 18, [1., 1., 1., 0.8], false);
        let details = [&clock.quick_date, &clock.quick_temp];
        let mut top = mid - 11.25 * details.iter().filter(|t| !t.is_empty()).count() as f32;
        let max_w = d.buttons.first().map_or(289., |b| b.q[0]) - cw - 45.;
        for (i, text) in details.into_iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            let w = if i == 1 && !clock.icon.is_empty() {
                g.icon(
                    clock.icon,
                    [x + 41. + cw, top + 0.75, 21., 21.],
                    [1., 1., 1., 0.8],
                );
                27.
            } else {
                0.
            };
            g.text(
                text,
                [x + 41. + cw + w, top, max_w - w, 22.5],
                18,
                if i == 0 { WHITE } else { [1., 1., 1., 0.8] },
                false,
            );
            top += 22.5;
        }
    }
    let whole = g.alpha;
    let mut below = false;
    for (i, b) in d.buttons.iter().enumerate().filter(|(_, b)| b.tab.is_none()) {
        let [l, t, w, h] = b.q;
        let stands = d.stands(b);
        if !stands && !std::mem::replace(&mut below, true) {
            // From here on under the clock. Those beside it come first in the list.
            let top = d.top();
            g.clip(Some([x, from + top, width, height - 1. - pinned - top]));
            row(g, images, d, [x, body], whole, [from, height - 1. - pinned]);
        }
        let q = [x + l, if stands { y } else { body } + t, w, h];
        if q[1] + h < from || q[1] > from + height {
            continue;
        }
        g.alpha = whole * d.cut(q[1], h, from + height - 1. - pinned);
        let on = d.at == i && !g.unlit;
        // The wallpaper icon after OK: ◀ ▶ belong to it now.
        let held = on && d.adjusting && b.id == "wallTop";
        let c = if on && !held { INK } else { WHITE };
        let bg = if held {
            g.look.skin.map(|s| s.on).or(g.look.on).unwrap_or([0.239, 0.545, 1., 1.])
        } else if on {
            [1., 1., 1., 0.94]
        } else if let Some(on) = g.look.on.filter(|_| b.on) {
            on
        } else if let Some(skin) = g.look.skin.filter(|_| b.on) {
            if circle(b) { skin.on } else { skin.chosen }
        } else if b.on && circle(b) {
            [0.239, 0.545, 1., 1.]
        } else if b.on && b.id == "dashboard" {
            [0.157, 0.388, 0.718, 1.]
        } else if b.on && (g.liquid || g.midnight) {
            [1., 1., 1., 0.26]
        } else {
            g.soft()
        };
        if on && d.moving {
            g.rect(
                grow(q, 5.),
                if circle(b) { 34. } else { 25. },
                [0.5, 0.7, 1., 1.],
            );
        }
        if circle(b) {
            // Whole pixels where the corners are square.
            let r = grow(q, if !on { 0. } else if d.square { 3. } else { 2.9 });
            if b.id == "profile" {
                if on && g.midnight {
                    g.ring(r, 32.)
                } else if on {
                    g.rect(grow(r, 3.), 36., WHITE);
                }
                g.rect(r, 32., d.avatar_color);
                g.avatar(&d.avatar, r, 24);
            } else if b.id.starts_with("app:") {
                if on && g.midnight {
                    g.ring(r, 32.)
                } else if on {
                    g.rect(grow(r, 3.), 36., WHITE);
                }
                g.rect(r, 32., [0.094, 0.094, 0.094, 1.]);
                if !g.image(&b.art, r, 32., true) {
                    images.want(&b.art, APP.0, APP.1);
                    if let Some(ch) = b.title.chars().next() {
                        g.text(&ch.to_string(), r, 22, WHITE, true);
                    }
                }
            } else {
                if held {
                    g.rect(grow(r, 3.), 36., WHITE)
                } else if on {
                    g.ring(r, 32.)
                }
                if on && g.liquid && !g.midnight {
                    g.halo(r, 32., 8., 22., 0.26)
                }
                if on {
                    g.rect(r, 32., bg)
                } else if b.on && g.black() {
                    g.on_disc(r, 32., bg, &b.icon, 16. * w / 58.)
                } else if b.on {
                    g.picked(r, 32., bg)
                } else {
                    g.leaf_of(r, 32., bg)
                }
                if held {
                    g.text("◀ ▶", r, 19, c, true)
                } else if on || !b.on || !g.black() {
                    g.icon(&b.icon, grow(q, -16. * w / 58.), c)
                }
            }
        } else if b.id == "sizeBar" {
            size_bar(g, b, q, d, on)
        } else if b.id == "quickSize" {
            size_tile(g, b, q, d, on)
        } else if b.id == "brightness" {
            if on {
                g.ring(q, 22.)
            }
            if on {
                g.lit(q, 22.)
            } else {
                g.leaf_of(q, 22., bg)
            }
            let round = [q[0] + 18., q[1] + (h - 42.) / 2., 42., 42.];
            let rest = g.faint();
            g.rect(round, 21., if on { [0., 0., 0., 0.1] } else { rest });
            g.icon("sun", grow(round, -9.), c);
            let track = [q[0] + 74., q[1] + (h - 12.) / 2., w - 146., 12.];
            let (rest, full) = g.track(on);
            g.rect(track, 6., rest);
            let length = b.note.parse::<u8>().unwrap_or(0).min(100) as f32 * track[2] / 100.;
            if length > 0. {
                g.rect(
                    [track[0], track[1], length, 12.],
                    6f32.min(length / 2.),
                    full,
                );
            }
            g.text(&b.note, [q[0] + w - 58., q[1], 40., h], 18, c, true);
        } else {
            let wide = w > 200.;
            let face = if on {
                [q[0] - w * 0.015, q[1] - h * 0.015, w * 1.03, h * 1.03]
            } else {
                q
            };
            if on {
                g.ring(face, 22.)
            }
            if on {
                if g.liquid && !g.midnight {
                    g.halo(face, 22., 8., 22., 0.26)
                }
                g.rect(face, 22., bg)
            } else if b.on {
                g.switched_on(face, 22., bg)
            } else {
                g.leaf_of(face, 22., bg)
            }
            let ico = [q[0] + 12., q[1] + (h - 42.) / 2., 42., 42.];
            if b.on {
                g.on_disc(ico, 21., [0.239, 0.545, 1., 1.], &b.icon, 9.)
            } else {
                let rest = if on { [0., 0., 0., 0.1] } else { g.faint() };
                g.rect(ico, 21., rest);
                g.icon(&b.icon, grow(ico, -9.), c)
            }
            let x = q[0] + 64.;
            let picture = b.id == "pictureCycle";
            let two = b.note.contains('\n');
            let arrows = wide && (picture || (b.id == "wallpaperCycle" && d.adjusting));
            let width = w - 76. - if arrows { 58. } else { 0. };
            let line = q[1] + h * 0.5 - if two { 32. } else { 22. };
            g.text(&b.title, [x, line, width, 23.], 18, c, false);
            for (j, note) in b.note.lines().enumerate() {
                g.text(
                    note,
                    [
                        x,
                        line + 24. + j as f32 * 19.,
                        width,
                        if picture { 24. } else { 20. },
                    ],
                    if picture { 19 } else { 17 },
                    if on { INK } else { SUB },
                    false,
                );
            }
            if arrows {
                g.text("◀ ▶", [q[0] + w - 69., q[1], 58., h], 19, c, true);
            }
        }
    }
    g.alpha = whole;
    let hint = if d.moving {
        "◀ ▶ ▲ ▼ move it  ·  OK puts it here"
    } else if d.adjusting || d.sizing {
        d.adjust_hint()
    } else if g.unlit {
        ""
    } else {
        &d.buttons[d.at].hint
    };
    g.clip(None);
    g.text(
        hint,
        if d.deck { [x + 340., from + height - 44., 748., 28.] } else { [x + 22., 28. + height - 46., 396., 24.] },
        if d.deck { 18 } else { 17 },
        [1., 1., 1., 0.85],
        !d.deck,
    );
}

/// The tabs of the inputs: `at` is the panel's corner, `[from, height]` what of it is seen.
pub(super) fn row(g: &mut Gpu, images: &mut Images<'_>, d: &Drawer, at: [f32; 2], whole: f32, [from, height]: [f32; 2]) {
    let places = d.tab_places();
    let tabs: Vec<(Rect, &drawer::Tab)> = d.buttons.iter().filter_map(|b| b.tab.as_ref()).zip(places).map(|(t, [l, t_, w, h])| ([at[0] + l, at[1] + t_, w, h], t)).collect();
    if tabs.is_empty() || tabs[0].0[1] + tabs[0].0[3] < from {
        return;
    }
    let all = !d.dynamic && d.look.names() && named(g, &tabs);
    let lit = d.buttons.get(d.at).and_then(|b| b.tab.as_ref()).filter(|_| !g.unlit).map(|t| t.id.clone());
    for (q, t) in tabs {
        g.alpha = whole * d.cut(q[1], q[3], from + height);
        let on = lit.as_ref() == Some(&t.id);
        // Where the logo covers the tab, the line under it says which one is on the screen.
        let filled = d.coloured && matches!(d.look, TabStyle::Glass | TabStyle::Fill);
        tab(g, images, q, t, TabLook { style: d.look, named: all, coloured: d.coloured, open: filled && t.here, on })
    }
    g.alpha = whole
}
/// The surface under the slider of the size: like brightness, and blue while the arrows belong to it.
fn size_ground(g: &mut Gpu, q: Rect, r: f32, on: bool, held: bool) {
    if held {
        let blue = g.look.skin.map(|s| s.on).or(g.look.on).unwrap_or([0.239, 0.545, 1., 1.]);
        g.rect(grow(q, 3.), r + 3., WHITE);
        g.rect(q, r, blue)
    } else if on {
        g.focus(q, r)
    } else {
        g.leaf(q, r)
    }
}
pub(super) fn size_bar(g: &mut Gpu, b: &drawer::Button, q: Rect, d: &Drawer, on: bool) {
    let [x, y, w, h] = q;
    let held = on && d.sizing;
    size_ground(g, q, 22., on, held);
    let c = if on && !held { INK } else { WHITE };
    // In Blue Crimson's card as the brightness above it.
    let (side, at) = if d.card { (44., 14.) } else { (42., 18.) };
    let round = [x + at, y + (h - side) * 0.5, side, side];
    let rest = if held { [1., 1., 1., 0.2] } else if on { [0., 0., 0., 0.1] } else { g.faint() };
    g.rect(round, side * 0.5, rest);
    g.icon("size", grow(round, if d.card { -10. } else { -9. }), c);
    let step = b.note.parse().unwrap_or(4usize).clamp(1, 5);
    steps(g, [x + 74., y, w - 146., h], step, d.style, on, held);
    if d.card { g.text(&b.note, [x + w - 62., y, 52., h], 22, c, true) } else { g.text(&b.note, [x + w - 58., y, 40., h], 18, c, true) }
}
/// The large tile for it: the same five steps with their name, as wide as the tile.
pub(super) fn size_tile(g: &mut Gpu, b: &drawer::Button, q: Rect, d: &Drawer, on: bool) {
    let [x, y, w, h] = q;
    let held = on && d.sizing;
    // The surface grows a little under the focus, what stands on it does not.
    size_ground(g, if on { [x - w * 0.015, y - h * 0.015, w * 1.03, h * 1.03] } else { q }, 22., on, held);
    let c = if on && !held { INK } else { WHITE };
    let round = [x + 12., y + (h - 42.) * 0.5, 42., 42.];
    let disc = if held { [1., 1., 1., 0.2] } else if on { [0., 0., 0., 0.1] } else { g.faint() };
    g.rect(round, 21., disc);
    g.icon("size", grow(round, -9.), c);
    let step = b.note.parse().unwrap_or(4usize).clamp(1, 5);
    const NAMES: [&str; 5] = ["Smallest", "Smaller", "Small", "Usual", "Largest"];
    let mid = y + h * 0.5;
    // In Blue Crimson's card the names are larger and start a little further in.
    let (left, size, small) = if d.card { (68., 22, 18) } else { (64., 18, 17) };
    g.text(&b.title, [x + left, mid - 30., if w > 300. { w - 180. } else { w - 76. }, 24.], size, c, false);
    if w > 300. {
        let n = g.measure(NAMES[step - 1], small);
        g.text(NAMES[step - 1], [x + w - 20. - n, mid - 30., n + 1., 24.], small, if held { WHITE } else if on { INK } else { SUB }, false)
    }
    // Five plates that get larger, as the panel does.
    let (left, room) = (x + left, w - left - 20.);
    let wide = (room - 4. * 6.) / 5.;
    let (rest, full) = if held { ([1., 1., 1., 0.34], WHITE) } else { g.track(on) };
    for i in 0..5 {
        g.rect([left + i as f32 * (wide + 6.), mid + 8., wide, 14.], 5., if i < step { full } else { rest })
    }
}

pub(super) fn draw(
    g: &mut Gpu,
    images: &mut Images<'_>,
    d: &mut Drawer,
    clock: &clock::Clock,
    line: &crate::shell::signal::Line,
    progress: f32,
    dt: f32,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    g.square = d.square;
    g.fit(d.scale, d.corner());
    let first_hit = hits.len();
    let growing = d.grow_tabs(dt);
    let old = d.offset;
    let moving = ease(&mut d.offset, d.goal, dt);
    let [left, up, width, height] = d.place();
    let away = 1. - progress;
    let (x, y) = if d.deck { (left, up + 36. * away) } else { (left + if d.left { -40. } else { 40. } * away, up) };
    if d.dirty || d.dark != g.unlit || !g.drawer_ready() || old != d.offset {
        let surface = if d.card { crimson::quick } else { surface };
        // Its picture is made for the highest it can get, so a tab that comes needs no new one.
        if g.start_drawer([left, up, width, height], if d.deck { 0. } else { d.most }) {
            surface(g, images, d, clock, (left, up));
            g.end_drawer();
            d.dirty = false;
            d.dark = g.unlit;
        } else {
            surface(g, images, d, clock, (x, y));
        }
    }
    g.shadow([x, y, width, height], if d.card { 40. } else if d.deck { 36. } else { 34. }, 18., 48., 0.30);
    if g.drawer_valid {
        g.draw_drawer(x, y, progress);
    }
    // Beside the kept picture: a new number each second must not draw all of it again.
    if let Some([l, t, w, h]) = d.info_place() {
        g.alpha = progress;
        // In the middle, as the words below it.
        let long = strip_width(g, line, w, h);
        strip(g, [(l + x - left + if d.deck { 0. } else { (w - long) * 0.5 }).round(), t + y - up, if d.deck { w } else { long + 1. }, h], line);
        g.alpha = 1.
    }
    if !d.deck && d.height > d.most && d.goal > 1. {
        // More above, between the clock and the first row.
        g.alpha = progress;
        g.text("▲", [x, y + d.top() - 7., width, 14.], 14, [1., 1., 1., 0.85], true);
        g.alpha = 1.
    }
    if d.more() {
        // More below.
        g.alpha = progress;
        g.text("▼", [x, y + height - d.pinned() - 22., width, 20.], 18, [1., 1., 1., 0.85], true);
        g.alpha = 1.
    }
    hits.push(([x, y, width, height], Focus::Card));
    let mut places = d.tab_places().into_iter();
    for (i, b) in d.buttons.iter().enumerate() {
        let [l, t, w, h] = if b.tab.is_some() { places.next().unwrap_or(b.q) } else { b.q };
        let top = y + t - d.shift(b);
        let pinned = d.pinned();
        let end = (top + h).min(y + height - pinned);
        let first = if d.stands(b) { y } else { y + d.top() };
        // What has faded away is not there for the pointer.
        if end > top.max(first) && (d.stands(b) || d.cut(top, h, y + height - 1. - pinned) > 0.5) {
            hits.push((
                [x + l, top.max(first), w, end - top.max(first)],
                Focus::Control(i),
            ));
        }
    }
    let fit = g.fitting();
    for h in &mut hits[first_hit..] {
        h.0 = crate::gl::fitted(fit, h.0)
    }
    g.fit(1., [0.; 2]);
    g.square = false;
    moving | growing
}
