//! The viewer's Plex library for Scarlet's PC page (tv/plex.js): sign-in by code, the server, libraries, search and posters. Films play in
//! the PC player, which signs in by itself. The token stays in plex.json, which only this service reads.
use crate::{base::{after, lock, now, random, sha1, sleep, spawn, unix_ms}, http::encode, lan, log, net::{self, Ask, Url}, settings::re, store::{self, list}, text::bare};
use serde_json::{json, Map, Value};
use std::{collections::{HashMap, HashSet}, fs, net::Ipv4Addr, path::PathBuf, sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, mpsc, Arc, Condvar, Mutex}, time::Duration};

const PLEX: &str = "https://plex.tv";
const CLIENTS: &str = "https://clients.plex.tv";
const DISCOVER: &str = "https://discover.provider.plex.tv";
#[derive(Debug, Clone, PartialEq)]
pub struct Wrong {
    /// The answer's status, 0 when there was none.
    pub status: u16,
    pub why: String,
}
fn wrong(status: u16, why: &str) -> Wrong {
    Wrong { status, why: why.into() }
}
type Said<T> = Result<T, Wrong>;
const UNLINKED: &str = "not linked";
const CHANGED: &str = "Plex account changed";

/* ---- names of files: "quiet.valley.s05e01.1080p.web.h264" is Quiet Valley, season 5, episode 1 ---- */
#[derive(Clone, Debug, PartialEq, Default)]
struct Name {
    name: String,
    year: Option<i64>,
    season: Option<i64>,
    episode: Option<i64>,
    tv: bool,
}
fn tidy(t: &str) -> String {
    let t = t.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '(')).trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–')).trim();
    if t != t.to_lowercase() {
        return t.into();
    }
    let mut start = true;
    t.chars().map(|c| {
        let up = std::mem::replace(&mut start, c.is_whitespace());
        if up && c.is_ascii() { c.to_ascii_uppercase() } else { c }
    }).collect()
}
fn parse_name(raw: &str) -> Option<Name> {
    if raw.is_empty() {
        return None;
    }
    let s = re!(r"(?i)\.(mkv|mp4|m4v|avi|mov|ts|webm)$").replace(raw, "");
    let s = re!(r"\[[^\]]*\]|\{[^}]*\}").replace_all(&s, " ");
    let s = re!(r"[\s._]+").replace_all(&s, " ").trim().to_owned();
    let num = |m: &regex_lite::Captures, i: usize| m.get(i).and_then(|x| x.as_str().parse().ok());
    // A year between a show's name and the episode is kept apart from the name.
    let show = |t: &str, season, episode| {
        let (name, year) = match re!(r"^(.+?)[\s(]+((?:19|20)\d{2})\)?$").captures(t.trim()) {
            Some(y) => (tidy(&y[1]), y[2].parse().ok()),
            None => (tidy(t), None),
        };
        Some(Name { name, year, season, episode, tv: true })
    };
    let named = |m: &regex_lite::Captures| !m[1].trim().is_empty();
    let episode = re!(r"(?i)^(.*?)[\s(-]*\bS(\d{1,2})\s?E(\d{1,3})\b").captures(&s).or_else(|| re!(r"^(.*?)[\s(-]*\b(\d{1,2})[xX](\d{2,3})\b").captures(&s));
    if let Some(m) = episode.filter(named) {
        return show(&m[1], num(&m, 2), num(&m, 3));
    }
    if let Some(m) = re!(r"(?i)^(.*?)[\s(-]*\bseason\s?(\d{1,2})\b").captures(&s).filter(named) {
        return show(&m[1], num(&m, 2), None);
    }
    if let Some(m) = re!(r"^(.+?)[\s(\[]+((?:19|20)\d{2})(?:[\s)\]]|$)").captures(&s).filter(named) {
        return Some(Name { name: tidy(&m[1]), year: num(&m, 2), ..Name::default() });
    }
    let quality = re!(r"(?i)\b(2160p|1080p|720p|576p|480p|4k|uhd|hdr10?|dv|web[ -]?dl|web[ -]?rip|web|hdtv|bluray|blu[ -]?ray|brrip|bdrip|dvdrip|remux|x26[45]|h ?26[45]|hevc|avc|aac\d?|ddp?\d?|atmos|proper|repack|extended|unrated|imax|10bit)\b");
    let end = quality.find(&s).map_or(s.len(), |m| if m.start() > 0 { m.start() } else { s.len() });
    Some(Name { name: tidy(&s[..end]), ..Name::default() })
}
/// "Harbor: Seven Lights" and "Harbor Seven Lights" are the same key.
fn norm(t: &str) -> String {
    let t: String = t.chars().map(bare).collect::<String>().to_lowercase().replace('&', "and");
    let t = t.strip_prefix("the").filter(|r| r.starts_with(char::is_whitespace)).map_or(t.as_str(), str::trim_start);
    t.chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}
/// "Lanterns (US)" also answers to "lanterns".
fn keys_for(title: &str) -> Vec<String> {
    let bare = re!(r"\s*\((?:\d{4}|[A-Za-z]{2,3})\)\s*$").replace(title, "");
    let mut all = vec![norm(title)];
    if bare != title {
        all.push(norm(&bare))
    }
    all.retain(|k| !k.is_empty());
    all
}

