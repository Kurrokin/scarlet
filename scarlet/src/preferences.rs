use super::*;
use crate::settings::{design, spec};

/// Glass and Midnight pages sit on plates; the Classic look has none.
fn card(g: &mut Gpu, q: Rect, liquid: bool) {
    if liquid || g.midnight {
        g.panel(q, 38., true)
    }
}
fn switched(t: &Tile) -> bool {
    matches!(t.action, Save(..)) && t.note.is_empty()
}
fn symbol(group: &str, row: &Row) -> &'static str {
    if row.key == "power" {
        return "screenOff";
    }
    match strv(&spec()[group]["ico"][row.key]) {
        "dnd" => "moon",
        s => s,
    }
}
fn control(g: &mut Gpu, t: &Tile, q: Rect, on: bool, knob: f32, tiles: bool, classic: bool) {
    let [x, y, w, h] = q;
    let c = if on { INK } else { WHITE };
    let sub = if on { [0.12, 0.12, 0.12, 0.76] } else { SUB };
    let meta = &spec()["meta"][&t.title];
    let toggle = switched(t);
    let radius = if tiles { 28. } else { 20. };
    if on {
        g.focus(q, radius)
    } else {
        let soft = g.soft();
        g.rect(q, radius, soft)
    }
    let icon = match strv(&meta[2]) {
        "" => "sliders",
        "dnd" => "moon",
        i => i,
    };
    let (width, left, top) = if tiles {
        g.icon(icon, [x + 21., y + 17., 42., 42.], c);
        (w - 42., x + 21., y + 68.)
    } else if classic {
        (w - 270., x + 22., y + (h - 30.) * 0.5)
    } else {
        let alone = strv(&meta[1]).is_empty();
        (w - 270., x + 28., y + if alone { (h - 30.) / 2. } else { 13. })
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
        let about = wrap(g, strv(&meta[1]), 17, width);
        let lines = if title.len() > 1 { 1 } else { 2 };
        for i in 0..about.len().min(lines) {
            let line = if i + 1 == lines { about[i..].join(" ") } else { about[i].clone() };
            g.text(&line, [left, y + 4., width, 23.], 17, sub, false);
            y += 23.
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
            strv(&meta[1]),
            [left, top + 34., width, 25.],
            18,
            sub,
            false,
        );
    }
    if toggle && !classic {
        // Aurora's switch: 68 x 40 with a 32 px knob that slides.
        let q = if tiles {
            [x + 21., y + h - 55., 68., 40.]
        } else {
            [x + w - 96., y + (h - 40.) / 2., 68., 40.]
        };
        let plate = match (t.checked, on) {
            (true, false) => [0.204, 0.78, 0.349, 1.],
            (true, true) => [0.184, 0.694, 0.31, 1.],
            (false, false) => [1., 1., 1., 0.22],
            (false, true) => [0., 0., 0., 0.4],
        };
        g.rect(q, 20., plate);
        g.rect([q[0] + 4. + 28. * knob, q[1] + 4., 32., 32.], 16., WHITE);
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
        (20, 0.76)
    };
    let limit = if tiles { w - 42. } else { 230. };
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
        [c[0], c[1], c[2], faint],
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
    let look = design(data);
    let side = look == "sidebar";
    let tiles = look == "tiles";
    let classic = look == "classic";
    let tv = m.kind == Television;
    let group = if tv { "tv" } else { "launcher" };
    let heading = if tv { "TV settings" } else { "Aurora settings" };
    let glass = g.liquid || get(data, "settings")["glassTvSettings"] == true;
    let dy = 32. * (1. - progress);
    veil(g, get(data, "settings"), glass);
    // A page or category that just changed fades in, 10 px up, over 0.16 s.
    let shown = entered(m.turned);
    let alpha = g.alpha;
    let r = &mut m.groups[m.group];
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
            (330., 76. + dy, 1260., 2, 86., 128.)
        };
        let height = if side {
            972.
        } else {
            n.div_ceil(2) as f32 * pitch + 212.
        };
        card(g, [x, y, w, height], glass);
        if side {
            g.label(
                heading,
                [x + 34., y + 34., w - 60., 30.],
                17,
                [1., 1., 1., 0.58],
                2.4,
            )
        } else {
            g.text(heading, [x + 56., y + 40., w - 60., 56.], 44, WHITE, false)
        }
        for (i, row) in m.groups.iter().enumerate() {
            let q = if side {
                [x + 16., y + top + i as f32 * pitch, 388., 58.]
            } else {
                [
                    x + 56. + (i % cols) as f32 * 581.,
                    y + top + (i / cols) as f32 * pitch,
                    567.,
                    72.,
                ]
            };
            let active = m.group == i && m.side;
            let color = if active { INK } else { WHITE };
            if active && m.reordering {
                g.rect(grow(q, 4.), 22., [0.5, 0.7, 1., 1.]);
            }
            if active {
                g.focus(q, 18.)
            } else if m.group == i && side {
                g.rect(q, 18., [1., 1., 1., 0.2])
            } else if !side {
                let soft = g.soft();
                g.rect(q, 18., soft)
            }
            g.icon(
                symbol(group, row),
                [q[0] + 19., q[1] + q[3] / 2. - 14., 28., 28.],
                color,
            );
            g.text(
                &row.title,
                [q[0] + 63., q[1], q[2] - 108., q[3]],
                22,
                color,
                false,
            );
            if !side {
                g.text("›", [q[0] + q[2] - 50., q[1], 38., q[3]], 24, color, true);
            }
            hits.push((q, Focus::Category(i)));
        }
        let hint = if m.reordering {
            "Move with the arrows · OK saves · BACK cancels"
        } else {
            "Hold OK on a category to move it."
        };
        g.text(
            hint,
            [x + 12., y + height - 62., w - 24., 35.],
            if side { 15 } else { 20 },
            SUB,
            true,
        );
        if !side {
            return moving;
        }
    }
    m.wrap(g, data);
    let row = &m.groups[m.group];
    let summary = strv(&spec()["summary"][row.key]);
    let (x, y, w, h, pitch, columns) = if side {
        card(g, [548., 54. + dy, 1276., 972.], glass);
        g.alpha = alpha * shown;
        g.lift = 10. * (1. - shown);
        g.text(&row.title, [594., 90. + dy, 1180., 52.], 44, WHITE, false);
        g.text(summary, [594., 146. + dy, 1180., 30.], 21, SUB, false);
        (594., 200. + dy, 1184., 800., 96., 1)
    } else if tiles || classic {
        let width = if tiles { 1580. } else { 1100. };
        let left = (1920. - width) / 2.;
        card(g, [left, 76. + dy, width, 928.], glass);
        g.text(
            &row.title,
            [left + 56., 118. + dy, width - 112., 56.],
            44,
            WHITE,
            false,
        );
        (
            left + 52.,
            204. + dy,
            width - 104.,
            754.,
            if tiles { 244. } else { 86. },
            if tiles { 4 } else { 1 },
        )
    } else {
        card(g, [84., 60. + dy, 500., 960.], glass);
        card(g, [618., 60. + dy, 1218., 960.], glass);
        g.alpha = alpha * shown;
        g.lift = 10. * (1. - shown);
        g.rect([133., 125. + dy, 132., 132.], 36., [1., 1., 1., 0.12]);
        g.icon(symbol(group, row), [161., 153. + dy, 76., 76.], WHITE);
        g.text(&row.title, [132., 286. + dy, 408., 70.], 54, WHITE, false);
        for (i, line) in m.wrapped.help.iter().enumerate() {
            let top = 372. + dy + 34. * i as f32;
            g.text(line, [132., top, 408., 34.], 24, SUB, false);
        }
        (658., 94. + dy, 1138., 892., 96., 1)
    };
    let split = look == "split";
    let mut pos = 0f32;
    let mut target = 0.;
    let mut prev = "";
    for (i, item) in row.items.iter().enumerate() {
        let label = strv(&spec()["meta"][&item.title][0]);
        if split && (i == 0 || label != prev) {
            pos += 48.;
            prev = label;
        }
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
    g.clip(Some([x - 12., y - 8., w + 24., h + 16.]));
    let mut top = y - m.scroll;
    let mut prev = "";
    let width = (w + 18.) / columns as f32 - 18.;
    for (i, item) in row.items.iter().enumerate() {
        let label = strv(&spec()["meta"][&item.title][0]);
        if split && (i == 0 || prev != label) {
            g.label(
                if label.is_empty() { &row.title } else { label },
                [x + 4., top, w, 42.],
                16,
                [1., 1., 1., 0.58],
                2.2,
            );
            top += 48.;
            prev = label;
        }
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
            control(g, item, q, !m.side && row.at == i, knob, tiles, classic);
            hits.push(([q[0], start, width, end - start], Focus::Option(m.group, i)));
        }
        if (i + 1) % columns == 0 {
            top += pitch;
        }
    }
    g.clip(None);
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
    if dialog::is(m.kind) {
        dialog::draw(g, m, hits, progress);
        return false;
    }
    // Privacy (Glasshouse) labels are long: those pages are 680 px wide and end with Aurora's help note.
    let privacy = matches!(section, Section::Privacy(_));
    let pw = if privacy { 680. } else { 440. };
    let x = 1892. - pw + 40. * (1. - progress);
    let row = &m.groups[0];
    let profiles = section == Section::Profiles;
    let reserve = if m.wrapped.help.is_empty() {
        0.
    } else {
        14. + 20. * m.wrapped.help.len() as f32
    };
    let pc = section == Section::PcEpisodes;
    let h = if profiles || pc {
        780.
    } else if privacy {
        // Ends above the toast line (y 957).
        (91. + 70. * row.items.len() as f32 + reserve).clamp(780., 900.)
    } else {
        (91. + 70. * row.items.len() as f32 + reserve).clamp(780., 1024.)
    };
    let panel = [x, 28., pw, h];
    let glassy = get(data, "settings")["glassTvSettings"] == true;
    g.panel(panel, 34., glassy);
    let titles = m.wrapped.title.len().clamp(1, 2);
    for (i, line) in m.wrapped.title.iter().take(2).enumerate() {
        g.text(line, [x + 23., 55. + 30. * i as f32, pw - 46., 30.], 24, WHITE, false);
    }
    let lower = 30. * (titles - 1) as f32;
    if section == Section::Volume {
        if let Some(v) = get(data, "volume")["volume"].as_u64() {
            let q = [x + 17., 112., 406., 72.];
            g.rect(q, 23., WHITE);
            g.rect([x + 36., 142., 305., 12.], 6., [0., 0., 0., 0.16]);
            let width = 3.05 * v.min(100) as f32;
            if width > 0. {
                g.rect(
                    [x + 36., 142., width, 12.],
                    6_f32.min(width / 2.),
                    [0.184, 0.486, 0.941, 1.],
                )
            }
            g.text(&v.to_string(), [x + 355., 112., 48., 72.], 18, INK, true);
            g.text(
                "◀ ▶ changes the volume",
                [x + 23., 200., 394., 24.],
                15,
                SUB,
                true,
            );
            hits.push((q, Focus::Option(0, 0)));
        } else {
            g.text(
                "Waiting for the TV…",
                [x + 23., 130., 394., 32.],
                18,
                SUB,
                true,
            )
        }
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
                let on = i == 0 && row.at == 0 && wheel.column == col;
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
            let on = row.at == i;
            let c = if on { INK } else { WHITE };
            if on {
                g.focus(q, 18.)
            } else {
                let soft = g.soft();
                g.rect(q, 18., soft)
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
        return false;
    }
    if profiles {
        for (i, t) in row.items.iter().enumerate() {
            let cx = x + 86. + (i % 3) as f32 * 134.;
            let top = 110. + (i / 3) as f32 * 158.;
            let on = row.at == i;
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
                    SOFT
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
        return false;
    }
    let (start, step, height) = if pc {
        (113., 68., 634.)
    } else {
        (101. + lower, 70., h - 102. - reserve - lower)
    };
    let end = start + height;
    let goal = (row.at as f32 * step - height * 0.5 + 30.).clamp(
        0.,
        (row.items.len() as f32 * step - (step - 60.) - height).max(0.),
    );
    let moving = ease(&mut m.scroll, goal, dt);
    g.clip(Some([x + 15., start - 8., pw - 30., height + 16.]));
    for (i, t) in row
        .items
        .iter()
        .enumerate()
        .skip((m.scroll / step) as usize)
    {
        let y = start + i as f32 * step - m.scroll;
        if y >= end {
            break;
        }
        let on = i == row.at;
        let color = if on { INK } else { WHITE };
        let q = [x + 23., y, pw - 46., 60.];
        if on {
            g.focus(q, 18.)
        } else {
            let soft = g.soft();
            g.rect(q, 18., soft)
        }
        let w = g.measure(&t.note, 16);
        g.text(
            &t.title,
            [x + 43., y, if pc { 354. } else { pw - 102. - w }, 60.],
            20,
            color,
            false,
        );
        g.text(
            &t.note,
            [x + pw - 44. - w, y, w + 1., 60.],
            16,
            [color[0], color[1], color[2], 0.7],
            false,
        );
        hits.push((
            [
                x + 23.,
                y.max(start),
                pw - 46.,
                (y + 60.).min(end) - y.max(start),
            ],
            Focus::Option(0, i),
        ));
    }
    if section == Section::Hidden && matches!(row.items[0].action, ClosePanel) {
        g.text(
            "Hold OK on an app in Apps to hide it here.",
            [x + 23., 185., 394., 28.],
            15,
            SUB,
            true,
        )
    }
    g.clip(None);
    let mut ty = start + (row.items.len() as f32 * step - 10.).min(height) + 14.;
    for line in &m.wrapped.help {
        g.text(line, [x + 23., ty, pw - 46., 20.], 15, [1., 1., 1., 0.65], true);
        ty += 20.;
    }
    moving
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
