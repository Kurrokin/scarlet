//! PC grid dimensions follow app/pc-appearance.css and app/themes.css.
use super::*;
pub(super) struct Layout<'a> {
    pub at: usize,
    pub dt: f32,
    pub theme: &'a str,
}
pub(super) fn draw(
    g: &mut Gpu,
    images: &mut Images<'_>,
    rows: &mut [Row],
    hits: &mut Vec<(Rect, Focus)>,
    state: &mut pc::State,
    l: Layout<'_>,
) -> bool {
    let Layout { at, dt, theme } = l;
    // With the dynamic header the libraries are its words, and the titles have the whole page.
    let first_row = pc::first(rows);
    let railed = first_row == 2;
    let cinema = theme == "cinema" && railed;
    let mut moving = false;
    let hit =
        |hits: &mut Vec<(Rect, Focus)>, [x, y, w, h]: Rect, top: f32, bottom: f32, f: Focus| {
            let t = y.max(top);
            let b = (y + h).min(bottom);
            if b > t {
                hits.push(([x, t, w, b - t], f))
            }
        };
    let none = Row::new("", vec![]);
    let rail = if railed { &rows[1] } else { &none };
    let height = (rail.items.len() as f32 * 56. + 22.).min(860.);
    let mut x = if cinema {
        90.
    } else if theme == "fusion" {
        88.
    } else {
        let width = rail
            .items
            .iter()
            .map(|t| g.measure(&t.title, 20) + 54.)
            .sum::<f32>()
            - 8.;
        ((1920. - width) * 0.5).max(40.)
    };
    if cinema {
        let q = [75., 132., 258., height];
        if g.liquid || g.midnight {
            g.glass(q, 26.)
        } else {
            g.rect(q, 26., [0.12, 0.12, 0.12, 0.93])
        }
        g.clip(Some(q));
    }
    let goal = if cinema {
        (rail.at as f32 * 56. - height / 2.)
            .clamp(0., (rail.items.len() as f32 * 56. + 22. - height).max(0.))
    } else {
        0.
    };
    moving |= ease(&mut state.rail, goal, dt);
    for (j, item) in rail.items.iter().enumerate() {
        let on = at == 1 && rail.at == j && !g.unlit;
        let y = if cinema {
            147. + 56. * j as f32 - state.rail
        } else {
            116.
        };
        if cinema && (y + 48. < 132. || y > 132. + height) {
            continue;
        }
        let w = if cinema {
            228.
        } else {
            g.measure(&item.title, 20) + 46.
        };
        let q = [x, y, w, 48.];
        let radius = if cinema { 14. } else { 24. };
        if on {
            g.focus(q, radius)
        } else {
            let soft = g.soft();
            g.rect(q, radius, if item.checked { [1., 1., 1., 0.26] } else { soft })
        }
        g.text(
            &item.title,
            // A pill is 46 px wider than its name: 52 px of padding cut short names off.
            if cinema {
                [x + 26., y, w - 52., 48.]
            } else {
                [x + 20., y, w - 40., 48.]
            },
            19,
            if on { INK } else { WHITE },
            !cinema,
        );
        if cinema {
            hit(hits, q, 132., 132. + height, Focus::Body(1, j))
        } else {
            hits.push((q, Focus::Body(1, j)))
        }
        if !cinema {
            x += w + 8.;
        }
    }
    if cinema {
        g.clip(None)
    }
    let left = if cinema { 350. } else { 70. };
    let top = if !railed { 112. } else if cinema { 130. } else { 182. };
    let cols = pc::columns(theme) as f32;
    let (gap, space) = if theme == "native" {
        (20., 26.)
    } else {
        (26., 34.)
    };
    let width = 1850. - left;
    let height = 1050. - top;
    let w = (width - 52. + gap) / cols - gap;
    let h = w * 1.5;
    let stride = h + 66. + space;
    let radius = if g.liquid { 24. } else { 18. };
    let max = (rows.len().saturating_sub(first_row) as f32 * stride + if cinema { 86. } else { 62. } - space - height).max(0.);
    // Beside the sidebar the grid starts higher: the names of the row that left are off its edge, never cut by it.
    let below = if cinema { 130. } else { 90. };
    if at >= first_row {
        let y = 22. + (at - first_row) as f32 * stride;
        if y < state.goal + 24. {
            state.goal = y - 24.
        } else if y + h + below > state.goal + height {
            state.goal = y + h + below - height;
        }
    }
    state.goal = state.goal.clamp(0., max);
    moving |= ease(&mut state.scroll, state.goal, dt);
    if rows.len() == first_row {
        g.text(
            if state.pending.is_empty() {
                "No titles found"
            } else {
                "Loading…"
            },
            [left, top + 80., width, 42.],
            24,
            SUB,
            true,
        );
    }
    g.clip(Some([left, top, width, height]));
    let first = ((state.scroll - 22.) / stride).floor().max(0.) as usize;
    for (i, r) in rows.iter_mut().enumerate().skip(first + first_row) {
        let y = top + 22. + (i - first_row) as f32 * stride - state.scroll;
        if y > 1050. {
            break;
        }
        r.prepare_zoom();
        for (j, t) in r.items.iter().enumerate() {
            let x = left + 26. + j as f32 * (w + gap);
            let on = i == at && j == r.at && !g.unlit;
            if matches!(t.action, MorePc) {
                let q = [x, y, w, 58.];
                if on {
                    g.focus(q, 18.)
                } else {
                    g.leaf(q, 18.)
                }
                g.text(
                    if state.pending.is_empty() {
                        "Load more"
                    } else {
                        "Loading…"
                    },
                    q,
                    19,
                    if on { INK } else { WHITE },
                    true,
                );
                hit(hits, q, top, 1050., Focus::Body(i, j));
                continue;
            }
            let zoom = &mut r.zoom[j];
            moving |= ease(zoom, if on { 100. } else { 0. }, dt);
            let s = *zoom * 0.00035;
            let q = [x - w * s, y - h * s, w * (1. + 2. * s), h * (1. + 2. * s)];
            if on {
                g.halo(q, radius, 16., 34., 0.55);
                g.rect(grow(q, 4.), radius + 4., WHITE)
            } else if g.liquid {
                g.rect(grow(q, 1.), radius + 1., [1., 1., 1., 0.15]);
            }
            if !g.settled(&t.icon) {
                let plate = if g.liquid {
                    [1., 1., 1., 0.10]
                } else {
                    [0.13, 0.13, 0.13, 1.]
                };
                g.rect(q, radius, plate)
            }
            if !g.image(&t.icon, q, radius, true) {
                images.want(&t.icon, (w * 1.1) as u32, (h * 1.1) as u32);
                if let Some(c) = t.title.chars().next() {
                    g.text(&c.to_string(), q, 48, SUB, true)
                }
            }
            if t.progress > 0. {
                let bar = if g.look.skin.is_some() { g.accent() } else { WHITE };
                g.rect(
                    [q[0] + 5., q[1] + q[3] - 6., (q[2] - 10.) * t.progress, 5.],
                    2.,
                    bar,
                )
            }
            g.text(
                &t.title,
                [x, y + h + 17., w, 24.],
                20,
                if on { WHITE } else { [1., 1., 1., 0.85] },
                false,
            );
            g.text(
                &t.note,
                [x, y + h + 42., w, 20.],
                17,
                [1., 1., 1., 0.7],
                false,
            );
            hit(hits, [x, y, w, h + 66.], top, 1050., Focus::Body(i, j));
        }
    }
    g.clip(None);
    moving
}
/// Instead of the library: what is wrong or what to do, and the buttons for it, in the middle of the page.
pub(super) fn note(g: &mut Gpu, r: &Row, focused: bool, text: &str, hits: &mut Vec<(Rect, Focus)>) {
    g.text(text, [240., 452., 1440., 50.], 32, WHITE, true);
    let widths: Vec<f32> = r.items.iter().map(|t| g.measure(&t.title, 22) + 60.).collect();
    let mut x = 960. - (widths.iter().sum::<f32>() + 16. * (widths.len() - 1) as f32) / 2.;
    for (j, (t, w)) in r.items.iter().zip(widths).enumerate() {
        let q = [x.round(), 540., w, 60.];
        let on = focused && r.at == j && !g.unlit;
        if on {
            g.focus(q, 17.)
        } else {
            g.leaf(q, 17.)
        }
        g.text(&t.title, q, 22, if on { INK } else { WHITE }, true);
        hits.push((q, Focus::Body(1, j)));
        x += w + 16.
    }
}
