//! Wi-Fi, Pixel Cleaning, updates and deleting an app: Scarlet's own panels and questions for them.
use super::*;

/// "Finished · 18 Dec, 13:58", for the rows that open the question.
pub(crate) fn last_cleaned(data: &Data) -> String {
    match get(data, "pixel")["finishedAt"].as_i64() {
        Some(ms) => drawer::date(Some(ms)),
        None => "›".into(),
    }
}
pub(crate) fn wifi(data: &Data) -> Row {
    let state = get(data, "wifi");
    if state["failed"] == true {
        return Row::new("Wi-Fi", vec![Tile::new("The TV did not answer. Try again", ReadWifi), Tile::new("LG network settings", LgScreen("com.palm.app.settings".into(), json!({}), "")).note("›")]);
    }
    let on = state["enabled"] == true;
    // What was asked for shows at once; the TV can take half a minute.
    let wanted = data.get("wifi-switching").and_then(Value::as_bool);
    let on = wanted.unwrap_or(on);
    let joining = data.get("wifi-joining").map(strv).unwrap_or("");
    let busy = state["switching"] == true && joining.is_empty() || wanted.is_some();
    let mut top = Tile::new("Wi-Fi", if state.is_object() && !busy { WifiPower(!on) } else { Say("One moment…".into()) });
    // Drawn as a switch across from the title.
    (top.toggle, top.checked, top.dim) = (true, on, busy || !state.is_object());
    let mut v = vec![top];
    let here = strv(&state["ssid"]);
    if on && !busy {
        let near = list(&get(data, "networks")["networks"]);
        if !joining.is_empty() && !near.iter().any(|n| n["ssid"] == joining) {
            v.push(Tile::new(joining, Say("Connecting…".into())).note("Connecting…"))
        }
        if !here.is_empty() && !near.iter().any(|n| n["ssid"] == here) {
            v.push(Tile::new(here, Say("Connected".into())).note("Connected ✓"))
        }
        for n in near {
            let name = strv(&n["ssid"]);
            let band = strv(&n["band"]);
            // One name on several bands is a row for each of them; only one of these is the connection.
            let used = name == here && (band.is_empty() || n["on"] == true);
            let strength = ["Weak", "Fair", "Good", "Strong"][n["bars"].as_u64().unwrap_or(0).min(3) as usize];
            let mut note = if !joining.is_empty() && name == joining {
                "Connecting…".to_owned()
            } else if used {
                "Connected ✓".into()
            } else if n["profile"].is_number() {
                format!("Known · {strength}")
            } else {
                format!("{}{strength}", if n["secure"] == true { "Password · " } else { "" })
            };
            if !band.is_empty() {
                note = format!("{band} · {note}")
            }
            let mut to = n.clone();
            to["used"] = json!(used);
            v.push(Tile::new(name, if joining.is_empty() { Network(to) } else { Say("One moment…".into()) }).note(&note))
        }
        if near.is_empty() {
            v.push(Tile::new(if get(data, "networks").is_null() { "Looking for networks…" } else { "No other networks nearby" }, ReadWifi))
        }
        if joining.is_empty() {
            v.push(Tile::new("Hidden network…", Type(json!({"for":"wifi-name"}))))
        }
    }
    v.push(Tile::new("LG network settings", LgScreen("com.palm.app.settings".into(), json!({}), "")).note("›"));
    // The focus starts on the list (Up reaches the switch): one stray OK must not cut the TV's only connection.
    let mut row = Row::new("Wi-Fi", v);
    row.at = 1;
    row
}
/// AirPlay, Chromecast, Miracast or device discovery: its switch across from the title, and what there is to connect to. A phone
/// or PC chooses the TV, never the other way round, so for the first three that is who is connected and LG's own page.
pub(crate) fn cast(data: &Data, id: &'static str) -> Row {
    let title = strv(&crate::customize::spec()["names"][format!("{id}Big")]).to_owned();
    let (state, page) = (&get(data, "features")[id], get(data, "connection"));
    let on = state["enabled"] == true;
    let known = state["available"] == true;
    let mut top = Tile::new(&title, if known { Connection(id.into(), !on) } else { Say(if state.is_null() { "One moment…" } else { "This TV does not have it" }.into()) });
    (top.toggle, top.checked, top.dim) = (true, on, !known);
    let mut v = vec![top];
    if state.is_null() {
        v.push(Tile::new("Reading the TV…", ReadCast))
    } else if state["available"] == false {
        v.push(Tile::new("This TV does not have it", Say("This TV does not have it".into())))
    } else if !on {
        v.push(Tile::new("Switch on", Connection(id.into(), true)))
    } else {
        let known = page["id"] == id;
        if id == "discovery" {
            let near = list(&page["devices"]);
            for d in near.iter().filter(|_| known) {
                let name = strv(&d["name"]);
                v.push(Tile::new(name, Launch("com.webos.app.homeconnect".into())).note(strv(&d["kind"])))
            }
            if !known || near.is_empty() {
                let text = if known && page["failed"] != true { "No other devices found. Look again" } else if known { "The TV did not answer. Try again" } else { "Looking for devices…" };
                v.push(Tile::new(text, ReadCast))
            }
        } else if known && !strv(&page["connected"]).is_empty() {
            v.push(Tile::new(strv(&page["connected"]), Say("Connected".into())).note("Connected ✓"))
        } else if id == "miracast" {
            // LG's app has no page of its own: it comes by itself with the first device.
            v.push(Tile::new("Waiting for a phone or PC…", ReadCast))
        }
        let page = match id {
            "airplay" => Some(("LG’s AirPlay page", "airplay")),
            "chromecast" => Some(("LG’s Chromecast page", "com.webos.chromecast-settings")),
            "miracast" => None,
            _ => Some(("LG Home Hub", "com.webos.app.homeconnect")),
        };
        if let Some((label, app)) = page {
            v.push(Tile::new(label, Launch(app.into())).note("›"))
        }
    }
    let mut row = Row::new(&title, v);
    row.at = 1;
    row
}
/// What to do on the phone or PC.
pub(crate) fn cast_help(data: &Data, id: &str) -> String {
    let state = &get(data, "features")[id];
    if state["available"] != true {
        // The row says it.
        return String::new();
    }
    if state["enabled"] != true {
        return match id {
            "airplay" => "Off: Apple devices cannot find this TV.",
            "chromecast" => "Off: phones and Chrome cannot find this TV.",
            "miracast" => "Off: Android and Windows cannot find this TV.",
            _ => "Off: the TV does not look for other devices.",
        }
        .into();
    }
    let page = get(data, "connection");
    let name = if page["id"] == id { strv(&page["name"]) } else { "" };
    let tv = if name.is_empty() { "this TV".to_owned() } else { format!("“{name}”") };
    match id {
        "airplay" => format!("On your iPhone, iPad or Mac choose {tv} under AirPlay or Screen Mirroring."),
        "chromecast" => format!("In an app on your phone, or in Chrome, press Cast and choose {tv}."),
        "miracast" => "On an Android phone choose this TV under Smart View or Cast. On a Windows PC press Win+K.".into(),
        _ => "Devices that answer on your network. OK opens LG’s Home Hub.".into(),
    }
}
impl Shell {
    /// Opens one of LG's settings screens; the question first, unless it is switched off.
    pub(super) fn lg_screen(&mut self, id: String, params: Value, why: &str) {
        if get(&self.data, "settings")["askLgSettings"] == false {
            return self.send(&id, params);
        }
        self.data.insert("lg-ask".into(), json!({"id":id,"params":params,"why":why}));
        self.show(Options(Section::Ask("lg")));
        // Chosen by the viewer: one press more opens it.
        if let Some(m) = self.menus.last_mut() {
            m.groups[0].at = 1
        }
    }
    /// Something in the TV settings that did not work from here: the question about LG's own. False when it is switched off or the
    /// settings are not what is open.
    pub(super) fn ask_lg(&mut self, why: &str) -> bool {
        let open = self.menus.iter().any(|m| m.kind == Television) && !self.menus.last().is_some_and(|m| dialog::is(m.kind));
        // Several refusals in a row are one question.
        let asked = self.lg_asked.is_some_and(|at| at.elapsed() < Duration::from_secs(30));
        if !open || asked || get(&self.data, "settings")["askLgSettings"] == false {
            return false;
        }
        self.lg_asked = Some(Instant::now());
        self.lg_screen("com.palm.app.settings".into(), json!({}), why);
        // It comes by itself: a press meant for the settings must not open anything.
        self.menus.last_mut().unwrap().groups[0].at = 0;
        true
    }
    /// What the open page of AirPlay, Chromecast, Miracast or device discovery shows.
    pub(super) fn read_cast(&mut self) {
        let Some(Options(Section::Cast(id))) = self.menus.last().map(|m| m.kind) else { return };
        if get(&self.data, "connection")["id"] != id || id == "discovery" {
            self.data.remove("connection");
        }
        // A switch under way is not known to the service yet: its answer asks again.
        if get(&self.data, "features")[id]["enabled"] == true && !self.writes.contains("features") {
            self.inputs_poll = Some(Instant::now() + Duration::from_secs(3));
            self.request(&format!("connection-{id}"), &format!("/connections?id={id}"), None)
        }
        self.redraw_menus()
    }
    pub(super) fn read_wifi(&mut self) {
        self.request("wifi", "/wifi/state", None);
        self.request("networks", "/wifi", None)
    }
    pub(super) fn wifi_power(&mut self, on: bool) {
        self.data.insert("wifi-switching".into(), json!(on));
        self.request("wifi-set", "/wifi/power", Some(json!({"on":on})));
        if !self.wait.contains("wifi-set") {
            self.data.remove("wifi-switching");
        }
        self.redraw_menus()
    }
    pub(super) fn network(&mut self, n: Value) {
        let name = strv(&n["ssid"]).to_owned();
        let password = Type(json!({"for":"wifi","ssid":n["ssid"],"security":n["security"],"group":n["group"]}));
        if !n["profile"].is_number() {
            return self.act(if n["used"] == true { Say("Connected".into()) } else if n["secure"] == true { password } else { Join(n) });
        }
        let mut items = vec![];
        if n["used"] != true {
            items.push(controls::choice("Connect", "wifi", Join(n.clone())));
            if n["secure"] == true {
                items.push(controls::choice("Type its password again", "calibration", password))
            }
        }
        items.push(controls::choice("Forget this network", "remove", Forget(n)));
        let anchor = self.option_anchor([1430., 200., 440., 60.]);
        self.context_menu = Some(controls::Context::new(&name, anchor, items))
    }
    /// `n`: a network of the list, or `{ssid, key, …}` as it was typed. The password goes to the service and stays nowhere here.
    pub(super) fn join(&mut self, n: Value) {
        if self.wait.contains("wifi-join") {
            return self.say("One moment…");
        }
        let mut body = json!({"ssid":n["ssid"]});
        for k in ["key", "security", "group", "hidden", "profile"] {
            if !n[k].is_null() {
                body[k] = n[k].clone()
            }
        }
        self.request("wifi-join", "/wifi/connect", Some(body));
        if self.wait.contains("wifi-join") {
            self.data.insert("wifi-joining".into(), n["ssid"].clone());
            self.say(&format!("Connecting to {}…", strv(&n["ssid"])))
        }
        self.redraw_menus()
    }
    /// The answers of the requests above; true when one was theirs.
    pub(super) fn system_reply(&mut self, k: &str, result: &Result<Value, String>) -> bool {
        match k {
            "wifi-set" => {
                self.data.remove("wifi-switching");
                match result {
                    Ok(v) => {
                        self.say(&match (v["enabled"] == true, strv(&v["ssid"])) {
                            (true, "") => "Wi-Fi on · not connected yet".into(),
                            (true, name) => format!("Wi-Fi on · connected to {name}"),
                            _ => "Wi-Fi off".to_owned(),
                        });
                        self.data.insert("wifi".into(), v.clone());
                        self.data.remove("networks");
                        self.read_wifi();
                        self.request("status", "/status", None)
                    }
                    Err(_) => {
                        self.refused("Wi-Fi did not switch. Try again");
                        self.read_wifi()
                    }
                }
            }
            "wifi-join" => {
                let name = self.data.remove("wifi-joining").unwrap_or_default();
                match result {
                    Ok(v) => {
                        self.say(&format!("Connected to {}", strv(&name)));
                        self.data.insert("wifi".into(), v.clone())
                    }
                    // The stand-in for this service cannot join: LG's own page can.
                    Err(e) if e.starts_with("Service unavailable (404") => {
                        self.act(LgScreen("com.palm.app.settings".into(), json!({}), "Another network needs its password, and LG’s page asks for it."));
                        None
                    }
                    Err(e) => {
                        self.say(e);
                        None
                    }
                };
                self.data.remove("networks");
                self.read_wifi();
                self.request("status", "/status", None)
            }
            "wifi-forget" => {
                self.say(if matches!(result, Ok(v) if v["ok"] == true) { "Network forgotten" } else { "The TV did not forget it" });
                self.data.remove("networks");
                self.read_wifi()
            }
            // A failed read: the panel says so instead of waiting for ever.
            "wifi" | "networks" if result.is_err() => {
                self.data.insert(k.into(), if k == "networks" { json!({"networks":[]}) } else { json!({"failed":true}) });
            }
            // Each page asks for itself: the answer for one that was left is not the next one's.
            _ if k.starts_with("connection-") => {
                let id = &k["connection-".len()..];
                if self.menus.iter().any(|m| matches!(m.kind, Options(Section::Cast(open)) if open == id)) {
                    self.data.insert("connection".into(), result.clone().unwrap_or_else(|_| json!({"id":id,"failed":true})));
                }
            }
            "pixel-set" => self.say(match result {
                Ok(v) if v["ok"] == true => "Pixel Cleaning is set",
                _ => "The TV did not start Pixel Cleaning",
            }),
            "app-remove" => {
                let gone = self.data.remove("removing").unwrap_or_default();
                if result.is_ok() {
                    // Nothing keeps a place for an app that is gone.
                    let cfg = get(&self.data, "settings");
                    let mut change = json!({});
                    for k in ["hiddenLauncherApps", "ccApps"] {
                        if list(&cfg[k]).contains(&gone["id"]) {
                            change[k] = list(&cfg[k]).iter().filter(|v| **v != gone["id"]).cloned().collect()
                        }
                    }
                    if change != json!({}) {
                        self.save_settings(change)
                    }
                }
                self.say(if result.is_ok() { "App deleted" } else { "This app could not be deleted" });
                self.request("apps", "/apps?home=1", None)
            }
            _ => return false,
        }
        self.redraw_menus();
        true
    }
    pub(super) fn delete_app(&mut self, id: String, title: String) {
        self.data.insert("removing".into(), json!({"id":id,"title":title}));
        self.show(Options(Section::Ask("remove")))
    }
}
