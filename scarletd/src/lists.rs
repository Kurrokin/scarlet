//! The viewer's library of TV and Anime (tv/catalog-list.js): saved titles, positions, new releases, ratings, and the search's memory of titles.
//! Never a stream's address.
use crate::{base::{after, lock}, settings::re, store::{self, list}};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, sync::Mutex};

type Table = Map<String, Value>;
fn field(kind: &str) -> &'static str {
    if kind == "tv" { "key" } else { "anime_id" }
}
fn valid(kind: &str, id: &str) -> bool {
    if kind == "tv" { re!("^(tv|movie)-[0-9]{1,12}$").is_match(id) } else { re!("^[a-z0-9-]{2,260}$").is_match(id) }
}
fn valid_mark(kind: &str, name: &str, id: &str, value: &Value) -> bool {
    let Some(n) = value.as_u64() else { return false };
    match name {
        "ratings" => n <= 10 && if kind == "tv" { re!("^(tv|movie)-[0-9]{1,12}(:s[0-9]{1,5}e[0-9]{1,6})?$").is_match(id) } else { re!("^[a-z0-9-]{2,260}(:e[0-9]{1,6})?$").is_match(id) },
        "watchedTitles" => valid(kind, id),
        _ => false,
    }
}
fn cut(v: &Value, most: usize) -> Option<Value> {
    v.as_str().map(|s| json!(s.chars().take(most).collect::<String>()))
}
fn url(v: &Value) -> Option<Value> {
    v.as_str().filter(|s| s.starts_with("https://") && s.len() <= 2048).map(|s| json!(s))
}
/// A title as it is kept: its names, pictures and year, nothing else.
fn compact(kind: &str, x: &Value) -> Result<Table, String> {
    let f = field(kind);
    let id = x[f].as_str().filter(|i| valid(kind, i)).ok_or("Invalid title")?;
    let mut out = Table::new();
    out.insert(f.into(), json!(id));
    let title: Table = ["english", "original", "romaji", "native"].iter().filter_map(|k| Some(((*k).to_owned(), cut(&x["title"][*k], 512).filter(|t| t != "")?))).collect();
    if title.is_empty() {
        return Err("Missing title".into());
    }
    out.insert("title".into(), Value::Object(title));
    let mut put = |k: &str, v: Option<Value>| if let Some(v) = v { out.insert(k.into(), v); };
    if kind == "tv" {
        put("cover", url(&x["cover"]));
        put("banner", url(&x["banner"]));
        put("anime", Some(json!(x["anime"] == true)))
    } else {
        let c = &x["cover_image"];
        let large = url(&c["large"]).or_else(|| url(&c["extra_large"]));
        put("cover_image", Some(large.map_or(json!({}), |l| json!({"large":l}))));
        put("banner_image", url(&x["banner_image"]))
    }
    put("format", cut(&x["format"], 512));
    let year = x["season_year"].as_str().filter(|y| y.len() == 4).and_then(|y| y.parse::<i64>().ok()).map(|y| json!(y));
    put("season_year", year.or_else(|| number(&x["season_year"])));
    put("season", number(&x["season"]));
    put("average_score", number(&x["average_score"]));
    Ok(out)
}
fn number(v: &Value) -> Option<Value> {
    v.is_number().then(|| v.clone())
}
/// Two values as JavaScript compares them: 5 and 5.0 are the same.
fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}
/// Where a title stood. What it does not have is left out: Aurora's page compares with what is missing, not with null.
fn spot(v: &Value) -> Value {
    Value::Object(["n", "season", "time"].iter().filter(|k| !v[**k].is_null()).map(|k| ((*k).to_owned(), v[*k].clone())).collect())
}
#[derive(Clone, Default)]
struct Shelf {
    recent: Vec<Value>,
    releases: Vec<Value>,
}
struct Library {
    state: Table,
    shelf: Shelf,
}
/// One change after the other, for both catalogs.
static LIBRARIES: Mutex<Option<HashMap<&'static str, Library>>> = Mutex::new(None);
const CHANGED: &str = "Library changed. Refresh and try again.";
const MOVED: &str = "Playback changed. Refresh and try again.";
fn load(kind: &str) -> Result<Library, String> {
    let name = format!("scarlet-list-{kind}.json");
    let mut state = json!({"revision":0,"items":[],"edits":[],"ready":false}).as_object().unwrap().clone();
    match std::fs::read(store::base().join(&name)) {
        // A damaged file is set aside (store::object), or the library would never open again.
        Ok(b) => state.extend(serde_json::from_slice::<Table>(&b).unwrap_or_else(|_| store::object(&name))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    state.insert("ready".into(), json!(true));
    let s = store::json(&format!("scarlet-shelves-{kind}.json"));
    Ok(Library { state, shelf: Shelf { recent: list(&s["recent"]).to_vec(), releases: list(&s["releases"]).to_vec() } })
}
impl Library {
    fn view(&self) -> Value {
        let mut v = self.state.clone();
        v.insert("recent".into(), json!(self.shelf.recent));
        v.insert("releases".into(), json!(self.shelf.releases));
        Value::Object(v)
    }
    fn edits(&mut self) -> &mut Vec<Value> {
        let e = self.state.entry("edits").or_insert(json!([]));
        if !e.is_array() {
            *e = json!([])
        }
        e.as_array_mut().unwrap()
    }
    fn next(&mut self) {
        let n = self.state.get("revision").and_then(Value::as_i64).unwrap_or(0);
        self.state.insert("revision".into(), json!(n + 1));
    }
    /// Whether something changed that has to be written: (the list, the shelves).
    fn change(&mut self, kind: &str, b: &Value) -> Result<(bool, bool), String> {
        let f = field(kind);
        if b["items"].is_array() {
            // Aurora's page brings its library. What was done here and it has not taken over yet must be in it, or it would be lost.
            let waits = |f: &dyn Fn(&Value) -> bool| list(self.state.get("edits").unwrap_or(&Value::Null)).iter().any(f);
            if !(b["recent"].is_array() && b["releases"].is_array()) && waits(&|o| o["progress"].is_object() || o["removeRecent"] == true) {
                return Err("Missing recent titles".into());
            }
            if ["ratings", "watchedTitles"].iter().any(|n| !b[*n].is_object() && waits(&|o| o["mark"]["field"] == *n)) {
                return Err("Missing title actions".into());
            }
            let before = self.state.clone();
            let mut shelves = false;
            if b["recent"].is_array() && b["releases"].is_array() {
                let mut s = Shelf::default();
                for x in list(&b["recent"]).iter().take(36) {
                    let mut c = compact(kind, x)?;
                    for k in ["season", "n", "time", "durationSec"] {
                        if x[k].as_f64().is_some_and(|n| n >= 0.) {
                            c.insert(k.into(), x[k].clone());
                        }
                    }
                    if x["hideContinue"] == true {
                        c.insert("hideContinue".into(), json!(true));
                    }
                    s.recent.push(Value::Object(c))
                }
                for x in list(&b["releases"]).iter().take(80) {
                    let mut c = compact(kind, x)?;
                    if x["episode"]["episode_number"].as_f64().is_some_and(|n| n > 0.) {
                        c.insert("episode".into(), json!({"episode_number":x["episode"]["episode_number"]}));
                    }
                    s.releases.push(Value::Object(c))
                }
                self.shelf = s;
                shelves = true
            }
            let items = list(&b["items"]).iter().map(|x| compact(kind, x).map(Value::Object)).collect::<Result<Vec<_>, _>>()?;
            self.state.insert("items".into(), json!(items));
            for name in ["ratings", "watchedTitles"] {
                let from = if b[name].is_object() { b[name].clone() } else { self.state.get(name).cloned().unwrap_or_default() };
                let marks: Table = from.as_object().into_iter().flatten().filter(|(k, v)| v.as_u64() != Some(0) && valid_mark(kind, name, k, v)).map(|(k, v)| (k.clone(), v.clone())).collect();
                self.state.insert(name.into(), Value::Object(marks));
            }
            // The same again: no new number, or the next change made in Scarlet would be refused.
            if self.edits().is_empty() && ["items", "ratings", "watchedTitles"].iter().all(|k| self.state.get(*k) == before.get(*k)) {
                return Ok((false, shelves));
            }
            self.edits().clear();
            self.next();
            return Ok((true, shelves));
        }
        if b["progress"].is_object() {
            let (p, before) = (&b["progress"], &b["previous"]);
            if !before.is_object() {
                return Err("Open the shared catalog first".into());
            }
            let mut card = compact(kind, p)?;
            let id = card[f].clone();
            let current = self.shelf.recent.iter().find(|x| x[f] == id).cloned().unwrap_or_default();
            if ["season", "n", "time"].iter().any(|k| !same(&current[*k], &before[*k])) {
                return Err(MOVED.into());
            }
            let seconds = |v: &Value| v.as_f64().is_some_and(|t| (0. ..=604_800.).contains(&t));
            let whole = |v: &Value, a: f64, z: f64| v.as_f64().is_some_and(|n| n.fract() == 0. && (a..=z).contains(&n));
            if !whole(&p["n"], 1., 999_999.) || !seconds(&p["time"]) || !seconds(&p["durationSec"]) || !p["season"].is_null() && !whole(&p["season"], 0., 9999.) {
                return Err("Invalid position".into());
            }
            for k in ["n", "time", "durationSec"] {
                card.insert(k.into(), p[k].clone());
            }
            let card = Value::Object(card);
            let mut previous = spot(&current);
            let mut applied = json!([]);
            let edits = self.edits();
            if let Some(i) = edits.iter().rposition(|o| o["id"] == id && (o["removeRecent"] == true || o["progress"].is_object())).filter(|i| edits[*i]["progress"].is_object()) {
                let o = edits.remove(i);
                let mut all = list(&o["applied"]).to_vec();
                all.push(spot(&o["progress"]));
                applied = json!(all[all.len().saturating_sub(8)..]);
                previous = o["previous"].clone()
            }
            edits.push(json!({"id":id,"progress":card,"previous":previous,"applied":applied}));
            self.next();
            self.shelf.recent.retain(|x| x[f] != id);
            self.shelf.recent.insert(0, card);
            self.shelf.recent.truncate(36);
            return Ok((true, true));
        }
        if b["mark"].is_object() {
            let (name, id, value) = (b["mark"]["field"].as_str().unwrap_or(""), b["mark"]["id"].as_str().unwrap_or(""), &b["mark"]["value"]);
            if !valid_mark(kind, name, id, value) {
                return Err("Invalid title action".into());
            }
            let marks = self.state.entry(name).or_insert(json!({}));
            if !marks.is_object() {
                *marks = json!({})
            }
            let marks = marks.as_object_mut().unwrap();
            let was = marks.get(id).cloned().unwrap_or(json!(0));
            if value.as_u64() == Some(0) { marks.remove(id) } else { marks.insert(id.into(), value.clone()) };
            let edits = self.edits();
            let mine = |o: &Value| o["mark"]["field"] == name && o["mark"]["id"] == id;
            let prior = edits.iter().find(|o| mine(o)).cloned();
            edits.retain(|o| !mine(o));
            let (before, applied) = prior.map_or((was, json!([])), |p| {
                let mut all = list(&p["mark"]["applied"]).to_vec();
                all.push(p["mark"]["value"].clone());
                (p["mark"]["before"].clone(), json!(all[all.len().saturating_sub(8)..]))
            });
            edits.push(json!({"mark":{"field":name,"id":id,"value":value,"before":before,"applied":applied}}));
            self.next();
            return Ok((true, false));
        }
        if let Some(id) = b["removeRecent"].as_str() {
            let c = self.shelf.recent.iter().find(|x| x[f] == id).filter(|c| ["n", "time", "season"].iter().all(|k| same(&c[*k], &b[*k]))).cloned().ok_or(MOVED)?;
            self.shelf.recent.retain(|x| x[f] != id);
            let mut o = spot(&c);
            (o["id"], o["removeRecent"]) = (json!(id), json!(true));
            self.edits().push(o);
            self.next();
            return Ok((true, true));
        }
        let add = b["add"].as_bool().ok_or("Open the shared catalog first")?;
        let item = Value::Object(compact(kind, &b["item"])?);
        let id = item[f].clone();
        let mut items = list(self.state.get("items").unwrap_or(&Value::Null)).to_vec();
        items.retain(|x| x[f] != id);
        if add {
            items.insert(0, item.clone())
        }
        self.state.insert("items".into(), json!(items));
        let edits = self.edits();
        edits.retain(|o| o["progress"].is_object() || o["mark"].is_object() || o["removeRecent"] == true || o["id"] != id);
        edits.push(json!({"id":id,"add":add,"item":item}));
        self.next();
        Ok((true, false))
    }
}
/// The library, after a change when there is one. The error is what the page shows.
pub fn update(kind: &'static str, body: Option<&Value>) -> Result<Value, String> {
    let mut all = lock(&LIBRARIES);
    let all = all.get_or_insert_default();
    if !all.contains_key(kind) {
        all.insert(kind, load(kind)?);
    }
    let l = all.get_mut(kind).unwrap();
    let Some(b) = body else { return Ok(l.view()) };
    if !same(&b["revision"], l.state.get("revision").unwrap_or(&json!(0))) {
        return Err(CHANGED.into());
    }
    // Changed on a copy: a change that cannot be kept has not happened.
    let mut next = Library { state: l.state.clone(), shelf: l.shelf.clone() };
    let (changed, shelves) = next.change(kind, b)?;
    let edits = next.edits();
    if edits.len() > 800 {
        edits.drain(..edits.len() - 800);
    }
    let text = Value::Object(next.state.clone()).to_string();
    if text.len() > 950_000 {
        return Err("Library is too large to mirror".into());
    }
    if changed && !store::save_at(&store::base().join(format!("scarlet-list-{kind}.json")), &text) {
        return Err("The library could not be saved".into());
    }
    if shelves {
        store::save_at(&store::base().join(format!("scarlet-shelves-{kind}.json")), &json!({"recent":next.shelf.recent,"releases":next.shelf.releases}).to_string());
    }
    let view = next.view();
    *l = next;
    Ok(view)
}
/// Where the hosted TV player left an episode or film that is on Continue watching.
pub fn hosted(key: &str, season: Option<i64>, n: i64, time: f64, duration: f64) -> bool {
    let Ok(s) = update("tv", None) else { return false };
    let Some(old) = list(&s["recent"]).iter().find(|x| x["key"] == key).filter(|_| time > 0. && duration > 0.) else { return false };
    let mut p = old.clone();
    (p["n"], p["time"], p["durationSec"]) = (json!(n), json!(time as i64), json!(duration as i64));
    if let Some(s) = season {
        p["season"] = json!(s)
    }
    update("tv", Some(&json!({"revision":s["revision"],"previous":{"n":old["n"],"season":old["season"],"time":old["time"]},"progress":p}))).is_ok()
}

/* ---- titles seen in the catalogs, for the search: a memory that may be lost ---- */
const TITLES: &str = "scarlet-titles.json";
const MOST: usize = 1400;
struct Titles {
    cards: Vec<Value>,
    due: bool,
}
static SEEN: Mutex<Option<Titles>> = Mutex::new(None);
fn title_card(x: &Value) -> Option<Value> {
    let key = x["key"].as_str().filter(|k| valid("tv", k))?;
    let title: Table = ["english", "original"].iter().filter_map(|k| Some(((*k).to_owned(), cut(&x["title"][*k], 256).filter(|t| t != "")?))).collect();
    if title.is_empty() {
        return None;
    }
    let mut c = json!({"key":key,"title":title,"format":if key.starts_with("tv-") { "Series" } else { "Movie" },"anime":x["anime"] == true});
    for k in ["season_year", "season", "average_score", "votes"] {
        if let Some(n) = number(&x[k]) {
            c[k] = n
        }
    }
    if let Some(y) = x["season_year"].as_str().filter(|y| y.len() == 4).and_then(|y| y.parse::<i64>().ok()) {
        c["season_year"] = json!(y)
    }
    if x["genres"].is_array() {
        c["genres"] = json!(store::strings(&x["genres"]).filter(|g| g.len() <= 64).take(16).collect::<Vec<_>>())
    }
    for k in ["cover", "banner"] {
        if x[k].as_str().is_some_and(|u| u.len() <= 512 && re!(r"^https://[^@?#\s]+$").is_match(u)) {
            c[k] = x[k].clone()
        }
    }
    Some(c)
}
fn titles<T>(f: impl FnOnce(&mut Titles) -> T) -> T {
    let mut s = lock(&SEEN);
    f(s.get_or_insert_with(|| Titles { cards: list(&store::json(TITLES)).iter().filter_map(title_card).collect(), due: false }))
}
/// `seed`: only what is new here, and only while there is room.
pub fn remember<'a>(items: impl Iterator<Item = &'a Value>, seed: bool) {
    let cards: Vec<Value> = items.filter_map(title_card).collect();
    let write = titles(|t| {
        let mut changed = false;
        for c in cards {
            let at = t.cards.iter().position(|x| x["key"] == c["key"]);
            if seed && (at.is_some() || t.cards.len() >= MOST) {
                continue;
            }
            // The last seen stand last; what was seen longest ago goes first.
            changed |= at.map(|i| t.cards.remove(i)).as_ref() != Some(&c);
            t.cards.push(c)
        }
        let over = t.cards.len().saturating_sub(MOST);
        t.cards.drain(..over);
        changed && !std::mem::replace(&mut t.due, true)
    });
    if write {
        after(3000, || {
            let text = titles(|t| {
                t.due = false;
                json!(t.cards).to_string()
            });
            store::save_at(&store::base().join(TITLES), &text);
        });
    }
}
/// Every title of a catalog's answer.
pub fn remember_page(r: &Value) {
    let groups = ["results", "trending", "latest_aired", "new_on_site", "upcoming"].iter().map(|k| &r[*k]).chain(list(&r["rows"]).iter().map(|r| &r["items"]));
    remember(groups.flat_map(list), false)
}
pub fn all_titles() -> Value {
    titles(|t| json!(t.cards))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn library() -> Library {
        Library { state: json!({"revision":3,"items":[],"edits":[],"ready":true}).as_object().unwrap().clone(), shelf: Shelf::default() }
    }
    #[test]
    fn saving_rating_and_taking_away() {
        let mut l = library();
        let t = json!({"key":"tv-1","title":{"english":"A"},"cover":"http://plain","season_year":"2020","stream":"https://secret"});
        assert_eq!(l.change("tv", &json!({"add":true,"item":t})), Ok((true, false)));
        assert_eq!(l.view()["items"], json!([{"key":"tv-1","title":{"english":"A"},"anime":false,"season_year":2020}]));
        l.change("tv", &json!({"mark":{"field":"ratings","id":"tv-1","value":7}})).unwrap();
        l.change("tv", &json!({"mark":{"field":"ratings","id":"tv-1","value":0}})).unwrap();
        assert_eq!((l.view()["ratings"].clone(), l.view()["edits"][1]["mark"]["applied"].clone()), (json!({}), json!([7])));
        assert!(l.change("tv", &json!({"mark":{"field":"ratings","id":"tv-1","value":11}})).is_err());
        l.change("tv", &json!({"add":false,"item":t})).unwrap();
        assert_eq!((l.view()["items"].clone(), l.view()["revision"].clone()), (json!([]), json!(7)));
        assert!(l.change("tv", &json!({"add":true,"item":{"key":"x-1","title":{"english":"A"}}})).is_err());
    }
    #[test]
    fn a_position_needs_the_one_before() {
        let mut l = library();
        let p = |n: i64, t: f64| json!({"key":"tv-1","title":{"english":"A"},"n":n,"season":1,"time":t,"durationSec":1000});
        l.change("tv", &json!({"previous":{},"progress":p(1, 10.)})).unwrap();
        assert_eq!(l.change("tv", &json!({"previous":{},"progress":p(1, 20.)})), Err(MOVED.into()));
        l.change("tv", &json!({"previous":{"n":1,"season":1,"time":10},"progress":p(2, 5.)})).unwrap();
        let v = l.view();
        assert_eq!((v["recent"].as_array().unwrap().len(), &v["recent"][0]["n"], v["edits"].as_array().unwrap().len()), (1, &json!(2), 1));
        assert_eq!(v["edits"][0]["applied"], json!([{"n":1,"season":1,"time":10.0}]));
        assert!(l.change("tv", &json!({"previous":{"n":2,"season":1,"time":5},"progress":p(0, 5.)})).is_err());
        l.change("tv", &json!({"removeRecent":"tv-1","n":2,"season":1,"time":5})).unwrap();
        assert!(l.shelf.recent.is_empty());
    }
    #[test]
    fn auroras_page_must_bring_what_was_done_here() {
        let mut l = library();
        let film = json!({"key":"movie-1","title":{"english":"A"},"n":1,"time":5,"durationSec":100});
        l.change("tv", &json!({"previous":{},"progress":film})).unwrap();
        // A film has no season: left out, as Aurora's page compares it.
        assert_eq!(l.view()["edits"][0]["previous"], json!({}));
        assert!(l.change("tv", &json!({"items":[]})).is_err());
        let all = json!({"items":[],"recent":[film],"releases":[]});
        assert_eq!(l.change("tv", &all), Ok((true, true)));
        let n = l.view()["revision"].clone();
        assert_eq!(l.change("tv", &all), Ok((false, true)));
        assert_eq!(l.view()["revision"], n);
        l.change("tv", &json!({"mark":{"field":"ratings","id":"movie-1","value":7}})).unwrap();
        assert!(l.change("tv", &all).is_err() && l.view()["ratings"]["movie-1"] == 7);
    }
}
