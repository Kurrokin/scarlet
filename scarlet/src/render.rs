#[path = "catalog.rs"]
pub(super) mod catalog;
#[path = "pc_grid.rs"]
mod pc_grid;
#[path = "title_page.rs"]
mod title_page;
use super::*;
use crate::model::{catalog_layout, crimson as part, layout_of, look, skinned, tempest as storm};
use crate::tints::{self, BLACK, BLUE_CRIMSON, BLUE_CRIMSON_BRIGHT, PLAIN};
#[path = "gallery.rs"]
mod gallery;
#[path = "home.rs"]
mod home;
#[path = "bar.rs"]
pub(super) mod bar;
#[path = "crimson.rs"]
mod crimson;
#[path = "tempest.rs"]
mod tempest;
#[path = "still.rs"]
pub(super) mod still;
#[path = "crimson_pages.rs"]
mod crimson_pages;
#[path = "overlays.rs"]
mod overlays;
#[path = "preferences.rs"]
pub(super) mod preferences;
#[path = "quick.rs"]
mod quick;
#[path = "hdmi_view.rs"]
mod hdmi_view;
pub(in crate::shell) use quick::spread;
// All layout units refer to Aurora's 1920 x 1080 canvas.
#[derive(Clone, Copy, PartialEq)]
enum Glass {
    /// The dock, the tabs and the clock.
    Bar,
    /// The HDMI shortcuts in Liquid Glass.
    Port,
    /// Quick Settings.
    Drawer,
    /// Panels, dialogs, popups, settings cards and Recents.
    Sheet,
}
/// What lies behind a glass surface.
#[derive(Clone, Copy, PartialEq)]
enum Behind {
    /// Blue Crimson's own light, on every page that does not show the wallpaper.
    Field,
    Wallpaper,
    /// Another application, as a blurred picture of the screen (Screen glass).
    Screen,
    /// Another application, without a picture of it.
    Nothing,
}
/// The glass of one kind of surface: Aurora's tint, shade and edges (app/themes.css).
/// Black, as the original menu of an input is. What was there before, for `lighten`.
fn blacken(g: &mut Gpu, on: bool) -> Option<(tints::Look, bool, bool)> {
    let was = on.then_some((g.look, g.midnight, g.liquid));
    if on {
        g.set_look(tints::BLACK);
        (g.midnight, g.liquid) = (true, true)
    }
    was
}
fn lighten(g: &mut Gpu, was: Option<(tints::Look, bool, bool)>) {
    if let Some((look, midnight, liquid)) = was {
        g.set_look(look);
        (g.midnight, g.liquid) = (midnight, liquid)
    }
}
fn surface(g: &mut Gpu, cfg: &Value, kind: Glass, behind: Behind) {
    let bar = matches!(kind, Glass::Bar | Glass::Port);
    if skinned(cfg) {
        return blue_crimson(g, cfg, kind, behind);
    }
    if crate::model::black(cfg) {
        g.edge = [0.; 3];
        (g.tint, g.shade) = ([0., 0., 0., 1.], 1.);
        return g.set_look(BLACK);
    }
    let tint = if g.midnight { None } else { tints::of(cfg, if bar { 1. } else { 0.8 }, 1., 0.6) };
    if let Some(tint) = tint {
        return stained(g, cfg, kind, behind, tint);
    }
    g.set_look(PLAIN);
    let glass = glass_layout(cfg);
    let classic = cfg["glassTint"] == "classic";
    let (base, opacity) = match kind {
        Glass::Drawer if glass => (53., 0.50),
        Glass::Drawer => (25., 0.52),
        Glass::Sheet => (40., 0.40),
        _ if !glass => (26., 0.46),
        _ if classic => (40., 0.40),
        _ => (53., 0.50),
    };
    g.edge = match kind {
        Glass::Bar if !glass => [0.12, 0., 0.],
        Glass::Bar => [0.22, 0.22, 0.],
        Glass::Port => [0.22, 0.18, 0.],
        _ => [0.24, 0.30, 0.16],
    };
    (g.tint, g.shade) = match behind {
        Behind::Wallpaper | Behind::Field => material(base, opacity * keep(cfg)),
        // The same glass as on Home (the owner, 2026-12-25); a bright picture behind it never takes white text away. The layouts
        // with second lines of text need a little more.
        Behind::Screen => {
            let need = ((g.picture - 0.38) / (g.picture - base / 255.).max(0.01)).clamp(0., 0.8);
            material(base, (opacity * keep(cfg)).max(if g.own { 0.60 } else { 0.42 }).max(if g.picture > 0.38 { need } else { 0. }))
        }
        Behind::Nothing => {
            // Aurora's graphite. Glass transparency lets some of the picture through, unblurred.
            let gray = 34. / 255.;
            ([gray, gray, gray, 0.6 + 0.34 * keep(cfg)], 1.)
        }
    };
}
/// Blue Crimson's glass: midnight blue. The tints do not touch it; Glass transparency takes away at most three quarters.
fn blue_crimson(g: &mut Gpu, cfg: &Value, kind: Glass, behind: Behind) {
    let ([red, green, blue], shade) = match (behind, kind) {
        (Behind::Wallpaper, Glass::Bar | Glass::Port) => ([22., 24., 58.], 0.52 * keep(cfg)),
        (Behind::Wallpaper, Glass::Drawer) => ([16., 18., 46.], 0.66 * keep(cfg)),
        (Behind::Wallpaper, Glass::Sheet) => ([16., 18., 46.], 0.70 * keep(cfg)),
        (Behind::Screen, _) => ([16., 18., 46.], (0.68 * keep(cfg)).max(0.60)),
        (Behind::Nothing, _) => ([17., 18., 44.], 1.),
        (Behind::Field, _) => ([16., 18., 46.], 1.),
    };
    let shade = shade.max(0.25);
    // Over its own light, which is smooth already, the glass needs no picture: the page itself shows through.
    let solid = match (behind, kind) {
        (Behind::Nothing, _) => 0.6 + 0.34 * keep(cfg),
        (Behind::Field, Glass::Bar | Glass::Port) => 0.52,
        (Behind::Field, _) => 0.62,
        _ => 1.,
    };
    g.edge = [0.20, 0.26, if matches!(kind, Glass::Bar | Glass::Port) { 0. } else { 0.18 }];
    g.tint = [red * shade / 255., green * shade / 255., blue * shade / 255., solid];
    g.shade = shade;
    g.set_look(if behind == Behind::Screen { BLUE_CRIMSON_BRIGHT } else { BLUE_CRIMSON })
}
/// The same surfaces in one of the eight colours. Glass transparency and Screen glass change only the dark layer under the
/// colour: the colour itself caps how bright the glass can get, so every step keeps white text readable.
fn stained(g: &mut Gpu, cfg: &Value, kind: Glass, behind: Behind, tint: tints::Tint) {
    let (dark, edge) = match kind {
        Glass::Bar | Glass::Port => (0.30, [0.34, 0.30, 0.]),
        Glass::Drawer => (0.34, [0.34, 0.38, 0.16]),
        Glass::Sheet => (0.38, [0.34, 0.38, 0.16]),
    };
    g.edge = edge;
    let amount = match behind {
        Behind::Wallpaper | Behind::Field => keep(cfg),
        Behind::Screen => keep(cfg).max(0.8),
        Behind::Nothing => {
            let [red, green, blue] = tint.look.fill;
            (g.tint, g.shade) = ([red, green, blue, 0.72 + 0.22 * keep(cfg)], 1.);
            return g.set_look(tint.flat);
        }
    };
    (g.tint, g.shade) = material(22., dark * amount);
    g.set_look(tint.look)
}
fn paint_theme(g: &mut Gpu, cfg: &Value) {
    g.liquid = glass_layout(cfg);
    g.midnight = midnight(cfg);
    surface(g, cfg, Glass::Bar, Behind::Wallpaper)
}
/// Where the clock, the button and the words of the header stand, for the inputs beside them.
fn corners_of(g: &mut Gpu, bar: Option<&bar::Bar>, cfg: &Value, clock: &clock::Clock, hits: &[(Rect, Focus)]) -> still::Corners {
    if let Some(bar) = bar {
        return bar.corners(g, cfg, clock);
    }
    let h = if g.liquid { 52. } else { 60. };
    let w = home::clock_room(g, cfg, clock);
    // The words are the header's own places, drawn just before.
    let words = hits.iter().filter(|(q, f)| matches!(f, Focus::Body(0, _)) && q[0] + q[2] < 1864. - h).fold([1920f32, 0f32], |[a, b], (q, _)| [a.min(q[0]), b.max(q[0] + q[2])]);
    still::Corners { clock: Some([56., 34., w, h]), button: [1864. - h, 34., h, h], knob: 1864. - h * 0.5, words, middle: 34. + h * 0.5, left: false }
}
/// The part of Scarlet a panel belongs to, for its theme. One that opened over Quick Settings or the settings looks like them.
fn part_of(menus: &[Menu], i: usize, page: &'static str) -> &'static str {
    for m in menus[..=i].iter().rev() {
        return match m.kind {
            Quick | Hdmi => "quick",
            Inputs | ManageInputs => "picker",
            Recent => "recents",
            Launcher | Television => "settings",
            Options(_) => continue,
            _ => page,
        };
    }
    page
}
/// Recently opened with a layout of its own lies over the page and does not cover it.
fn hides(kind: Panel, cfg: &Value) -> bool {
    covers(kind) && !(kind == Recent && !layout_of(cfg, "recents").is_empty())
}
/// Glass transparency: how much of the glass's own shade stays (Aurora's --glass-keep).
fn keep(cfg: &Value) -> f32 {
    match strv(&cfg["glassClear"]) {
        "0" => 1.,
        "30" => 0.7,
        "50" => 0.5,
        "100" => 0.15,
        _ => 0.9,
    }
}
/// A neutral grey over the blur, as one colour and one amount.
fn material(base: f32, opacity: f32) -> ([f32; 4], f32) {
    let gray = base * opacity / 255.;
    ([gray, gray, gray, 1.], opacity)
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
    if skinned(cfg) {
        g.crimson_field()
    } else if g.black() {
        g.rect(screen, 0., [0., 0., 0., 1.])
    } else if g.midnight {
        g.rect(screen, 0., [0.047, 0.051, 0.075, 1.])
    } else if glass {
        let tint = tints::of(cfg, 0.42, 0.55, 1.);
        // Over a picture of the screen, which can be a white page.
        let least = if g.over_picture { 0.72 } else { 0. };
        let before = g.look;
        let ((color, shade), look) = match tint {
            Some(tint) => (material(22., (0.50 * keep(cfg)).max(least)), tint.look),
            None => (material(20., (0.56 * keep(cfg).max(0.6)).max(least)), PLAIN),
        };
        g.set_look(look);
        g.veil(color, shade);
        g.set_look(before)
    } else {
        g.rect(screen, 0., [0.04, 0.04, 0.04, 1.])
    }
}
pub(super) fn grow([x, y, w, h]: Rect, n: f32) -> Rect {
    [x - n, y - n, w + n * 2., h + n * 2.]
}
type Recents = fn(&mut Gpu, &mut Images<'_>, &mut Menu, u8, bool, Motion, &mut Vec<(Rect, Focus)>) -> bool;
fn recent_of(cfg: &Value) -> Recents {
    match layout_of(cfg, "recents") {
        "crimson" => crimson::recents,
        "tempest" => tempest::recents,
        _ => overlays::recent,
    }
}
/// "Square corners" holds for the pages that open from that part too.
fn squared(cfg: &Value, part: &str) -> bool {
    crate::model::square(cfg, part)
}
/// An app's picture, in one size for every place: there is one for each name, so the first who asks would decide for all.
const APP: (u32, u32) = (336, 189);
type Picker = fn(&mut Gpu, &mut Images<'_>, &mut Menu, &Value, Option<&str>, f32, bool, f32, &mut Vec<(Rect, Focus)>) -> bool;
fn picker_of(cfg: &Value) -> Picker {
    if storm(cfg, "picker") { tempest::picker } else { crimson::picker }
}
struct Motion {
    progress: f32,
    dt: f32,
}
struct Images<'a> {
    svc: &'a Service,
    waiting: &'a mut HashSet<String>,
    failed: &'a mut HashMap<String, Instant>,
    /// How much the next card has grown, and whether its shadow is already drawn.
    scale: f32,
    bare: bool,
    /// The name stands under the next card: its cover does not show it as well while it loads.
    named: bool,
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
        // Only the middle of this picture is shown (Gpu::image).
        let zoom = if key == "@youtube" { 5 } else { 2 };
        // The decoder refuses a larger one, and the picture would never come.
        #[cfg(feature = "diagnostics")]
        assert!(crate::decode::valid(w * zoom / 2, h * zoom / 2), "{key}: {w} x {h}");
        if self.svc.image(key, w * zoom / 2, h * zoom / 2) {
            self.waiting.insert(key.into());
        }
    }
    fn card(&mut self, g: &mut Gpu, q: Rect, t: &Tile, on: bool, cover: bool, radius: f32) {
        if on {
            let k = self.scale;
            g.halo(q, radius, 12. * k, 28. * k, 0.5);
            if g.midnight && !g.black() && !cover {
                g.ring(q, radius)
            } else {
                g.rect(grow(q, 4. * k), radius + 4. * k, [1., 1., 1., 0.95])
            }
        }
        if !on && !cover && !self.bare {
            g.shadow(q, radius, 5., 14., 0.35);
        }
        // A cover hides its plate once it is in.
        if !cover || !g.settled(&t.icon) {
            // Midnight has a surface colour of its own.
            if cover {
                g.rect(q, radius, if g.midnight { [0.114, 0.118, 0.157, 1.] } else { t.background })
            } else {
                // The tile of an app is part of its logo: Black leaves it as it is.
                g.coloured(|g| g.rect(q, radius, t.background))
            }
        }
        if !g.image(&t.icon, q, radius, cover || t.icon == "@youtube") {
            let (w, h) = if cover { ((q[2] * 1.2) as u32, (q[3] * 1.2) as u32) } else { APP };
            self.want(&t.icon, w, h);
            if cover {
                if !self.named {
                    g.text(&t.title, grow(q, -9.), 20, WHITE, true)
                }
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
        let Some(dark) = self.dusk() else {
            return self.page_frame(g, dt, true);
        };
        self.page_frame(g, dt, false);
        g.alpha = 1.;
        g.rect([0., 0., 1920., 1080.], 0., [0., 0., 0., dark]);
        true
    }
    fn page_frame(&mut self, g: &mut Gpu, dt: f32, sky: bool) -> bool {
        g.unlit = self.unlit;
        GENTLE.store(self.led, std::sync::atomic::Ordering::Relaxed);
        let goal = (self.scroll_goal, self.at, self.rows.get(self.at).map_or(0., |r| r.target));
        let old = std::mem::replace(&mut self.goal_seen, goal);
        // Going to another shelf that stays where it is moves nothing.
        if self.led && (old.0 != goal.0 || old.1 == goal.1 && old.2 != goal.2) {
            // What comes under the resting pointer now does not take the focus: a tremor would move the page on and on.
            self.settle_pointer()
        }
        if self.panel.as_ref().is_some_and(|p| p.exit) {
            g.video();
            return false;
        }
        // Dim menus: everything Scarlet draws at 30 % brightness, except the fireworks.
        let light = crate::model::ui_light(get(&self.data, "settings")) as f32 / 100.;
        g.glow(if sky && self.sky.as_ref().is_some_and(|s| s.ready) { 1. } else { light });
        if let Some(sky) = self.sky.as_mut().filter(|s| s.ready && sky) {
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
                        scale: 1.,
                        bare: false,
                        named: false,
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
        let page_part = if self.page.catalog() || self.page == Pc { self.page.kind() } else { "home" };
        let on_wallpaper = self.panel_on_wallpaper();
        let cfg = look(&self.data, page_part);
        paint_theme(g, cfg);
        let prefs = catalog_prefs(&self.data, self.page);
        let skin = skinned(cfg);
        g.square = squared(cfg, page_part);
        g.set_crimson(skin, skin && self.panel.is_none());
        let dark = midnight(cfg);
        let liquid_catalog = self.page.catalog() && crate::model::theme(cfg) == "glass";
        let font = if self.page == Tv {
            prefs["font"].as_str().unwrap_or("DM Sans")
        } else if self.page == Anime {
            if self.menus.iter().any(|m| m.kind == Episodes) {
                "DM Sans"
            } else if dark || liquid_catalog {
                "Outfit"
            } else {
                ""
            }
        } else if self.page == Pc && self.menus.iter().any(|m| m.kind == Episodes) {
            "DM Sans"
        } else {
            ""
        };
        g.select_font(font);
        // The large numerals of a Top 10 cost a frame when they come all at once: one per frame, before they are in view.
        if !g.dry && self.page.catalog() && self.menus.is_empty() && self.rows.iter().any(|r| r.key == "ranked") {
            moving |= g.numerals()
        }
        if liquid_catalog {
            g.set_look(PLAIN);
            g.tint = [0.062, 0.096, 0.153, 1.];
            g.shade = 0.72;
            g.liquid = true;
        }
        self.hits.clear();
        let taken = self.clock_taken();
        let starting = self.starting();
        let ports_dark = self.ports_dark();
        let mut images = Images {
            svc: &self.svc,
            waiting: &mut self.pictures,
            failed: &mut self.failed,
            scale: 1.,
            bare: false,
            named: false,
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
        let layout = catalog_layout(&self.data, self.page);
        let browse = catalog && self.data.contains_key("browse");
        // Blue Crimson has a page of its own for lists too.
        let own_list = browse && layout == "Blue Crimson";
        let gallery = catalog && !browse && layout == "Gallery";
        let settings = get(&self.data, "settings");
        let subpage = crate::model::subpage(settings, self.page);
        let bar_used = crate::model::bar_used(settings, self.page);
        let side = catalog && !browse && layout == "Apple TV" && !subpage;
        let prime = catalog && !browse && layout == "Prime Video";
        let spotlight = catalog && !browse && layout == "Spotlight";
        let grid = browse && !own_list || gallery;
        // Blue Crimson draws the pages of a catalog itself, once there is something on them.
        let shelved = catalog && layout == "Blue Crimson" && self.rows.len() > 1;
        let watched = catalog && self.rows.get(1).is_some_and(|r| r.key == "featured");

        let glass = glass_layout(cfg);
        // Which layouts are chosen is one table for all parts.
        // A header and pages of their own have Blue Crimson and Tempest.
        let own = |part: &str| matches!(layout_of(cfg, part), "crimson" | "tempest");
        let panel_open = !self.menus.is_empty() && !self.closing;
        // Settings over PC, TV or Anime: their glass shows that page, not Home's wallpaper, unless the viewer wants that there too.
        // Over a playing video there is no page to show.
        let own_page = self.panel.is_none()
            && !self.player.active()
            && matches!(self.page, Pc | Tv | Anime)
            && self.menus.iter().any(|m| matches!(m.kind, Launcher | Television))
            && !matches!(strv(&settings["settingsGlass"]), "everywhere" | "apps" | "menus")
            && { let cfg = look(&self.data, "settings"); !midnight(cfg) && !skinned(cfg) };
        // The wallpaper comes back with the last menu, once the settings have left, or when the viewer chose another glass or theme.
        if self.page_glass && (self.menus.is_empty() || !own_page && self.leaving.is_none()) {
            self.page_glass = false;
            g.drawer_valid = false
        }
        let settings_at = self.menus.iter().position(|m| matches!(m.kind, Launcher | Television));
        // The frame its picture is taken from has to have the page in it, also where a layer covers it otherwise.
        let take_page = own_page && !self.closing && !self.page_glass && !g.dry;
        // A title page under the settings is what they lie over.
        let title_under = settings_at
            .and_then(|s| self.menus[..s].iter().rposition(|m| m.kind == Episodes));
        let behind = if self.panel.is_none() || on_wallpaper {
            Behind::Wallpaper
        } else if self.loaded.is_empty() || self.loaded != self.wall && self.loaded != panel::KEPT || cfg["screenGlass"] == "0" {
            Behind::Nothing
        } else {
            Behind::Screen
        };
        g.over_picture = behind == Behind::Screen;
        // With glass the settings have it all over the screen, wherever they open.
        let backdrop = self.panel.is_some() && behind != Behind::Nothing;
        g.bare = self.panel.is_some() && !backdrop;
        if self.panel.is_some() && g.fade_wall() {
            moving = true;
            g.drawer_valid = false
        }
        // The picture of the screen can arrive after the panel: it comes in under the glass within 0.2 s.
        let arrived = match self.glass_at {
            Some(at) if behind == Behind::Screen => (at.elapsed().as_secs_f32() / 0.2).min(1.),
            _ => 1.,
        };
        if arrived < 1. {
            moving = true;
            g.drawer_valid = false
        }
        // The page behind a full screen, or any page but Home, is the light alone.
        let full = self.menus.iter().any(|m| hides(m.kind, cfg));
        // Each keeps its own glass, or Home's dock would change while a full screen comes or goes.
        let page = if skin && behind == Behind::Wallpaper && !home { Behind::Field } else { behind };
        let over = |cfg: &Value| if behind == Behind::Wallpaper && skinned(cfg) && (full || (skin && !home)) { Behind::Field } else { behind };
        // The rows of Home step back from cards and a deck that lie over them.
        let cards = self.menus.last().is_some_and(|m| match m.kind {
            Quick => self.drawer.deck,
            Inputs => own("picker"),
            Recent => own("recents"),
            _ => false,
        });
        moving |= ease(&mut self.aside, if cards && !self.closing { 100. } else { 0. }, dt);
        let aside = 1. - self.aside / 100.;
        // Every kind of surface has its own glass; the Liquid Glass catalogs have one of theirs.
        let dress_as = |g: &mut Gpu, cfg: &Value, kind: Glass, behind: Behind| {
            g.liquid = glass_layout(cfg);
            g.midnight = midnight(cfg);
            surface(g, cfg, kind, behind);
            if arrived < 1. {
                let (tint, shade, look) = (g.tint, g.shade, g.look);
                surface(g, cfg, kind, Behind::Nothing);
                g.set_look(look.arriving(g.look, arrived));
                for (from, to) in g.tint.iter_mut().zip(tint) {
                    *from += (to - *from) * arrived
                }
                g.shade += (shade - g.shade) * arrived
            }
        };
        let dress = |g: &mut Gpu, cfg: &Value, kind: Glass| dress_as(g, cfg, kind, over(cfg));
        // A layer over the page: the settings and what opens over them have the page in their glass, everything else what the page has.
        let lay = |g: &mut Gpu, page: bool, cfg: &Value, kind: Glass| {
            g.page_glass(page);
            g.over_picture = page || behind == Behind::Screen;
            if page {
                // How bright the page is, is not asked: one shade does for all pages of posters. The wallpaper's own value stays.
                let light = std::mem::replace(&mut g.picture, 0.5);
                dress_as(g, cfg, kind, Behind::Screen);
                g.picture = light
            } else {
                dress(g, cfg, kind)
            }
        };
        let over_page = |i: usize| settings_at.is_some_and(|s| i >= s);
        let layer = |kind: Panel| if matches!(kind, Quick | Hdmi) { Glass::Drawer } else { Glass::Sheet };
        // The line about the picture, for Quick Settings and the menu of an input.
        // Only for the panels that show it.
        let signal_line = if !self.menus.iter().any(|m| matches!(m.kind, Quick | Hdmi)) { Default::default() } else { let s = get(&self.data, "signal"); crate::shell::signal::line(s, crate::shell::signal::output(s)).dressed(get(&self.data, "settings")) };
        let title_page = (catalog || self.page == Pc) && self.menus.last().is_some_and(|m| m.kind == Episodes);
        // Progress in the catalog's own accent.
        let site = self.page == Tv && matches!(layout, "Watched" | "");
        let accent = match layout {
            _ if skin => tints::CRIMSON.accent,
            // The theme turns white into its own warm one.
            _ if g.black() => WHITE,
            _ if liquid_catalog => [0.514, 0.925, 1., 1.],
            _ if !dark => WHITE,
            _ if !catalog => [0.584, 0.906, 0.922, 1.],
            "Netflix" => [1., 0.212, 0.278, 1.],
            "Prime Video" => [0.412, 0.792, 1., 1.],
            _ if site => [0.847, 0.984, 1., 1.],
            _ if self.page == Tv => [0.584, 0.906, 0.922, 1.],
            _ => [1., 0.333, 0.431, 1.],
        };
        let plain = crate::model::text_header(&self.data, self.page);
        // Without the dynamic header its modes rest, on Apps and with the clock in one piece too.
        let blend = crate::model::dynamic(settings) && crate::model::header_mode(&self.data, self.page) == "blend";
        if bar_used {
            // The pages behind the launcher mark the open tab alike; Home has the mark of its layout.
            let line = subpage;
            let focused = !self.unlit && (!panel_open && self.at == 0 && self.wall_control.is_none() || self.menus.last().is_some_and(|m| m.kind == Episodes && m.side));
            moving |= self.bar.aim(g, &mut self.rows[0], &self.data, self.page, &self.clock, (blend, line, focused), dt);
            g.select_font(font)
        }
        let bar = bar_used.then_some(bar::Dress { bar: &self.bar, cfg: settings, clock: &self.clock, font });
        let theme = catalog::Theme {
            layout: if browse && !own_list { "" } else { layout },
            aurora: !dark && !liquid_catalog,
            plain,
            over_art: !grid && !spotlight,
            tabs_only: false,
            left: self.page == Tv,
            accent,
            bar,
            side,
        };
        let title_theme = catalog::Theme {
            layout: if layout == "Blue Crimson" { layout } else { "" },
            over_art: true,
            tabs_only: true,
            left: self.page == Tv,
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
            .any(|(i, m)| hides(m.kind, cfg) && (i == 0 || entered(m.opened) >= 1.))
            && !(take_page && title_under.is_none());
        if self.panel.is_some() {
            // Recently opened and the settings darken what is on screen; the other panels leave it as it is.
            let dims = |k: Panel| match k {
                Recent => 0.55,
                // Enough that a page of text behind does not mix with the rows.
                // The glass covers all of it: this is only for the moment it comes in.
                Launcher | Television => if backdrop { 0.6 } else { 0.9 },
                _ => 0.,
            };
            let under = self.menus.iter().rev().find(|m| dims(m.kind) > 0.);
            let last = self.menus.last().is_some_and(|m| dims(m.kind) > 0.);
            g.video_dimmed(under.map_or(0., |m| dims(m.kind) * self.slide / 100. * if last { entered(m.opened) } else { 1. }));
        } else if self.player.active() {
            moving |= self.player.animate_next();
            self.player.draw(g)
        } else if covered && self.slide >= 100. && !self.closing {
            g.begin_opaque()
        } else {
            let page_scrim = !liquid_catalog && !home && !dark;
            if liquid_catalog {
                g.begin_field()
            } else if !page_scrim {
                // Black: Home keeps its wallpaper, far back; the other pages are black.
                if g.black() && home { g.begin_page([0., 0., 0., 1.], 0.65) } else { g.begin() }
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
                        listed(get(&self.data, "browse")).0
                    };
                    g.title(title, [88.32, 115., 350., 60.], 50, WHITE, false);
                    let text = listed(get(&self.data, "browse")).1;
                    // Beside the name, however short that is.
                    let x = if bar_used { 116.32 + g.bold(|g| g.measure(title, 50)).min(350.) } else { 455. };
                    g.text(text, [x, 118., 1825. - x, 55.], 23, SUB, false);
                } else if watched {
                    // The hero leaves as the page scrolls; nothing of it passes behind the header.
                    g.alpha = (1. - self.vertical / 350.).clamp(0., 1.);
                    if g.alpha > 0. {
                        moving |= catalog::watched(
                            g,
                            &mut images,
                            &mut self.hero,
                            &self.rows[1],
                            self.at == 1 && !self.unlit,
                            -self.vertical,
                            &self.data,
                            dt,
                            &mut self.hits,
                        )
                    }
                    g.alpha = 1.
                } else if shelved {
                    let view = get(&self.data, "browse");
                    let shelves = crimson_pages::Shelves {
                        list: browse.then(|| listed(view)),
                        quiet: panel_open,
                        at: self.at,
                        theme,
                        data: &self.data,
                        dt,
                        scroll: (&mut self.vertical, &mut self.vertical_speed, &mut self.scroll_goal),
                    };
                    moving |= if self.page == Tv {
                        crimson_pages::tv(g, &mut images, &mut self.hero, &mut self.rows, shelves, &mut self.hits)
                    } else {
                        crimson_pages::anime(g, &mut images, &mut self.rows, shelves, &mut self.hits)
                    }
                } else if own_list {
                    crimson_pages::heading(g, &self.rows[0], theme, listed(get(&self.data, "browse")))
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
                if let Some(bar) = bar.filter(|_| theme.over_art) {
                    bar.shade(g)
                }
                if let Some(large) = bar.and_then(|b| b.bar.large_clock()) {
                    if storm(settings, "home") { tempest::clock(g, &self.clock, large) } else { crimson::clock(g, &self.clock, large) }
                }
                if side {
                    catalog::side(g, &self.rows[0], self.at == 0 && !panel_open && !self.unlit, &mut self.hits)
                } else {
                    catalog::header(g, &self.rows[0], self.at == 0 && !panel_open && !self.unlit, theme, &mut self.hits);
                }
            } else {
                // Under an open panel nothing on Home looks focused.
                let focus = (self.at == 0 && self.wall_control.is_none() && !panel_open && !self.unlit, dt);
                dress_as(g, cfg, Glass::Bar, page);
                let head = if self.page == Pc { "pc" } else { "home" };
                moving |= if let Some(bar) = bar {
                    let mut moving = false;
                    if home {
                        moving = ease(&mut self.clock_aside, if taken && !self.closing { 100. } else { 0. }, dt)
                    }
                    if home {
                        bar.shade(g)
                    }
                    if let Some(large) = bar.bar.large_clock() {
                        g.alpha = 1. - self.clock_aside / 100.;
                        if g.alpha > 0. {
                            if storm(settings, "home") { tempest::clock(g, &self.clock, large) } else { crimson::clock(g, &self.clock, large) }
                        }
                        g.alpha = 1.
                    }
                    if self.page == Apps && own(head) {
                        g.alpha = bar.bar.name();
                        g.text("Apps", [bar.bar.beside().0.max(104.), 44., 500., 64.], 44, WHITE, false);
                        g.alpha = 1.
                    }
                    bar.paint(g, &self.rows[0], focus.0, accent, &mut self.hits);
                    moving
                } else if own(head) {
                    let storm = storm(cfg, head);
                    if home {
                        moving |= ease(&mut self.clock_aside, if taken && !self.closing { 100. } else { 0. }, dt);
                        g.alpha = 1. - self.clock_aside / 100.;
                        if g.alpha > 0. {
                            if storm { tempest::clock(g, &self.clock, bar::Large::REST) } else { crimson::clock(g, &self.clock, bar::Large::REST) }
                        }
                        g.alpha = 1.
                    } else if self.page == Apps {
                        g.text("Apps", [104., 44., 500., 64.], 44, WHITE, false)
                    }
                    let draw = if storm { tempest::header } else { crimson::header };
                    draw(g, &mut self.rows[0], self.page, focus, &mut self.hits)
                } else {
                    home::header(g, &mut self.rows[0], cfg, &self.clock, self.page, focus, &mut self.hits)
                };
                if self.page == Walls {
                    gallery::header(g, &self.data, self.wall_control.filter(|_| !self.unlit), part(cfg, "home"), &mut self.hits);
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
            if shelved {
                // Drawn above, under its header.
            } else if self.page == Pc && self.data.contains_key("pc-note") && pc::railed(&self.rows) {
                if part(cfg, "pc") && bar.is_none() {
                    g.text("PC", [96., 44., 800., 64.], 44, WHITE, false)
                }
                pc_grid::note(g, &self.rows[1], self.at == 1 && !panel_open && !self.unlit, strv(&get(&self.data, "pc-note")["text"]), &mut self.hits)
            } else if self.page == Pc && part(cfg, "pc") {
                moving |= crimson_pages::pc(g, &mut images, &mut self.rows, &mut self.hits, &mut self.pc, (self.at, dt), bar.filter(|_| subpage).map(|d| { let (from, to) = d.bar.beside(); (from, to, d.bar.middle()) }));
            } else if self.page == Pc {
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
            } else if home && aside <= 0. {
                // Nothing of the rows shows.
            } else if home && own("home") {
                let storm = storm(cfg, "home");
                g.alpha *= aside;
                for (i, r) in self.rows.iter_mut().enumerate().skip(1) {
                    let focused = i == self.at && !panel_open && !ports_dark && !self.unlit;
                    moving |= if r.title == "Inputs" {
                        dress_as(g, cfg, Glass::Port, page);
                        let draw = if storm { tempest::ports } else { crimson::ports };
                        draw(g, &mut images, r, (i, focused), &mut self.hits, dt)
                    } else {
                        dress_as(g, cfg, Glass::Bar, page);
                        let focus = home::DockFocus {
                            focused,
                            editing: self.moving_dock,
                            named: i == self.at && self.menus.len() == 1 && self.menus[0].kind == Quick,
                                beside: [0.; 2],
                        };
                        let draw = if storm { tempest::horizon } else { crimson::dock };
                        draw(g, &mut images, r, i, focus, &mut self.hits, dt)
                    }
                }
            } else if home && layout_of(cfg, "home") == "stillwater" {
                g.alpha *= aside;
                dress_as(g, cfg, Glass::Bar, page);
                let water = still::Water {
                    at: if ports_dark { usize::MAX } else { self.at },
                    open: !panel_open,
                    editing: self.moving_dock,
                    named: self.menus.len() == 1 && self.menus[0].kind == Quick,
                    cfg,
                };
                moving |= still::water(g, &mut images, &mut self.rows, water, &mut self.hits, dt)
            } else if home {
                g.alpha *= aside;
                let icons = layout_of(cfg, "home") == "icons";
                // The dock gives way only for inputs that stand beside it.
                let room = if icons && self.rows.len() == 3 { still::spot(cfg).room() } else { 0. };
                let dock = home::dock_place(g, self.rows[self.rows.len() - 1].items.len(), room);
                let corners = if icons { Some(corners_of(g, bar.map(|b| b.bar), settings, &self.clock, &self.hits)) } else { None };
                if let Some(corners) = corners.as_ref().filter(|_| self.rows.len() == 3) {
                    // For the arrow keys and the way out.
                    let open = still::open(g, &self.rows[1]);
                    self.port_stand = Some(still::stand(still::spot(cfg), self.rows[1].items.len(), open, strv(&cfg["hdmiButtons"]), corners, dock))
                }
                // Beside the dock the name of an input lies over the dock.
                let last = icons && matches!(still::spot(cfg), still::Spot::Dock { .. });
                let n = self.rows.len();
                for k in 1..n {
                    let i = if last { n - k } else { k };
                    let r = &mut self.rows[i];
                    dress_as(g, cfg, if r.title == "Inputs" { Glass::Port } else { Glass::Bar }, page);
                    if r.title == "Inputs" {
                        let focus = (i, i == self.at && !panel_open && !ports_dark && !self.unlit);
                        moving |= if let Some(corners) = &corners {
                            still::ports(g, &mut images, r, focus, cfg, (corners, dock), &mut self.hits, dt)
                        } else {
                            home::ports(g, &mut images, r, focus, cfg, &mut self.hits, dt)
                        }
                    } else {
                        moving |= home::dock(
                            g,
                            &mut images,
                            r,
                            i,
                            home::DockFocus {
                                focused: i == self.at && !panel_open && !self.unlit,
                                editing: self.moving_dock,
                                named: i == self.at && self.menus.len() == 1 && self.menus[0].kind == Quick,
                                beside: [0., room],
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
                let stood = self.scroll_goal;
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
                if gentle() && self.at > 0 && self.wall_control.is_none() {
                    // A shelf that shows whole stays where it is; another one comes in just as far as it must.
                    let (from, to) = (top + padding, offset(self.at + 1) + padding);
                    self.scroll_goal = if from < stood {
                        self.scroll_goal.min(from)
                    } else if to > stood + clip_h {
                        (to - clip_h).min(from).max(stood)
                    } else {
                        stood
                    }
                }
                self.scroll_goal = self.scroll_goal.clamp(0., max);
                moving |= glide(
                    &mut self.vertical,
                    &mut self.vertical_speed,
                    self.scroll_goal,
                    dt,
                );
                if self.rows.len() == 1 {
                    let waiting = starting || if browse {
                        self.next_grid.is_some()
                            || self.wait.iter().any(|k| k.starts_with("browse-"))
                            || get(&self.data, "browse")["section"] == "Library" && self.wait.contains(&format!("list-{}", self.page.kind()))
                    } else {
                        self.wait.contains(self.page.kind())
                    };
                    g.text(
                        if starting {
                            "The TV is still starting…"
                        } else if self.page == Walls && !waiting {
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
                            "No titles here. Refresh tries again."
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
                                [accent[0], accent[1], accent[2], 0.1 + i as f32 / 16.],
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
                // On the plain page of Blue Crimson the light around a tile needs more room.
                g.clip(Some(if skin && self.page == Apps { [0., 104., 1920., 976.] } else { [edge, top_edge, end - edge, clip_h] }));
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
                        r.target = aim(r, i == self.at, r.at as f32 * 219. - 715., r.at as f32 * 219., 205., 1740.).clamp(0., max);
                        moving |= glide(&mut r.scroll, &mut r.speed, r.target, dt);
                        for (j, t) in r.items.iter().enumerate() {
                            let x = (left + j as f32 * 219. - r.scroll).round();
                            if x + 204. < edge || x > end {
                                continue;
                            }
                            let q = [x, y, 204., 98.];
                            let on = self.at == i && r.at == j && !g.unlit;
                            if on {
                                g.focus(q, 17.)
                            } else {
                                g.leaf(q, 17.)
                            }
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
                            let active = i == self.at && j == r.at && !g.unlit;
                            if active {
                                g.focus(q, 31.)
                            } else {
                                g.leaf(q, 31.)
                            }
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
                            let on = i == self.at && !g.unlit;
                            if on {
                                g.focus(q, 20.)
                            } else {
                                g.leaf(q, 20.)
                            }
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
                        top += 55.;
                        r.target = aim(r, i == self.at, r.at as f32 * pitch - 710., r.at as f32 * pitch + inset, w, if side { 1482. } else { 1778. }).clamp(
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
                        let active = i == self.at && r.at == j && !g.unlit;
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
                        images.named = catalog && !ranked;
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
                        images.named = false;
                        if catalog {
                            if t.progress > 0. {
                                let [cx, cy, cw, ch] = q;
                                g.rect(
                                    [cx + 8., cy + ch - 14., cw - 16., 6.],
                                    3.,
                                    [0., 0., 0., 0.75],
                                );
                                g.rect(
                                    [cx + 8., cy + ch - 14., ((cw - 16.) * t.progress).max(6.), 6.],
                                    3.,
                                    accent,
                                )
                            }
                            if matches!(t.action, Detail(_)) && !t.about.is_empty() {
                                // The episode, at the bottom left above the progress bar.
                                let up = if t.progress > 0. { 56. } else { 42. };
                                let w = g.measure(&t.about, 18) + 22.;
                                let badge = [q[0] + 11.5, q[1] + q[3] - up, w, 31.];
                                g.rect(badge, 8., [0.035, 0.039, 0.063, 0.88]);
                                g.text(&t.about, badge, 18, WHITE, true)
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
                        let named = self.page == Apps && glass;
                        g.text(
                            &t.title,
                            if named { [x, top + h + 22., w, 26.] } else { [x, top + h + 10., w, 22.] },
                            if named { 20 } else { 16 },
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
                    "◀ ▶ move it · OK puts it here"
                } else {
                    "OK adds or removes an app  ·  BACK when done"
                };
                let w = g.measure(hint, 18) + 40.;
                let q = [
                    960. - w / 2.,
                    if self.moving_dock { if layout_of(cfg, "home") == "stillwater" { 800. } else if part(cfg, "home") { 664. } else { 700. } } else { 1000. },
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
        // The inputs leave Home as a submenu opens: they close, fade and move to the edge they stand at.
        if let Some((mut row, at)) = self.ports_out.take() {
            let t = at.elapsed().as_secs_f32() / 0.28;
            if t < 1. && self.page != Home {
                let cfg = look(&self.data, "home");
                let e = t * t * (3. - 2. * t);
                let up = !matches!(still::spot(cfg), still::Spot::Above | still::Spot::Dock { .. });
                dress_as(g, cfg, Glass::Port, page);
                let (whole, lift) = (g.alpha, g.lift);
                g.alpha = whole * (1. - e);
                g.lift = lift + 18. * e * if up { -1. } else { 1. };
                if let Some(s) = self.port_stand {
                    still::leave(g, &mut images, &mut row, s, cfg, dt)
                }
                (g.alpha, g.lift) = (whole, lift);
                moving = true;
                self.ports_out = Some((row, at))
            }
        }
        if take_page && title_under.is_none() {
            g.glass_from_page();
            self.page_glass = true;
            moving = true
        }
        // Aurora's layers: a settings screen stays under its panels and dialogs, and a panel stays under the one that opens
        // over it until it is covered.
        let mut enter = 1.;
        let count = self.menus.len();
        if count > 1 {
            let parts: Vec<_> = (0..count).map(|i| part_of(&self.menus, i, page_part)).collect();
            let (under, top) = self.menus.split_at_mut(count - 1);
            enter = entered(top[0].opened);
            moving |= enter < 1.;
            let slide = self.slide / 100.;
            g.alpha = slide;
            self.idle_hits.clear();
            // A page that covers the screen only needs what is below it while it comes in.
            let mut from = under.iter().rposition(|m| hides(m.kind, cfg)).unwrap_or(0);
            let title_under = title_under.filter(|_| take_page);
            if let Some(i) = title_under {
                from = from.min(i)
            }
            if !hides(top[0].kind, cfg) || enter < 1. || title_under.is_some() {
                for (i, m) in under.iter_mut().enumerate().skip(from) {
                    g.alpha = slide;
                    let cfg = look(&self.data, parts[i]);
                    g.own = own(parts[i]);
                    g.square = squared(settings, parts[i]);
                    lay(g, self.page_glass && over_page(i), cfg, layer(m.kind));
                    match m.kind {
                        Launcher | Television => {
                            m.pane = 1. - enter;
                            preferences::draw(g, &self.data, m, &mut self.idle_hits, slide, dt);
                        }
                        Options(Section::Remote) => {
                            veil(g, cfg, g.liquid);
                            remote::draw(g, m.current(), &self.data, &mut self.idle_hits)
                        }
                        Recent => {
                            if self.panel.is_none() && !own("recents") {
                                veil(g, cfg, g.liquid)
                            }
                            let draw = recent_of(cfg);
                            moving |= draw(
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
                                chip: self.chip,
                                menu: m,
                                data: &self.data,
                                layout: episode_layout(&self.data, self.page),
                                accent,
                                hero: &mut self.title_hero,
                                loading: self.wait.contains(&format!("detail-{}", self.serial)) || self.page == Pc && !self.data.contains_key("pc-episodes"),
                                scroll: &mut self.episode_scroll,
                                speed: &mut self.episode_speed,
                                motion: Motion {
                                    progress: slide,
                                    dt,
                                },
                                header: (!side && (catalog || bar_used)).then_some((&self.rows[0], title_theme)),
                            }
                            .draw(g, &mut images, &mut self.idle_hits);
                            if title_under == Some(i) {
                                g.glass_from_page();
                                self.page_glass = true;
                                moving = true
                            }
                        }
                        Quick => {
                            // Over another application the glass is see-through: the drawer leaves as its panel comes in. So it does
                            // for the inputs, which are shorter than it is.
                            // The menu of an input takes its place, and what opens from that lies over the menu.
                            let menu = count > 2 && self.hdmi_over;
                            let stays = if menu { 0. } else if (self.panel.is_some() || self.drawer.deck || self.drawer.card || self.drawer.scale != 1. || self.drawer.left || matches!(top[0].kind, Inputs | ManageInputs | Hdmi)) && !dialog::is(top[0].kind) { 1. - enter } else { 1. };
                            if stays > 0. {
                                quick::draw(
                                    g,
                                    &mut images,
                                    &mut self.drawer,
                                    &self.clock,
                                    &signal_line,
                                    slide * stays,
                                    0.,
                                    &mut self.idle_hits,
                                );
                            }
                        }
                        Hdmi => {
                            // Beside the list that opened from it, or gone where that takes its place.
                            let stays = if dialog::is(top[0].kind) { 1. } else { 1. - enter };
                            if stays > 0. {
                                g.alpha = slide * stays;
                                let scene = hdmi_view::Scene { data: &self.data, clock: &self.clock, line: &signal_line, progress: 1., dt: 0. };
                                hdmi_view::draw(g, &mut images, &mut self.hdmi, scene, &mut self.idle_hits);
                            }
                        }
                        Inputs if enter < 1. => {
                            g.alpha = slide * (1. - enter);
                            if m.kind == Inputs && own("picker") {
                                let now = get(&self.data, "inputs")["current"].as_str();
                                moving |= picker_of(cfg)(g, &mut images, m, cfg, now, slide, false, 0., &mut self.idle_hits)
                            } else {
                                let current = get(&self.data, "inputs")["current"].as_str();
                                overlays::picker(g, &mut images, m, overlays::Picker { cfg, current, progress: slide, waiting: false }, &mut self.idle_hits)
                            }
                        }
                        _ => {}
                    }
                }
            }
            g.alpha = slide;
            let below = &mut under[count - 2];
            lay(g, self.page_glass && over_page(count - 2), look(&self.data, parts[count - 2]), Glass::Sheet);
            // A page of settings steps back behind the list that opened from one of its rows.
            if top[0].beside.is_some() {
                let a = g.alpha;
                g.alpha = 1.;
                g.rect([0., 0., 1920., 1080.], 0., [0., 0., 0., 0.38 * enter]);
                g.alpha = a
            }
            if (enter < 1. || dialog::is(top[0].kind) || top[0].kind == Keyboard)
                && matches!(below.kind, Options(s) if s != Section::Remote)
                && !dialog::is(below.kind)
            {
                below.wrap(g, &self.data);
                g.square = squared(settings, parts[count - 2]);
                preferences::options(
                    g,
                    below,
                    &self.wheel,
                    &self.data,
                    &mut self.idle_hits,
                    slide,
                    dt,
                );
                g.square = false;
            }
        }
        let top_part = if count > 0 { part_of(&self.menus, count - 1, page_part) } else { page_part };
        let top_cfg = look(&self.data, top_part);
        // What stepped aside for the one that leaves comes back as it goes.
        let back = self.leaving.as_ref().map_or(1., |(m, since)| {
            let aside = self.panel.is_some() || self.drawer.deck || self.drawer.card || matches!(m.kind, Inputs | ManageInputs);
            if aside && !dialog::is(m.kind) { (since.elapsed().as_secs_f32() / LEAVE).min(1.) } else { 1. }
        });
        if let Some(m) = self.menus.last_mut() {
            self.hits.clear();
            let progress = self.slide / 100. * enter * if matches!(m.kind, Quick | Inputs) { back } else { 1. };
            g.alpha = progress;
            g.own = own(top_part);
            g.square = squared(settings, top_part);
            lay(g, self.page_glass && over_page(count - 1), top_cfg, layer(m.kind));
            // The picture of the drawer is kept as long as it looks the same.
            let now = (g.midnight, g.liquid, g.look, g.tint);
            if m.kind == Quick && self.drawer_dress != Some(now) {
                self.drawer_dress = Some(now);
                g.drawer_valid = false
            }
            if matches!(m.kind, Recent | Options(Section::Remote)) && !(m.kind == Recent && (self.panel.is_some() || own("recents"))) {
                veil(g, top_cfg, g.liquid)
            }
            if m.kind == Article {
                let r = &m.groups[0];
                let y = 97. + (1. - progress) * 38.;
                g.glass([238., y, 1444., 890.], 36.);
                self.hits.push(([238., y, 1444., 890.], Focus::Card));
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
                                chip: self.chip,
                    menu: m,
                    data: &self.data,
                    layout: episode_layout(&self.data, self.page),
                    accent,
                    hero: &mut self.title_hero,
                    loading: self.wait.contains(&format!("detail-{}", self.serial)) || self.page == Pc && !self.data.contains_key("pc-episodes"),
                    scroll: &mut self.episode_scroll,
                    speed: &mut self.episode_speed,
                    motion: Motion { progress, dt },
                    header: (!side && (catalog || bar_used)).then_some((&self.rows[0], title_theme)),
                }
                .draw(g, &mut images, &mut self.hits);
            } else if m.kind == Options(Section::Remote) {
                remote::draw(g, m.current(), &self.data, &mut self.hits);
            } else if let Options(_) = m.kind {
                m.wrap(g, &self.data);
                g.square = squared(settings, top_part);
                moving |= preferences::options(
                    g,
                    m,
                    &self.wheel,
                    &self.data,
                    &mut self.hits,
                    progress,
                    dt,
                );
                g.square = false;
            } else if m.kind == Recent {
                let draw = recent_of(cfg);
                moving |= draw(
                    g,
                    &mut images,
                    m,
                    self.recent_lane,
                    self.wait.contains("recent"),
                    Motion { progress, dt },
                    &mut self.hits,
                );
            } else if m.kind == Inputs && own("picker") {
                lay(g, self.page_glass && over_page(count - 1), top_cfg, Glass::Drawer);
                if self.panel.is_none() && storm(cfg, "picker") {
                    // The page steps back; over another app the cards stand on the picture.
                    g.rect([0., 0., 1920., 1080.], 0., [0.01, 0.015, 0.04, 0.35])
                }
                let now = get(&self.data, "inputs")["current"].as_str();
                moving |= picker_of(cfg)(g, &mut images, m, top_cfg, now, progress, self.wait.contains("inputs"), dt, &mut self.hits)
            } else if matches!(m.kind, Inputs | ManageInputs) {
                let picker = overlays::Picker { cfg: top_cfg, current: get(&self.data, "inputs")["current"].as_str(), progress, waiting: self.wait.contains("inputs") };
                overlays::picker(g, &mut images, m, picker, &mut self.hits);
            } else if m.kind == Hdmi {
                let scene = hdmi_view::Scene { data: &self.data, clock: &self.clock, line: &signal_line, progress, dt };
                moving |= hdmi_view::draw(g, &mut images, &mut self.hdmi, scene, &mut self.hits);
            } else if m.kind == Quick {
                moving |= quick::draw(
                    g,
                    &mut images,
                    &mut self.drawer,
                    &self.clock,
                    &signal_line,
                    progress,
                    dt,
                    &mut self.hits,
                );
            } else {
                m.pane = 1.;
                moving |= preferences::draw(g, &self.data, m, &mut self.hits, progress, dt);
            }
            g.alpha = 1.
        }
        // On the way out: quicker, back along the same path (Aurora .leaving).
        if let Some((m, since)) = &mut self.leaving {
            let t = since.elapsed().as_secs_f32() / LEAVE;
            if t < 1. && !self.closing && !self.menus.is_empty() {
                g.alpha = 1. - t;
                let part = match m.kind {
                    Inputs | ManageInputs => "picker",
                    _ => top_part,
                };
                let left = look(&self.data, part);
                lay(g, self.page_glass, left, if m.kind == Hdmi { Glass::Drawer } else { Glass::Sheet });
                g.square = squared(settings, part);
                self.idle_hits.clear();
                if m.kind == Inputs && own("picker") {
                    let now = get(&self.data, "inputs")["current"].as_str();
                    picker_of(cfg)(g, &mut images, m, left, now, 1. - 0.7 * t, false, 0., &mut self.idle_hits);
                } else if matches!(m.kind, Inputs | ManageInputs) {
                    let current = get(&self.data, "inputs")["current"].as_str();
                    overlays::picker(g, &mut images, m, overlays::Picker { cfg: left, current, progress: 1. - 0.7 * t, waiting: false }, &mut self.idle_hits)
                } else if m.kind == Hdmi {
                    let scene = hdmi_view::Scene { data: &self.data, clock: &self.clock, line: &signal_line, progress: 1., dt: 0. };
                    hdmi_view::draw(g, &mut images, &mut self.hdmi, scene, &mut self.idle_hits);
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
                    g.square = false;
                }
                g.alpha = 1.;
                moving = true
            } else {
                self.leaving = None
            }
        }
        // Over the original menu of an input, which is black whatever the theme, its own small menus are too.
        let black = self.menus.last().is_some_and(|m| m.kind == Hdmi) && self.hdmi.look == hdmi::Look::Original;
        if let Some((menu, since)) = &self.context_out {
            let t = since.elapsed().as_secs_f32() / LEAVE;
            if t < 1. && self.context_menu.is_none() {
                lay(g, self.page_glass, top_cfg, Glass::Sheet);
                let was = blacken(g, black);
                gallery::context(g, menu, &mut self.idle_hits, 1. - t);
                lighten(g, was);
                moving = true
            } else {
                self.context_out = None
            }
        }
        if let Some(menu) = &self.context_menu {
            let shown = entered(menu.opened);
            moving |= shown < 1.;
            g.square = squared(settings, top_part);
            lay(g, self.page_glass, top_cfg, Glass::Sheet);
            let was = blacken(g, black);
            gallery::context(g, menu, &mut self.hits, shown);
            lighten(g, was);
        }
        g.square = false;
        g.page_glass(false);
        g.over_picture = behind == Behind::Screen;
        // Blue Crimson's and Tempest's tabs end lower.
        let low = self.panel.is_none() && own(if self.page == Pc { "pc" } else { "home" });
        if self.banner_due() {
            dress(g, top_cfg, Glass::Sheet);
            moving |= self.draw_banner(g);
            g.alpha = 1.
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
            let top = if catalog && !home { 986. } else if low { 126. } else { 108. };
            let q = [960. - w / 2., top + 8. * (1. - shown), w, 48.];
            g.rect(q, 24., [0.09, 0.09, 0.09, 0.94]);
            g.text(msg, [q[0] + 26., q[1], w - 50., 48.], 20, WHITE, true);
            g.alpha = 1.
        }
        moving | self.intro.draw(g) | std::mem::take(&mut g.fading)
    }
}
/// The name of the list a catalog shows, and its day or its filters.
fn listed(view: &Value) -> (&str, &str) {
    let title = strv(&view["section"]);
    // A streaming service's list has its name.
    let name = strv(&view["label"]);
    (if name.is_empty() { title } else { name }, strv(if title == "Schedule" { &view["result"]["date"] } else { &view["summary"] }))
}
