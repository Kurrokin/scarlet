use super::*;
use crate::settings::{design, spec};

/// What lies under Blue Crimson's glass where a page is behind it.
pub(crate) const UNDER: [f32; 4] = [0.063, 0.071, 0.180, 1.];
/// Glass and Midnight pages sit on plates; the Classic look has none.
fn card(g: &mut Gpu, q: Rect, liquid: bool) {
    if liquid || g.midnight {
        g.panel(q, 38., true)
    }
}
pub(super) fn switched(t: &Tile) -> bool {
    t.toggle
}
/// The icon of a category.
pub(super) fn symbol(group: &str, key: &str) -> &'static str {
    match strv(&spec()[group][key][1]) {
        "dnd" => "moon",
        "" => "sliders",
        s => s,
    }
}
/// A heading that says where the page is: "HDMI inputs › HDMI 1", the way there fainter.
pub(super) fn heading(g: &mut Gpu, m: &Menu, [x, y, w, h]: Rect) {
    let title = &m.current().title;
    let Some(parent) = m.parent() else {
        return g.text(title, [x, y, w, h], 44, WHITE, false);
    };
    let way = format!("{parent}  ›  ");
    let size = if g.measure(&way, 44) + g.measure(title, 44) > w { 34 } else { 44 };
    let first = g.measure(&way, size);
    g.text(&way, [x, y, first + 1., h], size, [1., 1., 1., 0.58], false);
    g.text(title, [x + first, y, w - first, h], size, WHITE, false)
}
/// Aurora's switch: 68 x 40 with a 32 px knob that slides.
pub(in crate::shell) fn switch(g: &mut Gpu, q: Rect, checked: bool, on: bool, knob: f32) {
    g.toggle(q, checked, on, knob)
}
/// A switch that does nothing now is as faint as its name.
pub(super) fn dimmed(g: &mut Gpu, dim: bool, draw: impl FnOnce(&mut Gpu)) {
    let alpha = g.alpha;
    if dim {
        g.alpha *= 0.55
    }
    draw(g);
    g.alpha = alpha
}
/// The setting under focus in words: what it does, why it does nothing now, and what it works with.
pub(super) struct Words<'a> {
    pub does: &'a str,
    pub why: &'a str,
    pub with: &'static str,
}
pub(super) fn words(t: &Tile) -> Words<'_> {
    // Without that a greyed row has only its reason.
    let both = t.dim && !t.does.is_empty();
    let why = if both { t.about.as_str() } else { "" };
    // "For the Home layout Stillwater." says already what it works with.
    Words { does: if both { &t.does } else { &t.about }, why, with: if why.starts_with("For ") { "" } else { t.with } }
}
/// The colour of "why not now".
pub(super) const REST: [f32; 4] = [1., 0.80, 0.42, 1.];
/// The same under a list, on one line: what the rows themselves do not say.
fn foot(m: &Menu, about: bool) -> String {
    let Some(t) = m.current().selected().filter(|_| !m.side && !m.reordering) else { return String::new() };
    let w = words(t);
    let mut parts: Vec<String> = vec![];
    if about || !w.why.is_empty() {
        parts.push(w.does.to_owned())
    }
    if about && !w.why.is_empty() {
        parts.push(w.why.to_owned())
    }
    if !w.with.is_empty() && (w.why.is_empty() || !about) {
        parts.push(format!("Works with: {}", w.with))
    }
    parts.retain(|s| !s.is_empty());
    parts.join("  ·  ")
}
const HOLD_HINT: &str = "Hold OK to move or reset it";
/// What a held OK does here; nothing where nothing moves.
pub(super) fn hint(m: &Menu, tiles: bool) -> &'static str {
    let row = m.current();
    match (m.reordering, m.side) {
        (true, false) if tiles => "◀ ▶ ▲ ▼ move it · OK saves · BACK cancels",
        (true, _) => "▲ ▼ move it · OK saves · BACK cancels",
        (false, false) if row.key == "picker-order" => "OK picks it up · ▲ ▼ move it · OK puts it down",
        (_, true) if m.groups[m.group].key != "power" => "Hold OK on a category to move it",
        (_, false) if !crate::shell::shelves::fixed(row.key) && row.items.len() > 1 && row.selected().is_some_and(|t| !t.id.is_empty()) => HOLD_HINT,
        _ => "",
    }
}
fn control(g: &mut Gpu, t: &Tile, q: Rect, on: bool, knob: f32, tiles: bool, classic: bool) {
    let [x, y, w, h] = q;
    let c = if on { INK } else { WHITE };
    let sub = if on { [0.12, 0.12, 0.12, 0.76] } else { SUB };
    // A setting that does nothing now stays in its place, faint.
    let c = [c[0], c[1], c[2], if t.dim { 0.55 } else { 1. }];
    let about = t.about.as_str();
    let toggle = switched(t);
    let radius = if tiles { 28. } else { 20. };
    if on {
        g.focus(q, radius)
    } else {
        g.leaf(q, radius)
    }
    let icon = if t.glyph.is_empty() { "sliders" } else { t.glyph };
    let (width, left, top) = if tiles {
        g.icon(icon, [x + 21., y + 17., 42., 42.], c);
        (w - 42., x + 21., y + 68.)
    } else if classic {
        (w - 370., x + 22., y + (h - 30.) * 0.5)
    } else {
        let alone = about.is_empty();
        (w - 370., x + 28., y + if alone { (h - 30.) / 2. } else { (h - 60.) / 2. - 1. })
    };
    if tiles {
        // Three lines in all: a long title takes two of them, else the description does (Aurora wraps both).
        let title = wrap(g, &t.title, 23, width);
        let mut y = top;
        for i in 0..title.len().min(2) {
            let line = if i == 0 { title[0].clone() } else { title[1..].join(" ") };
            g.text(&line, [left, y, width, 28.], 23, c, false);
            y += 28.
        }
        let about = wrap(g, about, 19, width);
        let lines = if title.len() > 1 { 1 } else { 2 };
        for i in 0..about.len().min(lines) {
            let line = if i + 1 == lines { about[i..].join(" ") } else { about[i].clone() };
            g.text(&line, [left, y + 4., width, 25.], 19, sub, false);
            y += 25.
        }
    } else {
        g.text(
            &t.title,
            [left, top, width, 30.],
            if classic { 21 } else { 24 },
            c,
            false,
        );
    }
    if !classic && !tiles {
        g.text(
            about,
            [left, top + 33., width + 100., 27.],
            20,
            sub,
            false,
        );
    }
    if toggle && !classic {
        let q = if tiles {
            [x + 21., y + h - 55., 68., 40.]
        } else {
            [x + w - 96., y + (h - 40.) / 2., 68., 40.]
        };
        dimmed(g, t.dim, |g| switch(g, q, t.checked, on, knob));
        return;
    }
    let value = match (toggle, t.checked) {
        (true, true) => "On",
        (true, false) => "Off",
        _ => t.note.as_str(),
    };
    // A chevron for rows that open something, else the value.
    let (size, faint) = if value == "›" && !classic {
        (32, 0.55)
    } else {
        (22, 0.76)
    };
    let limit = if tiles { w - 42. } else { 330. };
    let measured = g.measure(value, size).min(limit);
    g.text(
        value,
        [
            if tiles { left } else { x + w - 28. - measured },
            if tiles { y + h - 52. } else { y + (h - 34.) / 2. },
            measured + 1.,
            34.,
        ],
        size,
        [c[0], c[1], c[2], faint * c[3]],
        false,
    );
}

