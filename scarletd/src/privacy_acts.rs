//! What the privacy page changes, and what is put back when the TV undoes it (the writing half of tv/privacy.js).
use super::*;
use crate::{base::{after, every, lock, now, run, spawn}, log, small, store};
use std::{os::unix::fs::{MetadataExt, OpenOptionsExt}, sync::Mutex};

const TABLE: &str = "/tmp/aurora-hosts";
const HOSTS: &str = "/etc/hosts";
const HOLDS: &str = "privacy-holds.json";
fn ok(yes: bool) -> Value {
    json!({ "ok": yes })
}
fn no(why: impl Into<String>) -> Value {
    json!({"ok":false,"error":why.into()})
}
fn set_settings(body: Value) -> Value {
    luna::call("luna://com.webos.settingsservice/setSystemSettings", body)
}

/* ---- the blocker: a table of names over /etc/hosts, in memory only ---- */
/// The lines of the TV itself, without our block.
fn foreign(text: &str) -> Vec<String> {
    let t = tables();
    let (begin, end) = (t["begin"].as_str().unwrap(), t["end"].as_str().unwrap());
    let (mut out, mut inside) = (vec![], false);
    for line in text.lines().map(str::trim) {
        if line == begin {
            inside = true
        } else if line == end {
            inside = false
        } else if !inside {
            // Version 1 wrote its block at the end of the file.
            if legacy(line) {
                break;
            }
            if !line.is_empty() {
                out.push(line.to_owned())
            }
        }
    }
    out
}
fn build(names: &BTreeSet<String>, foreign: &[String]) -> String {
    let t = tables();
    let mut lines: Vec<String> = vec![];
    if !foreign.iter().any(|l| !l.starts_with('#') && l.split_whitespace().any(|w| w == "localhost" || w.starts_with("localhost."))) {
        lines.push("127.0.0.1\tlocalhost.localdomain\tlocalhost".into());
        lines.push("::1\tlocalhost ip6-localhost ip6-loopback".into());
    }
    lines.extend_from_slice(foreign);
    if !names.is_empty() {
        lines.push(String::new());
        lines.push(t["begin"].as_str().unwrap().into());
        // Both families: without an IPv6 entry the connection would go out that way.
        for n in names {
            lines.push(format!("0.0.0.0\t{n}"));
            lines.push(format!("::\t{n}"));
        }
        lines.push(t["end"].as_str().unwrap().into());
    }
    lines.push(String::new());
    lines.join("\n")
}
/// The mount on top of /etc/hosts: whether it is ours, and whether it is shared with others.
fn top_layer() -> Option<(bool, bool)> {
    let info = fs::read_to_string("/proc/self/mountinfo").ok()?;
    let mut layers = vec![];
    let mut parents = HashSet::new();
    for line in info.lines() {
        let f: Vec<&str> = line.split(" - ").next()?.split(' ').collect();
        if f.get(4) == Some(&HOSTS) {
            layers.push((f[0], f[3].ends_with("/aurora-hosts"), f[6..].iter().any(|x| x.starts_with("shared:"))));
            parents.insert(f[1]);
        }
    }
    layers.into_iter().find(|l| !parents.contains(l.0)).map(|l| (l.1, l.2))
}
/// Where /etc/hosts is shared with others, a mount on it would reach them too.
fn alone() {
    if top_layer().is_some_and(|l| l.1) && !run("/bin/mount", &["--make-slave", HOSTS], 3000).ok {
        log!("could not keep the table to /etc/hosts alone")
    }
}
/// Held while the table is written, so nobody copies half of it into the apps' sandboxes.
static WRITING: Mutex<()> = Mutex::new(());
pub fn apply_hosts() -> Value {
    let _one = lock(&WRITING);
    let off = switched_off();
    let names = blocked_names(off);
    let text = build(&names, &foreign(&fs::read_to_string(HOSTS).unwrap_or_default()));
    // In place, not renamed over: the sandboxes of apps are bound to this very file.
    if let Err(e) = fs::write(TABLE, &text) {
        return no(format!("could not write the table: {e}"));
    }
    if !top_layer().is_some_and(|l| l.0) {
        alone();
        if !run("/bin/mount", &["--bind", TABLE, HOSTS], 3000).ok {
            return no("could not mount the table over /etc/hosts");
        }
        alone()
    }
    json!({"ok":true,"mode":if off { "off" } else { "ads" },"names":names.len(),"jails":jails(&text, !off)})
}
/// LG copies /etc/hosts into each app's sandbox: one made before our table holds LG's own.
fn jails(text: &str, active: bool) -> usize {
    type Seen = std::collections::HashMap<String, (String, f64)>;
    static LAST: Mutex<Option<(String, bool, Seen)>> = Mutex::new(None);
    let mut last = lock(&LAST);
    let mut before = match last.take() {
        Some((t, a, seen)) if t == text && a == active => seen,
        _ => Seen::new(),
    };
    let (mut seen, mut updated) = (Seen::new(), 0);
    for entry in fs::read_dir("/var/palm/jail").into_iter().flatten().flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        let file = entry.path().join("etc/hosts");
        let Ok(m) = fs::symlink_metadata(&file) else { continue };
        if !m.is_file() {
            continue;
        }
        let key = format!("{}/{}/{}/{}.{}/{}", m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime());
        if let Some(s) = before.remove(&id).filter(|s| s.0 == key && now() - s.1 < 300_000.) {
            seen.insert(id, s);
            continue;
        }
        let Ok(there) = fs::read_to_string(&file) else { continue };
        if there == text || !active && !managed(&there) {
            seen.insert(id, (key, now()));
            continue;
        }
        let next = file.with_file_name(format!("hosts.aurora-{}", std::process::id()));
        let write = || -> std::io::Result<()> {
            use std::io::Write;
            let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&next)?;
            f.write_all(text.as_bytes())?;
            f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(m.mode() & 0o777))?;
            fs::rename(&next, &file)
        };
        if write().is_ok() { updated += 1 } else { let _ = fs::remove_file(&next); }
    }
    *last = Some((text.to_owned(), active, seen));
    updated
}
fn follow_jails() {
    let sync = || {
        let _one = lock(&WRITING);
        let text = fs::read_to_string(HOSTS).unwrap_or_default();
        if !text.trim().is_empty() {
            jails(&text, managed(&text));
        }
    };
    // A new sandbox shows as a change of the folder they stand in; the rest is found every 30 s.
    spawn(move || unsafe {
        let fd = libc::inotify_init1(libc::IN_CLOEXEC);
        libc::inotify_add_watch(fd, c"/var/palm/jail".as_ptr(), libc::IN_CREATE | libc::IN_MOVED_TO | libc::IN_DELETE);
        let mut buf = [0u8; 4096];
        loop {
            let mut p = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
            if fd >= 0 && libc::poll(&mut p, 1, 30_000) > 0 {
                libc::read(fd, buf.as_mut_ptr().cast(), buf.len());
                crate::base::sleep(150)
            } else if fd < 0 {
                crate::base::sleep(30_000)
            }
            sync()
        }
    });
}
fn set_blocker(mode: &str) -> Value {
    if !matches!(mode, "ads" | "off") {
        return no("mode must be ads or off");
    }
    if !store::save_at(&store::base().join("adblock.mode"), &format!("{mode}\n")) {
        return no("the choice could not be saved");
    }
    apply_hosts()
}
fn learn_country() {
    let s = luna::settings(json!({"category":"option","keys":["smartServiceCountryCode2"]}));
    let cc = s["smartServiceCountryCode2"].as_str().unwrap_or("").to_lowercase();
    if cc.len() == 2 && cc.bytes().all(|b| b.is_ascii_lowercase()) && cc != country() {
        store::save_at(&store::base().join("country"), &cc);
        log!("country is {cc}");
        if !switched_off() {
            apply_hosts();
        }
    }
}

