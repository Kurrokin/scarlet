//! Blue Crimson, second version (docs/design-blue-crimson.md): one centred dock. Home stands on it, Recently opened and the input
//! picker are the same dock with a title, Quick Settings is a card in the corner where its own panels open. Works in every theme.
use super::*;

const TILE: Rect = [0., 0., 240., 135.];
const STEP: f32 = 260.;
const EDGE: [f32; 4] = [0.5, 0.7, 1., 1.];

fn plate(g: &mut Gpu, q: Rect) {
    g.shadow(q, 40., 18., 48., 0.30);
    g.glass(q, 40.)
}
fn pill(g: &mut Gpu, q: Rect) {
    g.shadow(q, q[3] * 0.5, 12., 28., 0.24);
    g.glass(q, q[3] * 0.5)
}
/// Where the plate of `n` tiles lies and how far it is scrolled. The one under focus never stands half outside, and no sliver of
/// a tile shows at the edge.
fn rail(n: usize, at: usize, least: f32, scroll: &mut f32, dt: f32) -> (Rect, f32, bool) {
    let all = STEP * n as f32 + 20.;
    let w = all.clamp(least, 1728.);
    let mut moving = false;
    if all > 1728. {
        let left = STEP * at as f32;
        let goal = scroll.min(left - 142.).max(left - 1306.).clamp(0., all - 1728.);
        moving = ease(scroll, goal, dt)
    } else {
        *scroll = 0.
    }
    let first = 960. - (all - 40.) * 0.5;
    ([960. - w * 0.5, 0., w, 0.], if all > 1728. { 116. - *scroll } else { first }, moving)
}
fn edges(g: &mut Gpu, n: usize, scroll: f32, y: f32, h: f32) {
    let over = STEP * n as f32 + 20. - 1728.;
    if over > 0. {
        let left = if scroll > 0.5 { 104. } else { 60. };
        let right = if scroll < over - 0.5 { 1816. } else { 1860. };
        g.clip(Some([left, y - 50., right - left, h + 100.]))
    }
}
/// A tile that is cut at the edge of the plate stands back.
fn at_edge(x: f32) -> f32 {
    0.35 + 0.65 * ((1824. - x).min(x + 144.) / 240.).clamp(0., 1.)
}
/// A tile of the dock: its picture, and under focus the white ring in its light.
fn tile(g: &mut Gpu, images: &mut Images<'_>, t: &Tile, q: Rect, (z, on, lifted): (f32, bool, bool)) {
    let r = 20. * (1. + 0.06 * z);
    if lifted {
        g.shadow(q, r, 18., 36., 0.6);
        g.rect(grow(q, 5.), r + 5., EDGE)
    } else if on {
        g.halo(q, r + 4., 12., 28., 0.5);
        g.rect(grow(q, 4.), r + 4., WHITE)
    }
    if t.glyph.is_empty() {
        // One picture for both sizes, so nothing is sent to the GPU while a tile grows.
        if !g.cached(&t.icon) {
            images.want(&t.icon, APP.0, APP.1)
        }
        images.bare = true;
        images.card(g, q, t, false, false, r);
        images.bare = false
    } else {
        let c = solid(g);
        let k = 64. * (1. + 0.06 * z);
        let icon = [q[0] + (q[2] - k) * 0.5, q[1] + (q[3] - k) * 0.5, k, k];
        if t.icon.is_empty() && !t.logo.is_empty() {
            return crate::marks::draw(g, t.logo, q, r)
        }
        g.rect(q, r, c);
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            images.want(&t.icon, 96, 96);
            g.icon(t.glyph, icon, WHITE)
        }
    }
}
/// The surface of an input: opaque, a little lighter than the plate.
fn solid(g: &Gpu) -> [f32; 4] {
    if g.navy() {
        return [0.133, 0.149, 0.271, 1.];
    }
    if g.midnight {
        return [0.176, 0.188, 0.247, 1.];
    }
    let [r, gr, b] = if g.look.on.is_some() { g.look.fill.map(|v| v + 0.05) } else { [g.tint[0], g.tint[1], g.tint[2]].map(|v| v + 0.11) };
    [r, gr, b, 1.]
}
fn sub(g: &Gpu) -> [f32; 4] {
    g.look.skin.map_or([1., 1., 1., 0.84], |s| s.sub)
}

