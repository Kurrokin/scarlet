use super::*;
// All layout units refer to Aurora's 1920 x 1080 canvas.
fn paint_theme(g: &mut Gpu, cfg: &Value) {
    let [r, gc, b] = match strv(&cfg["glassTint"]) {
        "blue" => [0.03, 0.19, 0.42],
        "purple" => [0.24, 0.08, 0.39],
        "pink" => [0.46, 0.12, 0.28],
        "red" => [0.38, 0.04, 0.07],
        "gold" => [0.4, 0.3, 0.04],
        "orange" => [0.48, 0.14, 0.02],
        "teal" => [0.01, 0.26, 0.26],
        "green" => [0.02, 0.28, 0.15],
        _ => [0.085, 0.092, 0.12],
    };
    let strength = match strv(&cfg["glassTintStrength"]) {
        "light" => 0.5,
        "strong" => 1.,
        _ => 0.8,
    };
    g.tint = [r * strength, gc * strength, b * strength, 1.];
    let clear = strv(&cfg["glassClear"])
        .parse::<f32>()
        .unwrap_or(10.)
        .clamp(0., 100.);
    g.shade = (if cfg["overallTheme"] == "glass" {
        0.34
    } else {
        0.46
    }) * (1. - clear / 100.);
}
fn grow([x, y, w, h]: Rect, n: f32) -> Rect {
    [x - n, y - n, w + n * 2., h + n * 2.]
}
fn item(g: &mut Gpu, q: Rect, t: &Tile, focused: bool) {
    if focused {
        g.rect(q, 18., WHITE)
    } else {
        g.rect(q, 18., SOFT)
    }
    let [x, y, w, h] = q;
    let n = if t.note.is_empty() {
        0.
    } else {
        (w * 0.37).min(220.)
    };
    g.text(
        &t.title,
        [x + 22., y, w - 44. - n, h],
        23,
        if focused { INK } else { WHITE },
        false,
    );
    if n > 0. {
        g.text(
            &t.note,
            [x + w - n - 15., y, n, h],
            20,
            if focused { INK } else { SUB },
            true,
        )
    }
}
struct Images<'a> {
    svc: &'a Service,
    waiting: &'a mut HashSet<String>,
    failed: &'a mut HashMap<String, Instant>,
}
impl Images<'_> {
    fn want(&mut self, key: &str, w: u32, h: u32) {
        if key.is_empty() || self.waiting.contains(key) || self.waiting.len() >= 8 {
            return;
        }
        if self
            .failed
            .get(key)
            .is_some_and(|t| t.elapsed().as_secs() < 60)
        {
            return;
        }
        if self.failed.len() > 128 {
            self.failed.retain(|_, t| t.elapsed().as_secs() < 60)
        }
        if self.svc.image(key, w, h) {
            self.waiting.insert(key.into());
        }
    }
    fn card(&mut self, g: &mut Gpu, q: Rect, t: &Tile, on: bool, cover: bool) {
        let radius = if cover { 18. } else { 22. };
        if on {
            g.rect(grow(q, 5.), radius + 5., WHITE)
        }
        g.rect(q, radius, [0.13, 0.15, 0.18, 1.]);
        if !g.image(&t.icon, q, radius, cover) {
            self.want(&t.icon, (q[2] * 1.2) as u32, (q[3] * 1.2) as u32);
            g.text(&t.title, grow(q, -9.), 20, WHITE, true)
        }
    }
}
impl Shell {
    pub fn frame(&mut self, g: &mut Gpu, dt: f32) -> bool {
        let mut moving = false;
        paint_theme(g, get(&self.data, "settings"));
        g.begin();
        self.hits.clear();
        let mut images = Images {
            svc: &self.svc,
            waiting: &mut self.pictures,
            failed: &mut self.failed,
        };
        if self.loaded != self.wall {
            images.want(&self.wall, 1920, 1080)
        }
        let home = self.page == Home;
        let catalog = self.page.catalog();
        if !home {
            g.rect([0., 0., 1920., 1080.], 0., [0.015, 0.022, 0.038, 0.68])
        }
        let r = &self.rows[0];
        let n = r.items.len() - 1;
        let width = r.items[..n]
            .iter()
            .map(|v| v.title.len() as f32 * 11. + 56.)
            .sum::<f32>()
            + 8.;
        let mut x = (1920. - width) / 2.;
        g.glass([x, 34., width, 60.], 30.);
        x += 6.;
        for (j, t) in r.items.iter().enumerate() {
            let active = self.at == 0 && r.at == j && !self.library;
            let w = t.title.len() as f32 * 11. + 52.;
            let q = if j == n {
                [1800., 34., 60., 60.]
            } else {
                [x, 40., w, 48.]
            };
            self.hits.push((q, Focus::Body(0, j)));
            if active {
                g.rect(q, q[3] * 0.5, WHITE)
            } else if j == n {
                g.glass(q, 30.)
            } else if matches!(t.action,Go(p) if p==self.page) {
                g.rect(q, 24., SOFT)
            }
            let color = if active { INK } else { WHITE };
            if j == n {
                for i in 0..3 {
                    let y = 53. + i as f32 * 10.;
                    g.rect([1817., y, 26., 2.], 1., color);
                    g.rect([1820. + (i % 2) as f32 * 11., y - 3., 8., 8.], 4., color)
                }
            } else {
                g.text(&t.title, q, 20, color, true);
                x += w + 4.
            }
        }
        g.text(&self.clock, [1650., 34., 126., 60.], 27, WHITE, true);
        if !home {
            let q = [65., 36., 265., 56.];
            g.glass(q, 28.);
            if self.library {
                g.rect(q, 28., WHITE)
            }
            g.text(
                if catalog {
                    "Search & library"
                } else {
                    "More options"
                },
                q,
                21,
                if self.library { INK } else { WHITE },
                true,
            );
            self.hits.push((q, Focus::Library))
        }
        if home {
            for (i, r) in self.rows.iter_mut().enumerate().skip(1) {
                if r.title == "Inputs" {
                    let w = 228.;
                    let mut x = 960. - r.items.len() as f32 * (w + 16.) * 0.5 + 8.;
                    for (j, t) in r.items.iter().enumerate() {
                        let q = [x, 757., w, 65.];
                        let active = i == self.at && r.at == j;
                        if active {
                            g.rect(q, 32., WHITE)
                        } else if get(&self.data, "settings")["hdmiStyle"] != "glass" {
                            g.rect(q, 32., [0.035, 0.035, 0.04, 0.84])
                        } else {
                            g.glass(q, 32.)
                        }
                        let label = if t.note.is_empty() {
                            t.title.clone()
                        } else {
                            format!("{}   {}", t.title, t.note)
                        };
                        g.text(
                            &label,
                            grow(q, -10.),
                            20,
                            if active { INK } else { WHITE },
                            true,
                        );
                        self.hits.push((q, Focus::Body(i, j)));
                        x += w + 16.
                    }
                    continue;
                }
                let width = (r.items.len() as f32 * 190. + 34.).min(1792.);
                let x = (1920. - width) / 2.;
                g.glass([x, 888., width, 148.], 32.);
                let target = (r.at as f32 * 190. + 112. - width / 2.)
                    .clamp(0., (r.items.len() as f32 * 190. + 34. - width).max(0.));
                moving |= ease(&mut r.scroll, target, dt);
                g.clip(Some([x + 12., 895., width - 24., 135.]));
                for (j, t) in r.items.iter().enumerate() {
                    let l = x + 28. + j as f32 * 190. - r.scroll;
                    if l + 175. < x || l > x + width {
                        continue;
                    }
                    let active = i == self.at && r.at == j;
                    let q = grow([l, 914., 168., 96.], if active { 6. } else { 0. });
                    images.card(g, q, t, active, false);
                    self.hits.push((q, Focus::Body(i, j)))
                }
                g.clip(None);
                if i == self.at {
                    if let Some(t) = r.selected() {
                        g.text(&t.title, [160., 830., 1600., 48.], 26, WHITE, true)
                    }
                }
            }
        } else {
            let (w, h, pitch, stride) = if catalog {
                (218., 319., 244., 422.)
            } else if self.page == Walls {
                (330., 185., 354., 253.)
            } else {
                (224., 130., 252., 198.)
            };
            let target = (self.at.saturating_sub(1) as f32 * stride - 55.).clamp(
                0.,
                (self.rows.len().saturating_sub(1) as f32 * stride - 880.).max(0.),
            );
            moving |= ease(&mut self.vertical, target, dt);
            if self.rows.len() == 1 {
                let waiting = self.wait.contains(self.page.kind());
                g.text(
                    if waiting {
                        "Loading…"
                    } else {
                        "No titles available. Select the tab to retry."
                    },
                    [200., 448., 1520., 80.],
                    34,
                    WHITE,
                    true,
                );
                if waiting {
                    let angle = self.start.elapsed().as_secs_f32() * 5.;
                    for i in 0..14 {
                        let a = angle + i as f32 * 0.38;
                        g.rect(
                            [955. + 27. * a.cos(), 391. + 27. * a.sin(), 10., 10.],
                            5.,
                            [1., 0.12, 0.18, 0.1 + i as f32 / 16.],
                        )
                    }
                    moving = true
                }
            }
            g.clip(Some([50., 122., 1820., 920.]));
            for (i, r) in self.rows.iter_mut().enumerate().skip(1) {
                let y = 147. + (i - 1) as f32 * stride - self.vertical;
                if y + stride < 110. || y > 1042. {
                    continue;
                }
                let mut top = y;
                if catalog {
                    g.text(&r.title, [82., y, 1560., 42.], 30, WHITE, false);
                    top += 55.;
                    let target = (r.at as f32 * pitch - 710.)
                        .clamp(0., (r.items.len() as f32 * pitch - 1778.).max(0.));
                    moving |= ease(&mut r.scroll, target, dt);
                }
                for (j, t) in r.items.iter().enumerate() {
                    let x = 82. + j as f32 * pitch - r.scroll;
                    if x + w < 40. || x > 1880. {
                        continue;
                    }
                    let active = i == self.at && r.at == j && !self.library;
                    let q = [x, top, w, h];
                    images.card(g, q, t, active, self.page != Apps);
                    g.text(
                        &t.title,
                        [x, top + h + 9., w, 35.],
                        20,
                        if active { WHITE } else { SUB },
                        true,
                    );
                    self.hits.push((q, Focus::Body(i, j)))
                }
            }
            g.clip(None);
            if self.page == Apps {
                g.text(
                    "Green   ·   Pin or unpin from Home",
                    [74., 1038., 1100., 38.],
                    18,
                    SUB,
                    false,
                )
            }
        }
        let dest = if self.menus.is_empty() || self.closing {
            0.
        } else {
            100.
        };
        moving |= ease(&mut self.slide, dest, dt);
        if self.closing && self.slide == 0. {
            self.menus.clear();
            self.closing = false
        }
        if let Some(m) = self.menus.last() {
            self.hits.clear();
            let progress = self.slide / 100.;
            g.alpha = progress;
            g.rect([0., 0., 1920., 1080.], 0., [0., 0., 0., 0.42]);
            if m.kind == Episodes {
                let r = m.current();
                let y = 95. + 52. * (1. - progress);
                g.glass([195., y, 1530., 890.], 40.);
                g.text(&r.title, [250., y + 40., 1390., 80.], 42, WHITE, false);
                let d = get(&self.data, "selection");
                let cover = strv(&d["cover"]).replace("/t/p/original/", "/t/p/w342/");
                let poster = [250., y + 152., 403., 606.];
                if !g.image(&cover, poster, 24., true) {
                    images.want(&cover, 410, 620)
                }
                if self.wait.contains(&format!("detail-{}", self.serial)) {
                    g.text(
                        "Loading episodes…",
                        [250., y + 767., 450., 65.],
                        23,
                        SUB,
                        false,
                    )
                }
                let target =
                    r.at.saturating_sub(4).min(r.items.len().saturating_sub(9)) as f32 * 78.;
                moving |= ease(&mut self.episode_scroll, target, dt);
                g.clip(Some([700., y + 146., 972., 702.]));
                for (j, t) in r
                    .items
                    .iter()
                    .enumerate()
                    .skip((self.episode_scroll / 78.) as usize)
                    .take(10)
                {
                    let q = [
                        706.,
                        y + 148. + j as f32 * 78. - self.episode_scroll,
                        951.,
                        68.,
                    ];
                    item(g, q, t, r.at == j);
                    self.hits.push((q, Focus::Option(0, j)));
                }
                g.clip(None);
            } else if matches!(m.kind, Quick | Inputs | Recent) {
                g.shade = match strv(&get(&self.data, "settings")["screenGlass"]) {
                    "0" => 1.,
                    "10" => 0.84,
                    "50" => 0.33,
                    "100" => 0.,
                    _ => 0.54,
                };
                let x = 1430. + 490. * (1. - progress);
                let r = m.current();
                let h = r.items.len() as f32 * 90. + 135.;
                g.glass([x, 30., 460., h], 36.);
                g.text(&r.title, [x + 32., 51., 390., 76.], 34, WHITE, false);
                for (j, t) in r.items.iter().enumerate() {
                    let q = [x + 21., 136. + j as f32 * 90., 418., 78.];
                    item(g, q, t, r.at == j);
                    self.hits.push((q, Focus::Option(m.group, j)))
                }
            } else {
                let y = 115. + (1. - progress) * 65.;
                g.glass([215., y, 1490., 850.], 40.);
                g.rect([651., y + 38., 2., 774.], 1., SOFT);
                g.text(
                    if m.kind == Launcher {
                        "Aurora settings"
                    } else {
                        "TV settings"
                    },
                    [257., y + 34., 375., 80.],
                    34,
                    WHITE,
                    false,
                );
                for (i, r) in m.groups.iter().enumerate() {
                    let q = [245., y + 139. + i as f32 * 82., 378., 70.];
                    let active = i == m.group && m.side;
                    if active {
                        g.rect(q, 20., WHITE)
                    } else if i == m.group {
                        g.rect(q, 20., SOFT)
                    }
                    g.text(
                        &r.title,
                        [q[0] + 25., q[1], q[2] - 42., 70.],
                        25,
                        if active { INK } else { WHITE },
                        false,
                    );
                    self.hits.push((q, Focus::Category(i)))
                }
                let r = m.current();
                g.text(&r.title, [702., y + 34., 910., 80.], 37, WHITE, false);
                for (j, t) in r.items.iter().enumerate() {
                    let q = [694., y + 139. + j as f32 * 100., 965., 86.];
                    item(g, q, t, !m.side && r.at == j);
                    self.hits.push((q, Focus::Option(m.group, j)))
                }
            }
            g.alpha = 1.
        }
        if let Some((msg, _)) = &self.notice {
            g.rect([442., 957., 1036., 74.], 32., [0.04, 0.04, 0.055, 0.94]);
            g.text(msg, [473., 957., 974., 74.], 23, WHITE, true)
        }
        moving
    }
}
