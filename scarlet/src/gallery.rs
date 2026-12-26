use super::*;

/// The popup; `shown` runs from 0 to 1 as it opens (Aurora's #menu: fade and 10 px up).
pub(super) fn context(
    g: &mut Gpu,
    menu: &controls::Context,
    hits: &mut Vec<(Rect, Focus)>,
    shown: f32,
) {
    hits.clear();
    g.alpha = shown;
    let mut w = (g.measure(&menu.title, 17) + 56.).max(260.);
    let first = menu
        .at
        .saturating_sub(8)
        .min(menu.items.len().saturating_sub(16));
    let visible = &menu.items[first..(first + 16).min(menu.items.len())];
    for item in visible {
        w = w.max(g.measure(&item.title, 19) + if item.checked { 116. } else { 87. });
    }
    w = w.min(720.);
    let h = 48. + visible.len() as f32 * 43.;
    let [lx, ty, aw, ah] = menu.anchor;
    let x = (lx + aw * 0.5 - w * 0.5).round().clamp(24., 1896. - w);
    let y = if ty - h - 24. >= 24. {
        ty - h - 24.
    } else {
        (ty + ah + 12.).min(1056. - h)
    }
    .round()
        + 10. * (1. - shown);
    let q = [x, y, w, h];
    hits.push((q, Focus::Card));
    g.shadow(q, 20., 20., 48., 0.5);
    if g.liquid || g.midnight {
        g.glass(q, 20.)
    } else {
        g.rect(q, 20., [0.098, 0.098, 0.098, 0.95]);
    }
    g.text(
        &menu.title,
        [x + 27., y + 13., w - 54., 21.],
        17,
        SUB,
        false,
    );
    for (j, t) in visible.iter().enumerate() {
        let current = menu.at == j + first && !g.unlit;
        let q = [x + 9., y + 39. + j as f32 * 43., w - 18., 43.];
        if current {
            g.rect(q, 12., [1., 1., 1., 0.93]);
        }
        let c = if current { INK } else { WHITE };
        g.icon(t.glyph, [q[0] + 18., q[1] + 11., 21., 21.], c);
        g.text(&t.title, [q[0] + 51., q[1], q[2] - 66., q[3]], 19, c, false);
        if t.checked {
            g.text("✓", [q[0] + q[2] - 40., q[1], 30., 43.], 19, c, true);
        }
        hits.push((q, Focus::Context(first + j)));
    }
    g.alpha = 1.;
}

pub(super) fn header(
    g: &mut Gpu,
    data: &Data,
    selected: Option<usize>,
    // Under Blue Crimson's header the row lies lower and ends with the pictures.
    low: bool,
    hits: &mut Vec<(Rect, Focus)>,
) {
    let (left, right, top) = if low { (104., 1816., 132.) } else { (120., 1800., 116.) };
    let walls = get(data, "walls");
    let filter = strv(get(data, "filter"));
    let refreshing = walls["refreshing"] == true;
    let title = "Bing wallpapers";
    let width = g.measure(title, 29);
    g.text(title, [left, top, width + 1., 43.], 29, WHITE, false);
    let mut x = left + 25. + width;
    let refresh = if refreshing {
        "Refreshing…"
    } else {
        "Refresh"
    };
    let controls = FILTERS
        .iter()
        .map(|(id, label)| (*label, filter == *id || (*id == "all" && filter.is_empty())))
        .chain([
            (refresh, false),
            ("Rotation", walls["rotation"]["enabled"] == true),
        ]);
    for (i, (label, on)) in controls.enumerate() {
        let w = (g.measure(label, 18) + 40.).max(55.);
        if i == 6 {
            x = right - w - 48. - g.measure("Rotation", 18);
        }
        let q = [x, top, w, 43.];
        let active = selected == Some(i);
        if active {
            g.focus(q, 21.5)
        } else if let Some(skin) = g.look.skin {
            if on {
                g.picked(q, 21.5, skin.on)
            } else {
                g.leaf(q, 21.5)
            }
        } else {
            g.rect(
                q,
                21.5,
                if on {
                    [0.259, 0.412, 0.671, 1.]
                } else {
                    [1., 1., 1., 0.15]
                },
            )
        }
        if !active && !on && g.look.skin.is_none() {
            g.rect(grow(q, -1.), 20.5, [0.09, 0.09, 0.09, 0.7]);
        }
        let c = if active { INK } else { WHITE };
        if i == 5 {
            g.icon("star", [x + (w - 21.) / 2., top + 11., 21., 21.], c)
        } else {
            g.text(label, q, 18, c, true)
        }
        hits.push((q, Focus::Gallery(i)));
        x += w + 8.;
    }
    let added = walls["refresh"]["added"].as_u64().unwrap_or(0);
    let message = if refreshing {
        "Checking Bing for 4K wallpapers…".into()
    } else if walls["refresh"]["error"]
        .as_str()
        .is_some_and(|s| !s.is_empty())
    {
        "Bing could not refresh the gallery.".into()
    } else if added > 0 {
        format!("{added} new wallpaper{}", if added == 1 { "" } else { "s" })
    } else {
        String::new()
    };
    g.text(&message, [left, top + if low { 54. } else { 60. }, 1680., 22.], 16, SUB, false);
}

pub(super) fn badges(g: &mut Gpu, t: &Tile, q: Rect) {
    if t.checked {
        let c = [q[0] + q[2] - 22., q[1] - 10., 30., 30.];
        if g.black() {
            g.on_disc(c, 15., WHITE, "media-check", 6.)
        } else {
            g.rect(c, 15., [0.239, 0.545, 1., 1.]);
            g.text("✓", c, 17, WHITE, true)
        }
    }
    if t.favorite {
        let c = [q[0] + 10., q[1] + 10., 30., 30.];
        g.rect(c, 15., [0.125, 0.125, 0.125, 0.91]);
        g.icon("star", grow(c, -5.), [1., 0.875, 0.5, 1.]);
    }
}
