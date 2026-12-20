//! Watched and Anime's title page share the 72vh hero and a six-column shelf.
use super::*;
pub(super) struct TitlePage<'a> {
    pub menu: &'a mut Menu,
    pub data: &'a Data,
    pub loading: bool,
    pub scroll: &'a mut f32,
    pub motion: Motion,
}
impl TitlePage<'_> {
    pub fn draw(self, g: &mut Gpu, images: &mut Images<'_>, hits: &mut Vec<(Rect, Focus)>) -> bool {
        let current = self.menu.group;
        let (r, extra) = self.menu.groups.split_first_mut().unwrap();
        let start = episode_start(r);
        let rows = r.items.len().saturating_sub(start).div_ceil(6);
        let line = r.at.saturating_sub(start) / 6;
        let shelves = if rows == 0 {
            820.
        } else {
            931. + rows as f32 * 252.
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
            (530. + line as f32 * 252.).min((925. + rows as f32 * 252. - 1030.).max(0.))
        };
        let mut moving = ease(self.scroll, target, self.motion.dt);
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
                .find(|w| w["image_type"] == kind && strv(&w["url"]).starts_with("https://"))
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
        .unwrap_or("");
        g.rect([0., 0., 1920., 1080.], 0., [0.02, 0.02, 0.032, 1.]);
        if y + 778. > 0. {
            let hero = [0., y, 1920., 778.];
            if !banner.is_empty() && !g.image(banner, hero, 0., true) {
                images.want(banner, 1280, 720)
            }
            g.rect(hero, 0., [0.02, 0.02, 0.035, 0.56]);
            g.text(
                if d["catalog"] == "anime" {
                    "Anime"
                } else {
                    "TV"
                },
                [100., y + 70., 800., 44.],
                27,
                SUB,
                false,
            );
            let logo = if meta["logo"].is_string() {
                strv(&meta["logo"])
            } else {
                strv(artwork("clearart"))
            };
            if !logo.is_empty() && !g.image(logo, [100., y + 102., 550., 155.], 0., false) {
                images.want(logo, 550, 155)
            }
            let size = if g.measure(&r.title, 94) > 1130. {
                58
            } else {
                94
            };
            g.text(&r.title, [100., y + 245., 1130., 117.], size, WHITE, false);
            g.text(
                strv(&d["format"]),
                [102., y + 364., 480., 36.],
                24,
                WHITE,
                false,
            );
            if let Some(year) = year(&meta["season_year"]).or_else(|| year(&d["year"])) {
                g.text(
                    &year.to_string(),
                    [308., y + 364., 270., 36.],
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
                g.glass([1306., fy - 14., 514., count * 67. + 28.], 25.);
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
            let mut words = description.split_whitespace().peekable();
            for i in 0..4 {
                let mut line = String::new();
                let mut width = 0.;
                while let Some(word) = words.peek() {
                    let n = g.measure(word, 25) + 7.;
                    if !line.is_empty() && width + n > 985. {
                        break;
                    }
                    if !line.is_empty() {
                        line.push(' ')
                    }
                    line.push_str(word);
                    width += n;
                    words.next();
                }
                if line.is_empty() {
                    break;
                }
                if i == 3 && words.peek().is_some() {
                    line.push('…')
                }
                g.text(
                    &line,
                    [102., y + 417. + i as f32 * 36., 1000., 36.],
                    25,
                    WHITE,
                    false,
                );
            }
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
                let limit = ((1290. - left) / remaining - 10.).clamp(90., 265.);
                let w = (g.measure(&note, 22) + 90.).min(limit);
                let q = [left, y + 589., w, 74.];
                let on = current == 0 && index == r.at;
                g.rect(q, 37., if on { WHITE } else { [0.08, 0.08, 0.11, 0.86] });
                let ink = if on { INK } else { WHITE };
                g.icon(glyph, [left + 18., y + 612., 28., 28.], ink);
                g.text(&note, [left + 53., y + 589., w - 65., 74.], 22, ink, false);
                left += w + 10.;
                if on {
                    g.text(&tile.title, [102., y + 682., 1060., 47.], 22, SUB, false)
                }
                if q[1] >= 0. {
                    hits.push((q, Focus::Option(0, index)))
                }
            }
        }
        let title = if self.loading {
            "Loading episodes…"
        } else if rows == 0 {
            "No episodes available"
        } else {
            "Episodes"
        };
        if rows > 0 || extra.is_empty() {
            g.text(title, [100., y + 824., 1250., 62.], 36, WHITE, false);
        }
        let top = y + 919.;
        let first = ((-top / 252.).floor().max(0.) as usize) * 6;
        for (j, t) in r.items.iter().enumerate().skip(start + first).take(36) {
            let i = j - start;
            let x = 100. + i.rem_euclid(6) as f32 * 289.66;
            let py = top + (i / 6) as f32 * 252.;
            if py > 1080. {
                break;
            }
            let on = current == 0 && j == r.at;
            let rect = [x, py, 271.66, 153.];
            if on {
                g.rect(grow(rect, 5.), 18., WHITE)
            }
            g.rect(rect, 13., [0.12, 0.12, 0.16, 1.]);
            let art = if t.icon.is_empty() { banner } else { &t.icon };
            if !art.is_empty() && !g.image(art, rect, 13., true) {
                images.want(art, 340, 195)
            }
            if let Open(route) = &t.action {
                let badge = [x + 10., py + 10., 98., 32.];
                g.rect(badge, 12., [0., 0., 0., 0.78]);
                g.text(&format!("EP {}", route["episode"]), badge, 18, WHITE, true)
            }
            if t.progress > 0. {
                g.rect(
                    [x, py + 146., 271.66 * t.progress, 6.],
                    3.,
                    [1., 0.12, 0.17, 1.],
                )
            }
            let label = t
                .title
                .split_once("    ")
                .map_or(t.title.as_str(), |(_, s)| s);
            g.text(label, [x, py + 162., 271., 34.], 21, WHITE, false);
            g.text(&t.note, [x, py + 198., 271., 26.], 17, SUB, false);
            let a = py.max(0.);
            let b = (py + 224.).min(1080.);
            if b > a {
                hits.push(([x, a, 271.66, b - a], Focus::Option(0, j)))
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
                g.text(&row.title, [100., top, 1420., 64.], 36, WHITE, false);
                let max = (row.items.len() as f32 * pitch - 1720.).max(0.);
                row.target = (row.at as f32 * pitch - 1100.).clamp(0., max);
                moving |= ease(&mut row.scroll, row.target, self.motion.dt);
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
                    if current == i + 1 && j == row.at {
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
        moving
    }
}
