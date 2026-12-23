//! Native privacy screens (Glasshouse, ported to aurorad's `/privacy` API in tv/privacy.js, MIT).
//! Every option of the shared screen is here: the blocker, screen recognition, ad tracking, LG ads and tips, diagnostics,
//! agreements, background services, LG extras and the switch-everything-off confirmation. A change is drawn at once and
//! confirmed by the TV's answer; the slow status read runs on the background request queue.
use super::*;

const MAX_ROWS: usize = 24;

fn state(data: &Data) -> &Value {
    get(data, "privacy")
}
fn on_off(v: bool) -> &'static str {
    if v {
        "On"
    } else {
        "Off"
    }
}
fn count(rows: &[&Value], f: impl Fn(&Value) -> bool) -> usize {
    rows.iter().filter(|r| f(r)).count()
}
fn change(body: Value) -> Action {
    PrivacyChange(body)
}
fn open(page: &'static str) -> Action {
    Show(Options(Section::Privacy(page)))
}
fn section<'a>(st: &'a Value, name: &str) -> Vec<&'a Value> {
    list(&st["lgSettings"])
        .iter()
        .filter(|r| r["section"] == name)
        .collect()
}
fn settable_flags(st: &Value) -> Vec<&Value> {
    list(&st["consent"]["rows"])
        .iter()
        .filter(|f| f["settable"] == true)
        .collect()
}
fn present<'a>(st: &'a Value, key: &str) -> Vec<&'a Value> {
    list(&st[key])
        .iter()
        .filter(|v| v["present"] == true)
        .collect()
}
fn title(page: &str) -> &'static str {
    match page {
        "promotions" => "LG ads and tips on screen",
        "uploads" => "Diagnostics & usage reports",
        "agreements" => "Agreements",
        "services" => "Background services",
        "extras" => "LG extras",
        "lockdown" => "Switch off everything that tracks you?",
        _ => "Privacy",
    }
}
/// One thing that is on or off.
fn switch(title: &str, on: bool, body: Value) -> Tile {
    let mut t = Tile::new(title, change(body)).note(on_off(on));
    (t.toggle, t.checked) = (true, on);
    t
}
/// A row of the first page, with its line and icon.
fn main_row(mut t: Tile, id: &'static str, glyph: &'static str, about: &str) -> Tile {
    (t.id, t.glyph, t.about) = (id, glyph, about.into());
    t
}
/// The rows of one privacy page, from the last `/privacy` answer.
pub(crate) fn page(data: &Data, page: &'static str) -> Row {
    let st = state(data);
    if !st.is_object() || st["failed"] == true {
        let waiting = !st.is_object();
        let title_now = match (waiting, st["busy"] == true) {
            (true, _) => "Loading…",
            (_, true) => "The TV is busy",
            _ => "The TV service did not answer",
        };
        let t = Tile::new(title_now, change(json!({"action":"refresh"}))).note(if waiting { "" } else { "Retry" });
        return Row::new(title(page), vec![t]);
    }
    let none = |mut v: Vec<Tile>, text: &str| {
        if v.is_empty() {
            v.push(Tile::new(text, ClosePanel))
        }
        v
    };
    let consent = |f: &Value| {
        let on = f["enabled"] == true;
        switch(strv(&f["label"]), on, json!({"action":"consent","key":f["key"],"on":!on}))
    };
    let v = match page {
        "promotions" | "uploads" => {
            let mut v: Vec<_> = section(st, page)
                .into_iter()
                .map(|r| {
                    let on = r["on"] == true;
                    switch(strv(&r["title"]), on, json!({"action":"lgSetting","id":r["id"],"on":!on}))
                })
                .collect();
            if page == "uploads" {
                v.extend(settable_flags(st).into_iter().filter(|f| f["group"] == "analytics").map(consent))
            }
            none(v, "This TV has none of these settings")
        }
        "agreements" => none(settable_flags(st).into_iter().take(MAX_ROWS).map(consent).collect(), "This TV did not report its agreements"),
        "services" => none(
            present(st, "services")
                .into_iter()
                .take(MAX_ROWS)
                .map(|s| {
                    let held = s["disabled"] == true;
                    switch(strv(&s["title"]), !held, json!({"action":"service","id":s["id"],"on":held}))
                })
                .collect(),
            "This TV has none of these services",
        ),
        "extras" => {
            let mut v: Vec<_> = present(st, "removable")
                .into_iter()
                .take(MAX_ROWS)
                .map(|x| {
                    let removed = x["removed"] == true;
                    switch(strv(&x["title"]), !removed, json!({"action":"removeApp","id":x["id"],"removed":!removed}))
                })
                .collect();
            let blocked = st["lgChannelsBlocked"] == true;
            v.push(switch("LG Channels servers", !blocked, json!({"action":"lgChannels","on":!blocked})));
            v
        }
        "lockdown" => vec![Tile::new("Cancel", ClosePanel), Tile::new("Switch off", change(json!({"action":"lockdown"})))],
        _ => main(st),
    };
    Row::new(title(page), v)
}
fn main(st: &Value) -> Vec<Tile> {
    let ab = &st["adblock"];
    let on = ab["mode"] != "off";
    let names = match ab["names"].as_u64() {
        Some(n) if on && n > 0 => format!("{n} servers of LG and advertisers are blocked."),
        _ => "Blocks the servers of LG and advertisers by name.".into(),
    };
    let mut v = vec![main_row(switch("Ad & telemetry blocker", on, json!({"action":"adblock","mode":if on { "off" } else { "ads" }})), "blocker", "lock", &names)];
    let acr = &st["acr"];
    let mut t = switch("Screen recognition", acr["on"] == true, json!({"action":"acr","on":acr["on"] != true}));
    if acr["on"].is_null() {
        (t.toggle, t.note) = (false, "…".into())
    }
    v.push(main_row(t, "acr", "picture", if acr["on"] == true && acr["running"] == true { "LG looks at the picture now (ACR)." } else { "LG’s service that looks at the picture (ACR)." }));
    let lmt = &st["limitTracking"];
    let mut t = switch("Limit ad tracking", *lmt == true, json!({"action":"limitAdTracking","on":*lmt != true}));
    if !lmt.is_boolean() {
        t = Tile::new("Limit ad tracking", Say("This TV has no such setting".into())).note("Not on this TV");
        t.dim = true
    }
    v.push(main_row(t, "tracking", "user", "Asks apps not to follow you."));
    let of = |on: usize, total: usize| if total == 0 { "None".to_owned() } else { format!("{on} of {total} on") };
    let (promos, ups, flags) = (section(st, "promotions"), section(st, "uploads"), settable_flags(st));
    let (services, extras) = (present(st, "services"), present(st, "removable"));
    let on = |r: &Value| r["on"] == true;
    for (name, sub, note, id, glyph, about) in [
        ("LG ads and tips on screen", "promotions", of(count(&promos, on), promos.len()), "promotions", "image", "Off hides them."),
        ("Diagnostics & usage reports", "uploads", of(count(&ups, on), ups.len()), "uploads", "media-info", "What the TV sends to LG."),
        ("Agreements", "agreements", of(count(&flags, |f| f["enabled"] == true), flags.len()), "agreements", "media-check", "What was agreed to when the TV was set up."),
        ("Background services", "services", of(count(&services, |s| s["disabled"] != true), services.len()), "services", "webos", "LG’s services that run unseen."),
        ("LG extras", "extras", of(count(&extras, |x| x["removed"] != true), extras.len()), "extras", "apps", "LG’s own apps; off removes one, and it can come back."),
    ] {
        v.push(main_row(Tile::new(name, open(sub)).note(&note), id, glyph, about))
    }
    v.push(main_row(Tile::new("Switch off all tracking", open("lockdown")).note("›"), "lockdown", "screenOff", "Everything on this page at once. Asks first."));
    v
}

