#[path = "catalog.rs"]
mod catalog;
#[path = "pc_grid.rs"]
mod pc_grid;
#[path = "title_page.rs"]
mod title_page;
use super::*;
#[path = "gallery.rs"]
mod gallery;
#[path = "home.rs"]
mod home;
#[path = "overlays.rs"]
mod overlays;
#[path = "preferences.rs"]
mod preferences;
#[path = "quick.rs"]
mod quick;
// All layout units refer to Aurora's 1920 x 1080 canvas.
fn paint_theme(g: &mut Gpu, cfg: &Value) {
    // Compose the two CSS layers once. The shader only mixes their result with the blur.
    let glass = glass_layout(cfg);
    let tint = strv(&cfg["glassTint"]);
    let (base, opacity) = match (glass, tint) {
        (false, _) => (26., 0.46),
        (true, "classic") => (49., 0.34),
        _ => (53., 0.50),
    };
    let keep = match strv(&cfg["glassClear"]) {
        "0" => 1.,
        "30" => 0.7,
        "50" => 0.5,
        "100" => 0.,
        _ => 0.9,
    };
    let rgb = match tint {
        "blue" => Some([64., 128., 255.]),
        "purple" => Some([150., 95., 255.]),
        "pink" => Some([255., 95., 170.]),
        "red" => Some([255., 72., 72.]),
        "orange" => Some([255., 150., 50.]),
        "gold" => Some([255., 205., 60.]),
        "green" => Some([70., 210., 120.]),
        "teal" => Some([40., 200., 210.]),
        _ => None,
    };
    let strength = match strv(&cfg["glassTintStrength"]) {
        _ if rgb.is_none() => 0.,
        "light" => 0.12,
        "strong" => 0.34,
        _ => 0.22,
    };
    let under = opacity * keep * (1. - strength);
    let [red, green, blue] = rgb
        .unwrap_or([0.; 3])
        .map(|v| (v * strength + base * under) / 255.);
    g.tint = [red, green, blue, 1.];
    g.shade = under + strength;
    g.liquid = glass;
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
    let icon = match &t.action {
        Action::Show(Panel::Television) => "settings",
        Action::Show(Panel::Launcher) => "aurora",
        Action::Show(Panel::Recent) => "recent",
        Action::Show(Panel::Inputs) => "input",
        Action::Go(Page::Apps) => "apps",
        Action::Go(Page::Walls) => "walls",
        Action::Adjust("pictureMode") => "picture",
        Action::Adjust("backlight") => "sun",
        Action::Adjust("sleep") => "moon",
        Action::Adjust("volume") => "volume",
        Action::Command("soundbar") => "soundbar",
        _ => "",
    };
    let inset = if icon.is_empty() {
        22.
    } else {
        g.icon(
            icon,
            [x + 18., y + (h - 30.) / 2., 30., 30.],
            if focused { INK } else { WHITE },
        );
        60.
    };
    g.text(
        &t.title,
        [x + inset, y, w - inset - 22. - n, h],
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
struct Motion {
    progress: f32,
    dt: f32,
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
        // A new frame selects the next visible poster. Avoid an old rail
        // filling all eight slots when the viewer scrolls or returns Home.
        let network = |k: &str| k.starts_with("https://") || k.starts_with("/plex/img?");
        if network(key) && self.waiting.iter().filter(|k| network(k)).nth(1).is_some() {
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
    fn card(&mut self, g: &mut Gpu, q: Rect, t: &Tile, on: bool, cover: bool, radius: f32) {
        if on {
            g.shadow(q, radius, 12., 28., 0.5);
            g.rect(grow(q, 4.), radius + 4., [1., 1., 1., 0.95])
        }
        if !on && !cover {
            g.shadow(q, radius, 5., 14., 0.35);
        }
        g.rect(q, radius, t.background);
        if !g.image(&t.icon, q, radius, cover || t.icon == "@youtube") {
            self.want(&t.icon, (q[2] * 1.2) as u32, (q[3] * 1.2) as u32);
            if cover {
                g.text(&t.title, grow(q, -9.), 20, WHITE, true)
            } else if let Some(first) = t.title.chars().next() {
                g.text(&first.to_uppercase().to_string(), q, 40, WHITE, true)
            }
        }
    }
}
impl Shell {
    pub fn frame(&mut self, g: &mut Gpu, dt: f32) -> bool {
        if self.panel.as_ref().is_some_and(|p| p.exit) {
            g.video();
            return false;
        }
        if let Some(sky) = self.sky.as_mut().filter(|s| s.ready) {
            return sky.draw(g, dt);
        }
        if self.video_front() {
            self.hits.clear();
            g.select_font(
                catalog_prefs(&self.data, Tv)["font"]
                    .as_str()
                    .unwrap_or("DM Sans"),
            );
            let motion = self.player.animate_next();
            if let Some(art) = self.player.upcoming_art() {
                if !g.cached(art) {
                    Images {
                        svc: &self.svc,
                        waiting: &mut self.pictures,
                        failed: &mut self.failed,
                    }
                    .want(
                        art,
                        if self.player.opening.is_some() {
                            1280
                        } else {
                            340
                        },
                        if self.player.opening.is_some() {
                            720
                        } else {
                            195
                        },
                    );
                }
            }
            self.player.draw(g);
            return motion;
        }
        let mut moving = false;
        paint_theme(g, get(&self.data, "settings"));
        let prefs = catalog_prefs(&self.data, self.page);
        let dark = midnight(get(&self.data, "settings"))
            || (self.page.catalog() && prefs["theme"] == "Midnight");
        let liquid_catalog = self.page.catalog() && !dark && prefs["theme"] == "Liquid Glass";
        g.select_font(if self.page == Tv {
            prefs["font"].as_str().unwrap_or("DM Sans")
        } else if self.page == Anime {
            "Outfit"
        } else {
            ""
        });
        if liquid_catalog {
            g.tint = [0.062, 0.096, 0.153, 1.];
            g.shade = 0.72;
            g.liquid = true;
        }
        if dark != g.midnight {
            g.midnight = dark;
            g.drawer_valid = false;
        }
        self.hits.clear();
        let mut images = Images {
            svc: &self.svc,
            waiting: &mut self.pictures,
            failed: &mut self.failed,
        };
        if !dark && !self.wall.is_empty() && self.loaded != self.wall {
            if self.panel.is_some() {
                images.want(&self.wall, 480, 270)
            } else {
                images.want(&self.wall, 1920, 1080)
            }
        }
        let home = self.page == Home;
        let catalog = self.page.catalog();
        let layout = strv(&prefs["layout"]);
        let browse = catalog && self.data.contains_key("browse");
        let gallery = catalog && !browse && layout == "Gallery";
        let side = catalog && !browse && layout == "Apple TV";
        let prime = catalog && !browse && layout == "Prime Video";
        let spotlight = catalog && !browse && layout == "Spotlight";
        let grid = browse || gallery;
        let watched = catalog && self.rows.get(1).is_some_and(|r| r.key == "featured");
        let providers = watched && self.rows.get(2).is_some_and(|r| r.key == "services");

        let cfg = get(&self.data, "settings");
        let glass = glass_layout(cfg);
        let title_page = catalog
            && matches!(
                episode_layout(&self.data, self.page),
                "Watched" | "Title page"
            )
            && self.menus.last().is_some_and(|m| m.kind == Episodes);
        if self.panel.is_some() {
            g.video();
            let strength = match strv(&cfg["screenGlass"]) {
                "0" => 0.,
                "10" => 0.10,
                "50" => 0.50,
                "100" => 1.,
                _ => 0.30,
            };
            g.shade = if self.loaded.is_empty() || self.loaded != self.wall {
                1.
            } else {
                1. - strength
            };
            if g.shade == 1. {
                g.tint = [0.09, 0.10, 0.13, 0.94];
            }
        } else if self.player.active() {
            self.player.draw(g)
        } else if title_page && self.slide >= 100. && !self.closing {
            g.begin_opaque()
        } else {
            g.begin();
            if cfg["profilesOff"] != true {
                for p in list(&cfg["profiles"]["list"]) {
                    let face = strv(&p["face"]);
                    if face.chars().count() == 1 && crate::service::FACES.contains(face) {
                        let key = format!("@face:{face}");
                        if !g.cached(&key) {
                            images.want(&key, 64, 64)
                        }
                    }
                }
            }
            if liquid_catalog {
                g.rect([0., 0., 1920., 1080.], 0., [0.043, 0.063, 0.125, 0.9]);
            } else if !home && !dark {
                let (v, a) = if glass {
                    (11. / 255., 0.74)
                } else {
                    (9. / 255., 0.78)
                };
                g.rect([0., 0., 1920., 1080.], 0., [v, v, v, a]);
            }
            if catalog {
                if grid {
                    let title = if gallery {
                        if self.page == Tv {
                            "Browse titles"
                        } else {
                            "Browse anime"
                        }
                    } else {
                        strv(&get(&self.data, "browse")["section"])
                    };
                    g.text(title, [88.32, 115., 340., 60.], 42, WHITE, false);
                    let view = get(&self.data, "browse");
                    let text = if title == "Schedule" {
                        strv(&view["result"]["date"])
                    } else {
                        strv(&view["summary"])
                    };
                    g.text(text, [425., 118., 1400., 55.], 23, SUB, false);
                } else if watched {
                    if self.vertical < 662. {
                        catalog::watched(
                            g,
                            &mut images,
                            &self.rows[1],
                            self.at == 1,
                            -self.vertical,
                            &self.data,
                            &mut self.hits,
                        )
                    }
                } else if let Some(row) = self.rows.get(self.at.max(1)) {
                    if spotlight {
                        catalog::preview(g, &mut images, row)
                    } else {
                        catalog::featured(
                            g,
                            &mut images,
                            row,
                            if side { 296. } else { 0. },
                            if prime { 38. } else { 0. },
                        );
                    }
                }
                if side {
                    catalog::side(g, &self.rows[0], self.at == 0, &mut self.hits)
                } else {
                    catalog::header(g, &self.rows[0], self.at == 0, &mut self.hits);
                }
            } else {
                home::header(
                    g,
                    &self.rows[0],
                    cfg,
                    &self.clock,
                    self.page,
                    self.at == 0 && self.wall_control.is_none(),
                    &mut self.hits,
                );
                if self.page == Walls {
                    gallery::header(g, &self.data, self.wall_control, &mut self.hits);
                }
            }
            if self.page == Pc {
                moving |= pc_grid::draw(
                    g,
                    &mut images,
                    &mut self.rows,
                    &mut self.hits,
                    &mut self.pc,
                    pc_grid::Layout {
                        at: self.at,
                        dt,
                        theme: strv(&cfg["pcTheme"]),
                    },
                );
            } else if home {
                for (i, r) in self.rows.iter_mut().enumerate().skip(1) {
                    if r.title == "Inputs" {
                        moving |= home::ports(
                            g,
                            &mut images,
                            r,
                            (i, i == self.at),
                            cfg,
                            &mut self.hits,
                            dt,
                        )
                    } else {
                        moving |= home::dock(
                            g,
                            &mut images,
                            r,
                            i,
                            home::DockFocus {
                                focused: i == self.at,
                                editing: self.moving_dock,
                            },
                            &mut self.hits,
                            dt,
                        )
                    }
                }
            } else {
                let (w, h, pitch, stride) = if spotlight {
                    (206., 116., 232., 142.)
                } else if grid {
                    (230.13, 332.16, 252.21, 430.)
                } else if catalog {
                    (230.4, 337.92, 253.056, 503.)
                } else if self.page == Walls {
                    if glass {
                        (405.5, 243.3, 435.5, 301.3)
                    } else {
                        (397.5, 238.5, 427.5, 296.5)
                    }
                } else {
                    if glass {
                        (258.6667, 145.5, 290.6667, 205.5)
                    } else {
                        (183.75, 103.36, 213.75, 161.36)
                    }
                };
                let (left, top_edge, clip_h, padding) = if spotlight {
                    (820., 132., 925., 12.)
                } else if watched {
                    (96., 104., 976., 10.)
                } else if grid {
                    (88.32, 180., 900., 18.)
                } else if catalog {
                    (
                        if side { 384. } else { 88.32 },
                        if prime { 521. } else { 484. },
                        if prime { 559. } else { 596. },
                        14.,
                    )
                } else if self.page == Walls {
                    (if glass { 104. } else { 120. }, 208., 824., 20.)
                } else if glass {
                    (104., 118., 922., 24.)
                } else {
                    (120., 184., 800., 20.)
                };
                if self.page == Apps && !glass {
                    g.text("All apps", [120., 114., 1420., 64.], 30, WHITE, false)
                }
                // Keep the grid still until focus reaches the edge. Continue from the current
                // frame when a held arrow changes direction, even on a short final row.
                // The final grid row is a compact toolbar, not a poster shelf.
                let footer = browse && self.rows.len() > 1;
                let offset = |i: usize| -> f32 {
                    if !watched || i <= 1 {
                        return i.saturating_sub(1) as f32 * stride;
                    }
                    if providers && i == 2 {
                        return 558.;
                    }
                    558. + if providers { 134. } else { 0. }
                        + i.saturating_sub(if providers { 3 } else { 2 }) as f32 * stride
                };
                let content = if watched {
                    offset(self.rows.len()) + padding + 20.
                } else {
                    self.rows.len().saturating_sub(1) as f32 * stride
                        + padding
                        + if footer { 90. - stride } else { 4. }
                };
                let max = (content - clip_h).max(0.);
                let top = offset(self.at);
                if watched {
                    self.scroll_goal = if self.at <= 1 {
                        0.
                    } else {
                        (top - 130.).max(0.)
                    };
                } else if spotlight {
                    self.scroll_goal = (top - 367.).max(0.);
                } else if catalog && !grid {
                    self.scroll_goal = top;
                } else if self.at > 0 {
                    let bottom = top
                        + padding
                        + if footer && self.at + 1 == self.rows.len() {
                            90.
                        } else if grid {
                            h + 76.
                        } else {
                            h + 54.
                        };
                    if top + padding < self.scroll_goal + 24. {
                        self.scroll_goal = top + padding - 24.;
                    } else if bottom > self.scroll_goal + clip_h {
                        self.scroll_goal = bottom - clip_h;
                    }
                } else if self.wall_control.is_some() {
                    self.scroll_goal = 0.;
                }
                self.scroll_goal = self.scroll_goal.clamp(0., max);
                moving |= ease(&mut self.vertical, self.scroll_goal, dt);
                if self.rows.len() == 1 {
                    let waiting = if browse {
                        self.next_grid.is_some()
                            || self.wait.iter().any(|k| k.starts_with("browse-"))
                    } else {
                        self.wait.contains(self.page.kind())
                    };
                    g.text(
                        if self.page == Walls && !waiting {
                            if get(&self.data, "walls")["refreshing"] == true {
                                "Looking for wallpapers…"
                            } else if get(&self.data, "filter") == "favorites" {
                                "Hold OK on a wallpaper to mark it as a favorite."
                            } else {
                                "No wallpapers in this category."
                            }
                        } else if waiting {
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
                g.clip(Some([
                    left - 24.,
                    top_edge,
                    if spotlight {
                        1090.
                    } else if side {
                        1496.
                    } else {
                        1968. - left * 2.
                    },
                    clip_h,
                ]));
                // Skip whole rows outside the scissor region on long lists.
                let first = if watched {
                    1
                } else {
                    ((self.vertical - padding) / stride).floor().max(0.) as usize
                };
                for (i, r) in self.rows.iter_mut().enumerate().skip(1 + first) {
                    let y = top_edge + padding + offset(i) - self.vertical;
                    if y + stride < top_edge {
                        continue;
                    }
                    if r.key == "services" {
                        let max = (r.items.len() as f32 * 219. - 1740.).max(0.);
                        moving |= ease(
                            &mut r.scroll,
                            (r.at as f32 * 219. - 715.).clamp(0., max),
                            dt,
                        );
                        for (j, t) in r.items.iter().enumerate() {
                            let x = left + j as f32 * 219. - r.scroll;
                            if x + 204. < left || x > 1825. {
                                continue;
                            }
                            let q = [x, y, 204., 98.];
                            let on = self.at == i && r.at == j;
                            g.rect(q, 17., if on { WHITE } else { SOFT });
                            if t.icon.is_empty()
                                || !g.image(&t.icon, [x + 25., y + 20., 154., 58.], 0., false)
                            {
                                if !t.icon.is_empty() {
                                    images.want(&t.icon, 192, 80)
                                }
                                g.text(&t.title, q, 21, if on { INK } else { WHITE }, true)
                            }
                            if y >= top_edge && y < 1080. {
                                self.hits.push((q, Focus::Body(i, j)))
                            }
                        }
                        continue;
                    }
                    if y > top_edge + clip_h {
                        break;
                    }
                    let mut top = y;
                    if grid && !matches!(r.items.first().map(|t| &t.action), Some(Detail(_))) {
                        if i == 1 {
                            g.text(&r.title, [left, y, 1500., 50.], 28, SUB, false);
                        }
                        let button_y = y + if i == 1 { 60. } else { 0. };
                        let mut x = left;
                        for (j, t) in r.items.iter().enumerate() {
                            let width = g.measure(&t.title, 23) + 64.;
                            let q = [x, button_y, width, 62.];
                            let active = i == self.at && j == r.at;
                            g.rect(q, 31., if active { WHITE } else { SOFT });
                            g.text(&t.title, q, 23, if active { INK } else { WHITE }, true);
                            if button_y >= top_edge && button_y + 62. <= 1080. {
                                self.hits.push((q, Focus::Body(i, j)));
                            }
                            x += width + 16.;
                        }
                        continue;
                    }
                    if spotlight {
                        if let Some(t) = r.items.first() {
                            let q = [left, y, 1000., 128.];
                            let on = i == self.at;
                            g.rect(q, 20., if on { WHITE } else { SOFT });
                            let art = if let Detail(d) = &t.action {
                                strv(&d["banner"])
                            } else {
                                ""
                            };
                            if !art.is_empty()
                                && !g.image(art, [left + 6., y + 6., w, h], 15., true)
                            {
                                images.want(art, 400, 226)
                            }
                            let color = if on { INK } else { WHITE };
                            g.text(
                                &t.title,
                                [left + pitch, y + 15., 738., 52.],
                                28,
                                color,
                                false,
                            );
                            g.text(
                                &t.note,
                                [left + pitch, y + 70., 738., 37.],
                                20,
                                color,
                                false,
                            );
                            let a = y.max(top_edge);
                            let b = (y + 128.).min(top_edge + clip_h);
                            if b > a {
                                self.hits.push(([left, a, 1000., b - a], Focus::Body(i, 0)))
                            }
                        }
                        continue;
                    }
                    let ranked = catalog && !grid && r.key == "ranked";
                    let (w, h, pitch, inset) = if ranked {
                        (207.36, 289.92, 351., 120.)
                    } else if catalog && !grid && r.key == "wide" {
                        if layout == "Prime Video" {
                            (422.4, 238.08, 445.056, 0.)
                        } else if side {
                            (460.8, 218.496, 483.456, 0.)
                        } else {
                            (388.8, 218.496, 411.456, 0.)
                        }
                    } else {
                        (w, h, pitch, 0.)
                    };
                    if catalog && !grid {
                        g.text(&r.title, [left, y, 1460., 42.], 34, WHITE, false);
                        if !watched && !ranked {
                            let count = r.items.len();
                            g.text(
                                &format!(
                                    "{} {}",
                                    count,
                                    if count == 1 { "title" } else { "titles" }
                                ),
                                [1630., y, 185., 42.],
                                19,
                                SUB,
                                true,
                            );
                        }
                        top += 55.;
                        let target = (r.at as f32 * pitch - 710.).clamp(
                            0.,
                            (r.items.len() as f32 * pitch - if side { 1482. } else { 1778. })
                                .max(0.),
                        );
                        moving |= ease(&mut r.scroll, target, dt);
                    }
                    r.prepare_zoom();
                    let first_card = ((40. + r.scroll - left - w) / pitch).ceil().max(0.) as usize;
                    for (j, t) in r.items.iter().enumerate().skip(first_card) {
                        let x = left + inset + j as f32 * pitch - r.scroll;
                        if x > 1880. {
                            break;
                        }
                        let active = i == self.at && r.at == j;
                        if matches!(t.action, HiddenApps) {
                            let button = [x, top + h * 0.5 - 25., w, 50.];
                            g.rect(button, 23., if active { WHITE } else { SOFT });
                            g.text(
                                "Hidden apps",
                                button,
                                19,
                                if active { INK } else { WHITE },
                                true,
                            );
                            self.hits.push((button, Focus::Body(i, j)));
                            continue;
                        }
                        let q = {
                            let zoom = &mut r.zoom[j];
                            moving |= ease(zoom, if active { 100. } else { 0. }, dt);
                            let growth = *zoom
                                * if catalog {
                                    0.0002
                                } else if self.page == Apps {
                                    0.00045
                                } else {
                                    0.0003
                                };
                            [
                                x - w * growth,
                                top - h * growth,
                                w * (1. + 2. * growth),
                                h * (1. + 2. * growth),
                            ]
                        };
                        if ranked {
                            g.text(
                                &(j + 1).to_string(),
                                [x - inset, top + 60., inset, 220.],
                                if j == 9 { 99 } else { 176 },
                                SUB,
                                true,
                            );
                        }
                        images.card(
                            g,
                            q,
                            t,
                            active,
                            self.page != Apps,
                            if catalog {
                                24.
                            } else if self.page == Walls {
                                18.
                            } else if glass {
                                24.
                            } else {
                                16.
                            },
                        );
                        if catalog {
                            if t.progress > 0. {
                                let [cx, cy, cw, ch] = q;
                                g.rect(
                                    [cx + 8., cy + ch - 14., cw - 16., 6.],
                                    3.,
                                    [0., 0., 0., 0.75],
                                );
                                g.rect(
                                    [cx + 8., cy + ch - 14., (cw - 16.) * t.progress, 6.],
                                    3.,
                                    [1., 0.14, 0.2, 1.],
                                )
                            }
                            if let Detail(d) = &t.action {
                                if let Some(n) = d["number"]
                                    .as_u64()
                                    .filter(|_| self.page != Tv || d["format"] != "Movie")
                                {
                                    let badge = [x + 11., top + 10., 96., 34.];
                                    g.rect(badge, 12., [0., 0., 0., 0.78]);
                                    let text = if self.page == Tv {
                                        format!("S{} E{n}", d["season"].as_u64().unwrap_or(1))
                                    } else {
                                        format!("EP {n}")
                                    };
                                    g.text(&text, badge, 18, WHITE, true)
                                }
                            }
                            if !ranked {
                                g.text(
                                    &t.title,
                                    [x + 2.5, top + h + 12.5, w - 5., 29.],
                                    23,
                                    WHITE,
                                    false,
                                );
                                g.text(
                                    &t.note,
                                    [x + 2.5, top + h + 45., w - 5., 25.],
                                    19,
                                    SUB,
                                    false,
                                );
                            }
                            let l = q[0].max(left - 24.);
                            let right = (q[0] + q[2]).min(if side { 1856. } else { 1944. - left });
                            let y = q[1].max(top_edge);
                            let bottom = (q[1] + q[3]).min(top_edge + clip_h);
                            if right > l && bottom > y {
                                self.hits
                                    .push(([l, y, right - l, bottom - y], Focus::Body(i, j)));
                            }
                            continue;
                        }
                        gallery::badges(g, t, [x, top, w, h]);
                        if self.page == Apps && glass && !active {
                            self.hits.push((q, Focus::Body(i, j)));
                            continue;
                        }
                        g.text(
                            &t.title,
                            [x, top + h + 10., w, 22.],
                            16,
                            if active { WHITE } else { SUB },
                            true,
                        );
                        self.hits.push((q, Focus::Body(i, j)))
                    }
                }
                g.clip(None);
            }
            if self.moving_dock || get(&self.data, "picking") == true {
                let hint = if self.moving_dock {
                    "◀ ▶  move   ·   OK  place"
                } else {
                    "OK adds or removes an app  ·  BACK when done"
                };
                let w = g.measure(hint, 18) + 40.;
                let q = [
                    960. - w / 2.,
                    if self.moving_dock { 700. } else { 1000. },
                    w,
                    44.,
                ];
                g.rect(q, 22., [0., 0., 0., 0.8]);
                g.text(hint, q, 18, WHITE, true);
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
        if let Some(m) = self.menus.last_mut() {
            self.hits.clear();
            let progress = self.slide / 100.;
            g.alpha = progress;
            if m.kind == Recent {
                g.rect(
                    [0., 0., 1920., 1080.],
                    0.,
                    [0.039, 0.039, 0.039, if glass { 0.53 } else { 0.965 }],
                );
            }
            if m.kind == Article {
                let r = &m.groups[0];
                let y = 97. + (1. - progress) * 38.;
                g.glass([238., y, 1444., 890.], 36.);
                g.text(&r.title, [294., y + 37., 1320., 74.], 39, WHITE, false);
                let goal =
                    (r.at.saturating_sub(7).min(r.items.len().saturating_sub(15)) * 46) as f32;
                moving |= ease(&mut m.scroll, goal, dt);
                let top = y + 138.;
                g.clip(Some([290., top, 1340., 690.]));
                for (i, line) in r
                    .items
                    .iter()
                    .enumerate()
                    .skip((m.scroll / 46.) as usize)
                    .take(16)
                {
                    let py = top + i as f32 * 46. - m.scroll;
                    let last = i + 1 == r.items.len();
                    let q = [294., py, if last { 156. } else { 1320. }, 44.];
                    if last {
                        g.rect(q, 22., WHITE);
                        if py >= top && py + 44. <= top + 690. {
                            self.hits.push((q, Focus::Option(0, i)))
                        }
                    }
                    g.text(&line.title, q, 26, if last { INK } else { WHITE }, last)
                }
                g.clip(None);
            } else if m.kind == Keyboard {
                search::draw(
                    g,
                    m.current(),
                    strv(get(
                        &self.data,
                        if self.data.contains_key("keyboard-for") { "name-draft" } else { "query" },
                    )),
                    &mut self.hits,
                    progress,
                )
            } else if title_page {
                moving |= title_page::TitlePage {
                    menu: m,
                    data: &self.data,
                    loading: self.wait.contains(&format!("detail-{}", self.serial)),
                    scroll: &mut self.episode_scroll,
                    motion: Motion { progress, dt },
                }
                .draw(g, &mut images, &mut self.hits);
            } else if m.kind == Episodes {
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
                let layout = episode_layout(&self.data, self.page);
                let start = episode_start(r);
                for (j, t) in r.items.iter().enumerate().take(start) {
                    let q = [706., y + 148. + j as f32 * 78., 951., 68.];
                    item(g, q, t, r.at == j);
                    self.hits.push((q, Focus::Option(0, j)));
                }
                let cols = episode_columns(layout);
                let thumbs = matches!(layout, "Title page" | "Watched" | "Thumbnails");
                let pitch = if thumbs {
                    if cols == 4 {
                        204.
                    } else {
                        163.
                    }
                } else if cols == 6 {
                    118.
                } else {
                    78.
                };
                let top = y + 148. + start as f32 * 78.;
                let height = y + 850. - top;
                let count = r.items.len().saturating_sub(start).div_ceil(cols);
                let line = r.at.saturating_sub(start) / cols;
                let target = ((line as f32 + 0.5) * pitch - height * 0.5)
                    .clamp(0., (count as f32 * pitch - height).max(0.));
                moving |= ease(&mut self.episode_scroll, target, dt);
                let width = 964. / cols as f32;
                let first = (self.episode_scroll / pitch) as usize;
                g.clip(Some([700., top, 972., height]));
                for (j, t) in r
                    .items
                    .iter()
                    .enumerate()
                    .skip(start + first * cols)
                    .take(((height / pitch).ceil() as usize + 1) * cols)
                {
                    let i = j - start;
                    let x = 706. + (i % cols) as f32 * width;
                    let py = top + (i / cols) as f32 * pitch - self.episode_scroll;
                    let w = width - 13.;
                    let h = pitch - 10.;
                    let q = [x, py, w, h];
                    let on = j == r.at;
                    if cols <= 2 {
                        item(g, q, t, on)
                    } else {
                        let ink = if on { INK } else { WHITE };
                        g.rect(q, 14., if on { WHITE } else { SOFT });
                        if thumbs {
                            let art = if t.icon.is_empty() {
                                strv(&d["banner"])
                            } else {
                                &t.icon
                            };
                            if !art.is_empty()
                                && !g.image(art, [x + 6., py + 6., w - 12., h - 72.], 9., true)
                            {
                                images.want(art, 340, 195)
                            }
                        } else if let Action::Open(route) = &t.action {
                            g.text(
                                &route["episode"].to_string(),
                                [x, py + 3., w, 44.],
                                31,
                                ink,
                                true,
                            )
                        }
                        let label = t
                            .title
                            .split_once("    ")
                            .filter(|_| !thumbs)
                            .map_or(t.title.as_str(), |(_, v)| v);
                        g.text(label, [x + 7., py + h - 63., w - 14., 32.], 18, ink, true);
                        g.text(&t.note, [x + 7., py + h - 31., w - 14., 25.], 16, ink, true)
                    }
                    let a = py.max(top);
                    let b = (py + h).min(top + height);
                    if b > a {
                        self.hits.push(([x, a, w, b - a], Focus::Option(0, j)))
                    }
                }
                g.clip(None);
            } else if m.kind == Options(Section::Remote) {
                remote::draw(g, m.current(), &self.data, &mut self.hits);
            } else if let Options(_) = m.kind {
                moving |= preferences::options(
                    g,
                    m,
                    &self.wheel,
                    &self.data,
                    &mut self.hits,
                    progress,
                    dt,
                );
            } else if m.kind == Recent {
                moving |= overlays::recent(
                    g,
                    &mut images,
                    m,
                    self.recent_lane,
                    self.wait.contains("recent"),
                    Motion { progress, dt },
                    &mut self.hits,
                );
            } else if matches!(m.kind, Inputs | ManageInputs) {
                overlays::picker(
                    g,
                    cfg,
                    m,
                    progress,
                    self.wait.contains("inputs"),
                    &mut self.hits,
                );
            } else if m.kind == Quick {
                moving |= quick::draw(
                    g,
                    &mut images,
                    &mut self.drawer,
                    &self.clock,
                    progress,
                    dt,
                    &mut self.hits,
                );
            } else {
                moving |= preferences::draw(g, &self.data, m, &mut self.hits, progress, dt);
            }
            g.alpha = 1.
        }
        if let Some(menu) = &self.context_menu {
            gallery::context(g, menu, &mut self.hits);
        }
        if let Some((msg, _)) = &self.notice {
            g.rect([442., 957., 1036., 74.], 32., [0.04, 0.04, 0.055, 0.94]);
            g.text(msg, [473., 957., 974., 74.], 23, WHITE, true)
        }
        moving | self.intro.draw(g)
    }
}
