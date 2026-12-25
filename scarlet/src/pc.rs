//! Bound the native PC browser to the same library and playback routes as Aurora.
use super::*;

/// The most titles the service gives at a time.
const PAGE: usize = 120;
const UNLINKED: &str = "Link your Plex account to see its libraries here.";
#[derive(Default)]
pub(super) struct State {
    generation: u64,
    pub pending: String,
    pub scroll: f32,
    pub goal: f32,
    pub rail: f32,
    last_row: usize,
    /// The title on Blue Crimson's stage, and its large poster.
    pub stage: Option<Tile>,
    pub poster: render::catalog::Hero,

    pub(super) next: Vec<String>,
    pub(super) chosen: String,
    /// The posters on screen read again, page by page, until there are as many.
    fresh: Vec<Value>,
    /// The PC is looking for new files: when the titles are read again, and how often that is still done.
    pub(super) again: Option<(Instant, u8)>,
    /// The words that were searched for, while what was found is shown.
    pub query: String,
    /// When to ask again whether the Plex code was entered.
    pub poll: Option<Instant>,
}
impl State {
    /// Nothing the viewer asked for is on its way: at most the list behind the posters on screen is being read again.
    fn idle(&self) -> bool {
        self.pending.is_empty()
            || self.pending.starts_with("pc-fresh-")
            || self.pending.starts_with("pc-sections-")
            || self.pending.starts_with("pc-status-")
            || self.pending.starts_with("pc-renew-")
    }
    pub(super) fn cancel_choice(&mut self) {
        if self.pending.starts_with("pc-play-") || self.pending.starts_with("pc-episodes-") {
            self.cancel()
        }
    }
    pub(super) fn cancel(&mut self) {
        self.generation += 1;
        self.pending.clear();
        self.next.clear();
        self.chosen.clear();
    }
}
pub(super) fn theme(cfg: &Value) -> &str {
    if crate::model::crimson(cfg, "pc") {
        "crimson"
    } else {
        strv(&cfg["pcTheme"])
    }
}
/// The libraries stand in a row of their own; with the dynamic header they are its words.
pub(super) fn railed(rows: &[Row]) -> bool {
    rows.get(1).is_some_and(|r| r.title == "Libraries")
}
/// The first row of titles.
pub(super) fn first(rows: &[Row]) -> usize {
    1 + usize::from(railed(rows))
}
fn icon(name: &str, glyph: &'static str, a: Action) -> Tile {
    let mut t = Tile::new(name, a);
    t.glyph = glyph;
    t
}
/// Search, a look for new files on the PC, and the page's settings.
fn tools() -> [Tile; 3] {
    [
        icon("Search", "media-search", Type(json!({"for":"pc"}))),
        icon("Check the PC for new files", "media-refresh", PcSync),
        icon("Settings", "media-settings", Submenu("plex")),
    ]
}
/// The dynamic header of the PC page: the libraries are its words, and the first of them (Torrents) is its Home.
pub(crate) fn header(d: &Data) -> Row {
    let mut items = if crate::model::arrow_on(get(d, "settings")) { vec![icon("Back to Home", "media-back", Go(Home))] } else { vec![] };
    let mut words = libraries(d);
    match words.first_mut() {
        Some(home) => {
            home.title = "Home".into();
            // Before the first opening none is chosen: this one will be.
            home.checked |= !d.contains_key("pc-library")
        }
        None => {
            let mut home = Tile::new("Home", Go(Pc));
            home.checked = true;
            words.push(home)
        }
    }
    items.extend(words);
    items.extend(tools());
    Row::new("PC", items)
}
pub(super) fn columns(theme: &str) -> usize {
    match theme {
        "cinema" | "crimson" => 6,
        "showcase" => 7,
        "native" => 10,
        _ => 8,
    }
}
fn encode(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for c in s.bytes() {
        if c.is_ascii_alphanumeric() || b"-_~.".contains(&c) {
            out.push(c as char)
        } else {
            let _ = write!(out, "%{c:02X}");
        }
    }
    out
}
fn number(v: &Value) -> String {
    v.as_str()
        .map(String::from)
        .or_else(|| v.as_u64().map(|n| n.to_string()))
        .unwrap_or_default()
}
fn link(key: &str) -> bool {
    (1..=20).contains(&key.len()) && key.bytes().all(|c| c.is_ascii_digit())
}
fn libraries(d: &Data) -> Vec<Tile> {
    let cfg = &get(d, "settings")["plexLibs"];
    let order = list(&cfg["order"]);
    let mut v: Vec<_> = list(get(d, "pc-sections"))
        .iter()
        .filter_map(|e| {
            let k = e["key"].as_str().filter(|k| !k.is_empty())?;
            let name = cfg["names"][k]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(strv(&e["title"]));
            let mut t = Tile::new(name, Library(k.into()));
            t.checked = get(d, "pc-library") == k;
            Some(t)
        })
        .collect();
    v.sort_by_key(|t| {
        if let Library(k) = &t.action {
            order.iter().position(|s| s == k).unwrap_or(usize::MAX)
        } else {
            usize::MAX
        }
    });
    v
}
pub(crate) fn rows(d: &Data, out: &mut Vec<Row>) {
    let mut tabs = libraries(d);
    if tabs.is_empty() {
        // While the libraries are on their way the header has the focus: Blue Crimson draws no buttons here.
        if crate::model::dynamic(get(d, "settings")) && !d.contains_key("pc-note") {
            return;
        }
        let first = match strv(&get(d, "pc-note")["act"]) {
            "link" => Tile::new("Link Plex", PcLink(true)),
            "code" => Tile::new("Get another code", PcLink(true)),
            "cancel" => Tile::new("Cancel", PcLink(false)),
            _ => Tile::new("Try again", Retry),
        };
        out.push(Row::new("Libraries", vec![first, Tile::new("Settings", Submenu("plex"))]));
        return;
    }
    if !crate::model::dynamic(get(d, "settings")) {
        for mut t in tools() {
            // Beside the libraries they have names.
            t.glyph = "";
            if matches!(t.action, PcSync) {
                t.title = "Refresh".into()
            }
            tabs.push(t)
        }
        let mut rail = Row::new("Libraries", tabs);
        rail.at = rail.items.iter().position(|t| t.checked).unwrap_or(0);
        out.push(rail)
    }
    let items = list(get(d, "pc-items"));
    let mut cards: Vec<_> = items
        .iter()
        .filter_map(|v| {
            let key = number(&v["key"]);
            let show = strv(&v["show"]);
            let title = if show.is_empty() {
                v["title"].as_str().unwrap_or("Untitled")
            } else {
                show
            };
            let command = if v["type"] == "torrentShow" {
                // A series found by a search lies in a library of its own.
                PcSeries(match v["section"].as_str() { Some(s) => format!("{s}/{key}"), None => key }, title.into())
            } else if link(&key) && v["type"] == "show" {
                PcSeries(format!("show/{key}"), title.into())
            } else if link(&key) {
                PcTitle(key)
            } else {
                return None;
            };
            let note = if !show.is_empty() && !v["season"].is_null() {
                let mut t = format!("S{}", number(&v["season"]));
                if !v["episode"].is_null() {
                    t.push_str(&format!(" E{}", number(&v["episode"])))
                }
                t
            } else {
                number(&v["year"])
            };
            let mut tile = Tile::new(title, command)
                .note(&note)
                .art(strv(&v["poster"]));
            if v["watched"] != true {
                if let (Some(pos), Some(len)) = (
                    v["offset"].as_f64(),
                    v["duration"].as_f64().filter(|n| *n > 0.),
                ) {
                    tile.progress = (pos / len).clamp(0., 1.) as f32;
                }
            }
            Some(tile)
        })
        .collect();
    if get(d, "pc-more") == true {
        cards.push(Tile::new("Load more", MorePc))
    }
    let cols = columns(theme(get(d, "settings")));
    let mut iter = cards.into_iter();
    while iter.len() > 0 {
        out.push(Row::new("", iter.by_ref().take(cols).collect()))
    }
}
/// A series' poster, large enough for the picture behind its title page. The service makes the size the address asks for;
/// the decoder takes none higher than 1080.
pub(crate) fn large_poster(url: &str) -> String {
    match url.split_once("&w=") {
        Some((start, _)) if url.starts_with("/plex/img?") => format!("{start}&w=720&h=1080"),
        _ => url.to_owned(),
    }
}
/// How a series shows its episodes: the list at the side, or one of the title pages of TV and Anime.
pub(crate) fn episode_view(d: &Data) -> &'static str {
    match strv(&get(d, "settings")["pcEpisodes"]) {
        "page" => "Title page",
        "thumbs" => "Thumbnails",
        "classic" => "Classic",
        "list" => "List",
        "grid" => "Grid",
        _ => "",
    }
}
/// "Watched", "12 min left" or nothing.
fn state(item: &Value) -> String {
    match (item["watched"] == true, item["offset"].as_u64().unwrap_or(0), item["duration"].as_u64().unwrap_or(0)) {
        (true, ..) => "Watched".into(),
        (_, at @ 1.., all) if all > at => format!("{} min left", (all - at).div_ceil(60_000)),
        _ => String::new(),
    }
}
/// The one to watch next: specials only when nothing else is left.
fn next_up(all: &[Value]) -> Option<&Value> {
    let own = || all.iter().filter(|e| link(&number(&e["key"])));
    let special = |e: &&Value| e["season"].as_u64() == Some(0);
    own().find(|e| e["watched"] != true && !special(e)).or_else(|| own().find(|e| e["watched"] != true)).or_else(|| own().find(|e| !special(e))).or_else(|| own().next())
}
/// The seasons of the open series, and the one its page shows: the viewer's, else that of the next episode.
pub(crate) fn seasons(d: &Data) -> (Vec<u64>, u64) {
    let all = list(get(d, "pc-episodes"));
    let of = |e: &Value| e["season"].as_u64().unwrap_or(0);
    let mut n: Vec<u64> = all.iter().map(of).collect();
    n.sort_unstable();
    n.dedup();
    let next = next_up(all).map_or(0, of);
    let now = get(d, "pc-season").as_u64().filter(|s| n.contains(s)).unwrap_or(next);
    (n, now)
}
/// Watched and how long, for a line of an episode: never empty where the length is known.
fn length(e: &Value) -> String {
    let minutes = e["duration"].as_u64().unwrap_or(0) / 60_000;
    if minutes > 0 { format!("{minutes} min") } else { String::new() }
}
/// The page of a series: Play, the season, then its episodes.
pub(crate) fn title_page(d: &Data) -> Row {
    let item = get(d, "selection");
    let stills = matches!(episode_view(d), "Title page" | "Thumbnails");
    let place = |e: &Value| format!("S{} E{}", number(&e["season"]), number(&e["episode"]));
    let all = list(get(d, "pc-episodes"));
    let (every, season) = seasons(d);
    let make = |e: &Value| {
            let key = number(&e["key"]);
            if !link(&key) {
                return None;
            }
            let title = e["title"].as_str().filter(|s| !s.is_empty()).unwrap_or(strv(&item["title"]));
            let mut t = Tile::new(&format!("{}    {title}", place(e)), PcTitle(key)).art(strv(&e["still"]));
            t.about = place(e);
            t.checked = e["watched"] == true;
            t.note = state(e);
            // A watched still has its check: the line says how long it is.
            if t.note.is_empty() || t.checked && stills {
                t.note = length(e)
            }
            if let (false, Some(at), Some(all)) = (t.checked, e["offset"].as_f64(), e["duration"].as_f64().filter(|n| *n > 0.)) {
                t.progress = (at / all).clamp(0., 1.) as f32
            }
            Some(t)
    };
    let mut out: Vec<Tile> = all.iter().filter(|e| e["season"].as_u64().unwrap_or(0) == season).filter_map(make).collect();
    if every.len() > 1 {
        out.insert(0, Tile::new("Season", Adjust("season")).note(&season.to_string()))
    }
    let next = next_up(all).and_then(make);
    if let Some(t) = next {
        let label = if t.progress > 0. { "Resume" } else { "Play" };
        let mut play = Tile::new(label, t.action.clone()).note(&t.about);
        play.about = format!("{label} {}", t.about);
        play.id = "play";
        out.insert(0, play)
    }
    if out.is_empty() {
        // Until the list is there the button does nothing: a second press must not close the page.
        let there = d.contains_key("pc-episodes");
        let mut only = if there { Tile::new("Back", ClosePanel) } else { Tile::new("Play", Say("Loading episodes…".into())) };
        only.id = "play";
        out.push(only)
    }
    Row::new(strv(&item["title"]), out)
}
pub(crate) fn episodes(d: &Data) -> Row {
    let mut v: Vec<_> = list(get(d, "pc-episodes"))
        .iter()
        .filter_map(|item| {
            let key = number(&item["key"]);
            if !link(&key) {
                return None;
            }
            Some(Tile::new(
                &format!(
                    "S{} E{} · {}",
                    number(&item["season"]),
                    number(&item["episode"]),
                    item["title"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| strv(get(d, "pc-title")))
                ),
                PcTitle(key),
            ).note(&Some(state(item)).filter(|s| !s.is_empty()).unwrap_or_else(|| length(item))))
        })
        .collect();
    if v.is_empty() {
        v.push(Tile::new(
            if d.contains_key("pc-episodes") {
                "No episodes found"
            } else {
                "Loading episodes…"
            },
            ClosePanel,
        ))
    }
    Row::new(strv(get(d, "pc-title")), v)
}
impl Shell {
    fn pc_get(&mut self, kind: &str, url: &str) {
        self.pc.cancel();
        let k = format!("pc-{kind}-{}", self.pc.generation);
        self.request(&k, url, None);
        if self.wait.contains(&k) {
            self.pc.pending = k
        }
    }
    /// What the page says instead of titles, and what its first button does.
    fn pc_note(&mut self, text: &str, act: &str) {
        self.pc.again = None;
        let had = self.data.insert("pc-note".into(), json!({"text":text,"act":act})).is_some();
        // The focus stays where the viewer put it, also on the tabs.
        // Nothing stood below the header yet: whoever did not move in it gets the note's button.
        let below = self.rows.len() == 1 && self.rows[0].at == tab_on(&self.rows[0]);
        let (at, tab, button) = (if below { 1 } else { self.at.min(1) }, self.rows[0].at, self.rows.get(1).map_or(0, |r| r.at));
        self.rows = crate::model::rows(&self.data, Pc);
        self.rows[0].at = tab.min(self.rows[0].items.len() - 1);
        self.at = at.min(self.rows.len() - 1);
        if had && self.rows.len() > 1 {
            self.rows[1].at = button.min(self.rows[1].items.len() - 1)
        }
    }
    pub(super) fn ask_plex(&mut self) {
        self.pc.poll = None;
        self.pc_get("status", "/plex/status");
        if self.pc.pending.is_empty() && get(&self.data, "pc-note")["act"] == "cancel" {
            self.pc.poll = Some(Instant::now() + Duration::from_secs(2))
        }
    }
    /// The libraries are the words of the PC page's header: they are asked for on Home, so the header goes there in one move.
    pub(super) fn pc_ahead(&mut self) {
        let cfg = get(&self.data, "settings");
        if !self.panel_mode() && self.page != Pc && crate::model::dynamic(cfg) && !self.data.contains_key("pc-sections") {
            self.request("libraries", "/plex/sections", None)
        }
    }
    pub(super) fn open_pc(&mut self) {
        self.pc.poll = None;
        if self.data.remove("pc-note").is_some() {
            self.rows = crate::model::rows(&self.data, Pc);
            self.at = 1.min(self.rows.len() - 1);
            self.rows[0].at = tab_on(&self.rows[0])
        }
        self.pc.query.clear();
        self.pc.scroll = 0.;
        self.pc.goal = 0.;
        self.pc.rail = 0.;
        self.clear_stage();
        self.pc_get("sections", "/plex/sections")
    }
    /// The page is open again as it was left: the library is asked once more, and the titles and the focus stay meanwhile.
    pub(super) fn renew_pc(&mut self) {
        // Said while the service was starting, which is over: the page loads as on its first opening.
        if get(&self.data, "pc-note")["act"] == "start" && !self.starting() {
            return self.open_pc();
        }
        self.pc.query.clear();
        self.rebuild();
        self.pc_get("sections", "/plex/sections")
    }
    /// The PC is asked to look for new files. What it finds comes by itself while the page is open.
    fn sync_pc(&mut self) {
        self.say("Looking for new files on the PC…");
        self.request("sync", "/plex/refresh", Some(json!({})));
        if self.page == Pc && !self.data.contains_key("pc-note") {
            self.pc.again = Some((Instant::now() + Duration::from_secs(4), 4))
        }
    }
    #[cfg(feature = "diagnostics")]
    pub(super) fn pc_soon(&mut self) {
        if let Some((at, _)) = &mut self.pc.again {
            *at = Instant::now()
        }
    }
    /// Reads the library on screen again while the PC looks for new files; what is shown stays until then.
    pub(super) fn resync_pc(&mut self) {
        let Some((at, left)) = self.pc.again else { return };
        if self.page != Pc || !self.pc.query.is_empty() {
            self.pc.again = None;
            return;
        }
        if Instant::now() < at || !self.pc.pending.is_empty() || !self.menus.is_empty() {
            return;
        }
        self.pc.again = (left > 1).then(|| (at.max(Instant::now()) + Duration::from_secs(8), left - 1));
        self.pc.fresh.clear();
        self.read_fresh(true)
    }
    /// What was typed is searched for in every library.
    pub(super) fn search_pc(&mut self, words: String) {
        if self.page != Pc {
            return;
        }
        if self.data.contains_key("pc-note") {
            return self.say("The PC cannot be searched now");
        }
        self.pc.again = None;
        self.empty_pc(String::new());
        let url = format!("/plex/search?query={}", encode(&words));
        self.pc.query = words;
        self.pc_get("items", &url)
    }
    /// BACK on what a search found leads to the first library, not out of the page.
    pub(super) fn leave_search(&mut self) -> bool {
        if self.pc.query.is_empty() {
            return false;
        }
        let Some(Library(k)) = libraries(&self.data).into_iter().next().map(|t| t.action) else { return false };
        self.select_library(k, false);
        true
    }
    /// Another library: the stage waits for its first title instead of showing one that is not in it.
    fn clear_stage(&mut self) {
        self.pc.stage = None;
        self.pc.poster = Default::default()
    }
    fn read_fresh(&mut self, new: bool) {
        let start = self.pc.fresh.len();
        let size = list(get(&self.data, "pc-items")).len().saturating_sub(start).clamp(48, PAGE);
        let library = encode(strv(get(&self.data, "pc-library")));
        // While the PC looks for new files the service must not answer from what it kept.
        let new = if new { "&fresh=1" } else { "" };
        self.pc_get("fresh", &format!("/plex/items?section={library}&start={start}&size={size}{new}"))
    }
    /// The page without titles, for what is asked for next.
    fn empty_pc(&mut self, library: String) {
        self.clear_stage();
        self.pc.query.clear();
        self.pc.last_row = 2;
        self.data.insert("pc-library".into(), json!(library));
        self.data.remove("pc-items");
        self.data.remove("pc-more");
        self.rows = crate::model::rows(&self.data, Pc);
        self.at = 1.min(self.rows.len() - 1);
        self.rows[0].at = tab_on(&self.rows[0]);
        self.pc.scroll = 0.;
        self.pc.goal = 0.;
    }
    fn select_library(&mut self, k: String, more: bool) {
        let start = if more {
            list(get(&self.data, "pc-items")).len()
        } else {
            0
        };
        if !more {
            self.empty_pc(k.clone())
        }
        self.pc_get(
            "items",
            &format!("/plex/items?section={}&start={start}&size=48", encode(&k)),
        );
    }
    pub(super) fn pc_action(&mut self, a: Action) {
        if matches!(a, PcSync) {
            return self.sync_pc();
        }
        if self.page != Pc {
            return;
        }
        match a {
            PcLink(true) => {
                self.pc.poll = None;
                self.pc.cancel();
                let k = format!("pc-link-{}", self.pc.generation);
                self.request(&k, "/plex/link", Some(json!({})));
                if self.wait.contains(&k) {
                    self.pc.pending = k;
                    self.pc_note("Getting a Plex sign-in code…", "cancel")
                }
            }
            PcLink(false) => {
                self.pc.poll = None;
                self.pc.cancel();
                self.pc_note(UNLINKED, "link")
            }
            // Without the arrow the page's own Home leads back to the launcher's.
            Library(k) if self.leads_home() && self.data.contains_key("pc-items") && get(&self.data, "pc-library") == k.as_str() && matches!(&self.rows[0].items[0].action, Library(first) if *first == k) => self.go(Home),
            Library(k) => self.select_library(k, false),
            MorePc if self.pc.idle() => {
                self.select_library(strv(get(&self.data, "pc-library")).into(), true)
            }
            PcSeries(k, title) => {
                self.data.insert("pc-title".into(), json!(title));
                self.data.remove("pc-episodes");
                self.data.remove("pc-season");
                if episode_view(&self.data).is_empty() {
                    self.data.insert("pc-series".into(), json!(k));
                    self.show(Options(Section::PcEpisodes))
                } else {
                    let card = self.rows[self.at].selected().filter(|t| matches!(t.action, PcSeries(..)));
                    let cover = card.map_or(String::new(), |t| t.icon.clone());
                    // What the library says about it: the large picture, the text and the year.
                    let own = k.rsplit('/').next().unwrap_or("");
                    let known = list(get(&self.data, "pc-items")).iter().find(|v| number(&v["key"]) == own).cloned().unwrap_or_default();
                    // Opened without its card: the photo of an episode must not stand in for the poster.
                    let cover = if cover.is_empty() { strv(&known["poster"]).to_owned() } else { cover };
                    self.data.insert("selection".into(), json!({"catalog":"pc","initialId":k,"title":self.data["pc-title"],"cover":cover,"poster":large_poster(&cover),"banner":known["art"],
                        "description":known["summary"],"year":known["year"],"format":"Series"}));
                    self.data.insert("pc-series".into(), json!(k));
                    for old in ["detail", "pending-season", "still-page"] {
                        self.data.remove(old);
                    }
                    self.title_history.clear();
                    self.title_hero = Default::default();
                    self.episode_scroll = 0.;
                    self.show(Episodes)
                }
                self.ask_episodes()
            }
            PcTitle(key) if link(&key) && self.pc.idle() => {
                self.say("Opening…");
                self.pc_get("play", &format!("/plex/native?key={key}"));
                self.pc.chosen = key;
                // What follows it plays after it, also from the next season.
                if self.menus.last().is_some_and(|m| matches!(m.kind, Options(Section::PcEpisodes) | Episodes)) {
                    let keys = list(get(&self.data, "pc-episodes")).iter().map(|e| number(&e["key"])).filter(|k| link(k));
                    self.pc.next = keys.skip_while(|k| *k != self.pc.chosen).skip(1).take(200).collect()
                }
            }
            _ => {}
        }
    }
    /// The episodes of the open series: one Plex knows, or one put together from file names.
    pub(super) fn ask_episodes(&mut self) {
        self.episodes_as("episodes")
    }
    fn episodes_as(&mut self, kind: &str) {
        let k = strv(get(&self.data, "pc-series")).to_owned();
        if let Some(key) = k.strip_prefix("show/") {
            return self.pc_get(kind, &format!("/plex/episodes?show={key}"));
        }
        let (lib, k) = match k.split_once('/').filter(|(lib, _)| link(lib)) {
            Some((lib, k)) => (encode(lib), k.to_owned()),
            None => (encode(strv(get(&self.data, "pc-library"))), k),
        };
        self.pc_get(kind, &format!("/plex/episodes?section={lib}&group={}", encode(&k)));
    }
    /// The next season of the open series, or the one before.
    pub(super) fn turn_season(&mut self, dir: i32) {
        let (all, now) = seasons(&self.data);
        let all: Vec<Value> = all.into_iter().map(Value::from).collect();
        let Some(next) = cycle(&all, &json!(now), dir) else { return };
        self.data.insert("pc-season".into(), next);
        self.episode_scroll = 0.;
        self.season_turned()
    }
    pub(super) fn season_turned(&mut self) {
        for m in self.menus.iter_mut().filter(|m| m.kind == Episodes) {
            m.refresh(&self.data);
            m.words = None
        }
    }
    /// A film can have ended meanwhile: what was watched is read once more, under the list that stays.
    pub(super) fn renew_episodes(&mut self) {
        if self.page == Pc && self.pc.idle() && self.data.contains_key("pc-episodes") && self.menus.iter().any(|m| matches!(m.kind, Options(Section::PcEpisodes) | Episodes)) {
            self.episodes_as("renew")
        }
    }
    /// Closes an episode panel that will not get its list.
    pub(super) fn drop_episodes(&mut self) {
        if self.page == Pc && !self.data.contains_key("pc-episodes") {
            self.menus
                .retain(|m| !matches!(m.kind, Options(Section::PcEpisodes) | Episodes));
            self.hits.clear()
        }
    }
    pub(super) fn pc_reply(&mut self, k: &str, result: Result<Value, String>) -> bool {
        if self.page != Pc || self.pc.pending != k {
            return false;
        }
        self.pc.pending.clear();
        let Ok(mut v) = result else {
            if k.starts_with("pc-sections-") {
                self.data.remove("pc-sections");
                if self.starting() {
                    self.pc_note("The TV is still starting. Your libraries appear in a moment.", "start");
                    return true;
                }
                self.pc_note("Could not load your Plex libraries. Is the PC on?", "");
                // It may also be that no Plex account is linked.
                self.ask_plex();
                return true;
            }
            if k.starts_with("pc-link-") {
                self.pc_note("Could not get a Plex sign-in code.", "link");
                return true;
            }
            if k.starts_with("pc-status-") {
                if get(&self.data, "pc-note")["act"] == "cancel" {
                    self.pc_note("Could not check the Plex code.", "")
                }
                return true;
            }
            if k.starts_with("pc-renew-") {
                return false;
            }
            if k.starts_with("pc-episodes-") {
                self.drop_episodes();
                self.say("Could not load the episodes. Choose the show to retry.");
                return true;
            }
            if k.starts_with("pc-play-") {
                self.say("Could not open this title. The PC or its Plex server did not answer.");
                return true;
            }
            if k.starts_with("pc-fresh-") {
                // Said once, not at each of the next tries.
                self.pc.again = None
            }
            self.say(if self.pc.query.is_empty() { "Could not load the PC library. Choose the library to retry." } else { "Could not search the PC. Try again" });
            return true;
        };
        if k.starts_with("pc-link-") {
            match v["code"].as_str().filter(|c| !c.is_empty()) {
                Some(code) => {
                    self.pc_note(&format!("Enter {code} at plex.tv/link."), "cancel");
                    self.pc.poll = Some(Instant::now() + Duration::from_secs(2))
                }
                None => self.pc_note("Could not get a Plex sign-in code.", "link"),
            }
        } else if k.starts_with("pc-status-") {
            let waiting = get(&self.data, "pc-note")["act"] == "cancel";
            if v["linked"] == true {
                if waiting {
                    self.open_pc()
                }
            } else if !waiting {
                match v["linking"]["code"].as_str() {
                    // Left while it waited: the code still counts.
                    Some(code) => {
                        self.pc_note(&format!("Enter {code} at plex.tv/link."), "cancel");
                        self.pc.poll = Some(Instant::now() + Duration::from_secs(2))
                    }
                    None => self.pc_note(UNLINKED, "link"),
                }
            } else if v["linking"].is_null() || v["linking"] == false {
                self.pc_note("The Plex code expired.", "code")
            } else {
                self.pc.poll = Some(Instant::now() + Duration::from_secs(2))
            }
        } else if k.starts_with("pc-sections-") {
            self.data.remove("pc-note");
            self.data.insert("pc-sections".into(), v["sections"].take());
            let libs = libraries(&self.data);
            if let Some(Tile {
                action: Library(k), ..
            }) = libs.iter().find(|t| t.checked).or_else(|| libs.first())
            {
                // Coming back to the same library: the posters stay, and fresh ones replace them when they arrive.
                if !list(get(&self.data, "pc-items")).is_empty() && get(&self.data, "pc-library") == k.as_str() {
                    self.pc.fresh.clear();
                    self.rebuild();
                    self.read_fresh(false)
                } else {
                    // The titles come by themselves: whoever is on the tabs stays there.
                    let (at, tab, tool) = (self.at, self.rows[0].at, self.rows[0].selected().map(|t| t.action.clone()));
                    // On the tab that is on they may go into the titles.
                    let on = self.rows[0].selected().is_some_and(|t| t.checked) && crate::model::dynamic(get(&self.data, "settings"));
                    self.select_library(k.clone(), false);
                    if at == 0 && !on {
                        self.at = 0;
                        // The same word or button: the libraries that came stand before it.
                        let same = self.rows[0].items.iter().position(|t| Some(&t.action) == tool.as_ref());
                        self.rows[0].at = same.unwrap_or(tab.min(self.rows[0].items.len().saturating_sub(1)))
                    }
                }
            } else {
                self.pc_note("No libraries were found.", "")
            }
        } else if k.starts_with("pc-items-") || k.starts_with("pc-fresh-") {
            let items = v["items"].take();
            let more = items.as_array().is_some_and(|a| !a.is_empty());
            let whole = list(&items).len() == PAGE;
            let total = v["total"].as_u64().unwrap_or(0);
            let mut all = if k.starts_with("pc-fresh-") {
                Value::Array(std::mem::take(&mut self.pc.fresh))
            } else {
                self.data.remove("pc-items").unwrap_or(json!([]))
            };
            if let (Some(out), Value::Array(batch)) = (all.as_array_mut(), items) {
                out.extend(batch);
            }
            let read = list(&all).len();
            if k.starts_with("pc-fresh-") && whole && read < list(get(&self.data, "pc-items")).len() && (read as u64) < total {
                if let Value::Array(all) = all {
                    self.pc.fresh = all
                }
                self.read_fresh(false);
                return false;
            }
            self.data.insert(
                "pc-more".into(),
                json!(more && total > read as u64),
            );
            self.data.insert("pc-items".into(), all);
            // New files come first: the focus stays on its title, not on its place.
            let on = self.rows[self.at].selected().map(|t| t.action.clone()).filter(|a| k.starts_with("pc-fresh-") && matches!(a, PcTitle(_) | PcSeries(..)));
            self.rebuild();
            let place = on.and_then(|a| self.rows.iter().enumerate().skip(1).find_map(|(i, r)| r.items.iter().position(|t| t.action == a).map(|j| (i, j))));
            if let Some((i, j)) = place {
                self.at = i;
                self.rows[i].at = j
            }
        } else if k.starts_with("pc-episodes-") || k.starts_with("pc-renew-") {
            // Quick Settings or the input picker may be open over the panel.
            if self
                .menus
                .iter()
                .any(|m| matches!(m.kind, Options(Section::PcEpisodes) | Episodes))
            {
                // The title page takes its large picture from the first episode.
                let first = &v["items"][0];
                self.data.insert("detail".into(), json!({"result":{"title":{"banner":first["art"]}}}));
                self.data.insert("pc-episodes".into(), v["items"].take());
                let next = v["next"].as_u64().unwrap_or(0) as usize;
                for m in &mut self.menus {
                    let old = m.current().selected().map(|t| (t.action.clone(), t.id));
                    m.refresh(&self.data);
                    m.words = None;
                    if m.kind == Episodes {
                        let r = m.page_mut();
                        r.at = r.items.iter().position(|t| old == Some((t.action.clone(), t.id))).unwrap_or(0)
                    }
                    // On the first episode that was not watched, unless the viewer moved already.
                    if m.kind == Options(Section::PcEpisodes) && m.current().at == 0 {
                        let r = m.page_mut();
                        r.at = next.min(r.items.len().saturating_sub(1))
                    }
                }
            }
        } else if k.starts_with("pc-play-") {
            if v["plex"]["ratingKey"] != self.pc.chosen {
                return false;
            }
            let action = self
                .menus
                .last()
                .map_or_else(|| self.rows[self.at].selected(), |m| m.current().selected());
            if !matches!(action.map(|t|&t.action),Some(PcTitle(id)) if *id==self.pc.chosen) {
                return false;
            }
            if !self.pc.next.is_empty() && v["aurora"].is_object() {
                v["aurora"]["next"] = json!(self.pc.next);
            }
            self.request(
                "launch",
                "/launch",
                Some(json!({"id":"com.aurora.pcplayer","params":v,"returnToPc":true})),
            )
        }
        true
    }
    pub(super) fn pc_move(&mut self, k: Key) -> bool {
        // The note's buttons stand side by side in every theme.
        let railed = railed(&self.rows);
        let cinema = railed && theme(get(&self.data, "settings")) == "cinema" && !self.data.contains_key("pc-note");
        let on_rail = railed && self.at == 1;
        let col = self.rows[self.at].at;
        match k {
            Key::Up | Key::Down if cinema && on_rail => {
                let r = &mut self.rows[1];
                if matches!(k, Key::Up) && col == 0 {
                    self.at = 0;
                } else {
                    r.at = step(
                        col,
                        if matches!(k, Key::Up) { -1 } else { 1 },
                        r.items.len(),
                    )
                }
            }
            Key::Right if on_rail && cinema && self.rows.len() > 2 => {
                self.at = self.pc.last_row.clamp(2, self.rows.len() - 1);
                self.rows[self.at].at = 0
            }
            Key::Left if self.at >= 2 && cinema && col == 0 => {
                self.pc.last_row = self.at;
                self.at = 1;
            }
            Key::Up if self.at == 2 && cinema => self.at = 0,
            Key::Down if self.at == 0 && cinema && self.rows.len() > 2 => self.at = 2,
            // The card straight above or below; the bar and the grid have different columns.
            Key::Up | Key::Down => {
                let next = step(
                    self.at,
                    if matches!(k, Key::Up) { -1 } else { 1 },
                    self.rows.len(),
                );
                let Some(j) = self.nearest_hit(next).filter(|_| self.at != 0 && next != 0) else {
                    return false;
                };
                if next == self.at {
                    return false;
                }
                self.rows[next].at = j;
                self.at = next
            }
            _ => return false,
        }
        true
    }
    /// The visible item of a row whose centre is closest to the one under focus.
    fn nearest_hit(&self, row: usize) -> Option<usize> {
        let now = Focus::Body(self.at, self.rows[self.at].at);
        let center = |q: &Rect| q[0] + q[2] / 2.;
        let from = self
            .hits
            .iter()
            .find(|(_, f)| *f == now)
            .map(|(q, _)| center(q))?;
        self.hits
            .iter()
            .filter_map(|(q, f)| match f {
                Focus::Body(i, j) if *i == row && *j < self.rows[row].items.len() => {
                    Some(((center(q) - from).abs(), *j))
                }
                _ => None,
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, j)| j)
    }
}
