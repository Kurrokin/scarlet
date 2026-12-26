//! Match the launcher panel insets and the two Recently opened layouts.
use super::*;
/// The input picker and its page Manage inputs, for each of the picker's sizes: every number of its own, none worked out from another size.
/// The panel is as high as its rows. Nothing is cut and nothing scrolls: four inputs and the last row are 572 high at most.
struct Size {
    w: f32,
    r: f32,
    pad: f32,
    title: (f32, f32, u16),
    list: f32,
    row: f32,
    gap: f32,
    round: f32,
    /// The logo: side, corner, and its place in the row.
    chip: (f32, f32, f32),
    text: f32,
    name: (f32, f32, u16),
    state: (f32, f32, u16),
    dot: (f32, f32),
    manage: f32,
    bottom: f32,
}
const SMALL: Size = Size { w: 400., r: 30., pad: 18., title: (20., 30., 22), list: 66., row: 64., gap: 8., round: 16., chip: (44., 12., 10.), text: 66., name: (8., 26., 20), state: (35., 22., 17), dot: (10., 18.), manage: 48., bottom: 18. };
const MEDIUM: Size = Size { w: 480., r: 34., pad: 22., title: (24., 32., 24), list: 76., row: 72., gap: 8., round: 18., chip: (52., 14., 10.), text: 74., name: (10., 28., 22), state: (39., 23., 18), dot: (10., 20.), manage: 52., bottom: 22. };
const LARGE: Size = Size { w: 580., r: 40., pad: 26., title: (28., 38., 30), list: 92., row: 88., gap: 10., round: 22., chip: (64., 18., 12.), text: 90., name: (12., 34., 27), state: (48., 28., 21), dot: (12., 24.), manage: 62., bottom: 26. };
pub(super) struct Picker<'a> {
    pub cfg: &'a Value,
    /// The input on the screen.
    pub current: Option<&'a str>,
    pub progress: f32,
    pub waiting: bool,
}
pub(super) fn picker(g: &mut Gpu, images: &mut Images<'_>, menu: &Menu, p: Picker, hits: &mut Vec<(Rect, Focus)>) {
    let Picker { cfg, current, progress, waiting } = p;
    let manage = menu.kind == ManageInputs;
    let s = match strv(&cfg["inputPickerSize"]) {
        "small" if !manage => &SMALL,
        "large" if !manage => &LARGE,
        _ => &MEDIUM,
    };
    let row = menu.current();
    // The last row of the picker leads to its other page and is lower.
    let n = row.items.len();
    let inputs = if manage { n } else { n.saturating_sub(1) };
    let shown = inputs.max(1) as f32;
    let h = s.list + shown * (s.row + s.gap) - if manage { s.gap } else { 0. } + if manage { 0. } else { s.manage } + s.bottom;
    let x = 1892. - s.w + (1. - progress) * 40.;
    let y = 28.;
    let rect = [x, y, s.w, h];
    hits.push((rect, Focus::Card));
    g.shadow(rect, s.r, 18., 48., 0.30);
    if manage && !g.liquid {
        g.rect(rect, s.r, [0.114, 0.114, 0.114, 1.])
    } else {
        g.glass(rect, s.r)
    }
    let (ty, th, size) = s.title;
    let side = if s.w > 500. { 52. } else { 44. };
    let left = if menu.back {
        let q = [x + s.pad, y + ty + (th - side) * 0.5, side, side];
        super::quick::arrow(g, q, 22., menu.arrow && !g.unlit);
        hits.push((grow(q, 6.), Focus::Arrow));
        s.pad + side + 14.
    } else {
        s.pad + 2.
    };
    g.text(&row.title, [x + left, y + ty, s.w - left - s.pad, th], size, WHITE, false);
    let inner = s.w - 2. * s.pad;
    let mut top = y + s.list;
    if inputs == 0 {
        let text = if waiting { "Looking for HDMI inputs…" } else { "No HDMI inputs are visible." };
        let c = if g.look.skin.is_some() { SUB } else { [1., 1., 1., 0.84] };
        g.text(text, [x + s.pad, top, inner, s.row], 20, c, true);
        top += s.row + s.gap
    }
    let logos = cfg["pickerLogos"] != false;
    let dots = cfg["pickerDot"] != false;
    for (i, t) in row.items.iter().enumerate() {
        let last = !manage && i + 1 == n;
        let q = [x + s.pad, top, inner, if last { s.manage } else { s.row }];
        let on = row.at == i && !g.unlit && !menu.arrow;
        let here = !last && !manage && matches!(&t.action, Launch(id) if Some(id.as_str()) == current);
        if on {
            g.focus(q, s.round)
        } else if here {
            g.switched_on(q, s.round, [1., 1., 1., 0.26])
        } else {
            g.leaf(q, s.round)
        }
        let c = if on { INK } else { WHITE };
        if last {
            g.text(&t.title, [q[0] + 20., top, inner - 40., s.manage], s.name.2 - 2, c, false);
        } else {
            let whole = g.alpha;
            g.alpha *= if t.dim { 0.70 } else { 1. };
            let (side, r, inset) = s.chip;
            let chip = [q[0] + inset, top + (s.row - side) * 0.5, side, side];
            if t.icon.is_empty() && logos {
                crate::marks::draw(g, t.logo, chip, r)
            } else {
                let small = grow(chip, -side * 0.19);
                if t.icon.is_empty() || !g.image(&t.icon, small, 0., false) {
                    g.icon(t.glyph, small, c);
                    images.want(&t.icon, 96, 96)
                }
            }
            // "HDMI 3 · PC" in the list: the name alone is the title, the port goes with the state.
            let (port, name) = t.title.split_once(" · ").unwrap_or(("", &t.title));
            let state = if here { "On the screen" } else { &t.note };
            let line = if port.is_empty() { state.to_owned() } else { format!("{port} · {state}") };
            let (wide, from) = s.dot;
            let dot = t.dot.filter(|_| dots && !manage);
            let room = inner - s.text - if dot.is_some() { from + wide + 12. } else { 20. };
            g.text(name, [q[0] + s.text, top + s.name.0, room, s.name.1], s.name.2, c, false);
            let faint = if on { [c[0], c[1], c[2], 0.80] } else if here { g.accent() } else if g.look.skin.is_some() { SUB } else { [1., 1., 1., 0.78] };
            g.text(&line, [q[0] + s.text, top + s.state.0, room, s.state.1], s.state.2, faint, false);
            if let Some([r, gr, b, _]) = dot {
                let k = if on && !g.black() { 0.6 } else { 1. };
                g.rect([q[0] + inner - from - wide, top + (s.row - wide) * 0.5, wide, wide], wide * 0.5, [r * k, gr * k, b * k, 1.])
            }
            g.alpha = whole
        }
        hits.push((q, Focus::Option(0, i)));
        top += q[3] + s.gap
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn picker_height(size: &str, inputs: usize) -> [f32; 2] {
    let s = match size { "small" => &SMALL, "large" => &LARGE, _ => &MEDIUM };
    [s.w, s.list + inputs.max(1) as f32 * (s.row + s.gap) + s.manage + s.bottom]
}

pub(super) fn recent(
    g: &mut Gpu,
    images: &mut Images<'_>,
    menu: &mut Menu,
    lane: u8,
    waiting: bool,
    motion: Motion,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let Motion { progress, dt } = motion;
    let row = &mut menu.groups[0];
    let scroll = &mut menu.scroll;
    // The tiles grow and shrink; their × has the second half of the list.
    let count = row.items.len();
    row.zoom.resize(count * 2, 0.);
    let mut growing = false;
    for i in 0..count {
        for (k, n) in [(i, 0), (count + i, 1)] {
            growing |= ease(&mut row.zoom[k], if i == row.at && lane == n && !g.unlit { 100. } else { 0. }, dt)
        }
    }
    let row = &*row;
    let glass = g.liquid;
    let n = row.items.len();
    let w = if glass { 250. } else { 290. };
    let h = w * 9. / 16.;
    let pitch = w + 26.;
    let total = n as f32 * pitch + 34.;
    let width = if glass {
        (total + 74.).clamp(780., 1760.)
    } else {
        1680.
    };
    let left = (1920. - width) * 0.5;
    let y = if glass {
        1010. - if n == 0 { 220. } else { 401. } + (1. - progress) * 56.
    } else {
        296. + (1. - progress) * 34.
    };
    if glass {
        g.glass([left, y, width, if n == 0 { 220. } else { 401. }], 46.)
    }
    hits.push(([left, y, width, if n == 0 { 220. } else { 401. }], Focus::Card));
    let header = if glass { left + 67. } else { 335. };
    g.text(
        &row.title,
        [header, y + 30., 520., 38.],
        if glass { 26 } else { 34 },
        WHITE,
        false,
    );
    if n == 0 {
        g.text(
            if waiting {
                "Loading…"
            } else {
                "Nothing open. Apps you open appear here."
            },
            [left, y + 75., width, 44.],
            15,
            SUB,
            true,
        );
        let q = [888., y + 133., 144., 46.];
        g.rect(q, 23., WHITE);
        g.text("Back", q, 19, INK, true);
        hits.push((q, Focus::RecentTile(0, 0)));
        return false;
    }
    let all = [1920. - header - 120., y + 30., 120., 38.];
    let lit = lane == 2 && !g.unlit;
    if lit {
        g.focus(all, 19.)
    } else {
        g.leaf(all, 19.)
    }
    g.text(
        if waiting && lane == 2 {
            "Closing…"
        } else {
            "Close all"
        },
        all,
        17,
        if lit { INK } else { WHITE },
        true,
    );
    hits.push((all, Focus::RecentTile(row.at, 2)));
    let room = if glass { width - 74. } else { width };
    let origin = (1920. - room.min(total)) * 0.5;
    let target = (*scroll)
        .clamp(
            ((row.at + 1) as f32 * pitch + 34. - room).max(0.),
            row.at as f32 * pitch,
        )
        .min((total - room).max(0.));
    let moving = ease(scroll, target, dt) | growing;
    let top = y + if glass { 96. } else { 140. };
    g.clip(Some([origin, top - 12., room, 320.]));
    let faint = g.faint();
    for (i, t) in row.items.iter().enumerate() {
        let x = origin + 30. + i as f32 * pitch - *scroll;
        let cx = x + w / 2.;
        let active = i == row.at && !g.unlit;
        let close = [cx - 23., top, 46., 46.];
        let sel = active && lane == 1;
        g.rect(
            grow(close, row.zoom[n + i] * 0.032),
            27.,
            if sel { [0.898, 0.282, 0.302, 1.] } else { faint },
        );
        g.text("×", close, 29, WHITE, true);
        let on = active && lane == 0;
        let k = row.zoom[i] * 0.00045;
        let q = [x - w * k, top + 62. - h * k, w * (1. + 2. * k), h * (1. + 2. * k)];
        let radius = if glass { 24. } else { 16. };
        if t.glyph.is_empty() {
            images.card(g, q, t, on, false, radius)
        } else {
            if on {
                g.rect(grow(q, 4.), radius + 4., WHITE)
            }
            // The inputs' own dark grey is the panel's: the tile would have no shape.
            let [red, green, blue, _] = g.tint.map(|v| v + 0.09);
            let own = t.icon.is_empty() && !t.logo.is_empty();
            if own {
                crate::marks::draw(g, t.logo, q, radius)
            } else if g.look.on.is_some() {
                // Opaque first: under focus a white ring lies behind it.
                let [red, green, blue] = g.look.fill;
                g.rect(q, radius, [red, green, blue, 1.]);
                g.leaf(q, radius)
            } else {
                g.rect(q, radius, if glass { [red, green, blue, 1.] } else { t.background })
            }
            // It grows with its tile.
            let side = 80. * (1. + 2. * k);
            let icon = [cx - side * 0.5, top + 62. + h / 2. - side * 0.5, side, side];
            if !own && !g.image(&t.icon, icon, 0., false) {
                images.want(&t.icon, 96, 96);
                g.icon(t.glyph, icon, WHITE);
            }
        }
        g.text(&t.title, [x, top + 80. + h, w, 25.], 19, WHITE, true);
        for (rect, level) in [(q, 0), (close, 1)] {
            let start = rect[0].max(origin);
            let end = (rect[0] + rect[2]).min(origin + room);
            if end > start {
                hits.push((
                    [start, rect[1], end - start, rect[3]],
                    Focus::RecentTile(i, level),
                ))
            }
        }
    }
    g.clip(None);
    g.text(
        "OK opens · ▲ closes an app · hold BACK in any app to come here",
        [left, top + h + 123., width, 26.],
        18,
        SUB,
        true,
    );
    moving
}