/// The tabs in the middle, the way into Quick Settings on the right.
pub(super) fn header(g: &mut Gpu, r: &mut Row, page: Page, (focused, dt): (bool, f32), hits: &mut Vec<(Rect, Focus)>) -> bool {
    let mut moving = false;
    r.prepare_zoom();
    let n = r.items.len() - 1;
    let w = r.items[..n].iter().map(|t| g.measure(&t.title, 22) + 52.).sum::<f32>() + 8.;
    let mut x = 960. - w * 0.5;
    pill(g, [x, 44., w, 60.]);
    x += 6.;
    for (j, t) in r.items[..n].iter().enumerate() {
        let on = focused && j == r.at && !g.unlit;
        let q = [x, 50., g.measure(&t.title, 22) + 48., 48.];
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let k = 1. + r.zoom[j] * 0.0004;
        g.zoom = [k, x + q[2] * 0.5, 74., 1.04];
        if on {
            g.focus(home::grow_by(q, k), 24. * k)
        }
        let here = matches!(t.action, Go(p) if p == page);
        g.text(&t.title, q, 22, if on { INK } else if here { WHITE } else { [1., 1., 1., 0.82] }, true);
        g.zoom = crate::gl::PLAIN_ZOOM;
        if here && !on {
            let c = g.accent();
            g.rect([x + q[2] * 0.5 - 12., 93., 24., 3.], 1.5, c)
        }
        hits.push((q, Focus::Body(0, j)));
        x += q[2] + 4.
    }
    let on = focused && r.at == n && !g.unlit;
    let q = [1764., 44., 60., 60.];
    if on {
        g.focus(grow(q, 3.), 33.)
    } else {
        pill(g, q)
    }
    g.icon("sliders", [1780., 60., 28., 28.], if on { INK } else { WHITE });
    hits.push((q, Focus::Body(0, n)));
    moving
}
/// The time, the weather beside it, the date and the other city under it.
/// At the right it ends where the button would.
pub(super) fn clock(g: &mut Gpu, clock: &clock::Clock, bar::Large { alpha, line: small, aside, right }: bar::Large) {
    let whole = g.alpha;
    g.alpha = whole * alpha;
    let w = g.measure(&clock.time, 56);
    let icon = !clock.bare && !clock.icon.is_empty();
    let temp = if clock.temp.is_empty() { 0. } else { g.measure(&clock.temp, 28) + if icon { 56. } else { 22. } };
    let x = aside + if right { 1824. - w - temp } else { 96. };
    g.shadow_of([x + 10., 62., w - 20., 24.], 12., 0., 40., [0., 0., 0., 0.30]);
    g.text(&clock.time, [x, 44., w + 2., 60.], 56, WHITE, false);
    if !clock.temp.is_empty() {
        if icon {
            g.icon(clock.icon, [x + w + 20., 60., 28., 28.], [1., 1., 1., 0.92])
        }
        g.text(&clock.temp, [x + w + if icon { 56. } else { 22. }, 44., 120., 60.], 28, [1., 1., 1., 0.92], false)
    }
    g.alpha = whole * alpha * small;
    let line = [clock.date.as_str(), &clock.home].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  ·  ");
    if line.is_empty() {
        g.alpha = whole;
        return;
    }
    let w = g.measure(&line, 22);
    let x = aside + if right { 1824. - w } else { 96. };
    g.shadow_of([x, 118., w, 14.], 7., 0., 24., [0., 0., 0., 0.35]);
    g.text(&line, [x, 110., 520., 30.], 22, [1., 1., 1., 0.92], false);
    g.alpha = whole
}
/// The inputs as pills over the dock.
pub(super) fn ports(g: &mut Gpu, images: &mut Images<'_>, r: &mut Row, (i, focused): (usize, bool), hits: &mut Vec<(Rect, Focus)>, dt: f32) -> bool {
    let mut moving = false;
    r.prepare_zoom();
    let first = 960. - (r.items.len() as f32 * STEP - 20.) * 0.5;
    for (j, t) in r.items.iter().enumerate() {
        let on = focused && r.at == j && !g.unlit;
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let k = 1. + r.zoom[j] * 0.0005;
        let x = first + STEP * j as f32;
        let q = home::grow_by([x, 728., 240., 72.], k);
        if home::state_face(g, q, 36. * k, t, on) {
            // Its colour says it all.
        } else if on {
            g.focus(q, 36. * k)
        } else {
            pill(g, q)
        }
        let c = if on { INK } else { WHITE };
        g.zoom = [k, x + 120., 764., 1.05];
        let icon = home::grow_by([x + 24., 746., 36., 36.], k);
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            g.icon(t.glyph, icon, home::state_ink(t, c, on));
            images.want(&t.icon, 72, 72)
        }
        // An input without a name of its own is "HDMI 4": it is not said twice.
        let twice = t.title == t.note;
        g.text(&t.title, [x + 72., if twice { 749. } else { 738. }, 148., if twice { 30. } else { 28. }], 22, c, false);
        let faint = if on { [c[0], c[1], c[2], 0.74] } else { sub(g) };
        let dx = if twice {
            g.measure(&t.title, 22)
        } else {
            g.text(&t.note, [x + 72., 766., 120., 22.], 18, faint, false);
            g.measure(&t.note, 18)
        };
        g.zoom = crate::gl::PLAIN_ZOOM;
        if let Some([red, green, blue, _]) = t.dot {
            let dim = if on { 0.6 } else { 1. };
            let q = home::grow_by([x + 82. + dx, if twice { 760. } else { 772. }, 10., 10.], 1.);
            g.rect(q, 5., [red * dim, green * dim, blue * dim, 1.])
        }
        hits.push((q, Focus::Body(i, j)))
    }
    moving
}
/// The apps on Home.
pub(super) fn dock(
    g: &mut Gpu,
    images: &mut Images<'_>,
    r: &mut Row,
    i: usize,
    focus: home::DockFocus,
    hits: &mut Vec<(Rect, Focus)>,
    dt: f32,
) -> bool {
    let home::DockFocus { focused, editing, .. } = focus;
    r.prepare_zoom();
    let n = r.items.len();
    let (mut q, first, mut moving) = rail(n, if focused { r.at } else { r.at.min(n - 1) }, 280., &mut r.scroll, dt);
    (q[1], q[3]) = (851., 175.);
    plate(g, q);
    edges(g, n, r.scroll, 871., 135.);
    let mut last = None;
    for (j, t) in r.items.iter().enumerate() {
        let on = focused && r.at == j && !g.unlit;
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let x = first + STEP * j as f32;
        if x > 1880. || x + 240. < 40. {
            continue;
        }
        let z = r.zoom[j] / 100.;
        let lift = if on && editing { 10. } else { 0. };
        let q = home::grow_by([x, 871. - lift, TILE[2], TILE[3]], 1. + 0.06 * z);
        if on {
            last = Some((t, q, z));
            hits.push((q, Focus::Body(i, j)));
            continue;
        }
        // One that is cut at the edge of the plate stands back.
        let alpha = g.alpha;
        g.alpha *= at_edge(x);
        if matches!(t.action, PickApps) {
            g.leaf(q, 20.);
            add(g, q, WHITE)
        } else {
            tile(g, images, t, q, (z, false, false))
        }
        g.alpha = alpha;
        hits.push((q, Focus::Body(i, j)))
    }
    // The one under focus comes last: its light lies over the others, not under them.
    if let Some((t, q, z)) = last {
        if matches!(t.action, PickApps) {
            g.focus(q, 20.);
            add(g, q, INK)
        } else {
            tile(g, images, t, q, (z, true, editing))
        }
    }
    g.clip(None);
    if let Some(t) = r.selected().filter(|t| matches!(t.action, Launch(_))) {
        // The name belongs to the focus: it goes when a panel takes that.
        let shown = r.zoom[r.at] / 100.;
        if shown > 0. {
            let name = if t.icon == "@youtube" { "YouTube" } else { &t.title };
            let cx = (first + STEP * r.at as f32 + 120.).clamp(230., 1690.);
            let w = g.measure(name, 22).min(244.);
            g.shadow_of([cx - w * 0.5, 818., w, 16.], 8., 0., 20., [0., 0., 0., 0.45 * shown]);
            g.text(name, [cx - 122., 811., 244., 30.], 22, [1., 1., 1., shown], true)
        }
    }
    moving
}
fn add(g: &mut Gpu, q: Rect, c: [f32; 4]) {
    g.icon("add", [q[0] + q[2] * 0.5 - 20., q[1] + 32., 40., 40.], c);
    g.text("Add apps", [q[0], q[1] + 80., q[2], 30.], 22, c, true)
}