/* ---- LG's built-in apps, taken away with LG's own block list ---- */
/// Some versions of the app manager want to be told not to force it.
pub fn block_params(id: &str) -> Value {
    static FORCE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut p = json!({ "id": id });
    if *FORCE.get_or_init(|| fs::read_to_string("/etc/palm/schemas/sam/applicationManager.blockSystemApp.schema").is_ok_and(|t| t.contains("\"forceBlockSystemApp\""))) {
        p["forceBlockSystemApp"] = json!(false)
    }
    p
}
fn remove_app(id: &str, removed: bool) -> Value {
    let Some(known) = list(&tables()["removable"]).iter().find(|x| x["id"] == id) else {
        return json!({"ok":false,"id":id,"error":"not removable from here"});
    };
    let method = if removed { "blockSystemApp" } else { "releaseBlockSystemApp" };
    let r = luna::call_for(&format!("luna://com.webos.applicationManager/{method}"), block_params(id), 8000);
    let text = r["errorText"].as_str().unwrap_or("the TV refused");
    let done = luna::done(&r) || !removed && ["not blocked", "not exist"].iter().any(|t| text.to_lowercase().contains(t));
    let mut out = json!({"ok":done,"id":id,"title":known["title"],"removed":removed});
    if done {
        let mut mine = object("removed-apps.json");
        if removed { mine.insert(id.into(), json!(true)) } else { mine.remove(id) };
        store::save("removed-apps.json", &Value::Object(mine));
        log!("{id} {}", if removed { "removed (blocked by sam)" } else { "put back" })
    } else {
        out["error"] = json!(if text.contains("istLaunchPoint") { "LG keeps a permanent Home tile for it, so its block list will not take it (it is hidden instead)" } else { text })
    }
    out
}
fn steps(steps: Vec<Value>) -> Value {
    json!({"ok":steps.iter().all(|s| s["ok"] == true),"steps":steps})
}
fn remove_group(group: &str, removed: bool) -> Value {
    let all = removable();
    steps(list(&all).iter().filter(|x| x["group"] == group && x["present"] == true && x["removed"] != removed)
        .map(|x| remove_app(x["id"].as_str().unwrap(), removed)).collect())
}
/// LG can write its own block list again: what was taken away here goes again.
fn removed_again() {
    let _one = lock(&ONE);
    let blocked = blocked_apps();
    for id in object("removed-apps.json").keys().filter(|id| !blocked.contains(*id)) {
        log!("{id} was unblocked by the TV, removing it again");
        remove_app(id, true);
    }
}