pub(super) fn draw(
    g: &mut Gpu,
    data: &Data,
    m: &mut Menu,
    hits: &mut Vec<(Rect, Focus)>,
    progress: f32,
    dt: f32,
) -> bool {
    let look = design(data, m.kind);
    let side = look == "sidebar";
    let tiles = look == "tiles";
    let classic = look == "classic";
    let group = crate::settings::group(m.kind);
    let title = crate::settings::name(data, m.kind);
    let glass = g.liquid;
    let dy = 32. * (1. - progress);
    // Over another app without glass the darkened picture itself lies behind.
    if !g.bare {
        veil(g, crate::model::look(data, "settings"), glass);
    }
    if look == "columns" {
        return crimson_pages::settings(g, data, m, hits, progress, dt);
    }
    // A page or category that just changed fades in, 10 px up, over 0.16 s.
    let shown = entered(m.turned);
    let alpha = g.alpha;
    let r = m.page_mut();
    if r.zoom.len() != r.items.len() {
        r.zoom = r
            .items
            .iter()
            .map(|t| if t.checked { 100. } else { 0. })
            .collect()
    }
    let mut moving = shown < 1.;
    for (knob, t) in r.zoom.iter_mut().zip(&r.items) {
        if switched(t) {
            moving |= ease(knob, if t.checked { 100. } else { 0. }, dt)
        }
    }
    if side || m.side {
        let n = m.groups.len();
        let (x, y, w, cols, pitch, top) = if side {
            (96., 54. + dy, 420., 1, 62., 76.)
        } else {
            // A few categories stand in the middle of the screen, not at its top.
            let height = n.div_ceil(2) as f32 * 96. + 212.;
            (330., if n < 10 { (1080. - height) * 0.5 } else { 54. } + dy, 1260., 2, 96., 128.)
        };
        let height = if side {
            972.
        } else {
            n.div_ceil(2) as f32 * pitch + 212.
        };
        card(g, [x, y, w, height], glass);
        if side {
            g.label(
                title,
                [x + 34., y + 34., w - 60., 30.],
                17,
                [1., 1., 1., 0.58],
                2.4,
            )
        } else {
            g.text(title, [x + 56., y + 40., w - 60., 56.], 44, WHITE, false)
        }
        for (i, row) in m.groups.iter().enumerate() {
            let q = if side {
                [x + 16., y + top + i as f32 * pitch, 388., 58.]
            } else {
                [
                    x + 56. + (i % cols) as f32 * 581.,
                    y + top + (i / cols) as f32 * pitch,
                    567.,
                    84.,
                ]
            };
            let active = m.side && m.hover.map_or(m.group == i, |h| h == i) && !g.unlit;
            let color = if active { INK } else { WHITE };
            if active && m.reordering {
                g.rect(grow(q, 4.), 22., [0.5, 0.7, 1., 1.]);
            }
            if active {
                g.focus(q, 18.)
            } else if m.group == i && side {
                g.picked(q, 18., [1., 1., 1., 0.2])
            } else if !side {
                g.leaf(q, 18.)
            }
            g.icon(
                symbol(group, row.key),
                [q[0] + 19., q[1] + q[3] / 2. - 14., 28., 28.],
                color,
            );
            if side {
                g.text(&row.title, [q[0] + 63., q[1], q[2] - 78., q[3]], 22, color, false)
            } else {
                g.text(&row.title, [q[0] + 63., q[1] + 11., q[2] - 118., 30.], 24, color, false);
                let line = strv(&spec()[group][row.key][2]);
                g.text(line, [q[0] + 63., q[1] + 43., q[2] - 118., 26.], 18, [color[0], color[1], color[2], 0.72], false);
            }
            if !side {
                g.text("›", [q[0] + q[2] - 50., q[1], 38., q[3]], 24, color, true);
            }
            hits.push((q, Focus::Category(i)));
        }
        g.text(
            if side || !m.reordering { hint(m, tiles) } else { "◀ ▶ ▲ ▼ move it · OK saves · BACK cancels" },
            [x + 12., y + height - 62., w - 24., 35.],
            if side { 18 } else { 20 },
            SUB,
            true,
        );
        if !side {
            return moving;
        }
    }
    m.wrap(g, data);
    let row = &m.groups[m.group];
    let summary = if m.sub.is_empty() { strv(&spec()[group][row.key][2]) } else { "" };
    let (x, y, w, h, pitch, columns) = if side {
        card(g, [548., 54. + dy, 1276., 972.], glass);
        g.alpha = alpha * shown;
        g.lift = 10. * (1. - shown);
        heading(g, m, [594., 90. + dy, 1180., 52.]);
        let line = foot(m, false);
        // Under the page's own heading: whose line it is has to be said.
        let line = m.current().selected().filter(|_| !line.is_empty()).map(|t| format!("{}  ·  {line}", t.title)).unwrap_or_default();
        g.text(if line.is_empty() { summary } else { &line }, [594., 146. + dy, 1180., 30.], 21, SUB, false);
        (594., 200. + dy, 1184., 800., 88., 1)
    } else if tiles || classic {
        let width = if tiles { 1580. } else { 1100. };
        let left = (1920. - width) / 2.;
        card(g, [left, 54. + dy, width, 972.], glass);
        // While something is moved the line at the foot is free, and the heading keeps its size.
        let way = if m.side || m.reordering { "" } else { hint(m, tiles) };
        let w = if m.reordering { g.measure(HOLD_HINT, 18) + 32. } else if way.is_empty() { 0. } else { g.measure(way, 18) + 32. };
        heading(g, m, [left + 56., 96. + dy, width - 112. - w, 56.]);
        g.text(way, [left + width - 24. - w, 112. + dy, w, 28.], 18, SUB, false);
        // Not under the list that opens over it.
        let line = if m.reordering { hint(m, tiles).to_owned() } else { foot(m, classic) };
        g.text(&line, [left + 56., 982. + dy, width - 112., 28.], 18, [SUB[0], SUB[1], SUB[2], SUB[3] * m.pane], true);
        (
            left + 52.,
            182. + dy,
            width - 104.,
            // Nine rows of the Classic look fit exactly.
            if tiles { 770. } else { 776. },
            if tiles { 244. } else { 86. },
            if tiles { 4 } else { 1 },
        )
    } else {
        card(g, [84., 60. + dy, 500., 960.], glass);
        card(g, [618., 60. + dy, 1218., 960.], glass);
        g.alpha = alpha * shown;
        g.lift = 10. * (1. - shown);
        g.rect([133., 125. + dy, 132., 132.], 36., [1., 1., 1., 0.12]);
        g.icon(symbol(group, row.key), [161., 153. + dy, 76., 76.], WHITE);
        if let Some(parent) = m.parent() {
            // A page inside the category: where it belongs, then its own name.
            g.text(&format!("{parent}  ›"), [132., 282. + dy, 408., 30.], 22, [1., 1., 1., 0.62], false);
            for (i, line) in wrap(g, &m.current().title, 40, 408.).iter().take(2).enumerate() {
                g.text(line, [132., 316. + dy + 48. * i as f32, 420., 48.], 40, WHITE, false)
            }
        } else {
            g.text(&row.title, [132., 286. + dy, 408., 70.], 54, WHITE, false);
            for (i, line) in m.wrapped.help.iter().enumerate() {
                g.text(line, [132., 372. + dy + 34. * i as f32, 408., 34.], 24, SUB, false);
            }
        }
        // The setting under focus, over the line about holding OK: from the bottom, so that it never meets the heading.
        if let Some(t) = m.current().selected().filter(|_| !m.side) {
            let w = words(t);
            let mut lines: Vec<(String, u16, [f32; 4])> = wrap(g, &t.title, 26, 408.).into_iter().take(2).map(|l| (l, 26, WHITE)).collect();
            for (text, color) in [(w.does.to_owned(), SUB), (w.why.to_owned(), REST), (if w.with.is_empty() { String::new() } else { format!("Works with: {}", w.with) }, [1., 1., 1., 0.58])] {
                lines.extend(wrap(g, &text, 21, 408.).into_iter().take(4).map(|l| (l, 21, color)))
            }
            let mut top = 936. + dy - 30. * lines.len() as f32;
            g.rect([132., top - 22., 408., 1.], 0., [1., 1., 1., 0.12]);
            for (line, size, color) in &lines {
                g.text(line, [132., top, 420., 30.], *size, *color, false);
                top += 30.
            }
        }
        g.text(hint(m, tiles), [132., 968. + dy, 440., 28.], 18, SUB, false);
        (658., 100. + dy, 1138., 864., 96., 1)
    };
    let row = m.current();
    let mut pos = 0f32;
    let mut target = 0.;
    for i in 0..row.items.len() {
        if i == row.at {
            target = pos;
        }
        if (i + 1) % columns == 0 || i + 1 == row.items.len() {
            pos += pitch;
        }
    }
    let goal = (target + pitch - h).clamp(0., (pos - h).max(0.));
    moving |= ease(&mut m.scroll, goal, dt);
    let row = m.current();
    // Room for the focus ring at the sides.
    // The sidebar's list runs to the edge of its card, as Aurora's does.
    g.clip(Some([x - 12., y - 8., w + 24., h + if side { 32. } else { 16. }]));
    let mut top = y - m.scroll;
    let width = (w + 18.) / columns as f32 - 18.;
    for (i, item) in row.items.iter().enumerate() {
        let q = [
            x + (i % columns) as f32 * (width + 18.),
            top,
            width,
            pitch - if tiles { 18. } else { 10. },
        ];
        let start = top.max(y);
        let end = (top + q[3]).min(y + h);
        if end > start {
            let knob = row.zoom.get(i).copied().unwrap_or(0.) / 100.;
            let here = !m.side && row.at == i && !g.unlit;
            if here && m.reordering {
                g.rect(grow(q, 4.), if tiles { 32. } else { 24. }, [0.5, 0.7, 1., 1.])
            }
            control(g, item, q, here, knob, tiles, classic);
            hits.push(([q[0], start, width, end - start], Focus::Option(m.group, i)));
        }
        if (i + 1) % columns == 0 {
            top += pitch;
        }
    }
    g.clip(None);
    if !tiles && goal + h + 1. < pos {
        g.text("▼", [x, y + h + 3., w, 14.], 14, SUB, true)
    }
    g.alpha = alpha;
    g.lift = 0.;
    moving
}

