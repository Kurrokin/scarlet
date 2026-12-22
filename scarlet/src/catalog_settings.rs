//! Catalog preferences share a single schema for display, defaults and cycling.
use super::*;
fn choices(p: Page) -> Vec<(&'static str, &'static str, Value)> {
    let tv = p == Tv;
    let mut out = vec![
        (
            "layout",
            "Home layout",
            if tv {
                json!([
                    "Watched",
                    "Cinema",
                    "Gallery",
                    "Spotlight",
                    "Netflix",
                    "Prime Video",
                    "Apple TV"
                ])
            } else {
                json!([
                    "Cinema",
                    "Gallery",
                    "Spotlight",
                    "Netflix",
                    "Prime Video",
                    "Apple TV"
                ])
            },
        ),
        (
            "episodeLayout",
            "Episode layout",
            if tv {
                json!(["Watched", "Classic", "List", "Grid"])
            } else {
                json!(["Title page", "Thumbnails", "Classic", "List", "Grid"])
            },
        ),
        (
            "theme",
            "Theme",
            json!(["Aurora Liquid Glass", "Midnight", "Liquid Glass"]),
        ),
        (
            "titles",
            "Title language",
            if tv {
                json!(["English", "Original"])
            } else {
                json!(["English", "Romaji"])
            },
        ),
        ("lang", "Audio", json!(["dub", "sub"])),
        ("auto", "Auto next", json!([true, false])),
        ("nextSeason", "Auto next season", json!([true, false])),
        ("autoplay", "Autoplay", json!([true, false])),
        ("skip", "Auto skip", json!([false, true])),
    ];
    if tv {
        out.extend([
            (
                "size",
                "Subtitle size",
                json!([50, 75, 90, 100, 110, 125, 150, 175, 200]),
            ),
            (
                "font",
                "Font",
                json!(["DM Sans", "Outfit", "Launcher font"]),
            ),
            (
                "bar",
                "Playback bar",
                json!([
                    "Server & soundtrack",
                    "Server only",
                    "Soundtrack only",
                    "Hide both"
                ]),
            ),
            (
                "nativeVideo",
                "Native video (preview)",
                json!([false, true]),
            ),
            ("api", "Watched API", json!([true, false])),
            ("showLive", "Show Live TV", json!([true, false])),
            ("showAnime", "Show Anime", json!([false, true])),
        ])
    }
    out.push((
        "host",
        "Domain",
        if tv {
            json!(["watched.cx", "www.watched.cx"])
        } else {
            json!(["reanime.cz", "reanime.bz", "reanime.wtf", "reanime.to"])
        },
    ));
    out.push(("showFallback", "Browser fallback", json!([false, true])));
    out
}
pub(crate) fn panel(d: &Data, p: Page) -> Row {
    let prefs = catalog_prefs(d, p);
    let mut tiles = Vec::new();
    for (key, title, values) in choices(p) {
        let v = list(&values)
            .iter()
            .find(|v| **v == prefs[key])
            .unwrap_or(&values[0]);
        let label = match v {
            Value::Bool(on) => if *on { "On" } else { "Off" }.into(),
            Value::Number(n) => format!("{n}%"),
            _ if v == "sub" => "Original".into(),
            _ if v == "dub" => "English dub".into(),
            _ => strv(v).to_owned(),
        };
        tiles.push(Tile::new(title, CatalogChange(key)).note(&label))
    }
    if p == Anime {
        tiles.push(Tile::new("News", Show(Options(Section::Feed("news")))));
        tiles.push(Tile::new(
            "Community",
            Show(Options(Section::Feed("community"))),
        ));
    } else {
        tiles.push(Tile::new(
            "Streaming services",
            Show(Options(Section::Providers)),
        ));
    }
    tiles.push(Tile::new(
        "All catalog settings",
        Open(json!({"catalog":p.kind(),"section":"Settings"})),
    ));
    Row::new(
        if p == Tv {
            "TV settings"
        } else {
            "Anime settings"
        },
        tiles,
    )
}
impl Shell {
    pub(super) fn adjust_catalog(&mut self, key: &str, dir: i32) {
        let p = self.page;
        if !p.catalog() {
            return;
        }
        let Some((_, _, values)) = choices(p).into_iter().find(|v| v.0 == key) else {
            return;
        };
        let mut prefs = catalog_prefs(&self.data, p).clone();
        if !prefs.is_object() {
            prefs = json!({})
        }
        let Some(next) = cycle(list(&values), &prefs[key], dir) else {
            return;
        };
        prefs[key] = next.clone();
        if !prefs["native"].is_object() {
            prefs["native"] = json!({})
        }
        prefs["native"][key] = next;
        let field = if p == Tv {
            "scarletTvPrefs"
        } else {
            "scarletAnimePrefs"
        };
        self.save_settings(json!({(field):prefs}));
        if key == "layout" {
            self.vertical = 0.;
            self.scroll_goal = 0.;
        }
        self.rebuild();
        if matches!(key, "api" | "host") {
            self.load()
        }
    }
}

pub(crate) fn feed(d: &Data, kind: &'static str) -> Row {
    let response = get(d, kind);
    let mut posts: Vec<_> = list(&response["result"]["items"])
        .iter()
        .take(60)
        .filter_map(|post| {
            let title = strv(&post["title"]).chars().take(180).collect::<String>();
            if title.is_empty() {
                return None;
            }
            let body = ["excerpt", "content", "author"]
                .into_iter()
                .map(|key| strv(&post[key]))
                .find(|s| !s.is_empty())
                .unwrap_or("");
            let mut tag = false;
            let text: String = body
                .chars()
                .take(16000)
                .map(|c| match c {
                    '<' => {
                        tag = true;
                        ' '
                    }
                    '>' => {
                        tag = false;
                        ' '
                    }
                    _ if tag => ' ',
                    _ => c,
                })
                .collect();
            Some(Tile::new(&title, ReadPost(title.clone(), text)))
        })
        .collect();
    if posts.is_empty() {
        let message = if response.is_null() {
            "Loading…"
        } else if response["failed"] == true {
            "Could not load. Back to retry"
        } else {
            "No posts available"
        };
        posts.push(Tile::new(message, ClosePanel));
    }
    Row::new(if kind == "news" { "News" } else { "Community" }, posts)
}
pub(crate) fn article(d: &Data) -> Row {
    let article = get(d, "article");
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in strv(&article["text"]).split_whitespace() {
        if !line.is_empty() && line.chars().count() + word.chars().count() > 69 {
            lines.push(Tile::new(&line, ClosePanel));
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ')
        }
        for c in word.chars() {
            if line.chars().count() >= 70 {
                lines.push(Tile::new(&line, ClosePanel));
                line.clear()
            }
            line.push(c);
        }
    }
    if !line.is_empty() {
        lines.push(Tile::new(&line, ClosePanel))
    }
    lines.push(Tile::new("Done", ClosePanel));
    Row::new(strv(&article["title"]), lines)
}