/// The note under each privacy page.
pub(crate) fn help(data: &Data, page: &str) -> String {
    let st = state(data);
    if !st.is_object() || st["failed"] == true {
        return String::new();
    }
    match page {
        "promotions" if !section(st, page).is_empty() => {
            "Off means LG stops asking the TV to show it."
        }
        "uploads" => "Some TVs switch the upload settings back on at each start. Your choice is kept.",
        "agreements" if settable_flags(st).len() > MAX_ROWS => {
            return format!("{} more: run privacyctl.sh status over ssh.", settable_flags(st).len() - MAX_ROWS)
        }
        "agreements" if st["consent"]["available"] == true => {
            "Switching one off can switch others off that rest on the same agreement."
        }
        "services" if !present(st, "services").is_empty() => {
            "Nothing is deleted. A service that is off stays off after a restart."
        }
        "extras" => "Off removes an app with LG’s own block list, also after a restart; on brings it back. Setup, Settings and inputs are never offered.",
        "lockdown" => "Turns the blocker on and switches off screen recognition, personalised ads, ad tracking, LG ads, diagnostics uploads and the telemetry services. Voice and the Content Store are left alone. It changes LG’s agreement records on this TV.",
        "main" => "HDMI is never touched. Ad blocking works on names, so apps and LG’s Content Store keep working.",
        _ => "",
    }
    .into()
}
/// The change a privacy action makes, drawn before the TV answers. Returns false when nothing could be predicted.
fn predict(st: &mut Value, b: &Value) -> bool {
    let flip = |rows: &mut Value, field: &str, id_field: &str, id: &Value, value: Value| {
        if let Some(r) = rows
            .as_array_mut()
            .and_then(|a| a.iter_mut().find(|r| &r[id_field] == id))
        {
            r[field] = value;
            true
        } else {
            false
        }
    };
    match strv(&b["action"]) {
        "adblock" => {
            st["adblock"]["mode"] = b["mode"].clone();
            true
        }
        "acr" => {
            st["acr"]["on"] = b["on"].clone();
            st["acr"]["running"] = json!(false);
            true
        }
        "limitAdTracking" => {
            st["limitTracking"] = b["on"].clone();
            true
        }
        "lgSetting" => flip(&mut st["lgSettings"], "on", "id", &b["id"], b["on"].clone()),
        "consent" => flip(
            &mut st["consent"]["rows"],
            "enabled",
            "key",
            &b["key"],
            b["on"].clone(),
        ),
        "service" => flip(
            &mut st["services"],
            "disabled",
            "id",
            &b["id"],
            json!(b["on"] != true),
        ),
        "removeApp" => flip(
            &mut st["removable"],
            "removed",
            "id",
            &b["id"],
            b["removed"].clone(),
        ),
        "lgChannels" => {
            st["lgChannelsBlocked"] = b["on"].clone();
            true
        }
        "lockdown" => {
            st["adblock"]["mode"] = json!("ads");
            st["acr"]["on"] = json!(false);
            st["acr"]["running"] = json!(false);
            if st["limitTracking"].is_boolean() {
                st["limitTracking"] = json!(true)
            }
            for r in st["lgSettings"].as_array_mut().into_iter().flatten() {
                r["on"] = json!(false)
            }
            for f in st["consent"]["rows"].as_array_mut().into_iter().flatten() {
                if f["settable"] == true && !matches!(f["key"].as_str(), Some("voiceAllowed" | "voice2Allowed")) {
                    f["enabled"] = json!(false)
                }
            }
            for s in st["services"].as_array_mut().into_iter().flatten() {
                if s["present"] == true && s["recommended"] == true {
                    s["disabled"] = json!(true)
                }
            }
            true
        }
        _ => false,
    }
}