pub(super) fn options(
    g: &mut Gpu,
    m: &mut Menu,
    wheel: &timer::Wheel,
    data: &Data,
    hits: &mut Vec<(Rect, Focus)>,
    progress: f32,
    dt: f32,
) -> bool {
    let Options(section) = m.kind else {
        return false;
    };
    // Switches slide, as on the settings pages. A list that has just opened starts where they stand.
    let row = &mut m.groups[0];
    let first = row.zoom.first().copied();
    if row.zoom.len() != row.items.len() {
        row.zoom = row.items.iter().map(|t| if t.checked { 100. } else { 0. }).collect();
        if let (Section::Wifi | Section::Bluetooth | Section::Cast(_), Some(first), Some(knob)) = (section, first, row.zoom.first_mut()) {
            // The networks come and go; its switch does not.
            *knob = first
        }
    }
    let mut sliding = false;
    for (knob, t) in row.zoom.iter_mut().zip(&row.items).filter(|(_, t)| t.toggle) {
        sliding |= ease(knob, if t.checked { 100. } else { 0. }, dt)
    }
    if dialog::is(m.kind) {
        dialog::draw(g, m, hits, progress);
        return false;
    }
    // Privacy (Glasshouse) labels are long: those pages are 680 px wide and end with Aurora's help note.
    let privacy = matches!(section, Section::Privacy(_));
    let pc = section == Section::PcEpisodes;
    // From the settings in columns it opens in the third one, 132 px lower, and does not slide.
    let inside = m.inside;
    let bind = matches!(section, Section::Bind(_) | Section::BindTo(..));
    let pw = if inside { 604. } else if bind { 678. } else if privacy { 680. } else if pc { 560. } else { 440. };
    let edge = m.beside.map_or(1892., |b| b.0);
    let x = if inside { 1220. } else { edge - pw + 40. * (1. - progress) };
    let first_hit = hits.len();
    let row = &m.groups[0];
    // Wi-Fi's switch stands across from the title, not in the list.
    let head = usize::from(matches!(section, Section::Wifi | Section::Bluetooth | Section::Cast(_)) && row.items[0].toggle);
    let profiles = section == Section::Profiles;
    let reserve = if m.wrapped.help.is_empty() {
        0.
    } else {
        14. + 24. * m.wrapped.help.len() as f32
    };
    let titles = m.wrapped.title.len().clamp(1, 2);
    let lower = 30. * (titles - 1) as f32;
    // As tall as its rows, to the pixel: 101 above the list, 1 below it, no gap after the last row.
    let fit = 92. + lower + reserve;
    let h = if inside {
        864.
    } else if profiles {
        780.
    } else if pc {
        // Whole rows, and the same height before the episodes are there.
        1024.
    } else if privacy {
        // Ends above the toast line (y 957). Beside a settings page it is as tall as its rows.
        (fit + 70. * row.items.len() as f32).clamp(if m.beside.is_some() { 160. } else { 780. }, 900.)
    } else {
        // Beside a settings page it is as tall as its rows; over Quick Settings it covers the drawer.
        let rows = fit + 6. * head as f32 + 70. * (row.items.len() - head) as f32;
        match (m.beside.is_some(), section) {
            (true, Section::Volume | Section::TvBar) => 340.,
            (true, Section::Sleep) => 752.,
            (true, _) => rows.min(960.),
            _ => rows.clamp(m.over.clamp(780., 1024.), 1024.),
        }
    };
    let drop = match m.beside {
        _ if inside => 132.,
        Some((_, top)) => (top - 28.).clamp(60., 1020. - h).max(28.) - 28.,
        None => 0.,
    };
    g.lift += drop;
    let panel = [x, 28., pw, h];
    // Blue Crimson's glass over its own light is thin: the rows beside it must not show through.
    if m.beside.is_some() && (bind || g.navy()) {
        g.rect(panel, 34., UNDER)
    }
    g.panel(panel, 34., false);
    hits.push((panel, Focus::Card));
    // The way back stands before the title; without it the title is where it always was.
    let left = if m.back { 83. } else { 23. };
    if m.back {
        let q = [x + 23., 46., 48., 48.];
        super::quick::arrow(g, q, 24., m.arrow && !g.unlit);
        hits.push((grow(q, 6.), Focus::Arrow))
    }
    for (i, line) in m.wrapped.title.iter().take(2).enumerate() {
        g.text(line, [x + left, 55. + 30. * i as f32, pw - 23. - left, 30.], 24, WHITE, false);
    }
    // While it has the focus no row is lit.
    let unlit = g.unlit;
    g.unlit |= m.arrow;
    let moving = rest(g, m, wheel, data, hits, Rest { section, x, pw, h, inside, bind, pc, profiles, head, reserve, lower, drop, first_hit, dt });
    g.unlit = unlit;
    moving | sliding
}
struct Rest {
    section: Section,
    x: f32,
    pw: f32,
    h: f32,
    inside: bool,
    bind: bool,
    pc: bool,
    profiles: bool,
    head: usize,
    reserve: f32,
    lower: f32,
    drop: f32,
    first_hit: usize,
    dt: f32,
}
/// What stands under the title of a panel.
fn rest(g: &mut Gpu, m: &mut Menu, wheel: &timer::Wheel, data: &Data, hits: &mut Vec<(Rect, Focus)>, r: Rest) -> bool {
    let Rest { section, x, pw, h, inside, bind, pc, profiles, head, reserve, lower, drop, first_hit, dt } = r;
    let row = &m.groups[0];
    if section == Section::Volume || section == Section::TvBar {
        let volume = section == Section::Volume;
        let level = if volume {
            get(data, "volume")["volume"].as_u64().map(|v| (v.min(100) as f32 / 100., v.to_string()))
        } else {
            tv_settings::level(data)
        };
        let steps = if volume { None } else { tv_settings::stepped(data) };
        let thumbs = steps.is_some();
        let count = steps.as_ref().map_or(10, |s| s.0);
        if let Some((_, name)) = steps {
            // The word for the step, across from the title.
            let w = g.measure(&name, 20);
            g.text(&name, [x + pw - 23. - w, 55., w + 1., 30.], 20, WHITE, false)
        }
        if let Some((share, text)) = level {
            // The bar, its track and the number; wider inside the settings in columns.
            let (q, left, long, number, tw) = if inside {
                ([x + 23., 112., 558., 72.], x + 42., 460., [x + 506., 112., 64., 72.], 558.)
            } else {
                ([x + 17., 112., 406., 72.], x + 36., 305., [x + 355., 112., 48., 72.], 394.)
            };
            let small = if inside || thumbs { 18 } else { 15 };
            // On the way back nothing here is lit.
            let on = !g.unlit;
            if !on {
                g.leaf(q, 23.)
            } else if inside {
                g.focus(q, 23.)
            } else {
                g.rect(q, 23., WHITE)
            }
            let ground = if on { [0., 0., 0., 0.16] } else { [1., 1., 1., 0.2] };
            if !thumbs {
                g.rect([left, 142., long, 12.], 6., ground);
            }
            let fill = if g.look.skin.is_some() { g.accent() } else { [0.184, 0.486, 0.941, 1.] };
            let width = long * share;
            if thumbs {
                let part = (long - (count - 1) as f32 * 4.) / count as f32;
                let n = (share * count as f32).round() as usize;
                for i in 0..count {
                    let q = [left + i as f32 * (part + 4.), 142., part, 12.];
                    g.rect(q, 4., if i < n { fill } else { ground })
                }
            } else if width > 0. {
                g.rect(
                    [left, 142., width, 12.],
                    6_f32.min(width / 2.),
                    fill,
                )
            }
            g.text(&text, number, 18, if on { INK } else { WHITE }, true);
            if !volume {
                // Where the zero is, for values on both sides of it.
                let i = tv_settings::open_item(data);
                if let (Some(min), Some(max)) = (i["min"].as_f64(), i["max"].as_f64()) {
                    if min < 0. && max > 0. {
                        g.rect([left - 1. + long * (-min / (max - min)) as f32, 136., 2., 24.], 1., [0., 0., 0., 0.35])
                    }
                }
                let about = wrap(g, strv(&i["about"]), small, tw);
                for (n, line) in about.iter().take(3).enumerate() {
                    let at = if inside || thumbs { 238. + 26. * n as f32 } else { 232. + 20. * n as f32 };
                    g.text(line, [x + 23., at, tw, if inside { 26. } else { 20. }], small, [1., 1., 1., 0.65], !inside)
                }
            }
            g.text(
                if volume { "◀ ▶ changes the volume" } else { "◀ ▶ changes it · BACK when done" },
                [x + 23., 200., tw, if inside { 28. } else { 24. }],
                small,
                SUB,
                !inside,
            );
            hits.push((q, Focus::Option(0, 0)));
        } else {
            g.text(
                "Waiting for the TV…",
                [x + 23., 130., pw - 46., 32.],
                18,
                SUB,
                true,
            )
        }
        lower_hits(g, &mut hits[first_hit..], drop);
        return false;
    }
    if section == Section::Sleep {
        let left = wheel.duration();
        g.text(":", [x + 196., 261., 48., 68.], 45, WHITE, true);
        for (col, base, unit, range) in [(0, wheel.hour, 1, 24), (1, wheel.minute, 5, 60)] {
            let l = x + 66. + col as f32 * 178.;
            for i in -2_i32..=2 {
                let n = (base + i * unit).rem_euclid(range);
                let q = [l, 261. + i as f32 * 68., 130., 68.];
                let on = i == 0 && row.at == 0 && wheel.column == col && !g.unlit;
                if on {
                    g.rect(q, 18., WHITE)
                }
                let alpha = match i.abs() {
                    0 => 1.,
                    1 => 0.45,
                    _ => 0.18,
                };
                g.text(
                    &format!("{n:02}"),
                    q,
                    if i == 0 { 56 } else { 32 },
                    if on { INK } else { [1., 1., 1., alpha] },
                    true,
                );
            }
        }
        hits.push(([x + 23., 116., 394., 392.], Focus::Option(0, 0)));
        g.text(
            &format!("Turns off in {}", customize::span(left)),
            [x + 23., 488., 394., 30.],
            20,
            SUB,
            true,
        );
        for i in 1..3 {
            let q = [x + 23., 532. + 70. * (i - 1) as f32, 394., 60.];
            let t = &row.items[i];
            let on = row.at == i && !g.unlit;
            let c = if on { INK } else { WHITE };
            if on {
                g.focus(q, 18.)
            } else {
                g.leaf(q, 18.)
            }
            let w = g.measure(&t.note, 16);
            g.text(&t.title, [x + 43., q[1], 338. - w, 60.], 20, c, false);
            g.text(&t.note, [x + 396. - w, q[1], w + 1., 60.], 16, c, false);
            hits.push((q, Focus::Option(0, i)));
        }
        g.text(
            "▲ ▼ change the time · ▶ after minutes reaches",
            [x + 23., 684., 394., 20.],
            15,
            SUB,
            true,
        );
        g.text(
            "actions · OK starts the timer",
            [x + 23., 704., 394., 20.],
            15,
            SUB,
            true,
        );
        lower_hits(g, &mut hits[first_hit..], drop);
        return false;
    }
    if profiles {
        for (i, t) in row.items.iter().enumerate() {
            let cx = x + 86. + (i % 3) as f32 * 134.;
            let top = 110. + (i / 3) as f32 * 158.;
            let on = row.at == i && !g.unlit;
            // Aurora: scale(1.1) and a 4 px white ring.
            let r = if on { 55. } else { 50. };
            let face = [cx - r, top + 50. - r, 2. * r, 2. * r];
            if on {
                g.rect(grow(face, 4.), r + 4., WHITE)
            }
            g.rect(
                face,
                r,
                if matches!(t.action, Type(_)) {
                    g.faint()
                } else {
                    t.background
                },
            );
            g.avatar(&t.note, face, if on { 48 } else { 44 });
            let name = if t.checked {
                format!("{} ✓", t.title)
            } else {
                t.title.clone()
            };
            g.text(&name, [cx - 63., top + 110., 126., 22.], 17, WHITE, true);
            hits.push(([cx - 63., top, 126., 134.], Focus::Option(0, i)));
        }
        g.text(
            "OK switches · hold OK to rename,",
            [x + 23., 440., 394., 20.],
            15,
            SUB,
            true,
        );
        g.text(
            "change the picture or delete",
            [x + 23., 460., 394., 20.],
            15,
            SUB,
            true,
        );
        lower_hits(g, &mut hits[first_hit..], drop);
        return false;
    }
    let tall = if inside { 56. } else { 60. };
    let (start, step, height) = if inside {
        (110. + lower, 64., h - 122. - reserve - lower)
    } else {
        // The ring of Wi-Fi's switch needs a little air above the list.
        let air = 6. * head as f32;
        (101. + lower + air, 70., h - 102. - reserve - lower - air)
    };
    // Whole rows only: none is cut by the help under it.
    let whole = ((height + step - tall) / step).floor() * step - (step - tall);
    let long = (row.items.len() - head) as f32 * step - (step - tall) > whole;
    let height = if long { whole } else { height };
    let end = start + height;
    let goal = (row.at.saturating_sub(head) as f32 * step - height * 0.5 + 30.).clamp(
        0.,
        ((row.items.len() - head) as f32 * step - (step - tall) - height).max(0.),
    );
    let goal = (goal / step).round() * step;
    let moving = ease(&mut m.scroll, goal, dt);
    if head == 1 {
        // Aurora's switch, across from the title. OK or a click on it.
        let t = &row.items[0];
        let q = [x + pw - 23. - 68., 50., 68., 40.];
        if row.at == 0 && !g.unlit {
            g.rect(grow(q, 6.), 26., WHITE);
            g.rect(grow(q, 3.), 23., [0.114, 0.114, 0.114, 1.])
        }
        dimmed(g, t.dim, |g| switch(g, q, t.checked, false, row.zoom[0] / 100.));
        hits.push((grow(q, 6.), Focus::Option(0, 0)))
    }
    g.clip(Some([x + 1., start - 20., pw - 2., height + 32.]));
    for (i, t) in row
        .items
        .iter()
        .enumerate()
        .skip(head.max((m.scroll / step) as usize))
    {
        let y = start + (i - head) as f32 * step - m.scroll;
        if y >= end {
            break;
        }
        let on = i == row.at && !g.unlit;
        let c = if on { INK } else { WHITE };
        let color = [c[0], c[1], c[2], if t.dim { 0.55 } else { 1. }];
        let q = [x + 23., y, pw - 46., tall];
        if on {
            g.focus(q, 18.)
        } else {
            g.leaf(q, 18.)
        }
        // The choice in use has the same mark in every list.
        let tick = t.note == "✓";
        let w = if tick { 24. } else if t.toggle { 68. } else { g.measure(&t.note, 18).min(pw * 0.55) };
        if t.toggle {
            let q = [x + pw - 40. - w, y + (tall - 40.) / 2., 68., 40.];
            dimmed(g, t.dim, |g| switch(g, q, t.checked, on, row.zoom[i] / 100.))
        }
        if tick {
            let c = if on { INK } else { g.accent() };
            g.icon("media-check", [x + pw - 44. - w, y + (tall - 24.) / 2., 24., 24.], c)
        }
        // A logo to choose stands before its name.
        let mark = if !t.logo.is_empty() { 52. } else if !t.glyph.is_empty() && matches!(section, Section::Pick(_)) { 42. } else { 0. };
        if !t.logo.is_empty() {
            crate::marks::draw(g, t.logo, [x + 33., y + (tall - 40.) / 2., 40., 40.], 11.)
        } else if mark > 0. {
            g.icon(t.glyph, [x + 40., y + (tall - 28.) / 2., 28., 28.], color)
        }
        // PC's episodes have the time left, or that they were watched, under the name; a button of the remote what it does.
        let under = if pc { &t.note } else if bind { &t.about } else { "" };
        let two = !under.is_empty();
        if two {
            g.text(under, [x + 43., y + 31., if pc { pw - 86. } else { pw - 110. }, 24.], 18, [color[0], color[1], color[2], 0.7 * color[3]], false)
        }
        g.text(
            &t.title,
            [x + 43. + mark - if mark > 50. { 8. } else { 0. }, if two { y + 5. } else { y }, if pc { pw - 86. } else { pw - 102. - w - mark }, if two { 28. } else { tall }],
            20,
            color,
            false,
        );
        g.text(
            if tick || t.toggle || pc { "" } else { &t.note },
            [x + pw - 44. - w, y, w + 1., tall],
            18,
            [color[0], color[1], color[2], 0.7 * color[3]],
            false,
        );
        hits.push((
            [
                x + 23.,
                y.max(start),
                pw - 46.,
                (y + tall).min(end) - y.max(start),
            ],
            Focus::Option(0, i),
        ));
    }
    if section == Section::Hidden && matches!(row.items[0].action, ClosePanel) {
        g.text(
            "Hold OK on an app in Apps to hide it here.",
            [x + 23., 185., 394., 28.],
            18,
            SUB,
            true,
        )
    }
    g.clip(None);
    let mut ty = start + ((row.items.len() - head) as f32 * step - 10.).min(height) + 14.;
    if goal + height + 1. < (row.items.len() - head) as f32 * step - (step - tall) {
        g.text("▼", [x + 23., end + 1., pw - 46., 20.], 20, [1., 1., 1., 0.85], true)
    }
    if long {
        ty += 14.
    }
    for line in &m.wrapped.help {
        g.text(line, [x + 23., ty, pw - 46., 24.], 18, [1., 1., 1., 0.65], true);
        ty += 24.;
    }
    lower_hits(g, &mut hits[first_hit..], drop);
    moving
}
/// Ends the way down that a list beside a settings page lies lower.
fn lower_hits(g: &mut Gpu, hits: &mut [(Rect, Focus)], drop: f32) {
    g.lift -= drop;
    for (q, _) in hits {
        q[1] += drop
    }
}

/// Splits text into lines that fit. Word widths are added up, so each word is measured once.
pub(in crate::shell) fn wrap(g: &mut Gpu, text: &str, size: u16, width: f32) -> Vec<String> {
    let space = g.measure(" ", size);
    let mut out: Vec<String> = vec![];
    let mut used = 0.;
    for word in text.split_whitespace() {
        let w = g.measure(word, size);
        match out.last_mut() {
            Some(line) if used + space + w <= width => {
                line.push(' ');
                line.push_str(word);
                used += space + w
            }
            _ => {
                out.push(word.into());
                used = w
            }
        }
    }
    out
}
