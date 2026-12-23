//! Match the launcher panel insets and the two Recently opened layouts.
use super::*;
pub(super) fn picker(
    g: &mut Gpu,
    cfg: &Value,
    menu: &Menu,
    progress: f32,
    waiting: bool,
    hits: &mut Vec<(Rect, Focus)>,
) {
    let manage = menu.kind == ManageInputs;
    let theme = match strv(&cfg["inputPickerTheme"]) {
        "" | "overall" => {
            if cfg["overallTheme"] == "mylook" {
                strv(&cfg["mylookBase"])
            } else {
                strv(&cfg["overallTheme"])
            }
        }
        theme => theme,
    };
    let glass = !manage && theme == "glass";
    let (w, h, r) = if manage {
        (440., 1024., 34.)
    } else if glass {
        match strv(&cfg["inputPickerSize"]) {
            "small" => (430., 415., 38.),
            "large" => (650., 635., 38.),
            _ => (510., 460., 38.),
        }
    } else {
        (465., 480., if theme == "regular" { 16. } else { 34. })
    };
    // As tall as its inputs need, up to Aurora's height: no empty glass below a short list.
    let rows = menu.current().items.len().max(1) as f32;
    let empty = if menu.current().items.len() <= usize::from(!manage) { 58. } else { 0. };
    let h: f32 = if manage { f32::min(h, 102. + rows * 70.) } else { f32::min(h, 109. + empty + rows * if glass { 74. } else { 70. }) };
    let x = 1892. - w + (1. - progress) * 40.;
    let rect = [x, 28., w, h];
    hits.push((rect, Focus::Card));
    g.shadow(rect, r, 18., 48., 0.30);
    if manage && !g.liquid {
        g.rect(rect, r, [0.114, 0.114, 0.114, 1.]);
    } else {
        g.glass(rect, r);
    }
    let row = menu.current();
    g.text(&row.title, [x + 23., 56., w - 46., 31.], 24, WHITE, false);
    let height = if glass { 64. } else { 60. };
    let pitch = height + 10.;
    let top = if manage { 112. } else { 119. };
    let room = h - 28. - (top - 28.);
    let offset = ((row.at + 1) as f32 * pitch - 10. - room).max(0.);
    let mut y = top - offset;
    // Room for Midnight's focus ring.
    g.clip(Some([x, top - 8., w, room + 8.]));
    if row.items.len() <= usize::from(!manage) {
        let text = if waiting {
            "Looking for HDMI inputs…"
        } else {
            "No HDMI inputs are visible."
        };
        g.text(text, [x + 22., y, w - 44., 50.], 15, SUB, true);
        y += 58.;
    }
    for (i, t) in row.items.iter().enumerate() {
        let q = [x + 25., y, w - 50., height];
        let active = row.at == i;
        let size = if manage { 18 } else { 16 };
        let note = g.measure(&t.note, size).min(q[2] * 0.52);
        let radius = if !manage && theme == "regular" { 9. } else { 18. };
        if active {
            g.focus(q, radius)
        } else {
            g.leaf(q, radius)
        }
        g.text(
            &t.title,
            [q[0] + 20., y, q[2] - 56. - note, height],
            20,
            if active { INK } else { WHITE },
            false,
        );
        g.text(
            &t.note,
            [x + w - note - 45., y, note, height],
            size,
            if active { INK } else { SUB },
            false,
        );
        let start = y.max(top);
        let end = (y + height).min(top + room);
        if end > start {
            hits.push(([q[0], start, q[2], end - start], Focus::Option(0, i)));
        }
        y += pitch;
    }
    g.clip(None);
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
            growing |= ease(&mut row.zoom[k], if i == row.at && lane == n { 100. } else { 0. }, dt)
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
    if lane == 2 {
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
        if lane == 2 { INK } else { WHITE },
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
        let active = i == row.at;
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
            if g.look.on.is_some() {
                // Opaque first: under focus a white ring lies behind it.
                let [red, green, blue] = g.look.fill;
                g.rect(q, radius, [red, green, blue, 1.]);
                g.leaf(q, radius)
            } else {
                g.rect(q, radius, if glass { [red, green, blue, 1.] } else { t.background })
            }
            let icon = [cx - 40., top + 22. + h / 2., 80., 80.];
            if !g.image(&t.icon, icon, 0., false) {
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
