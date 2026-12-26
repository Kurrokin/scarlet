//! The menu of an HDMI input ("HDMI tab quick settings") and the TV settings in the same style: Quick Settings whose tiles have made way for
//! what belongs to the picture. After webos-quick-menu (MIT, THIRD_PARTY_NOTICES.md), in three layouts: Original, Hybrid and Scarlet. The
//! settings are those of TV settings, read and written in the same place (tv_settings.rs, scarletd/src/tvset.rs). hdmi_view.rs draws it.
use super::*;
use super::drawer::{share, thickness, Button, Tab};
use crate::customize::Section;

/// The pages: id, name, symbol, and whether they belong to the picture on the screen.
pub(crate) const PAGES: [(&str, &str, &str, bool); 10] = [
    ("picture", "Picture", "image", true),
    ("sound", "Sound", "volume", false),
    ("network", "Network", "wifi", false),
    ("gaming", "Gaming", "game", true),
    ("tone", "Tone & colour", "tone", true),
    ("motion", "Motion & noise", "motion", true),
    ("calibration", "Calibration", "calibration", true),
    ("tv", "TV", "tv", false),
    ("menu", "This menu", "sliders", false),
    ("info", "Info", "media-info", false),
];
/// The three lists of the menu a viewer can edit: the settings page each has, whose rows keep its order, and its name in `hdmiMenuHidden`.
pub(crate) const TILES: (&str, &str) = ("hdmi-edit-tiles", "tiles");
pub(crate) const GAME: (&str, &str) = ("hdmi-edit-game", "game");
pub(crate) const SIDES: (&str, &str) = ("hdmi-edit-pages", "pages");
/// The buttons of the quick view, as they stand there until somebody moves one.
pub(crate) fn usual(of: (&str, &str)) -> &'static [&'static str] {
    if of == GAME {
        &["picture.hdrDynamicToneMapping", "other.gameGenre", "other.inputOptimization", "other.fpsCounter", "picture.backlight", "other.blackStabilizer", "sound.soundMode", "act.screenOff"]
    } else if of == TILES {
        &["picture.pictureMode", "picture.backlight", "sound.soundMode", "act.screenOff", "act.sleep"]
    } else {
        &[]
    }
}
/// How many settings can be added to the quick view.
pub(crate) const MOST_PINS: usize = 6;
pub(crate) fn hidden(cfg: &Value, of: (&str, &str), id: &str) -> bool {
    list(&cfg["hdmiMenuHidden"][of.1]).iter().any(|v| v == id)
}
/// With one more hidden, or shown again.
pub(crate) fn hide(cfg: &Value, of: (&str, &str), id: &str) -> Value {
    let mut all = cfg["hdmiMenuHidden"].clone();
    if !all.is_object() {
        all = json!({})
    }
    all[of.1] = crate::customize::toggle(list(&all[of.1]).to_vec(), id);
    all
}
/// In the viewer's order; what they never moved stays behind that in its own.
fn ordered<T>(cfg: &Value, of: (&str, &str), mut all: Vec<T>, id: impl Fn(&T) -> &str) -> Vec<T> {
    let order = list(&cfg["settingsRows"][of.0]);
    if !order.is_empty() {
        all.sort_by_key(|t| order.iter().position(|v| v == id(t)).unwrap_or(usize::MAX))
    }
    all
}
/// The pages that are shown, in their order. "This menu" always is: it leads to all the others.
pub(super) fn pages(cfg: &Value) -> Vec<usize> {
    ordered(cfg, SIDES, (0..PAGES.len()).collect(), |i| PAGES[*i].0).into_iter().filter(|i| PAGES[*i].0 == "menu" || !hidden(cfg, SIDES, PAGES[*i].0)).collect()
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Look {
    Original,
    Hybrid,
    #[default]
    Scarlet,
}
/// What a place of the menu is, and with that how it is drawn and what a press does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum What {
    Tab,
    Arrow,
    /// The round buttons at the top.
    Corner,
    /// A page: a round button, a place on the rail, or a tile.
    Page(usize),
    /// A tile as in Quick Settings: a setting, or something to open.
    Tile,
    /// A bar with its name.
    Bar,
    Row,
    /// One value of the open list.
    Value(usize),
}
#[derive(Clone)]
pub(super) struct Cell {
    pub id: String,
    pub what: What,
    pub q: Rect,
    pub title: String,
    pub value: String,
    pub icon: &'static str,
    /// The setting behind it, as the service describes it (tvset.rs `shape`).
    pub item: Value,
    pub dim: bool,
    pub pin: bool,
    pub help: String,
    /// It scrolls with the page.
    pub moves: bool,
    pub tab: Option<Tab>,
}
impl Cell {
    fn new(id: &str, what: What, q: Rect) -> Self {
        Self { id: id.into(), what, q, title: String::new(), value: String::new(), icon: "", item: Value::Null, dim: false, pin: false, help: String::new(), moves: false, tab: None }
    }
    /// How long its bar is, from 0 to 1, and where zero lies on it.
    pub fn bar(&self) -> Option<(f32, f32)> {
        let (min, max, now) = (self.item["min"].as_f64()?, self.item["max"].as_f64()?, self.item["value"].as_f64()?);
        let of = |v: f64| ((v - min) / (max - min).max(1.)).clamp(0., 1.) as f32;
        Some((of(now), if min < 0. { of(0.) } else { 0. }))
    }
    pub fn kind(&self) -> &str {
        strv(&self.item["kind"])
    }
    /// ◀ ▶ change it.
    pub fn steps(&self) -> bool {
        !self.dim && match self.what {
            // The network changes with OK alone: every value on the way would cut the TV off for a moment.
            What::Row | What::Bar => matches!(self.kind(), "range" | "choice" | "switch") && !matches!(self.id.as_str(), "act.fixed" | "act.dns"),
            // Two tiles stand beside each other: there the arrows go from one to the other.
            What::Tile => self.q[2] > 300. && matches!(self.kind(), "range" | "choice"),
            _ => false,
        }
    }
}
pub(super) struct Moving {
    pub id: String,
    of: (&'static str, &'static str),
    before: Value,
    order: Option<Value>,
}
#[derive(Default)]
pub(super) struct State {
    pub port: Option<u64>,
    /// The page that is open; none is the quick view.
    pub page: Option<usize>,
    /// The setting whose values are listed.
    pub list: Option<String>,
    pub at: String,
    pub cells: Vec<Cell>,
    pub look: Look,
    /// The panel in its own pixels, before the size of Quick Settings.
    pub panel: Rect,
    pub height: f32,
    /// From where to where the rows scroll.
    pub room: (f32, f32),
    pub offset: f32,
    pub goal: f32,
    /// When the body last changed, and whether that was a step back.
    pub turned: Option<(Instant, bool)>,
    /// The only row that is drawn, since when nothing of it changed.
    pub solo: Option<(String, Instant)>,
    /// A button that is being moved, with the order from before.
    pub moving: Option<Moving>,
    /// A page that was taken out of the menu and is open all the same: the button at the top led to it.
    pub visit: Option<usize>,
    /// A held arrow: which way, how often, and when last.
    run: (i32, u32, Option<Instant>),
    /// The left edge while the panel gets wider or narrower.
    pub edge: f32,
    pub scale: f32,
    pub left: bool,
    pub card: bool,
    pub title: String,
    /// What stands across from the title.
    pub place: String,
    /// "HDMI 1 · On", for the input this is about, also when it has no tab.
    pub state: String,
    pub figures: Option<Rect>,
    pub name: Option<Rect>,
    pub arrow: bool,
    /// Drawn while nothing was lit.
    pub style: &'static str,
}
impl State {
    pub fn cell(&self) -> Option<&Cell> {
        self.cells.iter().find(|c| c.id == self.at)
    }
    /// Where the bar of a setting lies in its own place: from its left end, and how long it is (hdmi_view.rs draws it there).
    pub fn track(&self, c: &Cell) -> Option<(f32, f32)> {
        let [_, _, w, h] = c.q;
        if c.kind() != "range" {
            return None;
        }
        if c.what == What::Bar {
            return Some((74., w - 146.));
        }
        let old = self.look == Look::Original;
        let end = w - if old { 24. } else { 20. };
        if !c.moves && h > 78. {
            let from = if old { 24. } else { 14. };
            return Some((from, end - from));
        }
        let long = if self.look == Look::Scarlet { 120. } else if c.moves { 176. } else { 96. };
        Some((end - if old { 50. } else { 42. } - 10. - long, long))
    }
    pub fn corner(&self) -> [f32; 2] {
        if self.left { [self.panel[0], self.panel[1]] } else { [self.panel[0] + self.panel[2], self.panel[1]] }
    }
}
pub(super) fn look_of(cfg: &Value, port: Option<u64>) -> Look {
    let own = port.filter(|_| cfg["hdmiMenuLook"] == "each").map(|p| strv(&cfg["hdmiLooks"][p.to_string()])).unwrap_or("");
    match if own.is_empty() { strv(&cfg["hdmiMenuLayout"]) } else { own } {
        "original" => Look::Original,
        "hybrid" => Look::Hybrid,
        _ => Look::Scarlet,
    }
}
/// The back arrow in a panel that belongs to Quick Settings: `menu` says whether that is the menu of an input, or one opened from it.
pub(super) fn arrow_on(cfg: &Value, menu: bool) -> bool {
    match strv(&cfg["quickArrow"]) {
        "off" => false,
        "hdmi" => menu,
        _ => true,
    }
}
fn key(page: &str, port: Option<u64>) -> String {
    format!("hdmi:{page}:{}", port.unwrap_or(0))
}
/// Names that fit a tile.
fn short(id: &str) -> Option<&'static str> {
    Some(match id {
        "picture.hdrDynamicToneMapping" => "Tone map",
        "other.blackStabilizer" => "Dark areas",
        "other.gameGenre" => "Game type",
        "other.fpsCounter" => "FPS counter",
        "sound.soundMode" => "Sound",
        "sound.soundOutput" => "Sound output",
        "picture.colorTemperature" => "Temperature",
        "picture.gammaLevel" => "Gamma steps",
        "picture.filmMakerMode" => "Filmmaker",
        "other.qmsVrr" => "Quick switch",
        "other.enableQFT" => "Fast frames",
        "other.freesync" => "FreeSync",
        "other.simplinkAutoPowerOn" => "Power on both",
        "picture.superResolution" => "Super res.",
        "picture.mpegNoiseReduction" => "MPEG noise",
        "picture.whiteBalanceColorTemperature" => "White point",
        "picture.eyeComfortMode" => "Eye comfort",
        "other.enableALLM" => "Low latency",
        _ => return None,
    })
}
/// A row beside a bar has less room than one of a page, and more than a tile.
fn row_name(id: &str, title: String) -> String {
    if matches!(id, "other.blackStabilizer" | "other.fpsCounter") { short(id).map_or(title, str::to_owned) } else { title }
}
pub(crate) fn symbol(id: &str) -> &'static str {
    match id {
        "picture.backlight" => "sun",
        "picture.pictureMode" => "picture",
        "picture.hdrDynamicToneMapping" => "curve",
        "other.blackStabilizer" | "other.whiteStabilizer" => "contrast",
        "other.gameGenre" => "game",
        "other.inputOptimization" | "other.enableALLM" => "bolt",
        "other.fpsCounter" | "other.gameOptimization" => "gauge",
        "act.switch" => "hdmi",
        "act.screenOff" => "screenOff",
        "act.sleep" => "recent",
        id if id.starts_with("sound.") => "volume",
        id if id.starts_with("other.") => "game",
        id if ["truMotion", "motion", "Noise", "noise", "superRes", "realCinema"].iter().any(|w| id.contains(w)) => "motion",
        id if id.starts_with("picture.") => "tone",
        _ => "sliders",
    }
}
/// A row that is no setting of the TV: Scarlet's own settings of this menu, the network, and what the page Info says.
fn acts(data: &Data, name: &str) -> Vec<Value> {
    let cfg = get(data, "settings");
    let open = |id: &str, title: &str, label: &str, about: &str| json!({"id":format!("act.{id}"),"title":title,"kind":"open","label":label,"about":about});
    let say = |id: &str, title: &str, label: String| json!({"id":format!("act.{id}"),"title":title,"kind":"text","label":label,"about":""});
    let own = |key: &'static str, title: &str| {
        let all = crate::settings::choices(key, cfg);
        let now = crate::settings::current(data, key);
        json!({"id":format!("own.{key}"),"title":title,"kind":"choice","value":now,"label":crate::settings::label(data, key),"about":crate::settings::spec()["rows"][key][1],
            "choices":all.iter().map(|c| json!([c.0, c.1])).collect::<Vec<_>>()})
    };
    let flag = |key: &'static str, title: &str| {
        let on = cfg[key] == true;
        json!({"id":format!("own.{key}"),"title":title,"kind":"switch","value":on,"label":if on { "On" } else { "Off" },"about":crate::settings::spec()["rows"][key][1]})
    };
    let net = get(data, "address");
    let tv = get(data, "tvinfo");
    let s = get(data, "signal");
    let text = |v: &Value| v.as_str().map_or_else(|| if v.is_null() { "…".to_owned() } else { v.to_string() }, str::to_owned);
    match name {
        "bluetooth" => {
            let on = list(&get(data, "bluetooth")["devices"]).iter().find(|d| d["connected"] == true).map_or("None", |d| strv(&d["name"]));
            vec![open("bluetooth", "Bluetooth", on, "Speakers and headphones.")]
        }
        "wifi" => {
            let st = get(data, "status");
            vec![open("wifi", "Wi-Fi", if st["wired"] == true { "Wired" } else if st["wifi"]["on"] == true { strv(&st["wifi"]["ssid"]) } else { "Not connected" }, "Networks nearby, and the switch.")]
        }
        "address" => {
            let fixed = net["fixed"] == true;
            let mut v = vec![json!({"id":"act.fixed","title":"Keep the same address","kind":"switch","value":fixed,"label":if fixed { "On" } else { "Off" },"off":net["kind"].is_null() || net["kind"] == "",
                "about":"The router then cannot give the TV another one. If the TV loses the network by it, it takes this back."})];
            v.push(json!({"id":"act.address","title":"IP address","kind":if fixed { "open" } else { "text" },"label":text(&net["ip"]),"about":if fixed { "Another address in this network." } else { "Can be changed while the same address is kept." }}));
            v
        }
        "dns" => {
            let names = [("auto", "Router"), ("cloudflare", "Cloudflare"), ("quad9", "Quad9"), ("adguard", "AdGuard"), ("google", "Google")];
            let now = strv(&net["dns"]);
            let label = names.iter().find(|n| n.0 == now).map_or_else(|| text(&net["server"]), |n| n.1.to_owned());
            vec![json!({"id":"act.dns","title":"DNS","kind":"choice","value":now,"label":label,"off":net["kind"].is_null() || net["kind"] == "","choices":names.map(|n| json!([n.0, n.1])),"about":"Finds addresses by their names. AdGuard also blocks ads and trackers."})]
        }
        "mac" => vec![say("mac", "MAC address", text(&net["mac"]))],
        "copy" => vec![open("copy", "Copy to the other inputs", "", "This picture mode, for the other HDMI inputs. Home and apps stay as they are.")],
        "reset" => vec![open("reset", "Reset this mode", "", "Only this picture mode, on this input.")],
        "sleep" => {
            let left = get(data, "sleep")["minutesLeft"].as_u64().unwrap_or(0);
            vec![open("sleep", "Sleep timer", &if left == 0 { "Off".to_owned() } else { format!("{left} min") }, "Turns the TV off after a while.")]
        }
        "screenOff" => vec![open("screenOff", "Screen off", "Sound stays", "The sound goes on. Any button brings the picture back.")],
        "edit" => vec![open("edit", "Edit this menu", "", "Which buttons and pages it has. To move one, hold OK on it in the menu.")],
        "look" => {
            let port = get(data, "hdmi-port").as_u64();
            if cfg["hdmiMenuLook"] == "each" && port.is_some() {
                let now = match look_of(cfg, port) { Look::Original => "original", Look::Hybrid => "hybrid", Look::Scarlet => "scarlet" };
                let all = [("original", "Original"), ("hybrid", "Hybrid"), ("scarlet", "Scarlet")];
                let label = all.iter().find(|a| a.0 == now).unwrap().1;
                return vec![json!({"id":"act.look","title":"Layout of this input","kind":"choice","value":now,"label":label,"choices":all.map(|a| json!([a.0, a.1])),"about":"Every input has its own now."}), own("hdmiMenuLook", "Look for each input")];
            }
            vec![own("hdmiMenuLayout", "Layout"), own("hdmiMenuLook", "Look for each input")]
        }
        "light" => vec![own("hdmiMenuLight", "Menu brightness")],
        "step" => vec![own("brightStep", "Brightness step")],
        "solo" => vec![flag("hdmiShrink", "Shrink while adjusting")],
        "info" => vec![flag("hdmiTvInfo", "TV info")],
        "arrow" => vec![own("quickArrow", "Back arrow")],
        "opens" => vec![own("quickSide", "Side of the screen"), own("quickSize", "Size")],
        "signal" => {
            let l = super::signal::line(s, "");
            vec![say("signal", "Signal", if s["w"].as_i64().unwrap_or(0) > 0 { format!("{} × {} · {}", s["w"], s["h"], l.text.split(" · ").nth(1).unwrap_or("")) } else { "None".into() })]
        }
        "format" if s["pixel"].as_str().is_some_and(|p| !p.is_empty()) => {
            // "YCbCr422" as people write it.
            let p = strv(&s["pixel"]);
            let cut = p.len().saturating_sub(3);
            let nice = if p.is_char_boundary(cut) && p[cut..].bytes().all(|b| b.is_ascii_digit()) && cut > 0 { let d = &p[cut..]; format!("{} {}:{}:{}", &p[..cut], &d[..1], &d[1..2], &d[2..]) } else { p.to_owned() };
            vec![say("format", "Format", nice)]
        }
        "range" if s["w"].as_i64().unwrap_or(0) > 0 => vec![say("range", "Range", text(&s["hdr"]))],
        "variable" if s["source"] == "HDMI" => vec![say("variable", "Variable refresh", if strv(&s["vrr"]).is_empty() { "Off".into() } else { text(&s["vrr"]) })],
        "usage" if tv["hours"].is_number() => vec![say("usage", "Panel hours", format!("{} h", tv["hours"]))],
        "model" => vec![say("model", "Model", text(&tv["model"]))],
        "software" => vec![say("software", "Software", if tv.is_null() { "…".into() } else { format!("{} · webOS {}", strv(&tv["software"]), strv(&tv["webos"])) })],
        "pixel" => vec![open("pixel", "Pixel cleaning", "", "When the TV is off, a light one, or now.")],
        "restart" => vec![open("restart", "Restart the TV", "", "Takes about a minute.")],
        "lg" => vec![open("lg", "LG’s settings", "", "Updates, accounts and channels.")],
        _ => vec![],
    }
}
/// The settings of a page: what the service last said about it, with the rows that are Scarlet's own.
fn rows(data: &Data, page: &str, port: Option<u64>) -> Vec<Value> {
    let state = get(data, &key(page, port));
    if state["items"].is_array() {
        let mut v: Vec<Value> = list(&state["items"]).iter().flat_map(|i| i["act"].as_str().map_or_else(|| vec![i.clone()], |a| acts(data, a))).collect();
        if page == "menu" {
            v.splice(0..0, acts(data, "edit"));
        }
        return v;
    }
    // Pages without a setting of the TV are there at once.
    match page {
        "menu" => ["edit", "look", "light", "step", "solo", "info", "arrow", "opens"].iter().flat_map(|a| acts(data, a)).collect(),
        "info" => ["signal", "format", "range", "variable", "usage", "model", "software", "pixel", "restart", "lg"].iter().flat_map(|a| acts(data, a)).collect(),
        _ => {
            let (title, label) = if state["failed"] == true { ("The TV did not answer", "OK asks again") } else { ("Reading the TV’s settings…", "") };
            vec![json!({"id":"act.wait","title":title,"kind":"open","label":label,"about":""})]
        }
    }
}
/// The input of the menu, as Quick Settings' tabs have it.
fn device(data: &Data, port: Option<u64>) -> Option<Tab> {
    let port = port?;
    // Also one whose tab is hidden, or while the tabs are off.
    drawer::all_tabs(data).into_iter().find(|t| t.port() == port)
}
/// Whether the menu is about what is on the screen.
fn here(data: &Data, port: Option<u64>) -> bool {
    port.is_none_or(|p| crate::model::port_here(data) == p)
}
/// The words across from the title: which picture this is about.
fn place(data: &Data, port: Option<u64>) -> String {
    let s = get(data, "signal");
    let range = strv(&s["hdr"]);
    let with = |name: &str| if range.is_empty() { name.to_owned() } else { format!("{name} · {range}") };
    match device(data, port) {
        Some(t) if here(data, port) => if s["calm"] == false { "One moment…".into() } else { with(&t.name) },
        Some(t) => t.name,
        None => {
            let app = strv(&s["app"]);
            let tab = drawer::all_tabs(data).into_iter().find(|t| t.id == app);
            let name = list(&get(data, "apps")["apps"]).iter().find(|a| a["id"] == app).map(|a| strv(&a["title"]).to_owned());
            with(&tab.map(|t| t.name).or(name).unwrap_or_else(|| "Home".into()))
        }
    }
}
fn tile(item: &Value, id: &str, q: Rect, pins: &[Value]) -> Cell {
    let mut c = Cell::new(id, What::Tile, q);
    c.title = short(id).map_or_else(|| strv(&item["title"]).to_owned(), str::to_owned);
    c.value = strv(&item["label"]).to_owned();
    c.icon = symbol(id);
    fill(&mut c, item, pins);
    c
}
/// What every place of a setting shares: why it is grey, its line of help, and whether it is pinned.
fn fill(c: &mut Cell, item: &Value, pins: &[Value]) {
    c.item = item.clone();
    let away = item["away"] == true;
    c.dim = item["off"] == true || away;
    c.help = if away { "This belongs to the picture on the screen. Switch to this input to change it.".into() } else if c.dim { "Not available with this picture or sound output.".into() } else { strv(&item["about"]).to_owned() };
    c.pin = pins.iter().any(|p| *p == c.id.as_str())
}
fn row(item: &Value, q: Rect, pins: &[Value]) -> Cell {
    let id = strv(&item["id"]);
    let mut c = Cell::new(id, What::Row, q);
    c.title = strv(&item["title"]).to_owned();
    c.value = strv(&item["label"]).to_owned();
    c.icon = symbol(id);
    c.moves = true;
    fill(&mut c, item, pins);
    c
}
/// What can stand in the quick view (as tvset.rs `pinnable`).
fn pinnable(c: &Cell) -> bool {
    let id = c.id.as_str();
    id.contains('.') && !["act.", "own.", "network.", "picture.wb", "picture.cms"].iter().any(|p| id.starts_with(p)) && id != "picture.colorManagementColorSystem"
        && !matches!(id, "picture.backlight" | "picture.pictureMode" | "sound.soundMode" | "picture.hdrDynamicToneMapping" | "other.blackStabilizer" | "other.gameGenre" | "other.inputOptimization" | "other.fpsCounter" | "sound.soundOutput")
}
/// What the quick view holds: the settings, in their order.
fn quick(data: &Data, port: Option<u64>) -> Vec<Value> {
    let cfg = get(data, "settings");
    let (of, all) = quick_all(data, port);
    match of {
        Some(of) => all.into_iter().filter(|i| !hidden(cfg, of, strv(&i["id"]))).collect(),
        None => all,
    }
}
/// The same with what is hidden, and which list it is; none for an input that is not on the screen.
fn quick_all(data: &Data, port: Option<u64>) -> (Option<(&'static str, &'static str)>, Vec<Value>) {
    let state = get(data, &key("quick", port));
    let find = |id: &str| list(&state["items"]).iter().find(|i| i["id"] == id).cloned();
    let sleep = acts(data, "sleep");
    let dark = acts(data, "screenOff");
    let own = here(data, port);
    let game = own && if get(data, "signal")["game"].is_boolean() { get(data, "signal")["game"] == true } else { state["game"] == true };
    let sdr = strv(&get(data, "signal")["hdr"]) == "SDR";
    let mut v: Vec<Value> = vec![];
    if !own {
        v.push(json!({"id":"act.switch","title":format!("Switch to {}", device(data, port).map_or_else(String::new, |t| t.name)),"kind":"open","label":"To change its picture","about":"Its picture can be changed when it is on the screen."}));
        v.extend(find("sound.soundOutput"));
        v.extend(sleep);
        v.extend(dark);
        return (None, v);
    }
    let ids: &[&str] = if game {
        &["picture.hdrDynamicToneMapping", "other.gameGenre", "other.inputOptimization", "other.fpsCounter", "picture.backlight", "other.blackStabilizer", "sound.soundMode"]
    } else {
        &["picture.pictureMode", "picture.backlight", "sound.soundMode"]
    };
    v.extend(ids.iter().filter(|i| !(sdr && **i == "picture.hdrDynamicToneMapping")).filter_map(|i| find(i)));
    v.extend(dark);
    if !game {
        v.extend(sleep)
    }
    let cfg = get(data, "settings");
    v.extend(list(&cfg["quickPins"]).iter().filter_map(|p| find(strv(p))));
    let of = if game { GAME } else { TILES };
    (Some(of), ordered(cfg, of, v, |i| strv(&i["id"])))
}
/// The name of the thing the figures are drawn for: only where the TV follows the frames of a game.
fn figures(data: &Data, port: Option<u64>) -> bool {
    let s = get(data, "signal");
    here(data, port) && s["game"] == true && !strv(&s["vrr"]).is_empty() && s["fps"].as_i64().unwrap_or(0) > 0
}
impl State {
    /// Works out every place of the menu anew: after a press, an answer, or a change of the settings; never while something moves.
    pub fn lay(&mut self, data: &Data) {
        let cfg = get(data, "settings");
        self.look = look_of(cfg, self.port);
        self.scale = drawer::scale(cfg);
        self.left = cfg["quickSide"] == "left";
        self.card = crate::model::crimson(cfg, "quick") && self.look != Look::Original;
        self.arrow = arrow_on(cfg, true);
        self.style = match self.look { Look::Original => "original", Look::Hybrid => "hybrid", Look::Scarlet => "scarlet" };
        let most = 1024f32.min((1024. / self.scale).floor());
        let rail = self.page.is_some() && self.look != Look::Scarlet;
        let w = if rail { 704. } else if self.look == Look::Original { 472. } else if self.card { 480. } else { 440. };
        self.cells.clear();
        (self.figures, self.name) = (None, None);
        self.title = self.list.as_ref().and_then(|l| self.setting(data, l)).map(|i| strv(&i["title"]).to_owned()).or(self.page.map(|p| PAGES[p].1.to_owned()))
            .unwrap_or_else(|| device(data, self.port).map_or_else(|| "TV settings".into(), |t| t.name));
        self.place = place(data, self.port);
        self.state = device(data, self.port).map_or_else(String::new, |t| t.state);
        let h = match (self.page.is_some() || self.list.is_some(), self.look) {
            (false, Look::Original) => self.lay_original(data, w, most),
            (false, _) => self.lay_quick(data, w, most),
            (true, Look::Scarlet) => self.lay_page(data, w, most),
            (true, _) => self.lay_rail(data, w, most),
        };
        if h > most {
            // It does not scroll: with a game, pins and thick tabs all of it is drawn a little smaller.
            self.scale *= most / h
        }
        self.height = h;
        let x = if self.left { 28. } else { 1892. - w };
        self.panel = if self.look == Look::Original && cfg["hdmiMenuEdge"] == true { [if self.left { 0. } else { 1920. - w }, 0., w, (1080. / self.scale).max(h)] } else { [x, 28., w, h] };
        if self.cell().is_none() {
            // What had the focus is not there any more.
            let first = self.cells.iter().find(|c| c.moves && !c.dim).or_else(|| self.cells.iter().find(|c| matches!(c.what, What::Tile | What::Bar | What::Page(_))));
            self.at = first.map_or_else(|| self.cells.first().map_or_else(String::new, |c| c.id.clone()), |c| c.id.clone())
        }
        self.reveal()
    }
    pub fn setting(&self, data: &Data, id: &str) -> Option<Value> {
        let page = self.page.map_or("quick", |p| PAGES[p].0);
        rows(data, page, self.port).into_iter().chain(quick(data, self.port)).find(|i| i["id"] == id)
    }
    /// The tabs of the inputs over this width. Their height, 0 without any.
    fn tabs(&mut self, data: &Data, [x, y, w, h]: Rect) -> f32 {
        let all = drawer::tabs(data);
        if all.is_empty() {
            return 0.;
        }
        for (mut t, (l, wide)) in all.iter().cloned().zip(share(w, all.len(), 12.)) {
            t.grown = 0.;
            let mut c = Cell::new(&format!("port:{}", t.id), What::Tab, [x + l, y, wide, h]);
            c.title = t.name.clone();
            c.help = t.state.clone();
            c.tab = Some(t);
            self.cells.push(c)
        }
        h
    }
    fn corners(&mut self, w: f32) {
        // The network, the dark screen, the pages: in the places of Quick Settings' own three.
        for (i, (id, icon, title)) in [("corner:network", "wifi", "Network"), ("corner:off", "screenOff", "Screen off"), ("corner:pages", "settings", "All settings")].into_iter().enumerate() {
            let i = i as f32;
            let q = if self.card { [256. + 72. * i, 24., 60., 60.] } else { [w - 187. + 58. * i, 28., 48., 48.] };
            let mut c = Cell::new(id, What::Corner, q);
            (c.icon, c.title) = (icon, title.into());
            self.cells.push(c)
        }
    }
    fn back(&mut self, q: Rect) {
        if self.arrow {
            let mut c = Cell::new("back", What::Arrow, q);
            c.title = "Back".into();
            self.cells.insert(0, c)
        }
    }
    /// The quick view of Hybrid and Scarlet.
    fn lay_quick(&mut self, data: &Data, w: f32, most: f32) -> f32 {
        let cfg = get(data, "settings");
        let pins = list(&cfg["quickPins"]);
        let (pad, half, right) = if self.card { (20., 214., 246.) } else { (23., 191., 226.) };
        let inner = w - 2. * pad;
        let tiles = self.look == Look::Scarlet;
        let items = quick(data, self.port);
        let sides = pages(cfg);
        // The pages alone, when there is no input: the button for the TV's settings opened it.
        let alone = self.port.is_none();
        let mut end = 0.;
        for dense in 0..3 {
            let [tile_h, large, bar, gap, pitch, line] = [[80., 88., 64., 12., 70., 56.], [72., 80., 58., 10., 66., 53.], [64., 72., 56., 10., 64., 50.]][dense];
            self.cells.clear();
            self.corners(w);
            let first = if self.card { 104. } else { 90. };
            let high = self.tabs(data, [pad, first, inner, thickness(cfg, tile_h, large.min(80.))]);
            let mut y = first + if high > 0. { high + 10. } else { 0. };
            self.name = Some([pad + 6., y, inner - 12., 44.]);
            y += 44. + 4.;
            self.figures = None;
            if figures(data, self.port) {
                self.figures = Some([pad, y, inner, 88.]);
                y += 88. + gap
            }
            if alone && tiles {
                let n = sides.len();
                for (i, page) in sides.iter().enumerate() {
                    let p = &PAGES[*page];
                    let last = i + 1 == n && n % 2 == 1;
                    let mut c = Cell::new(&format!("page:{}", p.0), What::Page(*page), [if i % 2 == 0 { pad } else { right }, y + (i / 2) as f32 * (72. + gap), if last { inner } else { half }, 72.]);
                    // The first word where all of them have no room.
                    (c.title, c.icon) = (p.1.split(" & ").next().unwrap_or(p.1).into(), p.2);
                    self.cells.push(c)
                }
                y += n.div_ceil(2) as f32 * (72. + gap)
            }
            let mut left = true;
            let mut bars = vec![];
            for item in items.iter().filter(|_| !alone) {
                let id = strv(&item["id"]);
                if !tiles {
                    let big = id == "picture.backlight" && items.iter().any(|i| i["id"] == "picture.pictureMode");
                    let high = if big { 84. } else { line };
                    let mut c = row(item, [pad, y, inner, high], pins);
                    c.title = if id == "picture.backlight" && !big { "Brightness".into() } else { row_name(id, c.title) };
                    c.moves = false;
                    y += high + if big || id == "act.switch" { 8. } else { 2. };
                    self.cells.push(c);
                    continue;
                }
                if item["kind"] == "range" {
                    // Bars stand together, below the tiles before them.
                    bars.push(item);
                    continue;
                }
                let wide = matches!(id, "picture.pictureMode" | "act.switch");
                if wide && !left {
                    // The one before it stands alone in its line and takes all of it.
                    if let Some(c) = self.cells.iter_mut().rfind(|c| c.what == What::Tile) {
                        c.q[2] = inner
                    }
                    (left, y) = (true, y + tile_h + gap)
                }
                let q = [if left { pad } else { right }, y, if wide { inner } else { half }, if wide { large } else { tile_h }];
                self.cells.push(tile(item, id, q, pins));
                if wide {
                    y += large + gap
                } else {
                    if !left {
                        y += tile_h + gap
                    }
                    left = !left
                }
            }
            if !left {
                // One that stands alone takes the whole line.
                if let Some(c) = self.cells.iter_mut().rfind(|c| c.what == What::Tile) {
                    c.q[2] = inner
                }
                y += tile_h + gap
            }
            for item in bars {
                let mut c = row(item, [pad, y, inner, bar], pins);
                (c.what, c.moves) = (What::Bar, false);
                c.title = if c.id == "picture.backlight" { "Brightness".into() } else { short(&c.id).map_or(c.title, str::to_owned) };
                y += bar + gap;
                self.cells.push(c)
            }
            if tiles && !alone {
                y += 4.;
                for (i, page) in sides.iter().enumerate() {
                    let p = &PAGES[*page];
                    let step = (inner - 58.) / 4.;
                    let mut c = Cell::new(&format!("page:{}", p.0), What::Page(*page), [(pad + step * (i % 5) as f32).round(), y + (i / 5) as f32 * pitch, 58., 58.]);
                    (c.title, c.icon) = (p.1.into(), p.2);
                    self.cells.push(c)
                }
                y += sides.len().div_ceil(5) as f32 * pitch - (pitch - 58.)
            } else {
                y -= if tiles { gap } else { 2. }
            }
            end = y + 8. + foot(cfg);
            if end <= most {
                break;
            }
        }
        let q = if self.card { [20., 24., 60., 60.] } else { [23., 28., 48., 48.] };
        self.back(q);
        self.room = (0., end);
        end
    }
    /// A page of Scarlet's layout: as wide as Quick Settings, its rows below the tabs.
    fn lay_page(&mut self, data: &Data, w: f32, most: f32) -> f32 {
        let cfg = get(data, "settings");
        let pad = if self.card { 20. } else { 23. };
        let inner = w - 2. * pad;
        let first = if self.card { 104. } else { 90. };
        let high = self.tabs(data, [pad, first, inner, 44.]);
        let top = first + if high > 0. { high + 12. } else { 0. };
        // Two lines of help and the line about the picture.
        let low = 114.;
        let n = self.body(data, [pad, top, inner, 60.], 6.);
        let q = if self.card { [20., 24., 60., 60.] } else { [23., 28., 48., 48.] };
        self.back(q);
        let all = top + n as f32 * 66. - 6.;
        let h = (all + low).clamp(620f32.min(most), most);
        // Whole rows only.
        let room = ((h - low - top + 6.) / 66.).floor() * 66. - 6.;
        self.room = (top, top + room);
        let _ = cfg;
        h
    }
    /// A page of Hybrid and Original: the pages as a rail at the side.
    fn lay_rail(&mut self, data: &Data, w: f32, most: f32) -> f32 {
        let old = self.look == Look::Original;
        let now = self.page.unwrap_or(0);
        let (cell, pitch, x, mut top) = if old { (72., 80., 24., 24.) } else { (64., 72., 23., 118.) };
        let (cell, pitch) = if most < 1000. { (cell - 4., pitch - 8.) } else { (cell, pitch) };
        if old {
            if self.arrow {
                self.back([24., 24., 72., 72.]);
                top += 88.
            }
        } else {
            let left = if self.arrow { 103. } else { 23. };
            if self.tabs(data, [left, 23., w - 23. - left, 64.]) == 0. && !self.arrow {
                top = 23.
            }
            self.back([23., 23., 64., 64.])
        }
        // Info stands at the bottom of the rail where there is room for that, unless it was moved.
        let mut sides = pages(get(data, "settings"));
        if !sides.contains(&now) {
            sides.push(now)
        }
        let info = sides.iter().position(|i| PAGES[*i].0 == "info").filter(|i| i + 1 == sides.len());
        for (i, page) in sides.iter().enumerate() {
            let p = &PAGES[*page];
            let y = if info == Some(i) { (most - 24. - cell - if old { 0. } else { 9. }).max(top + pitch * i as f32) } else { top + pitch * i as f32 };
            let mut c = Cell::new(&format!("page:{}", p.0), What::Page(*page), [x, y, cell, cell]);
            (c.title, c.icon) = (p.1.into(), p.2);
            c.pin = *page == now;
            self.cells.push(c)
        }
        let (left, from, high, gap) = if old { (118., 96., 60., 0.) } else { (103., 156., 54., 6.) };
        self.body(data, [left, from, w - left - 23., high], gap);
        let pitch = high + gap;
        let room = ((most - from - if old { 92. } else { 100. } + gap) / pitch).floor() * pitch - gap;
        self.room = (from, from + room);
        most
    }
    /// The rows of the open page, or the values of the open list, from this place on. How many there are.
    fn body(&mut self, data: &Data, [x, y, w, h]: Rect, gap: f32) -> usize {
        let pins = list(&get(data, "settings")["quickPins"]).to_vec();
        let at = |i: usize| [x, y + i as f32 * (h + gap), w, h];
        if let Some(item) = self.list.as_ref().and_then(|l| self.setting(data, l)) {
            for (i, v) in list(&item["choices"]).iter().enumerate() {
                let mut c = Cell::new(&format!("value:{i}"), What::Value(i), at(i));
                c.title = strv(&v[1]).to_owned();
                c.pin = v[0] == item["value"];
                c.item = v[0].clone();
                c.moves = true;
                self.cells.push(c)
            }
            return list(&item["choices"]).len();
        }
        let all = rows(data, self.page.map_or("quick", |p| PAGES[p].0), self.port);
        for (i, item) in all.iter().enumerate() {
            self.cells.push(row(item, at(i), &pins))
        }
        all.len()
    }
    /// Whole rows only: the one under focus is in sight.
    pub fn reveal(&mut self) {
        let Some(c) = self.cell().filter(|c| c.moves) else { return };
        let ([_, y, _, h], (top, end)) = (c.q, self.room);
        let last = self.cells.iter().filter(|c| c.moves).map(|c| c.q[1] + c.q[3]).fold(0., f32::max);
        if y < top + self.goal {
            self.goal = y - top
        } else if y + h > end + self.goal {
            self.goal = y + h - end
        }
        self.goal = self.goal.clamp(0., (last - end).max(0.))
    }
    /// Which place an arrow leads to.
    pub fn neighbor(&self, k: Key) -> Option<String> {
        let c = self.cell()?;
        let place = |c: &Cell| if c.moves { [c.q[0], c.q[1] - self.goal, c.q[2], c.q[3]] } else { c.q };
        let [x, y, w, h] = place(c);
        let rows: Vec<&Cell> = self.cells.iter().filter(|c| c.moves).collect();
        if c.moves {
            let i = rows.iter().position(|r| r.id == c.id)?;
            match k {
                Key::Down => return rows.get(i + 1).map(|r| r.id.clone()),
                Key::Up if i > 0 => return Some(rows[i - 1].id.clone()),
                _ => {}
            }
        }
        // Between the rail and its page.
        let rail = |c: &Cell| matches!(c.what, What::Page(_)) && self.page.is_some();
        if rail(c) && matches!(k, Key::Right) {
            return rows.iter().find(|r| !r.dim).or(rows.first()).map(|r| r.id.clone());
        }
        if c.moves && self.look != Look::Scarlet && matches!(k, Key::Left | Key::Up) {
            return self.cells.iter().find(|c| rail(c) && c.pin).or_else(|| self.cells.iter().find(|c| rail(c))).map(|c| c.id.clone());
        }
        let sideways = matches!(k, Key::Left | Key::Right);
        let mut best = None;
        let mut cost = f32::INFINITY;
        for o in self.cells.iter().filter(|o| o.id != c.id) {
            let [l, t, a, b] = place(o);
            let ahead = match k {
                Key::Left => l + a <= x + 4.,
                Key::Right => l >= x + w - 4.,
                Key::Up => t + b <= y + 4.,
                Key::Down => t >= y + h - 4.,
                _ => false,
            };
            // Rows are entered at the first one in sight, and out of the rail only sideways.
            if !ahead || o.moves && (rail(c) || t < self.room.0 - 1.) || rail(o) && !rail(c) && !sideways && c.what != What::Tab && c.what != What::Arrow {
                continue;
            }
            let (dx, dy) = ((l + a * 0.5 - x - w * 0.5).abs(), (t + b * 0.5 - y - h * 0.5).abs());
            let score = if sideways { dx + 3. * (t - y - h).max(y - t - b).max(0.) * 3. + dy * 0.3 } else { dy + 3. * (l - x - w).max(x - l - a).max(0.) + dx * 0.3 };
            // Sideways it stays in its line.
            if sideways && (t >= y + h || t + b <= y) {
                continue;
            }
            if score < cost {
                (cost, best) = (score, Some(o.id.clone()))
            }
        }
        best
    }
}
/// What stands below the last button: the line about the picture, the TV's own, the line of help.
pub(super) fn foot(cfg: &Value) -> f32 {
    let mut h = 46.;
    if cfg["quickInfo"] != false {
        h += 38.
    }
    if cfg["hdmiTvInfo"] == true {
        h += 26.
    }
    h
}
impl State {
    /// The quick view of the original menu.
    fn lay_original(&mut self, data: &Data, w: f32, most: f32) -> f32 {
        let cfg = get(data, "settings");
        let pins = list(&cfg["quickPins"]);
        let all = drawer::tabs(data);
        for (i, (id, icon, title)) in [("corner:network", "wifi", "Network"), ("corner:pages", "settings", "All settings")].into_iter().enumerate() {
            let mut c = Cell::new(id, What::Corner, [w - 160. + 72. * i as f32, 16., 64., 64.]);
            (c.icon, c.title) = (icon, title.into());
            self.cells.push(c)
        }
        let mut items = quick(data, self.port);
        let of = quick_all(data, self.port).0;
        let game = of == Some(GAME);
        // Its own order, until the viewer made one.
        let usual = of.is_none_or(|of| list(&cfg["settingsRows"][of.0]).is_empty());
        // Brightness stands first there.
        if let Some(i) = items.iter().position(|i| i["id"] == "picture.backlight").filter(|_| usual && items.iter().any(|i| i["id"] == "picture.pictureMode")) {
            let b = items.remove(i);
            items.insert(0, b)
        }
        let order = ["picture.hdrDynamicToneMapping", "other.blackStabilizer", "picture.backlight", "other.gameGenre", "other.inputOptimization", "other.fpsCounter", "sound.soundMode", "act.screenOff"];
        if usual && game {
            items.sort_by_key(|i| order.iter().position(|o| i["id"] == *o).unwrap_or(order.len()))
        }
        let read = figures(data, self.port);
        let extra = list(&cfg["quickPins"]).len();
        let mut y = 88.;
        // While a game is on, or with pins, the inputs stand in one line.
        let n = all.len();
        let foot = 34. + 24. + if game { 16. } else { 0. } + if cfg["hdmiTvInfo"] == true { 28. } else { 0. };
        let big = items.iter().any(|i| i["id"] == "picture.pictureMode");
        let need = items.len() as f32 + if big { 0.8 } else { 0. };
        let roomy = y + 146. * n.div_ceil(2) as f32 + 8. + need * 54. + foot <= most;
        let compact = read || game && extra > 0 || n > 2 && !roomy || extra > 2;
        for (i, t) in all.into_iter().enumerate() {
            let q = if compact {
                let (l, wide) = share(424., n, 8.)[i];
                [24. + l, y, wide, 84.]
            } else {
                // A single one at the end takes the line.
                let alone = i + 1 == n && n % 2 == 1;
                [24. + 216. * (i % 2) as f32, y + 146. * (i / 2) as f32, if alone { 424. } else { 208. }, 138.]
            };
            let mut c = Cell::new(&format!("port:{}", t.id), What::Tab, q);
            c.title = t.name.clone();
            c.help = t.state.clone();
            c.tab = Some(t);
            self.cells.push(c)
        }
        if n > 0 {
            y += if compact { 84. } else { 146. * n.div_ceil(2) as f32 - 8. } + 16.
        }
        if read {
            self.figures = Some([24., y, 424., 96.]);
            y += 104.
        }
        let line = ((most - y - foot) / need.max(1.)).floor().clamp(46., 64.);
        for item in &items {
            let id = strv(&item["id"]);
            let tall = big && id == "picture.backlight";
            let high = if tall { (line * 1.75).round() } else { line };
            let mut c = row(item, [24., y, 424., high], pins);
            c.moves = false;
            c.title = if id == "picture.backlight" && !tall { "Brightness".into() } else { row_name(id, c.title) };
            y += high;
            if usual && game && id == "other.fpsCounter" {
                // What belongs to the game ends here.
                y += 16.
            }
            self.cells.push(c)
        }
        self.back([24., 16., 64., 64.]);
        // With all of six added buttons it is longer than the screen, and `lay` draws it a little smaller.
        let h = most.max(y + 58. + if cfg["hdmiTvInfo"] == true { 28. } else { 0. });
        self.room = (0., h);
        h
    }
}
/// The buttons that open it, for Quick Settings' own list (drawer.rs): what a press on a tab does.
pub(super) fn tab_opens(b: &Button, cfg: &Value) -> Option<(String, bool)> {
    let t = b.tab.as_ref()?;
    Some((t.id.clone(), cfg["hdmiTabPress"] != "switch"))
}
impl Shell {
    pub(super) fn hdmi_open(&self) -> bool {
        self.menus.iter().any(|m| m.kind == Hdmi)
    }
    /// Opens the menu of an input, or the TV's settings in the same style. The input that is open already leads back to the tiles.
    pub(super) fn show_hdmi(&mut self, port: Option<u64>) {
        if self.data.contains_key("no-menu") {
            return self.show(Television);
        }
        if self.menus.last().is_some_and(|m| m.kind == Hdmi) {
            if self.hdmi.port == port {
                return self.hdmi_leave();
            }
            self.send_late();
            self.hdmi = State { port, at: port.map_or_else(String::new, |p| format!("port:{}", crate::model::PORTS[p as usize - 1])), edge: self.hdmi.edge, turned: Some((Instant::now(), false)), ..State::default() };
        } else {
            // What is known from the last time is shown at once, and changed only when the TV has said it anew: a step would start from
            // an old value.
            for (_, v) in self.data.iter_mut().filter(|(k, v)| k.starts_with("hdmi:") && v["items"].is_array()) {
                v["old"] = json!(true)
            }
            self.hdmi = State { port, at: port.map_or_else(String::new, |p| format!("port:{}", crate::model::PORTS[p as usize - 1])), ..State::default() };
            self.show(Hdmi)
        }
        // Hybrid and Original have their pages on a rail: without an input the first one is open at once.
        if port.is_none() && look_of(get(&self.data, "settings"), None) != Look::Scarlet {
            let first = pages(get(&self.data, "settings"))[0];
            self.hdmi.page = Some(first);
            self.hdmi.at = format!("page:{}", PAGES[first].0)
        }
        self.data.insert("hdmi-port".into(), json!(port));
        self.hdmi.lay(&self.data);
        self.hdmi.edge = self.hdmi.panel[0];
        self.read_hdmi()
    }
    fn hdmi_leave(&mut self) {
        self.send_late();
        self.back()
    }
    /// Asks for the page that is open. What was known of it stands until the answer comes.
    pub(super) fn read_hdmi(&mut self) {
        let page = self.hdmi.page.map_or("quick", |p| PAGES[p].0);
        let port = self.hdmi.port;
        match page {
            "network" => self.request("address", "/wifi/address", None),
            "info" => self.request("tvinfo", "/tv-info", None),
            _ => {}
        }
        if get(&self.data, "settings")["hdmiTvInfo"] == true && !self.data.contains_key("tvinfo") {
            self.request("tvinfo", "/tv-info", None)
        }
        if matches!(page, "menu" | "info") {
            return;
        }
        let pins = list(&get(&self.data, "settings")["quickPins"]).iter().map(strv).collect::<Vec<_>>().join(",");
        let ids = if page == "quick" && !pins.is_empty() { format!("&ids={pins}") } else { String::new() };
        self.request(&key(page, port), &format!("/tv-settings?view=hdmi&page={page}&port={}{ids}", port.unwrap_or(0)), None)
    }
    /// The answer for a page. One that is not open any more is kept all the same: it stands there at once the next time.
    pub(super) fn hdmi_reply(&mut self, k: &str, result: Result<Value, String>) {
        match result {
            Ok(v) if v["items"].is_array() => {
                // A value on its way to the TV is newer than this answer.
                let mut v = v;
                self.drop_moved(&v);
                let late: Vec<(String, Value)> = self.tv_waiting.iter().chain(&self.tv_late).map(|c| (c.0.clone(), c.1.clone())).collect();
                for i in v["items"].as_array_mut().into_iter().flatten() {
                    if let Some((_, value)) = late.iter().rfind(|(id, _)| i["id"] == id.as_str()) {
                        put_value(i, value)
                    }
                }
                self.data.insert(k.into(), v);
            }
            // The stand-in for this service has the full pages only.
            Ok(v) if v["pages"].is_array() => {
                self.data.insert("no-menu".into(), json!(true));
                if !self.hdmi_open() {
                    return;
                }
                self.menus.retain(|m| m.kind != Hdmi);
                return self.show(Television);
            }
            _ if !get(&self.data, k)["items"].is_array() => {
                self.data.insert(k.into(), json!({"failed":true}));
            }
            // What stands there may be changed all the same: it goes out with its place, and the service looks at that.
            _ => if let Some(v) = self.data.get_mut(k) {
                v["old"] = json!(false)
            },
        }
        self.hdmi_again()
    }
    /// Something the menu shows has changed.
    pub(super) fn hdmi_again(&mut self) {
        if !self.hdmi_open() {
            return;
        }
        // Settings that were read meanwhile do not know of a move under way.
        if let Some((of, order)) = self.hdmi.moving.as_ref().and_then(|m| Some((m.of, m.order.clone()?))) {
            self.put_order(of, order)
        }
        // The open page was taken out of the menu: the first one that is left.
        if let Some(p) = self.hdmi.page.filter(|p| self.hdmi.visit != Some(*p)) {
            let all = pages(get(&self.data, "settings"));
            if !all.contains(&p) {
                return self.hdmi_page(Some(all[0]), false);
            }
        }
        self.hdmi.lay(&self.data);
        // A game began, or what was being moved is gone: nothing is left to move.
        if self.hdmi.moving.as_ref().is_some_and(|m| m.id != self.hdmi.at || self.hdmi_list() != Some(m.of)) {
            self.hdmi_drop(false)
        }
    }
    /// Another input, picture mode or range is on the screen, or the TV has made up its mind about it.
    pub(super) fn hdmi_moved(&mut self) {
        if self.hdmi_open() {
            if get(&self.data, "signal")["calm"] != false {
                self.read_hdmi()
            }
            self.hdmi_again()
        }
    }
    fn turn_hdmi(&mut self, back: bool) {
        self.send_late();
        self.hdmi.turned = Some((Instant::now(), back));
        self.hdmi.solo = None;
        (self.hdmi.offset, self.hdmi.goal) = (0., 0.);
        self.hdmi.lay(&self.data);
        (self.hdmi.offset, self.unlit) = (self.hdmi.goal, false)
    }
    pub(super) fn hdmi_page(&mut self, page: Option<usize>, inside: bool) {
        let from = self.hdmi.page;
        self.hdmi.visit = self.hdmi.visit.filter(|v| page == Some(*v));
        (self.hdmi.page, self.hdmi.list) = (page, None);
        self.hdmi.at = match (page, from) {
            // Back from a page: on the button it was opened with.
            (None, Some(p)) => format!("page:{}", PAGES[p].0),
            (Some(p), _) if !inside => format!("page:{}", PAGES[p].0),
            _ => String::new(),
        };
        self.turn_hdmi(page.is_none());
        self.read_hdmi()
    }
    /// One step back: from the values to the setting, from a page to the quick view, and then to where the menu was opened.
    pub(super) fn hdmi_back(&mut self) {
        if let Some(id) = self.hdmi.list.take() {
            self.hdmi.at = id;
            return self.turn_hdmi(true);
        }
        let rail = self.hdmi.look != Look::Scarlet;
        if self.hdmi.page.is_some() && !(self.hdmi.port.is_none() && rail) {
            return self.hdmi_page(None, false);
        }
        self.hdmi_leave()
    }
    /// Takes up the button under focus: the arrows move it, OK puts it down, BACK brings the old order back.
    pub(super) fn hdmi_grab(&mut self) {
        let (Some(of), Some(c)) = (self.hdmi_list(), self.hdmi.cell()) else { return };
        let before = get(&self.data, "settings")["settingsRows"][of.0].clone();
        self.hdmi.moving = Some(Moving { id: c.id.clone(), of, before, order: None })
    }
    fn put_order(&mut self, of: (&str, &str), order: Value) {
        let Some(cfg) = self.data.get_mut("settings").filter(|v| v.is_object()) else { return };
        if !cfg["settingsRows"].is_object() {
            cfg["settingsRows"] = json!({})
        }
        if order.is_null() {
            cfg["settingsRows"].as_object_mut().unwrap().remove(of.0);
        } else {
            cfg["settingsRows"][of.0] = order
        }
    }
    /// The button is put down: its new order is kept, or the one from before comes back.
    pub(super) fn hdmi_drop(&mut self, keep: bool) {
        let Some(m) = self.hdmi.moving.take() else { return };
        match m.order.filter(|o| keep && *o != m.before) {
            Some(order) => {
                self.put_order(m.of, order);
                let all = get(&self.data, "settings")["settingsRows"].clone();
                self.act(Save("settingsRows", all))
            }
            None => self.put_order(m.of, m.before),
        }
        self.hdmi_again()
    }
    pub(super) fn hdmi_moving(&self) -> bool {
        self.hdmi.moving.is_some() && self.menus.last().is_some_and(|m| m.kind == Hdmi)
    }
    /// Which list the button under focus belongs to.
    fn hdmi_list(&self) -> Option<(&'static str, &'static str)> {
        let c = self.hdmi.cell()?;
        match c.what {
            What::Page(_) => Some(SIDES),
            What::Tile | What::Bar | What::Row if self.hdmi.page.is_none() && self.hdmi.list.is_none() && c.id != "act.wait" => quick_all(&self.data, self.hdmi.port).0,
            _ => None,
        }
    }
    fn hdmi_move(&mut self, k: Key) {
        if matches!(k, Key::Ok | Key::Back) {
            return self.hdmi_drop(matches!(k, Key::Ok));
        }
        let (Some(of), Some(from)) = (self.hdmi_list(), self.hdmi.cell().cloned()) else { return };
        let Some(to) = self.hdmi.neighbor(k).and_then(|id| self.hdmi.cells.iter().find(|c| c.id == id)).cloned() else { return };
        // Only among its own kind: tiles, bars and pages each have their place in a layout.
        if std::mem::discriminant(&from.what) != std::mem::discriminant(&to.what) || to.id == "act.switch" {
            return;
        }
        let name = |id: &str| id.strip_prefix("page:").unwrap_or(id).to_owned();
        let mut all: Vec<String> = if of == SIDES {
            ordered(get(&self.data, "settings"), of, (0..PAGES.len()).collect(), |i| PAGES[*i].0).into_iter().map(|i| PAGES[i].0.to_owned()).collect()
        } else {
            // As they stand there now: the original has an order of its own until this one. What is hidden keeps its place behind them.
            let mut seen: Vec<String> = self.hdmi.cells.iter().filter(|c| matches!(c.what, What::Tile | What::Bar | What::Row)).map(|c| c.id.clone()).collect();
            for i in quick_all(&self.data, self.hdmi.port).1 {
                if !seen.iter().any(|s| *s == i["id"]) {
                    seen.push(strv(&i["id"]).to_owned())
                }
            }
            seen
        };
        // What is not there at this moment, such as the tone mapping without HDR, keeps its place behind the one it stood behind.
        let kept = list(&get(&self.data, "settings")["settingsRows"][of.0]).to_vec();
        let old: Vec<String> = if kept.is_empty() { usual(of).iter().map(|id| (*id).to_owned()).collect() } else { kept.iter().map(|v| strv(v).to_owned()).collect() };
        for (i, id) in old.iter().enumerate() {
            if !id.is_empty() && !all.contains(id) {
                let at = old[..i].iter().rev().find_map(|p| all.iter().position(|a| a == p)).map_or(0, |n| n + 1);
                all.insert(at, id.clone())
            }
        }
        let place = |id: &str| all.iter().position(|v| v == id);
        let (Some(a), Some(b)) = (place(&name(&from.id)), place(&name(&to.id))) else { return };
        let one = all.remove(a);
        all.insert(b, one);
        if let Some(m) = &mut self.hdmi.moving {
            m.order = Some(json!(all))
        }
        self.hdmi_again()
    }
    pub(super) fn hdmi_key(&mut self, k: Key) {
        if self.hdmi.moving.is_some() {
            return self.hdmi_move(k);
        }
        let Some(c) = self.hdmi.cell().cloned() else {
            if matches!(k, Key::Back) {
                self.hdmi_back()
            }
            return;
        };
        match k {
            Key::Back => return self.hdmi_back(),
            Key::Ok => return self.hdmi_press(&c),
            Key::Left | Key::Right if c.steps() => return self.hdmi_step(&c, if matches!(k, Key::Left) { -1 } else { 1 }),
            Key::Left | Key::Right | Key::Up | Key::Down => {}
            _ => return,
        }
        if let Some(to) = self.hdmi.neighbor(k) {
            self.hdmi_go(to)
        }
    }
    /// The focus moves. On the rail the page follows it, as in the original.
    pub(super) fn hdmi_go(&mut self, to: String) {
        self.hdmi.solo = None;
        if self.hdmi.at != to {
            self.send_late()
        }
        self.hdmi.at = to;
        if let Some(What::Page(i)) = self.hdmi.cell().map(|c| c.what) {
            if self.hdmi.page.is_some_and(|p| p != i) {
                return self.hdmi_page(Some(i), false);
            }
        }
        self.hdmi.reveal()
    }
    fn hdmi_press(&mut self, c: &Cell) {
        match c.what {
            // BACK itself, with all it does.
            What::Arrow => return self.press(Key::Back),
            What::Tab => {
                let id = c.id[5..].to_owned();
                let port = c.tab.as_ref().map(Tab::port);
                if self.hdmi.port == port && self.hdmi.page.is_some() {
                    return self.hdmi_page(None, false);
                }
                if get(&self.data, "settings")["hdmiTabPress"] == "switch" && self.hdmi.port != port {
                    return self.send(&id, json!({}));
                }
                return self.show_hdmi(port);
            }
            What::Corner => return match c.id.as_str() {
                "corner:network" => {
                    self.hdmi.visit = Some(2);
                    self.hdmi_page(Some(2), true)
                }
                "corner:off" => self.hdmi_act("screenOff"),
                _ => self.hdmi_page(pages(get(&self.data, "settings")).first().copied(), true),
            },
            What::Page(i) => return if self.hdmi.page.is_some() {
                // On the rail: into the page that is open.
                if let Some(to) = self.hdmi.neighbor(Key::Right) {
                    self.hdmi_go(to)
                }
            } else {
                self.hdmi_page(Some(i), true)
            },
            What::Value(_) => {
                let Some(id) = self.hdmi.list.clone() else { return };
                return self.hdmi_set(&id, c.item.clone(), true);
            }
            _ => {}
        }
        if c.dim {
            return self.say(&c.help.clone());
        }
        match c.kind() {
            "switch" => self.hdmi_set(&c.id.clone(), json!(c.item["value"] != true), true),
            "choice" => {
                self.send_late();
                self.hdmi.list = Some(c.id.clone());
                self.hdmi.at = list(&c.item["choices"]).iter().position(|v| v[0] == c.item["value"]).map_or_else(String::new, |i| format!("value:{i}"));
                self.turn_hdmi(false)
            }
            "open" => self.hdmi_act(&c.id.clone()[4..]),
            _ => {}
        }
    }
    fn hdmi_act(&mut self, name: &str) {
        match name {
            "edit" => self.show(Options(Section::Page("hdmi-edit"))),
            "bluetooth" => self.show(Options(Section::Bluetooth)),
            "wifi" => self.show(Options(Section::Wifi)),
            "sleep" => self.show(Options(Section::Sleep)),
            // The answer is for the picture the question was asked about.
            "copy" | "reset" => {
                let at = self.hdmi_place();
                self.data.insert("asked-for".into(), at);
                self.show(Options(Section::Ask(if name == "copy" { "copy" } else { "mode" })))
            }
            "pixel" => self.show(Options(Section::Ask("pixel"))),
            "restart" => self.show(Options(Section::Ask("restart"))),
            "lg" => self.act(LgScreen("com.palm.app.settings".into(), json!({}), "")),
            "address" => self.act(Type(json!({"for":"address","draft":get(&self.data, "address")["ip"]}))),
            "wait" => self.read_hdmi(),
            "screenOff" => {
                self.dismiss(if self.menus.iter().any(|m| m.kind == Quick) { Quick } else { Hdmi });
                self.act(Command("screen-off"))
            }
            "switch" => {
                let Some(p) = self.hdmi.port else { return };
                self.send(crate::model::PORTS[p as usize - 1], json!({}))
            }
            _ => {}
        }
    }
    /// ◀ or ▶ on a setting. A held arrow goes faster through a long range.
    pub(super) fn hdmi_step(&mut self, c: &Cell, dir: i32) {
        let now = Instant::now();
        let (was, n, at) = self.hdmi.run;
        let run = if was == dir && at.is_some_and(|t| now - t < Duration::from_millis(220)) { n + 1 } else { 0 };
        self.hdmi.run = (dir, run, Some(now));
        match c.kind() {
            "switch" => {
                if (c.item["value"] == true) != (dir > 0) {
                    self.hdmi_set(&c.id, json!(dir > 0), true)
                }
            }
            "choice" => {
                let all = list(&c.item["choices"]);
                let at = all.iter().position(|v| v[0] == c.item["value"]).unwrap_or(0);
                let to = step(at, dir, all.len());
                if to != at {
                    // Steps through a list go out when the hand rests: every value on the way would change the picture.
                    self.hdmi_set(&c.id, all[to][0].clone(), false)
                }
            }
            _ => {
                let (Some(min), Some(max), Some(v)) = (c.item["min"].as_f64(), c.item["max"].as_f64(), c.item["value"].as_f64()) else { return };
                let own = c.item["step"].as_f64().unwrap_or(1.);
                let by = if c.id == "picture.backlight" { bright_step(get(&self.data, "settings")) as f64 } else if run >= 6 && max - min > 40. { 5. } else { own };
                let to = (v + by * f64::from(dir)).clamp(min, max).round() as i64;
                if to as f64 != v {
                    self.hdmi_set(&c.id, json!(to), false)
                }
            }
        }
    }
    /// A place on the bar of a row, from 0 to 1.
    pub(super) fn hdmi_share(&mut self, id: &str, share: f32) {
        let Some(c) = self.hdmi.cells.iter().find(|c| c.id == id).filter(|c| !c.dim) else { return };
        let (Some(min), Some(max)) = (c.item["min"].as_f64(), c.item["max"].as_f64()) else { return };
        let to = (min + (max - min) * f64::from(share)).round() as i64;
        if c.item["value"].as_f64() != Some(to as f64) {
            self.hdmi_set(&id.to_owned(), json!(to), false)
        }
    }
    /// Shows the new value at once; the TV's own answer replaces it. `now`: it goes out at once, else when the hand rests for a moment.
    pub(super) fn hdmi_set(&mut self, id: &str, value: Value, now: bool) {
        if let Some(own) = id.strip_prefix("own.") {
            let Some(key) = OWN.iter().find(|k| **k == own) else { return };
            // Its lists speak the language of the settings pages: the usual value is stored as none.
            self.act(Save(key, value));
            return self.hdmi_again();
        }
        match id {
            "act.look" => {
                let Some(p) = self.hdmi.port else { return };
                let mut all = get(&self.data, "settings")["hdmiLooks"].clone();
                if !all.is_object() {
                    all = json!({})
                }
                all[p.to_string()] = value;
                self.act(Save("hdmiLooks", all));
                return self.hdmi_again();
            }
            "act.fixed" => return self.request("address-set", "/wifi/address", Some(json!({"fixed":value}))),
            "act.dns" => return self.request("address-set", "/wifi/dns", Some(json!({"name":value}))),
            _ => {}
        }
        if self.hdmi_state()["old"] == true {
            return;
        }
        let at = self.hdmi_place();
        self.known_value(id, &value);
        let solo = get(&self.data, "settings")["hdmiShrink"] == true && self.hdmi.list.is_none() && self.hdmi.page.is_some_and(|p| PAGES[p].3);
        if solo && value.is_number() {
            self.hdmi.solo = Some((id.to_owned(), Instant::now()))
        }
        self.hdmi.lay(&self.data);
        self.tv_late.retain(|l| l.0 != id);
        let number = value.is_number();
        self.tv_late.push((id.to_owned(), value, at));
        if now {
            self.send_late()
        } else if number {
            self.tv_due.get_or_insert(Instant::now() + Duration::from_millis(150));
        } else {
            // Every step begins the rest anew: no mode on the way is seen.
            self.tv_due = Some(Instant::now() + Duration::from_millis(400))
        }
    }
    /// Pins a setting to the quick view, or takes it away; the oldest of six makes room for a seventh. A tab, a page and what stands in the
    /// quick view have a menu.
    pub(super) fn hdmi_hold(&mut self) {
        let Some(c) = self.hdmi.cell().cloned() else { return };
        if let Some(t) = &c.tab {
            return self.tab_menu(t.clone(), c.q);
        }
        if let Some(of) = self.hdmi_list() {
            return self.hdmi_edit(of, &c);
        }
        if !pinnable(&c) {
            return;
        }
        let mut pins = list(&get(&self.data, "settings")["quickPins"]).to_vec();
        if pins.iter().any(|p| *p == c.id.as_str()) {
            pins.retain(|p| *p != c.id.as_str())
        } else {
            pins.push(json!(c.id));
            if pins.len() > MOST_PINS {
                pins.remove(0);
            }
        }
        self.act(Save("quickPins", Value::Array(pins)));
        self.hdmi_again()
    }
    /// The menu of a button of the quick view, or of a page.
    fn hdmi_edit(&mut self, of: (&'static str, &'static str), c: &Cell) {
        let cfg = get(&self.data, "settings");
        let id = c.id.strip_prefix("page:").unwrap_or(&c.id);
        let mut items = vec![controls::choice("Move", "move", MoveControl)];
        if c.pin && of != SIDES {
            items.push(controls::choice("Remove from this menu", "remove", Save("quickPins", crate::customize::toggle(list(&cfg["quickPins"]).to_vec(), id))))
        } else if id != "menu" {
            // One that is open although it was taken out can come back.
            let (title, icon) = if hidden(cfg, of, id) { ("Show in this menu", "add") } else { ("Remove from this menu", "remove") };
            items.push(controls::choice(title, icon, Save("hdmiMenuHidden", hide(cfg, of, id))))
        }
        items.push(controls::choice("Edit this menu", "sliders", Show(Options(Section::Page("hdmi-edit")))));
        let [x, y] = self.hdmi.corner();
        let (p, q) = (self.hdmi.panel, c.q);
        let place = crate::gl::fitted([self.hdmi.scale, x, y], [p[0] + q[0], p[1] + q[1] + 16., q[2], q[3] - 16.]);
        self.context_menu = Some(controls::Context::new(&c.title, place, items))
    }
    /// The menu of a tab: whichever of the two a press does not do, its logos, and the way to hide it.
    pub(super) fn tab_menu(&mut self, t: Tab, q: Rect) {
        let cfg = get(&self.data, "settings");
        let at = crate::model::PORTS.iter().position(|p| *p == t.id).unwrap_or(0);
        let mut items = vec![controls::choice(&format!("Switch to {}", t.name), "open", Launch(t.id.clone()))];
        if cfg["hdmiTabPress"] == "switch" {
            items.push(controls::choice("Open its menu", "settings", PortMenu(t.port())))
        }
        items.push(controls::choice("Device and logos", "hdmi", Show(Options(Section::Page(["hdmi1", "hdmi2", "hdmi3", "hdmi4"][at])))));
        items.push(controls::choice("Hide this tab", "hidden", PortTab(at, false)));
        let place = if self.menus.last().is_some_and(|m| m.kind == Hdmi) {
            let [x, y] = self.hdmi.corner();
            crate::gl::fitted([self.hdmi.scale, x, y], [self.hdmi.panel[0] + q[0], self.hdmi.panel[1] + q[1], q[2], q[3]])
        } else {
            let [x, y, ..] = self.drawer.place();
            self.drawer.on_screen([x + q[0], y + q[1] - self.drawer.offset, q[2], q[3]])
        };
        self.context_menu = Some(controls::Context::new(&t.name, place, items))
    }
    /// The held OK does something here.
    pub(super) fn hdmi_target(&self) -> Option<&str> {
        self.hdmi.cell().filter(|c| self.hdmi.moving.is_none() && (c.tab.is_some() || pinnable(c) || self.hdmi_list().is_some())).map(|c| c.id.as_str())
    }
    /// The next page or the one before (the channel buttons).
    pub(super) fn hdmi_turn(&mut self, dir: i32) {
        let Some(p) = self.hdmi.page.filter(|_| self.hdmi.list.is_none()) else { return };
        let mut all = pages(get(&self.data, "settings"));
        if !all.contains(&p) {
            all.push(p)
        }
        let Some(at) = all.iter().position(|i| *i == p) else { return };
        let to = all[step(at, dir, all.len())];
        if to != p {
            let inside = !self.hdmi.cell().is_some_and(|c| matches!(c.what, What::Page(_)));
            self.hdmi_page(Some(to), inside)
        }
    }
}
/// Scarlet's own settings that stand on the page "This menu".
const OWN: [&str; 9] = ["hdmiMenuLayout", "hdmiMenuLook", "hdmiMenuLight", "brightStep", "hdmiShrink", "hdmiTvInfo", "quickArrow", "quickSide", "quickSize"];
/// How far one press moves the brightness, everywhere.
pub(super) fn bright_step(cfg: &Value) -> i64 {
    strv(&cfg["brightStep"]).parse().ok().filter(|n| (1..=10).contains(n)).unwrap_or(5)
}
/// A value and its word into a setting as the service describes it.
pub(super) fn put_value(item: &mut Value, value: &Value) {
    let label = match strv(&item["kind"]) {
        "switch" => json!(if *value == true { "On" } else { "Off" }),
        "choice" => list(&item["choices"]).iter().find(|c| c[0] == *value).map_or(item["label"].clone(), |c| c[1].clone()),
        _ => json!(value.to_string()),
    };
    (item["value"], item["label"]) = (value.clone(), label)
}
