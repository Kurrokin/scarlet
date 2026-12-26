//! Tempest: the first Blue Crimson layouts of Home, the header, the input picker and Recently opened (docs/design-tempest.md).
//! Quick Settings' deck is in drawer.rs and quick.rs. Each is chosen on its own and works in every theme; the colours come from the theme (Gpu).
use super::*;

/// Page identity on the left, the tabs in one pill on the right, and the way into Quick Settings beside them.
pub(super) fn header(
    g: &mut Gpu,
    r: &mut Row,
    page: Page,
    (focused, dt): (bool, f32),
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let mut moving = false;
    r.prepare_zoom();
    let n = r.items.len() - 1;
    let width = r.items[..n].iter().map(|t| g.measure(&t.title, 20) + 48.).sum::<f32>() + 8.;
    let mut x = 1752. - width;
    plate(g, [x, 48., width, 56.], 28.);
    x += 6.;
    for (j, t) in r.items[..n].iter().enumerate() {
        let on = focused && j == r.at && !g.unlit;
        let q = [x, 54., g.measure(&t.title, 20) + 44., 44.];
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let k = 1. + r.zoom[j] * 0.0004;
        g.zoom = [k, x + q[2] * 0.5, 76., 1.04];
        if on {
            g.lit(home::grow_by(q, k), 22. * k)
        }
        let here = matches!(t.action, Go(p) if p == page);
        g.text(&t.title, q, 20, if on { INK } else if here { WHITE } else { [1., 1., 1., 0.82] }, true);
        g.zoom = crate::gl::PLAIN_ZOOM;
        if here && !on {
            let c = g.accent();
            g.rect([x + q[2] * 0.5 - 12., 93., 24., 3.], 1.5, c)
        }
        hits.push((q, Focus::Body(0, j)));
        x += q[2] + 4.
    }
    let on = focused && r.at == n && !g.unlit;
    let q = [1768., 48., 56., 56.];
    if on {
        g.focus(q, 28.)
    } else {
        plate(g, q, 28.)
    }
    g.icon("sliders", grow(q, -14.), if on { INK } else { WHITE });
    hits.push((q, Focus::Body(0, n)));
    moving
}
/// A piece of the page's glass with the depth of its theme.
fn plate(g: &mut Gpu, q: Rect, r: f32) {
    g.shadow(q, r, 12., 28., if g.liquid || g.midnight { 0.24 } else { 0.16 });
    g.glass(q, r)
}
/// The large clock with the date, the weather and the second clock under it.
/// At the right it ends where the button would.
pub(super) fn clock(g: &mut Gpu, clock: &clock::Clock, bar::Large { alpha, line: small, aside, right }: bar::Large) {
    let whole = g.alpha;
    g.alpha = whole * alpha;
    let w = g.measure(&clock.time, 92);
    let icon = !clock.bare && !clock.icon.is_empty();
    let left = aside + if right { 1824. - w } else { 92. };
    g.shadow([left + 30., 74., w - 60., 40.], 20., 0., 60., 0.30);
    g.text(&clock.time, [left, 44., 420., 100.], 92, WHITE, false);
    let line: f32 = [&clock.date, &clock.temp, &clock.home].into_iter().enumerate().filter(|(_, p)| !p.is_empty()).enumerate()
        .map(|(n, (i, p))| g.measure(p, 24) + if n > 0 { 32. } else { 0. } + if i == 1 && icon { 34. } else { 0. }).sum();
    let start = aside + if right { 1824. - line } else { 96. };
    g.alpha = whole * alpha * small;
    let mut x = start;
    for (i, part) in [&clock.date, &clock.temp, &clock.home].into_iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        let white = [1., 1., 1., 0.92];
        if x > start {
            g.text("·", [x, 146., 32., 32.], 24, white, true);
            x += 32.
        }
        if i == 1 && icon {
            g.icon(clock.icon, [x, 149., 26., 26.], white);
            x += 34.
        }
        let w = g.measure(part, 24);
        g.text(part, [x, 146., w + 1., 32.], 24, white, false);
        x += w
    }
    g.alpha = whole
}
/// The inputs, in a line over the horizon.
pub(super) fn ports(
    g: &mut Gpu,
    images: &mut Images<'_>,
    r: &mut Row,
    (i, focused): (usize, bool),
    hits: &mut Vec<(Rect, Focus)>,
    dt: f32,
) -> bool {
    let mut moving = false;
    let mut x = 96.;
    r.prepare_zoom();
    for (j, t) in r.items.iter().enumerate() {
        let on = focused && r.at == j && !g.unlit;
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let state = if t.dot.or(t.face).is_some_and(|d| d[1] > d[0]) { format!("{} · On", t.note) } else { t.note.clone() };
        let wide = g.measure(&t.title, 20).max(g.measure(&state, 16) + 16.);
        let w = (92. + wide).clamp(180., 300.);
        let k = 1. + r.zoom[j] * 0.0005;
        let q = home::grow_by([x, 694., w, 64.], k);
        let c = if on { INK } else { WHITE };
        if home::state_face(g, q, 20. * k, t, on) {
            // Its colour says it all.
        } else if on {
            g.focus(q, 20. * k)
        } else {
            g.glass(q, 20.)
        }
        g.zoom = [k, x + w * 0.5, 726., 1.05];
        let icon = [q[0] + 18. * k, q[1] + 14. * k, 36. * k, 36. * k];
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            g.icon(t.glyph, grow(icon, -1.), home::state_ink(t, c, on));
            images.want(&t.icon, 72, 72)
        }
        g.text(&t.title, [x + 68., 705., w - 84., 24.], 20, c, false);
        g.text(&state, [x + 68., 730., w - 84., 20.], 16, [c[0], c[1], c[2], 0.74], false);
        let dx = g.measure(&state, 16);
        g.zoom = crate::gl::PLAIN_ZOOM;
        if let Some([r, gr, b, _]) = t.dot {
            let at = |v: f32, mid: f32| mid + (v - mid) * k;
            g.rect([at(x + 76. + dx, x + w * 0.5), at(737., 726.), 8. * k, 8. * k], 4. * k, [r, gr, b, 1.])
        }
        hits.push((q, Focus::Body(i, j)));
        x += w + 14.
    }
    moving
}
/// The apps stand on one line and grow up through the horizon under focus.
pub(super) fn horizon(
    g: &mut Gpu,
    images: &mut Images<'_>,
    r: &mut Row,
    i: usize,
    focus: home::DockFocus,
    hits: &mut Vec<(Rect, Focus)>,
    dt: f32,
) -> bool {
    let home::DockFocus { focused, editing, named, .. } = focus;
    let edge = std::mem::replace(&mut g.edge, [0.; 3]);
    if g.midnight {
        g.rect([0., 826., 1920., 254.], 0., [0.075, 0.08, 0.11, 1.])
    } else {
        g.glass([0., 826., 1920., 254.], 0.)
    }
    g.edge = edge;
    if g.navy() {
        g.horizon_line([0., 825., 1920., 2.])
    } else {
        let [bright, soft] = [0.22, 0.10].map(|a| g.line(a));
        g.rect([0., 826., 1920., 1.], 0., bright);
        g.rect([0., 827., 1920., 1.], 0., soft)
    }
    const STEP: f32 = 244.;
    let total = r.items.len() as f32 * STEP - 20. + 112.;
    if focused {
        let left = r.at as f32 * STEP;
        r.target = r.target.max(left + 336. + 64. - 1728.).min((left - 64.).max(0.)).clamp(0., (total - 1728.).max(0.))
    }
    let mut moving = ease(&mut r.scroll, r.target, dt);
    r.prepare_zoom();
    let mut x = 96. - r.scroll;
    for (j, t) in r.items.iter().enumerate() {
        let on = focused && r.at == j && !g.unlit;
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let z = r.zoom[j] / 100.;
        let (w, h) = (224. + 112. * z, 126. + 63. * z);
        let left = x;
        x += w + 20.;
        if left > 1930. || left + w < -10. {
            continue;
        }
        let lift = if on && editing { 14. } else { 0. };
        let mut q = [left, 976. - h - lift, w, h];
        if z == 0. {
            q[0] = q[0].round()
        }
        let radius = 20. + 4. * z;
        if matches!(t.action, PickApps) {
            if on {
                g.focus(q, radius)
            } else {
                g.leaf(q, radius)
            }
            g.text(if r.items.len() == 1 { "Add apps" } else { &t.title }, q, 22, if on { INK } else { WHITE }, true)
        } else {
            if on && editing {
                g.shadow(q, radius, 18., 36., 0.6);
                g.rect(grow(q, 5.), radius + 5., [0.5, 0.7, 1., 1.])
            }
            // One picture for both sizes, so nothing is sent to the GPU while a tile grows.
            if !g.cached(&t.icon) {
                images.want(&t.icon, APP.0, APP.1)
            }
            images.bare = on && editing;
            images.card(g, q, t, on && !editing, false, radius);
            images.bare = false
        }
        let shown = if named && r.at == j { 1. } else { z };
        if shown > 0. {
            let name = if t.icon == "@youtube" { "YouTube" } else { &t.title };
            g.text(name, [left.max(20.), 988., 420., 30.], 22, [1., 1., 1., shown], false)
        }
        hits.push((q, Focus::Body(i, j)))
    }
    moving
}