/// Recently opened, in the place of the dock.
pub(super) fn recents(g: &mut Gpu, images: &mut Images<'_>, menu: &mut Menu, lane: u8, waiting: bool, motion: Motion, hits: &mut Vec<(Rect, Focus)>) -> bool {
    let up = 24. * (1. - motion.progress);
    let row = &mut menu.groups[0];
    let n = row.items.len();
    if n == 0 {
        let q = [690., 888. + up, 540., 138.];
        plate(g, q);
        hits.push((q, Focus::Card));
        g.text(&row.title, [718., 908. + up, 320., 48.], 28, WHITE, false);
        g.text(if waiting { "Loading…" } else { "Nothing open. Apps you open appear here." }, [718., 972. + up, 484., 30.], 22, sub(g), false);
        let q = [1062., 908. + up, 148., 48.];
        g.focus(q, 24.);
        g.text("Back", q, 22, INK, true);
        hits.push((q, Focus::RecentTile(0, 0)));
        return false;
    }
    // One that closed: the plate keeps its width, and the others glide together from where they stood.
    if menu.seen.len() != n {
        let now: Vec<String> = row.items.iter().map(|t| t.title.clone()).collect();
        if menu.seen.len() == n + 1 {
            menu.shift = ((0..n).find(|i| menu.seen[*i] != now[*i]).unwrap_or(n), 100.)
        }
        menu.seen = now
    }
    menu.most = menu.most.max(n);
    let mut moving = ease(&mut menu.shift.1, 0., motion.dt);
    let least = (STEP * menu.most as f32 + 20.).clamp(540., 1728.);
    let row = &mut menu.groups[0];
    row.prepare_zoom();
    let (mut q, first, run) = rail(n, row.at, least, &mut row.scroll, motion.dt);
    moving |= run;
    let y = 742. + up;
    (q[1], q[3]) = (y, 284.);
    plate(g, q);
    hits.push((q, Focus::Card));
    g.text(&row.title, [q[0] + 28., y + 20., 320., 48.], 28, WHITE, false);
    let all = [q[0] + q[2] - 168., y + 20., 148., 48.];
    let lit = lane == 2 && !g.unlit;
    if lit {
        g.focus(all, 24.)
    } else {
        g.leaf(all, 24.)
    }
    g.text(if waiting && lane == 2 { "Closing…" } else { "Close all" }, all, 22, if lit { INK } else { WHITE }, true);
    hits.push((all, Focus::RecentTile(row.at, 2)));
    edges(g, n, row.scroll, y + 88., 180.);
    let place = |j: usize| {
        let from = if j < menu.shift.0 { -130. } else { 130. };
        first + STEP * j as f32 + from * menu.shift.1 / 100.
    };
    let order = (0..n).filter(|j| *j != row.at).chain([row.at]);
    for j in order {
        let t = &row.items[j];
        let here = j == row.at;
        let on = here && lane == 0 && !g.unlit;
        moving |= ease(&mut row.zoom[j], if on { 100. } else { 0. }, motion.dt);
        let x = place(j);
        if x > 1880. || x + 240. < 40. {
            continue;
        }
        let z = row.zoom[j] / 100.;
        let q = home::grow_by([x, y + 88., TILE[2], TILE[3]], 1. + 0.06 * z);
        if here && lane == 1 {
            // Its × has the focus: the tile says which app closes.
            g.rect(grow(q, 4.), 24., [1., 1., 1., 0.35])
        }
        let alpha = g.alpha;
        if !here {
            g.alpha *= at_edge(x)
        }
        tile(g, images, t, q, (z, on, false));
        g.alpha = alpha;
        let name = if t.icon == "@youtube" { "YouTube" } else { &t.title };
        // The name goes with the part of its tile that is outside the plate, before a letter is cut.
        let whole = (((1816. - x).min(x + 136.) / 240. - 0.85) / 0.15).clamp(0., 1.);
        let mut c = if here { WHITE } else { sub(g) };
        c[3] *= whole;
        g.text(name, [x, y + 235., 240., 30.], 22, c, true);
        hits.push((q, Focus::RecentTile(j, 0)));
        if here && lane < 2 {
            let red = lane == 1;
            let close = grow([x + 186., y + 98., 44., 44.], if red { 4. } else { 0. });
            if red {
                g.halo(close, 26., 8., 18., 0.4)
            }
            g.rect(close, close[2] * 0.5, if red { [0.86, 0.16, 0.30, 1.] } else { [0.043, 0.055, 0.133, 0.86] });
            g.icon("media-close", [x + 197., y + 109., 22., 22.], WHITE);
            hits.push((close, Focus::RecentTile(j, 1)))
        }
    }
    g.clip(None);
    moving
}