impl Shell {
    /// Asks the TV for the privacy status (on opening a privacy page, after a change, on Retry).
    pub(super) fn privacy_status(&mut self) {
        if !self.wait.contains("privacy") {
            if self.data.get("privacy").is_some_and(|st| st["failed"] == true) {
                self.data.remove("privacy");
                for m in &mut self.menus {
                    m.refresh(&self.data)
                }
            }
            self.request("privacy", "/privacy", None)
        }
    }
    pub(super) fn privacy(&mut self, body: Value) {
        match strv(&body["action"]) {
            "refresh" => return self.privacy_status(),
            _ => {}
        }
        if !state(&self.data).is_object() || state(&self.data)["failed"] == true {
            return self.privacy_status();
        }
        let lockdown = body["action"] == "lockdown";
        if let Some(st) = self.data.get_mut("privacy") {
            if predict(st, &body) {
                for m in &mut self.menus {
                    m.refresh(&self.data)
                }
            }
        }
        if lockdown {
            // Back to the main privacy page; the counts change when the TV answers.
            while self
                .menus
                .last()
                .is_some_and(|m| m.kind == Options(Section::Privacy("lockdown")))
            {
                self.back()
            }
            self.say("Switching off everything that tracks you…");
        }
        // The TV makes one change at a time: later presses are drawn now and sent in order.
        if self.wait.contains("privacy-act") {
            match self.data.get_mut("privacy-queue") {
                Some(Value::Array(q)) => q.push(body),
                _ => {
                    self.data.insert("privacy-queue".into(), json!([body]));
                }
            }
            return;
        }
        self.data.insert("privacy-last".into(), body.clone());
        self.request("privacy-act", "/privacy", Some(body));
    }
    /// The TV's answer to a change: say what happened, then read the real state again.
    pub(super) fn privacy_reply(&mut self, result: Result<Value, String>) {
        match result {
            Ok(r) => {
                let last = get(&self.data, "privacy-last");
                if last["action"] == "service" && r["ok"] == true && last["on"] == true {
                    self.say(&format!("{} allowed (starts again at the next boot)", strv(&r["title"])));
                }
                let steps = list(&r["steps"]);
                if !steps.is_empty() {
                    let bad = steps.iter().filter(|s| s["ok"] != true).count();
                    self.say(&if bad == 0 {
                        format!("{} changes made", steps.len())
                    } else {
                        format!("{} changes, {bad} could not be made", steps.len())
                    });
                } else if r["error"].is_string() {
                    self.say(strv(&r["error"]));
                }
            }
            Err(e) => {
                let text = if e.ends_with("/28)") {
                    "The TV is busy. Try again in a moment.".to_string()
                } else if let Some(code) = e.strip_prefix("Service unavailable (").and_then(|s| s.split('/').next()) {
                    format!("The TV could not make this change ({code})")
                } else {
                    e
                };
                self.say(&text)
            }
        }
        if let Some(next) = self
            .data
            .get_mut("privacy-queue")
            .and_then(|q| q.as_array_mut())
            .filter(|q| !q.is_empty())
            .map(|q| q.remove(0))
        {
            self.data.insert("privacy-last".into(), next.clone());
            return self.request("privacy-act", "/privacy", Some(next));
        }
        self.privacy_status();
    }
}
