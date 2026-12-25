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
fn surface(g: &mut Gpu, images: &mut Images<'_>, d: &Drawer, clock: &clock::Clock, (x, from): (f32, f32)) {
    let [_, _, width, height] = d.place();
    g.glass([x, from, width, height], if d.deck { 36. } else { 34. });
    let pinned = if d.height > 1024. { 44. } else { 0. };
    g.clip(Some([x, from + 1., width, height - 2. - pinned]));
    let y = from - d.offset;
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
    for (i, b) in d.buttons.iter().enumerate() {
        let [l, t, w, h] = b.q;
        let q = [x + l, y + t, w, h];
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
                } else if b.on {
                    g.picked(r, 32., bg)
                } else {
                    g.leaf_of(r, 32., bg)
                }
                if held {
                    g.text("◀ ▶", r, 19, c, true)
                } else {
                    g.icon(&b.icon, grow(q, -16. * w / 58.), c)
                }
            }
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
            g.rect(
                track,
                6.,
                if on {
                    [0., 0., 0., 0.16]
                } else {
                    [1., 1., 1., 0.2]
                },
            );
            let length = b.note.parse::<u8>().unwrap_or(0).min(100) as f32 * track[2] / 100.;
            if length > 0. {
                g.rect(
                    [track[0], track[1], length, 12.],
                    6f32.min(length / 2.),
                    if on { g.look.on.unwrap_or([0.184, 0.486, 0.94, 1.]) } else if g.look.skin.is_some() { g.accent() } else { g.line(1.) },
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
                g.picked(ico, 21., [0.239, 0.545, 1., 1.])
            } else {
                let rest = if on { [0., 0., 0., 0.1] } else { g.faint() };
                g.rect(ico, 21., rest)
            }
            g.icon(&b.icon, grow(ico, -9.), if b.on { WHITE } else { c });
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
    } else if d.adjusting {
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

pub(super) fn draw(
    g: &mut Gpu,
    images: &mut Images<'_>,
    d: &mut Drawer,
    clock: &clock::Clock,
    progress: f32,
    dt: f32,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    g.square = d.square;
    let old = d.offset;
    let moving = ease(&mut d.offset, d.goal, dt);
    let [left, up, width, height] = d.place();
    let away = 1. - progress;
    let (x, y) = if d.deck { (left, up + 36. * away) } else { (left + 40. * away, up) };
    if d.dirty || d.dark != g.unlit || !g.drawer_ready() || old != d.offset {
        let surface = if d.card { crimson::quick } else { surface };
        if g.start_drawer([left, up, width, height]) {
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
    g.square = false;
    hits.push(([x, y, width, height], Focus::Card));
    for (i, b) in d.buttons.iter().enumerate() {
        let [l, t, w, h] = b.q;
        let top = y + t - d.offset;
        let pinned = if d.height > 1024. { if d.card { 52. } else { 44. } } else { 0. };
        let end = (top + h).min(y + height - pinned);
        if end > top.max(y) {
            hits.push((
                [x + l, top.max(y), w, end - top.max(y)],
                Focus::Control(i),
            ));
        }
    }
    moving
}