/* ---- the account and its server ---- */
const FILE: &str = "plex.json";
#[derive(Default)]
struct Account {
    st: Map<String, Value>,
    /// Counts up with each sign-in or sign-out: what was asked for before belongs to somebody else.
    turn: u64,
    pin: Option<(Value, String, i64)>,
    links: u64,
    recover: i64,
}
static ACCOUNT: Mutex<Option<Account>> = Mutex::new(None);
fn account<T>(f: impl FnOnce(&mut Account) -> T) -> T {
    let mut a = lock(&ACCOUNT);
    f(a.get_or_insert_with(|| {
        let mut st = store::object(FILE);
        if !st.get("clientId").is_some_and(Value::is_string) {
            st.insert("clientId".into(), json!(format!("aurora-{}", random(12))));
            store::save(FILE, &Value::Object(st.clone()));
        }
        Account { st, ..Account::default() }
    }))
}
fn token() -> Option<String> {
    account(|a| a.st.get("token").and_then(Value::as_str).filter(|t| !t.is_empty()).map(str::to_owned))
}
fn server_now() -> Value {
    account(|a| a.st.get("server").cloned().unwrap_or_default())
}
/// The server's address at home, for the route and the wake-up.
pub fn lan_address() -> String {
    server_now()["lan"].as_str().unwrap_or("").to_owned()
}
fn turn() -> u64 {
    account(|a| a.turn)
}
#[derive(Clone, Copy)]
struct How {
    method: &'static str,
    ms: u64,
}
const GET: How = How { method: "GET", ms: 20_000 };
fn ask(url: &str, token: Option<&str>, how: How) -> Said<Vec<u8>> {
    let id = account(|a| a.st["clientId"].as_str().unwrap_or("").to_owned());
    let mut headers = vec![("Accept", "application/json".to_owned()), ("X-Plex-Product", "Aurora".into()), ("X-Plex-Version", env!("CARGO_PKG_VERSION").into()),
        ("X-Plex-Client-Identifier", id), ("X-Plex-Platform", "webOS".into()), ("X-Plex-Device", "LG TV".into()), ("X-Plex-Device-Name", "Aurora (LG TV)".into())];
    if let Some(t) = token {
        headers.push(("X-Plex-Token", t.into()))
    }
    let url = Url::parse(url).ok_or_else(|| wrong(0, "bad address"))?;
    let home = url.clone();
    let mut a = Ask { method: how.method, headers, ms: how.ms, hops: 0, limit: 48 << 20, ..Ask::get(url) };
    for _ in 0..4 {
        let next = Ask { method: a.method, url: a.url.clone(), headers: a.headers.clone(), body: None, ..Ask { ms: a.ms, limit: a.limit, ..Ask::get(a.url.clone()) } };
        let r = net::fetch(next).map_err(|e| wrong(0, &e))?;
        if matches!(r.status, 301 | 302 | 303 | 307 | 308) {
            // Only within the same server: the token goes along.
            let to = r.headers.iter().find(|h| h.0 == "location").and_then(|h| a.url.join(&h.1)).filter(|u| u.origin() == home.origin());
            if let Some(u) = to {
                a.url = u;
                continue;
            }
        }
        return if (200..300).contains(&r.status) { Ok(r.body) } else { Err(wrong(r.status, &format!("HTTP {}", r.status))) };
    }
    Err(wrong(0, "too many redirects"))
}
fn read(bytes: Vec<u8>) -> Said<Value> {
    if bytes.is_empty() { Ok(json!({})) } else { serde_json::from_slice(&bytes).map_err(|_| wrong(0, "Unexpected answer")) }
}
#[derive(Clone, Debug, PartialEq)]
struct Route {
    uri: String,
    rank: u8,
    local: bool,
    relay: bool,
}
impl Route {
    fn json(&self) -> Value {
        json!({"uri":self.uri,"rank":self.rank,"local":self.local,"relay":self.relay})
    }
    fn from(v: &Value) -> Option<Self> {
        Some(Self { uri: v["uri"].as_str()?.into(), rank: v["rank"].as_u64()? as u8, local: v["local"] == true, relay: v["relay"] == true })
    }
}
/// Every address of a server: at home as plex.direct and as a plain one (a router can block those names), over the internet, over Plex's relay.
fn routes(resource: &Value) -> (Vec<Route>, String) {
    let (mut all, mut lan) = (Vec::<Route>::new(), String::new());
    let mut add = |raw: &str, rank, local, relay| {
        let Some(u) = Url::parse(raw).filter(|u| !u.login && !u.path.contains('?')) else { return };
        let uri = u.text().trim_end_matches('/').to_owned();
        match all.iter_mut().find(|r| r.uri == uri) {
            Some(r) if r.rank > rank => *r = Route { uri, rank, local, relay },
            Some(_) => {}
            None => all.push(Route { uri, rank, local, relay }),
        }
    };
    for c in list(&resource["connections"]) {
        let (local, relay) = (c["local"] == true, c["relay"] == true);
        add(c["uri"].as_str().unwrap_or(""), if relay { 3 } else if local { 0 } else { 2 }, local, relay);
        if let Some(ip) = c["address"].as_str().filter(|a| local && a.parse::<Ipv4Addr>().is_ok()) {
            if lan.is_empty() {
                lan = ip.into()
            }
            add(&format!("http://{ip}:{}", c["port"].as_u64().unwrap_or(32400)), 1, true, false)
        }
    }
    (all, lan)
}
/// Asks all at once. The best one that answers within 5 s wins.
fn probe(routes: Vec<Route>, token: &str, id: &str) -> Option<Route> {
    let (tx, rx) = mpsc::channel();
    let mut left = routes.len();
    for r in routes {
        let (tx, token, id) = (tx.clone(), token.to_owned(), id.to_owned());
        spawn(move || {
            let v = ask(&format!("{}/identity", r.uri), Some(&token), How { method: "GET", ms: 4500 }).and_then(read);
            let there = v.is_ok_and(|v| {
                let said = v["MediaContainer"]["machineIdentifier"].as_str().or(v["machineIdentifier"].as_str()).unwrap_or("");
                said.is_empty() || id.is_empty() || said == id
            });
            let _ = tx.send(there.then_some(r));
        })
    }
    let end = now() + 5000.;
    let mut best: Option<Route> = None;
    while left > 0 {
        let Ok(r) = rx.recv_timeout(Duration::from_millis((end - now()).max(0.) as u64)) else { break };
        left -= 1;
        if let Some(r) = r.filter(|r| best.as_ref().is_none_or(|b| r.rank < b.rank)) {
            best = Some(r)
        }
        if best.as_ref().is_some_and(|b| b.rank == 0) {
            break;
        }
    }
    best
}
fn no_way(e: &Wrong) -> bool {
    e.status == 0 && e.why != CHANGED && e.why != UNLINKED && e.why != "Unexpected answer"
}
fn find(token: &str, before: &Value, failed: Option<(&Value, &Wrong)>) -> Said<Value> {
    if let Some((f, _)) = failed.filter(|f| no_way(f.1)) {
        let mut ways: Vec<Route> = list(&f["candidates"]).iter().filter_map(Route::from).collect();
        if let Some(ip) = f["lan"].as_str().filter(|_| ways.is_empty()).filter(|i| i.parse::<Ipv4Addr>().is_ok()) {
            ways.push(Route { uri: format!("http://{ip}:32400"), rank: 1, local: true, relay: false })
        }
        ways.retain(|r| f["uri"] != r.uri.as_str());
        if lan::check_route() && f["local"] == true {
            ways.insert(0, Route { uri: f["uri"].as_str().unwrap_or("").into(), rank: 0, local: true, relay: false })
        }
        if let Some(r) = probe(ways, f["token"].as_str().unwrap_or(""), f["id"].as_str().unwrap_or("")) {
            let mut s = f.clone();
            (s["uri"], s["local"], s["relay"]) = (json!(r.uri), json!(r.local), json!(r.relay));
            return Ok(s);
        }
    }
    let all = ask(&format!("{CLIENTS}/api/v2/resources?includeHttps=1&includeRelay=1"), Some(token), How { method: "GET", ms: 12_000 }).and_then(read)?;
    let mut servers: Vec<&Value> = list(&all).iter().filter(|r| (before["id"].is_null() || r["clientIdentifier"] == before["id"]) && r["provides"].as_str().is_some_and(|p| p.split(',').any(|p| p == "server"))).collect();
    servers.sort_by_key(|s| s["owned"] != true);
    for s in servers {
        let (ways, lan) = routes(s);
        let theirs = s["accessToken"].as_str().unwrap_or(token);
        let id = s["clientIdentifier"].as_str().unwrap_or("");
        let bad = failed.filter(|f| f.0["token"] == theirs).and_then(|f| f.0["uri"].as_str());
        let (last, first): (Vec<Route>, Vec<Route>) = ways.iter().cloned().partition(|r| Some(r.uri.as_str()) == bad);
        let best = probe(first, theirs, id).or_else(|| if last.is_empty() { None } else { probe(last, theirs, id) });
        if let Some(r) = best {
            return Ok(json!({"name":s["name"],"id":id,"uri":r.uri,"token":theirs,"local":r.local,"relay":r.relay,"lan":lan,"candidates":ways.iter().map(Route::json).collect::<Vec<_>>()}));
        }
    }
    Err(wrong(0, "no reachable Plex server on this account"))
}
/// One search at a time; who comes meanwhile gets its result.
fn choose(failed: Option<(&Value, &Wrong)>) -> Said<Value> {
    static ONE: Mutex<()> = Mutex::new(());
    let came = server_now();
    let _one = lock(&ONE);
    let Some(token) = token() else { return Err(wrong(0, UNLINKED)) };
    let (turn, before, recover) = account(|a| (a.turn, a.st.get("server").cloned().unwrap_or_default(), a.recover));
    if failed.is_some_and(|f| before.is_object() && before["uri"] != f.0["uri"]) {
        return Ok(before);
    }
    if failed.is_none() && before.is_object() && before != came {
        return Ok(before);
    }
    if unix_ms() < recover {
        return Err(failed.map_or_else(|| wrong(0, "Plex server is temporarily unavailable"), |f| f.1.clone()));
    }
    let r = find(&token, &before, failed);
    account(|a| {
        if a.turn != turn {
            return Err(wrong(0, CHANGED));
        }
        match r {
            Err(e) => {
                a.recover = unix_ms() + 2500;
                Err(e)
            }
            Ok(s) => {
                if s != before {
                    a.st.insert("server".into(), s.clone());
                    store::save(FILE, &Value::Object(a.st.clone()));
                    if s["uri"] != before["uri"] {
                        log!("Plex server found ({})", if s["local"] == true { "home network" } else if s["relay"] == true { "Plex relay" } else { "internet" })
                    }
                }
                Ok(s)
            }
        }
    })
}
fn server() -> Said<Value> {
    if token().is_none() {
        return Err(wrong(0, UNLINKED));
    }
    let s = server_now();
    if s["uri"].is_string() { Ok(s) } else { choose(None) }
}
/// Asks the server, and once more over another way when this one is gone.
fn pms(path: &str, how: How) -> Said<Vec<u8>> {
    let was = turn();
    let s = server()?;
    let go = |s: &Value| {
        let r = ask(&format!("{}{path}", s["uri"].as_str().unwrap_or("")), s["token"].as_str(), how);
        if turn() == was { r } else { Err(wrong(0, CHANGED)) }
    };
    match go(&s) {
        Err(e) if matches!(e.status, 401 | 403 | 502 | 503 | 504) || no_way(&e) => go(&choose(Some((&s, &e)))?),
        r => r,
    }
}
fn pms_json(path: &str, how: How) -> Said<Value> {
    pms(path, how).and_then(read)
}
fn rows(v: &Value) -> &[Value] {
    list(&v["MediaContainer"]["Metadata"])
}

