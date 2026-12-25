//! The wallpapers (tv/wallpapers.js): Bing's daily picture, a gallery of 4K ones, favourites, a rotation, and an English name for each.
use crate::{base::{after, cancel, civil, lock, random, sleep, spawn, unix_ms}, http::encode, log, net::{self, Ask, Url}, settings::re, store::{self, list}};
use regex_lite::Regex;
use serde_json::{json, Value};
use std::{collections::{BTreeSet, HashSet}, fs, path::{Path, PathBuf}, sync::{Mutex, OnceLock}};

const BING: &str = "https://www.bing.com";
const ARCHIVE: &str = "https://bing.npanuhin.me";
const TRANSLATOR: &str = "https://api.mymemory.translated.net/get";
const MARKETS: [&str; 14] = ["en-US", "en-GB", "en-CA", "en-AU", "en-IN", "fr-CA", "de-DE", "fr-FR", "es-ES", "it-IT", "pt-BR", "ja-JP", "zh-CN", "en-SG"];
const EDITIONS: [&str; 8] = ["US-en", "GB-en", "CN-zh", "JP-ja", "IN-en", "DE-de", "FR-fr", "BR-pt"];
const IMPORT: usize = 50;
const MOST: usize = 150;
fn is_id(id: &str) -> bool {
    re!(r"^\d{8}(?:-[a-z0-9-]{1,96})?$").is_match(id)
}
/// "OHR.SomePlace_EN-US123": the picture's own name.
fn image_name(name: &str) -> Option<String> {
    re!(r"(?i)^OHR\.([a-z\d_-]{1,100})_(?:[a-z]{2}-[a-z]{2}|ROW)\d+$").captures(name).map(|m| m[1].to_owned())
}
fn rules() -> &'static [(&'static str, Regex); 3] {
    static R: OnceLock<[(&str, Regex); 3]> = OnceLock::new();
    R.get_or_init(|| {
        let r = |words: &str, other: &str| Regex::new(&format!(r"(?i)\b(?:{words})\b|{other}")).unwrap();
        [("animals", r("animals?|wildlife|birds?|eagles?|owls?|penguins?|puffins?|flamingos?|hummingbirds?|cranes?|herons?|kingfishers?|turkeys?|ducks?|swans?|whales?|dolphins?|seals?|otters?|turtles?|octopus|fish|jellyfish|butterfl(?:y|ies)|bees?|wolves?|wolf|fox(?:es)?|bears?|elephants?|lions?|tigers?|cheetahs?|leopards?|deer|reindeer|elk|moose|giraffes?|zebras?|horses?|pandas?|koalas?|monkeys?|apes?|porcupines?|squirrels?|frogs?|rabbits?", "動物|ペンギン|野生动物|企鹅|大象|熊猫|野生鸟")),
         ("city", r("city|cities|cityscape|town|village|urban|skyline|streets?|skyscrapers?|architecture|cathedrals?|castles?|palaces?|bridges?|temples?|mosques?|churches?|buildings?|rooftops?|market square|monuments?|plaza|lighthouses?", "都市|大聖堂|街並み|古城|城市|天际线|大桥")),
         ("nature", r("nature|landscapes?|mountains?|forests?|woodlands?|trees?|rivers?|lakes?|waterfalls?|oceans?|coasts?|beach(?:es)?|islands?|deserts?|dunes?|canyons?|valleys?|glaciers?|national park|meadows?|flowers?|volcano(?:es)?|reefs?|rocks?|aurora|northern lights|buttes?|peaks?|fjords?|caves?|sunsets?|sunrises?|autumn|dawn|cliffs?|waves?|gardens?", "自然|山脈|森林|滝|渓谷|海岸|荒漠|雪山|湖泊"))]
    })
}
fn foreign(t: &str) -> bool {
    t.chars().any(|c| matches!(c, '\u{400}'..='\u{4ff}' | '\u{600}'..='\u{6ff}' | '\u{900}'..='\u{97f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}'))
}
/// "Place (© Name)" and "Title · Place · © Name": the words, and whose picture it is.
fn credit(t: &str) -> (&str, &str) {
    let Some(at) = t.find('©') else { return (t.trim(), "") };
    let words = t[..at].trim_end().trim_end_matches('(').trim_end().trim_end_matches('·').trim_end();
    (words.trim(), &t[words.len()..])
}
fn tidy(t: &str) -> String {
    let t = t.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '：' | '·' | ',' | '，' | '-')).trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ':' | '：' | '·'));
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn cut(t: &str, n: usize) -> String {
    t.chars().take(n).collect()
}
#[derive(Clone, Default, Debug, PartialEq)]
struct Item {
    id: String,
    key: String,
    date: String,
    name: String,
    market: String,
    title: String,
    copyright: String,
    category: String,
    favorite: bool,
    english: bool,
    tries: u64,
}
impl Item {
    fn new(date: &str, name: &str, market: &str, title: &str, owner: &str) -> Option<Self> {
        let name = re!(r"(?i)_(?:UHD|\d+x\d+)\.jpg$").replace(name, "").into_owned();
        let own = image_name(&name).filter(|_| date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()))?;
        let key = own.to_lowercase();
        let short = re!("_+").replace_all(&key, "-").chars().take(96).collect::<String>();
        let mut i = Self { id: format!("{date}-{short}"), key, date: date.into(), name, market: market.into(), title: cut(title, 240), copyright: cut(owner, 420), ..Self::default() };
        i.category = i.sort_in();
        i.speak();
        Some(i)
    }
    fn read(v: &Value) -> Option<Self> {
        let t = |k: &str| v[k].as_str().unwrap_or("").to_owned();
        let own = image_name(&t("name")).filter(|_| is_id(&t("id")))?;
        let key = Some(t("key")).filter(|k| !k.is_empty()).unwrap_or_else(|| own.to_lowercase());
        let mut i = Self { id: t("id"), key, date: t("date"), name: t("name"), market: t("market"), title: t("title"), copyright: t("copyright"), category: t("category"),
            favorite: v["favorite"] == true, english: v["english"] == true, tries: v["tries"].as_u64().unwrap_or(0) };
        if !i.english {
            i.speak()
        }
        Some(i)
    }
    fn json(&self) -> Value {
        let mut v = json!({"id":self.id,"key":self.key,"date":self.date,"name":self.name,"market":self.market,"title":self.title,"copyright":self.copyright,"category":self.category,"favorite":self.favorite});
        if self.english {
            v["english"] = json!(true)
        }
        if self.tries > 0 {
            v["tries"] = json!(self.tries)
        }
        v
    }
    /// The name of its file, which is English everywhere.
    fn words(&self) -> String {
        let own = image_name(&self.name).unwrap_or_default();
        let apart = re!(r"([a-z])([A-Z0-9])").replace_all(&own, "$1 $2").replace(['_', '-'], " ");
        let t = tidy(&re!(r"\b(?:19|20)?\d\d\b").replace_all(&apart, ""));
        if t.is_empty() { "Wallpaper".into() } else { t }
    }
    fn sort_in(&self) -> String {
        let t = format!("{} {} {}", self.words(), self.title, credit(&self.copyright).0);
        rules().iter().find(|r| r.1.is_match(&t)).map_or("others", |r| r.0).into()
    }
    /// The text of an English edition is its name; anything else waits for its translation.
    fn speak(&mut self) {
        self.title = tidy(&self.title);
        let place = credit(&self.copyright).0.to_owned();
        if !self.market.to_lowercase().starts_with("en-") || foreign(&self.title) || foreign(&place) {
            return;
        }
        if nameless(&self.title) {
            self.title = if place.is_empty() { self.words() } else { place }
        }
        self.english = true
    }
    fn take_text(&mut self, from: &Self) {
        (self.title, self.copyright, self.market, self.english) = (from.title.clone(), from.copyright.clone(), from.market.clone(), true);
        if self.category == "others" {
            self.category = self.sort_in()
        }
    }
    fn label(&self) -> String {
        if self.english { self.title.clone() } else { self.words() }
    }
    fn url(&self, size: &str) -> String {
        format!("{BING}/th?id={}", encode(&format!("{}_{size}.jpg", self.name)))
    }
}
fn nameless(t: &str) -> bool {
    t.is_empty() || matches!(t.to_lowercase().as_str(), "info" | "image" | "photo")
}
fn from_feed(row: &Value, market: &str) -> Option<Item> {
    let t = |k: &str| row[k].as_str().unwrap_or("");
    Item::new(t("startdate"), t("urlbase").strip_prefix("/th?id=")?, market, t("title"), t("copyright"))
}
fn from_archive(row: &Value, market: &str) -> Option<Item> {
    let t = |k: &str| row[k].as_str().unwrap_or("");
    let u = Url::parse(t("bing_url")).filter(|u| u.https && matches!(u.host.as_str(), "bing.com" | "www.bing.com" | "cn.bing.com"))?;
    let query = crate::http::pairs(u.path.strip_prefix("/th?")?);
    let id = &query.iter().find(|q| q.0 == "id")?.1;
    let detail = [t("title"), t("copyright")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
    Item::new(&t("date").replace('-', ""), id, market, if t("caption").is_empty() { t("title") } else { t("caption") }, &detail)
}
/// Whether a JPEG is at least 3840x2160, from its beginning.
fn is_4k(b: &[u8]) -> bool {
    if !b.starts_with(&[0xff, 0xd8]) {
        return false;
    }
    let two = |i: usize| b.get(i..i + 2).map(|x| usize::from(x[0]) << 8 | usize::from(x[1]));
    let mut i = 2;
    while b.get(i) == Some(&0xff) {
        let Some(&marker) = b.get(i + 1) else { return false };
        if marker == 0xff {
            i += 1;
            continue;
        }
        let Some(length) = two(i + 2).filter(|l| *l >= 2 && !matches!(marker, 0xda | 0xd9)) else { return false };
        if matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
            return two(i + 7).is_some_and(|w| w >= 3840) && two(i + 5).is_some_and(|h| h >= 2160);
        }
        i += 2 + length
    }
    false
}
fn get(url: &str, part: bool) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let headers = if part { vec![("Range", "bytes=0-65535".to_owned())] } else { vec![] };
    let mut r = net::open(Ask { headers, ms: 10_000, hops: 4, ..Ask::get(Url::parse(url).ok_or("bad address")?) })?;
    if !matches!(r.status, 200 | 206) {
        return Err(format!("HTTP {}", r.status));
    }
    if part {
        let mut b = vec![];
        r.by_ref().take(65_536).read_to_end(&mut b).map_err(|e| e.to_string())?;
        return Ok(b);
    }
    r.bytes(32 << 20)
}
fn get_json(url: &str) -> Result<Value, String> {
    serde_json::from_slice(&get(url, false)?).map_err(|_| "Not JSON".into())
}
/// The day whose picture counts now (from 7 in the morning), and when the next one begins.
fn slot(at: i64) -> (String, i64) {
    unsafe {
        let t = at / 1000;
        let mut l: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut l);
        (l.tm_hour, l.tm_min, l.tm_sec, l.tm_isdst) = (7, 0, 0, -1);
        let mut seven = l;
        if libc::mktime(&mut seven) > t {
            seven.tm_mday -= 1;
            seven.tm_isdst = -1;
            libc::mktime(&mut seven);
        }
        let key = format!("{:04}{:02}{:02}", seven.tm_year + 1900, seven.tm_mon + 1, seven.tm_mday);
        let mut next = seven;
        next.tm_mday += 1;
        next.tm_isdst = -1;
        (key, libc::mktime(&mut next) * 1000)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Rotation {
    enabled: bool,
    minutes: i64,
    category: String,
    random: bool,
    next: i64,
}
#[derive(Default)]
struct Meta {
    id: String,
    title: String,
    copyright: String,
    latest: String,
}
struct Gallery {
    items: Vec<Item>,
    removed: BTreeSet<String>,
    rotation: Rotation,
    applied: String,
    meta: Option<Meta>,
    /// The viewer took the last one away: nothing comes by itself.
    empty: bool,
    refreshing: bool,
    result: Value,
    timer: u64,
}
static GALLERY: Mutex<Option<Gallery>> = Mutex::new(None);
/// One change after the other. The gallery itself is never locked while something is fetched.
static CHANGE: Mutex<()> = Mutex::new(());
fn dir() -> PathBuf {
    store::base().join("wallpaper")
}
fn mylook() -> Option<(String, Value)> {
    let v = store::json("mylook-theme.json")["wallpaper"].clone();
    let id = v["id"].as_str().filter(|i| re!(r"^\d{8}-mylook$").is_match(i))?.to_owned();
    Some((id, v))
}
fn asset(id: &str) -> PathBuf {
    if id.ends_with("-mylook") { dir().join("mylook.uhd.jpg") } else { dir().join(format!("{id}.uhd.jpg")) }
}
fn load() -> Gallery {
    let _ = fs::create_dir_all(dir());
    // The favourites are in it: one that cannot be read is set aside before a new one is written (store.rs).
    let saved = store::json("wallpaper/library.json");
    let r = &saved["rotation"];
    let meta: Option<Value> = fs::read(dir().join("meta.json")).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let t = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_owned();
    let shown = meta.as_ref().filter(|m| is_id(&t(m, "date")) && asset(&t(m, "date")).exists()).map(|m| Meta { id: t(m, "date"), title: t(m, "title"), copyright: t(m, "copyright"), latest: t(m, "latest") });
    let mut applied = Some(t(&saved, "dailyApplied")).filter(|d| d.len() == 8).unwrap_or_default();
    if shown.as_ref().is_some_and(|m| m.latest.len() >= 8 && applied.as_str() > &m.latest[..8]) {
        applied.clear()
    }
    Gallery {
        items: list(&saved["entries"]).iter().filter_map(Item::read).collect(),
        removed: store::strings(&saved["removed"]).map(str::to_owned).collect(),
        rotation: Rotation { enabled: r["enabled"] == true, minutes: r["minutes"].as_i64().unwrap_or(30), category: r["category"].as_str().unwrap_or("all").into(), random: r["random"] == true, next: r["nextAt"].as_i64().unwrap_or(0) },
        applied,
        empty: meta == Some(Value::Null),
        meta: shown,
        refreshing: false,
        result: Value::Null,
        timer: 0,
    }
}
fn with<T>(f: impl FnOnce(&mut Gallery) -> T) -> T {
    let mut g = lock(&GALLERY);
    f(g.get_or_insert_with(load))
}
impl Gallery {
    fn persist(&self) {
        let r = &self.rotation;
        let v = json!({"entries":self.items.iter().map(Item::json).collect::<Vec<_>>(),"removed":self.removed,"rotation":{"enabled":r.enabled,"minutes":r.minutes,"category":r.category,"random":r.random,"nextAt":r.next},"dailyApplied":self.applied});
        store::save_at(&dir().join("library.json"), &format!("{v:#}"));
    }
    fn write_meta(&self) {
        let v = self.meta.as_ref().map_or(Value::Null, |m| json!({"date":m.id,"file":asset(&m.id).to_string_lossy(),"title":m.title,"copyright":m.copyright,"latest":m.latest}));
        store::save_at(&dir().join("meta.json"), &format!("{v:#}"));
    }
    fn on_screen(&self, id: &str) -> bool {
        self.meta.as_ref().is_some_and(|m| m.id == id)
    }
    fn sort(&mut self) {
        let home = market();
        self.items.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| (b.market == home).cmp(&(a.market == home))).then_with(|| a.id.cmp(&b.id)))
    }
    /// The oldest that are no favourites go when there are too many.
    fn prune(&mut self) -> Vec<String> {
        let mut over = self.items.len().saturating_sub(MOST);
        let mut gone = vec![];
        for i in (0..self.items.len()).rev() {
            if over > 0 && !self.items[i].favorite && !self.on_screen(&self.items[i].id) {
                gone.push(self.items.remove(i).id);
                over -= 1
            }
        }
        gone
    }
    fn matching(&self, category: &str) -> Vec<&Item> {
        self.items.iter().filter(|i| match category { "all" => true, "favorites" => i.favorite, c => i.category == c }).collect()
    }
    fn next(&self, category: &str, shuffle: bool, step: i64) -> Option<Item> {
        let pool = self.matching(category);
        let here = pool.iter().position(|i| self.on_screen(&i.id));
        if pool.is_empty() {
            return None;
        }
        let n = pool.len() as i64;
        let at = if shuffle {
            let r = u64::from_str_radix(&random(6), 16).unwrap_or(0) as i64;
            match here {
                Some(h) if n > 1 => (h as i64 + 1 + r % (n - 1)) % n,
                _ => r % n,
            }
        } else {
            here.map_or(if step < 0 { n - 1 } else { 0 }, |h| (h as i64 + step).rem_euclid(n))
        };
        Some(pool[at as usize].clone())
    }
    /// What is on screen has the words of its entry, also when those came later.
    fn same_words(&mut self) {
        let Some(m) = self.meta.as_mut() else { return };
        let Some(i) = self.items.iter().find(|i| i.id == m.id) else { return };
        let label = i.label();
        if m.title != label || m.copyright != i.copyright {
            (m.title, m.copyright) = (label, i.copyright.clone());
            self.write_meta()
        }
    }
    /// One entry for each picture: the one on screen, else the one in English. A favourite stays one.
    fn merge(&mut self) -> Vec<String> {
        let (mut gone, mut out) = (vec![], BTreeSet::new());
        let keys: HashSet<String> = self.items.iter().map(|i| i.key.clone()).collect();
        for key in keys {
            let group: Vec<usize> = (0..self.items.len()).filter(|i| self.items[*i].key == key).collect();
            if group.len() < 2 {
                continue;
            }
            let find = |f: &dyn Fn(&Item) -> bool| group.iter().copied().find(|i| f(&self.items[*i]));
            let keep = find(&|i| self.on_screen(&i.id)).or_else(|| find(&|i| i.english)).or_else(|| find(&|i| asset(&i.id).exists())).unwrap_or(group[0]);
            let text = find(&|i| i.english).map(|i| self.items[i].clone());
            let favorite = group.iter().any(|i| self.items[*i].favorite);
            let k = &mut self.items[keep];
            k.favorite = favorite;
            if let Some(t) = text.filter(|_| !k.english) {
                k.take_text(&t)
            }
            let id = k.id.clone();
            for i in group.into_iter().filter(|i| *i != keep) {
                let other = self.items[i].id.clone();
                if !asset(&id).exists() && asset(&other).exists() {
                    let _ = fs::rename(asset(&other), asset(&id));
                }
                out.insert(i);
                gone.push(other)
            }
        }
        // By place: an entry that is there twice under one name loses one of them, not both, and keeps its picture.
        let mut at = 0..;
        self.items.retain(|_| !at.next().is_some_and(|i| out.contains(&i)));
        gone.retain(|g| !self.items.iter().any(|i| i.id == *g));
        gone
    }
}
fn market() -> &'static str {
    store::config()["bingMarket"].as_str().unwrap_or("en-US")
}
fn delete(ids: &[String]) {
    for id in ids.iter().filter(|i| is_id(i)) {
        for end in [".uhd.jpg", ".screen.jpg", ".preview.jpg", ".splash.png"] {
            let _ = fs::remove_file(dir().join(format!("{id}{end}")));
        }
    }
}
/// The picture on screen, as Home asks for it.
pub fn current() -> Value {
    with(|g| match &g.meta {
        Some(m) => json!({"id":m.id,"url":format!("/wallpaper.jpg?size=screen&id={}", encode(&m.id)),"title":m.title,"copyright":m.copyright}),
        None => json!({"id":"","url":"","pending":!g.empty}),
    })
}
pub fn snapshot() -> Value {
    with(|g| {
        let r = &g.rotation;
        json!({"current":g.meta.as_ref().map_or("", |m| &m.id),"rotation":{"enabled":r.enabled,"minutes":r.minutes,"category":r.category,"random":r.random,"nextAt":r.next},"refreshing":g.refreshing,"refresh":g.result,
            "list":g.items.iter().map(|i| json!({"id":i.id,"date":i.date,"market":i.market,"title":i.label(),"copyright":i.copyright,"thumb":i.url("400x240"),"category":i.category,"favorite":i.favorite})).collect::<Vec<_>>()})
    })
}
/// The picture's file: the copy in the screen's size, or the 4K one. None: no such wallpaper.
pub fn file(id: &str, full: bool) -> Option<PathBuf> {
    let id = with(|g| {
        let known = |id: &str| g.on_screen(id) || g.items.iter().any(|i| i.id == id);
        if id.is_empty() { g.meta.as_ref().map(|m| m.id.clone()) } else { (known(id) || mylook().is_some_and(|r| r.0 == id)).then(|| id.to_owned()) }
    })?;
    let big = asset(&id);
    let small = screen_copy(&big);
    Some(if !full && small.exists() { small } else { big })
}
fn screen_copy(big: &Path) -> PathBuf {
    PathBuf::from(big.to_string_lossy().replace(".uhd.jpg", ".screen.jpg"))
}
/// A picture, read at half its size where that is still enough: 4K read whole and made smaller took some 100 MB for a moment.
fn half(from: impl std::io::Read) -> image::ImageResult<image::RgbImage> {
    use image::ImageDecoder;
    let mut d = image::codecs::jpeg::JpegDecoder::new(from)?;
    let (w, h) = d.dimensions();
    if w >= 3840 && h >= 2160 {
        d.scale(w.div_ceil(2) as u16, h.div_ceil(2) as u16)?;
    }
    Ok(image::DynamicImage::from_decoder(d)?.into_rgb8())
}
/// Home is 1920x1080: a copy in that size takes a quarter of the work and memory to show. Made on its own thread, once.
fn make_copy(big: PathBuf) {
    static ONE: Mutex<()> = Mutex::new(());
    spawn(move || {
        let _one = lock(&ONE);
        let small = screen_copy(&big);
        if small.exists() || !big.exists() {
            return;
        }
        let make = || -> image::ImageResult<()> {
            let next = small.with_extension("new");
            let p = half(std::io::BufReader::new(fs::File::open(&big)?))?;
            let p = if p.dimensions() == (1920, 1080) { p } else { image::DynamicImage::from(p).resize_to_fill(1920, 1080, image::imageops::FilterType::Lanczos3).into_rgb8() };
            let mut out = std::io::BufWriter::new(fs::File::create(&next)?);
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&p)?;
            std::io::Write::flush(&mut out)?;
            fs::rename(next, &small)?;
            Ok(())
        };
        if let Err(e) = make() {
            log!("wallpaper copy: {e}")
        }
    })
}
/// Shows this one: fetched first when it is not here. Only while CHANGE is held.
fn activate(id: &str, title: String, copyright: String, source: Option<String>, latest: Option<String>) -> Result<Value, String> {
    let to = asset(id);
    if !to.exists() {
        let b = get(&source.ok_or("the picture is missing")?, false)?;
        if !is_4k(&b) {
            return Err("Bing returned a non-4K image".into());
        }
        let next = to.with_extension("tmp");
        fs::write(&next, b).and_then(|()| fs::rename(&next, &to)).map_err(|e| e.to_string())?
    }
    with(|g| {
        let latest = latest.unwrap_or_else(|| g.meta.as_ref().map_or(String::new(), |m| m.latest.clone()));
        g.meta = Some(Meta { id: id.into(), title, copyright, latest });
        g.empty = false;
        g.write_meta()
    });
    make_copy(to);
    let mut v = current();
    v["ok"] = json!(true);
    Ok(v)
}
fn show(i: &Item, latest: Option<String>) -> Result<Value, String> {
    activate(&i.id, i.label(), i.copyright.clone(), Some(i.url("UHD")), latest)
}
fn schedule() {
    let (old, due) = with(|g| (std::mem::take(&mut g.timer), g.rotation.enabled.then_some(g.rotation.next)));
    cancel(old);
    let Some(due) = due else { return };
    let timer = after((due - unix_ms()).max(0) as u64, move || {
        let _one = lock(&CHANGE);
        let pick = with(|g| {
            let r = g.rotation.clone();
            (r.enabled && r.next == due).then(|| g.next(&r.category, r.random, 1).filter(|i| !g.on_screen(&i.id)))
        });
        let Some(pick) = pick else { return };
        if let Some(Err(e)) = pick.map(|i| show(&i, None)) {
            log!("wallpaper rotation: {e}")
        }
        wind();
    });
    with(|g| g.timer = timer)
}
/// The TV woke up. The timer stands still in a suspend, the time of the next picture does not.
pub fn woke() {
    check_daily();
    let _one = lock(&CHANGE);
    schedule()
}
/// The time to the next one begins again.
fn wind() {
    let on = with(|g| {
        if g.rotation.enabled {
            g.rotation.next = unix_ms() + g.rotation.minutes * 60_000;
            g.persist()
        }
        g.rotation.enabled
    });
    if on {
        schedule()
    }
}
/// {id}, {direction: 1 | -1}, {next} or {random}.
pub fn pick(b: &Value) -> Value {
    let _one = lock(&CHANGE);
    let id = b["id"].as_str().unwrap_or("");
    let r = if let Some((_, v)) = mylook().filter(|r| r.0 == id) {
        let t = |k: &str| v[k].as_str().unwrap_or("").to_owned();
        if asset(id).exists() { activate(id, t("title"), t("copyright"), None, None) } else { return json!({"ok":false}) }
    } else {
        let item = with(|g| if id.is_empty() { g.next("all", b["random"] == true, if b["direction"] == -1 { -1 } else { 1 }) } else { g.items.iter().find(|i| i.id == id).cloned() });
        let Some(i) = item else { return json!({"ok":false}) };
        show(&i, None)
    };
    match r {
        Ok(v) => {
            wind();
            v
        }
        Err(e) => {
            log!("wallpaper: {e}");
            json!({"ok":false,"error":e})
        }
    }
}
pub fn edit(b: &Value) -> Result<Value, String> {
    if b["action"] == "refresh" {
        spawn(|| {
            refresh(true);
        });
        // The page shows that it runs.
        sleep(30);
        return Ok(snapshot());
    }
    let _one = lock(&CHANGE);
    let id = b["id"].as_str().unwrap_or("");
    match b["action"].as_str().unwrap_or("") {
        "rotation" => {
            let r = &b["rotation"];
            let (Some(enabled), Some(random), Some(minutes), Some(category)) = (r["enabled"].as_bool(), r["random"].as_bool(), r["minutes"].as_i64().filter(|m| [1, 5, 15, 30, 60, 180, 360, 720, 1440].contains(m)),
                r["category"].as_str().filter(|c| ["all", "nature", "animals", "city", "others", "favorites"].contains(c))) else { return Err("Invalid wallpaper rotation".into()) };
            with(|g| {
                g.rotation = Rotation { enabled, minutes, category: category.into(), random, next: 0 };
                g.persist()
            });
            wind();
            schedule()
        }
        "favorite" => {
            let found = with(|g| {
                let f = g.items.iter_mut().find(|i| i.id == id).map(|i| i.favorite = b["favorite"] == true).is_some();
                if f {
                    g.persist()
                }
                f
            });
            if !found {
                return Ok(missing());
            }
        }
        "remove" => {
            let Some(shown) = with(|g| {
                let i = g.items.iter().position(|i| i.id == id)?;
                let i = g.items.remove(i);
                g.removed.insert(i.key);
                Some(g.on_screen(id))
            }) else { return Ok(missing()) };
            if shown {
                let next = with(|g| g.next(if g.rotation.enabled { &g.rotation.category } else { "all" }, false, 1));
                if let Some(Err(e)) = next.map(|i| show(&i, None)) {
                    log!("wallpaper replacement: {e}")
                }
                with(|g| if g.on_screen(id) {
                    g.meta = None;
                    g.empty = true;
                    g.write_meta()
                })
            }
            with(|g| g.persist());
            delete(&[id.to_owned()])
        }
        _ => return Err("Unknown wallpaper action".into()),
    }
    Ok(snapshot())
}
fn missing() -> Value {
    let mut v = snapshot();
    v["ok"] = json!(false);
    v
}

