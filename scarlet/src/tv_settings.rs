//! The TV's own settings in Scarlet's look. The backend (tv/tv-settings.js) says which there are, their values and choices.
use super::*;

/// The size of YouTube's thumbnails.
const THUMBS: &str = "youtubeThumbs";
/// The setting whose list or bar is open.
pub(crate) fn open_item(data: &Data) -> &Value {
    // Not of the TV, but a bar like its own.
    if get(data, "tv-item") == THUMBS {
        return get(data, "thumb-item");
    }
    item(data, strv(get(data, "tv-item")))
}
fn item<'a>(data: &'a Data, id: &str) -> &'a Value {
    list(&get(data, "tvset")["pages"])
        .iter()
        .flat_map(|p| list(&p["items"]))
        .find(|i| i["id"] == id)
        .unwrap_or(&Value::Null)
}
/// One setting of the TV as a row, with Scarlet's own words where it has them; none when this TV does not have it.
pub(crate) fn tile(data: &Data, id: &'static str) -> Option<Tile> {
    let i = item(data, id);
    if !i.is_object() {
        return None;
    }
    let mut t = row(i);
    let text = &crate::settings::spec()["rows"][id];
    if let Some(title) = text[0].as_str() {
        t.title = title.into();
        if !t.dim {
            t.about = strv(&text[1]).into()
        }
    }
    t.id = id;
    Some(t)
}
/// Instead of the rows, while the TV has not answered.
pub(crate) fn waiting(data: &Data) -> Option<Tile> {
    let state = get(data, "tvset");
    let mut t = if state["failed"] == true {
        Tile::new("The TV did not answer. Try again", TvRead)
    } else if !state["pages"].is_array() {
        Tile::new("Reading the TV’s settings…", Say("One moment".into()))
    } else {
        return None;
    };
    t.glyph = "sync";
    Some(t)
}
fn row(i: &Value) -> Tile {
    let (id, title) = (strv(&i["id"]).to_owned(), strv(&i["title"]));
    let off = i["off"] == true;
    let glyph = match id.split('.').next().unwrap_or("") {
        "picture" => "picture",
        "aiPicture" => "spark",
        "sound" | "general" => "volume",
        "time" => "recent",
        "other" => "game",
        _ => "settings",
    };
    let action = if off {
        Say("Not available with this picture or sound output".into())
    } else if let Some(on) = i["value"].as_bool() {
        TvSet(id, json!(!on))
    } else {
        TvOpen(id)
    };
    let mut t = Tile::new(title, action);
    t.about = if off { "Not available with this picture or sound output." } else { strv(&i["about"]) }.into();
    (t.glyph, t.dim, t.checked) = (glyph, off, i["value"] == true);
    t.toggle = i["value"].is_boolean();
    if !t.toggle {
        t.note = strv(&i["label"]).into()
    }
    t
}
/// The rows of one page of TV settings.
pub(crate) fn rows(data: &Data, page: &str) -> Vec<Tile> {
    if let Some(t) = waiting(data) {
        return vec![t];
    }
    list(&get(data, "tvset")["pages"]).iter().filter(|p| p["id"] == page).flat_map(|p| list(&p["items"])).map(row).collect()
}
/// The names of a setting's choices, and which is in use.
pub(crate) fn labels(data: &Data, id: &str) -> Vec<(String, bool)> {
    let i = item(data, id);
    list(&i["choices"]).iter().map(|c| (strv(&c[1]).to_owned(), c[0] == i["value"])).collect()
}
/// The choices of the open setting, the one in use marked.
pub(crate) fn choices(data: &Data) -> Row {
    let i = open_item(data);
    let items: Vec<_> = list(&i["choices"])
        .iter()
        .map(|c| {
            let mut t = Tile::new(strv(&c[1]), TvSet(strv(&i["id"]).into(), c[0].clone()));
            t.checked = c[0] == i["value"];
            if t.checked {
                t.note = "✓".into()
            }
            t
        })
        .collect();
    let items = if items.is_empty() { vec![Tile::new("Back", ClosePanel)] } else { items };
    let mut row = Row::new(strv(&i["title"]), items);
    row.at = row.items.iter().position(|t| t.checked).unwrap_or(0);
    row
}
/// The value of the open bar, from 0 to 1, and as text.
pub(super) fn level(data: &Data) -> Option<(f32, String)> {
    let i = open_item(data);
    let (min, max, now) = (i["min"].as_f64()?, i["max"].as_f64()?, i["value"].as_f64()?);
    if i["id"] == THUMBS {
        return Some((now as f32 / 10., format!("{}%", crate::settings::THUMBS[(now as usize).clamp(1, 10) - 1].1)));
    }
    let text = format!("{now}");
    Some((((now - min) / (max - min).max(1.)) as f32, text))
}
fn thumb_text(name: &str) -> String {
    let share = name.split(" · ").last().unwrap_or("");
    format!("{share} of YouTube’s own size. Also in YouTube itself: the blue button.")
}
impl Shell {
    pub(super) fn read_tv(&mut self) {
        if get(&self.data, "tvset")["failed"] == true {
            self.data.remove("tvset");
        }
        self.request("tvset", "/tv-settings", None);
        self.redraw_menus()
    }
    pub(super) fn redraw_menus(&mut self) {
        for menu in &mut self.menus {
            menu.refresh(&self.data)
        }
    }
    pub(super) fn open_tv(&mut self, id: String) {
        let thumbs = id == THUMBS;
        if thumbs {
            let (n, name) = crate::settings::thumbs(get(&self.data, "settings"));
            self.data.insert("thumb-item".into(), json!({"id":THUMBS,"title":"YouTube thumbnails","min":1,"max":10,"step":1,"value":n,"about":thumb_text(&name)}));
        }
        let bar = thumbs || item(&self.data, &id)["kind"] == "range";
        self.data.insert("tv-item".into(), json!(id));
        self.show(Options(if bar { Section::TvBar } else { Section::TvPick }))
    }
    fn tv_item(&mut self, id: &str) -> Option<&mut Value> {
        if id == THUMBS {
            return self.data.get_mut("thumb-item");
        }
        self.data
            .get_mut("tvset")?
            .get_mut("pages")?
            .as_array_mut()?
            .iter_mut()
            .filter_map(|p| p["items"].as_array_mut())
            .flatten()
            .find(|i| i["id"] == id)
    }
    /// Shows the new value at once; the TV's own answer replaces it.
    pub(super) fn set_tv(&mut self, id: String, value: Value) {
        if self.menus.last().is_some_and(|m| m.kind == Options(Section::TvPick)) {
            self.back()
        }
        let Some(i) = self.tv_item(&id) else { return };
        if i["value"] == value {
            return;
        }
        let label = list(&i["choices"]).iter().find(|c| c[0] == value).map(|c| c[1].clone());
        i["value"] = value.clone();
        if let Some(label) = label {
            i["label"] = label
        }
        self.redraw_menus();
        self.send_tv(id, value)
    }
    fn send_tv(&mut self, id: String, value: Value) {
        if id == THUMBS {
            return self.save_settings(json!({THUMBS:value.to_string()}));
        }
        if self.wait.contains("tvset-write") {
            // One change at a time; the last value of each setting waits.
            self.tv_waiting.retain(|(k, _)| *k != id);
            self.tv_waiting.push((id, value));
            return;
        }
        self.request("tvset-write", "/tv-settings", Some(json!({"id":id,"value":value})))
    }
    pub(super) fn tv_reply(&mut self, result: Result<Value, String>) {
        let next = (!self.tv_waiting.is_empty()).then(|| self.tv_waiting.remove(0));
        match result {
            Ok(r) if r["item"].is_object() => {
                let id = strv(&r["item"]["id"]).to_owned();
                let newer = next.as_ref().is_some_and(|n| n.0 == id) || self.tv_waiting.iter().any(|w| w.0 == id) || self.tv_due.is_some();
                if !newer {
                    if let Some(i) = self.tv_item(&id) {
                        *i = r["item"].clone()
                    }
                }
                if r["taken"] == false {
                    self.say("The TV kept its own value")
                }
                if let Some(all) = self.data.get_mut("tvset") {
                    all["changed"] = json!(1)
                }
                // Another picture mode or sound output has values of its own.
                if matches!(id.as_str(), "picture.pictureMode" | "sound.soundOutput") {
                    self.request("tvset", "/tv-settings", None)
                }
            }
            Ok(r) if r["done"].is_u64() => {
                self.say(if r["ok"] == true { "The TV’s settings are as before" } else { "Some settings could not be put back" });
                self.request("tvset", "/tv-settings", None)
            }
            _ => {
                // Not to be had from here: LG's own screens may do it.
                if self.starting() || !self.ask_lg("The TV did not take the change from here.") {
                    self.refused("The TV did not take the change")
                }
                self.request("tvset", "/tv-settings", None)
            }
        }
        if let Some((id, value)) = next {
            self.send_tv(id, value)
        }
        self.redraw_menus()
    }
    /// The open bar goes to a value; it is sent when the hand rests for a moment, and while it keeps moving.
    pub(super) fn slide_tv(&mut self, to: f64) {
        let id = strv(get(&self.data, "tv-item")).to_owned();
        let Some(i) = self.tv_item(&id) else { return };
        let (Some(min), Some(max), Some(now)) = (i["min"].as_f64(), i["max"].as_f64(), i["value"].as_f64()) else { return };
        let to = to.round().clamp(min, max) as i64;
        if to as f64 == now {
            return;
        }
        i["value"] = json!(to);
        i["label"] = json!(to.to_string());
        if id == THUMBS {
            i["about"] = json!(thumb_text(&crate::settings::thumb_name(to as usize)))
        }
        self.tv_due.get_or_insert(Instant::now() + Duration::from_millis(150));
    }
    pub(super) fn slide_tv_share(&mut self, share: f32) {
        let i = open_item(&self.data);
        if let (Some(min), Some(max)) = (i["min"].as_f64(), i["max"].as_f64()) {
            let to = if i["id"] == THUMBS { (share as f64 * 10.).ceil().max(1.) } else { min + (max - min) * share as f64 };
            self.slide_tv(to)
        }
    }
    pub(super) fn send_slide(&mut self) {
        self.tv_due = None;
        let i = open_item(&self.data);
        let (id, value) = (strv(&i["id"]).to_owned(), i["value"].clone());
        if !id.is_empty() {
            self.send_tv(id, value)
        }
    }
    pub(super) fn tv_bar_key(&mut self, k: Key) {
        let step = open_item(&self.data)["step"].as_f64().unwrap_or(1.);
        let now = open_item(&self.data)["value"].as_f64().unwrap_or(0.);
        match k {
            Key::Left | Key::Down => self.slide_tv(now - step),
            Key::Right | Key::Up => self.slide_tv(now + step),
            Key::Back | Key::Ok => {
                if self.tv_due.is_some() {
                    self.send_slide()
                }
                self.redraw_menus();
                self.back()
            }
            _ => {}
        }
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn check(g: &mut Gpu) {
    let (svc, jobs, replies) = Service::isolated();
    let mut s = Shell::with_data(svc, Data::new());
    let answer = |s: &mut Shell, g: &mut Gpu, key: &str, v: Result<Value, String>| {
        replies.send(Reply::Data(key.into(), v)).unwrap();
        s.update(g).unwrap()
    };
    let state = json!({"changed":0,"pages":[
        {"id":"picture","title":"Picture","items":[
            {"id":"picture.pictureMode","title":"Picture mode","about":"","kind":"choice","value":"cinema","label":"Cinema","choices":[["cinema","Cinema"],["eco","Eco"]]},
            {"id":"picture.contrast","title":"Contrast","about":"","kind":"range","min":0,"max":100,"step":1,"value":95,"label":"95"},
            {"id":"picture.gamma","title":"Gamma","about":"","kind":"choice","off":true,"value":"low","label":"1.9","choices":[["low","1.9"]]}]},
        {"id":"general","title":"Screen & power","items":[{"id":"option.standByLight","title":"Standby light","about":"The red light.","kind":"switch","value":true,"label":"On"}]}]});
    // What the other pages need is there already.
    for key in ["features", "pixel", "inputs"] {
        s.data.insert(key.into(), json!({}));
    }
    s.show(Television);
    assert_eq!(jobs.try_recv().unwrap().url, "/tv-settings");
    answer(&mut s, g, "tvset", Err("Offline".into()));
    assert_eq!(rows(&s.data, "picture")[0].action, TvRead);
    // What Scarlet cannot do here asks about LG's own screens.
    let lg = Options(Section::Ask("lg"));
    assert_eq!(s.menus.last().unwrap().kind, lg);
    s.press(Key::Back);
    s.lg_asked = None;
    s.act(TvRead);
    assert_eq!(jobs.try_recv().unwrap().url, "/tv-settings");
    answer(&mut s, g, "tvset", Ok(state));
    let open = |s: &mut Shell, key: &str, sub: &'static str, id: &str| {
        let m = &mut s.menus[0];
        (m.group, m.side) = (m.groups.iter().position(|r| r.key == key).unwrap(), false);
        m.sub.clear();
        if !sub.is_empty() {
            s.open_page(sub)
        }
        let page = s.menus[0].page_mut();
        page.at = page.items.iter().position(|t| t.id == id).unwrap();
        s.press(Key::Ok)
    };
    // A switch shows its new state at once and takes the TV's answer.
    open(&mut s, "power", "", "option.standByLight");
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.body.unwrap(), json!({"id":"option.standByLight","value":false}));
    assert_eq!(item(&s.data, "option.standByLight")["value"], false);
    answer(&mut s, g, "tvset-write", Err("Refused".into()));
    assert_eq!(jobs.try_recv().unwrap().url, "/tv-settings");
    assert_eq!(s.menus.last().unwrap().kind, lg);
    s.press(Key::Back);
    s.wait.remove("tvset");
    // A choice.
    open(&mut s, "picture", "light", "picture.gamma");
    assert!(jobs.try_recv().is_err() && s.menus.len() == 1);
    open(&mut s, "picture", "", "picture.pictureMode");
    assert_eq!(s.menus[1].kind, Options(Section::TvPick));
    s.frame(g, 0.016);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.menus.len(), 1);
    assert_eq!(jobs.try_recv().unwrap().body.unwrap()["value"], "eco");
    let new = json!({"item":{"id":"picture.pictureMode","title":"Picture mode","kind":"choice","value":"eco","label":"Eco","choices":[["cinema","Cinema"],["eco","Eco"]]},"taken":true});
    answer(&mut s, g, "tvset-write", Ok(new));
    assert_eq!(jobs.try_recv().unwrap().url, "/tv-settings");
    // The bar: keys, a click, a drag; what is on its way is not overtaken by an older answer.
    open(&mut s, "picture", "", "picture.contrast");
    s.menus[1].opened -= Duration::from_secs(1);
    for _ in 0..30 {
        s.frame(g, 0.016);
        g.flush()
    }
    s.press(Key::Right);
    s.press(Key::Left);
    s.press(Key::Left);
    assert_eq!(open_item(&s.data)["value"], 94);
    assert!(jobs.try_recv().is_err());
    s.tv_due = Some(Instant::now());
    s.update(g).unwrap();
    assert_eq!(jobs.try_recv().unwrap().body.unwrap()["value"], 94);
    // It stands beside its row, so the track is where the page ends.
    let [x, y, w, h] = s.hits.iter().find(|h| h.1 == Focus::Option(0, 0)).unwrap().0;
    assert!(w == 406. && x < 1469.);
    assert!(s.pointer(x + 19. + 152.5, y + h / 2., true));
    assert_eq!(open_item(&s.data)["value"], 50);
    s.end_drag();
    s.press(Key::Back);
    assert!(jobs.try_recv().is_err(), "waits for the first change");
    let old = json!({"item":{"id":"picture.contrast","title":"Contrast","kind":"range","min":0,"max":100,"step":1,"value":94,"label":"94"}});
    answer(&mut s, g, "tvset-write", Ok(old));
    assert_eq!(item(&s.data, "picture.contrast")["value"], 50);
    assert_eq!(jobs.try_recv().unwrap().body.unwrap()["value"], 50);
    s.data.insert("settings".into(), json!({"nativeTvSettings":false}));
    s.menus.clear();
    s.show(Television);
    assert!(s.menus.is_empty());
    assert_eq!(jobs.try_recv().unwrap().url, "/launch");
    println!("Native TV settings: switches, choices, bars, refusals and LG's screens OK");
}
