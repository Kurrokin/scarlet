//! The keyboard belongs to the GLES surface. No system keyboard or separate app.
use super::*;
const COLS: usize = 10;
pub(crate) fn keyboard(data: &Data) -> Row {
    let naming = data.get("keyboard-for");
    let mut keys: Vec<_> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
        .chars()
        .map(|c| Tile::new(&c.to_string(), TypeKey))
        .collect();
    for label in ["Space", "Erase", "Clear", if naming.is_some() { "Done" } else { "Search" }] {
        keys.push(Tile::new(label, TypeKey))
    }
    Row::new(naming.map_or("Search", typing::title), keys)
}
pub(super) fn draw(
    g: &mut Gpu,
    r: &Row,
    query: &str,
    hits: &mut Vec<(Rect, Focus)>,
    progress: f32,
) {
    let y = 232. + (1. - progress) * 48.;
    g.glass([238., y, 1444., 616.], 38.);
    hits.push(([238., y, 1444., 616.], Focus::Card));
    g.text(&r.title, [295., y + 28., 1300., 66.], 40, WHITE, false);
    g.rect([295., y + 110., 1330., 78.], 24., SOFT);
    let mut tail = query;
    while !tail.is_empty() && g.measure(tail, 31) > 1250. {
        tail = &tail[tail.chars().next().unwrap().len_utf8()..]
    }
    g.text(
        if query.is_empty() {
            if r.title == "Search" { "Enter a title" } else { "Enter a name" }
        } else {
            tail
        },
        [320., y + 112., 1270., 72.],
        31,
        if query.is_empty() { SUB } else { WHITE },
        false,
    );
    for (i, t) in r.items.iter().enumerate() {
        let rect = [
            295. + (i % COLS) as f32 * 134.,
            y + 222. + (i / COLS) as f32 * 92.,
            122.,
            78.,
        ];
        let on = r.at == i;
        if on {
            g.focus(rect, 20.)
        } else {
            g.leaf(rect, 20.)
        }
        g.text(
            &t.title,
            rect,
            if i < 36 { 30 } else { 22 },
            if on { INK } else { WHITE },
            true,
        );
        hits.push((rect, Focus::Option(0, i)))
    }
}
impl Shell {
    pub(super) fn search_key(&mut self, k: Key) {
        let row = &mut self.menus.last_mut().unwrap().groups[0];
        let at = row.at;
        match k {
            Key::Left if !at.is_multiple_of(COLS) => row.at -= 1,
            Key::Right if at % COLS + 1 < COLS => row.at += 1,
            Key::Down if at + COLS < row.items.len() => row.at += COLS,
            Key::Up if at >= COLS => row.at -= COLS,
            Key::Back => self.back(),
            Key::Ok if at == 39 && self.data.contains_key("keyboard-for") => self.typed(),
            Key::Ok if at == 39 => {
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
                let field = if naming.is_some() { "name-draft" } else { "query" };
                let mut q = strv(get(&self.data, field)).to_owned();
                match at {
                    37 => {
                        q.pop();
                    }
                    38 => q.clear(),
                    _ if q.chars().count() >= naming.unwrap_or(90) => return,
                    36 => q.push(' '),
                    _ if naming.is_some() => typing::push(&mut q, &row.items[at].title),
                    _ => q.push_str(&row.items[at].title.to_lowercase()),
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