/* ---- sign-in by code ---- */
/// `pin`: only while this code is still the one that is waited for. False: signed out, or another code was asked for meanwhile.
fn reset(token: Option<&str>, pin: Option<&Value>) -> bool {
    let done = account(|a| {
        if pin.is_some_and(|id| a.pin.as_ref().is_none_or(|p| p.0 != *id)) {
            return false;
        }
        a.pin = None;
        a.turn += 1;
        a.recover = 0;
        a.st.insert("token".into(), json!(token));
        a.st.insert("server".into(), Value::Null);
        store::save(FILE, &Value::Object(a.st.clone()));
        true
    });
    if done {
        forget()
    }
    done
}
fn link() -> Said<Value> {
    let mine = account(|a| {
        a.links += 1;
        a.links
    });
    let v = ask(&format!("{PLEX}/api/v2/pins?strong=false"), None, How { method: "POST", ms: 10_000 }).and_then(read)?;
    let (code, seconds) = (v["code"].as_str().unwrap_or("").to_owned(), v["expiresIn"].as_i64().unwrap_or(900));
    let until = unix_ms() + seconds * 1000;
    let current = account(|a| {
        let same = a.links == mine;
        if same {
            a.pin = Some((v["id"].clone(), code.clone(), until))
        }
        same
    });
    if !current {
        return Err(wrong(409, "Plex sign-in was replaced"));
    }
    let id = v["id"].clone();
    spawn(move || {
        let there = || account(|a| a.pin.as_ref().is_some_and(|p| p.0 == id));
        while there() && unix_ms() < until {
            sleep(2000);
            match ask(&format!("{PLEX}/api/v2/pins/{id}"), None, How { method: "GET", ms: 10_000 }).and_then(read) {
                Ok(v) if v["authToken"].as_str().is_some_and(|t| !t.is_empty()) => {
                    if reset(v["authToken"].as_str(), Some(&id)) {
                        log!("linked to Plex");
                        if let Err(e) = choose(None) {
                            log!("no Plex server yet: {}", e.why)
                        }
                    }
                    return;
                }
                Err(e) if e.status == 404 => break,
                _ => {}
            }
        }
        if there() {
            account(|a| a.pin = None)
        }
    });
    Ok(json!({"code":code,"url":"plex.tv/link","expiresIn":seconds}))
}

