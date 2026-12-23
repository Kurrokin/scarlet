//! Bound the native PC browser to the same library and playback routes as Aurora.
use super::*;

/// The most titles the service gives at a time.
const PAGE: usize = 120;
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

    next: Vec<String>,
    chosen: String,
    /// The posters on screen read again, page by page, until there are as many.
    fresh: Vec<Value>,
}
impl State {
    /// Nothing the viewer asked for is on its way: at most the list behind the posters on screen is being read again.
    fn idle(&self) -> bool {
        self.pending.is_empty()
            || self.pending.starts_with("pc-fresh-")
            || self.pending.starts_with("pc-sections-")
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
        out.push(Row::new(
            "Libraries",
            vec![Tile::new("Try again", Retry), Tile::new("Settings", PcSettings)],
        ));
        return;
    }
    tabs.push(Tile::new("Settings", PcSettings));
    let mut rail = Row::new("Libraries", tabs);
    rail.at = rail.items.iter().position(|t| t.checked).unwrap_or(0);
    out.push(rail);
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
                PcSeries(key, title.into())
            } else if link(&key) {
                PcTitle(key, v["type"] == "show")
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
                PcTitle(key, false),
            ))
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
    pub(super) fn open_pc(&mut self) {
        self.pc.scroll = 0.;
        self.pc.goal = 0.;
        self.pc.rail = 0.;
        self.clear_stage();
        self.pc_get("sections", "/plex/sections")
    }
    /// The page is open again as it was left: the library is asked once more, and the titles and the focus stay meanwhile.
    pub(super) fn renew_pc(&mut self) {
        self.rebuild();
        self.pc_get("sections", "/plex/sections")
    }
    /// Another library: the stage waits for its first title instead of showing one that is not in it.
    fn clear_stage(&mut self) {
        self.pc.stage = None;
        self.pc.poster = Default::default()
    }
    fn read_fresh(&mut self) {
        let start = self.pc.fresh.len();
        let size = list(get(&self.data, "pc-items")).len().saturating_sub(start).clamp(48, PAGE);
        let library = encode(strv(get(&self.data, "pc-library")));
        self.pc_get("fresh", &format!("/plex/items?section={library}&start={start}&size={size}"))
    }
    fn select_library(&mut self, k: String, more: bool) {
        let start = if more {
            list(get(&self.data, "pc-items")).len()
        } else {
            0
        };
        if !more {
            self.clear_stage();
            self.pc.last_row = 2;
            self.data.insert("pc-library".into(), json!(k));
            self.data.remove("pc-items");
            self.data.remove("pc-more");
            self.rows = crate::model::rows(&self.data, Pc);
            self.at = 1;
            self.pc.scroll = 0.;
            self.pc.goal = 0.;
        }
        self.pc_get(
            "items",
            &format!("/plex/items?section={}&start={start}&size=48", encode(&k)),
        );
    }
    pub(super) fn pc_action(&mut self, a: Action) {
        if self.page != Pc {
            return;
        }
        match a {
            Library(k) => self.select_library(k, false),
            MorePc if self.pc.idle() => {
                self.select_library(strv(get(&self.data, "pc-library")).into(), true)
            }
            PcSeries(k, title) => {
                self.data.insert("pc-title".into(), json!(title));
                self.data.remove("pc-episodes");
                self.show(Options(Section::PcEpisodes));
                let lib = encode(strv(get(&self.data, "pc-library")));
                self.pc_get(
                    "episodes",
                    &format!("/plex/episodes?section={lib}&group={}", encode(&k)),
                );
            }
            PcTitle(key, show) if link(&key) && self.pc.idle() => {
                self.say("Opening…");
                let open = if show { "&action=open" } else { "" };
                self.pc_get("play", &format!("/plex/native?key={key}{open}"));
                self.pc.chosen = key;
                if let Some(m) = self
                    .menus
                    .last()
                    .filter(|m| m.kind == Options(Section::PcEpisodes))
                {
                    let r = m.current();
                    self.pc.next = r
                        .items
                        .iter()
                        .skip(r.at + 1)
                        .take(200)
                        .filter_map(|v| match &v.action {
                            PcTitle(k, _) => Some(k.clone()),
                            _ => None,
                        })
                        .collect();
                }
            }
            _ => {}
        }
    }
    /// Closes an episode panel that will not get its list.
    pub(super) fn drop_episodes(&mut self) {
        if !self.data.contains_key("pc-episodes") {
            self.menus
                .retain(|m| m.kind != Options(Section::PcEpisodes));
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
                self.at = 1;
                self.rows = crate::model::rows(&self.data, Pc);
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
            self.say("Could not load the PC library. Choose the library to retry.");
            return true;
        };
        if k.starts_with("pc-sections-") {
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
                    self.read_fresh()
                } else {
                    self.select_library(k.clone(), false)
                }
            } else {
                self.rows = crate::model::rows(&self.data, Pc);
                self.at = 1;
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
                self.read_fresh();
                return false;
            }
            self.data.insert(
                "pc-more".into(),
                json!(more && total > read as u64),
            );
            self.data.insert("pc-items".into(), all);
            self.rebuild();
        } else if k.starts_with("pc-episodes-") {
            // Quick Settings or the input picker may be open over the panel.
            if self
                .menus
                .iter()
                .any(|m| m.kind == Options(Section::PcEpisodes))
            {
                self.data.insert("pc-episodes".into(), v["items"].take());
                for m in &mut self.menus {
                    m.refresh(&self.data)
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
            if !matches!(action.map(|t|&t.action),Some(PcTitle(id,_)) if *id==self.pc.chosen) {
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
        let cinema = theme(get(&self.data, "settings")) == "cinema";
        let on_rail = self.at == 1;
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
