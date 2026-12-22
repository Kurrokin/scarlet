//! Native layout in the same logical pixels as app/style.css and app/themes.css.
use super::*;
fn surface(g: &mut Gpu, q: Rect, radius: f32) {
    if g.midnight {
        g.shadow(q, radius, 10., 28., 0.267)
    } else if g.liquid {
        g.shadow(q, radius, 18., 44., 0.28);
    }
    g.glass(q, radius);
}
pub(super) fn header(
    g: &mut Gpu,
    r: &mut Row,
    cfg: &Value,
    clock: &clock::Clock,
    page: Page,
    (focused, dt): (bool, f32),
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let mut moving = false;
    r.prepare_zoom();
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
        // The tab under focus grows by 4 %, its letters with it.
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let k = 1. + r.zoom[j] * 0.0004;
        g.zoom = [k, x + w * 0.5, 34. + h * 0.5];
        if on {
            let q = grow_by(q, k);
            g.lit(q, q[3] * 0.5)
        } else if selected {
            g.picked(q, q[3] * 0.5, [1., 1., 1., if glass { 0.20 } else { 0.18 }])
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
        g.zoom = [1., 0., 0.];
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
        if g.midnight {
            g.shadow(q, h * 0.5, 10., 28., 0.267)
        } else {
            g.shadow(q, h * 0.5, 18., 44., 0.28)
        }
        g.lit(q, h * 0.5)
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
        face(g, cfg, [right - pad - 39., 34. + h * 0.5 - 19., 38., 38.])
    }
    moving
}
/// The face of the profile in use.
pub(super) fn face(g: &mut Gpu, cfg: &Value, a: Rect) {
    let profiles = list(&cfg["profiles"]["list"]);
    let p = profiles
        .iter()
        .find(|p| p["id"] == cfg["activeProfile"])
        .or_else(|| profiles.first())
        .unwrap_or(&Value::Null);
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
pub(super) fn grow_by([x, y, w, h]: Rect, k: f32) -> Rect {
    [x - w * (k - 1.) * 0.5, y - h * (k - 1.) * 0.5, w * k, h * k]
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
            g.focus(q, 31. * scale)
        } else if g.midnight {
            surface(g, q, 31.)
        } else if cfg["hdmiStyle"] == "glass" {
            g.glass(q, 31.)
        } else {
            g.rect(q, 31., [0.039, 0.039, 0.039, 0.72]);
            if g.liquid {
                g.outline(q, 31., [1., 1., 1., 0.24], 0.14)
            } else {
                g.outline(q, 31., [1., 1., 1., 0.12], 0.)
            }
        }
        g.zoom = [scale, x + w * 0.5, y + 31.];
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
        g.text(&t.title, [x + 67., y + 14.5, w - 88., 21.], 18, color, false);
        g.text(
            &t.note,
            [x + 67., y + 34.5, w - 88., 14.],
            12,
            [color[0], color[1], color[2], 0.65],
            false,
        );
        if let Some(dot) = t.dot {
            let dx = g.measure(&t.note, 12);
            let q = [x + 73. + dx, y + 38., 7., 7.];
            let (cx, cy) = (x + w * 0.5, y + 31.);
            let q = [cx + (q[0] - cx) * scale, cy + (q[1] - cy) * scale, 7. * scale, 7. * scale];
            g.rect(q, 3.5 * scale, [dot[0], dot[1], dot[2], 0.65])
        }
        g.zoom = [1., 0., 0.];
        hits.push((q, Focus::Body(i, j)));
        x += w + 16.
    }
    moving
}

pub(super) struct DockFocus {
    pub focused: bool,
    pub editing: bool,
    /// Its app's name shows: also under Quick Settings, which keep the place on the dock.
    pub named: bool,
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
    let DockFocus { focused, editing, named } = focus;
    let (w, pad, max, h, radius) = if glass {
        (198., 26., 1720., 156., 38.)
    } else {
        (168., 28., 1792., 148., 32.)
    };
    let pitch = w + 22.;
    let total = r.items.len() as f32 * pitch + pad * 2. - 20.;
    let width = total.clamp(300., max);
    let x = (1920. - width) * 0.5;
    let cy = 888. + h * 0.5 - if glass { 0.5 } else { 0. };
    surface(g, [x, 888., width, h], radius);
    let left = pad + r.at as f32 * pitch;
    if focused {
        r.target = r
            .target
            .clamp(left + w + 24. - width, left - 24.)
            .clamp(0., (total - width).max(0.))
    }
    let mut moving = ease(&mut r.scroll, r.target, dt);
    g.clip(Some([x + 2., 889., width - 4., h - 2.]));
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
        let mut q = [
            l + (w - wide) * 0.5,
            cy - high * 0.5 - if on && editing { 10. } else { 0. },
            wide,
            high,
        ];
        // At rest a tile sits on the pixel grid, as a browser puts it there.
        if *zoom == 0. {
            q = [l.round(), q[1].round(), w, high.floor()]
        }
        if matches!(t.action, PickApps) {
            let add = [x + 32., cy - 34., width - 64., 68.];
            let rest = g.faint();
            g.rect(add, 18., if on { WHITE } else { rest });
            g.text(&t.title, add, 22, if on { INK } else { WHITE }, true);
        } else {
            if on && editing {
                g.shadow(q, 20. * scale, 18., 36., 0.6);
                g.rect(grow(q, 5. * scale), (if glass { 25. } else { 21. }) * scale, [0.5, 0.7, 1., 1.]);
            }
            // Its shadow, ring and corners grow with the tile.
            (images.scale, images.bare) = (scale, on && editing);
            images.card(g, q, t, on && !editing, false, (if glass { 20. } else { 16. }) * scale);
            (images.scale, images.bare) = (1., false);
        }
        hits.push((q, Focus::Body(i, j)))
    }
    g.clip(None);
    if focused || named {
        if let Some(t) = r.selected().filter(|t| matches!(t.action, Launch(_))) {
            let name = if t.icon == "@youtube" { "YouTube" } else { &t.title };
            let y = if glass { 849. } else { 839. };
            // Aurora's text shadow: 1 px down, blurred by 10 px.
            for (radius, dark) in [(4., 0.05), (8., 0.03)] {
                for i in 0..8 {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    g.text(name, [160. + radius * cos, y + 1. + radius * sin, 1600., 26.], 20, [0., 0., 0., dark], true)
                }
            }
            g.text(name, [160., y, 1600., 26.], 20, WHITE, true)
        }
    }
    moving
}