/* ---- posters: fetched once, made smaller by the server, and kept on the TV ---- */
const W: u32 = 300;
const H: u32 = 450;
fn picture(src: &Value, w: u32, h: u32) -> String {
    src.as_str().filter(|s| !s.is_empty()).map_or(String::new(), |s| format!("/plex/img?src={}&w={w}&h={h}", encode(s)))
}
fn cache() -> PathBuf {
    store::base().join("plex-cache")
}
fn prune() {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(cache()).into_iter().flatten().flatten().filter(|f| f.path().extension().is_some_and(|e| e == "jpg"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    if files.len() > 2500 {
        files.sort();
        for (_, f) in &files[..files.len() - 2000] {
            let _ = fs::remove_file(f);
        }
    }
}
/// The pictures being fetched, and a bell for who waits for one or for a free place (six at once).
static FETCHING: (Mutex<Vec<String>>, Condvar) = (Mutex::new(vec![]), Condvar::new());
pub fn image(src: &str, w: &str, h: &str) -> Said<PathBuf> {
    let size = |v: &str, most: u32, other: u32| v.parse::<i64>().map_or(other, |v| v.clamp(40, i64::from(most)) as u32);
    let (w, h) = (size(w, 1920, W), size(h, 1080, H));
    let ours = re!(r"^/library/[\w/.:-]+$").is_match(src);
    let tmdb = re!(r"^https://image\.tmdb\.org/t/p/[a-z0-9]+/[\w.-]+$").is_match(src);
    if !ours && !tmdb && !re!(r"^https://(metadata-static\.plex\.tv|images\.plex\.tv)/[\w/.%-]+$").is_match(src) {
        return Err(wrong(400, "not a picture this service fetches"));
    }
    let key = sha1(format!("{src}|{w}x{h}").as_bytes());
    let file = cache().join(format!("{key}.jpg"));
    let mut busy = lock(&FETCHING.0);
    loop {
        if file.exists() {
            return Ok(file);
        }
        if !busy.contains(&key) && busy.len() < 6 {
            break;
        }
        busy = FETCHING.1.wait(busy).unwrap_or_else(|e| e.into_inner());
    }
    busy.push(key.clone());
    drop(busy);
    let get = || -> Said<()> {
        let bytes = if tmdb {
            let wide = if w <= 342 { "w342" } else if w <= 780 { "w780" } else { "w1280" };
            let url = re!(r"/t/p/[a-z0-9]+/").replace(src, format!("/t/p/{wide}/"));
            let a = Ask { headers: vec![("Accept", "image/*".into())], ms: 15_000, hops: 2, ..Ask::get(Url::parse(&url).ok_or_else(|| wrong(400, "bad address"))?) };
            let r = net::fetch(a).map_err(|e| wrong(0, &e))?;
            if r.status != 200 {
                return Err(wrong(r.status, &format!("HTTP {}", r.status)));
            }
            r.body
        } else {
            pms(&format!("/photo/:/transcode?width={w}&height={h}&minSize=1&upscale=1&url={}", encode(src)), GET)?
        };
        if bytes.is_empty() {
            return Err(wrong(0, "empty picture"));
        }
        let _ = fs::create_dir_all(cache());
        let next = file.with_extension("tmp");
        fs::write(&next, bytes).and_then(|()| fs::rename(&next, &file)).map_err(|e| wrong(0, &e.to_string()))
    };
    let r = get();
    lock(&FETCHING.0).retain(|k| *k != key);
    FETCHING.1.notify_all();
    static WRITES: Mutex<u32> = Mutex::new(0);
    let n = { let mut w = lock(&WRITES); *w += 1; *w };
    if r.is_ok() && n % 50 == 0 {
        spawn(prune)
    }
    r.map(|()| file)
}

/* ---- libraries ---- */
fn unmatched(guid: &str) -> bool {
    ["tv.plex.agents.none://", "com.plexapp.agents.none://", "local://"].iter().any(|p| guid.starts_with(p))
}
#[derive(Clone)]
struct Section {
    key: String,
    title: String,
    kind: String,
    agent: String,
}
impl Section {
    /// Films and shows by their file names, grouped here.
    fn torrents(&self) -> bool {
        self.kind == "movie" && self.title.to_lowercase().contains("torrent")
    }
}
type Kept<T> = Mutex<Option<(f64, u64, Arc<T>)>>;
/// What was read less than `ms` ago, for the same account; otherwise `read` once for everybody who waits.
fn kept<T>(at: &'static Kept<T>, ms: f64, read: impl FnOnce() -> Said<T>) -> Said<Arc<T>> {
    let mut k = lock(at);
    let was = turn();
    if let Some((_, _, v)) = k.as_ref().filter(|k| now() - k.0 < ms && k.1 == was) {
        return Ok(Arc::clone(v));
    }
    let v = Arc::new(read()?);
    *k = Some((now(), was, Arc::clone(&v)));
    Ok(v)
}
static SECTIONS: Kept<Vec<Section>> = Mutex::new(None);
type Index = HashMap<String, Value>;
static INDEX: Mutex<Option<(f64, u64, Arc<Index>)>> = Mutex::new(None);
/// For each library: when it was read, and for which account.
type Shown = HashMap<String, (f64, u64, Arc<Torrents>)>;
static TORRENTS: Mutex<Option<Shown>> = Mutex::new(None);
fn forget() {
    *lock(&SECTIONS) = None;
    *lock(&INDEX) = None;
    *lock(&TORRENTS) = None
}
fn text(v: &Value) -> String {
    v.as_str().map_or_else(|| if v.is_null() { String::new() } else { v.to_string() }, str::to_owned)
}
fn section_list() -> Said<Arc<Vec<Section>>> {
    kept(&SECTIONS, 300_000., || {
        let v = pms_json("/library/sections", How { method: "GET", ms: 10_000 })?;
        Ok(list(&v["MediaContainer"]["Directory"]).iter().filter(|d| d["type"] == "movie" || d["type"] == "show")
            .map(|d| Section { key: text(&d["key"]), title: text(&d["title"]), kind: text(&d["type"]), agent: text(&d["agent"]) }).collect())
    })
}
/// The owner's order: Torrent, TV Torrent, Torrent Movies, TV Shows, Movies, then any other library.
fn rank(title: &str) -> u8 {
    let t: Vec<String> = title.to_lowercase().split(|c: char| !c.is_ascii_lowercase()).filter(|w| !w.is_empty()).map(str::to_owned).collect();
    let all = t.join(" ");
    let torrent = all.contains("torrent");
    match all.as_str() {
        "torrent" | "torrents" => 0,
        _ if torrent && t.iter().any(|w| w == "tv") => 1,
        _ if torrent && (all.contains("movie") || all.contains("film")) => 2,
        _ if torrent => 3,
        "tv show" | "tv shows" | "show" | "shows" | "tv" => 4,
        "movie" | "movies" | "film" | "films" => 5,
        _ => 6,
    }
}
fn sections() -> Said<Vec<Section>> {
    let mut all = section_list()?.to_vec();
    all.sort_by_key(|s| rank(&s.title));
    Ok(all)
}
fn item(m: &Value) -> Value {
    let (show, episode) = (m["type"] == "show", m["type"] == "episode");
    let n = |k: &str| m[k].as_i64().unwrap_or(0);
    let first = |keys: &[&str]| keys.iter().map(|k| &m[*k]).find(|v| v.as_str().is_some_and(|s| !s.is_empty())).cloned().unwrap_or_default();
    // An episode shows its show's poster, not a frame of the episode.
    let poster = first(if episode { &["grandparentThumb", "parentThumb", "thumb"] } else if m["type"] == "season" { &["thumb", "parentThumb"] } else { &["thumb"] });
    let mut v = json!({"key":m["ratingKey"],"type":m["type"],"title":m["title"],"year":m["year"],"summary":m["summary"].as_str().unwrap_or(""),"duration":n("duration"),"offset":n("viewOffset"),
        "watched":if show { n("leafCount") > 0 && n("viewedLeafCount") >= n("leafCount") } else { n("viewCount") > 0 },
        "poster":picture(&poster, W, H),"art":picture(&first(&["art", "grandparentArt"]), 1280, 720)});
    if !show {
        // The frame of an episode, for the lists with pictures.
        v["still"] = json!(picture(&m["thumb"], 480, 270))
    }
    if episode {
        (v["show"], v["season"], v["episode"]) = (m["grandparentTitle"].clone(), m["parentIndex"].clone(), m["index"].clone())
    }
    if show {
        v["left"] = json!((n("leafCount") - n("viewedLeafCount")).max(0))
    }
    v
}
/* Real posters for files Plex knows nothing about: from the viewer's own libraries that do, then from Plex's search (kept; a miss is asked
   again after a day). Without either the frame of the file stays: a wrong poster is worse. */
const POSTERS: &str = "plex-posters.json";
fn build_index() -> Said<Index> {
    let sections = section_list()?;
    let parts: Vec<Index> = std::thread::scope(|s| {
        let all: Vec<_> = sections.iter().filter(|d| !unmatched(&format!("{}://", d.agent))).map(|d| s.spawn(move || {
            let mut out = Index::new();
            match pms_json(&format!("/library/sections/{}/all", d.key), GET) {
                Ok(v) => for m in rows(&v).iter().filter(|m| m["thumb"].is_string() && !unmatched(m["guid"].as_str().unwrap_or(""))) {
                    let kind = match m["type"].as_str() { Some("show") => "tv:", Some("movie") => "movie:", _ => continue };
                    let hit = json!({"thumb":m["thumb"],"title":m["title"],"year":m["year"].as_i64().unwrap_or(0)});
                    for k in keys_for(m["title"].as_str().unwrap_or("")).into_iter().chain(keys_for(m["originalTitle"].as_str().unwrap_or(""))) {
                        out.entry(format!("{kind}{k}")).or_insert_with(|| hit.clone());
                    }
                },
                Err(e) => log!("library index: one library: {}", e.why),
            }
            out
        })).collect();
        all.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    let mut all = Index::new();
    for p in parts {
        for (k, v) in p {
            all.entry(k).or_insert(v);
        }
    }
    Ok(all)
}
/// An old index is used at once while a new one is built: over the relay that takes seconds.
fn index() -> Option<Arc<Index>> {
    static BUILDING: Mutex<()> = Mutex::new(());
    let look = || lock(&INDEX).as_ref().filter(|i| i.1 == turn()).cloned();
    let build = || {
        let was = turn();
        if let Ok(i) = build_index() {
            if turn() == was {
                *lock(&INDEX) = Some((now(), was, Arc::new(i)))
            }
        }
    };
    if let Some(i) = look() {
        if now() - i.0 > 600_000. {
            spawn(move || if let Ok(_one) = BUILDING.try_lock() { build() })
        }
        return Some(i.2);
    }
    let _one = lock(&BUILDING);
    if look().is_none() {
        build()
    }
    look().map(|i| i.2)
}
static FOUND: Mutex<Option<Map<String, Value>>> = Mutex::new(None);
/// Something was found that is not written yet.
static FRESH: AtomicBool = AtomicBool::new(false);
fn search_poster(p: &Name) -> Option<Value> {
    let key = format!("{}{}{}", if p.tv { "tv:" } else { "movie:" }, norm(&p.name), p.year.map_or(String::new(), |y| format!(":{y}")));
    if let Some(c) = lock(&FOUND).get_or_insert_with(|| store::object(POSTERS)).get(&key) {
        if c["thumb"].as_str().is_some_and(|t| !t.is_empty()) {
            return Some(c.clone());
        }
        if c["v"] == 2 && unix_ms() - c["at"].as_i64().unwrap_or(0) < 86_400_000 {
            return None;
        }
    }
    let url = format!("{DISCOVER}/library/search?query={}&limit=8&searchTypes={}&searchProviders=discover&includeMetadata=1", encode(&p.name), if p.tv { "tv" } else { "movies" });
    let hit = match ask(&url, token().as_deref(), How { method: "GET", ms: 8000 }).and_then(read) {
        Err(e) if no_way(&e) => return None,       // offline: a miss is not remembered
        Err(_) => None,
        Ok(v) => best(&v, p),
    };
    let entry = match &hit {
        Some(m) => json!({"thumb":m["thumb"],"title":m["title"],"year":m["year"].as_i64().unwrap_or(0),"at":unix_ms(),"v":2}),
        None => json!({"thumb":"","at":unix_ms(),"v":2}),
    };
    lock(&FOUND).get_or_insert_default().insert(key, entry.clone());
    FRESH.store(true, Ordering::SeqCst);
    hit.map(|_| entry)
}
/// The same title and year, or a clear winner, as for a show filed under its Japanese name.
fn best(v: &Value, p: &Name) -> Option<Value> {
    let want = if p.tv { "show" } else { "movie" };
    let mut all: Vec<&Value> = list(&v["MediaContainer"]["SearchResults"]).iter().flat_map(|r| list(&r["SearchResult"])).filter(|r| r["Metadata"]["type"] == want && r["Metadata"]["thumb"].is_string()).collect();
    let score = |r: &Value| r["score"].as_f64().unwrap_or(0.);
    all.sort_by(|a, b| score(b).total_cmp(&score(a)));
    let year = |m: &Value| p.year.is_none_or(|y| m["year"].as_i64().is_none_or(|n| n == 0 || (n - y).abs() <= 1));
    let key = norm(&p.name);
    let same = all.iter().find(|r| keys_for(r["Metadata"]["title"].as_str().unwrap_or("")).contains(&key) && year(&r["Metadata"]));
    let clear = || all.first().filter(|t| score(t) >= 0.8 && score(t) - all.get(1).map_or(0., |s| score(s)) >= 0.2 && year(&t["Metadata"]));
    same.or_else(clear).map(|r| r["Metadata"].clone())
}
fn apply(it: &mut Value, p: &Name, hit: &Value, own: bool) {
    it["poster"] = json!(picture(&hit["thumb"], W, H));
    it["title"] = hit["title"].clone();
    if p.tv {
        it["show"] = hit["title"].clone()
    } else if hit["year"].as_i64().unwrap_or(0) > 0 {
        it["year"] = hit["year"].clone()
    }
    it["matched"] = json!(if own { "library" } else { "search" })
}
/// Readable names and posters for files without metadata. At most 3 s: what is not found by then shows its frame now and its poster next time.
fn decorate(raw: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = raw.iter().map(item).collect();
    let mut todo: Vec<(usize, Name)> = vec![];
    for (i, m) in raw.iter().enumerate() {
        if !unmatched(m["guid"].as_str().unwrap_or("")) || !matches!(m["type"].as_str(), Some("movie" | "episode" | "clip")) {
            continue;
        }
        let file = m["Media"][0]["Part"][0]["file"].as_str().unwrap_or("");
        let (a, b) = (parse_name(m["title"].as_str().unwrap_or("")), parse_name(file.rsplit('/').next().unwrap_or("")));
        let show = |n: &Option<Name>| n.as_ref().is_some_and(|n| n.tv);
        let Some(p) = (if show(&a) || !show(&b) { a.or(b) } else { b }).filter(|p| !p.name.is_empty()) else { continue };
        let it = &mut out[i];
        it["fileName"] = m["title"].clone();
        it["title"] = json!(p.name);
        if p.tv {
            it["show"] = json!(p.name);
            for (k, v) in [("showYear", p.year), ("season", p.season), ("episode", p.episode)] {
                match v {
                    Some(v) => it[k] = json!(v),
                    None => drop(it.as_object_mut().unwrap().remove(k)),
                }
            }
        } else if it["year"].as_i64().unwrap_or(0) == 0 {
            it["year"] = json!(p.year)
        }
        todo.push((i, p))
    }
    if todo.is_empty() {
        return out;
    }
    let end = now() + 3000.;
    let left = || Duration::from_millis((end - now()).max(0.) as u64);
    let (tx, rx) = mpsc::channel();
    spawn(move || drop(tx.send(index())));
    let idx = rx.recv_timeout(left()).ok().flatten();
    let mut misses: Vec<(Name, Vec<usize>)> = vec![];
    for (i, p) in todo {
        let kind = if p.tv { "tv:" } else { "movie:" };
        let hit = idx.as_ref().and_then(|x| x.get(&format!("{kind}{}", norm(&p.name))).or_else(|| x.get(&format!("{kind}{}", norm(&format!("{} {}", p.name, p.year?))))));
        if let Some(h) = hit {
            apply(&mut out[i], &p, h, true)
        } else if let Some(m) = misses.iter_mut().find(|m| m.0.tv == p.tv && m.0.year == p.year && norm(&m.0.name) == norm(&p.name)) {
            m.1.push(i)
        } else {
            misses.push((p, vec![i]))
        }
    }
    if misses.is_empty() {
        return out;
    }
    let work = Arc::new(Mutex::new(misses.iter().map(|m| m.0.clone()).enumerate().collect::<Vec<_>>()));
    let (tx, rx) = mpsc::channel();
    let busy = Arc::new(AtomicUsize::new(4));
    for _ in 0..4 {
        let (work, tx, busy) = (Arc::clone(&work), tx.clone(), Arc::clone(&busy));
        spawn(move || {
            loop {
                let Some((n, p)) = lock(&work).pop() else { break };
                let _ = tx.send((n, search_poster(&p)));
            }
            // The last one writes what was found, when there is something new.
            if busy.fetch_sub(1, Ordering::SeqCst) == 1 && FRESH.swap(false, Ordering::SeqCst) {
                if let Some(f) = lock(&FOUND).clone() {
                    store::save_at(&store::base().join(POSTERS), &Value::Object(f).to_string());
                }
            }
        })
    }
    drop((tx, work));
    while let Ok((n, hit)) = rx.recv_timeout(left()) {
        if let Some(h) = hit {
            for i in &misses[n].1 {
                apply(&mut out[*i], &misses[n].0, &h, false)
            }
        }
    }
    out
}
struct Torrents {
    cards: Vec<Value>,
    groups: HashMap<String, Vec<Value>>,
}
fn group(list: Vec<Value>) -> Torrents {
    let (mut cards, mut groups) = (Vec::<Value>::new(), HashMap::<String, Vec<Value>>::new());
    for it in list {
        let Some(show) = it["show"].as_str().filter(|_| !it["season"].is_null()).map(str::to_owned) else {
            cards.push(it);
            continue;
        };
        let id = format!("{}:{}", norm(&show), text(&it["showYear"]));
        if !groups.contains_key(&id) {
            let mut c = json!({"type":"torrentShow","key":id,"title":show,"poster":it["poster"],"art":it["art"]});
            if !it["showYear"].is_null() {
                c["year"] = it["showYear"].clone()
            }
            cards.push(c)
        }
        groups.entry(id).or_default().push(it)
    }
    for c in cards.iter_mut().filter(|c| c["type"] == "torrentShow") {
        let all = groups.get_mut(c["key"].as_str().unwrap()).unwrap();
        all.sort_by_key(|i| (i["season"].as_i64().unwrap_or(0), i["episode"].as_i64().unwrap_or(0)));
        if let Some(p) = all.iter().find(|i| i["matched"].is_string() && i["poster"] != "") {
            c["poster"] = p["poster"].clone()
        }
        let left = all.iter().filter(|i| i["watched"] != true).count();
        c["left"] = json!(left);
        c["watched"] = json!(left == 0)
    }
    Torrents { cards, groups }
}
fn torrents(section: &str, fresh: bool) -> Said<Arc<Torrents>> {
    // One at a time for each library; a search reads them side by side.
    static BUSY: Mutex<Option<HashMap<String, Arc<Mutex<()>>>>> = Mutex::new(None);
    let mine = Arc::clone(lock(&BUSY).get_or_insert_default().entry(section.into()).or_default());
    let _one = lock(&mine);
    let was = turn();
    if let Some(t) = lock(&TORRENTS).as_ref().and_then(|all| all.get(section)).filter(|t| !fresh && t.1 == was && now() - t.0 < 90_000.) {
        return Ok(Arc::clone(&t.2));
    }
    let v = pms_json(&format!("/library/sections/{section}/all?sort=addedAt:desc"), GET)?;
    let t = Arc::new(group(decorate(rows(&v))));
    if turn() != was {
        return Err(wrong(0, CHANGED));
    }
    lock(&TORRENTS).get_or_insert_default().insert(section.into(), (now(), was, Arc::clone(&t)));
    Ok(t)
}
fn is_number(t: &str) -> bool {
    !t.is_empty() && t.len() <= 20 && t.bytes().all(|b| b.is_ascii_digit())
}
fn items(section: &str, start: usize, size: usize, fresh: bool) -> Said<Value> {
    if !is_number(section) {
        return Err(wrong(400, "section must be a number"));
    }
    if section_list()?.iter().any(|s| s.key == section && s.torrents()) {
        let t = torrents(section, fresh && start == 0)?;
        return Ok(json!({"total":t.cards.len(),"items":t.cards.iter().skip(start).take(size).collect::<Vec<_>>()}));
    }
    let v = pms_json(&format!("/library/sections/{section}/all?sort=addedAt:desc&X-Plex-Container-Start={start}&X-Plex-Container-Size={size}"), GET)?;
    let all = decorate(rows(&v));
    Ok(json!({"total":v["MediaContainer"]["totalSize"].as_u64().unwrap_or(all.len() as u64),"items":all}))
}
/// A name in every library. A show grouped from file names is found by its own name; a title that lies in two libraries comes once.
fn search(query: &str) -> Said<Value> {
    let query: String = query.chars().take(80).collect();
    // A name is compared without its leading "the", so that word finds nothing by itself.
    let mut words: Vec<String> = query.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w != "the") {
        words.retain(|w| w != "the")
    }
    if words.is_empty() {
        return Ok(json!({"total":0,"items":[]}));
    }
    let sections = sections()?;
    let lists: Vec<Option<Vec<Value>>> = std::thread::scope(|s| {
        let all: Vec<_> = sections.iter().map(|d| (d, s.spawn(|| -> Said<Vec<Value>> {
            if d.torrents() {
                return Ok(torrents(&d.key, false)?.cards.iter().map(|c| { let mut c = c.clone(); c["section"] = json!(d.key); c }).collect());
            }
            let v = pms_json(&format!("/library/sections/{}/all?title={}&X-Plex-Container-Start=0&X-Plex-Container-Size=40", d.key, encode(query.trim())), How { method: "GET", ms: 15_000 })?;
            Ok(decorate(rows(&v)))
        }))).collect();
        all.into_iter().map(|(_, h)| h.join().ok()?.map_err(|e| log!("search in one library failed: {}", e.why)).ok()).collect()
    });
    if lists.iter().all(Option::is_none) {
        return Err(wrong(0, "The PC did not answer"));
    }
    let found = once(lists.into_iter().flatten().flatten().collect(), &words);
    Ok(json!({"total":found.len(),"items":found}))
}
fn once(all: Vec<Value>, words: &[String]) -> Vec<Value> {
    let name = |it: &Value| norm(it["show"].as_str().or(it["title"].as_str()).unwrap_or(""));
    let (mut found, mut seen, mut shows) = (vec![], HashSet::new(), HashMap::<String, Vec<i64>>::new());
    for it in all {
        let n = name(&it);
        if !words.iter().all(|w| n.contains(w.as_str())) {
            continue;
        }
        let year = it["year"].as_i64().unwrap_or(0);
        if it["type"] == "torrentShow" || it["type"] == "show" {
            // The same show unless both say another year: two shows can have one name.
            let years = shows.entry(n).or_default();
            if years.iter().any(|y| *y == 0 || year == 0 || *y == year) {
                continue;
            }
            years.push(year)
        } else if !seen.insert(format!("{n}:{}", if year > 0 { year.to_string() } else { text(&it["key"]) })) {
            continue;
        }
        found.push(it)
    }
    let start = words.concat();
    found.sort_by_key(|it| !name(it).starts_with(&start));
    found.truncate(120);
    found
}
fn episodes(r: &crate::http::Request) -> Said<Value> {
    let answer = |all: Vec<Value>| {
        // Specials (season 0) only when nothing else is left.
        let next = all.iter().position(|e| e["watched"] != true && e["season"] != 0).or_else(|| all.iter().position(|e| e["watched"] != true)).unwrap_or(0);
        json!({"items":all,"next":next})
    };
    let (group, section, show) = (r.param("group"), r.param("section"), r.param("show"));
    if !group.is_empty() && is_number(section) {
        if !section_list()?.iter().any(|s| s.key == section && s.torrents()) {
            return Err(wrong(400, "not a Torrent library"));
        }
        return Ok(answer(torrents(section, false)?.groups.get(group).cloned().unwrap_or_default()));
    }
    if !is_number(show) {
        return Err(wrong(400, "show must be a number"));
    }
    Ok(answer(rows(&pms_json(&format!("/library/metadata/{show}/allLeaves"), GET)?).iter().map(item).collect()))
}
fn answer(name: &str, r: &crate::http::Request) -> Said<Value> {
    let number = |k: &str, other: usize| r.param(k).parse().unwrap_or(other);
    Ok(match name {
        "status" => {
            let (linked, pin, s) = (token().is_some(), account(|a| a.pin.as_ref().map(|p| p.1.clone())), server_now());
            json!({"linked":linked,"linking":pin.map(|c| json!({"code":c,"url":"plex.tv/link"})),
                "server":if s.is_object() { json!({"name":s["name"],"local":s["local"],"relay":s["relay"],"lan":s["lan"].as_str().unwrap_or("")}) } else { Value::Null }})
        }
        "link" => link()?,
        "unlink" => {
            account(|a| a.links += 1);
            reset(None, None);
            json!({"ok":true})
        }
        "sections" => json!({"sections":sections()?.iter().map(|s| json!({"key":s.key,"title":s.title,"type":s.kind})).collect::<Vec<_>>()}),
        "items" => items(r.param("section"), number("start", 0), number("size", 60).clamp(1, 120), r.param("fresh") == "1")?,
        "search" => search(r.param("query"))?,
        "ondeck" => json!({"items":decorate(rows(&pms_json("/library/onDeck", GET)?))}),
        "episodes" => episodes(r)?,
        // The PC player finds the film in its own account. When it ends the player quits and Scarlet is back.
        "native" => {
            let key = r.param("key");
            if !is_number(key) {
                return Err(wrong(400, "key must be a number"));
            }
            let s = server()?;
            if !s["id"].as_str().is_some_and(|i| !i.is_empty()) {
                return Err(wrong(409, "Plex server identity is unavailable"));
            }
            json!({"plex":{"server":s["id"],"ratingKey":key,"action":if r.param("action") == "open" { "open" } else { "play" }},"aurora":{"returnOnStop":true}})
        }
        "refresh" => {
            pms("/library/sections/all/refresh", How { method: "GET", ms: 15_000 })?;
            forget();
            log!("library scan started");
            json!({"ok":true})
        }
        _ => return Err(wrong(404, "unknown")),
    })
}
pub fn handle(name: &str, r: &crate::http::Request) -> (u16, Value) {
    match answer(name, r) {
        Ok(v) => (200, v),
        Err(e) if e.why == UNLINKED => (409, json!({"error":UNLINKED})),
        Err(e) => {
            log!("Plex {name} failed: {}", e.why);
            (if (400..500).contains(&e.status) { e.status } else { 502 }, json!({"error":e.why}))
        }
    }
}
/// The first page of every library is looked through once, so the PC page opens with its posters on the TV.
fn warm() {
    let Ok(all) = sections() else { return };
    for s in &all {
        let Ok(v) = items(&s.key, 0, 60, false) else { continue };
        for it in list(&v["items"]) {
            if let Some(q) = it["poster"].as_str().and_then(|p| p.strip_prefix("/plex/img?")) {
                let q = crate::http::pairs(q);
                let _ = image(&q[0].1, &q[1].1, &q[2].1);
            }
        }
    }
    log!("posters ready for {} libraries", all.len())
}
pub fn start() {
    after(60_000, || if token().is_some() { warm() });
    // On the relay the addresses at home are tried again.
    crate::base::every(300_000, || if token().is_some() && server_now().is_object() && server_now()["local"] != true { let _ = choose(None); })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_files() {
        let n = |t: &str| parse_name(t).unwrap();
        let a = n("quiet.valley.s05e01.1080p.web.h264-abc[site.to].mkv");
        assert_eq!((a.name.as_str(), a.season, a.episode, a.tv), ("Quiet Valley", Some(5), Some(1), true));
        let g = n("Lanterns 2021 S06E02");
        assert_eq!((g.name.as_str(), g.year, g.season), ("Lanterns", Some(2021), Some(6)));
        assert_eq!(n("Show 2x03"), Name { name: "Show".into(), season: Some(2), episode: Some(3), tv: true, year: None });
        assert_eq!(n("The.Matrix.1999.2160p"), Name { name: "The Matrix".into(), year: Some(1999), ..Name::default() });
        assert_eq!((n("Dune 1080p WEB-DL").name.as_str(), n("plain name").name.as_str()), ("Dune", "Plain Name"));
        assert_eq!(n("Show Season 2 Complete").season, Some(2));
        assert_eq!((norm("The Pokémon & Friends!"), norm("Theatre")), ("pokemonandfriends".into(), "theatre".into()));
        assert_eq!(keys_for("Lanterns (US)"), ["lanternsus", "lanterns"]);
    }
    #[test]
    fn libraries_and_groups() {
        let mut t = ["Movies", "Other", "Torrent Movies", "TV Shows", "TV Torrent", "Torrent"];
        t.sort_by_key(|t| rank(t));
        assert_eq!(t, ["Torrent", "TV Torrent", "Torrent Movies", "TV Shows", "Movies", "Other"]);
        let e = |s: i64, n: i64, w: bool| json!({"show":"A","season":s,"episode":n,"watched":w,"poster":"p","art":""});
        let g = group(vec![e(2, 1, false), json!({"title":"Film","key":"9"}), e(1, 2, true)]);
        assert_eq!((g.cards.len(), &g.cards[0]["left"], &g.cards[1]["title"]), (2, &json!(1), &json!("Film")));
        assert_eq!(g.groups["a:"][0]["season"], 1);
    }
    #[test]
    fn a_title_comes_once() {
        let all = vec![json!({"type":"movie","title":"Another Dune","year":2000}), json!({"type":"movie","title":"Dune","year":2021}), json!({"type":"movie","title":"Dune","year":2021}),
            json!({"type":"show","title":"Dune","year":1}), json!({"type":"torrentShow","title":"Dune"}), json!({"type":"movie","title":"Else"})];
        let r = once(all, &["dune".into()]);
        assert_eq!(r.iter().map(|x| x["title"].as_str().unwrap()).collect::<Vec<_>>(), ["Dune", "Dune", "Another Dune"]);
    }
    #[test]
    fn every_way_to_a_server() {
        let (r, lan) = routes(&json!({"connections":[{"uri":"https://a.plex.direct:32400","local":true,"address":"10.0.0.5","port":32400},{"uri":"https://relay.example","relay":true},{"uri":"https://u:p@bad.example"}]}));
        assert_eq!(lan, "10.0.0.5");
        assert_eq!(r.iter().map(|r| (r.uri.as_str(), r.rank)).collect::<Vec<_>>(), [("https://a.plex.direct:32400", 0), ("http://10.0.0.5:32400", 1), ("https://relay.example", 3)]);
        assert_eq!(sha1(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
