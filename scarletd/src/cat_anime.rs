//! The anime catalog (tv/catalog-anime.js, adapted from Kurrokin/ReAnime): the site's own public pages, read as data. No script of a page ever
//! runs here.
use crate::{catalog::{between, hosts, page, word}, http::encode, net::{self, Ask, Url}, settings::re, store::list};
use serde_json::{json, Map, Value};

const SITES: [&str; 4] = ["reanime.cz", "reanime.bz", "reanime.wtf", "reanime.to"];

/// A JavaScript literal: JSON with bare names as keys, `void 0` and `undefined`. Nothing else is accepted.
struct Literal<'a> {
    b: &'a [u8],
    t: &'a str,
    i: usize,
}
impl<'a> Literal<'a> {
    fn next(&mut self) -> Result<&'a str, String> {
        while self.b.get(self.i).is_some_and(u8::is_ascii_whitespace) {
            self.i += 1
        }
        let start = self.i;
        let wrong = || format!("Unexpected site data at {start}");
        let name = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'$';
        match *self.b.get(start).ok_or_else(wrong)? {
            b'{' | b'}' | b'[' | b']' | b',' | b':' => self.i += 1,
            b'"' => {
                self.i += 1;
                while *self.b.get(self.i).ok_or_else(wrong)? != b'"' {
                    self.i += if self.b[self.i] == b'\\' { 2 } else { 1 }
                }
                self.i += 1
            }
            c if c == b'-' || c.is_ascii_digit() => while self.b.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.' | b'e' | b'E')) { self.i += 1 },
            c if name(c) => while self.b.get(self.i).copied().is_some_and(name) { self.i += 1 },
            _ => return Err(wrong()),
        }
        self.t.get(start..self.i).ok_or_else(wrong)
    }
    fn value(&mut self, first: &str, depth: u32) -> Result<Value, String> {
        if depth > 48 {
            return Err("Page too complex".into());
        }
        let shape = || "Invalid page structure".to_owned();
        match first {
            "[" => {
                let mut out = vec![];
                let mut k = self.next()?;
                while k != "]" {
                    out.push(self.value(k, depth + 1)?);
                    k = self.next()?;
                    if k == "," { k = self.next()? } else if k != "]" { return Err(shape()) }
                }
                Ok(Value::Array(out))
            }
            "{" => {
                let mut out = Map::new();
                let mut k = self.next()?;
                while k != "}" {
                    let name = if k.starts_with('"') { serde_json::from_str(k).map_err(|_| shape())? } else { k.to_owned() };
                    if self.next()? != ":" {
                        return Err("Invalid page key".into());
                    }
                    let v = self.next()?;
                    out.insert(name, self.value(v, depth + 1)?);
                    k = self.next()?;
                    if k == "," { k = self.next()? } else if k != "}" { return Err(shape()) }
                }
                Ok(Value::Object(out))
            }
            "void" if self.next()? == "0" => Ok(Value::Null),
            "undefined" => Ok(Value::Null),
            // JavaScript leaves out the zero: ".5" never starts a token here, "1e3" is fine.
            t => serde_json::from_str(t).map_err(|_| shape()),
        }
    }
}
fn literal(t: &str) -> Result<Value, String> {
    let mut l = Literal { b: t.as_bytes(), t, i: 0 };
    let first = l.next()?;
    l.value(first, 0)
}
fn page_data(html: &str) -> Result<Value, String> {
    let m = re!(r#"\bdata:\s*(\[(?:null,)*\{type:"data",data:)"#).captures(html).ok_or("Page data unavailable")?;
    let mut v = literal(&html[m.get(1).unwrap().start()..])?;
    let last = v.as_array_mut().and_then(|a| a.iter_mut().rev().find(|x| x.is_object())).ok_or("Page data unavailable")?;
    Ok(last["data"].take())
}
/// The releases of a day, from the page as it is shown.
fn schedule(html: &str) -> Result<Value, String> {
    let mut rows: Vec<Value> = vec![];
    for block in html.split("class=\"time-value ").skip(1) {
        let shown = |t: &str| t.find('>').and_then(|i| t[i + 1..].split('<').next()).map(|t| t.trim().to_owned());
        let Some(time) = shown(block) else { continue };
        let Some(episode) = block.find("class=\"time-episode ").and_then(|i| shown(&block[i..])) else { continue };
        let Some(id) = between(block, "href=\"/anime/", "\"").filter(|i| re!(r"^[\w-]+$").is_match(i)) else { continue };
        let Some(at) = block.find(&format!("/anime/{id}")).and_then(|i| block[i..].find("<img src=\"https:").map(|j| i + j)) else { continue };
        let (Some(src), Some(alt)) = (between(&block[at..], "src=\"", "\""), between(&block[at..], "alt=\"", "\"")) else { continue };
        let row = json!({"anime_id":id,"title":{"english":alt.replace("&amp;", "&").replace("&#39;", "'")},"cover_image":{"large":src},"slot":format!("{time} · {episode}")});
        if !rows.contains(&row) {
            rows.push(row)
        }
    }
    if rows.is_empty() {
        return Err("Schedule unavailable".into());
    }
    let date = re!(r"Releases on (?:<!--.*?-->)*([\d-]+)").captures(html).map(|m| m[1].to_owned());
    Ok(json!({"items":rows,"date":date}))
}
fn route(q: &Value) -> Result<String, String> {
    let kind = q["kind"].as_str().unwrap_or("");
    let id = word(q, "id");
    let named = re!("^[a-z0-9-]{2,260}$").is_match(&id);
    match kind {
        "home" | "schedule" | "news" | "community" => return Ok(format!("/{kind}")),
        "search" => {
            let p: Vec<String> = ["q", "genre", "season", "year", "audio", "sort", "format", "status", "country", "offset", "playable"].iter().filter_map(|k| {
                let v = match &q[*k] {
                    Value::Bool(true) => "true".into(),
                    Value::Number(n) if n.as_f64() == Some(0.) => String::new(),
                    _ => word(q, k),
                };
                (!v.is_empty()).then(|| format!("{k}={}", encode(&v.chars().take(110).collect::<String>())))
            }).collect();
            return Ok(format!("/search?{}", p.join("&")));
        }
        "counts" if named => return Ok(format!("/anime/{id}")),
        "detail" if named => return Ok(format!("/watch/{id}?ep=1&lang={}", if q["lang"] == "sub" { "sub" } else { "dub" })),
        "embed" => {
            let (anilist, ep, mal) = (word(q, "anilist"), word(q, "ep"), word(q, "mal"));
            let number = |t: &str| re!(r"^\d{1,9}$").is_match(t);
            if number(&anilist) && re!(r"^\d{1,6}(\.\d+)?$").is_match(&ep) {
                return Ok(format!("/api/flix/{anilist}/{ep}{}", if number(&mal) { format!("?mal={mal}") } else { String::new() }));
            }
        }
        _ => {}
    }
    Err("Invalid selection".into())
}
fn parse(kind: &str, text: &str) -> Result<Value, String> {
    if kind == "schedule" {
        return schedule(text);
    }
    if kind == "embed" {
        let v: Value = serde_json::from_str(text).map_err(|_| "Not JSON")?;
        let servers: Vec<Value> = list(&v["servers"]).iter().filter(|s| s["dataLink"].as_str().is_some_and(|l| re!(r"(?i)^https://flixcloud\.cc/e/[a-z0-9]+(\?|$)").is_match(l)))
            .map(|s| json!({"url":s["dataLink"].as_str().unwrap().split('?').next(),"lang":s["dataType"],"name":s["serverName"]})).collect();
        return if servers.is_empty() { Err("No compatible embedded player".into()) } else { Ok(json!({ "servers": servers })) };
    }
    let d = page_data(text)?;
    let a = &d["anime"];
    match kind {
        "home" if !list(&d["homeData"]["trending"]).is_empty() => Ok(d["homeData"].clone()),
        "search" if !d["initial"].is_null() => Ok(d["initial"].clone()),
        "news" => Ok(json!({"items":d["articles"]})),
        "community" => {
            let posts = ["posts", "initialPosts", "pinnedPosts"].iter().map(|k| &d[*k]).find(|v| !v.is_null()).cloned().unwrap_or(json!([]));
            Ok(json!({ "items": posts }))
        }
        "counts" if a.is_object() => Ok(json!({"subbed":a["subbed"],"dubbed":a["dubbed"],"status":a["status"]})),
        "detail" if a.is_object() => {
            let episodes: Vec<Value> = list(&d["episodes"]).iter().map(|e| json!({"n":e["episode_number"],"t":e["title"],"d":e["dubbed"],"s":e["subbed"],"play":e["playable"],"filler":e["is_filler"],
                "date":e["aired"].as_str().unwrap_or("").chars().take(10).collect::<String>()})).collect();
            Ok(json!({"anime":a,"episodes":episodes}))
        }
        _ => Err("Page format changed".into()),
    }
}
fn json_from(host: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
    let url = Url::parse(&format!("https://{host}{path}")).ok_or("Bad address")?;
    let mut headers = vec![("User-Agent", "Aurora/2.6.5 (webOS TV)".to_owned()), ("Accept", if host == "kitsu.io" { "application/vnd.api+json" } else { "application/json" }.into())];
    if body.is_some() {
        headers.push(("Content-Type", "application/json".into()))
    }
    let r = net::fetch(Ask { method: if body.is_some() { "POST" } else { "GET" }, headers, body: body.map(|b| b.to_string().into_bytes()), ms: 8500, limit: 2_000_000, ..Ask::get(url) })?;
    if r.status != 200 {
        return Err(format!("HTTP {}", r.status));
    }
    r.json().ok_or_else(|| "Not JSON".into())
}
fn still(v: &Value) -> Option<&str> {
    v.as_str().filter(|u| re!(r#"^https://[\w.-]+/[^\s"'<>]+$"#).is_match(u))
}
/// Pictures of the episodes: Kitsu's, and AniList's for those it has none of. Public read-only services, no account.
fn stills(q: &Value) -> Value {
    let whole = |k: &str| q[k].as_f64().or_else(|| word(q, k).parse().ok()).map_or(0, |n: f64| n.floor() as i64);
    let from = whole("from").max(1);
    let to = (from + 99).min(from.max(if whole("to") == 0 { from } else { whole("to") }));
    let number = |k: &str| Some(word(q, k)).filter(|t| re!(r"^\d{1,9}$").is_match(t));
    let mut out = std::collections::BTreeMap::<i64, String>::new();
    if let Some(kitsu) = number("kitsu") {
        let parts: Vec<Value> = std::thread::scope(|s| {
            let all: Vec<_> = (from..=to).step_by(20).map(|n| {
                let numbers = (n..=to.min(n + 19)).map(|n| n.to_string()).collect::<Vec<_>>().join(",");
                let path = format!("/api/edge/episodes?filter%5BmediaId%5D={kitsu}&filter%5BmediaType%5D=Anime&filter%5Bnumber%5D={numbers}&page%5Blimit%5D=20&fields%5Bepisodes%5D=number,thumbnail");
                s.spawn(move || json_from("kitsu.io", &path, None).unwrap_or_default())
            }).collect();
            all.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for e in parts.iter().flat_map(|d| list(&d["data"])) {
            let a = &e["attributes"];
            if let (Some(n), Some(u)) = (a["number"].as_i64().filter(|n| (from..=to).contains(n)), still(&a["thumbnail"]["original"])) {
                out.entry(n).or_insert_with(|| u.into());
            }
        }
    }
    if (out.len() as i64) < to - from + 1 {
        if let Some(id) = number("anilist").and_then(|a| a.parse::<i64>().ok()) {
            let ask = json!({"query":"query($id:Int){Media(id:$id){streamingEpisodes{title thumbnail}}}","variables":{"id":id}});
            let d = json_from("graphql.anilist.co", "/", Some(ask)).unwrap_or_default();
            for e in list(&d["data"]["Media"]["streamingEpisodes"]) {
                let n = re!(r"(?i)^Episode (\d+)\b").captures(e["title"].as_str().unwrap_or("")).and_then(|m| m[1].parse().ok()).unwrap_or(0);
                if let Some(u) = still(&e["thumbnail"]).filter(|_| (from..=to).contains(&n)) {
                    out.entry(n).or_insert_with(|| u.into());
                }
            }
        }
    }
    json!({"stills":out.into_iter().map(|(n, u)| (n.to_string(), json!(u))).collect::<Map<_, _>>()})
}
pub fn read(q: &Value) -> Result<Value, String> {
    let kind = q["kind"].as_str().unwrap_or("");
    if kind == "markers" {
        let (mal, ep) = (word(q, "mal"), word(q, "ep"));
        if !re!(r"^\d{1,9}$").is_match(&mal) || !re!(r"^\d{1,5}$").is_match(&ep) {
            return Err("Invalid episode".into());
        }
        let r = json_from("api.aniskip.com", &format!("/v2/skip-times/{mal}/{ep}?types[]=op&types[]=ed&episodeLength=0"), None)?;
        let all: Vec<Value> = list(&r["results"]).iter().filter(|m| m["skipType"] == "op" || m["skipType"] == "ed").take(12)
            .map(|m| json!({"kind":m["skipType"],"start":m["interval"]["startTime"],"end":m["interval"]["endTime"],"length":m["episodeLength"]})).collect();
        return Ok(json!({ "markers": all }));
    }
    if kind == "stills" {
        return Ok(stills(q));
    }
    let path = route(q)?;
    let mut why = String::from("No site available");
    for host in hosts(q, &SITES) {
        match page(host, &path, &SITES, "ReAnime-TV/1.0 (webOS)", 8500, 4).and_then(|(host, text)| Ok((host, parse(kind, &text)?))) {
            Ok((host, v)) => {
                let mut out = json!({ "host": host });
                if let Some(m) = v.as_object() {
                    out.as_object_mut().unwrap().extend(m.clone())
                }
                return Ok(out);
            }
            Err(e) => why = e,
        }
        if q["single"] == true || kind == "embed" {
            break;
        }
    }
    Err(why)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literals_are_read_and_never_run() {
        assert_eq!(literal(r#"[null,{type:"data",n:-1.5e2,$a:[1,2,],b:void 0,"c d":"x\"y",e:undefined,f:true}] rest"#).unwrap(),
            json!([null, {"type":"data","n":-150.0,"$a":[1, 2],"b":null,"c d":"x\"y","e":null,"f":true}]));
        for bad in ["{a:alert(1)}", "[1 2]", "{a 1}", "{\"a\":\"b", "[é]", "", "{a:[1}"] {
            assert!(literal(bad).is_err(), "{bad}");
        }
        assert!(literal(&"[".repeat(60)).is_err());
        let html = r#"x data: [null,{type:"data",data:{homeData:{trending:[{id:1}]}}},null] y"#;
        assert_eq!(parse("home", html).unwrap(), json!({"trending":[{"id":1}]}));
        assert!(parse("counts", html).is_err());
    }
    #[test]
    fn a_days_releases() {
        let one = r#"<span class="time-value a">18:30</span><b class="time-episode z">EP 3</b><a href="/anime/some-show"><img src="https://i.example/a.jpg" alt="Tom &amp; Co"/></a>"#;
        let v = schedule(&format!("Releases on <!-- a -->2026-12-24 {one}{one}")).unwrap();
        assert_eq!((v["items"].as_array().unwrap().len(), &v["date"]), (1, &json!("2026-12-24")));
        assert_eq!(v["items"][0], json!({"anime_id":"some-show","title":{"english":"Tom & Co"},"cover_image":{"large":"https://i.example/a.jpg"},"slot":"18:30 · EP 3"}));
        assert!(schedule("nothing").is_err());
    }
    #[test]
    fn addresses() {
        assert_eq!(route(&json!({"kind":"search","q":"a b","offset":20,"playable":true})).unwrap(), "/search?q=a%20b&offset=20&playable=true");
        assert_eq!(route(&json!({"kind":"detail","id":"some-show","lang":"sub"})).unwrap(), "/watch/some-show?ep=1&lang=sub");
        assert_eq!(route(&json!({"kind":"embed","anilist":5,"ep":"1.5","mal":"7"})).unwrap(), "/api/flix/5/1.5?mal=7");
        assert!(route(&json!({"kind":"detail","id":"../x"})).is_err() && route(&json!({"kind":"x"})).is_err());
    }
}
