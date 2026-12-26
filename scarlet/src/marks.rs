//! The devices on the HDMI inputs: their names, the large coloured logos and the small white symbols. One rule for all of them, as the
//! PlayStation had it first: a tile in the brand's colour with a white mark. Where the mark itself has the colours (Windows, Apple TV)
//! the tile is nearly black. The drawings are in assets/marks (icons.cjs); whose marks they are is in THIRD_PARTY_NOTICES.md.
use crate::gl::{Color, Gpu, Rect, WHITE};
use crate::model::strv;
use serde_json::Value;

/// A kind of device (/inputs `shown`): its name, its logo and its symbol.
const KINDS: [(&str, &str, &str, &str); 9] = [
    ("ps5", "PS5", "playstation", "playstation"),
    ("switch", "Switch", "switch", "switch"),
    ("switch2", "Switch 2", "switch2", "switch2"),
    ("xbox", "Xbox", "xbox", "xbox"),
    ("appletv", "Apple TV", "appletv", "appletv"),
    ("pc", "PC", "windows", "windows"),
    ("streamer", "Streamer", "streamer", "stream"),
    ("console", "Console", "console", "game"),
    ("hdmi", "", "hdmi", "hdmi"),
];
/// The symbols of before 2026-12-26, for those who want them back.
fn earlier(kind: &str) -> &'static str {
    match kind {
        "ps5" => "ps5",
        "pc" => "pc",
        "streamer" | "appletv" => "streamer",
        "switch" | "switch2" | "xbox" | "console" => "game",
        _ => "hdmi",
    }
}
/// The logos to choose from, with their names in the settings.
pub const LOGOS: [(&str, &str); 13] = [
    ("auto", "As the device"),
    ("playstation", "PlayStation"),
    ("switch", "Switch"),
    ("switch2", "Switch 2"),
    ("xbox", "Xbox"),
    ("windows", "Windows, blue"),
    ("windows4", "Windows, four colours"),
    ("appletv", "Apple TV"),
    ("pc", "PC"),
    ("desk", "Screen, keyboard and mouse"),
    ("streamer", "Streamer"),
    ("earlier", "Earlier symbol"),
    ("hdmi", "HDMI plug"),
];
pub const SYMBOLS: [(&str, &str); 14] = [
    ("auto", "As the device"),
    ("playstation", "PlayStation"),
    ("ps5", "Controller"),
    ("switch", "Switch"),
    ("switch2", "Switch 2"),
    ("xbox", "Xbox"),
    ("windows", "Windows"),
    ("appletv", "Apple TV"),
    ("pc", "Screen"),
    ("tower", "PC"),
    ("desk", "Screen, keyboard and mouse"),
    ("stream", "Streamer"),
    ("streamer", "Streamer, earlier"),
    ("hdmi", "HDMI plug"),
];
/// What an input is called: its device, or what the TV says.
pub fn name(input: &Value) -> &str {
    let kind = strv(&input["shown"]);
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.1).filter(|n| !n.is_empty()).unwrap_or(strv(&input["label"]))
}
/// The large logo of an input: the viewer's own choice for it, or its device's.
pub fn logo(input: &Value, cfg: &Value) -> &'static str {
    let own = strv(&input["logo"]);
    let kind = strv(&input["shown"]);
    let l = match LOGOS.iter().find(|l| l.0 == own).map_or("auto", |l| l.0) {
        "auto" => match kind {
            "pc" => match strv(&cfg["pcLogo"]) {
                "windows4" => "windows4",
                "pc" => "pc",
                "desk" => "desk",
                _ => "windows",
            },
            _ => KINDS.iter().find(|k| k.0 == kind).map_or("hdmi", |k| k.2),
        },
        // Which one depends on the device.
        "earlier" => match earlier(kind) {
            "ps5" => "earlier-ps5",
            "pc" => "earlier-pc",
            "streamer" => "earlier-streamer",
            "game" => "console",
            _ => "hdmi",
        },
        l => l,
    };
    // Behind Apple TV's: black, white, or glass with a little of the rainbow in it.
    match (l, strv(&cfg["appleTile"])) {
        ("appletv", "white") => "appletv-white",
        ("appletv", "glass") => "appletv-glass",
        _ => l,
    }
}
/// The small symbol of an input.
pub fn symbol(input: &Value, cfg: &Value) -> &'static str {
    let own = strv(&input["symbol"]);
    let kind = strv(&input["shown"]);
    match SYMBOLS.iter().find(|l| l.0 == own).map_or("auto", |l| l.0) {
        "auto" if cfg["hdmiSymbols"] == "earlier" => earlier(kind),
        "auto" => match (kind, strv(&cfg["pcLogo"])) {
            ("pc", "pc") => "tower",
            ("pc", "desk") => "desk",
            _ => KINDS.iter().find(|k| k.0 == kind).map_or("hdmi", |k| k.3),
        },
        s => s,
    }
}
/// How the tabs look. Each thickness has a choice of its own, and so have dynamic ones (Launcher settings > HDMI tabs > Look of the tabs).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum TabStyle {
    /// The name where every tab of the row has room for it beside the logo.
    #[default]
    Auto,
    /// The name always: beside the logo, under it, or without the logo where a tab is slim.
    Name,
    /// The logo on its small tile, without the name.
    Chip,
    /// The logo by itself: no glass, no tile.
    Mark,
    /// The logo's tile fills the tab and is glass itself.
    Glass,
    /// The same in plain colour.
    Fill,
}
impl TabStyle {
    /// The setting that counts now.
    pub fn key(cfg: &Value) -> &'static str {
        if cfg["hdmiTabDynamic"] == true {
            return "hdmiTabLookDynamic";
        }
        match cfg["hdmiTabSize"].as_str() {
            Some("medium") => "hdmiTabLookMedium",
            Some("large") => "hdmiTabLookLarge",
            Some("full") => "hdmiTabLookFull",
            _ => "hdmiTabLookSlim",
        }
    }
    pub fn of(cfg: &Value) -> Self {
        match cfg[Self::key(cfg)].as_str() {
            Some("name") => Self::Name,
            Some("plain") => Self::Chip,
            Some("logo") => Self::Mark,
            Some("glass") => Self::Glass,
            Some("fill") => Self::Fill,
            _ => Self::Auto,
        }
    }
    pub fn names(self) -> bool {
        matches!(self, Self::Auto | Self::Name)
    }
}
const fn rgb(c: u32) -> Color {
    [((c >> 16) & 255) as f32 / 255., ((c >> 8) & 255) as f32 / 255., (c & 255) as f32 / 255., 1.]
}
/// The tile, the drawing on it, and how large that is: as a share of the height of a wide tile, and of the side of a square one. A full
/// square looks larger than an open mark of the same size, so each has its own share.
struct Art {
    tile: Color,
    mark: &'static str,
    wide: f32,
    chip: f32,
}
fn art(logo: &str) -> Art {
    let a = |tile, mark, wide, chip| Art { tile: rgb(tile), mark, wide, chip };
    match logo {
        "playstation" => a(0x0070D1, "playstation", 0.474, 0.571),
        "switch" => a(0xE60012, "switch", 0.385, 0.464),
        "switch2" => a(0xE60012, "switch2", 0.573, 0.68),
        "xbox" => a(0x107C10, "xbox", 0.415, 0.50),
        "windows" => a(0x0B1D33, "windows", 0.40, 0.482),
        "windows4" => a(0x17181C, "windows4", 0.40, 0.482),
        "appletv-white" => a(0xF5F5F7, "appletv-on-white", 0.696, 0.72),
        "appletv" | "appletv-glass" => a(0x000000, "appletv", 0.696, 0.72),
        "pc" => a(0x5747D9, "pc", 0.49, 0.589),
        "desk" => a(0x0F766E, "desk", 0.47, 0.57),
        "streamer" => a(0xB4187A, "streamer", 0.46, 0.56),
        // These have no mark of their own: the white symbol on grey, as the inputs always were.
        "earlier-ps5" => a(0x30343C, "ps5", 0.52, 0.60),
        "earlier-pc" => a(0x30343C, "pc", 0.52, 0.60),
        "earlier-streamer" => a(0x30343C, "@streamer", 0.52, 0.60),
        "console" => a(0x30343C, "game", 0.52, 0.60),
        _ => a(0x30343C, "hdmi", 0.474, 0.571),
    }
}
/// The colour an input's logo stands on.
pub fn colour(logo: &str) -> Color {
    art(logo).tile
}
/// A logo on its tile: square or nearly so, or wide like the tiles of apps.
pub fn draw(g: &mut Gpu, logo: &str, q: Rect, r: f32) {
    ground(g, logo, q, r);
    g.coloured(|g| put(g, logo, q, Put { times: 1., most: f32::MAX, left: 0. }))
}
fn ground(g: &mut Gpu, logo: &str, q: Rect, r: f32) {
    let tile = art(logo).tile;
    g.coloured(|g| if logo == "appletv-glass" {
        // Glass with a little of the rainbow in it. Midnight and Black have plates instead.
        if g.midnight { g.rect(q, r, [0.10, 0.10, 0.11, 1.]) } else { g.glass(q, r) }
        g.mark_tile("tile-apple-glass", q, r);
        g.outline(q, r, [1., 1., 1., 0.35], 0.)
    } else {
        g.rect(q, r, tile);
        // On black panels a black tile has an edge.
        if tile[0] + tile[1] + tile[2] < 0.4 {
            g.outline(q, r, [1., 1., 1., 0.14], 0.)
        }
    })
}
/// How a mark stands on its tile: so many times its usual size, not wider than `most`, and so far left of the middle.
#[derive(Clone, Copy)]
struct Put {
    times: f32,
    most: f32,
    left: f32,
}
fn put(g: &mut Gpu, logo: &str, q: Rect, size: Put) {
    let a = art(logo);
    let [x, y, w, h] = q;
    let side = (if w > h * 1.4 { a.wide * h } else { a.chip * w.min(h) } * size.times).min(size.most);
    // At rest on whole pixels, so straight edges are sharp; while a tile grows they would tremble.
    let rest = q.iter().all(|v| v.fract() == 0.);
    let side = if rest { (side * 0.5).round() * 2. } else { side };
    let at = [x + (w - side) * 0.5 - size.left, y + (h - side) * 0.5, side, side];
    let at = if rest { at.map(f32::round) } else { at };
    let own = a.mark.trim_start_matches('@');
    if logo.starts_with("earlier") || matches!(a.mark, "game" | "hdmi") { g.icon(own, at, WHITE) } else { g.mark(a.mark, at) }
}
/// Its tile is nearly white.
pub fn pale(logo: &str) -> bool {
    logo == "appletv-white"
}
/// A logo whose tile fills a tab: in plain colour, or as coloured glass with light on its upper half.
pub fn fill(g: &mut Gpu, logo: &str, q: Rect, r: f32, glass: bool, on: bool) {
    let a = art(logo);
    // Larger than on a tile of an app, with room for the dot in the corner.
    let narrow = q[2] < 70.;
    let size = Put { times: 1.35, most: q[2] - if narrow { 30. } else { 44. }, left: if narrow { 4. } else { 0. } };
    // Apple TV's has a glass of its own. Behind the frame of the focus nothing may shine through.
    if !glass || logo == "appletv-glass" {
        ground(g, logo, q, r);
        return g.coloured(|g| put(g, logo, q, size));
    }
    g.coloured(|g| {
        let [red, green, blue, _] = a.tile;
        if on {
            g.rect(q, r, [red * 0.8, green * 0.8, blue * 0.8, 1.])
        }
        g.rect(q, r, [red, green, blue, 0.62]);
        let high = (q[3] * 0.5).round();
        g.rect([q[0] + 2., q[1] + 2., q[2] - 4., high - 2.], (r - 2.).min(high * 0.5), [1., 1., 1., 0.13]);
        g.outline(q, r, [1., 1., 1., 0.34], 0.3);
        put(g, logo, q, size)
    })
}
/// The mark without its tile, in the colour of its brand: on black, as in the original menu, or on a `light` plate.
pub fn bare(g: &mut Gpu, logo: &str, q: Rect, light: bool) {
    // What is white itself would be lost there.
    if light && matches!(art(logo).mark.trim_start_matches('@'), "pc" | "desk" | "ps5" | "game" | "hdmi") {
        return draw(g, logo, [q[0] + 3., q[1] + 3., q[2] - 6., q[3] - 6.], q[2] * 0.25);
    }
    let a = art(logo);
    let own = a.mark.trim_start_matches('@');
    let side = q[2] * (a.chip / 0.571).clamp(0.84, 1.3);
    let at = [q[0] + (q[2] - side) * 0.5, q[1] + (q[3] - side) * 0.5, side, side];
    g.coloured(|g| match own {
        "appletv" | "appletv-on-white" if light => g.mark("appletv-on-white", at),
        "windows" | "windows4" | "appletv" => g.mark(own, at),
        "appletv-on-white" => g.mark("appletv", at),
        // Blue, red and green as they are on their tiles, a little lighter where black would swallow them.
        "playstation" | "switch" | "switch2" | "xbox" | "streamer" => {
            let [r, gr, b, _] = a.tile;
            let lift = |v: f32| v + (1. - v) * 0.10;
            g.mark_as(own, at, [lift(r), lift(gr), lift(b), 1.])
        }
        "pc" | "desk" => g.mark(own, at),
        _ => g.icon(own, at, [0.925, 0.906, 0.875, 1.]),
    })
}
#[cfg(feature = "diagnostics")]
pub fn check() {
    use crate::icons::{ICONS, MARKS};
    use serde_json::json;
    for (id, _) in LOGOS.iter().filter(|l| l.0 != "auto") {
        for kind in KINDS {
            let input = json!({"shown":kind.0,"logo":id,"label":"X"});
            for apple in ["", "white", "glass"] {
                let logo = logo(&input, &json!({"appleTile":apple}));
                let a = art(logo);
                let own = a.mark.trim_start_matches('@');
                assert!(MARKS.contains(&own) || ICONS.contains(&own), "{logo}: {own}");
                assert!(a.wide > 0.3 && a.wide < 0.75 && a.chip > 0.4 && a.chip < 0.9)
            }
        }
    }
    for (id, _) in SYMBOLS.iter().filter(|l| l.0 != "auto") {
        assert!(ICONS.contains(id), "{id}")
    }
    let of = |kind: &str, cfg: Value| (logo(&json!({"shown":kind}), &cfg), symbol(&json!({"shown":kind}), &cfg));
    for k in KINDS {
        assert!(ICONS.contains(&of(k.0, json!({})).1) && ICONS.contains(&of(k.0, json!({"hdmiSymbols":"earlier"})).1), "{}", k.0)
    }
    // A computer has the blue Windows by itself; the drawings of before are there to be chosen.
    assert_eq!((of("pc", json!({})), of("pc", json!({"pcLogo":"desk"}))), (("windows", "windows"), ("desk", "desk")));
    assert_eq!(of("ps5", json!({"hdmiSymbols":"earlier"})), ("playstation", "ps5"));
    assert_eq!((name(&json!({"shown":"switch2","label":"HDMI 1"})), name(&json!({"shown":"hdmi","label":"HDMI 4"}))), ("Switch 2", "HDMI 4"));
    // A name nobody knows, from a newer service.
    assert_eq!(of("fridge", json!({})), ("hdmi", "hdmi"));
    println!("Logos and symbols of {} kinds of devices OK", KINDS.len())
}