/// The inputs, in the place of the dock.
pub(super) fn picker(g: &mut Gpu, images: &mut Images<'_>, menu: &mut Menu, cfg: &Value, current: Option<&str>, progress: f32, waiting: bool, dt: f32, hits: &mut Vec<(Rect, Focus)>) -> bool {
    let (logos, dots) = (cfg["pickerLogos"] != false, cfg["pickerDot"] != false);
    let (back, arrow) = (menu.back, menu.arrow && !g.unlit);
    let up = 24. * (1. - progress);
    let row = &mut menu.groups[0];
    row.prepare_zoom();
    let n = row.items.len() - 1;
    let w = (STEP * n as f32 + 20.).clamp(540., 1060.);
    let (y, h) = if n == 0 { (888. + up, 138.) } else { (783. + up, 243.) };
    let q = [960. - w * 0.5, y, w, h];
    plate(g, q);
    hits.push((q, Focus::Card));
    if back {
        let a = [q[0] + 24., y + 22., 44., 44.];
        super::quick::arrow(g, a, 22., arrow);
        hits.push((grow(a, 6.), Focus::Arrow))
    }
    g.text("Inputs", [q[0] + if back { 84. } else { 28. }, y + 20., 260., 48.], 28, WHITE, false);
    let manage = [q[0] + w - 208., y + 20., 188., 48.];
    let on = row.at == n && !g.unlit && !arrow;
    if on {
        g.focus(manage, 24.)
    } else {
        g.leaf(manage, 24.)
    }
    g.text("Manage inputs", manage, 22, if on { INK } else { WHITE }, true);
    hits.push((manage, Focus::Option(0, n)));
    if n == 0 {
        g.text(if waiting { "Looking for HDMI inputs…" } else { "No HDMI inputs are visible." }, [q[0] + 28., y + 84., 484., 30.], 22, sub(g), false);
        return false;
    }
    let first = 960. - (STEP * n as f32 - 20.) * 0.5;
    let mut moving = false;
    for i in (0..n).filter(|i| *i != row.at).chain((row.at < n).then_some(row.at)) {
        let t = &row.items[i];
        let on = row.at == i && !g.unlit && !arrow;
        moving |= ease(&mut row.zoom[i], if on { 100. } else { 0. }, dt);
        let z = row.zoom[i] / 100.;
        let k = 1. + 0.06 * z;
        let (x, top) = (first + STEP * i as f32, y + 88.);
        let q = home::grow_by([x, top, TILE[2], TILE[3]], k);
        let here = matches!(&t.action, Launch(id) if Some(id.as_str()) == current);
        if on {
            g.halo(q, 25., 12., 28., 0.5);
            g.rect(grow(q, 4.), 20. * k + 4., WHITE)
        }
        let c = solid(g);
        g.rect(q, 20. * k, if !here { c } else if g.navy() { [0.149, 0.216, 0.427, 1.] } else { [c[0] + 0.08, c[1] + 0.08, c[2] + 0.08, 1.] });
        g.zoom = [k, x + 120., top + 67.5, 1.06];
        let at = |q: Rect| {
            let (cx, cy) = (x + 120., top + 67.5);
            [cx + (q[0] - cx) * k, cy + (q[1] - cy) * k, q[2] * k, q[3] * k]
        };
        let icon = at([x + 20., top + 16., 44., 44.]);
        if t.icon.is_empty() && logos {
            crate::marks::draw(g, t.logo, at([x + 18., top + 14., 48., 48.]), 13. * k)
        } else if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            images.want(&t.icon, 96, 96);
            g.icon(t.glyph, icon, WHITE)
        }
        if here {
            let c = g.accent();
            g.icon("media-check", at([x + 192., top + 20., 28., 28.]), c)
        }
        // "HDMI 3 · PC" in the list: the name is the title here, the port goes with its state.
        let (port, name) = t.title.split_once(" · ").unwrap_or(("", &t.title));
        g.text(name, [x + 20., top + 68., 200., 30.], 24, WHITE, false);
        let state = if here { "On the screen" } else { &t.note };
        let line = if port.is_empty() { state.to_owned() } else { format!("{port} · {state}") };
        let faint = sub(g);
        g.text(&line, [x + if dots { 38. } else { 20. }, top + 98., if dots { 182. } else { 200. }, 24.], 18, faint, false);
        g.zoom = crate::gl::PLAIN_ZOOM;
        if dots {
            g.rect(at([x + 20., top + 105., 10., 10.]), 5. * k, t.dot.unwrap_or([0.6, 0.63, 0.7, 1.]))
        }
        hits.push((q, Focus::Option(0, i)))
    }
    moving
}

