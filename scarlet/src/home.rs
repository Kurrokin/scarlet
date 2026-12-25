//! Native layout in the same logical pixels as app/style.css and app/themes.css.
use super::*;
pub(super) fn surface(g: &mut Gpu, q: Rect, radius: f32) {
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
        let on = focused && j == r.at && !g.unlit;
        let selected = matches!(t.action,Go(p) if p==page);
        let w = g.measure(&t.title, 20) + 2. * pad;
        let q = [x, 34. + gap, w, h - 2. * gap];
        // The tab under focus grows by 4 %, its letters with it.
        moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
        let k = 1. + r.zoom[j] * 0.0004;
        g.zoom = [k, x + w * 0.5, 34. + h * 0.5, 1.04];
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
        g.zoom = crate::gl::PLAIN_ZOOM;
        hits.push((q, Focus::Body(0, j)));
        x += w + 4.
    }
    // Quick Settings: only its symbol.
    let on = focused && r.at == n && !g.unlit;
    let q = [1864. - h, 34., h, h];
    if on && glass {
        g.focus(q, h * 0.5)
    } else if on {
        g.rect(grow(q, 2.4), h * 0.5 + 2.4, WHITE)
    } else {
        surface(g, q, h * 0.5)
    }
    g.icon("sliders", grow(q, -(h - 27.) * 0.5), if on { INK } else { WHITE });
    hits.push((q, Focus::Body(0, n)));
    let w = clock_width(g, cfg, clock);
    surface(g, [56., 34., w, h], h * 0.5);
    clock_in(g, cfg, clock, [56., 34., h]);
    moving
}
/// What the clock says: the time, the weather beside it, another city; and whether the weather has its symbol.
fn clock_parts(clock: &clock::Clock) -> (Vec<(&str, u16)>, bool) {
    let mut parts: Vec<(&str, u16)> = vec![(&clock.time, 26)];
    let weather = !clock.temp.is_empty();
    if weather {
        parts.push((&clock.temp, 20))
    }
    if !clock.home.is_empty() {
        parts.push((&clock.home, 20))
    }
    (parts, weather && !clock.bare && !clock.icon.is_empty())
}
pub(super) fn clock_width(g: &mut Gpu, cfg: &Value, clock: &clock::Clock) -> f32 {
    let (parts, icon) = clock_parts(clock);
    let gap = |i: usize| if i == 0 { 0. } else { 34. } + if i == 1 && icon { 28. } else { 0. };
    let first = if cfg["profilesOff"] != true { 60. } else { 24. };
    first + 24. + parts.iter().enumerate().map(|(i, (t, size))| g.measure(t, *size) + gap(i)).sum::<f32>()
}
/// The widest the clock gets with other digits: what stands beside it must not move with the minutes.
pub(super) fn clock_room(g: &mut Gpu, cfg: &Value, clock: &clock::Clock) -> f32 {
    let (parts, _) = clock_parts(clock);
    let more = parts.iter().map(|(t, size)| {
        let mut most = ('0', 0.);
        for c in '0'..='9' {
            let w = g.measure(&c.to_string(), *size);
            if w > most.1 { most = (c, w) }
        }
        let wide: String = t.chars().map(|c| if c.is_ascii_digit() { most.0 } else { c }).collect();
        g.measure(&wide, *size) - g.measure(t, *size)
    }).sum::<f32>();
    clock_width(g, cfg, clock) + more
}
/// The clock without its glass, and whose Scarlet it is.
pub(super) fn clock_in(g: &mut Gpu, cfg: &Value, clock: &clock::Clock, [left, y, h]: [f32; 3]) {
    let (parts, icon) = clock_parts(clock);
    let person = cfg["profilesOff"] != true;
    if person {
        face(g, cfg, [left + (h - 38.) * 0.5, y + (h - 38.) * 0.5, 38., 38.])
    }
    let mut x = left + if person { 60. } else { 24. };
    for (i, (text, size)) in parts.into_iter().enumerate() {
        if i > 0 {
            g.text("·", [x, y, 34., h], 20, [1., 1., 1., 0.44], true);
            x += 34.
        }
        if i == 1 && icon {
            g.icon(clock.icon, [x, y + (h - 22.) * 0.5, 22., 22.], [1., 1., 1., 0.85]);
            x += 28.
        }
        let w = g.measure(text, size);
        g.text(text, [x, y, w + 1., h], size, [1., 1., 1., if i == 0 { 1. } else { 0.85 }], false);
        x += w
    }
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

/// An input whose whole button has the colour of its state: deep, so white can be read on it, and bright with a white ring under focus.
pub(super) fn state_face(g: &mut Gpu, q: Rect, r: f32, t: &Tile, on: bool) -> bool {
    let Some([red, green, blue, _]) = t.face else { return false };
    if on {
        g.shadow(q, r, 8., 22., 0.26);
        g.rect(grow(q, 4.), r + 4., WHITE);
        g.rect(q, r, [red, green, blue, 1.])
    } else {
        g.rect(q, r, [red * 0.5, green * 0.5, blue * 0.5, 0.94]);
        g.outline(q, r, [1., 1., 1., 0.22], 0.14)
    }
    true
}
/// The symbol of an input: while the TV has not said its state it has the colour of its dot.
pub(super) fn state_ink(t: &Tile, ink: crate::gl::Color, on: bool) -> crate::gl::Color {
    match t.dot.filter(|_| t.waits) {
        Some([r, g, b, _]) => { let k = if on { 0.6 } else { 1. }; [r * k, g * k, b * k, 1.] }
        None => ink,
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
        let active = focused && r.at == j && !g.unlit;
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
        if state_face(g, q, 31. * scale, t, active) {
            // Its colour says it all.
        } else if active {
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
        g.zoom = [scale, x + w * 0.5, y + 31., 1.07];
        let icon = [
            q[0] + 19. * scale,
            q[1] + 13. * scale,
            36. * scale,
            36. * scale,
        ];
        if t.icon.is_empty() || !g.image(&t.icon, icon, 0., false) {
            g.icon(t.glyph, grow(icon, -1.), state_ink(t, color, active));
            images.want(&t.icon, 72, 72);
        }
        g.text(&t.title, [x + 67., y + 11.5, w - 88., 22.], 18, color, false);
        g.text(
            &t.note,
            [x + 67., y + 33., w - 88., 20.],
            17,
            [color[0], color[1], color[2], 0.8],
            false,
        );
        if let Some(dot) = t.dot {
            let dx = g.measure(&t.note, 17);
            let q = [x + 75. + dx, y + 39.5, 7., 7.];
            let (cx, cy) = (x + w * 0.5, y + 31.);
            let q = [cx + (q[0] - cx) * scale, cy + (q[1] - cy) * scale, 7. * scale, 7. * scale];
            g.rect(q, 3.5 * scale, [dot[0], dot[1], dot[2], 1.])
        }
        g.zoom = crate::gl::PLAIN_ZOOM;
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
    /// Room beside the apps, which stay where they are: now, and at most. At the right where it is below 0.
    pub beside: [f32; 2],
}
/// Where the dock stands with so many apps: left, width, height, middle.
pub(super) fn dock_place(g: &Gpu, n: usize, most: f32) -> [f32; 4] {
    let (w, pad, max, h) = if g.liquid { (198., 26., 1720., 156.) } else { (168., 28., 1792., 148.) };
    let width = (n as f32 * (w + 22.) + pad * 2. - 20.).clamp(300., max);
    let x = (1920. - width) * 0.5;
    // With many apps the plate would leave the screen: the apps give way.
    // In line with the header's edges.
    let left = x.max(if most > 0. { 56. + most } else { 0. });
    let right = (x + width).min(if most < 0. { 1864. + most } else { 1920. });
    [left, right - left, h, 888. + h * 0.5 - if g.liquid { 0.5 } else { 0. }]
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
    let DockFocus { focused, editing, named, beside: [beside, most] } = focus;
    let (w, pad, radius) = if glass { (198., 26., 38.) } else { (168., 28., 32.) };
    let pitch = w + 22.;
    let total = r.items.len() as f32 * pitch + pad * 2. - 20.;
    let [x, width, h, cy] = dock_place(g, r.items.len(), most);
    surface(g, [x - beside.max(0.), 888., width + beside.abs(), h], radius);
    let left = pad + r.at as f32 * pitch;
    if focused {
        r.target = r
            .target
            .clamp(left + w + 24. - width, left - 24.)
            .clamp(0., (total - width).max(0.))
    }
    let mut moving = ease(&mut r.scroll, r.target, dt);
    // A card cut off at the end stops before the dock's own round border.
    g.clip(Some([x + 8., 889., width - 16., h - 2.]));
    r.prepare_zoom();
    for (j, t) in r.items.iter().enumerate() {
        let l = x + pad + 1. + j as f32 * pitch - r.scroll + (width - total).max(0.) * 0.5;
        let on = focused && r.at == j && !g.unlit;
        let zoom = &mut r.zoom[j];
        moving |= ease(zoom, if on { 100. } else { 0. }, dt);
        if l + w < x + 8. || l > x + width - 8. {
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
            // In the middle of the screen, or over its app where the inputs stand beside them.
            let mid = if beside != 0. || most != 0. { x + pad + 1. + r.at as f32 * pitch - r.scroll + (width - total).max(0.) * 0.5 + w * 0.5 } else { 960. };
            let half = g.measure(name, 20) * 0.5 + 20.;
            let mid = mid.clamp(64. + half, 1856. - half);
            // Aurora's text shadow: 1 px down, blurred by 10 px.
            for (radius, dark) in [(4., 0.05), (8., 0.03)] {
                for i in 0..8 {
                    let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    g.text(name, [mid - 800. + radius * cos, y + 1. + radius * sin, 1600., 26.], 20, [0., 0., 0., dark], true)
                }
            }
            g.text(name, [mid - 800., y, 1600., 26.], 20, WHITE, true)
        }
    }
    moving
}
