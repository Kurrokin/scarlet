use super::*;
use crate::shell::drawer::Drawer;

fn surface(g: &mut Gpu, images: &mut Images<'_>, d: &Drawer, clock: &clock::Clock, x: f32) {
    let height = d.height.min(1024.);
    g.glass([x, 28., 440., height], 34.);
    let pinned = if d.height > 1024. { 44. } else { 0. };
    g.clip(Some([x, 29., 440., height - 2. - pinned]));
    let y = 28. - d.offset;
    if y + 81. > 28. {
        let cw = g.measure(&clock.time, 40);
        g.text(
            &clock.time,
            [x + 29., y + 23., cw + 1., 58.],
            40,
            WHITE,
            false,
        );
        let details = [&clock.date, &clock.quick_temp, &clock.quick];
        let mut top = y + 52. - 11.25 * details.iter().filter(|t| !t.is_empty()).count() as f32;
        let max_w = d.buttons.first().map_or(289., |b| b.q[0]) - cw - 52.;
        for (i, text) in details.into_iter().enumerate() {
            if text.is_empty() {
                continue;
            }
            let w = if i == 1 && !clock.icon.is_empty() {
                g.icon(
                    clock.icon,
                    [x + 45. + cw, top + 0.75, 21., 21.],
                    [1., 1., 1., 0.8],
                );
                27.
            } else {
                0.
            };
            g.text(
                text,
                [x + 45. + cw + w, top, max_w - w, 22.5],
                18,
                if i == 0 { WHITE } else { [1., 1., 1., 0.8] },
                false,
            );
            top += 22.5;
        }
    }
    for (i, b) in d.buttons.iter().enumerate() {
        let [l, t, w, h] = b.q;
        let q = [x + l, y + t, w, h];
        if q[1] + h < 28. || q[1] > 28. + height {
            continue;
        }
        let on = d.at == i;
        let c = if on { INK } else { WHITE };
        let bg = if on {
            [1., 1., 1., 0.94]
        } else if b.on && w == 58. {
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
                if w == 58. { 34. } else { 25. },
                [0.5, 0.7, 1., 1.],
            );
        }
        if w == 58. {
            let r = grow(q, if on { 2.9 } else { 0. });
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
                    images.want(&b.art, 82, 82);
                    if let Some(ch) = b.title.chars().next() {
                        g.text(&ch.to_string(), r, 22, WHITE, true);
                    }
                }
            } else {
                if on {
                    g.ring(r, 32.)
                }
                g.rect(r, 32., bg);
                g.icon(&b.icon, grow(q, -16.), c);
            }
        } else if b.id == "brightness" {
            if on {
                g.ring(q, 22.)
            }
            g.rect(q, 22., bg);
            g.icon("sun", [q[0] + 27., q[1] + (h - 24.) / 2., 24., 24.], c);
            let track = [q[0] + 74., q[1] + (h - 12.) / 2., 248., 12.];
            g.rect(
                track,
                6.,
                if on {
                    [0., 0., 0., 0.16]
                } else {
                    [1., 1., 1., 0.2]
                },
            );
            let length = b.note.parse::<u8>().unwrap_or(0).min(100) as f32 * 2.48;
            if length > 0. {
                g.rect(
                    [track[0], track[1], length, 12.],
                    6f32.min(length / 2.),
                    if on { [0.184, 0.486, 0.94, 1.] } else { WHITE },
                );
            }
            g.text(&b.note, [q[0] + 336., q[1], 40., h], 18, c, true);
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
            g.rect(face, 22., bg);
            let ico = [q[0] + 12., q[1] + (h - 42.) / 2., 42., 42.];
            g.rect(
                ico,
                21.,
                if b.on {
                    [0.239, 0.545, 1., 1.]
                } else if on {
                    [0., 0., 0., 0.1]
                } else {
                    SOFT
                },
            );
            g.icon(&b.icon, grow(ico, -9.), if b.on { WHITE } else { c });
            let x = q[0] + 64.;
            let picture = b.id == "pictureCycle";
            let two = b.id == "pixelCleaningBig";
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
                    if picture { 19 } else { 16 },
                    if on { INK } else { SUB },
                    false,
                );
            }
            if arrows {
                g.text("◀ ▶", [q[0] + w - 69., q[1], 58., h], 19, c, true);
            }
        }
    }
    let hint = if d.moving {
        "◀ ▶ ▲ ▼ move  ·  OK puts it here"
    } else if d.adjusting {
        "◀ ▶ changes wallpaper · OK opens gallery · Back cancels adjustment"
    } else {
        &d.buttons[d.at].hint
    };
    g.clip(None);
    g.text(
        hint,
        [x + 22., 28. + height - 41., 396., 24.],
        17,
        [1., 1., 1., 0.85],
        true,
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
    let old = d.offset;
    let moving = ease(&mut d.offset, d.goal, dt);
    let x = 1452. + 40. * (1. - progress);
    if d.dirty || !g.drawer_valid || old != d.offset {
        if g.start_drawer() {
            surface(g, images, d, clock, 1452.);
            g.end_drawer();
            d.dirty = false;
        } else {
            surface(g, images, d, clock, x);
        }
    }
    g.shadow([x, 28., 440., d.height.min(1024.)], 34., 18., 48., 0.30);
    if g.drawer_valid {
        g.draw_drawer(x, progress);
    }
    for (i, b) in d.buttons.iter().enumerate() {
        let [l, t, w, h] = b.q;
        let top = 28. + t - d.offset;
        let pinned = if d.height > 1024. { 44. } else { 0. };
        let end = (top + h).min(28. + d.height.min(1024.) - pinned);
        if end > top.max(28.) {
            hits.push((
                [x + l, top.max(28.), w, end - top.max(28.)],
                Focus::Control(i),
            ));
        }
    }
    moving
}
