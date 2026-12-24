//! The TV catalog (tv/catalog-tv.js, adapted from Kurrokin/ReWatched, and tv/catalog-tv-api.js): the site's app API, or its public pages read
//! as data. No account and no sign-in.
use crate::{base::now, catalog::{hosts, page, word}, http::encode, net::{self, Ask, Url}, settings::re, store::{list, strings}};
use serde_json::{json, Value};

const SITES: [&str; 2] = ["watched.cx", "www.watched.cx"];
const SERVICES: [&str; 12] = ["netflix", "prime", "disney", "hbomax", "hulu", "paramount", "apple", "peacock", "starz", "amc", "discovery", "crunchyroll"];
const GENRES: [(&str, i64); 23] = [("Action", 28), ("Adventure", 12), ("Animation", 16), ("Comedy", 35), ("Crime", 80), ("Documentary", 99), ("Drama", 18), ("Family", 10751),
    ("Fantasy", 14), ("History", 36), ("Horror", 27), ("Music", 10402), ("Mystery", 9648), ("Romance", 10749), ("Science Fiction", 878), ("Thriller", 53), ("War", 10752),
    ("Western", 37), ("Action & Adventure", 10759), ("Sci-Fi & Fantasy", 10765), ("Reality", 10764), ("Kids", 10762), ("War & Politics", 10768)];
