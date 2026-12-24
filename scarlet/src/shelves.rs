//! The rows of the Anime page the viewer changed (another genre or studio, or none), and the titles they do not want to see.
use super::*;
use crate::settings::{faint, row};
use std::borrow::Cow;

/// The rows that can change: the name in the site's answer (what is new since the last visit comes from the viewer's own list), its place in the
/// settings with its lists of genres and studios, and its usual title.
pub(crate) const SLOTS: [(&str, [&str; 3], &str); 5] = [
    ("releases", ["row-releases", "genres-releases", "studios-releases"], "New since your last visit"),
    ("latest_aired", ["row-latest", "genres-latest", "studios-latest"], "Latest episodes"),
    ("trending", ["row-trending", "genres-trending", "studios-trending"], "Trending"),
    ("new_on_site", ["row-new", "genres-new", "studios-new"], "New arrivals"),
    ("upcoming", ["row-upcoming", "genres-upcoming", "studios-upcoming"], "Coming soon"),
];
const MOST: usize = 5;
const STUDIOS: [&str; 30] = [
    "A-1 Pictures", "Bones", "Brain's Base", "CloverWorks", "David Production", "Doga Kobo", "GoHands", "J.C.STAFF", "Kinema Citrus", "Kyoto Animation",
    "LIDENFILMS", "Lerche", "MADHOUSE", "MAPPA", "OLM", "P.A. Works", "Pierrot", "Production I.G", "Science SARU", "Shaft", "Silver Link.", "Studio DEEN", "Studio Ghibli",
    "Sunrise", "TMS Entertainment", "Toei Animation", "Trigger", "ufotable", "White Fox", "Wit Studio",
];
pub(crate) enum Slot {
    /// As the site has it.
    Own,
    Off,
    /// Its title and what the service was asked for, once it answered.
    Other(String, Vec<Value>),
}
fn chosen<'a>(d: &'a Data, slot: &str) -> &'a Value {
    &get(d, "settings")["animeShelves"][slot]
}
/// Genres or studios of this row; none is as if nothing was chosen.
fn wanted(v: &Value) -> bool {
    v["by"] != "off" && !list(&v["of"]).is_empty()
}
fn names(v: &Value) -> String {
    list(&v["of"]).iter().map(strv).collect::<Vec<_>>().join(" · ")
}
pub(crate) fn slot(d: &Data, id: &str) -> Slot {
    let v = chosen(d, id);
    if v["by"] == "off" {
        return Slot::Off;
    }
    if !wanted(v) {
        return Slot::Own;
    }
    let got = &get(d, &format!("shelf-{id}"))["result"];
    let same = got["by"] == v["by"] && got["of"] == v["of"];
    Slot::Other(names(v), if same { list(&got["items"]).to_vec() } else { vec![] })
}
/// Two names at most, the others as a number: where there is little room.
pub(crate) fn short(name: &str) -> String {
    let all: Vec<_> = name.split(" · ").collect();
    if all.len() < 3 { name.into() } else { format!("{} +{}", all[..2].join(" · "), all.len() - 2) }
}
/// Lists whose rows cannot be moved.
pub(crate) fn fixed(key: &str) -> bool {
    matches!(key, "anime-rows" | "anime-hidden") || key.starts_with("genres-") || key.starts_with("studios-")
}
/// The title of a row in the bar of Gallery, or none when it is off.
pub(crate) fn label(d: &Data, id: &str, own: &str) -> Option<String> {
    let v = chosen(d, id);
    match () {
        _ if v["by"] == "off" => None,
        _ if wanted(v) => Some(short(&names(v))),
        _ => Some(own.into()),
    }
}
/// Without the titles the viewer hid. Borrowed as long as there are none.
pub(crate) fn seen<'a>(d: &Data, page: Page, values: &'a [Value]) -> Cow<'a, [Value]> {
    let hidden = list(&get(d, "settings")["animeHidden"]);
    let gone = |v: &Value| hidden.iter().any(|h| h["id"] == v["anime_id"]);
    if page != Anime || hidden.is_empty() || !values.iter().any(gone) {
        return Cow::Borrowed(values);
    }
    Cow::Owned(values.iter().filter(|v| !gone(v)).cloned().collect())
}
pub(crate) fn hidden(d: &Data, id: &str) -> bool {
    list(&get(d, "settings")["animeHidden"]).iter().any(|h| h["id"] == id)
}
/// The settings pages behind "Rows of the page" and "Hidden anime".
pub(crate) fn pages(d: &Data, id: &str) -> Option<Vec<Tile>> {
    if id == "anime-hidden" {
        let mut v: Vec<_> = list(&get(d, "settings")["animeHidden"])
            .iter()
            .map(|h| {
                let mut t = Tile::new(strv(&h["title"]), HideAnime(strv(&h["id"]).into(), String::new(), false));
                (t.about, t.glyph, t.note) = ("OK shows it again.".into(), "hidden", "Hidden".into());
                t
            })
            .collect();
        if v.is_empty() {
            let mut none = Tile::new("No anime is hidden", Say("Hold OK on an anime and choose “Hide this anime”".into()));
            (none.about, none.glyph) = ("Hold OK on an anime to hide it.".into(), "media-info");
            v.push(none)
        }
        return Some(v);
    }
    if id == "anime-rows" {
        return Some(
            SLOTS
                .iter()
                .map(|(k, [page, ..], title)| {
                    let v = chosen(d, k);
                    let mut t = Tile::new(title, Sub(page));
                    (t.id, t.glyph) = (page, "apps");
                    t.note = if v["by"] == "off" { "Off".into() } else if wanted(v) { short(&names(v)) } else { "As it is".into() };
                    t.about = match *k {
                        "releases" => "New episodes of what you watch.",
                        "latest_aired" => "Just out on the site.",
                        "trending" => "What many watch now.",
                        "new_on_site" => "New on the site.",
                        _ => "Not out yet.",
                    }
                    .into();
                    t
                })
                .collect(),
        );
    }
    let (slot, [_, genres, studios], title) = SLOTS.iter().find(|s| s.1.contains(&id))?;
    let v = chosen(d, slot);
    if id == *genres || id == *studios {
        let (by, all) = if id == *genres { ("genre", crate::filters::ANIME_GENRES) } else { ("studio", &STUDIOS[..]) };
        let of = if v["by"] == by { list(&v["of"]) } else { &[] };
        return Some(
            all.iter()
                .map(|name| {
                    let on = of.iter().any(|x| x == name);
                    let mut next: Vec<Value> = of.iter().filter(|x| *x != name).cloned().collect();
                    if !on {
                        next.push(json!(name))
                    }
                    let mut t = Tile::new(name, Shelf(slot, if next.is_empty() { Value::Null } else { json!({"by":by,"of":next}) }));
                    (t.id, t.toggle, t.checked, t.glyph) = (name, true, on, if by == "genre" { "spark" } else { "picture" });
                    faint(t, !on && of.len() >= MOST, "Five at most: switch another one off first.")
                })
                .collect(),
        );
    }
    let mark = |on: bool| if on { "✓" } else { "" };
    let many = |by: &str| if v["by"] == by && wanted(v) { short(&names(v)) } else { "›".into() };
    let own = !wanted(v) && v["by"] != "off";
    let mut first = row("shelf.own", Shelf(slot, Value::Null)).note(mark(own));
    first.title = (*title).into();
    Some(vec![
        first,
        row("shelf.genres", Show(Options(Section::Page(genres)))).note(&many("genre")),
        row("shelf.studios", Show(Options(Section::Page(studios)))).note(&many("studio")),
        row("shelf.off", Shelf(slot, json!({"by":"off"}))).note(mark(v["by"] == "off")),
    ])
}
impl Shell {
    /// Asks for the rows by genre or studio: those that are not there yet, or all of them once more.
    pub(super) fn read_shelves(&mut self, again: bool, headers: bool) {
        let host = catalog_prefs(&self.data, Anime)["host"].clone();
        for (id, ..) in SLOTS {
            let (key, want) = (format!("shelf-{id}"), chosen(&self.data, id));
            let got = &get(&self.data, &key)["result"];
            if !wanted(want) || self.wait.contains(&key) || !again && got["by"] == want["by"] && got["of"] == want["of"] {
                continue;
            }
            let body = json!({"kind":"shelf","by":want["by"],"of":want["of"],"host":host,"headers":headers});
            let sent = want.clone();
            if self.svc.request(&key, "/catalog/anime", Some(body)) {
                self.data.insert(format!("sent-{key}"), sent);
                self.wait.insert(key);
            }
        }
    }
    /// One of those rows did not come: without a word, and not asked for in a circle.
    pub(super) fn shelf_failed(&mut self, key: &str) {
        // What was asked for, which need not be what is chosen by now.
        let sent = get(&self.data, &format!("sent-{key}")).clone();
        let old = &get(&self.data, key)["result"];
        if old["by"] != sent["by"] || old["of"] != sent["of"] {
            self.data.insert(key.into(), json!({"failed":true,"result":{"by":sent["by"],"of":sent["of"],"items":[]}}));
        }
        if self.page == Anime {
            self.read_shelves(false, false)
        }
    }
    /// The page opens again: a row that did not come is asked for once more.
    pub(super) fn forget_failed_shelves(&mut self) {
        for (id, ..) in SLOTS {
            let key = format!("shelf-{id}");
            if get(&self.data, &key)["failed"] == true {
                self.data.remove(&key);
            }
        }
    }
    pub(super) fn set_shelf(&mut self, slot: &str, v: Value) {
        let mut all = get(&self.data, "settings")["animeShelves"].clone();
        if !all.is_object() {
            all = json!({})
        }
        if v.is_null() {
            all.as_object_mut().unwrap().remove(slot);
        } else {
            all[slot] = v
        }
        self.save_settings(json!({"animeShelves":all}));
        self.anime_rows()
    }
    /// Hides a title of the Anime page everywhere but in Search, or shows it again.
    pub(super) fn hide_anime(&mut self, id: String, title: String, hide: bool) {
        let mut all = list(&get(&self.data, "settings")["animeHidden"]).to_vec();
        all.retain(|h| h["id"] != id.as_str());
        if hide {
            all.insert(0, json!({"id":id,"title":title}));
            all.truncate(500)
        }
        self.save_settings(json!({"animeHidden":all}));
        self.say(if hide { "Hidden. Anime tab settings has the list" } else { "Shown again" });
        self.anime_rows()
    }
    fn anime_rows(&mut self) {
        if self.page != Anime {
            return;
        }
        self.read_shelves(false, false);
        self.rebuild()
    }
}
