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
        "agreements" => "Agreements LG tracks you with",
        "services" => "Background services",
        "extras" => "Remove LG extras",
        "lockdown" => "Switch off everything that tracks you?",
        _ => "Privacy & ads",
    }
}
/// The rows of one privacy page, from the last `/privacy` answer.
pub(crate) fn page(data: &Data, page: &'static str) -> Row {
    let st = state(data);
    let mut v = Vec::new();
    if !st.is_object() || st["failed"] == true {
        let waiting = !st.is_object();
        v.push(
            Tile::new(
                if waiting {
                    "Loading…"
                } else if st["busy"] == true {
                    "The TV is busy"
                } else {
                    "Privacy needs the Aurora backend"
                },
                change(json!({"action":"refresh"})),
            )
            .note(if waiting { "" } else { "Retry" }),
        );
        return Row::new(title(page), v);
    }
    match page {
        "promotions" | "uploads" => {
            let allowed = if page == "uploads" { "Allowed" } else { "Showing" };
            let blocked = if page == "uploads" { "Blocked" } else { "Hidden" };
            for r in section(st, page) {
                let on = r["on"] == true;
                v.push(
                    Tile::new(
                        strv(&r["title"]),
                        change(json!({"action":"lgSetting","id":r["id"],"on":!on})),
                    )
                    .note(if on { allowed } else { blocked }),
                );
            }
            if page == "uploads" {
                for f in settable_flags(st)
                    .into_iter()
                    .filter(|f| f["group"] == "analytics")
                {
                    let on = f["enabled"] == true;
                    v.push(
                        Tile::new(
                            strv(&f["label"]),
                            change(json!({"action":"consent","key":f["key"],"on":!on})),
                        )
                        .note(if on { "Allowed" } else { "Blocked" }),
                    );
                }
            }
            if v.is_empty() {
                v.push(Tile::new("This TV has none of these settings", ClosePanel));
            }
        }
        "agreements" => {
            for f in settable_flags(st).into_iter().take(MAX_ROWS) {
                let on = f["enabled"] == true;
                v.push(
                    Tile::new(
                        strv(&f["label"]),
                        change(json!({"action":"consent","key":f["key"],"on":!on})),
                    )
                    .note(if on { "Allowed" } else { "Off" }),
                );
            }
            if v.is_empty() {
                v.push(Tile::new("This TV did not report its agreements", ClosePanel));
            }
        }
        "services" => {
            for s in present(st, "services").into_iter().take(MAX_ROWS) {
                let held = s["disabled"] == true;
                v.push(
                    Tile::new(
                        strv(&s["title"]),
                        change(json!({"action":"service","id":s["id"],"on":held})),
                    )
                    .note(if held {
                        "Held down"
                    } else if s["running"] == true {
                        "Running"
                    } else {
                        "Allowed"
                    }),
                );
            }
            if v.is_empty() {
                v.push(Tile::new("This TV has none of these services", ClosePanel));
            }
        }
        "extras" => {
            for x in present(st, "removable").into_iter().take(MAX_ROWS) {
                let removed = x["removed"] == true;
                v.push(
                    Tile::new(
                        strv(&x["title"]),
                        change(json!({"action":"removeApp","id":x["id"],"removed":!removed})),
                    )
                    .note(if removed { "Removed" } else { "Installed" }),
                );
            }
            let blocked = st["lgChannelsBlocked"] == true;
            v.push(
                Tile::new(
                    "LG Channels servers",
                    change(json!({"action":"lgChannels","on":!blocked})),
                )
                .note(if blocked { "Blocked" } else { "Allowed" }),
            );
        }
        "lockdown" => {
            v.push(Tile::new("Cancel", ClosePanel));
            v.push(Tile::new("Switch off", change(json!({"action":"lockdown"}))));
        }
        _ => {
            let ab = &st["adblock"];
            let blocker_on = ab["mode"] != "off";
            v.push(
                Tile::new(
                    "Ad & telemetry blocker",
                    change(json!({"action":"adblock","mode":if blocker_on {"off"} else {"ads"}})),
                )
                .note(&match (blocker_on, ab["names"].as_u64().unwrap_or(0)) {
                    (false, _) => "Off".into(),
                    (true, 0) => "On".into(),
                    (true, n) => format!("On · {n} servers"),
                }),
            );
            let acr = &st["acr"];
            let acr_on = acr["on"] == true;
            v.push(
                Tile::new(
                    "Screen recognition (ACR)",
                    change(json!({"action":"acr","on":!acr_on})),
                )
                .note(if acr["on"].is_null() {
                    "…"
                } else if acr_on && acr["running"] == true {
                    "On · running"
                } else {
                    on_off(acr_on)
                }),
            );
            let lmt = &st["limitTracking"];
            v.push(
                Tile::new(
                    "Limit ad tracking",
                    if lmt.is_boolean() {
                        change(json!({"action":"limitAdTracking","on":lmt != true}))
                    } else {
                        Say("This TV has no such setting".into())
                    },
                )
                .note(if lmt.is_boolean() {
                    on_off(lmt == true)
                } else {
                    "Not on this TV"
                }),
            );
            let promos = section(st, "promotions");
            let ups = section(st, "uploads");
            let flags = settable_flags(st);
            let svc = present(st, "services");
            let extras = present(st, "removable");
            let of = |n: usize, total: usize, what: &str| {
                if total == 0 {
                    "n/a".to_string()
                } else {
                    format!("{n} of {total} {what}")
                }
            };
            v.push(
                Tile::new("LG ads and tips on screen", open("promotions")).note(&of(
                    count(&promos, |r| r["on"] == true),
                    promos.len(),
                    "showing",
                )),
            );
            v.push(
                Tile::new("Diagnostics & usage reports", open("uploads")).note(&of(
                    count(&ups, |r| r["on"] == true),
                    ups.len(),
                    "allowed",
                )),
            );
            v.push(Tile::new("Agreements", open("agreements")).note(&of(
                count(&flags, |f| f["enabled"] == true),
                flags.len(),
                "allowed",
            )));
            v.push(
                Tile::new("Background services", open("services")).note(&of(
                    count(&svc, |s| s["disabled"] == true),
                    svc.len(),
                    "held down",
                )),
            );
            v.push(Tile::new("Remove LG extras", open("extras")).note(&if extras.is_empty() {
                "›".to_string()
            } else {
                of(count(&extras, |x| x["removed"] == true), extras.len(), "removed")
            }));
            v.push(Tile::new("Switch off everything that tracks me", open("lockdown")).note("›"));
        }
    }
    Row::new(title(page), v)
}

/// Aurora's help note under each privacy page.
pub(crate) fn help(data: &Data, page: &str) -> String {
    let st = state(data);
    if !st.is_object() || st["failed"] == true {
        return String::new();
    }
    match page {
        "promotions" if !section(st, page).is_empty() => {
            "OK hides or shows each one. Hidden means LG stops asking the TV to show it."
        }
        "uploads" => "Some TVs switch the upload settings back on at each start. Aurora keeps your choice.",
        "agreements" if settable_flags(st).len() > MAX_ROWS => {
            return format!("{} more: run privacyctl.sh status over ssh.", settable_flags(st).len() - MAX_ROWS)
        }
        "agreements" if st["consent"]["available"] == true => {
            "Switching one off can switch others off that rest on the same agreement."
        }
        "services" if !present(st, "services").is_empty() => {
            "Nothing is deleted. Held-down services stay off after a reboot until you allow them."
        }
        "extras" => "Removed with LG’s own block list: reversible here, and kept after a reboot. Setup, Settings and inputs are never offered.",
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
