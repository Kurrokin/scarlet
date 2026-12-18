//! Native layout in the same logical pixels as app/style.css and app/themes.css.
use super::*;
fn surface(g: &mut Gpu, q: Rect, radius: f32) {
    if g.liquid {
        g.shadow(q, radius, 18., 44., 0.28);
    }
    g.glass(q, radius);
}
pub(super) fn header(
    g: &mut Gpu,
    r: &Row,
    cfg: &Value,
    clock: &clock::Clock,
    page: Page,
    focused: bool,
    hits: &mut Vec<(Rect, Focus)>,
) {
    let glass = glass_layout(cfg);
    let (h, pad, gap) = if glass {
        (52., 22., 6.)
    } else {
        (60., 26., 7.)
    };
    let n = r.items.len() - 1;
    let width = r.items[..n]
        .iter()
        .map(|t| g.measure(&t.title, 20) + 2. * pad + 4.)
        .sum::<f32>()
        + gap * 2.
        - 4.;
    let mut x = (1920. - width) * 0.5;
    surface(g, [x, 34., width, h], h * 0.5);
    x += gap;
    for (j, t) in r.items[..n].iter().enumerate() {
        let on = focused && j == r.at;
        let selected = matches!(t.action,Go(p) if p==page);
        let w = g.measure(&t.title, 20) + 2. * pad;
        let q = [x, 34. + gap, w, h - 2. * gap];
        if on {
            g.rect(q, q[3] * 0.5, [1., 1., 1., 0.94])
        } else if selected {
            g.rect(q, q[3] * 0.5, [1., 1., 1., if glass { 0.20 } else { 0.18 }])
        }
        g.text(
            &t.title,
            q,
            20,
            if on {
                INK
            } else if selected {
                WHITE
            } else {
                [1., 1., 1., 0.82]
            },
            true,
        );
        hits.push((q, Focus::Body(0, j)));
        x += w + 4.
    }
    let quick = focused && r.at == n;
    let mut right = 1864.;
    if !glass {
        let q = [right - 60., 34., 60., 60.];
        if quick {
            g.rect(grow(q, 2.4), 32.4, WHITE)
        } else {
            g.glass(q, 30.)
        }
        g.icon(
            "sliders",
            grow(q, if quick { -14.88 } else { -16. }),
            if quick { INK } else { WHITE },
        );
        hits.push((q, Focus::Body(0, n)));
        right -= 74.
    }
    let profile = cfg["profilesOff"] != true;
    let pad = if !profile {
        24.
    } else if glass {
        18.
    } else {
        11.
    };
    let clock_w = g.measure(&clock.time, 20);
    let extras = [&clock.home, &clock.temp];
    let icon_w = if !clock.temp.is_empty() && !clock.icon.is_empty() {
        27.
    } else {
        0.
    };
    let extra_w = icon_w
        + extras
            .iter()
            .filter(|e| !e.is_empty())
            .map(|e| g.measure(e, 18) + 30.)
            .sum::<f32>();
    let qwidth = clock_w
        + extra_w
        + pad
        + (if glass && profile { 18. } else { 24. })
        + 2.
        + if profile { 52. } else { 0. };
    let q = [right - qwidth, 34., qwidth, h];
    if glass && quick {
        g.rect(q, h * 0.5, WHITE)
    } else {
        surface(g, q, h * 0.5)
    }
    hits.push((q, Focus::Body(0, n)));
    g.text(
        &clock.time,
        [
            q[0] + if glass && profile { 19. } else { 25. },
            34.,
            clock_w,
            h,
        ],
        20,
        if glass && quick { INK } else { WHITE },
        true,
    );
    let mut left = q[0] + if glass && profile { 19. } else { 25. } + clock_w;
    for (i, e) in extras.into_iter().enumerate() {
        if e.is_empty() {
            continue;
        }
        let mut tint = if glass && quick { INK } else { WHITE };
        tint[3] = 0.44;
        g.text("·", [left, 34., 30., h], 18, tint, true);
        tint[3] = 0.8;
        if i == 1 && icon_w > 0. {
            g.icon(
                clock.icon,
                [left + 30., 34. + (h - 21.) * 0.5, 21., 21.],
                tint,
            );
            left += icon_w;
        }
        let w = g.measure(e, 18);
        g.text(e, [left + 30., 34., w + 1., h], 18, tint, false);
        left += w + 30.;
    }
    if profile {
        let profiles = list(&cfg["profiles"]["list"]);
        let p = profiles
            .iter()
            .find(|p| p["id"] == cfg["activeProfile"])
            .or_else(|| profiles.first())
            .unwrap_or(&Value::Null);
        let a = [right - pad - 39., 34. + h * 0.5 - 19., 38., 38.];
        let color = hex_color(strv(&p["color"])).unwrap_or([74. / 255., 125. / 255., 1., 1.]);
        g.rect(a, 19., color);
        let face = strv(&p["face"]);
        let initial = strv(&p["name"])
            .chars()
            .next()
            .unwrap_or('M')
            .to_uppercase()
            .to_string();
        g.avatar(if face.is_empty() { &initial } else { face }, a, 19)
    }
}