/// The inputs as cards along the bottom.
pub(super) fn picker(g: &mut Gpu, images: &mut Images<'_>, menu: &mut Menu, cfg: &Value, current: Option<&str>, progress: f32, waiting: bool, dt: f32, hits: &mut Vec<(Rect, Focus)>) -> bool {
    let (logos, dots) = (cfg["pickerLogos"] != false, cfg["pickerDot"] != false);
    let (back, arrow) = (menu.back, menu.arrow && !g.unlit);
    let row = menu.groups.first_mut().unwrap();
    row.prepare_zoom();
    let n = row.items.len();
    let empty = n <= 1;
    let mut x = (1920. - if empty { 560. + 140. } else { (n - 1) as f32 * 320. + 120. }) * 0.5;
    let y = 806. + 32. * (1. - progress);
    if back {
        let a = [x - 78., y + 61., 58., 58.];
        plate(g, a, 29.);
        super::quick::arrow(g, a, 26., arrow);
        hits.push((grow(a, 6.), Focus::Arrow))
    }
    if empty {
        let q = [x, y + 40., 560., 100.];
        plate(g, q, 28.);
        g.text(if waiting { "Looking for HDMI inputs…" } else { "No HDMI inputs are visible." }, q, 20, WHITE, true);
        x += 580.
    }
    let mut moving = false;
    for (i, t) in row.items.iter().enumerate() {
        let manage = i + 1 == n;
        let on = row.at == i && !g.unlit && !arrow;
        moving |= ease(&mut row.zoom[i], if on { 100. } else { 0. }, dt);
        let k = 1. + row.zoom[i] * 0.0006;
        let w = if manage { 120. } else { 300. };
        let rest = [x, y, w, 180.];
        let q = home::grow_by(rest, k);
        x += w + 20.;
        if on {
            // Opaque: the apps behind it must not shine through.
            g.halo(q, 28. * k, 12., 28., 0.4);
            g.ring(q, 28. * k);
            g.rect(q, 28. * k, WHITE)
        } else {
            plate(g, q, 28. * k)
        }
        let c = if on { INK } else { WHITE };
        g.zoom = [k, rest[0] + w * 0.5, y + 90., 1.06];
        let at = |v: f32| rest[0] + w * 0.5 + (v - rest[0] - w * 0.5) * k;
        let down = |v: f32| y + 90. + (v - y - 90.) * k;
        if manage {
            g.icon("sliders", [at(rest[0] + 42.), down(y + 52.), 36. * k, 36. * k], c);
            g.text("Manage", [rest[0], y + 104., w, 26.], 18, c, true)
        } else {
            let icon = [at(rest[0] + 24.), down(y + 22.), 64. * k, 64. * k];
            if t.icon.is_empty() && logos {
                crate::marks::draw(g, t.logo, icon, 18. * k)
            } else if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
                images.want(&t.icon, 96, 96);
                g.icon(t.glyph, icon, c)
            }
            // "HDMI 3 · PC" in the list: the name is the card's title, the number goes with its state.
            let (port, name) = t.title.split_once(" · ").unwrap_or((&t.title, &t.title));
            g.text(name, [rest[0] + 24., y + 96., 252., 34.], 26, c, false);
            let here = matches!(&t.action, Launch(id) if Some(id.as_str()) == current);
            let note = if here { "On the screen" } else { &t.note };
            let state = if port == name { note.to_owned() } else { format!("{port} · {note}") };
            let dot = t.dot.filter(|_| dots);
            g.text(&state, [rest[0] + if dot.is_some() { 46. } else { 24. }, y + 134., if dot.is_some() { 230. } else { 252. }, 26.], 18, [c[0], c[1], c[2], 0.76], false);
            if let Some([r, gr, b, _]) = dot {
                let m = if on && !g.black() { 0.6 } else { 1. };
                g.rect([at(rest[0] + 24.), down(y + 141.), 12. * k, 12. * k], 6. * k, [r * m, gr * m, b * m, 1.])
            }
            if matches!(&t.action, Launch(id) if Some(id.as_str()) == current) {
                let c = g.accent();
                let c = if on && c == WHITE { INK } else { c };
                g.rect([at(rest[0] + 8.), down(y + 72.), 4. * k, 36. * k], 2. * k, c)
            }
        }
        g.zoom = crate::gl::PLAIN_ZOOM;
        hits.push((q, Focus::Option(0, i)))
    }
    moving
}