/// Quick Settings: a card in the top right corner, drawn once into a picture and moved as one.
pub(super) fn quick(g: &mut Gpu, images: &mut Images<'_>, d: &drawer::Drawer, clock: &clock::Clock, (x, from): (f32, f32)) {
    let [_, _, width, height] = d.place();
    g.glass([x, from, width, height], 40.);
    let pinned = d.pinned();
    g.clip(Some([x, from + 1., width, height - 2. - pinned]));
    // The clock stands; what scrolls has its own place.
    let y = from;
    let body = from - d.offset;
    let faint = sub(g);
    let (date, city) = (!clock.quick_date.is_empty(), !clock.quick.is_empty());
    // Alone it stands in one line with the buttons.
    let line = y + if date || city { 18. } else { 28. };
    let w = g.measure(&clock.quick_time, 48);
    g.text(&clock.quick_time, [x + 20., line, w + 2., 52.], 48, WHITE, false);
    if clock.quick_time.is_empty() {
        quick::untimed(g, clock, x + 20., y + 54., d.buttons.first().map_or(256., |b| b.q[0]) - 32.)
    } else if !clock.quick_temp.is_empty() {
        let icon = !clock.icon.is_empty();
        if icon {
            g.icon(clock.icon, [x + 34. + w, line + 13., 26., 26.], WHITE)
        }
        g.text(&clock.quick_temp, [x + if icon { 66. } else { 36. } + w, line, 90., 52.], 24, WHITE, false)
    }
    if !clock.quick_time.is_empty() {
        g.text(&clock.quick_date, [x + 20., y + 72., 224., 26.], 20, WHITE, false);
        g.text(&clock.quick, [x + 20., y + if date { 98. } else { 73. }, if date { 296. } else { 224. }, 24.], 18, faint, false)
    }
    let whole = g.alpha;
    let mut below = false;
    for (i, b) in d.buttons.iter().enumerate().filter(|b| b.1.tab.is_none()) {
        let [l, t, w, h] = b.q;
        let stands = d.stands(b);
        if !stands && !std::mem::replace(&mut below, true) {
            // From here on under the clock. Those beside it come first in the list.
            let top = d.top();
            g.clip(Some([x, from + top, width, height - 1. - pinned - top]));
            quick::row(g, images, d, [x, body], whole, [from, height - 1. - pinned]);
        }
        let q = [x + l, if stands { y } else { body } + t, w, h];
        if q[1] + h < from || q[1] > from + height {
            continue;
        }
        g.alpha = whole * d.cut(q[1], h, from + height - 1. - pinned);
        let on = d.at == i && !g.unlit;
        let c = if on { INK } else { WHITE };
        let round = w == h;
        let r = if round { w * 0.5 } else { 20. };
        let big = grow(q, if !on { 0. } else if round { 3. } else { 4. });
        let r = r + big[0].max(q[0]) - big[0].min(q[0]);
        if on && d.moving {
            g.rect(grow(big, 4.), r + 4., EDGE)
        }
        if matches!(b.id.as_str(), "sizeBar" | "quickSize") {
            if b.id == "sizeBar" { quick::size_bar(g, b, q, d, on) } else { quick::size_tile(g, b, q, d, on) }
            continue;
        }
        let picture = b.id == "profile" || b.id.starts_with("app:");
        if picture {
            if on {
                g.halo(big, r, 8., 18., 0.26);
                g.rect(big, r, WHITE)
            }
            if b.id == "profile" {
                g.rect(q, 30., d.avatar_color);
                g.avatar(&d.avatar, q, 24)
            } else {
                g.rect(q, 30., [0.094, 0.094, 0.094, 1.]);
                if !g.image(&b.art, q, 30., true) {
                    images.want(&b.art, APP.0, APP.1);
                    if let Some(ch) = b.title.chars().next() {
                        g.text(&ch.to_string(), q, 22, WHITE, true)
                    }
                }
            }
            continue;
        }
        let blue = g.look.skin.map(|s| s.on).or(g.look.on).unwrap_or([0.239, 0.545, 1., 1.]);
        // The wallpaper icon after OK: ◀ ▶ belong to it now.
        if on && d.adjusting && b.id == "wallTop" {
            g.rect(grow(big, 3.), r + 3., WHITE);
            g.rect(big, r, blue);
            g.text("◀ ▶", big, 20, WHITE, true);
            continue;
        }
        if on {
            g.focus(big, r)
        } else if b.on && round && g.black() {
            g.on_disc(q, r, blue, &b.icon, 17.);
            continue;
        } else if b.on && round {
            g.picked(q, r, blue)
        } else if b.on {
            g.switched_on(q, r, [1., 1., 1., 0.22]);
            if let Some(skin) = g.look.skin {
                g.rect(q, r, skin.chosen)
            }
        } else {
            g.leaf(q, r)
        }
        if round {
            g.icon(&b.icon, grow(q, -17.), c);
            continue;
        }
        let disc = [q[0] + 14., q[1] + (h - 44.) * 0.5, 44., 44.];
        if b.on && b.id != "brightness" {
            g.on_disc(disc, 22., blue, &b.icon, 10.)
        } else {
            g.rect(disc, 22., if on { [0., 0., 0., 0.10] } else { [1., 1., 1., 0.08] });
            g.icon(&b.icon, grow(disc, -10.), c)
        }
        if b.id == "brightness" {
            let track = [q[0] + 74., q[1] + (h - 12.) * 0.5, w - 146., 12.];
            let (rest, full) = g.track(on);
            g.rect(track, 6., rest);
            let length = b.note.parse::<u8>().unwrap_or(0).min(100) as f32 * track[2] / 100.;
            if length > 0. {
                g.rect([track[0], track[1], length, 12.], 6f32.min(length * 0.5), full)
            }
            g.text(&b.note, [q[0] + w - 62., q[1], 52., h], 22, c, true);
            continue;
        }
        let arrows = w > 300. && (b.id == "pictureCycle" || (b.id == "wallpaperCycle" && d.adjusting));
        let room = w - 78. - if arrows { 58. } else { 0. };
        g.text(&b.title, [q[0] + 68., q[1] + h * 0.5 - 25., room, 26.], 22, c, false);
        // One line under the name; Pixel Cleaning says when it finished.
        let note = b.note.lines().last().unwrap_or("");
        let run = note.strip_prefix("Finished · ").map(|at| format!("Last run · {at}"));
        g.text(run.as_deref().unwrap_or(note), [q[0] + 68., q[1] + h * 0.5 + 2., room, 22.], 18, if on { [c[0], c[1], c[2], 0.80] } else if b.on { [1., 1., 1., 0.88] } else { faint }, false);
        if arrows {
            g.text("◀ ▶", [q[0] + w - 69., q[1], 58., h], 20, c, true)
        }
    }
    g.alpha = whole;
    g.clip(None);
    let line = if d.moving {
        "◀ ▶ ▲ ▼ move it · OK puts it here"
    } else if d.adjusting || d.sizing {
        d.adjust_hint()
    } else if g.unlit {
        ""
    } else {
        &d.buttons[d.at].line
    };
    g.text(line, [x + 20., from + height - 48., 440., 30.], 22, [1., 1., 1., 0.85], true)
}