/// "tv-100001"
fn key(q: &Value) -> Result<(&'static str, i64), String> {
    let id = word(q, "id");
    let m = re!(r"^(movie|tv)-([1-9]\d{0,9})$").captures(&id).ok_or("Invalid selection")?;
    Ok((if &m[1] == "tv" { "tv" } else { "movie" }, m[2].parse().map_err(|_| "Invalid selection")?))
}
fn route(q: &Value) -> Result<String, String> {
    let kind = q["kind"].as_str().unwrap_or("");
    if matches!(kind, "home" | "anime") {
        return Ok(format!("/{kind}"));
    }
    if matches!(kind, "movies" | "shows" | "provider") {
        let place = if kind == "provider" { q["provider"].as_str().filter(|p| SERVICES.contains(p) || matches!(*p, "movies" | "shows")).ok_or("Unknown collection")? } else { kind };
        let mut p = vec![];
        if let Some(g) = GENRES.iter().find(|g| q["genre"] == g.0) {
            p.push(format!("genre={}", g.1))
        }
        let year = word(q, "year");
        if re!(r"^(19|20)\d\d$").is_match(&year) {
            p.push(format!("year={year}"))
        }
        match q["sort"].as_str() {
            Some("Top rated") => p.push("sort=vote_average.desc".into()),
            Some("Most votes") => p.push("sort=vote_count.desc".into()),
            Some("Newest") => p.push(format!("sort={}", if kind == "shows" { "first_air_date.desc" } else { "primary_release_date.desc" })),
            _ => {}
        }
        return Ok(format!("/{place}{}{}", if p.is_empty() { "" } else { "?" }, p.join("&")));
    }
    let (what, id) = key(q)?;
    let season = if q["season"].is_null() { "1".into() } else { word(q, "season") };
    if !re!(r"^\d{1,4}$").is_match(&season) {
        return Err("Invalid season".into());
    }
    match kind {
        "play" => {
            let ep = word(q, "ep");
            if !re!(r"^[1-9]\d{0,5}$").is_match(&ep) {
                return Err("Invalid episode".into());
            }
            Ok(format!("/{what}/{id}{}", if what == "tv" { format!("?s={season}&e={ep}") } else { String::new() }))
        }
        "counts" | "detail" => Ok(format!("/browse/{what}/{id}{}", if what == "tv" && !q["season"].is_null() { format!("?s={season}") } else { String::new() })),
        _ => Err("Invalid selection".into()),
    }
}
/// What a page is made of. The site sends it as data in the page's text; its code is never run.
fn parts(html: &str) -> Vec<Value> {
    let mut text = String::new();
    for part in html.split("self.__next_f.push(").skip(1) {
        let Some(end) = part.find("</script>") else { continue };
        let body = part[..end].trim_end().trim_end_matches(';').trim_end();
        let Some(body) = body.strip_suffix(')') else { continue };
        if let Ok(Value::Array(a)) = serde_json::from_str(body) {
            if a.first() == Some(&json!(1)) {
                text += a.get(1).and_then(Value::as_str).unwrap_or("")
            }
        }
    }
    let mut out = vec![];
    for line in text.split('\n') {
        // "1a:["$",…" or "1a:[["$",…", also behind other text.
        let b = line.as_bytes();
        let start = |marks: &[&str]| (0..b.len()).find(|i| b[*i] == b':' && *i > 0 && b[*i - 1].is_ascii_hexdigit() && !b[*i - 1].is_ascii_uppercase() && marks.iter().any(|m| b[*i + 1..].starts_with(m.as_bytes())));
        if let Some(v) = start(&["[\"$", "[$"]).or_else(|| start(&["[["])).and_then(|i| serde_json::from_str(&line[i + 1..]).ok()) {
            out.push(v)
        }
    }
    out
}
/// The properties of all of them, where they stand: a copy of each with all that is in it was many times the page.
fn props(parts: &[Value]) -> Vec<&Value> {
    fn visit<'a>(v: &'a Value, depth: u32, out: &mut Vec<&'a Value>) {
        if depth > 32 {
            return;
        }
        match v {
            Value::Array(a) => match a.get(3) {
                Some(p) if a[0] == "$" && (p.is_object() || p.is_array()) => {
                    out.push(p);
                    visit(&p["children"], depth + 1, out)
                }
                _ => for x in a {
                    visit(x, depth + 1, out)
                },
            },
            Value::Object(_) => visit(&v["children"], depth + 1, out),
            _ => {}
        }
    }
    let mut out = vec![];
    for v in parts {
        visit(v, 0, &mut out)
    }
    out
}
/// A text; the site writes "$1a" for a part that comes elsewhere.
fn s(v: &Value) -> &str {
    v.as_str().filter(|t| !(t.len() > 1 && t.starts_with('$') && t[1..].bytes().all(|b| b.is_ascii_alphanumeric()))).unwrap_or("")
}
fn cut(t: &str, n: usize) -> String {
    t.chars().take(n).collect()
}
fn art(v: &Value, size: &str) -> String {
    match v.as_str().unwrap_or("") {
        p if re!(r"^/[\w.-]+$").is_match(p) => format!("https://image.tmdb.org/t/p/{size}{p}"),
        p if p.starts_with("https://") => p.into(),
        _ => String::new(),
    }
}
/// A picture of an episode; IMDb's come in full size and are asked for 544 px wide.
fn still(v: &Value) -> String {
    let t = v.as_str().unwrap_or("");
    if t.starts_with('/') {
        return art(v, "w300");
    }
    if re!(r"^https://m\.media-amazon\.com/images/M/[\w@%.-]+$").is_match(t) {
        return re!(r"(?i)\._V1_[^/]*?\.(jpg|png|webp)$").replace(t, "._V1_QL80_UX544_.$1").into_owned();
    }
    img(v)
}
fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    match a {
        Value::Null => b,
        Value::String(t) if t.is_empty() => b,
        a => a,
    }
}
fn card(x: &Value, kind: &str, extra: &Value) -> Option<Value> {
    let id = x["id"].as_i64().filter(|i| *i > 0 && x["adult"] != true && x["softcore"] != true)?;
    let given = [&x["media_type"], &x["type"]].into_iter().filter_map(Value::as_str).find(|t| !t.is_empty());
    let what = given.unwrap_or(if !kind.is_empty() { kind } else if s(&x["name"]).is_empty() { "movie" } else { "tv" });
    if !matches!(what, "movie" | "tv") {
        return None;
    }
    let title = [s(&x["title"]), s(&x["name"])].into_iter().find(|t| !t.is_empty())?;
    let original = [s(&x["original_title"]), s(&x["original_name"])].into_iter().find(|t| !t.is_empty()).unwrap_or(title);
    let genres: Vec<Value> = if x["genres"].is_array() {
        list(&x["genres"]).iter().map(|g| if g["name"].is_string() { g["name"].clone() } else { g.clone() }).collect()
    } else {
        let ids = list(if x["genre_ids"].is_array() { &x["genre_ids"] } else { &x["genreIds"] });
        GENRES.iter().filter(|g| ids.contains(&json!(g.1))).map(|g| json!(g.0)).collect()
    };
    let date = [&x["release_date"], &x["first_air_date"], &x["releaseDate"]].into_iter().map(s).find(|d| !d.is_empty()).unwrap_or("");
    let score = or(&x["vote_average"], &x["rating"]).as_f64().unwrap_or(0.);
    Some(json!({"key":format!("{what}-{id}"),"title":{"english":title,"original":original},"format":if what == "tv" { "Series" } else { "Movie" },
        "cover":art(or(&extra["poster"], or(&x["poster_path"], &x["poster"])), "w342"),"banner":art(or(&extra["backdrop"], or(&x["backdrop_path"], &x["backdrop"])), "w1280"),
        "logo":art(or(&extra["logo"], &x["logo"]), "w500"),"season_year":cut(date, 4),"description":cut(s(&x["overview"]), 1350),"average_score":(score * 10.).round() as i64,
        "votes":x["vote_count"].as_i64().unwrap_or(0),"genres":genres,"language":s(or(&x["original_language"], &x["originalLanguage"])),"can_watch":true}))
}
fn cards(v: &Value, kind: &str) -> Vec<Value> {
    list(v).iter().filter_map(|x| card(x, kind, &Value::Null)).collect()
}
fn parse(q: &Value, html: &str) -> Result<Value, String> {
    let parts = parts(html);
    let all = props(&parts);
    let find = |f: &dyn Fn(&Value) -> bool| all.iter().copied().find(|p| f(p));
    match q["kind"].as_str().unwrap_or("") {
        "home" => {
            let hero = find(&|p| p["items"].is_array() && p["mediaTypes"].is_array()).ok_or("Featured titles unavailable")?;
            let trending: Vec<Value> = list(&hero["items"]).iter().enumerate().filter_map(|(i, x)| {
                let a = &hero["initialArt"][i];
                let extra = json!({"poster":a["poster"],"backdrop":or(&hero["pinnedBackdrops"][i], &a["backdrop"]),"logo":or(&hero["pinnedLogos"][i], &a["logo"])});
                card(x, hero["mediaTypes"][i].as_str().unwrap_or(""), &extra)
            }).collect();
            let mut rows = vec![];
            for p in &all {
                if !list(&p["items"]).is_empty() && p["title"].is_string() {
                    rows.push(json!({"title":p["title"],"items":cards(&p["items"], "")}))
                }
                if !list(&p["initialItems"]).is_empty() {
                    if let Some(v) = list(&p["providers"]).iter().find(|v| v["id"] == p["defaultProviderId"]) {
                        rows.push(json!({"title":format!("On {}", v["label"].as_str().unwrap_or("")),"items":cards(&p["initialItems"], p["mediaType"].as_str().unwrap_or(""))}))
                    }
                }
            }
            if trending.is_empty() || rows.is_empty() {
                return Err("No catalog".into());
            }
            let providers: Vec<Value> = html.split("<a class=\"service-rail_tile").skip(1).filter_map(|t| {
                use crate::catalog::between;
                let (name, key) = (between(t, "aria-label=\"", "\"")?, between(t, "href=\"/", "\"")?);
                let logo = between(&t[t.find("<img ")?..], "src=\"", "\"")?;
                SERVICES.contains(&key).then(|| json!({"name":name,"key":key,"logo":art(&json!(logo), "w500")}))
            }).collect();
            Ok(json!({"trending":trending,"rows":rows,"providers":providers}))
        }
        "anime" => {
            let d = &find(&|p| p["initial"]["rows"].is_array()).ok_or("Anime catalog unavailable")?["initial"];
            let headings: Vec<&str> = html.split("<h2").skip(1).filter_map(|t| crate::catalog::between(t, ">", "</h2>")).filter(|t| !t.contains('<')).collect();
            let labels = ["Trending now", "This season", "Popular", "Top rated"];
            let rows: Vec<Value> = list(&d["rows"]).iter().enumerate().map(|(i, r)| {
                let items: Vec<Value> = list(&r["media"]).iter().filter_map(|x| {
                    let m = &d["map"][x["id"].to_string()];
                    let id = m[1].as_i64().filter(|i| *i > 0)?;
                    let film = m[0] == 1;
                    let n = |v: &Value| v.as_i64().unwrap_or(0);
                    Some(json!({"key":format!("{}{id}", if film { "movie-" } else { "tv-" }),"format":if film { "Movie" } else { "Series" },"anime":true,"season":if n(&m[2]) == 0 { 1 } else { n(&m[2]) },"firstEp":n(&m[3]) + 1,
                        "title":{"english":or(&x["title"]["english"], &x["title"]["romaji"]),"original":x["title"]["romaji"]},"cover":art(&x["coverImage"]["extraLarge"], "w500"),"banner":art(&x["bannerImage"], "w500"),
                        "description":s(&x["description"]),"average_score":x["averageScore"],"season_year":x["seasonYear"],"genres":x["genres"],"can_watch":true}))
                }).collect();
                let title = headings.get(i).or(labels.get(i)).map_or_else(|| format!("Collection {}", i + 1), |t| (*t).into());
                json!({"title":title,"items":items})
            }).filter(|r| !list(&r["items"]).is_empty()).collect();
            if rows.is_empty() { Err("No mapped titles".into()) } else { Ok(json!({ "rows": rows })) }
        }
        k @ ("shows" | "movies" | "provider") => {
            let p = find(&|p| p["initialPage"]["results"].is_array()).ok_or("No matching catalog. Try other filters.")?;
            Ok(json!({"results":cards(&p["initialPage"]["results"], if k == "shows" { "tv" } else { "" }),"name":or(&p["service"]["name"], &p["service"]["label"])}))
        }
        "play" => {
            let none = Value::Null;
            let p = find(&|p| p["stream"].is_object() && p["progress"].is_object()).map_or(&none, |p| &p["stream"]);
            let fits = |u: &Value| u.as_str().is_some_and(|u| re!(r"(?i)^https://[^/\s@]+/[^\s]+$").is_match(u));
            let sources: Vec<Value> = list(&p["sources"]).iter().enumerate().filter_map(|(i, x)| {
                let url = if x.is_string() { x } else { or(&x["url"], or(&x["file"], &x["src"])) };
                let name = Some(s(&x["server"])).filter(|n| !n.is_empty()).map_or_else(|| format!("Source {}", i + 1), str::to_owned);
                let first = |a: &Value, b: &Value, other: &str| [s(a), s(b), other].into_iter().find(|t| !t.is_empty()).unwrap().to_owned();
                fits(url).then(|| json!({"url":url,"name":name,"quality":first(&x["label"], &x["quality"], "Auto"),"language":first(&x["language"], &none, "Original")}))
            }).collect();
            let tracks: Vec<Value> = list(&p["subtitles"]).iter().map(|t| (or(&t["url"], &t["src"]), t)).filter(|t| fits(t.0)).map(|(u, t)| json!({"url":u,"label":s(&t["label"]),"lang":s(&t["lang"])})).collect();
            Ok(json!({"sources":sources,"tracks":tracks}))
        }
        kind => {
            let p = find(&|p| !p["item"]["id"].is_null() && p["item"]["type"].is_string()).ok_or("Title details unavailable")?;
            let x = &p["item"];
            let mut a = card(x, "", &Value::Null).filter(|a| a["key"] == q["id"]).ok_or("Title details unavailable")?;
            let seasons: Vec<Value> = list(&x["seasons"]).iter().filter(|v| v["number"].is_i64() && v["episodeCount"].as_i64().unwrap_or(0) > 0).map(|v| json!({"n":v["number"],"name":s(&v["name"]),"count":v["episodeCount"]})).collect();
            a["episodeCount"] = json!(seasons.iter().filter_map(|s| s["count"].as_i64()).sum::<i64>());
            if kind == "counts" {
                return Ok(json!({"episodeCount":a["episodeCount"]}));
            }
            a["season"] = if p["activeSeason"].is_null() { seasons.first().map_or(json!(1), |s| s["n"].clone()) } else { p["activeSeason"].clone() };
            let active = list(&x["seasons"]).iter().find(|v| v["number"] == a["season"]);
            let mut episodes: Vec<Value> = if a["format"] == "Movie" {
                vec![json!({"n":1,"t":x["title"],"play":true})]
            } else {
                active.map_or(&[][..], |v| list(&v["episodes"])).iter().map(|e| {
                    let mut v = json!({"n":e["number"],"t":s(&e["name"]),"date":s(&e["airDate"]),"still":still(&e["still"]),"overview":cut(s(&e["overview"]), 420),"play":true});
                    if let Some(r) = e["runtime"].as_f64().filter(|r| *r > 0.) {
                        v["runtime"] = json!(r.round() as i64)
                    }
                    v
                }).collect()
            };
            if let Some(v) = active.filter(|_| episodes.is_empty()) {
                episodes = (1..=v["episodeCount"].as_i64().unwrap_or(0).min(2500)).map(|n| json!({"n":n,"t":format!("Episode {n}"),"play":true})).collect()
            }
            a["relations"] = json!(cards(&x["similar"], ""));
            a["runtime"] = x["runtime"].clone();
            let people: Vec<&Value> = list(&x["cast"]).iter().filter(|v| !s(&v["name"]).is_empty()).take(24).collect();
            a["cast"] = people.iter().map(|v| json!(s(&v["name"]))).collect();
            a["people"] = people.iter().map(|v| json!({"name":s(&v["name"]),"role":cut(s(or(&v["role"], &v["character"])), 80),"photo":art(or(&v["profile"], &v["profile_path"]), "w185")})).collect();
            a["released"] = json!(cut([&x["release_date"], &x["first_air_date"], &x["releaseDate"]].into_iter().map(s).find(|d| !d.is_empty()).unwrap_or(""), 10));
            a["tagline"] = json!(cut(s(&x["tagline"]), 200));
            Ok(json!({"title":a,"seasons":seasons,"episodes":episodes}))
        }
    }
}