/* ---- consents, screen recognition, ad tracking ---- */
fn setting(query: Value, key: &str) -> Value {
    luna::settings(query)[key].take()
}
fn flags() -> Value {
    setting(json!({"keys":["eulaStatus"]}), "eulaStatus")
}
struct Plan {
    flags: Value,
    docs: Value,
    changed: Vec<String>,
}
/// A consent rests on agreements. Taking it back withdraws them, and with them every other consent that rests on them.
fn plan(key: &str, yes: bool, flags: &Value, papers: &Value, groups: &Groups) -> Plan {
    let locked = |k: &str| strings(&tables()["consentLocked"]).any(|l| l == k);
    let name = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let mut accepted: HashSet<String> = list(&papers["eulaList"]).iter().filter(|e| e["accepted"] == true).map(|e| name(&e["id"])).collect();
    for d in groups.get(key).into_iter().flatten() {
        if yes {
            accepted.insert(d.clone());
        } else if !groups.iter().any(|(k, docs)| locked(k) && flags[k] == true && docs.contains(d)) {
            accepted.remove(d);
        }
    }
    let mut next = flags.clone();
    let mut changed = vec![];
    for (k, docs) in groups {
        if next[k] == true && !locked(k) && !(!docs.is_empty() && docs.iter().all(|d| accepted.contains(d))) {
            next[k] = json!(false);
            changed.push(k.clone())
        }
    }
    if next[key] != yes {
        next[key] = json!(yes);
        if !changed.iter().any(|k| k == key) {
            changed.push(key.into())
        }
    }
    let mut docs = papers.clone();
    for e in docs["eulaList"].as_array_mut().into_iter().flatten() {
        e["accepted"] = json!(accepted.contains(&name(&e["id"])))
    }
    Plan { flags: next, docs, changed }
}
fn set_consent(key: &str, yes: bool) -> Value {
    let t = tables();
    let groups = agreements();
    let has = |name: &str| strings(&t[name]).any(|k| k == key);
    if has("consentLocked") || has("consentHidden") || t["consent"].get(key).is_none() && !groups.contains_key(key) {
        return no(format!("{key} is not changeable from here"));
    }
    let now = flags();
    if !now.is_object() {
        return no("could not read the consent flags");
    }
    if now.get(key).is_none() {
        return no(format!("no such consent flag: {key}"));
    }
    let papers = setting(json!({"keys":["eulaInfoNetwork"]}), "eulaInfoNetwork");
    if !papers["eulaList"].is_array() {
        return no("could not read the agreement documents");
    }
    let p = plan(key, yes, &now, &papers, &groups);
    if p.changed.is_empty() {
        return json!({"ok":true,"key":key,"enabled":yes,"changed":false});
    }
    let w = set_settings(json!({"settings":{"eulaInfoNetwork":p.docs,"eulaStatus":p.flags}}));
    if !luna::done(&w) {
        return no(w["errorText"].as_str().unwrap_or("the TV refused the change"));
    }
    if flags()[key] != yes {
        return no("the TV accepted the change without applying it");
    }
    log!("consent {key} -> {yes}{}", if p.changed.len() > 1 { format!(" (with {} sharing the agreement)", p.changed.len() - 1) } else { String::new() });
    json!({"ok":true,"key":key,"enabled":yes,"changed":true,"alsoChanged":p.changed.len() - 1})
}
fn live_plus() -> Value {
    on(&setting(json!({"category":"option","keys":["livePlus"]}), "livePlus"))
}
/// Remembers what stays off, so it is put back when the TV switches it on again.
fn hold(id: &str, off: bool) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let mut h = object(HOLDS);
    if off { h.insert(id.into(), json!(true)) } else { h.remove(id) };
    store::save(HOLDS, &Value::Object(h));
}
fn set_recognition(yes: bool) -> Value {
    let mut done = vec![];
    if !live_plus().is_null() {
        let r = set_settings(json!({"category":"option","settings":{"livePlus":if yes { "on" } else { "off" }}}));
        done.push(json!({"step":"Live Plus","ok":luna::done(&r)}))
    }
    let now = flags();
    for key in acr_keys() {
        if now.get(key).is_some() {
            let r = set_consent(key, yes);
            done.push(json!({"step":key,"ok":r["ok"],"error":r["error"]}))
        }
    }
    hold("acr", !yes);
    let mut s = steps(done);
    if list(&s["steps"]).is_empty() {
        s["ok"] = json!(false)
    }
    s
}
fn limit() -> Value {
    on(&setting(json!({"category":"general","keys":["lmt"]}), "lmt"))
}
fn set_limit(yes: bool) -> Value {
    if limit().is_null() {
        return no("This TV has no Limit ad tracking setting");
    }
    if !luna::done(&set_settings(json!({"category":"general","settings":{"lmt":if yes { "on" } else { "off" }}}))) {
        return no("the TV would not change it");
    }
    if limit() == yes { json!({"ok":true,"limitTracking":yes}) } else { no("the setting did not take") }
}
fn reset_id() -> Value {
    if would_start("com.webos.service.admanager", &commands()) {
        return no("LG's advertising service is not running, and this would start it");
    }
    ok(luna::call("luna://com.webos.service.admanager/resetIFA", json!({}))["returnValue"] != false)
}
fn set_lg(id: &str, yes: bool) -> Value {
    let Some(row) = list(&tables()["lgRows"]).iter().find(|r| r["id"] == id) else { return no(format!("unknown setting {id}")) };
    let key = row["key"].as_str().unwrap();
    if !luna::done(&set_settings(json!({"category":row["category"],"settings":{key:row[if yes { "on" } else { "off" }]}}))) {
        return no("the TV would not change it");
    }
    hold(id, !yes);
    json!({"ok":true,"id":id,"on":yes})
}
/// One change after the other, in the order they came; the half-hourly look does not undo one that is just being made.
static ONE: Mutex<()> = Mutex::new(());
/// Some TVs switch these on again at each start or after an update.
fn held_again() {
    let _one = lock(&ONE);
    let holds = object(HOLDS);
    if holds.is_empty() {
        return;
    }
    let held = |id: &str| holds.get(id).is_some_and(|v| *v != false);
    for s in list(&lg_settings()).iter().filter(|s| s["on"] == true) {
        let id = s["id"].as_str().unwrap_or("");
        if held(id) {
            log!("putting {id} back to off");
            set_lg(id, false);
        }
    }
    if held("acr") && live_plus() == true {
        log!("Live Plus came back on: switching it off");
        set_recognition(false);
    }
}
/// Everything that watches the viewer, off. Voice, LG Channels and the store stay.
fn lockdown() -> Value {
    let mut all = vec![];
    let mut note = |name: &Value, r: &Value| all.push(json!({"step":name,"ok":r["ok"] == true,"error":r["error"]}));
    note(&json!("Ad & telemetry blocker"), &set_blocker("ads"));
    note(&json!("Screen recognition (ACR)"), &set_recognition(false));
    let rows = consent(&flags());
    for row in list(&rows["rows"]) {
        let key = row["key"].as_str().unwrap();
        if row["enabled"] == true && row["settable"] == true && !strings(&tables()["consentKeep"]).any(|k| k == key) {
            note(&row["label"], &set_consent(key, false))
        }
    }
    note(&json!("Limit ad tracking"), &set_limit(true));
    for s in list(&lg_settings()).iter().filter(|s| s["on"] == true) {
        note(&s["title"], &set_lg(s["id"].as_str().unwrap(), false))
    }
    for r in services::recommended() {
        note(&r["title"], &r)
    }
    steps(all)
}
pub fn act(b: &Value) -> Value {
    let _one = lock(&ONE);
    let (yes, id) = (b["on"] == true, b["id"].as_str().unwrap_or(""));
    match b["action"].as_str().unwrap_or("") {
        "adblock" => set_blocker(b["mode"].as_str().unwrap_or("")),
        "acr" => set_recognition(yes),
        "consent" => set_consent(b["key"].as_str().unwrap_or(""), yes),
        "limitAdTracking" => set_limit(yes),
        "resetAdId" => reset_id(),
        "lgSetting" => set_lg(id, yes),
        "service" => services::set(id, yes),
        "servicesRecommended" => steps(services::recommended()),
        "removeApp" => remove_app(id, b["removed"] != false),
        "removeGroup" => remove_group(b["group"].as_str().unwrap_or(""), b["removed"] != false),
        "lgChannels" => {
            let block = b["on"] != false;
            let mut x = object("adblock-extras.json");
            x.insert("lgChannels".into(), json!(block));
            store::save("adblock-extras.json", &Value::Object(x));
            let mut r = apply_hosts();
            r["lgChannels"] = json!(block);
            r
        }
        "lockdown" => lockdown(),
        _ => no("unknown action"),
    }
}
/// LG's ads and tips are held off from the beginning. Each is added once: showing one again later is respected.
fn seed() -> bool {
    const FIRST: [&str; 6] = ["screenSaverAd", "homePromotion", "contentRecommendation", "livePromotion", "aiNudge", "aiSettingsNudge"];
    if store::config()["blockLgPromotions"] == false {
        return false;
    }
    let done = json("privacy-defaults.json");
    let new: Vec<&str> = FIRST.into_iter().filter(|id| !strings(&done).any(|d| d == *id)).collect();
    if new.is_empty() {
        return false;
    }
    for id in &new {
        hold(id, true)
    }
    store::save("privacy-defaults.json", &json!(strings(&done).chain(new.iter().copied()).collect::<Vec<_>>()));
    log!("held off by default: {}", new.join(", "));
    true
}
pub fn start() {
    if seed() {
        after(20_000, held_again);
    }
    spawn(|| {
        log!("ad & telemetry blocker: {}", apply_hosts());
        follow_jails();
        learn_country()
    });
    let again = || {
        held_again();
        removed_again()
    };
    after(90_000, again);
    every(30 * 60_000, again)
}
/// The old DVB tuner goes with Live TV.
pub fn tuner(blocked: bool) {
    match small::block_tuner(blocked) {
        Ok(true) => log!("Live TV: legacy DVB starts blocked"),
        Ok(false) => {}
        Err(e) => log!("Live TV: {e}"),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_table_keeps_what_is_not_ours() {
        let names = BTreeSet::from(["ads.example".to_owned()]);
        let first = build(&names, &foreign("127.0.0.1 localhost\n10.0.0.2 nas\n"));
        assert_eq!(first, format!("127.0.0.1 localhost\n10.0.0.2 nas\n\n{}\n0.0.0.0\tads.example\n::\tads.example\n{}\n", tables()["begin"].as_str().unwrap(), tables()["end"].as_str().unwrap()));
        assert_eq!(build(&names, &foreign(&first)), first);
        assert_eq!(build(&BTreeSet::new(), &foreign(&first)), "127.0.0.1 localhost\n10.0.0.2 nas\n");
        assert!(managed(&first) && !managed("127.0.0.1 localhost"));
        assert!(build(&names, &[]).starts_with("127.0.0.1\tlocalhost.localdomain\tlocalhost\n::1\t"));
    }
    #[test]
    fn taking_a_consent_back_takes_what_shares_its_paper() {
        let groups = Groups::from([("customAdAllowed".into(), vec!["S_AD".into()]), ("cookiesAllowed".into(), vec!["S_AD".into(), "S_CK".into()]), ("networkAllowed".into(), vec!["S_NW".into()])]);
        let flags = json!({"customAdAllowed":true,"cookiesAllowed":true,"networkAllowed":true});
        let papers = json!({"eulaList":[{"id":"S_AD","accepted":true},{"id":"S_CK","accepted":true},{"id":"S_NW","accepted":true}]});
        let p = plan("customAdAllowed", false, &flags, &papers, &groups);
        assert_eq!(p.flags, json!({"customAdAllowed":false,"cookiesAllowed":false,"networkAllowed":true}));
        assert_eq!(p.docs["eulaList"][0]["accepted"], false);
        assert_eq!(p.docs["eulaList"][1]["accepted"], true);
        assert_eq!(p.changed.len(), 2);
        assert_eq!(plan("customAdAllowed", true, &flags, &papers, &groups).changed.len(), 0);
    }
}
