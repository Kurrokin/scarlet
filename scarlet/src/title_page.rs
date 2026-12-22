//! Every episode view shares the 72vh hero; the layouts differ in the episodes below it.
use super::*;
use crate::gl::Color;
pub(super) struct TitlePage<'a> {
    pub menu: &'a mut Menu,
    pub data: &'a Data,
    pub layout: &'a str,
    pub accent: Color,
    pub hero: &'a mut catalog::Hero,
    pub loading: bool,
    pub scroll: &'a mut f32,
    pub speed: &'a mut f32,
    pub motion: Motion,
    /// The catalog's header; none in the layout with a side bar.
    pub header: Option<(&'a Row, catalog::Theme<'a>)>,
}
impl TitlePage<'_> {
    pub fn draw(self, g: &mut Gpu, images: &mut Images<'_>, hits: &mut Vec<(Rect, Focus)>) -> bool {
        let current = self.menu.group;
        // While the header has the focus nothing on the page shows it.
        let focus = if self.menu.side { usize::MAX } else { current };
        let (r, extra) = self.menu.groups.split_first_mut().unwrap();
        let start = episode_start(r);
        // Distance between columns, card, and distance between rows.
        let (pitch, [w, h], step) = match self.layout {
            "Thumbnails" => (435., [415., 233.], 332.),
            "Classic" => (868., [852., 66.], 78.),
            "List" => (1720., [1720., 66.], 78.),
            "Grid" => (289.66, [271.66, 104.], 118.),
            _ => (289.66, [271.66, 153.], 252.),
        };
        let stills = !matches!(self.layout, "Classic" | "List" | "Grid");
        let cols = episode_columns(self.layout);
        let rows = r.items.len().saturating_sub(start).div_ceil(cols);
        let line = r.at.saturating_sub(start) / cols;
        // A film has no episodes, so its shelves follow the hero at once, whole portraits included.
        let movie = get(self.data, "selection")["format"] == "Movie";
        let shelves = if rows == 0 && movie {
            745.
        } else {
            931. + rows as f32 * step
        };
        let target = if current > 0 {
            shelves
                + extra[..current - 1]
                    .iter()
                    .map(|row| if row.key == "cast" { 429. } else { 448. })
                    .sum::<f32>()
                - 450.
        } else if r.at < start {
            0.
        } else {
            // Whole rows of stills with their names; and the next shelf's heading is never cut by the edge of the screen.
            let rest = if stills { 567. } else { 530. };
            let end = if extra.is_empty() {
                (925. + rows as f32 * step - 1030.).max(0.)
            } else {
                f32::MAX
            };
            (rest + line as f32 * step).min(end)
        };
        let mut moving = glide(self.scroll, self.speed, target, self.motion.dt);
        let y = 40. * (1. - self.motion.progress) - *self.scroll;
        let d = get(self.data, "selection");
        let result = &get(self.data, "detail")["result"];
        let meta = if d["catalog"] == "anime" {
            &result["anime"]
        } else {
            &result["title"]
        };
        let artwork = |kind: &str| {
            list(&meta["artworks"])
                .iter()
                .find(|w| {
                    w["image_type"] == kind
                        && strv(&w["url"]).starts_with("https://")
                        && (kind != "clearart" || w["source"] == "tmdb")
                })
                .map(|w| &w["url"])
                .unwrap_or(&Value::Null)
        };
        let banner = [
            artwork("background"),
            artwork("fanart"),
            &meta["banner_image"],
            &meta["banner"],
            &d["banner"],
            &d["cover"],
        ]
        .into_iter()
        .map(strv)
        .find(|s| !s.is_empty())
        .unwrap_or("")
        // The size the shelves use: an original can be a 4K file.
        .replace("/t/p/original/", "/t/p/w1280/");
        let banner = banner.as_str();
        // The title's own colours behind the whole page (Aurora .wdWash); the plain lists have none.
        const WASH: Rect = [-77., -43., 2074., 1166.];
        let wash = format!("{banner}#wash");
        if !banner.is_empty() && !g.cached(&wash) {
            images.want(&wash, 64, 36)
        }
        // The details can name another picture than the card did: the first one's colours stay until the new ones are in.
        let last = format!("{}#wash", self.hero.before(banner));
        let ready = g.settled(&wash);
        if !stills || !ready {
            g.rect([0., 0., 1920., 1080.], 0., [0.02, 0.02, 0.032, 1.])
        }
        if stills {
            if !ready {
                g.image(&last, WASH, 0., true);
            }
            g.image(&wash, WASH, 0., true);
        }
        // The hero moves with the page, and each part of it fades out before it reaches the header.
        let alpha = g.alpha;
        let header = self.header.is_some();
        let leave = |g: &mut Gpu, top: f32| {
            let shown = if header { ((top - 98.) / 64.).clamp(0., 1.) } else { 1. };
            g.alpha = alpha * shown;
            shown > 0.
        };
        if y > -778. {
            let hero = [0., y, 1920., 778.];
            moving |= self
                .hero
                .draw(
                    g,
                    images,
                    banner,
                    [1280, 720],
                    hero,
                    if stills {
                        catalog::Look::Page
                    } else {
                        catalog::Look::Plain(0.)
                    },
                    self.motion.dt,
                );
            // Over the wash the picture itself thins out instead.
            if !stills {
                g.page_fade(hero, [0.02, 0.02, 0.032, 1.])
            }
            if self.header.is_none() {
                let kind = if d["catalog"] == "anime" { "Anime" } else { "TV" };
                g.text(kind, [100., y + 70., 800., 44.], 27, SUB, false)
            }
            let logo = if meta["logo"].is_string() {
                strv(&meta["logo"])
            } else {
                strv(artwork("clearart"))
            };
            // The logo is the title; the text stands in only when there is none.
            leave(g, y + 200.);
            if logo.is_empty() || images.failed.contains_key(logo) {
                catalog::headline(
                    g,
                    &r.title,
                    [100., y + 245., 1130., 117.],
                    [94, 58, 58],
                    1130.,
                    [y + 228., y + 292.],
                )
            } else if !g.logo(logo, [100., y + 182., 550., 170.]) {
                images.want(logo, 550, 170)
            }
            let anime = d["catalog"] == "anime";
            let score = meta["average_score"]
                .as_f64()
                .filter(|n| *n > 0.)
                .map(|n| format!("{:.1}", n / 10.));
            let names = |k: &str, n: usize| {
                list(&meta[k])
                    .iter()
                    .take(n)
                    .map(strv)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let year = year(&meta["season_year"])
                .or_else(|| year(&meta["start_date"]["year"]))
                .or_else(|| year(&d["year"]))
                .map(|n| n.to_string())
                .unwrap_or_default();
            let from = &meta["start_date"];
            let first = if let (Some(y), Some(m)) = (from["year"].as_u64(), from["month"].as_u64()) {
                short_date(&format!("{y:04}-{m:02}-{:02}", from["day"].as_u64().unwrap_or(1)))
            } else {
                short_date(strv(&meta["released"]))
            };
            let first = if first.is_empty() { year.clone() } else { first };
            // The rating, the date and the genre (Aurora .wdEyebrow).
            if leave(g, y + 364.) {
                let mut left = 102.;
                let line = [
                    ("media-star", score.clone().unwrap_or_default()),
                    ("", if anime { year } else { first.clone() }),
                    ("", names("genres", 1)),
                    ("", if anime && meta["dubbed"] == true { "Dub".into() } else { String::new() }),
                ];
                for (glyph, text) in line.iter().filter(|(_, t)| !t.is_empty()) {
                    if left > 102. {
                        g.rect([left + 14., y + 380., 4., 4.], 2., [1., 1., 1., 0.62]);
                        left += 32.
                    }
                    if !glyph.is_empty() {
                        g.icon(glyph, [left, y + 371., 21., 21.], [1., 0.835, 0.443, 1.]);
                        left += 28.
                    }
                    let w = g.measure(text, 22);
                    g.text(text, [left, y + 364., w + 1., 36.], 22, WHITE, false);
                    left += w
                }
            }
            let kind = match strv(&d["format"]) {
                "TV" => "Series",
                kind => kind,
            };
            let runtime = meta["runtime"]
                .as_u64()
                .or_else(|| meta["duration"].as_u64())
                .map(|n| format!("{n} min"))
                .unwrap_or_default();
            let audio = [("subbed", "Japanese"), ("dubbed", "English dub")]
                .into_iter()
                .filter(|(k, _)| meta[*k] == true)
                .map(|(_, name)| name)
                .collect::<Vec<_>>()
                .join(" · ");
            let rating = score.map(|n| format!("{n} / 10")).unwrap_or_default();
            // Aurora's own facts, in its order.
            let facts = if anime {
                vec![
                    ("Type", kind.to_owned()),
                    ("Status", strv(&meta["status"]).to_owned()),
                    ("First aired", first),
                    ("Episodes", if rows == 0 { String::new() } else { (r.items.len() - start).to_string() }),
                    ("Genres", names("genres", 4)),
                    (
                        "Studio",
                        list(&meta["studios"])
                            .iter()
                            .filter(|s| s["is_main"] == true)
                            .map(|s| strv(&s["name"]))
                            .filter(|s| !s.is_empty())
                            .take(2)
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    ("Audio", audio),
                ]
            } else {
                vec![
                    ("Type", kind.to_owned()),
                    (if movie { "Released" } else { "First aired" }, first),
                    ("Genres", names("genres", 3)),
                    ("Rating", rating),
                    ("Runtime", runtime),
                    ("Cast", names("cast", 3)),
                ]
            };
            // Up to three lines where one is too short; the panel ends level with the buttons.
            let facts: Vec<_> = facts
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(label, text)| {
                    let mut lines = preferences::wrap(g, &text, 19, 274.);
                    if lines.len() > 3 {
                        let rest = lines.split_off(2).join(" ");
                        lines.push(rest)
                    }
                    let height = 34. + 24. * lines.len() as f32;
                    (label, lines, height)
                })
                .collect();
            let height = facts.iter().map(|f| f.2).sum::<f32>();
            let mut fy = y + 655. - height;
            if height > 0. && leave(g, fy - 8.) {
                let q = [1380., fy - 8., 440., height + 16.];
                g.frost(if ready || !g.cached(&last) { &wash } else { &last }, WASH, q, 24.);
                for (i, (label, lines, height)) in facts.iter().enumerate() {
                    if i > 0 {
                        g.rect([1402., fy, 396., 1.], 0., [1., 1., 1., 0.08])
                    }
                    g.text(label, [1402., fy, 120., 58.], 18, [1., 1., 1., 0.6], false);
                    for (j, line) in lines.iter().enumerate() {
                        g.text(line, [1524., fy + 24. * j as f32, 274., 58.], 19, WHITE, false)
                    }
                    fy += height;
                }
            }
            let description = if strv(&meta["description"]).is_empty() {
                strv(&d["description"])
            } else {
                strv(&meta["description"])
            };
            if leave(g, y + 417.) {
                catalog::paragraph(g, description, [102., y + 417., 1000., 36.], 25, WHITE, 4)
            }
            leave(g, y + 589.);
            // Play with its episode, then a capsule of icons; the one under focus says its name below (Aurora .wdCtas).
            let mut left = 100.;
            let named = r.items[..start]
                .first()
                .is_some_and(|t| matches!(t.action, PlayTitle(_))) as usize;
            if named == 0 {
                left += 6.
            }
            if start > named {
                let play = r.items[..named].first().map_or(0., |t| {
                    (g.bold(|g| g.measure(format!("{} {}", t.title, t.note).trim(), 22)) + 90.).min(340.) + 14.
                });
                let q = [100. + play, y + 589., (start - named) as f32 * 72. + 12., 74.];
                g.rect(q, 37., [1., 1., 1., 0.2]);
                g.rect(grow(q, -1.), 36., [0.1, 0.105, 0.14, 0.72])
            }
            for (index, tile) in r.items.iter().take(start).enumerate() {
                let glyph = match &tile.action {
                    PlayTitle(_) => "media-play",
                    ToggleList if tile.title.starts_with("Remove") => "media-check",
                    ToggleList => "media-plus",
                    RemoveRecent => "media-close",
                    Adjust("season") => "media-layers",
                    Show(_) => "media-star",
                    _ => "media-info",
                };
                let on = focus == 0 && index == r.at;
                let ink = if on { INK } else { WHITE };
                let q = if index < named {
                    let note = format!("{} {}", tile.title, tile.note);
                    let note = note.trim();
                    let w = (g.bold(|g| g.measure(note, 22)) + 90.).min(340.);
                    let q = [left, y + 589., w, 74.];
                    if on {
                        g.rect(grow(q, 7.), 44., WHITE);
                        g.rect(grow(q, 3.), 40., [0.02, 0.02, 0.032, 1.])
                    }
                    // Aurora's Play is light at rest too.
                    g.rect(q, 37., if on { WHITE } else { [0.957, 0.933, 0.941, 0.94] });
                    g.icon(glyph, [left + 21., y + 613., 26., 26.], INK);
                    g.title(note, [left + 57., y + 589., w - 69., 74.], 22, INK, false);
                    left += w + 20.;
                    q
                } else {
                    let q = [left, y + 589., 72., 74.];
                    let face = [left + 5., y + 595., 62., 62.];
                    if on {
                        g.rect(face, 31., WHITE)
                    }
                    g.icon(glyph, grow(face, -18.), ink);
                    if on {
                        let name = if tile.note.is_empty() {
                            tile.title.clone()
                        } else {
                            format!("{}  ·  {}", tile.title, tile.note)
                        };
                        // Under its icon, but never left of the text above.
                        let w = g.measure(&name, 22) + 1.;
                        let x = (left + 36. - w / 2.).max(102.);
                        g.text(&name, [x, y + 677., w, 40.], 22, WHITE, false)
                    }
                    left += 72.;
                    q
                };
                if q[1] >= 160. {
                    hits.push((q, Focus::Option(0, index)))
                }
            }
        }
        g.alpha = alpha;
        let title = if self.loading {
            "Loading episodes…"
        } else if rows == 0 {
            "No episodes available"
        } else {
            "Episodes"
        };
        if !movie {
            // Gone before it reaches the header.
            let alpha = g.alpha;
            g.alpha = alpha * ((y + 824. - 100.) / 60.).clamp(0., 1.);
            g.title(title, [100., y + 824., 1250., 62.], 36, WHITE, false);
            // Which season these are (Aurora .wdSeason).
            if let Some(n) = meta["season"].as_u64().filter(|_| rows > 0 && d["catalog"] == "tv") {
                let name = if n == 0 { "Specials".into() } else { format!("Season {n}") };
                let w = g.measure(&name, 20) + 40.;
                let q = [1820. - w, y + 833., w, 44.];
                g.rect(q, 10., [1., 1., 1., 0.12]);
                g.rect(grow(q, -1.), 9., [0.06, 0.065, 0.09, 0.9]);
                g.text(&name, q, 20, WHITE, true)
            }
            g.alpha = alpha
        }
        let top = y + 919.;
        let first = ((-top / step).floor().max(0.) as usize) * cols;
        r.prepare_zoom();
        // Classic and List: every title starts after the widest number.
        let digits = r.items.last().map_or(1, |t| t.title.split(' ').next().unwrap_or("").len());
        let numbers = g
            .measure(&"0".repeat(digits.min(4)), 23)
            .max(if cols == 1 { 61. } else { 0. });
        for (j, t) in r
            .items
            .iter()
            .enumerate()
            .skip(start + first)
            .take(((1080. / step) as usize + 2) * cols)
        {
            let i = j - start;
            let x = 100. + (i % cols) as f32 * pitch;
            let py = top + (i / cols) as f32 * step;
            if py > 1080. {
                break;
            }
            let on = focus == 0 && j == r.at;
            if !stills {
                let q = [x, py, w, h];
                let (number, label) = t
                    .title
                    .split_once("    ")
                    .unwrap_or((t.title.as_str(), ""));
                let ink = if on { INK } else { WHITE };
                if cols < 6 {
                    // Number, name, date and the play mark, as Aurora's .line.
                    g.rect(q, 18., if on { WHITE } else { SOFT });
                    let n = g.measure(&t.note, 21).min(w * 0.4);
                    let (from, to) = if label.is_empty() {
                        (x + 26., x + w - 104. - n)
                    } else {
                        (x + 51. + numbers, x + w - 104. - n)
                    };
                    if label.is_empty() {
                        g.text(number, [from, py, to - from, h], 23, ink, false)
                    } else {
                        let c = if on || cols > 1 { ink } else { self.accent };
                        g.text(number, [x + 26., py, numbers + 2., h], 23, c, false);
                        g.text(label, [from, py, to - from, h], 23, ink, false)
                    }
                    let sub = if on { INK } else { SUB };
                    g.text(&t.note, [x + w - 79. - n, py, n + 1., h], 21, sub, false);
                    g.icon("media-play", [x + w - 52., py + (h - 26.) / 2., 26., 26.], ink)
                } else {
                    g.rect(q, 14., if on { WHITE } else { SOFT });
                    g.title(number, [x, py + 6., w, 42.], 30, ink, true);
                    g.text(label, [x + 12., py + 45., w - 24., 27.], 18, ink, true);
                    g.text(&t.note, [x + 12., py + 71., w - 24., 24.], 16, ink, true);
                }
                let (a, b) = (py.max(0.), (py + h).min(1080.));
                if b > a {
                    hits.push(([x, a, w, b - a], Focus::Option(0, j)))
                }
                continue;
            }
            // Focus lifts the still a little (scale 1.045, 3.8 px up).
            moving |= ease(
                &mut r.zoom[j],
                if on { 100. } else { 0. },
                self.motion.dt,
            );
            let lift = r.zoom[j] / 100.;
            let rect = grow([x, py - 3.8 * lift, w, h], 0.0225 * h * lift);
            if on {
                g.rect(grow(rect, 5.), 18., WHITE)
            }
            let art = if t.icon.is_empty() { banner } else { &t.icon };
            if !g.settled(art) {
                g.rect(rect, 13., [0.12, 0.12, 0.16, 1.])
            }
            if !art.is_empty() && !g.image(art, rect, 13., true) {
                images.want(art, w as u32 + 68, h as u32 + 42)
            }
            if t.checked {
                // A watched title: dimmed stills with a check at the top right (Aurora .wdEp.seen).
                g.rect(rect, 13., [0.02, 0.02, 0.032, 0.45]);
                let disc = [rect[0] + rect[2] - 34., rect[1] + 10., 24., 24.];
                g.rect(disc, 12., [0.957, 0.933, 0.941, 0.95]);
                g.icon("media-check", grow(disc, -5.), INK)
            }
            if let Open(route) = &t.action {
                let text = format!("EP {}", route["episode"]);
                let badge = [rect[0] + 10., rect[1] + 10., g.measure(&text, 18) + 22., 31.];
                g.rect(badge, 8., [0.035, 0.039, 0.063, 0.88]);
                g.text(&text, badge, 18, WHITE, true)
            }
            if t.progress > 0. {
                // Inside the rounded corners, and moving with the still.
                let bar = [rect[0] + 8., rect[1] + rect[3] - 14., rect[2] - 16., 6.];
                g.rect(bar, 3., [0., 0., 0., 0.75]);
                g.rect(
                    [bar[0], bar[1], bar[2] * t.progress, 6.],
                    3.,
                    [1., 1., 1., 0.92],
                )
            }
            let label = t
                .title
                .split_once("    ")
                .map_or(t.title.as_str(), |(_, s)| s);
            let name = [1., 1., 1., if t.checked && !on { 0.62 } else { 1. }];
            g.title(label, [x, py + h + 9., w, 34.], 21, name, false);
            g.text(&t.note, [x, py + h + 45., w, 26.], 18, SUB, false);
            let a = py.max(0.);
            let b = (py + h + 71.).min(1080.);
            if b > a {
                hits.push(([x, a, w, b - a], Focus::Option(0, j)))
            }
        }
        let mut top = y + shelves;
        for (i, row) in extra.iter_mut().enumerate() {
            let cast = row.key == "cast";
            let (pitch, height) = if cast { (196., 429.) } else { (245., 448.) };
            if top > 1080. {
                break;
            }
            if top + height > 0. {
                // A heading shows with its shelf, not alone on the bottom edge.
                let a = g.alpha;
                g.alpha = a * ((1012. - top) / 20.).clamp(0., 1.);
                g.title(&row.title, [100., top, 1420., 64.], 36, WHITE, false);
                g.alpha = a;
                let max = (row.items.len() as f32 * pitch - 1720.).max(0.);
                row.target = (row.at as f32 * pitch - 1100.).clamp(0., max);
                moving |= glide(&mut row.scroll, &mut row.speed, row.target, self.motion.dt);
                let edge = if cast { 180. } else { 222. };
                row.prepare_zoom();
                for (j, tile) in row
                    .items
                    .iter()
                    .enumerate()
                    .skip(((row.scroll - 100. - edge) / pitch + 1.).max(0.) as usize)
                {
                    let x = 100. + j as f32 * pitch - row.scroll;
                    let q = [x, top + 82., edge, if cast { 240. } else { edge * 1.45 }];
                    let text = q[1] + q[3];
                    if x > 1920. {
                        break;
                    }
                    let radius = if cast { 12. } else { 15. };
                    let on = focus == i + 1 && j == row.at;
                    moving |= ease(
                        &mut row.zoom[j],
                        if on { 100. } else { 0. },
                        self.motion.dt,
                    );
                    // A face rises a little, a poster grows (Aurora's own focus).
                    let lift = row.zoom[j] / 100.;
                    let place = q;
                    let q = if cast {
                        [q[0], q[1] - 3. * lift, q[2], q[3]]
                    } else {
                        grow(q, 0.025 * q[3] * lift)
                    };
                    if on {
                        g.rect(grow(q, 5.), radius + 5., WHITE)
                    }
                    if !g.settled(&tile.icon) {
                        g.rect(q, radius, [0.15, 0.15, 0.19, 1.])
                    }
                    if !tile.icon.is_empty() {
                        if !g.image(&tile.icon, q, radius, true) {
                            images.want(&tile.icon, 240, 350)
                        }
                    } else if cast {
                        let initials = tile
                            .title
                            .split_whitespace()
                            .filter_map(|w| w.chars().next())
                            .take(2)
                            .collect::<String>();
                        g.text(&initials, q, 44, WHITE, true)
                    }
                    g.text(
                        &tile.title,
                        [x, text + if cast { 8. } else { 13. }, edge, 35.],
                        21,
                        WHITE,
                        !cast,
                    );
                    if cast {
                        g.text(&tile.note, [x, text + 43., edge, 28.], 18, SUB, false)
                    }
                    hits.push((place, Focus::Option(i + 1, j)));
                }
            }
            top += height;
        }
        if let Some((row, theme)) = self.header {
            // Solid before the heading of the episodes reaches it.
            let solid = ((127. + 60. - (y + 824.)) / 60.).clamp(0., 1.);
            if solid > 0. && stills {
                // A shade, not a black band across the title's colours.
                let alpha = g.alpha;
                g.alpha = alpha * solid;
                g.top_shade();
                g.alpha = alpha
            } else if solid > 0. {
                g.rect([0., 0., 1920., 127.], 0., [0.02, 0.02, 0.032, solid])
            }
            catalog::header(g, row, self.menu.side, theme, hits)
        }
        moving
    }
}