/* ---- the daily picture and the gallery ---- */
fn feed(market: &str, index: u32, size: u32) -> Result<Vec<Item>, String> {
    let v = get_json(&format!("{BING}/HPImageArchive.aspx?format=js&n={size}&idx={index}&mkt={market}"))?;
    Ok(list(&v["images"]).iter().filter_map(|r| from_feed(r, market)).collect())
}
/// Asks for several at once, `n` at a time, and keeps their order.
fn together<T: Sync, R: Send>(all: &[T], n: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = vec![];
    for part in all.chunks(n) {
        std::thread::scope(|s| {
            let h: Vec<_> = part.iter().map(|x| s.spawn(|| f(x))).collect();
            out.extend(h.into_iter().filter_map(|h| h.join().ok()))
        })
    }
    out
}
fn todays(day: &str) -> Vec<Item> {
    let home = feed(market(), 0, 3).unwrap_or_default();
    let mut today: Vec<Item> = home.iter().filter(|i| i.date == day).cloned().collect();
    if with(|g| today.iter().any(|i| !g.removed.contains(&i.key))) {
        return today;
    }
    let others: Vec<&str> = ["en-GB", "de-DE", "ja-JP"].into_iter().filter(|m| *m != market()).collect();
    today.extend(together(&others, 3, |m| feed(m, 0, 1).unwrap_or_default()).into_iter().flatten().filter(|i| i.date == day));
    if today.is_empty() { home.into_iter().filter(|i| i.date.as_str() < day).collect() } else { today }
}
/// Today's picture, once a day. True when that is done.
pub fn check_daily() -> bool {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let (day, _) = slot(unix_ms());
    if with(|g| g.applied >= day) {
        return true;
    }
    let feed = todays(&day);
    let _change = lock(&CHANGE);
    // A picture that is here already is no new one: another edition may have one of its own today.
    let chosen = with(|g| {
        let wanted: Vec<&Item> = feed.iter().filter(|i| !g.removed.contains(&i.key)).collect();
        let c = wanted.iter().find(|i| !g.items.iter().any(|x| x.key == i.key)).or(wanted.first()).copied().or(feed.first())?.clone();
        if (g.meta.is_some() || g.empty) && c.date < day {
            return None;
        }
        let removed = g.removed.contains(&c.key);
        let mut there = g.items.iter_mut().find(|x| x.key == c.key);
        if let Some(t) = there.as_mut().filter(|t| !t.english && c.english) {
            t.take_text(&c)
        }
        let there = there.map(|t| t.clone());
        let same = there.as_ref().is_some_and(|t| g.meta.as_ref().is_some_and(|m| m.id == t.id && m.latest == c.id));
        Some((c, there, removed, same))
    });
    let Some((c, there, removed, same)) = chosen else { return false };
    if !removed {
        let item = there.clone().unwrap_or_else(|| c.clone());
        if !same {
            if let Err(e) = show(&item, Some(c.id.clone())) {
                log!("daily wallpaper: {e}");
                return false;
            }
            wind()
        }
        if there.is_none() {
            with(|g| {
                g.items.push(c.clone());
                g.sort()
            })
        }
    }
    let (gone, done) = with(|g| {
        if c.date == day {
            g.applied = day.clone()
        }
        let gone = g.prune();
        g.persist();
        (gone, g.applied == day)
    });
    delete(&gone);
    done
}
/// Which of these pictures Bing really has in 4K: the first edition, and another when that one has not.
fn verified(groups: Vec<Vec<Item>>, room: usize) -> Vec<Item> {
    let mut out = vec![];
    for part in groups.chunks(6) {
        if out.len() >= room {
            break;
        }
        out.extend(together(part, 6, |g| g.iter().take(2).find(|i| get(&i.url("UHD"), true).is_ok_and(|b| is_4k(&b))).cloned()).into_iter().flatten());
    }
    out.truncate(room);
    out
}
/// By picture, English editions first: their text is the one that is kept.
fn by_picture(mut all: Vec<Item>) -> Vec<Vec<Item>> {
    all.sort_by_key(|i| !i.english);
    let mut out: Vec<Vec<Item>> = vec![];
    for i in all {
        match out.iter_mut().find(|g| g[0].key == i.key) {
            Some(g) if g.iter().any(|x| x.name == i.name) => {}
            Some(g) => g.push(i),
            None => out.push(vec![i]),
        }
    }
    out.sort_by(|a, b| b[0].date.cmp(&a[0].date));
    out
}
fn collect(history: bool) -> Result<(Option<Item>, Vec<Vec<Item>>, Vec<Item>), String> {
    let mut markets = vec![market()];
    markets.extend(MARKETS.iter().filter(|m| **m != market()));
    let asks: Vec<(&str, u32)> = markets.iter().flat_map(|m| [(*m, 0), (*m, 8)]).collect();
    let feeds = together(&asks, 7, |(m, i)| feed(m, *i, 8).unwrap_or_default());
    let first = feeds.iter().take(2).flatten().next().cloned();
    let groups = by_picture(feeds.into_iter().flatten().collect());
    if groups.is_empty() {
        return Err("Bing did not return a wallpaper feed".into());
    }
    let new = |groups: &[Vec<Item>], have: &[Item]| with(|g| groups.iter().filter(|x| !g.removed.contains(&x[0].key) && !g.items.iter().chain(have).any(|i| i.key == x[0].key)).cloned().collect::<Vec<_>>());
    let mut found = verified(new(&groups, &[]), IMPORT);
    let here = with(|g| g.items.len());
    // Bing's own feed ends after two weeks: a small monthly index knows the older ones.
    let (y, m, _) = civil(unix_ms().div_euclid(86_400_000));
    for back in 0..3 {
        if !history || here + found.len() >= IMPORT {
            break;
        }
        let months = y * 12 + i64::from(m) - 1 - back;
        let month = format!("{:04}.{:02}", months.div_euclid(12), months.rem_euclid(12) + 1);
        let old = together(&EDITIONS, 7, |e| {
            let v = get_json(&format!("{ARCHIVE}/{e}.{month}.min.json")).unwrap_or_default();
            list(&v).iter().filter_map(|r| from_archive(r, &format!("{}-{}", &e[3..], &e[..2]))).collect::<Vec<_>>()
        });
        let more = verified(new(&by_picture(old.into_iter().flatten().collect()), &found), IMPORT - here - found.len());
        found.extend(more)
    }
    Ok((first, groups, found))
}
/// Looks for new pictures. True when Bing answered.
fn refresh(history: bool) -> bool {
    if with(|g| std::mem::replace(&mut g.refreshing, true)) {
        return true;
    }
    with(|g| g.result = Value::Null);
    let r = collect(history);
    let ok = r.is_ok();
    let result = match r {
        Err(e) => {
            log!("wallpaper refresh: {e}");
            json!({ "error": e })
        }
        Ok((first, regional, found)) => {
            let _one = lock(&CHANGE);
            let (added, start) = with(|g| {
                let before = g.items.len();
                for i in found {
                    if !g.removed.contains(&i.key) && !g.items.iter().any(|x| x.key == i.key) {
                        g.items.push(i)
                    }
                }
                let added = g.items.len() - before;
                g.sort();
                for i in g.items.iter_mut().filter(|i| !i.english) {
                    if let Some(t) = regional.iter().find(|x| x[0].key == i.key).and_then(|x| x.iter().find(|t| t.english)) {
                        i.take_text(t)
                    }
                }
                g.same_words();
                let start = if g.meta.is_none() && !g.empty && !g.rotation.enabled {
                    let day = slot(unix_ms()).0;
                    let daily = first.and_then(|f| g.items.iter().find(|i| i.key == f.key && i.date <= day));
                    daily.map(|i| (i.clone(), Some(i.id.clone()))).or_else(|| g.items.iter().find(|i| i.date <= day).map(|i| (i.clone(), None)))
                } else {
                    None
                };
                (added, start)
            });
            if let Some((i, latest)) = start {
                if let Err(e) = show(&i, latest) {
                    log!("daily wallpaper: {e}")
                }
            }
            let gone = with(|g| {
                let gone = g.prune();
                g.persist();
                gone
            });
            delete(&gone);
            json!({"added":added.saturating_sub(gone.len())})
        }
    };
    with(|g| {
        g.refreshing = false;
        g.result = result
    });
    names();
    ok
}
/// "Its day's share is used up" ends the round; one name it cannot do (true) lets the others pass.
fn translate(text: &str, from: &str) -> Result<String, (String, bool)> {
    let v = get_json(&format!("{TRANSLATOR}?q={}&langpair={}", encode(&cut(text, 450)), encode(&format!("{from}|en")))).map_err(|e| (e, false))?;
    let said = cut(v["responseData"]["translatedText"].as_str().unwrap_or(""), 1000);
    let status = v["responseStatus"].as_i64().or_else(|| v["responseStatus"].as_str()?.parse().ok()).unwrap_or(0);
    if status == 429 || v["quotaFinished"] == true || said.trim_start().to_uppercase().starts_with("MYMEMORY WARNING") {
        return Err(("the translator has no more for now".into(), false));
    }
    let out = cut(&tidy(&said.replace("&#39;", "'").replace("&apos;", "'").replace("&quot;", "\"").replace("&amp;", "&")), 240);
    let mut c = out.chars();
    match c.next() {
        Some(f) if status == 200 && !foreign(&out) => Ok(f.to_uppercase().chain(c).collect()),
        _ => Err(("no translation of one name".into(), true)),
    }
}
/// What is not in English yet, a few at a time. The translator gets the caption and nothing else.
fn names() {
    static ONE: Mutex<()> = Mutex::new(());
    let Ok(_one) = ONE.try_lock() else { return };
    let mut todo: Vec<Item> = with(|g| g.items.iter().filter(|i| !i.english && i.tries < 5).cloned().collect());
    todo.sort_by_key(|i| i.tries);
    todo.truncate(20);
    let mut done = 0;
    for i in todo {
        let from = if i.market.to_lowercase().starts_with("zh") { "zh-CN".to_owned() } else { cut(&i.market, 2) };
        let (place, owner) = credit(&i.copyright);
        // What the picture shows comes over reliably; the poetic titles do not.
        let place = if place.is_empty() { Ok(String::new()) } else { translate(&tidy(place), &from) };
        let r = place.and_then(|p| if p.is_empty() && !nameless(&i.title) { translate(&i.title, &from).map(|t| (p, t)) } else { Ok((p, String::new())) });
        match r {
            Ok((place, title)) => with(|g| {
                if let Some(x) = g.items.iter_mut().find(|x| x.id == i.id && !x.english) {
                    let name = [&place, &title].into_iter().find(|t| !t.is_empty()).cloned().unwrap_or_else(|| i.words());
                    x.take_text(&Item { title: name, copyright: cut(&format!("{place}{owner}"), 420), market: i.market.clone(), ..Item::default() });
                    x.tries = 0;
                    done += 1
                }
                g.persist();
                g.same_words()
            }),
            Err((e, refused)) => {
                log!("wallpaper name: {e}");
                if !refused {
                    break;
                }
                with(|g| {
                    if let Some(x) = g.items.iter_mut().find(|x| x.id == i.id) {
                        x.tries += 1
                    }
                    g.persist()
                })
            }
        }
    }
    if done > 0 {
        log!("wallpapers: {done} names translated")
    }
}
pub fn start() {
    let gone = with(|g| {
        let gone = g.merge();
        if !gone.is_empty() {
            g.persist()
        }
        g.same_words();
        gone
    });
    if !gone.is_empty() {
        log!("wallpapers: {} that were there twice removed", gone.len());
        delete(&gone)
    }
    if let Some(m) = with(|g| g.meta.as_ref().map(|m| m.id.clone())) {
        make_copy(asset(&m))
    }
    if with(|g| g.rotation.enabled && g.rotation.next == 0) { wind() } else { schedule() }
    spawn(|| loop {
        check_daily();
        let t = unix_ms();
        sleep((slot(t).1 - t).clamp(1000, 300_000) as u64)
    });
    spawn(|| {
        sleep(10_000);
        loop {
            let few = with(|g| g.items.len() < IMPORT);
            sleep(if refresh(few) { 3_600_000 } else { 300_000 })
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn item(id: &str, name: &str) -> Item {
        Item::new(&id[..8], &format!("OHR.{name}_EN-US123"), "en-US", name, "").unwrap()
    }
    fn gallery(items: Vec<Item>) -> Gallery {
        Gallery { items, removed: BTreeSet::new(), rotation: Rotation { enabled: false, minutes: 30, category: "all".into(), random: false, next: 0 }, applied: String::new(), meta: None, empty: false, refreshing: false, result: Value::Null, timer: 0 }
    }
    #[test]
    fn names_and_kinds() {
        let i = from_feed(&json!({"startdate":"20261224","urlbase":"/th?id=OHR.SnowyOwl2024_EN-US123","title":"Info","copyright":"Snowy owl, Canada (© Somebody/Getty Images)"}), "en-US").unwrap();
        assert_eq!((i.id.as_str(), i.title.as_str(), i.category.as_str(), i.english), ("20261224-snowyowl2024", "Snowy owl, Canada", "animals", true));
        assert_eq!(credit("Title · Place · © Name"), ("Title · Place", " · © Name"));
        assert_eq!(credit("Place (© Name)"), ("Place", " (© Name)"));
        let z = from_feed(&json!({"startdate":"20261224","urlbase":"/th?id=OHR.MtFuji_ZH-CN9","title":"富士山","copyright":"日本"}), "zh-CN").unwrap();
        assert_eq!((z.english, z.label().as_str()), (false, "Mt Fuji"));
        assert_eq!(Item::read(&z.json()), Some(z));
        let a = from_archive(&json!({"bing_url":"https://bing.com/th?id=OHR.Bridge_EN-GB1_UHD.jpg","date":"2026-01-02","title":"T","caption":"C","copyright":"© X"}), "en-GB").unwrap();
        assert_eq!((a.id.as_str(), a.title.as_str(), a.category.as_str()), ("20260102-bridge", "C", "city"));
        assert!(from_archive(&json!({"bing_url":"https://evil.example/th?id=OHR.B_EN-GB1","date":"2026-01-02"}), "en-GB").is_none());
    }
    #[test]
    fn the_size_is_read_from_the_file() {
        let jpeg = |w: u16, h: u16| {
            let mut b = vec![0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 17, 8];
            b.extend(h.to_be_bytes());
            b.extend(w.to_be_bytes());
            b.extend([0; 12]);
            b
        };
        assert!(is_4k(&jpeg(3840, 2160)) && !is_4k(&jpeg(1920, 1080)) && !is_4k(b"\xff\xd8\xff") && !is_4k(b"PNG"));
    }
    #[test]
    fn next_and_twice() {
        let mut g = gallery(vec![item("20261203", "A"), item("20261202", "B"), item("20261201", "C")]);
        assert_eq!(g.next("all", false, 1).unwrap().title, "A");
        g.meta = Some(Meta { id: "20261201-c".into(), ..Meta::default() });
        assert_eq!((g.next("all", false, 1).unwrap().title.as_str(), g.next("all", false, -1).unwrap().title.as_str()), ("A", "B"));
        assert!((0..40).all(|_| g.next("all", true, 1).unwrap().title != "C"));
        assert!(g.next("favorites", false, 1).is_none());
        let mut twice = item("20261130", "A");
        twice.favorite = true;
        g.items.push(twice);
        assert_eq!(g.merge(), ["20261130-a"]);
        assert!(g.items.len() == 3 && g.items[0].favorite);
        // The same entry twice: one stays, and nothing of it is deleted.
        g.items.push(item("20261202", "B"));
        assert!(g.merge().is_empty() && g.items.len() == 3);
    }
    #[test]
    fn a_4k_picture_is_read_at_half_its_size() {
        let jpeg = |w, h| {
            let mut b = vec![];
            image::codecs::jpeg::JpegEncoder::new(&mut b).encode_image(&image::GrayImage::from_pixel(w, h, image::Luma([90]))).unwrap();
            half(&b[..]).unwrap()
        };
        let p = jpeg(3840, 2160);
        assert!(p.dimensions() == (1920, 1080) && p.get_pixel(900, 500).0.iter().all(|c| c.abs_diff(90) < 3));
        assert_eq!(jpeg(640, 480).dimensions(), (640, 480));
    }
    #[test]
    fn a_day_begins_at_seven() {
        let (key, next) = slot(1_798_101_550_000);
        let (again, _) = slot(next);
        assert!(key.len() == 8 && again > key && (1..=25 * 3_600_000).contains(&(next - 1_798_101_550_000)));
    }
}
