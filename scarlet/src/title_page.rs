//! Watched and Anime's title page share the 72vh hero and a six-column shelf.
use super::*;
pub(super) struct TitlePage<'a> {
    pub row: &'a Row,
    pub data: &'a Data,
    pub loading: bool,
    pub scroll: &'a mut f32,
    pub motion: Motion,
}
impl TitlePage<'_> {
    pub fn draw(self, g: &mut Gpu, images: &mut Images<'_>, hits: &mut Vec<(Rect, Focus)>) -> bool {
        let r = self.row;
        let start = episode_start(r);
        let rows = r.items.len().saturating_sub(start).div_ceil(6);
        let line = r.at.saturating_sub(start) / 6;
        let target = if r.at < start {
            0.
        } else {
            (530. + line as f32 * 252.).min((925. + rows as f32 * 252. - 1030.).max(0.))
        };
        let moving = ease(self.scroll, target, self.motion.dt);
        let y = 40. * (1. - self.motion.progress) - *self.scroll;
        let d = get(self.data, "selection");
        let result = &get(self.data, "detail")["result"];
        let meta = if d["catalog"] == "anime" {
            &result["anime"]
        } else {
            &result["title"]
        };
        let banner = [
            &d["banner"],
            &meta["banner_image"],
            &meta["banner"],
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
            let size = if g.measure(&r.title, 94) > 1130. {
                58
            } else {
                94
            };
            g.text(&r.title, [100., y + 275., 1130., 126.], size, WHITE, false);
            g.text(
                strv(&d["format"]),
                [102., y + 409., 480., 36.],
                24,
                WHITE,
                false,
            );
            if let Some(year) = d["year"].as_i64() {
                g.text(
                    &year.to_string(),
                    [308., y + 409., 270., 36.],
                    24,
                    SUB,
                    false,
                )
            }
            let mut words = strv(&d["description"]).split_whitespace().peekable();
            for i in 0..5 {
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
                if i == 4 && words.peek().is_some() {
                    line.push('…')
                }
                g.text(
                    &line,
                    [102., y + 480. + i as f32 * 36., 1000., 36.],
                    25,
                    WHITE,
                    false,
                );
            }
            let top = y + 719. - start as f32 * 78.;
            g.glass([1188., top - 14., 633., start as f32 * 78. + 19.], 26.);
            for (index, tile) in r.items.iter().take(start).enumerate() {
                let q = [1202., top + index as f32 * 78., 605., 68.];
                item(g, q, tile, index == r.at);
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
        g.text(title, [100., y + 824., 1250., 62.], 36, WHITE, false);
        let top = y + 919.;
        let first = ((-top / 252.).floor().max(0.) as usize) * 6;
        for (j, t) in r.items.iter().enumerate().skip(start + first).take(36) {
            let i = j - start;
            let x = 100. + i.rem_euclid(6) as f32 * 289.66;
            let py = top + (i / 6) as f32 * 252.;
            if py > 1080. {
                break;
            }
            let on = j == r.at;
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
        moving
    }
}
