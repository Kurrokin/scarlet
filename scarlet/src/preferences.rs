use super::*;
use crate::settings::{design, spec};

fn card(g: &mut Gpu, q: Rect, liquid: bool) {
    if liquid {
        g.glass(q, 38.)
    } else {
        g.rect(q, 38., [0.12, 0.12, 0.12, 0.985]);
    }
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
fn control(g: &mut Gpu, t: &Tile, q: Rect, on: bool, tiles: bool, classic: bool) {
    let [x, y, w, h] = q;
    let c = if on { INK } else { WHITE };
    let sub = if on { [0.12, 0.12, 0.12, 0.76] } else { SUB };
    let meta = &spec()["meta"][&t.title];
    let toggle = matches!(t.action, Save(..)) && t.note.is_empty();
    g.rect(q, 20., if on { [1., 1., 1., 0.95] } else { SOFT });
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
        g.icon(icon, [x + 22., y + (h - 30.) / 2., 30., 30.], c);
        (w - 312., x + 72., y + 11.)
    };
    g.text(
        &t.title,
        [left, top, width, 30.],
        if tiles { 23 } else { 21 },
        c,
        false,
    );
    if !classic {
        g.text(
            strv(&meta[1]),
            [left, top + 32., width, 23.],
            15,
            sub,
            false,
        );
    }
    let cx = if tiles { x + 21. } else { x + w - 86. };
    let cy = if tiles {
        y + h - 52.
    } else {
        y + (h - 34.) / 2.
    };
    if toggle {
        g.rect(
            [cx, cy, 62., 34.],
            17.,
            if t.checked {
                [0.553, 0.42, 1., 1.]
            } else if on {
                [0.14, 0.14, 0.14, 0.4]
            } else {
                [1., 1., 1., 0.22]
            },
        );
        g.rect(
            [cx + if t.checked { 31. } else { 3. }, cy + 3., 28., 28.],
            14.,
            WHITE,
        )
    } else {
        let limit = if tiles { w - 42. } else { 210. };
        let measured = g.measure(&t.note, 19).min(limit);
        g.text(
            &t.note,
            [
                if tiles { left } else { x + w - 24. - measured },
                cy,
                measured + 1.,
                34.,
            ],
            19,
            sub,
            false,
        );
    }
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
    g.rect(
        [0., 0., 1920., 1080.],
        0.,
        [0.04, 0.04, 0.04, if glass { 0.56 } else { 0.965 }],
    );
    if side || m.side {
        let n = m.groups.len();
        let (x, y, w, cols, pitch, top) = if side {
            (84., 60. + dy, 420., 1, 63., 76.)
        } else {
            (330., 76. + dy, 1260., 2, 86., 128.)
        };
        let height = if side {
            960.
        } else {
            n.div_ceil(2) as f32 * pitch + 212.
        };
        card(g, [x, y, w, height], glass);
        g.text(
            heading,
            [
                x + if side { 24. } else { 56. },
                y + if side { 16. } else { 40. },
                w - 60.,
                56.,
            ],
            if side { 27 } else { 44 },
            WHITE,
            false,
        );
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
            g.rect(
                q,
                18.,
                if active {
                    WHITE
                } else if m.group == i && side {
                    [1., 1., 1., 0.2]
                } else {
                    SOFT
                },
            );
            g.icon(
                symbol(group, row),
                [q[0] + 19., q[1] + q[3] / 2. - 14., 28., 28.],
                color,
            );
            g.text(
                &row.title,
                [q[0] + 63., q[1], q[2] - 108., q[3]],
                21,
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
            return false;
        }
    }
    let row = m.current();
    let summary = strv(&spec()["summary"][row.key]);
    let (x, y, w, h, pitch, columns) = if side {
        card(g, [538., 60. + dy, 1298., 960.], glass);
        g.text(&row.title, [584., 100. + dy, 1200., 60.], 46, WHITE, false);
        g.text(summary, [584., 166. + dy, 1200., 32.], 21, SUB, false);
        (584., 224. + dy, 1206., 744., 92., 1)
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
            if tiles { 224. } else { 86. },
            if tiles { 4 } else { 1 },
        )
    } else {
        card(g, [84., 60. + dy, 500., 960.], glass);
        card(g, [618., 60. + dy, 1218., 960.], glass);
        g.icon(symbol(group, row), [132., 124. + dy, 80., 80.], WHITE);
        g.text(&row.title, [132., 238. + dy, 408., 74.], 48, WHITE, false);
        g.text(summary, [132., 322. + dy, 408., 60.], 20, SUB, false);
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
    let moving = ease(&mut m.scroll, goal, dt);
    let row = m.current();
    g.clip(Some([x - 8., y, w + 16., h]));
    let mut top = y - m.scroll;
    let mut prev = "";
    let width = (w + 18.) / columns as f32 - 18.;
    for (i, item) in row.items.iter().enumerate() {
        let label = strv(&spec()["meta"][&item.title][0]);
        if split && (i == 0 || prev != label) {
            g.text(
                if label.is_empty() { &row.title } else { label },
                [x + 4., top, w, 42.],
                18,
                SUB,
                false,
            );
            top += 48.;
            prev = label;
        }
        let q = [
            x + (i % columns) as f32 * (width + 18.),
            top,
            width,
            pitch - if tiles { 18. } else { 12. },
        ];
        let start = top.max(y);
        let end = (top + q[3]).min(y + h);
        if end > start {
            control(g, item, q, !m.side && row.at == i, tiles, classic);
            hits.push(([q[0], start, width, end - start], Focus::Option(m.group, i)));
        }
        if (i + 1) % columns == 0 {
            top += pitch;
        }
    }
    g.clip(None);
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
    // Privacy (Glasshouse) labels are long: those pages are 680 px wide and end with Aurora's help note.
    let privacy = matches!(section, Section::Privacy(_));
    let pw = if privacy { 680. } else { 440. };
    let x = 1892. - pw + 40. * (1. - progress);
    let row = &m.groups[0];
    let profiles = section == Section::Profiles;
    let picture = matches!(section, Section::PersonPicture(_));
    let help = if let Section::Privacy(p) = section {
        crate::shell::privacy::help(data, p)
    } else {
        String::new()
    };
    let lines = wrap_help(g, &help, 16, pw - 46.);
    let reserve = if lines.is_empty() { 0. } else { 18. + 22. * lines.len() as f32 };
    let pc = section == Section::PcEpisodes;
    let h = if profiles || pc || picture {
        780.
    } else if privacy {
        // Ends above the toast line (y 957).
        (91. + 70. * row.items.len() as f32 + reserve).clamp(780., 900.)
    } else {
        (91. + 70. * row.items.len() as f32).clamp(780., 1024.)
    };
    let panel = [x, 28., pw, h];
    if g.liquid {
        g.glass(panel, 34.)
    } else {
        g.rect(panel, 34., [0.22, 0.22, 0.22, 1.]);
        g.rect([x + 1., 29., pw - 2., h - 2.], 33., [0.114, 0.114, 0.114, 1.]);
    }
    g.text(&row.title, [x + 23., 55., pw - 46., 30.], 24, WHITE, false);
    if picture {
        // Faces and colours as they will look: five round avatars a row, the current ones ticked.
        for (i, t) in row.items.iter().enumerate() {
            let cx = x + 62. + (i % 5) as f32 * 79.;
            let top = 112. + (i / 5) as f32 * 122.;
            let on = row.at == i;
            if on {
                g.rect([cx - 36., top - 4., 72., 72.], 36., WHITE)
            }
            g.rect([cx - 32., top, 64., 64.], 32., t.background);
            g.avatar(&t.note, [cx - 32., top, 64., 64.], 28);
            let name = if t.checked { format!("{} ✓", t.title) } else { t.title.clone() };
            g.text(&name, [cx - 40., top + 72., 80., 20.], 14, if on { WHITE } else { SUB }, true);
            hits.push(([cx - 40., top - 4., 80., 100.], Focus::Option(0, i)));
        }
        return false;
    }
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
            g.rect(q, 18., if on { WHITE } else { SOFT });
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
            if on {
                g.rect([cx - 56., top - 6., 112., 112.], 56., WHITE)
            }
            g.rect(
                [cx - 50., top, 100., 100.],
                50.,
                if matches!(t.action, Open(_)) {
                    SOFT
                } else {
                    t.background
                },
            );
            g.avatar(&t.note, [cx - 50., top, 100., 100.], 44);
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
        (101., 70., h - 102. - reserve)
    };
    let end = start + height;
    let goal = (row.at as f32 * step - height * 0.5 + 30.).clamp(
        0.,
        (row.items.len() as f32 * step - (step - 60.) - height).max(0.),
    );
    let moving = ease(&mut m.scroll, goal, dt);
    g.clip(Some([x + 23., start, pw - 46., height]));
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
        g.rect([x + 23., y, pw - 46., 60.], 18., if on { WHITE } else { SOFT });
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
    if !lines.is_empty() {
        let mut ty = start + (row.items.len() as f32 * step - 10.).min(height) + 18.;
        for l in &lines {
            g.text(l, [x + 23., ty, pw - 46., 22.], 16, SUB, false);
            ty += 22.;
        }
    }
    moving
}

/// Splits a help note into lines that fit the panel.
fn wrap_help(g: &mut Gpu, text: &str, size: u16, width: f32) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match out.last_mut() {
            Some(l) if g.measure(&format!("{l} {word}"), size) <= width => {
                l.push(' ');
                l.push_str(word)
            }
            _ => out.push(word.into()),
        }
    }
    out
}
