//! Names typed on Scarlet's own keyboard: profiles, picture presets and the weather place. `keyboard-for` says what the
//! text is for and `name-draft` holds it, so the search text is never touched.
use super::*;

pub(super) fn stamp() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
/// Aurora's titles and lengths (features.js askText).
pub(super) fn title(purpose: &Value) -> &'static str {
    match strv(&purpose["for"]) {
        "profile" if purpose["id"].is_null() => "New profile name",
        "profile" => "Profile name",
        "weather" => "Weather location: city",
        "pc" => "Search the PC",
        "wifi" => "Password",
        "wifi-name" => "Name of the network",
        "address" => "IP address",
        _ => "Preset name",
    }
}
/// Typed letter by letter as it is on the keys, with symbols: a password or the name of a network.
pub(super) fn exact(purpose: &Value) -> bool {
    matches!(strv(&purpose["for"]), "wifi" | "wifi-name")
}
pub(super) fn limit(purpose: &Value) -> usize {
    match strv(&purpose["for"]) {
        "profile" => 16,
        "weather" => 28,
        "wifi" => 63,
        "wifi-name" => 32,
        "address" => 15,
        _ => 48,
    }
}
/// A name starts each word with a capital, and Caps (Aurora 2.5.3) keeps them on. The keys show the case they type.
pub(super) fn capital(draft: &str, caps: bool) -> bool {
    caps || draft.is_empty() || draft.ends_with(' ')
}
pub(super) fn push(draft: &mut String, key: &str, caps: bool) {
    if capital(draft, caps) {
        draft.push_str(key)
    } else {
        draft.push_str(&key.to_lowercase())
    }
}
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
impl Shell {
    /// The keyboard has gone, however that was: nothing of what was typed stays, and bugs may be recorded again.
    pub(super) fn typed_away(&mut self) {
        if self.data.contains_key("keyboard-for") && !self.menus.iter().any(|m| m.kind == Keyboard) {
            self.data.remove("name-draft");
            let was = self.data.remove("keyboard-for").unwrap_or_default();
            self.secret(&was, false)
        }
    }
    /// The service is told while a password is typed: no bug is recorded then, and the presses of that time are never part of one.
    fn secret(&mut self, purpose: &Value, on: bool) {
        if purpose["for"] == "wifi" {
            self.request(if on { "secret" } else { "secret-over" }, "/bugs", Some(json!({"secret":on})))
        }
    }
    pub(super) fn type_name(&mut self, mut purpose: Value) {
        match strv(&purpose["for"]) {
            "profile" if purpose["id"].is_null() => {
                let p = customize::profiles(get(&self.data, "settings"));
                if list(&p["list"]).len() >= profiles::MAX {
                    return self.say("Six profiles at most");
                }
            }
            "preset" if purpose["id"].is_null() => {
                if crate::picture::all(&self.data).len() >= 40 {
                    return self.say("Remove a preset before adding another.");
                }
                let pic = get(&self.data, "picture");
                let mode = strv(&pic["pictureMode"]);
                if mode.is_empty() || !pic["backlight"].is_number() {
                    return self.say("Waiting for the TV…");
                }
                let name = customize::spec()["modes"][mode].as_str().unwrap_or(mode);
                purpose = json!({"for":"preset","mode":mode,"backlight":pic["backlight"],"draft":name});
            }
            _ => {}
        }
        let draft = purpose["draft"].take();
        self.data
            .insert("name-draft".into(), json!(draft.as_str().unwrap_or("")));
        // A search keyboard left open must not take over the name.
        self.menus.retain(|m| m.kind != Keyboard);
        self.secret(&purpose, true);
        self.data.insert("keyboard-next".into(), purpose);
        self.show(Keyboard)
    }
    pub(super) fn typed(&mut self) {
        let purpose = get(&self.data, "keyboard-for").clone();
        let typed = strv(get(&self.data, "name-draft"));
        // A space at the end can belong to a password.
        let name = if exact(&purpose) { typed } else { typed.trim() }.to_owned();
        let kind = strv(&purpose["for"]);
        // A hidden network can be an open one.
        let open = kind == "wifi" && purpose["hidden"] == true && name.is_empty();
        if name.is_empty() && !open {
            return self.say(if kind == "wifi" { "Type the password first" } else if kind == "address" { "Type an address first" } else { "Type a name first" });
        }
        if kind == "wifi" && !open && purpose["security"] != "wep" && name.len() < 8 {
            return self.say("A password has 8 characters or more");
        }
        if kind == "address" && name.parse::<std::net::Ipv4Addr>().is_err() {
            return self.say("An address is four numbers from 0 to 255, with dots between");
        }
        self.data.remove("keyboard-for");
        self.data.remove("name-draft");
        self.secret(&purpose, false);
        self.back();
        let id = purpose["id"].as_str();
        match strv(&purpose["for"]) {
            "profile" => self.profile_named(id, name),
            "pc" => self.search_pc(name),
            "wifi" => {
                let mut n = purpose.clone();
                if !open {
                    n["key"] = json!(name)
                }
                self.join(n)
            }
            "wifi-name" => self.type_name(json!({"for":"wifi","ssid":name,"hidden":true})),
            "address" => {
                self.say("Trying the address…");
                self.request("address-set", "/wifi/address", Some(json!({"fixed":true,"ip":name})))
            }
            "weather" => {
                // Typed again before the first answer: the last one wins.
                self.wait.remove("place");
                self.say(&format!("Looking for {name}…"));
                self.request(
                    "place",
                    &format!(
                        "https://geocoding-api.open-meteo.com/v1/search?count=1&language=en&format=json&name={}",
                        encode(&name)
                    ),
                    None,
                )
            }
            _ => {
                let mut presets = crate::picture::all(&self.data);
                if let Some(id) = id {
                    for p in &mut presets {
                        if p["id"] == id {
                            p["name"] = json!(name)
                        }
                    }
                } else {
                    presets.push(json!({"id":format!("p{}", stamp()),"name":name,"mode":purpose["mode"],"backlight":purpose["backlight"]}))
                }
                self.save_settings(json!({ "picturePresets": presets }))
            }
        }
    }
    pub(super) fn place(&mut self, result: Result<Value, String>) {
        let Ok(found) = result else {
            return self.say("Could not look up the place (no internet?)");
        };
        let p = &found["results"][0];
        let (Some(lat), Some(lon)) = (p["latitude"].as_f64(), p["longitude"].as_f64()) else {
            return self.say("No place with that name");
        };
        let round = |v: f64| (v * 10000.).round() / 10000.;
        let mut text = format!("Weather: {}", strv(&p["name"]));
        if let Some(country) = p["country"].as_str() {
            text += &format!(", {country}")
        }
        if self.starting() {
            return self.say(STARTING);
        }
        self.save_settings(
            json!({"weather":{"city":p["name"],"lat":round(lat),"lon":round(lon)}}),
        );
        self.update_clock(true);
        self.say(&text)
    }
}
