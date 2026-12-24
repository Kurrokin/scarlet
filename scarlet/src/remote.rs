//! Magic Remote geometry is extracted from the same definitions as the web page.
use super::*;
fn keys() -> &'static [Value] {
    list(&crate::settings::spec()["remote"])
}
fn binding<'a>(data: &'a Data, code: &str) -> &'a Value {
    list(&get(data, "remote")["buttons"])
        .iter()
        .find(|b| b["code"] == code)
        .unwrap_or(&Value::Null)
}
fn rect(i: usize) -> Rect {
    if let Some(k) = keys().get(i) {
        let v = |f: &str| k[f].as_f64().unwrap_or_default() as f32;
        [
            456. + v("x") - v("w") / 2.,
            110. + v("y") - v("h") / 2.,
            v("w"),
            v("h"),
        ]
    } else {
        [796., 416., 632., 72.]
    }
}
pub(crate) fn buttons(data: &Data) -> Row {
    let state = get(data, "remote");
    let mut items: Vec<_> = keys()
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let b = binding(data, strv(&k["code"]));
            Tile::new(
                b["button"].as_str().unwrap_or(strv(&k["title"])),
                Show(Options(Section::Bind(i))),
            )
        })
        .collect();
    items.push(Tile::new(
        "All remote buttons",
        Remap(json!({"all":state["on"].as_u64()<state["total"].as_u64()})),
    ));
    let mut row = Row::new("Remote buttons", items);
    row.at = keys()
        .iter()
        .position(|v| v["code"] == "773")
        .unwrap_or_default();
    row
}
/// A press, a long press and a very long one, as the service names them.
const WAYS: [(&str, &str); 3] = [("", "Press"), ("long", "Long press, 1 s"), ("very", "Very long, 1.5 s")];
fn action_name(state: &Value, action: &str) -> String {
    if action.is_empty() { "Nothing".into() } else { state["actions"][action].as_str().unwrap_or(action).replace("Aurora", "Scarlet") }
}
/// What a button does pressed and held. One that cannot be held shows its choices at once.
pub(crate) fn ways(data: &Data, id: usize) -> Row {
    let state = get(data, "remote");
    let b = binding(data, strv(&keys()[id]["code"]));
    if list(&b["holds"]).is_empty() {
        return choices(data, id, 0);
    }
    let items = WAYS
        .iter()
        .enumerate()
        .map(|(i, (how, title))| {
            let now = if i == 0 { strv(&b["action"]) } else { strv(&b["hold"][*how]) };
            let mut t = Tile::new(title, Show(Options(Section::BindTo(id, i))));
            t.about = if now == "other" { strv(&b["does"]).into() } else { action_name(state, now) };
            t.note = "›".into();
            t
        })
        .collect();
    Row::new(strv(&b["button"]), items)
}
fn held(data: &Data, id: usize, way: usize) -> Row {
    let state = get(data, "remote");
    let code = strv(&keys()[id]["code"]);
    let b = binding(data, code);
    let (how, title) = WAYS[way];
    let now = strv(&b["hold"][how]);
    let items = std::iter::once("")
        .chain(list(&b["holds"]).iter().filter_map(Value::as_str))
        .map(|action| {
            let mut t = Tile::new(&action_name(state, action), Remap(json!({"code":code,"hold":how,"action":if action.is_empty() { "none" } else { action }})));
            if b["presetHold"][how].as_str().unwrap_or("") == action {
                t.about = "Preset".into()
            }
            t.checked = now == action;
            if t.checked {
                t.note = "✓".into()
            }
            t
        })
        .collect();
    let mut row = Row::new(&format!("{} · {title}", strv(&b["button"])), items);
    row.at = row.items.iter().position(|v| v.checked).unwrap_or_default();
    row
}
pub(crate) fn choices(data: &Data, id: usize, way: usize) -> Row {
    if way > 0 {
        return held(data, id, way);
    }
    let state = get(data, "remote");
    let code = strv(&keys()[id]["code"]);
    let b = binding(data, code);
    let items = list(&b["choices"])
        .iter()
        .filter_map(Value::as_str)
        .map(|action| {
            let label = state["actions"][action].as_str().unwrap_or(action);
            let mut t = Tile::new(&label.replace("Aurora", "Scarlet"), Remap(json!({"code":code,"action":action})));
            if b["presetAction"] == action {
                t.about = "Preset".into();
            }
            t.checked = b["action"] == action;
            if t.checked {
                t.note = "✓".into()
            }
            t
        })
        .collect();
    let mut row = Row::new(strv(&b["button"]), items);
    row.at = row.items.iter().position(|v| v.checked).unwrap_or_default();
    row
}
/// What to know before a button changes.
pub(crate) fn help(id: usize, way: usize) -> &'static str {
    if way > 0 {
        return "A button has a long or a very long press, not both: the new one replaces the other.";
    }
    match strv(&keys()[id]["code"]) {
        "773" => "LG’s own Home is blocked on this TV: with “The TV’s own”, Home does nothing.",
        "412" => "BACK is Scarlet’s (held: Recently opened) or the TV’s own.",
        _ => "",
    }
}
impl Shell {
    pub(super) fn remap(&mut self, body: Value) {
        if self.writes.contains("remote") {
            return self.say("One moment…");
        }
        let state = get(&self.data, "remote");
        if state["available"] != true {
            self.request("remote", "/remote", None);
            return;
        }
        if let Some(code) = body["code"].as_str() {
            let b = binding(&self.data, code);
            let allowed = match body["hold"].as_str() {
                Some(how) => b["hold"][how].as_str().unwrap_or("none") != body["action"],
                None => list(&b["choices"]).contains(&body["action"]) && b["action"] != body["action"],
            };
            self.back();
            if !allowed {
                return;
            }
        }
        self.request("remote", "/remote", Some(body))
    }
    pub(super) fn remote_key(&mut self, k: Key) {
        let m = self.menus.last_mut().unwrap();
        let row = &mut m.groups[0];
        let i = row.at;
        let center = |j| {
            let [x, y, w, h] = rect(j);
            (x + w / 2., y + h / 2.)
        };
        let (x, y) = center(i);
        let (dx, dy) = match k {
            Key::Back => return self.back(),
            Key::Ok => {
                if i < keys().len() {
                    let b = binding(&self.data, strv(&keys()[i]["code"]));
                    if list(&b["choices"]).is_empty() {
                        return;
                    }
                }
                let action = row.items[i].action.clone();
                return self.act(action);
            }
            Key::Up => (0., -1.),
            Key::Down => (0., 1.),
            Key::Left => (-1., 0.),
            Key::Right => (1., 0.),
            _ => return,
        };
        let mut best = f32::MAX;
        for j in 0..row.items.len() {
            if j == keys().len() && dx <= 0. {
                continue;
            }
            let (u, v) = center(j);
            let forward = (u - x) * dx + (v - y) * dy;
            let score = forward + ((u - x) * dy - (v - y) * dx).abs() * 1.6;
            if forward > 3. && score < best {
                row.at = j;
                best = score;
            }
        }
    }
}
pub(super) fn draw(g: &mut Gpu, r: &Row, data: &Data, hits: &mut Vec<(Rect, Focus)>) {
    let state = get(data, "remote");
    let panel = [400., 26., 1120., 1006.];
    if g.liquid {
        g.glass(panel, 34.)
    } else {
        g.rect(panel, 34., [0.11, 0.11, 0.11, 1.]);
    }
    g.text(&r.title, [456., 48., 980., 50.], 38, WHITE, false);
    g.rect([456., 110., 260., 880.], 90., [0.19, 0.19, 0.20, 1.]);
    g.rect([474., 799., 224., 114.], 16., [0.098, 0.098, 0.106, 1.]);
    for (size, c) in [(170., 0.05), (140., 0.09), (92., 0.047)] {
        g.rect(
            [586. - size / 2., 642. - size / 2., size, size],
            size / 2.,
            [c, c, c, 1.],
        );
    }
    for p in list(&crate::settings::spec()["print"]) {
        for (i, t) in strv(&p[0]).lines().enumerate() {
            g.text(
                t,
                [
                    416. + p[1].as_u64().unwrap() as f32,
                    110. + p[2].as_u64().unwrap() as f32 + i as f32 * 11.,
                    80.,
                    12.,
                ],
                if t == "N" { 15 } else { 10 },
                SUB,
                true,
            );
        }
    }
    for (i, k) in keys().iter().enumerate() {
        let q = rect(i);
        let code = strv(&k["code"]);
        let b = binding(data, code);
        let style = strv(&k["style"]);
        let on = i == r.at;
        let radius = if style.contains("round") || style == "rocker fixedKey" {
            q[2] / 2.
        } else {
            9.
        };
        let expand = |n: f32| [q[0] - n, q[1] - n, q[2] + 2. * n, q[3] + 2. * n];
        if on || !b.is_null() {
            let ring = if on {
                WHITE
            } else if b["on"] == false {
                [1., 0.75, 0.31, 1.]
            } else {
                [0.5, 0.7, 1., 0.8]
            };
            let n = if on { 6. } else { 3. };
            g.rect(expand(n), radius + n, ring);
        }
        let bg = match code {
            "398" => [0.88, 0.27, 0.31, 1.],
            "399" => [0.23, 0.72, 0.64, 1.],
            "400" => [0.95, 0.84, 0.36, 1.],
            "401" => [0.36, 0.56, 0.94, 1.],
            _ if style.contains("appKey") => [0.12, 0.12, 0.13, 1.],
            _ => [0.235, 0.235, 0.25, 1.],
        };
        g.rect(expand(if on { 2. } else { 0. }), radius, bg);
        let [x, y, w, h] = q;
        let fg = match code {
            "power" => [1., 0.295, 0.33, 1.],
            "netflix" => [0.9, 0.04, 0.08, 1.],
            "400" => INK,
            _ if !on && style.contains("fixedKey") => SUB,
            _ => WHITE,
        };
        if let Some(icon) = k["icon"].as_str().filter(|s| !s.is_empty()) {
            let size = match code {
                "power" => 30.,
                "773" | "402" | "403" => 26.,
                _ => 22.,
            };
            g.icon(
                icon,
                [x + (w - size) / 2., y + (h - size) / 2., size, size],
                fg,
            );
        } else if code == "volume" {
            g.text("+", [x, y, w, 40.], 26, fg, true);
            g.text("−", [x, y + h - 40., w, 40.], 26, fg, true);
        } else {
            let size = if code.starts_with("num") {
                24
            } else if h < 20. {
                10
            } else if code == "1043" {
                14
            } else {
                17
            };
            g.text(strv(&k["text"]), q, size, fg, true);
        }
        hits.push((q, Focus::Option(0, i)));
    }
    let len = keys().len();
    let current = &r.items[r.at];
    let code = keys().get(r.at).map(|k| strv(&k["code"])).unwrap_or("");
    let b = binding(data, code);
    let status = if state.is_null() {
        "Reading the remote buttons…".into()
    } else if state["available"] != true {
        "Scarlet’s service is not answering.".into()
    } else if r.at == len {
        "Apply or release all presets.".into()
    } else if b.is_null() {
        "The TV’s own. This button cannot be changed.".into()
    } else {
        format!("Now: {}", strv(&b["does"]).replace("Aurora", "Scarlet"))
    };
    g.text(&current.title, [796., 138., 668., 52.], 40, WHITE, false);
    g.text(&status, [796., 196., 668., 42.], 25, WHITE, false);
    if !b.is_null() {
        if let Some((how, title)) = WAYS[1..].iter().find(|w| b["hold"][w.0].is_string()) {
            let line = format!("{title}: {}", action_name(state, strv(&b["hold"][*how])));
            g.text(&line, [796., 236., 668., 34.], 21, WHITE, false)
        }
        let note = format!(
            "Scarlet’s preset: {}{}",
            strv(&b["preset"]).replace("Aurora", "Scarlet"),
            if b["on"] == true { " (as now)" } else { "" }
        );
        for (i, line) in render::preferences::wrap(g, &note, 19, 632.).iter().take(2).enumerate() {
            g.text(line, [796., 272. + 25. * i as f32, 660., 25.], 19, SUB, false)
        }
    }
    g.text(
        "Point at a button, or move to it with the arrows.",
        [796., 332., 632., 32.],
        22,
        SUB,
        false,
    );
    g.text(
        "OK changes what it does.",
        [796., 362., 632., 32.],
        22,
        SUB,
        false,
    );
    let here = magic::help(code);
    if !here.is_empty() {
        g.text("In Scarlet", [796., 530., 668., 34.], 22, SUB, false);
        g.text(here, [796., 566., 668., 36.], 22, WHITE, false);
    }
    let q = rect(len);
    let on = r.at == len;
    let fg = if on { INK } else { WHITE };
    let label = match (state["on"].as_u64(), state["total"].as_u64()) {
        (Some(0), _) => "All off".into(),
        (Some(n), Some(t)) if n == t => "All on".into(),
        (Some(n), Some(t)) => format!("{n} of {t} on"),
        _ => "…".into(),
    };
    g.rect(q, 16., if on { WHITE } else { SOFT });
    g.text("All remote buttons", [820., 416., 385., 72.], 24, fg, false);
    g.text(&label, [1224., 416., 180., 72.], 22, fg, true);
    hits.push((q, Focus::Option(0, len)));
}
