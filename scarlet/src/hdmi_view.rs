//! Draws the menu of an input (hdmi.rs) in its three layouts. It is drawn anew for every frame it moves in: a panel of rows costs less than a
//! kept picture of it.
use super::*;
use crate::shell::hdmi::{Cell, Look, State, What};

const WARM: [f32; 4] = [0.925, 0.906, 0.875, 1.];
const DIM: [f32; 4] = [0.659, 0.643, 0.620, 1.];
const FAINT: [f32; 4] = [0.467, 0.451, 0.427, 1.];
const TRACK: [f32; 4] = [0.169, 0.165, 0.157, 1.];
/// How long the old body goes and the new one comes.
const TURN: f32 = 0.18;
pub(super) struct Scene<'a> {
    pub data: &'a Data,
    pub clock: &'a clock::Clock,
    pub line: &'a crate::shell::signal::Line,
    pub progress: f32,
    pub dt: f32,
}
fn at([x, y]: [f32; 2], q: Rect) -> Rect {
    [x + q[0], y + q[1], q[2], q[3]]
}
/// The knob, the track and the number at the right end of a row.
struct Bar {
    long: f32,
    high: f32,
    number: f32,
    size: u16,
}
pub(super) fn draw(g: &mut Gpu, images: &mut Images<'_>, s: &mut State, v: Scene, hits: &mut Vec<(Rect, Focus)>) -> bool {
    let Scene { data, clock, line, progress, dt, .. } = v;
    let cfg = get(data, "settings");
    let mut moving = ease(&mut s.offset, s.goal, dt);
    // The panel gets wider for the pages of Hybrid and Original from the side it hangs at.
    if s.edge == 0. {
        s.edge = s.panel[0]
    }
    let edge = s.edge;
    moving |= ease(&mut s.edge, s.panel[0], dt * 0.75);
    let old = s.look == Look::Original;
    let [_, py, pw, ph] = s.panel;
    let wide = pw + (s.panel[0] - edge);
    let px = if s.left { s.panel[0] } else { edge };
    let wide = if s.left { pw } else { wide };
    let away = 1. - progress;
    let x = px + if s.left { -40. } else { 40. } * away;
    let corner = s.corner();
    let first_hit = hits.len();
    g.square = crate::model::square(cfg, "quick");
    g.fit(s.scale, corner);
    let light = g.light();
    let dimmed = strv(&cfg["hdmiMenuLight"]).parse::<f32>().map_or(1., |p| p / 100.);
    // The menu's own brightness and Dim menus together never make it unreadable.
    g.glow((light * dimmed).max(0.15f32.min(light)));
    let panel = [x, py, wide, ph];
    let r = if old { 28. } else if s.card { 40. } else { 34. };
    // The original is black, whatever the theme.
    let look = g.look;
    let flags = (g.midnight, g.liquid);
    if old {
        g.set_look(crate::tints::BLACK);
        (g.midnight, g.liquid) = (true, true)
    }
    hits.push((panel, Focus::Card));
    if let Some((id, since)) = s.solo.clone() {
        let left = 1.5 - since.elapsed().as_secs_f32();
        if left > 0. {
            // Only the row that changes, so the picture can be judged.
            if let Some(c) = s.cells.iter().find(|c| c.id == id).cloned() {
                let mut q = at([x, py], c.q);
                q[1] -= s.offset;
                g.rect(grow(q, 6.), 22., [0.05, 0.05, 0.06, 0.92]);
                row(g, s, &c, q, true);
                hits.push((q, Focus::Control(s.cells.iter().position(|o| o.id == id).unwrap_or(0))))
            }
            finish(g, hits, first_hit, light, look, flags);
            return true;
        }
        s.solo = None
    }
    if !old {
        g.shadow(panel, r, 18., 48., 0.30)
    }
    g.glass(panel, r);
    // "Match the input": the glass takes a little of the colour of its logo.
    if cfg["hdmiMenuLook"] == "match" && !old && !g.black() {
        if let Some(t) = s.cells.iter().filter_map(|c| c.tab.as_ref()).find(|t| Some(t.port()) == s.port) {
            let [r1, g1, b1, _] = crate::marks::colour(t.logo);
            g.rect(grow(panel, -1.), r - 1., [r1, g1, b1, 0.20])
        }
    }
    let whole = g.alpha;
    // The body comes from below, or from above on the way back; what stands still does.
    let t = s.turned.map_or(1., |(since, _)| (since.elapsed().as_secs_f32() / TURN).min(1.));
    moving |= t < 1.;
    let come = 1. - (1. - t).powi(3);
    let shift = 12. * (1. - come) * if s.turned.is_some_and(|t| t.1) { -1. } else { 1. };
    let body = [x, py + shift];
    let on = |c: &Cell, g: &Gpu| c.id == s.at && !g.unlit;
    header(g, s, clock, [x, py], old, whole, come);
    // Tabs.
    let tabs: Vec<(Rect, &drawer::Tab)> = s.cells.iter().filter_map(|c| c.tab.as_ref().map(|t| (at([x, py], c.q), t))).collect();
    let style = crate::marks::TabStyle::of(cfg);
    let named = !old && quick::named(g, &tabs);
    for c in s.cells.iter().filter(|c| c.tab.is_some()) {
        let t = c.tab.as_ref().unwrap();
        let q = at([x, py], c.q);
        let lit = on(c, g);
        let open = s.port == Some(t.port());
        if old {
            old_input(g, images, q, t, lit, open)
        } else {
            quick::tab(g, images, q, t, quick::TabLook { style, named, coloured: cfg["hdmiTabColour"] != false, open, on: lit })
        }
    }
    g.alpha = whole * come;
    if let Some(q) = s.name.map(|q| at(body, q)) {
        let state = place_words(s, data);
        let n = g.measure(&state, 17);
        g.text(&s.title, [q[0], q[1], q[2] - n - 16., q[3]], if s.card { 24 } else { 22 }, WHITE, false);
        g.text(&state, [q[0] + q[2] - n, q[1], n + 1., q[3]], 17, SUB, false)
    }
    if let Some(q) = s.figures.map(|q| at(body, q)) {
        numbers(g, q, get(data, "signal"), old)
    }
    // The rows, cut only where the page scrolls.
    let (top, end) = s.room;
    let scrolls = s.cells.iter().filter(|c| c.moves).any(|c| c.q[1] + c.q[3] > end + 1.);
    for c in s.cells.iter().filter(|c| c.tab.is_none() && !c.moves) {
        let still = matches!(c.what, What::Arrow | What::Corner) || matches!(c.what, What::Page(_)) && s.page.is_some();
        g.alpha = if still { whole } else { whole * come };
        let q = at(if still { [x, py] } else { body }, c.q);
        let lit = on(c, g);
        if lit && s.moving.is_some() {
            // As a tile of Quick Settings that is being moved.
            // A lit tile is a little larger than its place.
            let large = c.what == What::Tile || matches!(c.what, What::Page(_)) && q[2] > 100.;
            let full = if large { [q[0] - q[2] * 0.015, q[1] - q[3] * 0.015, q[2] * 1.03, q[3] * 1.03] } else { q };
            let r = if large || c.what == What::Bar { 27. } else if q[2] - q[3] < 8. && s.page.is_none() { q[3] * 0.5 + 5. } else if old { 21. } else { 23. };
            g.rect(grow(full, 5.), r, [0.5, 0.7, 1., 1.])
        }
        match c.what {
            What::Arrow if old => old_button(g, q, "media-back", 30., lit, false),
            What::Arrow => quick::arrow(g, q, if q[2] > 60. { 28. } else if s.card { 26. } else { 24. }, lit),
            What::Corner if old => old_button(g, q, c.icon, 30., lit, false),
            What::Corner => round(g, q, c.icon, lit),
            What::Page(_) if s.page.is_some() && old => old_button(g, q, c.icon, 32., lit, c.pin),
            What::Page(_) if s.page.is_some() => rail(g, q, c.icon, lit, c.pin),
            What::Page(_) if q[2] > 100. => tile(g, c, q, lit),
            What::Page(_) => round(g, q, c.icon, lit),
            What::Bar => bar(g, c, q, lit),
            What::Tile => tile(g, c, q, lit),
            _ => row(g, s, c, q, lit),
        }
    }
    g.alpha = whole * come;
    if s.cells.iter().any(|c| c.moves) {
        g.clip(Some([x, body[1] + top - 7., wide, end - top + 14.]));
        for c in s.cells.iter().filter(|c| c.moves) {
            let mut q = at(body, c.q);
            q[1] -= s.offset;
            if q[1] + q[3] < body[1] + top - 1. || q[1] > body[1] + end {
                continue;
            }
            let lit = on(c, g);
            if let What::Value(_) = c.what { value(g, s, c, q, lit) } else { row(g, s, c, q, lit) }
        }
        g.clip(None);
        if scrolls && s.goal + end + 1. < s.cells.iter().filter(|c| c.moves).map(|c| c.q[1] + c.q[3]).fold(0., f32::max) {
            g.text("▼", [x + if s.page.is_some() && s.look != Look::Scarlet { 103. } else { 0. }, body[1] + end + 2., wide - if s.page.is_some() && s.look != Look::Scarlet { 103. } else { 0. }, 20.], 20, [1., 1., 1., 0.85], true)
        }
    }
    g.alpha = whole;
    footer(g, s, data, line, panel, come);
    for (i, c) in s.cells.iter().enumerate() {
        let mut q = at([x, py], c.q);
        if c.moves {
            q[1] -= s.offset;
            let (a, b) = (q[1].max(py + top), (q[1] + q[3]).min(py + end));
            if b <= a {
                continue;
            }
            (q[1], q[3]) = (a, b - a)
        }
        hits.push((if c.what == What::Arrow { grow(q, 6.) } else { q }, Focus::Control(i)))
    }
    finish(g, hits, first_hit, light, look, flags);
    moving
}
fn finish(g: &mut Gpu, hits: &mut [(Rect, Focus)], from: usize, light: f32, look: crate::tints::Look, (midnight, liquid): (bool, bool)) {
    let fit = g.fitting();
    for h in &mut hits[from..] {
        h.0 = crate::gl::fitted(fit, h.0)
    }
    g.fit(1., [0.; 2]);
    g.glow(light);
    g.set_look(look);
    (g.midnight, g.liquid) = (midnight, liquid);
    g.square = false
}
/// Across from the name: whether this input is the one on the screen.
fn place_words(s: &State, data: &Data) -> String {
    if s.port.is_none() {
        return s.place.clone();
    }
    let here = s.port == Some(crate::model::port_here(data));
    if here {
        return if get(data, "signal")["calm"] == false { "One moment…" } else { "On the screen" }.into();
    }
    match s.state.split(" · ").nth(1) {
        Some("Off") => "Off".into(),
        Some("Not connected") | None => "Not connected".into(),
        Some(state) => format!("{state}, not on the screen"),
    }
}
fn header(g: &mut Gpu, s: &State, clock: &clock::Clock, [x, y]: [f32; 2], old: bool, whole: f32, come: f32) {
    let page = s.page.is_some() || s.list.is_some();
    let rail = page && s.look != Look::Scarlet;
    if rail {
        // The title of the page, and which picture it is about.
        g.alpha = whole * come;
        let (left, top, size, end) = if old { (142., 24., 32, 680.) } else { (127., 101., 30, 677.) };
        let n = g.measure(&s.place, if old { 20 } else { 18 }).min(260.);
        let c = if old { WARM } else { WHITE };
        named(g, old, |g| g.text(&s.title, [x + left, y + top, end - left - n - 16., 48.], size, c, false));
        g.text(&s.place, [x + end - n, y + top, n + 1., 48.], if old { 20 } else { 18 }, if old { DIM } else { SUB }, false);
        g.alpha = whole;
        return;
    }
    let left = if s.arrow { if old || s.card { 92. } else { 85. } } else if old { 48. } else if s.card { 20. } else { 29. };
    let right = s.cells.iter().filter(|c| c.what == What::Corner).map(|c| c.q[0]).fold(s.panel[2] - 23., f32::min) - 8.;
    let room = right - left;
    if page {
        g.alpha = whole * come;
        let room = s.panel[2] - left - 24.;
        let (a, b) = if s.card { (24., 60.) } else { (22., 56.) };
        g.text(&s.title, [x + left, y + a, room, 34.], 26, WHITE, false);
        g.text(&s.place, [x + left, y + b, room, 22.], 17, SUB, false);
        g.alpha = whole;
        return;
    }
    let time = if clock.quick_time.is_empty() { "" } else { &clock.quick_time };
    let c = if old { WARM } else { WHITE };
    if old {
        named(g, true, |g| g.text(time, [x + left, y + 16., room, 64.], 26, c, false));
        return;
    }
    let (time, date) = if time.is_empty() { (&*clock.quick_date, "") } else { (time, &*clock.quick_date) };
    if date.is_empty() || !s.arrow && !s.card {
        // Without the arrow the clock stands as in Quick Settings, the date beside it.
        let size = [40, 30, 24].into_iter().find(|n| g.measure(time, *n) <= room).unwrap_or(20);
        let n = g.measure(time, size);
        let mid = y + if s.card { 54. } else { 52. };
        g.text(time, [x + left, mid - 29., n + 1., 58.], size, c, false);
        if n + 12. + g.measure(date, 17) <= room {
            g.text(date, [x + left + n + 12., mid - 12., room - n - 12., 24.], 17, SUB, false)
        }
        return;
    }
    let (size, a, b, d) = if s.card { (if g.measure(time, 36) <= room { 36 } else { 28 }, 20., 62., 20) } else { (28, 24., 56., 18) };
    g.text(time, [x + left, y + a, room, 34.], size, c, false);
    g.text(date, [x + left, y + b, room, 24.], d, SUB, false)
}
/// The original has its names in Outfit.
fn named<R>(g: &mut Gpu, old: bool, draw: impl FnOnce(&mut Gpu) -> R) -> R {
    if !old {
        return draw(g);
    }
    let face = g.face();
    g.select_font("Outfit");
    let r = draw(g);
    g.use_face(face);
    r
}
fn footer(g: &mut Gpu, s: &State, data: &Data, line: &crate::shell::signal::Line, [x, y, w, h]: Rect, come: f32) {
    let cfg = get(data, "settings");
    let old = s.look == Look::Original;
    let page = s.page.is_some() || s.list.is_some();
    let rail = page && s.look != Look::Scarlet;
    let c = s.cell().filter(|_| !g.unlit);
    let words = c.map_or(String::new(), |c| help(c, s));
    let here = s.port.is_none() || s.port == Some(crate::model::port_here(data));
    let shown = if here { line.clone() } else {
        let text = if s.state.is_empty() { String::new() } else { format!("{}, not on the screen", s.state) };
        crate::shell::signal::Line { room: text.clone(), text, boxes: line.boxes, ..Default::default() }
    };
    let info = cfg["quickInfo"] != false;
    let tv = (cfg["hdmiTvInfo"] == true).then(|| {
        let t = get(data, "tvinfo");
        let ip = strv(&t["address"]);
        if t.is_null() { "…".to_owned() } else { format!("webOS {} · Rooted{}", strv(&t["webos"]), if ip.is_empty() { String::new() } else { format!(" · {ip}") }) }
    });
    let whole = g.alpha;
    if rail {
        // Two lines: what the setting does, and what holding OK does. The line about the picture takes their place on the rail.
        let (left, low, room) = (if old { 142. } else { 127. }, y + h - if old { 88. } else { 92. }, w - if old { 166. } else { 150. });
        let (a, b) = if old { (DIM, FAINT) } else { ([1., 1., 1., 0.85], SUB) };
        let (size, step) = if old { (19, 28.) } else { (18, 26.) };
        g.alpha = whole * come;
        if c.is_some_and(|c| c.moves) || s.moving.is_some() || !info {
            let lines = preferences::wrap(g, &words, size, room);
            for (i, l) in lines.iter().take(2).enumerate() {
                g.text(l, [x + left, low + step * i as f32, room, step], size, a, false)
            }
            if lines.len() < 2 {
                g.text(c.map_or("", |c| pin_words(c, s)), [x + left, low + 28., room, 24.], 17, b, false)
            }
        } else {
            quick::strip(g, [x + left, low + 4., room, 28.], &shown);
            if let Some(tv) = tv {
                g.text(&tv, [x + left, low + 40., room, 24.], 17, b, false)
            }
        }
        g.alpha = whole;
        return;
    }
    if old {
        let mut low = y + h - 24.;
        if let Some(tv) = tv {
            low -= 28.;
            g.text(&tv, [x + 24., low, w - 48., 24.], 18, FAINT, true)
        }
        if s.moving.is_some() {
            g.text(moves(s), [x + 24., low - 34., w - 48., 34.], 19, WARM, true)
        } else if info {
            middle(g, [x + 24., low - 34., w - 48., 34.], &shown)
        }
        return;
    }
    let pad = if s.card { 20. } else { 23. };
    let mut low = y + h - 46.;
    if page {
        g.alpha = whole * come;
        let lines = preferences::wrap(g, &words, 17, w - 2. * pad);
        let from = y + h - 104.;
        for (i, l) in lines.iter().take(2).enumerate() {
            g.text(l, [x + pad, from + 23. * i as f32, w - 2. * pad, 23.], 17, [1., 1., 1., 0.85], false)
        }
        if lines.len() < 2 {
            g.text(c.map_or("", |c| pin_words(c, s)), [x + pad, from + 23., w - 2. * pad, 23.], 17, SUB, false)
        }
        g.alpha = whole;
        if info {
            quick::strip(g, [x + pad, y + h - 46., w - 2. * pad, 26.], &shown)
        }
        return;
    }
    let short = c.map_or(String::new(), |c| hint(c, s, cfg));
    g.text(&short, [x + pad, low, w - 2. * pad, 24.], 17, [1., 1., 1., 0.85], true);
    if let Some(tv) = tv {
        low -= 26.;
        g.text(&tv, [x + pad, low, w - 2. * pad, 24.], 17, SUB, true)
    }
    if info {
        middle(g, [x + pad, low - 34., w - 2. * pad, 26.], &shown)
    }
}
/// The line about the picture in the middle of its room, as the words around it.
fn middle(g: &mut Gpu, [x, y, w, h]: Rect, line: &crate::shell::signal::Line) {
    let long = quick::strip_width(g, line, w, h);
    quick::strip(g, [(x + (w - long) * 0.5).round(), y, long + 1., h], line)
}
/// The whole sentence about a place.
fn help(c: &Cell, s: &State) -> String {
    match c.what {
        What::Value(_) => if c.pin { "In use now. BACK keeps it.".into() } else { "OK chooses it, and the list stays open to compare.".into() },
        _ if s.moving.is_some() => moves(s).into(),
        What::Page(_) => format!("OK opens {}. Hold OK to edit.", c.title),
        What::Arrow => back_words(s),
        What::Tab => c.help.clone(),
        _ => c.help.clone(),
    }
}
fn back_words(s: &State) -> String {
    if s.list.is_some() { "Back to the page".into() } else if s.page.is_some() { "Back".into() } else { "Back to the tiles".into() }
}
fn pin_words(c: &Cell, _s: &State) -> &'static str {
    if !matches!(c.what, What::Row) || c.dim || !c.id.contains('.') || ["act.", "own.", "network.", "picture.wb", "picture.cms"].iter().any(|p| c.id.starts_with(p)) || c.id == "picture.colorManagementColorSystem" {
        return "";
    }
    match c.id.as_str() {
        // These stand in the quick view already.
        "picture.backlight" | "picture.pictureMode" | "sound.soundMode" | "sound.soundOutput" | "picture.hdrDynamicToneMapping" | "other.blackStabilizer" | "other.gameGenre" | "other.inputOptimization" | "other.fpsCounter" => "",
        _ if c.pin => "Hold OK to take it out of the quick view",
        _ => "Hold OK to pin it to the quick view",
    }
}
/// One line under the quick view.
fn hint(c: &Cell, s: &State, cfg: &Value) -> String {
    if s.moving.is_some() {
        return moves(s).into();
    }
    match c.what {
        What::Arrow => back_words(s),
        What::Corner if c.id == "corner:pages" => "OK opens all settings".into(),
        What::Corner => c.title.clone(),
        What::Page(_) => format!("{} · hold OK to edit", c.title),
        What::Tab => {
            let open = c.tab.as_ref().is_some_and(|t| Some(t.port()) == s.port);
            if open { format!("{} · OK leads back to the tiles", c.title) } else if cfg["hdmiTabPress"] == "switch" { format!("{} · OK switches to it", c.title) } else { format!("{} · OK opens its menu", c.title) }
        }
        _ if c.dim => c.help.split(". ").next().unwrap_or("").trim_end_matches('.').to_owned(),
        _ if c.id == "act.switch" => "Its picture can be changed when it is on the screen".into(),
        _ if c.steps() && c.kind() == "range" => "◀ ▶ changes it · hold OK to edit".into(),
        _ if c.steps() => "◀ ▶ changes it · OK opens the list · hold OK to edit".into(),
        _ if c.kind() == "choice" => "OK opens the list · hold OK to edit".into(),
        _ => format!("{} · hold OK to edit", c.title),
    }
}
/// In a list there is no sideways.
fn moves(s: &State) -> &'static str {
    if s.look == Look::Scarlet && s.page.is_none() { "◀ ▶ ▲ ▼ move it · OK saves · BACK cancels" } else { "▲ ▼ move it · OK saves · BACK cancels" }
}
/// FPS and Hz: what the console really makes, and what the TV can follow.
fn numbers(g: &mut Gpu, q: Rect, s: &Value, old: bool) {
    let [x, y, w, h] = q;
    if !old {
        g.leaf(q, 22.)
    }
    for (i, (n, unit)) in [(&s["fps"], "FPS"), (&s["hz"], "Hz")].into_iter().enumerate() {
        let part = [x + w * 0.5 * i as f32, y, w * 0.5, h];
        let n = n.as_i64().filter(|n| *n > 0).map_or_else(|| "–".to_owned(), |n| n.to_string());
        let (a, b) = if old { (if i == 0 { WARM } else { DIM }, DIM) } else { (if i == 0 { WHITE } else { SUB }, SUB) };
        named(g, old, |g| g.text(&n, [part[0], y + if old { 0. } else { 8. }, part[2], if old { 64. } else { 48. }], if old { 64 } else { 48 }, a, true));
        g.text(unit, [part[0], y + h - 28., part[2], 20.], if old { 18 } else { 16 }, b, true)
    }
}
fn round(g: &mut Gpu, q: Rect, icon: &str, on: bool) {
    let r = q[2] * 0.5;
    if on { g.focus(grow(q, 2.9), r + 2.9) } else { g.leaf(q, r) }
    g.icon(icon, grow(q, -q[2] * 0.27), if on { INK } else { WHITE })
}
fn rail(g: &mut Gpu, q: Rect, icon: &str, on: bool, open: bool) {
    if on {
        g.focus(q, 18.)
    } else if open {
        g.switched_on(q, 18., [1., 1., 1., 0.20])
    }
    let side = 28.;
    let c = if on { INK } else if open { WHITE } else { SUB };
    g.icon(icon, [q[0] + (q[2] - side) * 0.5, q[1] + (q[3] - side) * 0.5, side, side], c)
}
/// A line of 3 px inside the edge: the only sign of the focus in the original.
fn frame(g: &mut Gpu, q: Rect) {
    g.rect(q, 16., WARM);
    g.rect(grow(q, -3.), 13., [0., 0., 0., 1.])
}
fn old_button(g: &mut Gpu, q: Rect, icon: &str, side: f32, on: bool, open: bool) {
    if on {
        frame(g, q)
    }
    let c = if on || open { WARM } else { FAINT };
    g.icon(icon, [q[0] + (q[2] - side) * 0.5, q[1] + (q[3] - side) * 0.5, side, side], if q[3] < 66. { WARM } else { c })
}
/// An input of the original: its mark without a tile, the name below, a dot while its device is on.
fn old_input(g: &mut Gpu, images: &mut Images<'_>, q: Rect, t: &drawer::Tab, on: bool, open: bool) {
    let [x, y, w, h] = q;
    if on || open {
        if on { frame(g, q) } else { g.outline(q, 16., FAINT, 0.) }
    }
    let large = h > 100.;
    let whole = g.alpha;
    if !large && !open && !on {
        g.alpha *= 0.55
    }
    let side = if large { 60. } else { 50. };
    let a = [x + (w - side) * 0.5, y + if large { 18. } else { (h - side) * 0.5 }, side, side];
    if t.art.is_empty() || !g.image(&t.art, a, 0., false) {
        images.want(&t.art, 96, 96);
        crate::marks::bare(g, t.logo, a, false)
    }
    if large {
        named(g, true, |g| g.text(&t.name, [x + 8., y + h - 50., w - 16., 28.], 20, if on || open { WARM } else { DIM }, true))
    }
    if t.state.ends_with("On") || t.state.ends_with("Idle") {
        g.rect([x + w - 22., y + 14., 8., 8.], 4., WARM)
    }
    g.alpha = whole
}
/// The value at the right end of a row, with what changes it: where the words of the row have to end.
fn control(g: &mut Gpu, c: &Cell, [x, y, w, h]: Rect, b: Bar, on: bool, old: bool, moving: bool) -> f32 {
    let ink = if old { if on { WARM } else { DIM } } else if on { INK } else { [1., 1., 1., 0.78] };
    let end = x + w - if old { 24. } else { 20. };
    if let Some((share, zero)) = c.bar().filter(|_| c.kind() == "range") {
        // It ends where the other values do.
        let n = g.measure(&c.value, b.size);
        g.text(&c.value, [end - n, y, n + 1., h], b.size, ink, false);
        let left = end - b.number - 10. - b.long;
        let mid = y + (h - b.high) * 0.5;
        let (rest, full) = if old { (TRACK, WARM) } else { g.track(on) };
        if old && on && !c.dim && !moving {
            g.text("‹", [left - 24., y - 2., 14., h], 30, WARM, true);
            g.text("›", [end + 5., y - 2., 14., h], 30, WARM, true)
        }
        g.rect([left, mid, b.long, b.high], b.high * 0.5, rest);
        let (a, z) = (share.min(zero), share.max(zero));
        if z > a {
            g.rect([left + b.long * a, mid, (b.long * (z - a)).max(2.), b.high], b.high * 0.5, full)
        }
        if zero > 0. {
            // Where its zero is.
            g.rect([left + b.long * zero - 2., mid - 2., 4., b.high + 4.], 2., full)
        }
        return left - if old && on { 30. } else { 14. };
    }
    if c.kind() == "switch" {
        let yes = c.item["value"] == true;
        if old {
            let q = [end - 48., y + (h - 26.) * 0.5, 48., 26.];
            g.rect(q, 13., ink);
            g.rect(grow(q, -2.), 11., [0., 0., 0., 1.]);
            g.rect([q[0] + if yes { 28. } else { 6. }, q[1] + 6., 14., 14.], 7., ink);
            let n = g.measure(&c.value, 21);
            g.text(&c.value, [q[0] - 14. - n, y, n + 1., h], 21, ink, false);
            return q[0] - 28. - n;
        }
        let q = [end - 60., y + (h - 34.) * 0.5, 60., 34.];
        // Aurora's switch, a little smaller.
        g.toggle(q, yes, on, if yes { 1. } else { 0. });
        return q[0] - 12.;
    }
    let arrows = on && c.steps() && !moving;
    // What it leads to says its name already.
    if c.id == "act.switch" {
        g.text("›", [end - 12., y, 14., h], 24, ink, false);
        return end - 24.;
    }
    let n = g.measure(&c.value, b.size).min(w * 0.5);
    let side = if arrows { 24. } else { 0. };
    if arrows && old {
        g.text("‹", [end - n - 2. * side + 2., y - 2., 14., h], 30, WARM, true);
        g.text("›", [end - 14., y - 2., 14., h], 30, WARM, true)
    } else if arrows {
        g.text("◀", [end - n - 2. * side, y, 20., h], 15, ink, false);
        g.text("▶", [end - 16., y, 18., h], 15, ink, false)
    } else if c.kind() == "open" && c.value.is_empty() {
        g.text("›", [end - 12., y, 14., h], 24, ink, false);
        return end - 24.;
    }
    g.text(&c.value, [end - n - side, y, n + 1., h], b.size, ink, false);
    end - n - 2. * side - 12.
}
/// A setting on a page, or in the quick views of Hybrid and Original.
fn row(g: &mut Gpu, s: &State, c: &Cell, q: Rect, on: bool) {
    let [x, y, w, h] = q;
    let old = s.look == Look::Original;
    let whole = g.alpha;
    let page = s.page.is_some() || s.list.is_some();
    if old {
        if on {
            frame(g, q)
        }
    } else if on {
        g.focus(q, 18.)
    } else if s.look == Look::Scarlet {
        g.leaf(q, 18.)
    }
    if c.dim {
        g.alpha *= if old { 0.32 } else { 0.55 }
    }
    let ink = if old { WARM } else if on { INK } else { WHITE };
    let icons = !page;
    let left = if icons { if old { 74. } else { 56. } } else { 24. - if s.look == Look::Scarlet { 4. } else { 0. } };
    let size = if old { if h < 54. { 22 } else { 25 } } else if page { 21 - u16::from(s.look == Look::Scarlet) } else { 20 };
    let bar = Bar { long: if old { if page { 176. } else { 96. } } else if s.look == Look::Scarlet { 120. } else if page { 176. } else { 96. }, high: 6. + if s.look == Look::Scarlet { 2. } else { 0. }, number: if old { 50. } else { 42. }, size: if old { 21 } else { 18 } };
    if icons {
        let side = if old { 30. } else { 26. };
        let icon = [x + if old { 24. } else { 14. }, y, side, side];
        // Brightness over two lines: its bar as wide as the row.
        if h > 78. && c.kind() == "range" {
            let top = if old { 28. } else { 12. };
            g.icon(c.icon, [icon[0], y + top, side, side], ink);
            named(g, old, |g| g.text(&c.title, [x + left, y + top - 3., w - left - 80., 34.], size, ink, false));
            let end = x + w - if old { 24. } else { 20. };
            let n = g.measure(&c.value, bar.size);
            g.text(&c.value, [end - n, y + top - 3., n + 1., 34.], bar.size, if old { DIM } else { ink }, false);
            let track = [icon[0], y + h - if old { 38. } else { 26. }, end - icon[0], 6.];
            let (rest, full) = if old { (TRACK, WARM) } else { g.track(on) };
            g.rect(track, 3., rest);
            if let Some((share, _)) = c.bar().filter(|b| b.0 > 0.) {
                g.rect([track[0], track[1], track[2] * share, 6.], 3., full)
            }
            g.alpha = whole;
            return;
        }
        g.icon(c.icon, [icon[0], y + (h - side) * 0.5, side, side], ink)
    }
    let end = control(g, c, q, bar, on, old, s.moving.is_some());
    let room = end - x - left;
    // A long name wins from the bar, which its number replaces.
    named(g, old, |g| g.text(&c.title, [x + left, y, room, h], size, ink, false));
    if c.pin {
        let n = named(g, old, |g| g.measure(&c.title, size)).min(room);
        g.rect([x + left + n + 8., y + h * 0.5 - 3., 6., 6.], 3., if old { WARM } else if on { INK } else { g.accent() })
    }
    g.alpha = whole
}
/// One of the values of a setting.
fn value(g: &mut Gpu, s: &State, c: &Cell, q: Rect, on: bool) {
    let old = s.look == Look::Original;
    if old {
        if on {
            frame(g, q)
        }
    } else if on {
        g.focus(q, 18.)
    } else if s.look == Look::Scarlet {
        g.leaf(q, 18.)
    }
    let ink = if old { WARM } else if on { INK } else { WHITE };
    named(g, old, |g| g.text(&c.title, [q[0] + 24., q[1], q[2] - 80., q[3]], if old { 24 } else { 20 }, ink, false));
    if c.pin {
        let a = if old { WARM } else if on { INK } else { g.accent() };
        g.icon("media-check", [q[0] + q[2] - 46., q[1] + (q[3] - 24.) * 0.5, 24., 24.], a)
    }
}
/// A bar with its name, in Scarlet's quick view.
fn bar(g: &mut Gpu, c: &Cell, q: Rect, on: bool) {
    let [x, y, w, h] = q;
    if on { g.focus(q, 22.) } else { g.leaf(q, 22.) }
    let whole = g.alpha;
    if c.dim {
        g.alpha *= 0.55
    }
    let ink = if on { INK } else { WHITE };
    let disc = [x + 18., y + (h - 42.) * 0.5, 42., 42.];
    let rest = if on { [0., 0., 0., 0.1] } else { g.faint() };
    g.rect(disc, 21., rest);
    g.icon(c.icon, grow(disc, -9.), ink);
    let track = [x + 74., y + h - 20., w - 146., 8.];
    g.text(&c.title, [track[0], y + if h > 60. { 9. } else { 5. }, track[2], 24.], 17, ink, false);
    let (empty, full) = g.track(on);
    g.rect(track, 4., empty);
    if let Some((share, _)) = c.bar().filter(|b| b.0 > 0.) {
        g.rect([track[0], track[1], (track[2] * share).max(8.), 8.], 4., full)
    }
    g.text(&c.value, [x + w - 60., y, 44., h], 18, ink, true);
    g.alpha = whole
}
/// A tile as in Quick Settings: a setting, or something that opens.
fn tile(g: &mut Gpu, c: &Cell, q: Rect, on: bool) {
    let [x, y, w, h] = q;
    if on {
        g.focus([x - w * 0.015, y - h * 0.015, w * 1.03, h * 1.03], 22.)
    } else {
        g.leaf(q, 22.)
    }
    let whole = g.alpha;
    if c.dim {
        g.alpha *= 0.55
    }
    let ink = if on { INK } else { WHITE };
    let disc = [x + 12., y + (h - 42.) * 0.5, 42., 42.];
    let rest = if on { [0., 0., 0., 0.1] } else { g.faint() };
    g.rect(disc, 21., rest);
    g.icon(c.icon, grow(disc, -9.), ink);
    let arrows = c.steps();
    let room = w - 76. - if arrows { 58. } else { 0. };
    if c.value.is_empty() {
        g.text(&c.title, [x + 64., y, room, h], 18, ink, false)
    } else {
        g.text(&c.title, [x + 64., y + h * 0.5 - 23., room, 24.], 18, ink, false);
        g.text(&c.value, [x + 64., y + h * 0.5 + 1., room, 22.], 17, if on { INK } else { SUB }, false)
    }
    if arrows {
        g.text("◀ ▶", [x + w - 69., y, 58., h], 19, ink, true)
    }
    if c.pin {
        g.rect([x + w - 16., y + 10., 6., 6.], 3., if on { INK } else { g.accent() })
    }
    g.alpha = whole
}
