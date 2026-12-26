//! The keyboard belongs to the GLES surface. No system keyboard or separate app.
use super::*;
const COLS: usize = 10;
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
/// In place of the letters and numbers, where a password is typed.
const SYMBOLS: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~€£§°";
/// The keys beside the title stand after all others: Caps where a name is typed (its note is "On" while capitals stay on), Symbols and
/// Show where a password is.
fn below(r: &Row) -> usize {
    r.items.iter().position(|t| t.title == "Caps").unwrap_or(r.items.len())
}
pub(crate) fn keyboard(data: &Data) -> Row {
    let naming = data.get("keyboard-for");
    let kind = naming.map_or("", |n| strv(&n["for"]));
    let numbers = kind == "address";
    let mut keys: Vec<_> = if numbers { "1234567890." } else { LETTERS }.chars().map(|c| Tile::new(&c.to_string(), TypeKey)).collect();
    for label in ["Space", "Erase", "Clear", if naming.is_some() { "Done" } else { "Search" }] {
        if !numbers || label != "Space" {
            keys.push(Tile::new(label, TypeKey))
        }
    }
    if naming.is_some() && !numbers {
        keys.push(Tile::new("Caps", TypeKey))
    }
    if naming.is_some_and(typing::exact) {
        keys.push(Tile::new("Symbols", TypeKey))
    }
    if kind == "wifi" {
        keys.push(Tile::new("Show", TypeKey))
    }
    let title = naming.map_or("Search", typing::title);
    let of = naming.map_or("", |n| strv(&n["ssid"]));
    Row::new(&if of.is_empty() { title.to_owned() } else { format!("{title} of {of}") }, keys)
}
pub(super) fn draw(
    g: &mut Gpu,
    r: &Row,
    query: &str,
    hits: &mut Vec<(Rect, Focus)>,
    progress: f32,
) {
    let y = 232. + (1. - progress) * 48.;
    let low = below(r);
    let high = 248. + 92. * low.div_ceil(COLS) as f32;
    g.glass([238., y, 1444., high], 38.);
    hits.push(([238., y, 1444., high], Focus::Card));
    g.text(&r.title, [295., y + 28., 1300. - 134. * (r.items.len() - low) as f32, 66.], 40, WHITE, false);
    let has = |title: &str| r.items.iter().any(|t| t.title == title);
    // A password shows its last letter only, unless one asks for all of it.
    let hidden;
    let query = if has("Show") && !query.is_empty() {
        let n = query.chars().count();
        hidden = "•".repeat(n - 1) + &query[query.char_indices().last().unwrap().0..];
        &hidden
    } else {
        query
    };
    g.rect([295., y + 110., 1328., 78.], 24., SOFT);
    let mut tail = query;
    while !tail.is_empty() && g.measure(tail, 31) > 1250. {
        tail = &tail[tail.chars().next().unwrap().len_utf8()..]
    }
    g.text(
        if query.is_empty() {
            if r.title == "Search" { "Enter a title" } else if has("Show") || has("Hide") { "Enter the password" } else if low < 36 { "Enter an address" } else { "Enter a name" }
        } else {
            tail
        },
        [320., y + 112., 1270., 72.],
        31,
        if query.is_empty() { SUB } else { WHITE },
        false,
    );
    let caps = r.items.get(low).map(|t| t.note == "On");
    let exact = r.items.len() > low + 1;
    let small = caps.is_none_or(|caps| if exact { !caps } else { !typing::capital(query, caps) });
    for (i, t) in r.items.iter().enumerate() {
        let rect = if i >= low {
            [1501. - 134. * (i - low) as f32, y + 28., 122., 66.]
        } else {
            [
                295. + (i % COLS) as f32 * 134.,
                y + 222. + (i / COLS) as f32 * 92.,
                122.,
                78.,
            ]
        };
        let on = r.at == i && !g.unlit;
        if on {
            g.focus(rect, 20.)
        } else {
            g.leaf(rect, 20.)
        }
        let lower = (small && t.title.len() == 1).then(|| t.title.to_lowercase());
        g.text(
            lower.as_deref().unwrap_or(&t.title),
            rect,
            if t.title.chars().count() == 1 { 30 } else { 22 },
            if on { INK } else { WHITE },
            true,
        );
        // A line under Caps while it is on: a second white key would look like a second focus.
        if i == low && caps == Some(true) {
            g.rect([rect[0] + 38., rect[1] + 52., 46., 4.], 2., if on { INK } else { WHITE })
        }
        hits.push((rect, Focus::Option(0, i)))
    }
}
impl Shell {
    pub(super) fn search_key(&mut self, k: Key) {
        let row = &mut self.menus.last_mut().unwrap().groups[0];
        let at = row.at;
        let low = below(row);
        match k {
            Key::Down if at >= low => row.at = COLS - 1,
            // From the right: Caps, Symbols, Show.
            Key::Left if at >= low => row.at = (at + 1).min(row.items.len() - 1),
            Key::Right if at >= low => row.at = (at - 1).max(low),
            Key::Up if at >= low => {}
            Key::Up if at < COLS && row.items.len() > low => row.at = low,
            Key::Ok if at == low => {
                let caps = &mut row.items[low].note;
                *caps = if caps.is_empty() { "On".into() } else { String::new() }
            }
            Key::Ok if at > low => {
                let title = match row.items[at].title.as_str() { "Symbols" => "Letters", "Letters" => "Symbols", "Show" => "Hide", _ => "Show" };
                row.items[at].title = title.into();
                if at == low + 1 {
                    let keys = if title == "Letters" { SYMBOLS } else { LETTERS };
                    for (t, c) in row.items.iter_mut().zip(keys.chars()) {
                        t.title = c.to_string()
                    }
                }
            }
            Key::Left if !at.is_multiple_of(COLS) => row.at -= 1,
            Key::Right if at % COLS + 1 < COLS && at + 1 < low => row.at += 1,
            Key::Down if at / COLS < (low - 1) / COLS => row.at = (at + COLS).min(low - 1),
            Key::Up if at >= COLS => row.at -= COLS,
            Key::Back => self.back(),
            Key::Ok if at + 1 == low && self.data.contains_key("keyboard-for") => self.typed(),
            Key::Ok if at + 1 == low => {
                let q = strv(get(&self.data, "query")).trim().to_owned();
                if q.is_empty() {
                    return self.say("Enter a title");
                }
                self.menus.clear();
                self.slide = 0.;
                let view = get(&self.data, "browse");
                let mut filters = if (view["section"] == "Search" || view["section"] == "Discover")
                    && view["filters"].is_object()
                {
                    view["filters"].clone()
                } else {
                    json!({})
                };
                filters["q"] = json!(q);
                self.data.insert("filter-draft".into(), filters);
                self.browse("Search")
            }
            Key::Ok => {
                let naming = self.data.get("keyboard-for").map(typing::limit);
                let exact = self.data.get("keyboard-for").is_some_and(typing::exact);
                let field = if naming.is_some() { "name-draft" } else { "query" };
                let mut q = strv(get(&self.data, field)).to_owned();
                let caps = row.items.get(low).is_some_and(|t| t.note == "On");
                match row.items[at].title.as_str() {
                    "Erase" => {
                        q.pop();
                    }
                    "Clear" => q.clear(),
                    _ if q.chars().count() >= naming.unwrap_or(90) => return,
                    "Space" => q.push(' '),
                    key if exact && !caps || naming.is_none() => q.push_str(&key.to_lowercase()),
                    key if exact => q.push_str(key),
                    key => typing::push(&mut q, key, caps),
                }
                self.data.insert(field.into(), json!(q));
            }
            _ => {}
        }
    }
}
// Select only rendered cards. The header, footer and provider-filtered
// entries must never become playable candidates.
pub(super) fn pick(rows: &[Row], seed: u64) -> Option<(usize, usize)> {
    let cards = rows.iter().enumerate().skip(1).flat_map(|(r, row)| {
        row.items
            .iter()
            .enumerate()
            .filter_map(move |(c, t)| matches!(t.action, Detail(_)).then_some((r, c)))
    });
    let n = cards.clone().count();
    if n == 0 {
        return None;
    }
    let mixed = seed.wrapping_mul(0x9e3779b97f4a7c15);
    cards
        .clone()
        .nth(((mixed as u128 * n as u128) >> 64) as usize)
}
// Keep title metadata from visited service pages without retaining response bodies.
pub(super) fn remember(index: &mut Vec<Value>, cards: &[Value]) {
    let mut seen = HashSet::new();
    let mut fresh = Vec::new();
    for card in cards.iter().take(1400) {
        let id = strv(&card["key"]);
        if id.is_empty() || !seen.insert(id) {
            continue;
        }
        let mut item = json!({});
        for key in [
            "key",
            "title",
            "cover",
            "banner",
            "season_year",
            "format",
            "average_score",
            "season",
            "anime",
            "genres",
            "votes",
        ] {
            if !card[key].is_null() {
                item[key] = card[key].clone()
            }
        }
        fresh.push(item)
    }
    index.retain(|v| !seen.contains(strv(&v["key"])));
    index.extend(fresh);
    if index.len() > 1400 {
        index.drain(..index.len() - 1400);
    }
}
pub(super) fn local_results(d: &Data, filters: &Value, offset: u64) -> Value {
    let data = &get(d, "tv")["result"];
    let q = strv(&filters["q"]).trim().to_lowercase();
    let mut seen = HashSet::new();
    let mut matches: Vec<_> = list(&data["rows"])
        .iter()
        .flat_map(|r| list(&r["items"]))
        .chain(
            ["trending", "latest_aired", "new_on_site", "upcoming"]
                .iter()
                .flat_map(|k| list(&data[*k])),
        )
        .chain(list(get(d, "tv-index")))
        .chain(list(&get(d, "list-tv")["items"]))
        .chain(list(&get(d, "list-tv")["recent"]))
        .filter(|v| {
            let id = strv(&v["key"]);
            !id.is_empty()
                && (v["anime"] != true || catalog_prefs(d, Tv)["showAnime"] == true)
                && (q.is_empty()
                    || ["english", "original"]
                        .iter()
                        .any(|k| strv(&v["title"][*k]).to_lowercase().contains(&q)))
                && (filters["format"].is_null() || v["format"] == filters["format"])
                && (filters["genre"].is_null() || list(&v["genres"]).contains(&filters["genre"]))
                && (filters["year"].is_null()
                    || v["season_year"] == filters["year"]
                    || v["season_year"]
                        .as_u64()
                        .is_some_and(|n| Some(n) == strv(&filters["year"]).parse().ok()))
                && seen.insert(id)
        })
        .collect();
    if let Some(k) = match strv(&filters["sort"]) {
        "Top rated" => Some("average_score"),
        "Most votes" => Some("votes"),
        "Newest" => Some("season_year"),
        _ => None,
    } {
        matches.sort_by(|a, b| {
            if k == "season_year" {
                return year(&b[k]).cmp(&year(&a[k]));
            }
            b[k].as_f64()
                .unwrap_or_default()
                .total_cmp(&a[k].as_f64().unwrap_or_default())
        })
    }
    let total = matches.len();
    let values: Vec<_> = matches.into_iter().skip(offset as usize).take(35).collect();
    json!({"results":values,"total":total})
}

