//! Catalog preferences share a single schema for display, defaults and cycling.
use super::*;
/// Name, title, line and values, the first one the default.
type Choice4 = (&'static str, &'static str, &'static str, Value);
fn choices(p: Page) -> Vec<Choice4> {
    let tv = p == Tv;
    let mut out = vec![
        ("episodeLayout", "Title pages", "How a title and its episodes look.", if tv { json!(["Watched", "Classic", "List", "Grid"]) } else { json!(["Title page", "Thumbnails", "Classic", "List", "Grid"]) }),
        ("hero", "Large title", "What the top of the page shows.", json!(["Featured", "Last watched"])),
        ("heroEvery", "Next large title after", "Featured titles take turns.", json!(["1 second", "2 seconds", "3 seconds", "4 seconds", "5 seconds"])),
        ("titles", "Title language", "Which name of a title is shown.", if tv { json!(["English", "Original"]) } else { json!(["English", "Romaji"]) }),
        ("lang", "Audio", "The soundtrack an episode starts with.", json!(["dub", "sub"])),
        ("autoplay", "Autoplay", "An episode plays as soon as it opens.", json!([true, false])),
        ("auto", "Auto next episode", "The next episode starts when one ends.", json!([true, false])),
        ("nextSeason", "Auto next season", "After the last episode, the first of the next season.", json!([true, false])),
        ("skip", "Skip intro and outro", "Jumps over them where their times are known.", json!([false, true])),
        ("host", "Domain", "The address the titles come from.", if tv { json!(["watched.cx", "www.watched.cx"]) } else { json!(["reanime.cz", "reanime.bz", "reanime.wtf", "reanime.to"]) }),
        ("showFallback", "Website links", "Rows that open the site in the TV’s browser.", json!([false, true])),
    ];
    if tv {
        out.extend([
            ("size", "Subtitle size", "How large they are.", json!([50, 75, 90, 100, 110, 125, 150, 175, 200])),
            ("font", "Font", "The letters of its pages.", json!(["DM Sans", "Outfit", "Launcher font"])),
            ("bar", "Playback bar", "What the player's bar shows.", json!(["Server & soundtrack", "Server only", "Soundtrack only", "Hide both"])),
            ("nativeVideo", "Scarlet’s own player", "Plays direct streams without a web page.", json!([false, true])),
            ("api", "Watched API", "Quicker. Off reads the website’s pages instead.", json!([true, false])),
            ("showLive", "Show Live TV", "A tab that opens it in the browser.", json!([true, false])),
            ("showAnime", "Show Anime", "An Anime tab inside the TV tab.", json!([false, true])),
        ])
    }
    out
}
fn value(d: &Data, p: Page, key: &str) -> (Value, String) {
    let (.., values) = choices(p).into_iter().find(|c| c.0 == key).unwrap();
    let now = &catalog_prefs(d, p)[key];
    let usual = &values[if key == "heroEvery" { 2 } else { 0 }];
    let v = list(&values).iter().find(|v| *v == now).unwrap_or(usual).clone();
    let label = name(&v);
    (v, label)
}
/// The choices of a setting by name, and which one is on.
pub(crate) fn labels(d: &Data, p: Page, key: &str) -> Vec<(String, bool)> {
    let now = value(d, p, key).0;
    let all = choices(p).into_iter().find(|c| c.0 == key).map(|c| c.3).unwrap_or_default();
    list(&all).iter().map(|v| (name(v), *v == now)).collect()
}
fn name(v: &Value) -> String {
    match v {
        Value::Bool(on) => if *on { "On" } else { "Off" }.into(),
        Value::Number(n) => format!("{n}%"),
        _ if *v == "sub" => "Original".into(),
        _ if *v == "dub" => "English dub".into(),
        _ => strv(v).to_owned(),
    }
}
fn icon(key: &str) -> &'static str {
    match key {
        "episodeLayout" => "apps",
        "hero" => "image",
        "heroEvery" => "recent",
        "titles" | "font" => "media-info",
        "lang" => "volume",
        "autoplay" => "play",
        "auto" | "nextSeason" | "skip" => "media-next",
        "size" => "width",
        "bar" => "sliders",
        "showLive" | "nativeVideo" => "picture",
        "showAnime" => "spark",
        _ => "media-globe",
    }
}
/// What each works with.
fn with(key: &str) -> &'static str {
    match key {
        "hero" | "heroEvery" => "The first page; not the layouts Spotlight and Gallery",
        "episodeLayout" => "The page of a film or series",
        "titles" => "Every list and title page of this tab",
        "lang" => "Episodes that have both",
        "autoplay" => "The player of this tab",
        "skip" => "The web players; not Scarlet’s own",
        "auto" => "Series, in the player of this tab",
        "nextSeason" => "The last episode of a season; also with Auto next episode off",
        "host" => "Everything this tab reads",
        "showFallback" => "The settings of this tab",
        "size" => "Subtitles of the TV tab; Green held changes it too",
        "font" => "The pages of the TV tab",
        "bar" => "The player of the TV tab",
        "nativeVideo" => "Streams the TV can play by itself",
        "api" => "Lists, title pages and streams",
        "showLive" | "showAnime" => "The header of the TV tab",
        _ => "",
    }
}
/// How long a featured title stays, in seconds.
pub(crate) fn hero_seconds(d: &Data, p: Page) -> u64 {
    // Read before each picture: without the list of all choices.
    strv(&catalog_prefs(d, p)["heroEvery"]).split(' ').next().and_then(|n| n.parse().ok()).filter(|n| (1..=5).contains(n)).unwrap_or(3)
}
/// The pages behind "TV tab settings" and "Anime tab settings".
pub(crate) fn rows(d: &Data, id: &str) -> Vec<Tile> {
    let p = if id.starts_with("tv") { Tv } else { Anime };
    let kind = p.kind();
    let change = |keys: &[&str]| -> Vec<Tile> {
        choices(p)
            .into_iter()
            .filter(|c| keys.contains(&c.0))
            .map(|(key, title, about, _)| {
                let (v, label) = value(d, p, key);
                let mut t = Tile::new(title, CatalogChange(p, key));
                (t.id, t.about, t.glyph, t.with) = (key, about.into(), icon(key), with(key));
                match v {
                    Value::Bool(on) => (t.toggle, t.checked) = (true, on),
                    _ => t.note = label,
                }
                t
            })
            .collect()
    };
    let pick = |key: &'static str| crate::settings::row(key, Choice(key)).note(crate::settings::label(d, key));
    let site = |page: &str| Site(format!("https://{}/{page}", value(d, p, "host").1));
    let glyph = |mut t: Tile, icon: &'static str| {
        t.glyph = icon;
        t
    };
    let about = |mut t: Tile, line: &str| {
        t.about = line.into();
        t
    };
    let named = crate::settings::named;
    let open = |id: &'static str, sub: &'static str, note: String| crate::settings::row(id, Sub(sub)).note(&note);
    if let Some(v) = shelves::pages(d, id) {
        return v;
    }
    match id {
        "tv-tab" | "anime-tab" => {
            let tv = p == Tv;
            let mut v = vec![
                open("look", if tv { "tv-look" } else { "anime-look" }, "›".into()),
                open("play", if tv { "tv-play" } else { "anime-play" }, value(d, p, "lang").1),
                if tv { open("list", "tv-list", "›".into()) } else { open("feeds", "anime-list", "›".into()) },
                open("net", if tv { "tv-net" } else { "anime-net" }, value(d, p, "host").1),
            ];
            if !tv {
                let n = list(&get(d, "settings")["animeHidden"]).len();
                v.insert(1, open("shelves", "anime-rows", "›".into()));
                v.insert(4, open("hiddenAnime", "anime-hidden", if n == 0 { "None".into() } else { n.to_string() }))
            }
            v
        }
        "tv-look" | "anime-look" => {
            let (layout, theme) = if p == Tv { ("layouts.tv", "themes.tv") } else { ("layouts.anime", "themes.anime") };
            let mut v = vec![named(pick(layout), "Layout"), named(pick(theme), "Theme"), named(crate::settings::header_mode(d, if p == Tv { "header.tv" } else { "header.anime" }), "Header mode")];
            let last = value(d, p, "hero").0 == "Last watched";
            // These two begin with their shelves.
            let none = matches!(crate::model::catalog_layout(d, p), "Spotlight" | "Gallery");
            v.extend(change(&["hero", "heroEvery"]).into_iter().map(|t| {
                let stays = last && t.id == "heroEvery";
                crate::settings::faint(t, none || stays, if none { "This layout has no large title." } else { "The last watched title stays." })
            }));
            v.extend(change(&["episodeLayout", "titles", "font"]));
            v.push(pick("submenuSettings"));
            v
        }
        "tv-play" | "anime-play" => {
            let starts = value(d, p, "autoplay").0 == true;
            change(&["lang", "autoplay", "auto", "nextSeason", "skip", "size", "bar", "nativeVideo"]).into_iter()
                .map(|t| match t.id {
                    "nativeVideo" => crate::settings::faint(t, !starts, "Autoplay is off: the web player waits for OK."),
                    _ => t,
                }).collect()
        }
        "tv-list" => {
            let mut v = vec![about(glyph(Tile::new("Streaming services", Show(Options(Section::Providers))).note("›"), "apps"), "The titles of one service.")];
            v.extend(change(&["showLive", "showAnime"]));
            v
        }
        "anime-list" => {
            let mut v = vec![
                about(glyph(Tile::new("News", Show(Options(Section::Feed("news")))).note("›"), "media-info"), "What is new on the site."),
                about(glyph(Tile::new("Community", Show(Options(Section::Feed("community")))).note("›"), "user"), "What viewers write."),
            ];
            if catalog_prefs(d, p)["showFallback"] == true {
                let pages = [("Full website", "home"), ("Watch2gether", "watch2gether"), ("Leaderboard", "leaderboard"), ("Requests", "requests"), ("Guides", "guides"), ("Support", "support"), ("Random anime", "random")];
                v.extend(pages.map(|(name, page)| about(glyph(Tile::new(name, site(page)).note("›"), "media-globe"), "Opens in the TV’s browser.")))
            }
            v
        }
        _ => {
            let mut v = change(&["host", "api", "showFallback"]);
            if catalog_prefs(d, p)["showFallback"] == true {
                v.push(about(glyph(Tile::new("Open the website", site(if p == Tv { "tvui" } else { "" })).note("›"), "media-globe"), "Opens in the TV’s browser."))
            }
            v.push(about(glyph(Tile::new("Refresh the catalogue", Refresh(kind)), "sync"), "Reads all titles again."));
            v
        }
    }
}
impl Shell {
    pub(super) fn save_pref(&mut self, p: Page, key: &str, value: Value) {
        let mut prefs = catalog_prefs(&self.data, p).clone();
        if !prefs.is_object() {
            prefs = json!({})
        }
        prefs[key] = value;
        self.save_settings(json!({(if p == Tv { "scarletTvPrefs" } else { "scarletAnimePrefs" }):prefs}));
    }
    pub(super) fn adjust_catalog(&mut self, p: Page, key: &str, dir: i32) {
        let Some((.., values)) = choices(p).into_iter().find(|v| v.0 == key) else {
            return;
        };
        let now = value(&self.data, p, key).0;
        let Some(next) = cycle(list(&values), &now, dir) else {
            return;
        };
        self.save_pref(p, key, next);
        // Only these change what stands on the page; for the others it stays where it is.
        if matches!(key, "hero" | "titles" | "showLive" | "showAnime" | "host" | "api") {
            self.catalog_changed(p, matches!(key, "api" | "host"))
        }
    }
    /// The page of a catalog follows its settings, also one that waits behind another page.
    pub(super) fn catalog_changed(&mut self, p: Page, again: bool) {
        if again {
            self.places.retain(|v| !v.is(p));
            self.data.remove(p.kind());
        }
        if self.page != p {
            return;
        }
        self.vertical = 0.;
        self.scroll_goal = 0.;
        self.rebuild();
        if again {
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
