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
        return Row::new("Wi-Fi", vec![Tile::new("The TV did not answer. Try again", ReadWifi), Tile::new("LG network settings", Launch("com.palm.app.settings".into())).note("›")]);
    }
    let on = state["enabled"] == true;
    // What was asked for shows at once; the TV can take half a minute.
    let wanted = data.get("wifi-switching").and_then(Value::as_bool);
    let on = wanted.unwrap_or(on);
    let busy = state["switching"] == true || wanted.is_some();
    let mut top = Tile::new("Wi-Fi", if state.is_object() && !busy { WifiPower(!on) } else { Say("One moment…".into()) });
    // Drawn as a switch across from the title.
    (top.toggle, top.checked, top.dim) = (true, on, busy || !state.is_object());
    let mut v = vec![top];
    let here = strv(&state["ssid"]);
    if on && !busy {
        let near = list(&get(data, "networks")["networks"]);
        if !here.is_empty() && !near.iter().any(|n| n["ssid"] == here) {
            v.push(Tile::new(here, Say("Connected".into())).note("Connected ✓"))
        }
        for n in near {
            let name = strv(&n["ssid"]);
            let note = if name == here {
                "Connected ✓".into()
            } else {
                format!("{}{}", if n["secure"] == true { "Password · " } else { "" }, ["Weak", "Fair", "Good", "Strong"][n["bars"].as_u64().unwrap_or(0).min(3) as usize])
            };
            // Joining another network needs its password: LG's own page asks for it.
            let action = if name == here { Say("Connected".into()) } else { Launch("com.palm.app.settings".into()) };
            v.push(Tile::new(name, action).note(&note))
        }
        if near.is_empty() {
            v.push(Tile::new(if get(data, "networks").is_null() { "Looking for networks…" } else { "No other networks nearby" }, ReadWifi))
        }
    }
    v.push(Tile::new("LG network settings", Launch("com.palm.app.settings".into())).note("›"));
    // The focus starts on the list (Up reaches the switch): one stray OK must not cut the TV's only connection.
    let mut row = Row::new("Wi-Fi", v);
    row.at = 1;
    row
}
impl Shell {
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
            // A failed read: the panel says so instead of waiting for ever.
            "wifi" | "networks" if result.is_err() => {
                self.data.insert(k.into(), if k == "networks" { json!({"networks":[]}) } else { json!({"failed":true}) });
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