/* ---- the app API: the same shapes, so nobody has to know which one answered ---- */
const API: &str = "/api/tvapp/v1";
const PROVIDERS: [(&str, &str, i64); 12] = [("netflix", "Netflix", 8), ("prime", "Prime Video", 9), ("disney", "Disney+", 337), ("hbomax", "HBO Max", 1899), ("hulu", "Hulu", 15),
    ("paramount", "Paramount+", 531), ("apple", "Apple TV+", 350), ("peacock", "Peacock", 386), ("starz", "Starz", 43), ("amc", "AMC+", 526), ("discovery", "Discovery+", 520), ("crunchyroll", "Crunchyroll", 283)];
fn img(v: &Value) -> String {
    v.as_str().filter(|u| re!(r#"^https://[\w.-]+/[^\s"'<>]+$"#).is_match(u)).unwrap_or("").into()
}
fn plain(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn api_card(t: &Value) -> Option<Value> {
    let id = t["id"].as_i64().filter(|i| *i > 0)?;
    let what = t["type"].as_str().filter(|k| matches!(*k, "movie" | "tv"))?;
    let title = Some(plain(&t["title"])).filter(|t| !t.is_empty())?;
    let is_year = |y: &str| y.len() == 4 && y.bytes().all(|b| b.is_ascii_digit());
    let meta: Vec<&str> = strings(&t["meta"]).collect();
    let year = Some(plain(&t["year"])).filter(|y| is_year(y)).or_else(|| meta.iter().copied().find(|m| is_year(m))).unwrap_or("");
    let genres: Vec<&&str> = meta.iter().filter(|m| **m != year && !matches!(m.to_lowercase().as_str(), "series" | "film" | "movie" | "tv")).take(4).collect();
    Some(json!({"key":format!("{what}-{id}"),"title":{"english":title,"original":title},"format":if what == "tv" { "Series" } else { "Movie" },"cover":img(&t["poster"]),"banner":img(&t["backdrop"]),
        "logo":img(&t["logo"]),"season_year":year,"description":cut(plain(&t["overview"]), 1350),"average_score":0,"votes":0,"genres":genres,"language":"","can_watch":true}))
}
fn api_cards(v: &Value) -> Vec<Value> {
    list(v).iter().filter_map(api_card).collect()
}
const MISSING: &str = "Not available from the Watched API";
type Get<'a> = &'a dyn Fn(&str, Option<Value>) -> Result<Value, String>;
fn api_answer(q: &Value, get: Get) -> Result<Value, String> {
    match q["kind"].as_str().unwrap_or("") {
        "home" => {
            let d = get(&format!("{API}/home"), None)?;
            let trending = api_cards(&d["hero"]);
            let rows: Vec<Value> = list(&d["rails"]).iter().map(|r| json!({"title":plain(&r["title"]),"items":api_cards(&r["items"])})).filter(|r| r["title"] != "" && !list(&r["items"]).is_empty()).collect();
            if trending.is_empty() || rows.is_empty() {
                return Err("No catalog".into());
            }
            Ok(json!({"trending":trending,"rows":rows,"providers":PROVIDERS.iter().map(|p| json!({"key":p.0,"name":p.1,"logo":""})).collect::<Vec<_>>()}))
        }
        kind @ ("movies" | "shows" | "provider") => {
            let mut p = vec![if kind == "provider" { format!("provider={}", PROVIDERS.iter().find(|p| q["provider"] == p.0).ok_or(MISSING)?.2) } else { format!("type={kind}") }];
            let (genre, year, sort) = (word(q, "genre"), word(q, "year"), word(q, "sort"));
            if !genre.is_empty() {
                let g = re!(r"\s+").replace_all(&genre.to_lowercase().replace(" & ", "-"), "-").chars().take(40).collect::<String>();
                p.push(format!("genre={}", encode(&g)))
            }
            if re!(r"^(19|20)\d\d$").is_match(&year) {
                p.push(format!("year={year}"))
            }
            match sort.as_str() {
                "" => {}
                "Top rated" => p.push("sort=rating".into()),
                "Newest" => p.push("sort=newest".into()),
                _ => return Err(MISSING.into()),
            }
            let d = get(&format!("{API}/search?{}", p.join("&")), None)?;
            let results = api_cards(&d["items"]);
            // A filter the API does not know comes back empty: the pages answer that one.
            if results.is_empty() && !(genre.is_empty() && year.is_empty() && sort.is_empty()) {
                return Err("No results from the Watched API".into());
            }
            Ok(json!({"results":results,"name":""}))
        }
        kind @ ("counts" | "detail") => {
            let (what, id) = key(q)?;
            let d = get(&format!("{API}/title/{what}/{id}"), None)?;
            let mut a = api_card(&d["title"]).filter(|a| a["key"] == q["id"]).ok_or("Title details unavailable")?;
            let seasons: Vec<Value> = list(&d["seasons"]).iter().filter(|s| s["number"].is_i64() && (1..=5000).contains(&s["count"].as_i64().unwrap_or(0))).map(|s| json!({"n":s["number"],"name":plain(&s["name"]),"count":s["count"]})).collect();
            a["episodeCount"] = json!(seasons.iter().filter_map(|s| s["count"].as_i64()).sum::<i64>());
            if kind == "counts" {
                return Ok(json!({"episodeCount":a["episodeCount"]}));
            }
            let cast: Vec<String> = strings(&d["credits"]).find(|c| c.to_lowercase().starts_with("cast:")).map_or(vec![], |c| c[5..].split(',').map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).take(12).collect());
            a["people"] = cast.iter().map(|n| json!({"name":n,"role":"","photo":""})).collect();
            a["cast"] = json!(cast);
            if !plain(&d["genre"]).is_empty() && list(&a["genres"]).is_empty() {
                a["genres"] = json!([d["genre"]])
            }
            a["relations"] = json!(api_cards(&d["similar"]));
            a["rated"] = json!(plain(&d["rating"]));
            a["extent"] = json!(plain(&d["extent"]));
            if what == "movie" {
                if let Some(m) = re!(r"^(?:(\d{1,2})h)?\s*(?:(\d{1,2})m)?$").captures(plain(&d["extent"]).trim()) {
                    let n = |i: usize| m.get(i).and_then(|x| x.as_str().parse::<i64>().ok()).unwrap_or(0);
                    if m.get(1).is_some() || m.get(2).is_some() {
                        a["runtime"] = json!(n(1) * 60 + n(2))
                    }
                }
                a["season"] = json!(1);
                let name = a["title"]["english"].clone();
                return Ok(json!({"title":a,"seasons":seasons,"episodes":[{"n":1,"t":name,"play":true}]}));
            }
            let first = seasons.first().and_then(|s| s["n"].as_i64());
            let wanted = word(q, "season").parse::<i64>().ok().or(first).unwrap_or(1);
            let season = if seasons.iter().any(|s| s["n"] == wanted) { wanted } else { first.unwrap_or(wanted) };
            a["season"] = json!(season);
            let mut episodes = std::collections::BTreeMap::<i64, Value>::new();
            let (mut n, mut pages) = (1, 1);
            while n <= pages.min(8) {
                let s = match get(&format!("{API}/title/tv/{id}/season/{season}?page={n}"), None) {
                    Ok(s) => s,
                    Err(e) if n == 1 => return Err(e),
                    Err(_) => break,        // what came stays, the rest as plain numbers
                };
                pages = s["pages"].as_i64().filter(|p| *p > 0).unwrap_or(1);
                for e in list(&s["episodes"]) {
                    let Some(k) = e["number"].as_i64().filter(|k| *k >= 0) else { continue };
                    let mut v = json!({"n":k,"t":plain(&e["title"]),"still":img(&e["still"]),"overview":cut(plain(&e["overview"]), 420),"play":true});
                    if let Some(r) = e["runtime"].as_i64().filter(|r| *r > 0) {
                        v["runtime"] = json!(r)
                    }
                    episodes.entry(k).or_insert(v);
                }
                n += 1
            }
            let count = seasons.iter().find(|s| s["n"] == season).and_then(|s| s["count"].as_i64()).unwrap_or(0).min(2500);
            for n in 1..=count {
                episodes.entry(n).or_insert_with(|| json!({"n":n,"t":format!("Episode {n}"),"play":true}));
            }
            Ok(json!({"title":a,"seasons":seasons,"episodes":episodes.into_values().collect::<Vec<_>>()}))
        }
        "play" => {
            let (what, id) = key(q)?;
            let mut target = json!({"tmdbId":id,"mediaType":what,"season":null,"episode":null});
            if what == "tv" {
                let season = if q["season"].is_null() { 1 } else { word(q, "season").parse::<i64>().ok().filter(|s| (0..=9999).contains(s)).ok_or("Invalid season")? };
                target["season"] = json!(season);
                target["episode"] = json!(word(q, "ep").parse::<i64>().ok().filter(|e| (1..=999_999).contains(e)).ok_or("Invalid episode")?)
            }
            let plan = get(&format!("{API}/play"), Some(target.clone()))?;
            let (mut sources, mut tracks) = (vec![], vec![]);
            let mut take = |stream: &Value| {
                let first = |all: &[&Value], other: &str| all.iter().map(|v| plain(v)).find(|t| !t.is_empty()).unwrap_or(other).to_owned();
                for x in list(&stream["sources"]).iter().filter(|x| !img(&x["url"]).is_empty()) {
                    sources.push(json!({"url":x["url"],"name":first(&[&x["name"], &stream["server"]], "Source"),"quality":first(&[&x["quality"]], "Auto"),"language":first(&[&x["language"], &stream["language"]], "Original"),"kind":first(&[&x["kind"], &stream["kind"]], "")}))
                }
                for t in list(&stream["subtitles"]).iter().filter(|t| !img(&t["url"]).is_empty()) {
                    if tracks.len() < 20 {
                        tracks.push(json!({"url":t["url"],"label":first(&[&t["label"], &t["language"]], ""),"lang":cut(plain(&t["language"]), 8)}))
                    }
                }
                !sources.is_empty()
            };
            let mut found = take(&plan["stream"]);
            for server in list(&plan["servers"]).iter().filter(|s| s["online"] != false && s["resolver"] == "api" && re!("(?i)^[a-z0-9_-]{1,30}$").is_match(plain(&s["id"]))) {
                if found {
                    break;
                }
                let mut ask = target.clone();
                ask["server"] = server["id"].clone();
                if let Ok(r) = get(&format!("{API}/server"), Some(ask)) {
                    found = take(&r["stream"])
                }
            }
            Ok(json!({"sources":sources,"tracks":tracks,"api":true}))
        }
        _ => Err(MISSING.into()),
    }
}
fn api(q: &Value) -> Result<Value, String> {
    let kind = q["kind"].as_str().unwrap_or("");
    // One time for all calls of a question: the pages still need some when the API fails.
    let end = now() + match kind { "play" => 20_000., "detail" => 25_000., "counts" => 12_000., _ => 15_000. };
    let mut why = String::from("No site available");
    for host in hosts(q, &SITES) {
        let get = |path: &str, body: Option<Value>| {
            let left = end - now();
            if left < 1000. {
                return Err("The Watched API is too slow".into());
            }
            let mut headers = vec![("User-Agent", "Aurora/2.6.3 (webOS TV)".to_owned()), ("Accept", "application/json".into()), ("Cache-Control", "no-cache".into())];
            if body.is_some() {
                headers.extend([("Content-Type", "application/json".into()), ("X-Watched-Provider-Routes", "1".into())])
            }
            let url = Url::parse(&format!("https://{host}{path}")).ok_or("Bad address")?;
            let r = net::fetch(Ask { method: if body.is_some() { "POST" } else { "GET" }, headers, body: body.map(|b| b.to_string().into_bytes()), ms: left.min(14_500.) as u64, limit: 4_000_000, ..Ask::get(url) })?;
            let v = r.json().unwrap_or_default();
            if (200..300).contains(&r.status) && !v.is_null() { Ok(v) } else { Err(Some(plain(&v["error"])).filter(|e| !e.is_empty()).map_or_else(|| format!("HTTP {}", r.status), str::to_owned)) }
        };
        match api_answer(q, &get) {
            Ok(mut v) => {
                v["host"] = json!(host);
                return Ok(v);
            }
            Err(e) => why = e,
        }
        if q["single"] == true || kind == "play" || now() > end - 1000. || why.contains("isn't on watched") || why.contains("Invalid") {
            break;
        }
    }
    Err(why)
}
pub fn read(q: &Value) -> Result<Value, String> {
    let kind = q["kind"].as_str().unwrap_or("");
    if q["api"] == true && matches!(kind, "home" | "movies" | "shows" | "provider" | "counts" | "detail" | "play") {
        match api(q) {
            Ok(mut v) => {
                v["via"] = json!("api");
                return Ok(v);
            }
            Err(e) if kind == "play" && e.contains("isn't on watched") => return Ok(json!({"sources":[],"tracks":[],"via":"api"})),
            Err(_) => {}
        }
    }
    let path = route(q)?;
    let mut why = String::from("No site available");
    for host in hosts(q, &SITES) {
        match page(host, &path, &SITES, "ReWatched/1.0 (webOS TV)", 14_500, 3).and_then(|(host, text)| Ok((host, parse(q, &text)?))) {
            Ok((host, mut v)) => {
                v["host"] = json!(host);
                return Ok(v);
            }
            Err(e) => why = e,
        }
        if q["single"] == true {
            break;
        }
    }
    Err(why)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn html(line: &Value) -> String {
        format!("<script>self.__next_f.push({})</script><script>self.__next_f.push([0,\"x\"])</script>", json!([1, format!("1a:{line}\n")]))
    }
    #[test]
    fn pages_are_read_as_data() {
        let hero = json!({"items":[{"id":5,"title":"Film","poster_path":"/p.jpg","vote_average":7.26,"genre_ids":[28]}],"mediaTypes":["movie"],"initialArt":[{"backdrop":"/b.jpg"}],
            "children":["$","div",null,{"title":"Row","items":[{"id":6,"name":"Show"},{"id":7,"name":"No","adult":true}]}]});
        let v = parse(&json!({"kind":"home"}), &html(&json!(["$", "main", null, hero]))).unwrap();
        assert_eq!((&v["trending"][0]["key"], &v["trending"][0]["banner"], &v["trending"][0]["average_score"], &v["trending"][0]["genres"]),
            (&json!("movie-5"), &json!("https://image.tmdb.org/t/p/w1280/b.jpg"), &json!(73), &json!(["Action"])));
        assert_eq!((v["rows"][0]["items"].as_array().unwrap().len(), &v["rows"][0]["items"][0]["key"]), (1, &json!("tv-6")));
        let item = json!({"item":{"id":9,"type":"tv","name":"S","seasons":[{"number":1,"episodeCount":3,"episodes":[{"number":1,"name":"$1b","runtime":20.4}]}]},"activeSeason":1});
        let d = parse(&json!({"kind":"detail","id":"tv-9"}), &html(&json!(["$", "main", null, item]))).unwrap();
        assert_eq!((&d["episodes"][0]["t"], &d["episodes"][0]["runtime"], &d["title"]["episodeCount"]), (&json!(""), &json!(20), &json!(3)));
        assert!(parse(&json!({"kind":"detail","id":"tv-8"}), &html(&json!(["$", "main", null, item]))).is_err());
        assert_eq!(parse(&json!({"kind":"play"}), "").unwrap(), json!({"sources":[],"tracks":[]}));
    }
    #[test]
    fn addresses() {
        assert_eq!(route(&json!({"kind":"shows","genre":"Drama","year":"2020","sort":"Newest"})).unwrap(), "/shows?genre=18&year=2020&sort=first_air_date.desc");
        assert_eq!(route(&json!({"kind":"play","id":"tv-5","season":2,"ep":3})).unwrap(), "/tv/5?s=2&e=3");
        assert_eq!(route(&json!({"kind":"play","id":"movie-5","ep":1})).unwrap(), "/movie/5");
        assert_eq!(route(&json!({"kind":"detail","id":"tv-5"})).unwrap(), "/browse/tv/5");
        assert!(route(&json!({"kind":"provider","provider":"../x"})).is_err() && route(&json!({"kind":"detail","id":"tv-0"})).is_err());
    }
    #[test]
    fn the_api_in_the_same_shapes() {
        let get = |path: &str, body: Option<Value>| -> Result<Value, String> {
            Ok(match (path.trim_start_matches(API), body) {
                ("/title/tv/5", _) => json!({"title":{"id":5,"type":"tv","title":"S","meta":["2020","Drama","Series"]},"seasons":[{"number":1,"count":3}],"credits":["Cast: A, B"]}),
                ("/title/tv/5/season/1?page=1", _) => json!({"pages":2,"episodes":[{"number":2,"title":"Two"}]}),
                ("/play", Some(b)) if b["episode"] == 3 => json!({"servers":[{"id":"off","online":false,"resolver":"api"},{"id":"one","resolver":"api"}]}),
                ("/server", Some(b)) if b["server"] == "one" => json!({"stream":{"server":"One","kind":"mp4","sources":[{"url":"https://a.example/v"},{"url":"http://no"}]}}),
                _ => return Err("HTTP 500".into()),
            })
        };
        let d = api_answer(&json!({"kind":"detail","id":"tv-5"}), &get).unwrap();
        assert_eq!(d["episodes"].as_array().unwrap().iter().map(|e| e["t"].as_str().unwrap()).collect::<Vec<_>>(), ["Episode 1", "Two", "Episode 3"]);
        assert_eq!((&d["title"]["season_year"], &d["title"]["genres"], &d["title"]["cast"]), (&json!("2020"), &json!(["Drama"]), &json!(["A", "B"])));
        let p = api_answer(&json!({"kind":"play","id":"tv-5","season":1,"ep":"3"}), &get).unwrap();
        assert_eq!(p["sources"], json!([{"url":"https://a.example/v","name":"One","quality":"Auto","language":"Original","kind":"mp4"}]));
        assert!(api_answer(&json!({"kind":"movies","sort":"Most votes"}), &get).is_err());
    }
}
