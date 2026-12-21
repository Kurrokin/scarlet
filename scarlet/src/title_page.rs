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
        let shelves = if rows == 0 {
            820.
        } else {
            931. + rows as f32 * step
        };
        let target = if current > 0 {
            shelves
                + extra[..current - 1]
                    .iter()
                    .map(|row| if row.key == "cast" { 335. } else { 448. })
                    .sum::<f32>()
                - 450.
        } else if r.at < start {
            0.
        } else {
            (530. + line as f32 * step).min((925. + rows as f32 * step - 1030.).max(0.))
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
        g.rect([0., 0., 1920., 1080.], 0., [0.02, 0.02, 0.032, 1.]);
        // The title's own colours behind the whole page (Aurora .wdWash); the plain lists have none.
        if stills && !banner.is_empty() {
            let wash = format!("{banner}#wash");
            let alpha = g.alpha;
            g.alpha = alpha * 0.78;
            if !g.image(&wash, [-77., -43., 2074., 1166.], 0., true) {
                images.want(&wash, 64, 36)
            }
            g.alpha = alpha
        }
        // The hero leaves as the page scrolls, so its text and buttons never cross the header.
        let alpha = g.alpha;
        g.alpha = alpha * (1. - *self.scroll / 300.).clamp(0., 1.);
        if g.alpha > 0. {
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
                        catalog::Look::Bottom
                    } else {
                        catalog::Look::Plain(0.)
                    },
                    self.motion.dt,
                );
            // At full strength, so the picture's lower edge never shows while it leaves.
            // Over the wash the picture itself thins out instead.
            if !stills {
                let leaving = std::mem::replace(&mut g.alpha, alpha);
                g.page_fade(hero, [0.02, 0.02, 0.032, 1.]);
                g.alpha = leaving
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
            if logo.is_empty() || images.failed.contains_key(logo) {
                let size = if g.bold(|g| g.measure(&r.title, 94)) > 1130. {
                    58
                } else {
                    94
                };
                g.title(&r.title, [100., y + 245., 1130., 117.], size, WHITE, false);
            } else if !g.logo(logo, [100., y + 182., 550., 170.]) {
                images.want(logo, 550, 170)
            }
            g.text(
                strv(&d["format"]),
                [102., y + 364., 480., 36.],
                24,
                WHITE,
                false,
            );
            let kind = g.measure(strv(&d["format"]), 24);
            if let Some(year) = year(&meta["season_year"]).or_else(|| year(&d["year"])) {
                g.text(
                    &year.to_string(),
                    [102. + kind + 34., y + 364., 270., 36.],
                    24,
                    SUB,
                    false,
                )
            }
            let score = meta["average_score"]
                .as_f64()
                .filter(|n| *n > 0.)
                .map(|n| format!("★  {:.1}", n / 10.))
                .unwrap_or_default();
            let names = |k: &str| {
                list(&meta[k])
                    .iter()
                    .take(3)
                    .map(strv)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let runtime = meta["runtime"]
                .as_u64()
                .or_else(|| meta["duration"].as_u64())
                .map(|n| format!("{n} min"))
                .unwrap_or_default();
            let facts = [
                ("Type", strv(&d["format"]).to_owned()),
                ("Genres", names("genres")),
                ("Rating", score),
                ("Runtime", runtime),
                ("Cast", names("cast")),
                ("Status", strv(&meta["status"]).to_owned()),
            ];
            let count = facts.iter().filter(|(_, v)| !v.is_empty()).count() as f32;
            if count > 0. {
                let mut fy = y + 717. - count * 67.;
                let q = [1306., fy - 14., 514., count * 67. + 28.];
                g.rect(q, 25., [1., 1., 1., 0.12]);
                g.rect(grow(q, -1.), 24., [0.055, 0.06, 0.085, 0.9]);
                for (label, text) in facts.iter().filter(|(_, v)| !v.is_empty()) {
                    g.text(label, [1330., fy, 120., 66.], 20, SUB, false);
                    g.text(text, [1452., fy, 344., 66.], 21, WHITE, false);
                    fy += 67.;
                }
            }
            let description = if strv(&meta["description"]).is_empty() {
                strv(&d["description"])
            } else {
                strv(&meta["description"])
            };
            catalog::paragraph(g, description, [102., y + 417., 1000., 36.], 25, WHITE, 4);
            let mut left = 100.;
            for (index, tile) in r.items.iter().take(start).enumerate() {
                let (glyph, label) = match &tile.action {
                    PlayTitle(_) => ("media-play", tile.title.as_str()),
                    ToggleList if tile.title.starts_with("Remove") => ("media-check", "My list"),
                    ToggleList => ("media-plus", "My list"),
                    RemoveRecent => ("media-close", "Remove"),
                    Adjust("season") => ("media-layers", "Season"),
                    Show(_) => ("media-star", "Rate"),
                    _ => ("media-info", "Details"),
                };
                let note = if matches!(tile.action, Adjust(_) | PlayTitle(_)) {
                    format!("{label} {}", tile.note)
                } else {
                    label.to_owned()
                };
                let remaining = (start - index) as f32;
                // Play says which episode; the others share what is left before the facts.
                let limit = if index == 0 {
                    340.
                } else {
                    ((1290. - left) / remaining - 10.).clamp(90., 265.)
                };
                let w = (g.bold(|g| g.measure(&note, 22)) + 90.).min(limit);
                let q = [left, y + 589., w, 74.];
                let on = focus == 0 && index == r.at;
                g.rect(q, 37., if on { WHITE } else { [0.08, 0.08, 0.11, 0.86] });
                let ink = if on { INK } else { WHITE };
                g.icon(glyph, [left + 18., y + 612., 28., 28.], ink);
                g.title(&note, [left + 53., y + 589., w - 65., 74.], 22, ink, false);
                left += w + 10.;
                if on && !tile.title.starts_with(label) {
                    g.text(&tile.title, [102., y + 682., 1060., 47.], 22, SUB, false)
                }
                if q[1] >= 200. {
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
        if rows > 0 || extra.is_empty() {
            // Gone before it reaches the header.
            let alpha = g.alpha;
            g.alpha = alpha * ((y + 824. - 100.) / 60.).clamp(0., 1.);
            g.title(title, [100., y + 824., 1250., 62.], 36, WHITE, false);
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
            g.rect(rect, 13., [0.12, 0.12, 0.16, 1.]);
            let art = if t.icon.is_empty() { banner } else { &t.icon };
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
            let (pitch, height) = if cast { (214., 335.) } else { (245., 448.) };
            if top > 1080. {
                break;
            }
            if top + height > 0. {
                g.title(&row.title, [100., top, 1420., 64.], 36, WHITE, false);
                let max = (row.items.len() as f32 * pitch - 1720.).max(0.);
                row.target = (row.at as f32 * pitch - 1100.).clamp(0., max);
                moving |= glide(&mut row.scroll, &mut row.speed, row.target, self.motion.dt);
                let edge = if cast { 178. } else { 222. };
                for (j, tile) in row
                    .items
                    .iter()
                    .enumerate()
                    .skip((row.scroll / pitch) as usize)
                    .take(10)
                {
                    let x = 100. + j as f32 * pitch - row.scroll;
                    let q = [x, top + 82., edge, if cast { edge } else { edge * 1.45 }];
                    if x > 1880. {
                        break;
                    }
                    let radius = if cast { edge * 0.5 } else { 15. };
                    if focus == i + 1 && j == row.at {
                        g.rect(grow(q, 5.), radius + 5., WHITE)
                    }
                    g.rect(q, radius, [0.15, 0.15, 0.19, 1.]);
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
                        [x, top + 90. + q[3], edge, 35.],
                        21,
                        WHITE,
                        true,
                    );
                    if cast {
                        g.text(&tile.note, [x, top + 125. + q[3], edge, 28.], 18, SUB, true)
                    }
                    hits.push((q, Focus::Option(i + 1, j)));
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
