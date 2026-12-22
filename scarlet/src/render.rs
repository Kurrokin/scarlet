#[path = "catalog.rs"]
pub(super) mod catalog;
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
pub(super) mod preferences;
#[path = "quick.rs"]
mod quick;
// All layout units refer to Aurora's 1920 x 1080 canvas.
fn paint_theme(g: &mut Gpu, cfg: &Value) {
    let glass = glass_layout(cfg);
    let (base, opacity) = match (glass, strv(&cfg["glassTint"])) {
        (false, _) => (26., 0.46),
        (true, "classic") => (49., 0.34),
        _ => (53., 0.50),
    };
    (g.tint, g.shade) = material(cfg, base, opacity);
    g.liquid = glass;
}
/// The two CSS layers of a glass surface (its tint over its own shade) as one colour and one amount. The shader only mixes
/// the result with the blur.
fn material(cfg: &Value, base: f32, opacity: f32) -> ([f32; 4], f32) {
    let tint = strv(&cfg["glassTint"]);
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
    ([red, green, blue, 1.], under + strength)
}
/// Layers that fill the screen: once they are in, nothing below them is drawn.
fn covers(kind: Panel) -> bool {
    matches!(
        kind,
        Launcher | Television | Recent | Episodes | Options(Section::Remote)
    )
}
/// Fills the screen for a settings page, the remote page or Recents.
/// Opaque, so nothing under it has to be drawn.
fn veil(g: &mut Gpu, cfg: &Value, glass: bool) {
    let screen = [0., 0., 1920., 1080.];
    if g.midnight {
        g.rect(screen, 0., [0.047, 0.051, 0.075, 1.])
    } else if glass {
        let (tint, shade) = material(cfg, 20., 0.56);
        g.veil(tint, shade)
    } else {
        g.rect(screen, 0., [0.04, 0.04, 0.04, 1.])
    }
}
pub(super) fn grow([x, y, w, h]: Rect, n: f32) -> Rect {
    [x - n, y - n, w + n * 2., h + n * 2.]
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
        if network(key) && self.waiting.iter().filter(|k| network(k)).nth(3).is_some() {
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
            if g.midnight && !cover {
                g.ring(q, radius)
            } else {
                g.rect(grow(q, 4.), radius + 4., [1., 1., 1., 0.95])
            }
        }
        if !on && !cover {
            g.shadow(q, radius, 5., 14., 0.35);
        }
        // A cover hides its plate once it is in.
        if !cover || !g.settled(&t.icon) {
            g.rect(q, radius, t.background)
        }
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
    /// Draws a frame. After a key or a reply the letters it needs are collected first and sent to the GPU in one piece:
    /// sending some between two batches of the same frame makes the driver wait for the first batch each time.
    pub fn present(&mut self, g: &mut Gpu, dt: f32, fresh: bool) -> bool {
        if fresh {
            g.dry = true;
            self.frame(g, 0.);
            g.flush();
            g.dry = false
        }
        self.frame(g, dt)
    }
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
            // The Up Next picture fades in too.
            return motion | std::mem::take(&mut g.fading);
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
            if self.menus.iter().any(|m| m.kind == Episodes) {
                "DM Sans"
            } else if dark || liquid_catalog {
                "Outfit"
            } else {
                ""
            }
        } else {
            ""
        });
        // The large numerals of a Top 10 cost a frame when they come all at once: one per frame, before they are in view.
        if !g.dry && self.page.catalog() && self.menus.is_empty() && self.rows.iter().any(|r| r.key == "ranked") {
            moving |= g.numerals()
        }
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

        let cfg = get(&self.data, "settings");
        let glass = glass_layout(cfg);
        let panel_open = !self.menus.is_empty() && !self.closing;
        let title_page = catalog && self.menus.last().is_some_and(|m| m.kind == Episodes);
        // Progress in the catalog's own accent.
        let site = self.page == Tv && matches!(layout, "Watched" | "");
        let accent = match layout {
            _ if liquid_catalog => [0.514, 0.925, 1., 1.],
            _ if !dark => WHITE,
            "Netflix" => [1., 0.212, 0.278, 1.],
            "Prime Video" => [0.412, 0.792, 1., 1.],
            _ if site => [0.847, 0.984, 1., 1.],
            _ if self.page == Tv => [0.584, 0.906, 0.922, 1.],
            _ => [1., 0.333, 0.431, 1.],
        };
        let theme = catalog::Theme {
            layout: if browse { "" } else { layout },
            aurora: !dark && !liquid_catalog,
            plain: (dark || liquid_catalog) && !site,
            over_art: !grid && !spotlight,
            tabs_only: false,
            accent,
        };
        let title_theme = catalog::Theme {
            layout: "",
            over_art: true,
            tabs_only: true,
            ..theme
        };
        // Every face while the profile pages are open, so the picker never shows an empty disc for long; otherwise only
        // those in use.
        let picking = self
            .menus
            .iter()
            .any(|m| matches!(m.kind, Options(Section::Profiles | Section::PersonPicture(_))));
        if picking || (cfg["profilesOff"] != true && !self.player.active()) {
            for c in crate::service::FACES.chars() {
                if !picking
                    && !list(&cfg["profiles"]["list"])
                        .iter()
                        .any(|p| strv(&p["face"]).starts_with(c))
                {
                    continue;
                }
                let key = format!("@face:{c}");
                if !g.cached(&key) {
                    images.want(&key, 64, 64)
                }
            }
        }
        // The page below a layer that covers the screen is not drawn at all.
        let covered = self
            .menus
            .iter()
            .enumerate()
            .any(|(i, m)| covers(m.kind) && (i == 0 || entered(m.opened) >= 1.));
        if self.panel.is_some() {
            // Recently opened darkens what is on screen (Aurora's overlay does too); the other panels leave it as it is.
            let recent = self.menus.iter().rev().find(|m| m.kind == Recent);
            let last = self.menus.last().is_some_and(|m| m.kind == Recent);
            g.video_dimmed(recent.map_or(0., |m| 0.55 * if last { self.slide / 100. * entered(m.opened) } else { 1. }));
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
                // Aurora's graphite with the viewer's own tint, dense enough to read over a bright picture.
                let (tint, amount) = material(cfg, 34., 1.);
                let rest = 34. / 255. * (1. - amount);
                g.tint = [tint[0] + rest, tint[1] + rest, tint[2] + rest, 0.94];
            }
        } else if self.player.active() {
            self.player.draw(g)
        } else if covered && self.slide >= 100. && !self.closing {
            g.begin_opaque()
        } else {
            let page_scrim = !liquid_catalog && !home && !dark;
            if liquid_catalog {
                g.begin_field()
            } else if !page_scrim {
                g.begin()
            }
            if page_scrim {
                let (v, a) = if glass {
                    (11. / 255., 0.74)
                } else {
                    (9. / 255., 0.78)
                };
                g.begin_page([v, v, v, 1.], a);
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
                    g.title(title, [88.32, 115., 350., 60.], 50, WHITE, false);
                    let view = get(&self.data, "browse");
                    let text = if title == "Schedule" {
                        strv(&view["result"]["date"])
                    } else {
                        strv(&view["summary"])
                    };
                    g.text(text, [455., 118., 1370., 55.], 23, SUB, false);
                } else if watched {
                    // The hero leaves as the page scrolls; nothing of it passes behind the header.
                    g.alpha = (1. - self.vertical / 350.).clamp(0., 1.);
                    if g.alpha > 0. {
                        moving |= catalog::watched(
                            g,
                            &mut images,
                            &mut self.hero,
                            &self.rows[1],
                            self.at == 1,
                            -self.vertical,
                            &self.data,
                            dt,
                            &mut self.hits,
                        )
                    }
                    g.alpha = 1.
                } else if let Some(row) = self.rows.get(self.at.max(1)) {
                    moving |= if spotlight {
                        catalog::preview(g, &mut images, &mut self.hero, row, dt)
                    } else {
                        catalog::featured(
                            g,
                            &mut images,
                            &mut self.hero,
                            &self.rows,
                            self.at,
                            theme,
                            &self.data,
                            dt,
                            &mut self.hits,
                        )
                    }
                }
                if side {
                    catalog::side(g, &self.rows[0], self.at == 0, &mut self.hits)
                } else {
                    catalog::header(g, &self.rows[0], self.at == 0, theme, &mut self.hits);
                }
            } else {
                // Under an open panel nothing on Home looks focused.
                home::header(
                    g,
                    &self.rows[0],
                    cfg,
                    &self.clock,
                    self.page,
                    self.at == 0 && self.wall_control.is_none() && !panel_open,
                    &mut self.hits,
                );
                if self.page == Walls {
                    gallery::header(g, &self.data, self.wall_control, &mut self.hits);
                }
            }
            // A launcher page comes in over 0.2 s, 12 px up (Aurora .view.enter).
            if !catalog {
                let t = (self.page_at.elapsed().as_secs_f32() / 0.2).min(1.);
                if t < 1. {
                    let e = 1. - (1. - t).powi(3);
                    g.alpha = e;
                    g.lift = 12. * (1. - e);
                    moving = true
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
                            (i, i == self.at && !panel_open),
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
                                focused: i == self.at && !panel_open,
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
                        if prime { 594. } else { 556. },
                        if prime { 486. } else { 524. },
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
                let rails = catalog && !grid && !spotlight;
                // Where each row starts. Shelves are as tall as their own cards.
                self.tops.clear();
                self.tops.push(0.);
                let mut next = 0.;
                for row in &self.rows[1..] {
                    self.tops.push(next);
                    next += match row.key {
                        "featured" => 558.,
                        "hero" => 0.,
                        key if rails => rail(key, layout)[4],
                        _ => stride,
                    }
                }
                self.tops.push(next);
                let tops = &self.tops;
                let offset = |i: usize| tops[i.min(tops.len() - 1)];
                let content = if rails {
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
                        // The next shelf's names stay whole or off the screen, never cut by its edge.
                        let above = match self.rows[self.at].key {
                            "wide" => 200.,
                            "services" => 130.,
                            _ => 180.,
                        };
                        (top - above).max(0.)
                    };
                } else if spotlight {
                    self.scroll_goal = (top - 367.).max(0.);
                } else if rails {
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
                moving |= glide(
                    &mut self.vertical,
                    &mut self.vertical_speed,
                    self.scroll_goal,
                    dt,
                );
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
                // Shelves run to the edges of the screen.
                let (edge, end) = if rails {
                    (if side { 326. } else { 0. }, 1920.)
                } else if spotlight {
                    (left - 24., left + 1066.)
                } else {
                    (left - 24., 1944. - left)
                };
                g.clip(Some([edge, top_edge, end - edge, clip_h]));
                // Skip whole rows outside the scissor region on long lists.
                let first = if rails {
                    0
                } else {
                    ((self.vertical - padding) / stride).floor().max(0.) as usize
                };
                for (i, r) in self.rows.iter_mut().enumerate().skip(1 + first) {
                    if matches!(r.key, "hero" | "featured") {
                        continue;
                    }
                    let y = (top_edge + padding + offset(i) - self.vertical).round();
                    if y + offset(i + 1) - offset(i) < top_edge {
                        continue;
                    }
                    if r.key == "services" {
                        let max = (r.items.len() as f32 * 219. - 1740.).max(0.);
                        r.target = (r.at as f32 * 219. - 715.).clamp(0., max);
                        moving |= glide(&mut r.scroll, &mut r.speed, r.target, dt);
                        for (j, t) in r.items.iter().enumerate() {
                            let x = (left + j as f32 * 219. - r.scroll).round();
                            if x + 204. < edge || x > end {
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
                                [left + pitch, y + 15., 700., 52.],
                                28,
                                color,
                                false,
                            );
                            // The episode a card leads to, else its genres.
                            let note = match &t.action {
                                Detail(d) if d["targetEpisode"].is_number() => {
                                    format!("Episode {}", d["targetEpisode"])
                                }
                                Detail(d) if !strv(&d["genres"]).is_empty() => {
                                    strv(&d["genres"]).to_owned()
                                }
                                _ => t.note.clone(),
                            };
                            g.text(
                                &note,
                                [left + pitch, y + 70., 700., 37.],
                                20,
                                color,
                                false,
                            );
                            g.icon("media-next", [left + 946., y + 50., 28., 28.], color);
                            let a = y.max(top_edge);
                            let b = (y + 128.).min(top_edge + clip_h);
                            if b > a {
                                self.hits.push(([left, a, 1000., b - a], Focus::Body(i, 0)))
                            }
                        }
                        continue;
                    }
                    let ranked = rails && r.key == "ranked";
                    let [w, h, pitch, inset, _] = if rails {
                        rail(r.key, layout)
                    } else {
                        [w, h, pitch, 0., 0.]
                    };
                    if rails {
                        g.title(&r.title, [left, y, 1460., 42.], 34, WHITE, false);
                        if !watched && !ranked {
                            let count = r.items.len();
                            let text = format!(
                                "{} {}",
                                count,
                                if count == 1 { "title" } else { "titles" }
                            );
                            // Ends where the page does.
                            let w = g.measure(&text, 21);
                            let right = if side { 1862.4 } else { 1831.7 };
                            g.text(&text, [right - w, y, w + 1., 42.], 21, SUB, false);
                        }
                        top += 55.;
                        r.target = (r.at as f32 * pitch - 710.).clamp(
                            0.,
                            (r.items.len() as f32 * pitch - if side { 1482. } else { 1778. })
                                .max(0.),
                        );
                        moving |= glide(&mut r.scroll, &mut r.speed, r.target, dt);
                    }
                    r.prepare_zoom();
                    let first_card = ((edge + r.scroll - left - inset - w) / pitch)
                        .ceil()
                        .max(0.) as usize;
                    for (j, t) in r.items.iter().enumerate().skip(first_card) {
                        let x = (left + inset + j as f32 * pitch - r.scroll).round();
                        if x - inset > end {
                            break;
                        }
                        let active = i == self.at && r.at == j;
                        if matches!(t.action, HiddenApps) {
                            let button = [x, top + h * 0.5 - 25., w, 50.];
                            if active {
                                g.focus(button, 23.)
                            } else {
                                g.rect(button, 23., SOFT)
                            }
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
                            // Dark numerals with a light outline, tucked behind the poster.
                            let number = (j + 1).to_string();
                            let (size, dy) = if j == 9 { (150, 123.) } else { (240, 92.) };
                            g.bold(|g| {
                                for (ox, oy) in [(-3., 0.), (3., 0.), (0., -3.), (0., 3.)] {
                                    g.text(
                                        &number,
                                        [x - inset + ox, top + dy + oy, 320., 220.],
                                        size,
                                        [0.694, 0.706, 0.745, 1.],
                                        false,
                                    )
                                }
                                g.text(
                                    &number,
                                    [x - inset, top + dy, 320., 220.],
                                    size,
                                    [0.035, 0.039, 0.063, 1.],
                                    false,
                                )
                            });
                        }
                        images.card(
                            g,
                            q,
                            t,
                            active,
                            self.page != Apps,
                            if watched && r.key != "wide" {
                                12.5
                            } else if catalog && (dark || liquid_catalog) {
                                16.
                            } else if catalog {
                                24.
                            } else if self.page == Walls {
                                if glass {
                                    24.
                                } else {
                                    18.
                                }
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
                                    accent,
                                )
                            }
                            if let Detail(d) = &t.action {
                                if let Some(n) = d["number"]
                                    .as_u64()
                                    .filter(|_| self.page != Tv || d["format"] != "Movie")
                                {
                                    let text = if self.page == Tv {
                                        format!("S{} E{n}", d["season"].as_u64().unwrap_or(1))
                                    } else {
                                        format!("EP {n}")
                                    };
                                    // At the bottom left, above the progress bar.
                                    let up = if t.progress > 0. { 56. } else { 42. };
                                    let w = g.measure(&text, 18) + 22.;
                                    let badge = [q[0] + 11.5, q[1] + q[3] - up, w, 31.];
                                    g.rect(badge, 8., [0.035, 0.039, 0.063, 0.88]);
                                    g.text(&text, badge, 18, WHITE, true)
                                }
                            }
                            if !ranked {
                                g.title(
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
                            let l = q[0].max(edge);
                            let right = (q[0] + q[2]).min(end);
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
        g.alpha = 1.;
        g.lift = 0.;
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
        // Aurora's layers: a settings screen stays under its panels and dialogs, and a panel stays under the one that opens
        // over it until it is covered.
        let mut enter = 1.;
        let count = self.menus.len();
        if count > 1 {
            let (under, top) = self.menus.split_at_mut(count - 1);
            enter = entered(top[0].opened);
            moving |= enter < 1.;
            let slide = self.slide / 100.;
            g.alpha = slide;
            self.idle_hits.clear();
            // A page that covers the screen only needs what is below it while it comes in.
            let from = under.iter().rposition(|m| covers(m.kind)).unwrap_or(0);
            if !covers(top[0].kind) || enter < 1. {
                for m in &mut under[from..] {
                    g.alpha = slide;
                    match m.kind {
                        Launcher | Television => {
                            preferences::draw(g, &self.data, m, &mut self.idle_hits, slide, dt);
                        }
                        Options(Section::Remote) => {
                            veil(g, cfg, glass);
                            remote::draw(g, m.current(), &self.data, &mut self.idle_hits)
                        }
                        Recent => {
                            if self.panel.is_none() {
                                veil(g, cfg, glass)
                            }
                            moving |= overlays::recent(
                                g,
                                &mut images,
                                m,
                                self.recent_lane,
                                self.wait.contains("recent"),
                                Motion {
                                    progress: slide,
                                    dt,
                                },
                                &mut self.idle_hits,
                            );
                        }
                        // Over a playing video the video itself is what lies below.
                        Episodes if !self.player.active() => {
                            moving |= title_page::TitlePage {
                                menu: m,
                                data: &self.data,
                                layout: episode_layout(&self.data, self.page),
                                accent,
                                hero: &mut self.title_hero,
                                loading: self.wait.contains(&format!("detail-{}", self.serial)),
                                scroll: &mut self.episode_scroll,
                                speed: &mut self.episode_speed,
                                motion: Motion {
                                    progress: slide,
                                    dt,
                                },
                                header: (!side).then_some((&self.rows[0], title_theme)),
                            }
                            .draw(g, &mut images, &mut self.idle_hits);
                        }
                        Quick => {
                            // Over another application the glass is see-through: the drawer leaves as its panel comes in.
                            let stays = if self.panel.is_some() && !dialog::is(top[0].kind) { 1. - enter } else { 1. };
                            if stays > 0. {
                                quick::draw(
                                    g,
                                    &mut images,
                                    &mut self.drawer,
                                    &self.clock,
                                    slide * stays,
                                    0.,
                                    &mut self.idle_hits,
                                );
                            }
                        }
                        Inputs if enter < 1. => {
                            g.alpha = slide * (1. - enter);
                            overlays::picker(g, cfg, m, slide, false, &mut self.idle_hits)
                        }
                        _ => {}
                    }
                }
            }
            g.alpha = slide;
            let below = &mut under[count - 2];
            if (enter < 1. || dialog::is(top[0].kind) || top[0].kind == Keyboard)
                && matches!(below.kind, Options(s) if s != Section::Remote)
                && !dialog::is(below.kind)
            {
                below.wrap(g, &self.data);
                preferences::options(
                    g,
                    below,
                    &self.wheel,
                    &self.data,
                    &mut self.idle_hits,
                    slide,
                    dt,
                );
            }
        }
        if let Some(m) = self.menus.last_mut() {
            self.hits.clear();
            let progress = self.slide / 100. * enter;
            g.alpha = progress;
            if matches!(m.kind, Recent | Options(Section::Remote)) && !(self.panel.is_some() && m.kind == Recent) {
                veil(g, cfg, glass)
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
                if self.data.contains_key("keyboard-for") {
                    dialog::backdrop(g)
                }
                search::draw(
                    g,
                    m.current(),
                    strv(get(
                        &self.data,
                        if self.data.contains_key("keyboard-for") {
                            "name-draft"
                        } else {
                            "query"
                        },
                    )),
                    &mut self.hits,
                    progress,
                )
            } else if title_page {
                moving |= title_page::TitlePage {
                    menu: m,
                    data: &self.data,
                    layout: episode_layout(&self.data, self.page),
                    accent,
                    hero: &mut self.title_hero,
                    loading: self.wait.contains(&format!("detail-{}", self.serial)),
                    scroll: &mut self.episode_scroll,
                    speed: &mut self.episode_speed,
                    motion: Motion { progress, dt },
                    header: (!side).then_some((&self.rows[0], title_theme)),
                }
                .draw(g, &mut images, &mut self.hits);
            } else if m.kind == Options(Section::Remote) {
                remote::draw(g, m.current(), &self.data, &mut self.hits);
            } else if let Options(_) = m.kind {
                m.wrap(g, &self.data);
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
        // On the way out: quicker, back along the same path (Aurora .leaving).
        if let Some((m, since)) = &mut self.leaving {
            let t = since.elapsed().as_secs_f32() / LEAVE;
            if t < 1. && !self.closing && !self.menus.is_empty() {
                g.alpha = 1. - t;
                self.idle_hits.clear();
                if matches!(m.kind, Inputs | ManageInputs) {
                    overlays::picker(g, cfg, m, 1. - 0.7 * t, false, &mut self.idle_hits)
                } else {
                    preferences::options(
                        g,
                        m,
                        &self.wheel,
                        &self.data,
                        &mut self.idle_hits,
                        1. - 0.7 * t,
                        dt,
                    );
                }
                g.alpha = 1.;
                moving = true
            } else {
                self.leaving = None
            }
        }
        if let Some((menu, since)) = &self.context_out {
            let t = since.elapsed().as_secs_f32() / LEAVE;
            if t < 1. && self.context_menu.is_none() {
                gallery::context(g, menu, &mut self.idle_hits, 1. - t);
                moving = true
            } else {
                self.context_out = None
            }
        }
        if let Some(menu) = &self.context_menu {
            let shown = entered(menu.opened);
            moving |= shown < 1.;
            gallery::context(g, menu, &mut self.hits, shown);
        }
        if let Some((msg, end)) = &self.notice {
            // Aurora's toast: near the top, as wide as its text, in and out over 0.25 s.
            let left = end
                .saturating_duration_since(Instant::now())
                .as_secs_f32();
            let shown = ((3. - left) / 0.25).min(left / 0.25).clamp(0., 1.);
            moving |= shown < 1.;
            g.alpha = shown;
            let w = (g.measure(msg, 20) + 52.).min(1500.);
            let top = if catalog && !home { 986. } else { 108. };
            let q = [960. - w / 2., top + 8. * (1. - shown), w, 48.];
            g.rect(q, 24., [0.09, 0.09, 0.09, 0.94]);
            g.text(msg, [q[0] + 26., q[1], w - 50., 48.], 20, WHITE, true);
            g.alpha = 1.
        }
        moving | self.intro.draw(g) | std::mem::take(&mut g.fading)
    }
}