pub(super) fn ports(
    g: &mut Gpu,
    images: &mut Images<'_>,
    r: &mut Row,
    focus: (usize, bool),
    cfg: &Value,
    hits: &mut Vec<(Rect, Focus)>,
    dt: f32,
) -> bool {
    let (i, focused) = focus;
    let mut moving = false;
    let y = if glass_layout(cfg) { 766. } else { 768. };
    let width = |g: &mut Gpu, t: &Tile| (90. + g.measure(&t.title, 18)).clamp(172., 260.);
    let total = r.items.iter().map(|t| width(g, t) + 16.).sum::<f32>() - 16.;
    let mut x = (1920. - total) * 0.5;
    r.prepare_zoom();
    for (j, t) in r.items.iter().enumerate() {
        let w = width(g, t);
        let active = focused && r.at == j;
        let zoom = &mut r.zoom[j];
        moving |= ease(zoom, if active { 100. } else { 0. }, dt);
        let scale = 1. + *zoom * 0.0007;
        let q = [
            x + w * (1. - scale) * 0.5,
            y + 31. * (1. - scale),
            w * scale,
            62. * scale,
        ];
        let color = if active { INK } else { WHITE };
        if active {
            g.rect(q, 31. * scale, [1., 1., 1., 0.94])
        } else if cfg["hdmiStyle"] == "glass" {
            g.glass(q, 31.)
        } else {
            g.rect(q, 31., [1., 1., 1., 0.12]);
            g.rect(grow(q, -1.), 30., [0.039, 0.039, 0.039, 0.72])
        }
        let icon = [
            q[0] + 19. * scale,
            q[1] + 13. * scale,
            36. * scale,
            36. * scale,
        ];
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            g.icon(t.glyph, grow(icon, -1.), color);
            images.want(&t.icon, 72, 72);
        }
        g.text(&t.title, [x + 67., y + 11., w - 88., 23.], 18, color, false);
        g.text(
            &t.note,
            [x + 67., y + 34., w - 88., 16.],
            12,
            [color[0], color[1], color[2], 0.65],
            false,
        );
        if let Some(dot) = t.dot {
            let dx = g.measure(&t.note, 12);
            g.rect([x + 73. + dx, y + 39., 7., 7.], 3.5, dot)
        }
        hits.push((q, Focus::Body(i, j)));
        x += w + 16.
    }
    moving
}

pub(super) struct DockFocus {
    pub focused: bool,
    pub editing: bool,
}
pub(super) fn dock(
    g: &mut Gpu,
    images: &mut Images<'_>,
    r: &mut Row,
    i: usize,
    focus: DockFocus,
    hits: &mut Vec<(Rect, Focus)>,
    dt: f32,
) -> bool {
    let glass = g.liquid;
    let DockFocus { focused, editing } = focus;
    let (w, pad, max, h, radius) = if glass {
        (198., 26., 1720., 156., 38.)
    } else {
        (168., 28., 1792., 148., 32.)
    };
    let pitch = w + 22.;
    let total = r.items.len() as f32 * pitch + pad * 2. - 20.;
    let width = total.clamp(300., max);
    let x = (1920. - width) * 0.5;
    let cy = 888. + h * 0.5;
    surface(g, [x, 888., width, h], radius);
    let left = pad + r.at as f32 * pitch;
    if focused {
        r.target = r
            .target
            .clamp(left + w + 24. - width, left - 24.)
            .clamp(0., (total - width).max(0.))
    }
    let mut moving = ease(&mut r.scroll, r.target, dt);
    g.clip(Some([x + 1., 889., width - 2., h - 2.]));
    r.prepare_zoom();
    for (j, t) in r.items.iter().enumerate() {
        let l = x + pad + 1. + j as f32 * pitch - r.scroll + (width - total).max(0.) * 0.5;
        let on = focused && r.at == j;
        let zoom = &mut r.zoom[j];
        moving |= ease(zoom, if on { 100. } else { 0. }, dt);
        if l + w + 15. < x || l > x + width {
            continue;
        }
        let scale = 1. + *zoom * 0.0009;
        let wide = w * scale;
        let high = wide * 9. / 16.;
        let q = [
            l + (w - wide) * 0.5,
            cy - high * 0.5 - if on && editing { 10. } else { 0. },
            wide,
            high,
        ];
        if matches!(t.action, PickApps) {
            let add = [x + 32., cy - 34., width - 64., 68.];
            g.rect(add, 18., if on { WHITE } else { SOFT });
            g.text(&t.title, add, 22, if on { INK } else { WHITE }, true);
        } else {
            if on && editing {
                g.shadow(q, 20., 18., 36., 0.6);
                g.rect(
                    grow(q, 5.),
                    if glass { 25. } else { 21. },
                    [0.5, 0.7, 1., 1.],
                );
            }
            images.card(
                g,
                q,
                t,
                on && !editing,
                false,
                if glass { 20. } else { 16. },
            );
        }
        hits.push((q, Focus::Body(i, j)))
    }
    g.clip(None);
    if focused {
        if let Some(t) = r.selected().filter(|t| matches!(t.action, Launch(_))) {
            g.text(
                if t.icon == "@youtube" {
                    "YouTube"
                } else {
                    &t.title
                },
                [160., if glass { 848. } else { 838. }, 1600., 26.],
                20,
                WHITE,
                true,
            )
        }
    }
    moving
}