// Fetch only one saved series at a time. Leaving the grid drops the remaining
// work with the browse state, and a late reply cannot update a newer section.
pub(super) fn schedule(d: &Data) -> Value {
    let saved = get(d, "list-tv");
    let mut seen = HashSet::new();
    let mut requests = Vec::new();
    let prefs = catalog_prefs(d, Tv);
    for card in list(&saved["recent"]).iter().chain(list(&saved["items"])) {
        let key = strv(&card["key"]);
        if !key.starts_with("tv-")
            || (card["anime"] == true && prefs["showAnime"] != true)
            || !seen.insert(key)
        {
            continue;
        }
        requests.push(json!({"kind":"detail","id":key,"season":card["season"],"single":true,"api":false,"host":prefs["host"]}));
    }
    requests.reverse();
    Value::Array(requests)
}
pub(super) fn next_schedule(view: &mut Value, reply: Option<&Value>) -> Option<Value> {
    if let Some(response) = reply {
        let title = &response["title"];
        let season = title["season"].as_u64().unwrap_or(1);
        let mut cards = view["dated"]
            .take()
            .as_array_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        for ep in list(&response["episodes"]) {
            let (Some(date), Some(n)) = (
                ep["date"].as_str().filter(|d| !d.is_empty()),
                ep["n"].as_u64(),
            ) else {
                continue;
            };
            if !title.is_object() {
                break;
            }
            let mut card = json!({"n":n,"slot":format!("{date} · S{season} E{n}"),"season":season});
            for k in [
                "key",
                "title",
                "cover",
                "banner",
                "format",
                "average_score",
                "season_year",
                "anime",
            ] {
                card[k] = title[k].clone()
            }
            cards.push(card)
        }
        cards.sort_by(|a, b| strv(&b["slot"]).cmp(strv(&a["slot"])));
        cards.truncate(140);
        view["dated"] = Value::Array(cards);
    }
    let query = view["queue"].as_array_mut()?.pop();
    if query.is_none() {
        let cards = view["dated"].take();
        view["result"] = json!({"items":cards});
    }
    query
}