/// Recently opened as a list down the left side.
pub(super) fn recents(
    g: &mut Gpu,
    images: &mut Images<'_>,
    menu: &mut Menu,
    lane: u8,
    waiting: bool,
    motion: Motion,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let row = &menu.groups[0];
    let n = row.items.len();
    // A row that closed leaves its place to the ones below it, over 0.2 s, and the panel shrinks with them.
    if menu.seen.len() != n {
        let now: Vec<String> = row.items.iter().map(|t| t.title.clone()).collect();
        if menu.seen.len() == n + 1 {
            let gone = (0..n).find(|i| menu.seen[*i] != now[*i]).unwrap_or(n);
            menu.shift = (gone, 92.)
        }
        menu.seen = now
    }
    let closing = ease(&mut menu.shift.1, 0., motion.dt) ;
    let row = &menu.groups[0];
    let shown = n.min(8) as f32 + if n < 8 { menu.shift.1 / 92. } else { 0. };
    let h = if n == 0 { 220. } else { 104. + 92. * shown };
    let (x, top) = (96. - 36. * (1. - motion.progress), (1080. - h) * 0.5);
    g.shadow([x, top, 600., h], 36., 18., 48., 0.30);
    g.glass([x, top, 600., h], 36.);
    hits.push(([x, top, 600., h], Focus::Card));
    g.text(&row.title, [x + 32., top + 26., 360., 42.], 28, WHITE, false);
    if n == 0 {
        g.text(if waiting { "Loading…" } else { "Nothing open. Apps you open appear here." }, [x + 32., top + 84., 536., 30.], 18, SUB, false);
        let q = [x + 32., top + 140., 144., 48.];
        g.focus(q, 18.);
        g.text("Back", q, 20, INK, true);
        hits.push((q, Focus::RecentTile(0, 0)));
        return false;
    }
    let all = [x + 444., top + 26., 124., 42.];
    let lit = lane == 2 && !g.unlit;
    if lit {
        g.focus(all, 21.)
    } else {
        g.leaf(all, 21.)
    }
    g.text(if waiting && lane == 2 { "Closing…" } else { "Close all" }, all, 18, if lit { INK } else { WHITE }, true);
    hits.push((all, Focus::RecentTile(row.at, 2)));
    let first = row.at.saturating_sub(7) as f32;
    let moving = ease(&mut menu.scroll, first * 92., motion.dt) | closing;
    let row = &menu.groups[0];
    let list = top + 92.;
    let room = 92. * shown;
    g.clip(Some([x, list - 20., 600., room + 32.]));
    for (i, t) in row.items.iter().enumerate() {
        let y = list + i as f32 * 92. - menu.scroll + if i >= menu.shift.0 { menu.shift.1 } else { 0. };
        if y + 84. < list - 8. || y > list + room {
            continue;
        }
        let here = i == row.at && lane < 2;
        let on = here && lane == 0 && !g.unlit;
        let q = [x + 20., y, 560., 84.];
        if on {
            g.focus(q, 20.)
        } else if here && !g.unlit {
            g.picked(q, 20., [1., 1., 1., 0.20])
        } else {
            g.leaf(q, 20.)
        }
        let tile = [q[0] + 8., y + 6., 128., 72.];
        if t.glyph.is_empty() {
            images.bare = true;
            images.card(g, tile, t, false, false, 14.);
            images.bare = false
        } else {
            let own = t.icon.is_empty() && !t.logo.is_empty();
            if own { crate::marks::draw(g, t.logo, tile, 14.) } else { g.rect(tile, 14., if on { [0., 0., 0., 0.10] } else { [1., 1., 1., 0.08] }) }
            let icon = [tile[0] + 40., tile[1] + 12., 48., 48.];
            if !own && !g.image(&t.icon, icon, 0., false) {
                images.want(&t.icon, 96, 96);
                g.icon(t.glyph, icon, if on { INK } else { WHITE })
            }
        }
        let name = if t.icon == "@youtube" { "YouTube" } else { &t.title };
        g.text(name, [q[0] + 158., y, 316., 84.], 22, if on { INK } else { WHITE }, false);
        let (a, b) = (y.max(list), (y + 84.).min(list + room));
        if b > a {
            hits.push(([q[0], a, 560., b - a], Focus::RecentTile(i, 0)))
        }
        if here {
            let close = [q[0] + 494., y + 18., 48., 48.];
            let red = lane == 1;
            g.rect(
                grow(close, if red { 3. } else { 0. }),
                if red { 27. } else { 24. },
                if red { [0.898, 0.282, 0.302, 1.] } else { [0., 0., 0., 0.10] },
            );
            g.text("×", close, 29, if red { WHITE } else { INK }, true);
            hits.push((close, Focus::RecentTile(i, 1)))
        }
    }
    g.clip(None);
    moving
}
