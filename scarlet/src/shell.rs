#[path = "fireworks.rs"]
mod fireworks;
#[path = "banners.rs"]
mod banners;
#[path = "bug.rs"]
mod bug;
#[path = "intro.rs"]
mod intro;
#[path = "panel.rs"]
mod panel;
#[path = "pc.rs"]
pub(crate) mod pc;
#[path = "player.rs"]
mod player;
#[path = "remote.rs"]
pub(crate) mod remote;
#[path = "magic.rs"]
mod magic;
#[path = "privacy.rs"]
pub(crate) mod privacy;
#[path = "dialog.rs"]
pub(crate) mod dialog;
#[path = "profiles.rs"]
pub(crate) mod profiles;
#[path = "typing.rs"]
mod typing;
#[path = "timer.rs"]
mod timer;
#[path = "tv_settings.rs"]
pub(crate) mod tv_settings;
#[path = "places.rs"]
mod places;
#[path = "system.rs"]
pub(crate) mod system;
pub(crate) use system::last_cleaned;
use crate::customize::{self, Section};
#[path = "catalog_settings.rs"]
pub(crate) mod catalog_settings;
#[path = "shelves.rs"]
pub(crate) mod shelves;
#[path = "clock.rs"]
mod clock;
#[path = "controls.rs"]
mod controls;
#[path = "drawer.rs"]
mod drawer;
#[path = "hdmi.rs"]
pub(crate) mod hdmi;
#[path = "signal.rs"]
pub(crate) mod signal;
#[path = "render.rs"]
mod render;
#[path = "search.rs"]
pub(crate) mod search;
use crate::{
    gl::{Gpu, Rect, INK, SOFT, SUB, WHITE},
    model::*,
    service::{Reply, Service},
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    time::{Duration, Instant, SystemTime},
};
use Action::*;
use Page::*;
use Panel::*;
#[derive(Clone, Copy, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Back,
    Quick,
    Green,
    Inputs,
    Settings,
    Full,
    Digit(u8),
    PageUp,
    PageDown,
    Play,
    Pause,
    Toggle,
    Stop,
    Rewind,
    Forward,
    Next,
    Previous,
    Info,
    Captions,
    Audio,
}
#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Body(usize, usize),
    Category(usize),
    Option(usize, usize),
    Context(usize),
    RecentTile(usize, u8),
    Gallery(usize),
    Control(usize),
    /// The season above the episodes.
    Season,
    /// The last column of the settings: a choice in it, or the card itself.
    Detail(usize),
    /// The surface of a popup, panel or dialog, between its controls.
    Card,
    /// The way back in a panel that belongs to Quick Settings.
    Arrow,
}
struct Menu {
    kind: Panel,
    groups: Vec<Row>,
    group: usize,
    /// Settings: the pages opened from the category, the last one on screen.
    sub: Vec<Row>,
    /// A panel opened from a settings page stands beside its row: its right edge and top.
    beside: Option<(f32, f32)>,
    /// How tall Quick Settings under it is: the page covers it.
    over: f32,
    side: bool,
    /// The category under the pointer, which a press opens.
    hover: Option<usize>,
    /// It shows the way back at its top left, and that has the focus. The row that was lit keeps its place meanwhile.
    back: bool,
    arrow: bool,
    reordering: bool,
    scroll: f32,
    opened: Instant,
    /// Its first frame is on screen.
    shown: bool,
    /// When a settings category or page last changed.
    turned: Instant,
    /// How much of the details column shows (Blue Crimson's settings): it makes room for the panel that opens.
    pane: f32,
    /// A list of choices opened from those settings takes the place of that column.
    inside: bool,
    /// Recently opened as a list: what it held, and the rows that still move up after one closed.
    seen: Vec<String>,
    shift: (usize, f32),
    /// The most apps it held since it opened, and the input Manage inputs was reached from.
    most: usize,
    was: usize,
    wrapped: Wrapped,
    /// What a title page says about its title, worked out when that changes and not for every frame.
    words: Option<render::catalog::Words>,
}
/// The title and explanation as lines, measured once after the menu's content changes.
#[derive(Default)]
struct Wrapped {
    ready: bool,
    group: usize,
    title: Vec<String>,
    help: Vec<String>,
}
fn home_glass_anywhere(cfg: &Value) -> bool {
    !strv(&cfg["settingsGlass"]).is_empty()
}
/// How long a panel, dialog or popup takes to open and to close (Aurora: 0.16 s and 0.14 s).
const ENTER: f32 = 0.16;
const LEAVE: f32 = 0.14;
fn entered(since: Instant) -> f32 {
    let t = (since.elapsed().as_secs_f32() / ENTER).min(1.);
    1. - (1. - t).powi(3)
}
/// The tabs and tools of a catalog header, without the chips after them.
fn header_end(row: &Row) -> usize {
    row.items
        .iter()
        .position(|t| matches!(t.action, Channel(_)))
        .unwrap_or(row.items.len())
}
/// The tab of the page that is open.
fn tab_on(row: &Row) -> usize {
    row.items.iter().position(|t| t.checked).unwrap_or(usize::from(crate::model::arrow(row)))
}
impl Menu {
    fn new(data: &Data, kind: Panel) -> Self {
        Self {
            kind,
            groups: panels(data, kind),
            group: 0,
            sub: vec![],
            beside: None,
            over: 0.,
            side: matches!(kind, Launcher | Television),
            hover: None,
            back: false,
            arrow: false,
            reordering: false,
            scroll: 0.,
            opened: Instant::now(),
            shown: false,
            turned: Instant::now() - Duration::from_secs(1),
            pane: 1.,
            inside: false,
            seen: vec![],
            shift: (0, 0.),
            most: 0,
            was: 0,
            wrapped: Wrapped::default(),
            words: None,
        }
    }
    fn wrap(&mut self, g: &mut Gpu, data: &Data) {
        if self.wrapped.ready && self.wrapped.group == self.group {
            return;
        }
        if matches!(self.kind, Launcher | Television) {
            let summary = strv(&crate::settings::spec()[crate::settings::group(self.kind)][self.groups[self.group].key][2]);
            self.wrapped = Wrapped {
                ready: true,
                group: self.group,
                title: vec![],
                help: render::preferences::wrap(g, summary, 24, 402.),
            };
            return;
        }
        let width = if self.inside {
            516.
        } else if dialog::is(self.kind) {
            572.
        } else if matches!(self.kind, Options(Section::Bind(_) | Section::BindTo(..))) {
            632.
        } else if matches!(self.kind, Options(Section::Privacy(_))) {
            634.
        } else if self.kind == Options(Section::PcEpisodes) {
            514.
        } else if self.back {
            // The way back stands before the title, and Wi-Fi's and Bluetooth's switch after it.
            if matches!(self.kind, Options(Section::Wifi | Section::Bluetooth | Section::Cast(_))) { 254. } else { 334. }
        } else {
            394.
        };
        self.wrapped = Wrapped {
            ready: true,
            group: self.group,
            title: render::preferences::wrap(g, &self.groups[0].title, 24, width),
            help: render::preferences::wrap(g, &dialog::detail(data, self.kind), 18, width),
        }
    }
    fn current(&self) -> &Row {
        self.sub.last().unwrap_or(&self.groups[self.group])
    }
    fn page_mut(&mut self) -> &mut Row {
        match self.sub.last_mut() {
            Some(row) => row,
            None => &mut self.groups[self.group],
        }
    }
    /// Another category: its own page from the top, and no page that was open in the one before.
    fn turn_to(&mut self, group: usize) {
        self.hover = None;
        if group != self.group {
            self.group = group;
            self.sub.clear();
            self.scroll = 0.
        }
    }
    /// The page this one was opened from.
    fn parent(&self) -> Option<&str> {
        let n = self.sub.len();
        (n > 0).then(|| if n > 1 { &self.sub[n - 2].title } else { &self.groups[self.group].title }.as_str())
    }
    fn refresh(&mut self, d: &Data) {
        // The keys never change while the keyboard is open, and Caps is kept in them.
        if self.reordering || self.kind == Keyboard {
            return;
        }
        self.wrapped.ready = false;
        self.words = None;
        self.hover = None;
        let mut fresh = panels(d, self.kind);
        if matches!(self.kind, Launcher | Television) {
            // The focus stays on its row, also when others come or go.
            let keep = |r: &mut Row, old: &Row| {
                r.restore(old);
                if let Some(t) = old.selected() {
                    let same = |n: &Tile| if t.id.is_empty() { n.title == t.title } else { n.id == t.id };
                    if let Some(pos) = r.items.iter().position(same) {
                        r.at = pos;
                    }
                }
            };
            let here = self.groups[self.group].key;
            self.group = fresh.iter().position(|r| r.key == here).unwrap_or(0);
            for r in &mut fresh {
                if let Some(old) = self.groups.iter().find(|o| o.key == r.key) {
                    keep(r, old)
                }
            }
            self.groups = fresh;
            for old in &mut self.sub {
                let mut r = crate::settings::sub(d, old.key);
                keep(&mut r, old);
                *old = r
            }
            return;
        }
        for (n, old) in fresh.iter_mut().zip(&self.groups) {
            n.restore(old);
            // Bluetooth devices change places while the list is open: focus stays on the device, never on its place.
            if let Some(t) = old.selected().filter(|_| old.items.len() > 1 + usize::from(old.items[0].toggle)) {
                // The same for inputs, which go to the end as they turn off, and for networks, which stand by their strength.
                let same = |x: &Tile| match (&x.action, &t.action) {
                    (Device(a), Device(b)) => a["address"] == b["address"],
                    (Launch(a), Launch(b)) => a == b,
                    (Show(a), Show(b)) => a == b,
                    (Visibility(a, _), Visibility(b, _)) => a == b,
                    (Network(a), Network(b)) => a["ssid"] == b["ssid"] && a["band"] == b["band"],
                    _ => false,
                };
                n.at = n.items.iter().position(same).unwrap_or(n.at)
            }
        }
        self.groups = fresh;
        self.group = self.group.min(self.groups.len() - 1);
    }
}
/// An answer that is no table where one is due counts as an empty one: writing into it would end Scarlet.
fn plausible(key: &str, v: Value) -> Value {
    let table = matches!(key, "inputs" | "settings" | "apps" | "picture" | "wifi" | "networks" | "status" | "signal" | "volume" | "sleep" | "features" | "bluetooth" | "home" | "walls" | "config" | "update" | "privacy" | "remote" | "tvset" | "tvset-write" | "address" | "tvinfo" | "recent" | "pixel" | "bugs")
        || ["hdmi:", "list-", "detail-", "connection-", "panel"].iter().any(|p| key.starts_with(p));
    if v.is_object() || v.is_null() || v.is_array() && !table { v } else { Value::Null }
}
fn step(i: usize, inc: i32, len: usize) -> usize {
    i.saturating_add_signed(inc as isize)
        .min(len.saturating_sub(1))
}
fn cycle<T: PartialEq + Clone>(values: &[T], current: &T, dir: i32) -> Option<T> {
    if values.is_empty() {
        return None;
    }
    let at = values.iter().position(|v| v == current).unwrap_or(0) as i32;
    Some(values[(at + dir).rem_euclid(values.len() as i32) as usize].clone())
}
// Frame-time exponential smoothing retains the current position on direction changes.
fn ease(pos: &mut f32, target: f32, dt: f32) -> bool {
    let delta = target - *pos;
    if delta.abs() < 0.35 {
        *pos = target;
        return false;
    }
    *pos += delta * (1. - (-dt * 22.).exp());
    true
}
/// Aurora's scroll spring (app/catalog/motion.js): keeps its speed on repeated presses, drops it on a change of direction,
/// and never overshoots.
/// The pointer leads: pages follow it slowly and only as far as they must.
static GENTLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn gentle() -> bool {
    GENTLE.load(std::sync::atomic::Ordering::Relaxed)
}
/// Where a shelf goes. With the arrows the title under focus comes to the middle (`goal`). Under the pointer a title that shows whole stays
/// where it is, and one at the edge comes in with a little of the next.
fn aim(r: &Row, on: bool, goal: f32, left: f32, w: f32, room: f32) -> f32 {
    // A shelf without the focus stays too, or all that the pointer had moved would jump at the first arrow.
    if on && !gentle() {
        return goal
    }
    const EDGE: f32 = 60.;
    r.target.max(left + w + EDGE - room).min((left - EDGE).max(0.))
}
fn glide(pos: &mut f32, speed: &mut f32, to: f32, dt: f32) -> bool {
    let d = *pos - to;
    if d * *speed > 0. {
        *speed = 0.
    }
    let w: f32 = if gentle() { 15. } else { 40. };
    let c = *speed + w * d;
    let k = (-w * dt).exp();
    let next = to + (d + c * dt) * k;
    *speed = (*speed - w * c * dt) * k;
    if (next - to).abs() < 0.55 || (next - to) * d <= 0. {
        *pos = to;
        *speed = 0.;
        return false;
    }
    *pos = next;
    true
}
const HOLD: Duration = Duration::from_millis(550);
/// Said for what the service has to open, while it is still starting.
const SOON: &str = "Opens in a moment…";
/// Said for a change, which nobody makes then.
const STARTING: &str = "The TV is still starting. Try again in a moment";
/// A catalog older than this is read again when its page opens.
const STALE: Duration = Duration::from_secs(3 * 3600);
/// Whether an answer can change what a panel shows: the episodes of a long season are not built again for the volume.
fn concerns(kind: Panel, key: &str) -> bool {
    use Section::*;
    if key == "settings" {
        return true;
    }
    match kind {
        Episodes => key == "detail",
        Recent => matches!(key, "recent" | "apps" | "inputs"),
        Inputs | ManageInputs => key == "inputs",
        // Quick Settings has refresh_drawer, the menu of an input hdmi_again; what is typed or read here comes from nowhere else.
        Quick | Hdmi | Keyboard | Article => false,
        Options(Providers) => key == "tv",
        Options(Remote | Bind(_) | BindTo(..)) => key == "remote",
        Options(Bluetooth) => matches!(key, "bluetooth" | "settings"),
        Options(Wifi) => matches!(key, "wifi" | "networks"),
        Options(Cast(_)) => matches!(key, "features" | "connection"),
        Options(AddApp | AddQuick | Hidden) => key == "apps",
        Options(Picture) => key == "picture",
        Options(Volume) => key == "volume",
        Options(Sleep) => key == "sleep",
        Options(TvPick | TvBar) => key == "tvset",
        Options(Privacy(_)) => key == "privacy",
        Options(PcEpisodes | Seasons | Rate(_) | Feed(_) | Filters | FilterValues(_) | Profiles | PersonPicture(_) | PersonDelete(_) | Ask(_)) => false,
        // The settings show a little of almost everything, but nothing of these.
        Launcher | Television | Options(Page(_) | Pick(_)) => !matches!(
            key,
            "detail" | "tv" | "anime" | "recent" | "status" | "picture" | "volume" | "sleep" | "bluetooth" | "wifi" | "networks" | "remote" | "bugs"
        ),
    }
}
/// The checks from before 2026-12-26 count the questions a film brings with it.
#[cfg(feature = "diagnostics")]
pub(crate) static TELL_VIDEO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct HomePress {
    start: Instant,
    pointer: bool,
    id: String,
    input: bool,
    /// Where the pointer was at a click.
    from: Option<(f32, f32)>,
}
pub struct Shell {
    player: player::Player,
    magic: magic::Magic,
    panel: Option<panel::Window>,
    /// The last position in a title, until the service has it (player.rs).
    unsaved: Option<player::Unsaved>,
    caption_keep: Option<String>,
    asked: bool,
    /// A stream that broke: when, the episode, where it was and its source (player.rs recover).
    broken: Option<(Instant, Value, u64, Value)>,
    pc: pc::State,
    places: Vec<places::Place>,
    intro: intro::Intro,
    held: Option<HomePress>,
    /// OK came as a click for what is lit, and is still down.
    ok_down: Option<Instant>,
    context_menu: Option<controls::Context>,
    context_out: Option<(controls::Context, Instant)>,
    page_at: Instant,
    page_shown: bool,
    leaving: Option<(Menu, Instant)>,
    /// Hit areas of layers that cannot be pressed (under or on their way out).
    idle_hits: Vec<(Rect, Focus)>,
    moving_dock: bool,
    drawer: drawer::Drawer,
    drawer_dress: Option<(bool, bool, crate::tints::Look, [f32; 4])>,
    queued_picture: Option<Value>,
    queued_rotation: Option<Value>,
    rotation_before: Option<Value>,
    queued_dock: Option<Value>,
    wall_control: Option<usize>,
    wall_poll: Option<Instant>,
    recent_lane: u8,
    inputs_poll: Option<Instant>,
    /// When the question about LG's own settings last came by itself.
    lg_asked: Option<Instant>,
    /// Switches of AirPlay and the like that wait for the one under way.
    next_features: Vec<(String, bool)>,
    scroll_goal: f32,
    last_dock: Option<String>,
    /// The input that was open on Home when it was left.
    last_port: usize,
    /// How Icon inputs' inputs stand now, and those that are on their way out.
    port_stand: Option<render::still::Stand>,
    ports_out: Option<(Row, Instant)>,
    /// The glass shows the page under the settings, not the wallpaper.
    page_glass: bool,
    serial: u64,
    featured_at: Instant,
    /// When the large title last changed by itself, and which one stood there before.
    turned: Option<(Instant, u64)>,
    /// The last watched title whose text was asked for.
    hero_asked: (String, Instant),
    /// The next answer of the Anime page looks for header pictures again.
    headers_again: bool,
    /// The pointer moves the page, until an arrow does; and where the page was going then.
    led: bool,
    /// An input on Home has the focus because the pointer was over it; and the pointer has left the inputs since, so none is lit.
    port_led: bool,
    port_off: bool,
    /// The pointer is on the season above the episodes.
    chip: bool,
    goal_seen: (f32, usize, f32),
    /// When to ask again how far an update is.
    update_at: Option<Instant>,
    update_known: Option<Instant>,
    /// Whose settings open next: a submenu's instead of the launcher's.
    submenu: Option<&'static str>,
    /// The pointer is to be shown, or put away.
    pub pointer_turn: Option<bool>,
    play_featured: Option<u64>,
    browse_id: u64,
    next_grid: Option<Value>,
    svc: Service,
    data: Data,
    wait: HashSet<String>,
    /// Those of `wait` that change something.
    writes: HashSet<String>,
    /// Reads that a change went out behind: their answer is older than what is on screen.
    outdated: HashSet<String>,
    /// Answers that came while the page was out of sight.
    aside_replies: VecDeque<Reply>,
    /// When TV and Anime were last read. The time of day: it goes on while the TV sleeps.
    catalog_at: HashMap<String, SystemTime>,
    pictures: HashSet<String>,
    pub drain_replies: bool,
    failed: HashMap<String, Instant>,
    wall: String,
    loaded: String,
    /// When the picture of the screen arrived under an open panel.
    glass_at: Option<Instant>,
    rows: Vec<Row>,
    page: Page,
    at: usize,
    vertical: f32,
    episode_scroll: f32,
    episode_speed: f32,
    vertical_speed: f32,
    /// Where each row of the page starts.
    tops: Vec<f32>,
    hero: render::catalog::Hero,
    /// The title page has its own, so a title never opens under another title's picture.
    title_hero: render::catalog::Hero,
    title_history: Vec<(Value, Value, usize, usize, f32)>,
    menus: Vec<Menu>,
    slide: f32,
    closing: bool,
    pointer_rest: Option<(Instant, Option<(f32, f32)>)>,
    hits: Vec<(Rect, Focus)>,
    notice: Option<(String, Instant)>,
    clock: clock::Clock,
    last_minute: Option<i64>,
    weather: clock::Weather,
    sky: Option<fireworks::Sky>,
    dawn: Option<Instant>,
    /// How far the rows of Home have stepped back from the deck or the cards (100: gone).
    aside: f32,
    clock_aside: f32,
    /// The dynamic header.
    bar: render::bar::Bar,
    wheel: timer::Wheel,
    volume_due: Option<Instant>,
    /// The menu of an input; and whether it is open under something else.
    hdmi: hdmi::State,
    hdmi_over: bool,
    /// When to ask for the signal again after a refusal.
    signal_at: Option<Instant>,
    /// TV settings: values that wait until the hand rests, when they go out, and changes behind the one under way.
    tv_late: Vec<tv_settings::Change>,
    tv_due: Option<Instant>,
    tv_waiting: Vec<tv_settings::Change>,
    preview_speed: Option<&'static str>,
    queued_settings: Option<Value>,
    saving_settings: bool,
    reconnect: Option<Instant>,
    banners: banners::Banners,
    /// The service has answered since this start; before that Home shows what it said last time (first.rs).
    answered: bool,
    /// Chosen before the service was there: opens as soon as it is.
    first_launch: Option<Value>,
    /// The HDMI states as the TV told them, null before it did, and when that was.
    /// Stillwater: the row the header was reached from.
    home_row: usize,
    ports: Value,
    ports_at: Option<Instant>,
    keep_at: Option<Instant>,
    kept: (String, Option<Instant>),
    start: Instant,
    frames: bug::Frames,
    /// The pointer has left what was lit, and nothing is lit until it is over something again, or a key brings the light back (pointerLeaves).
    unlit: bool,
    /// When a held OK last did something, and how many menus were open before.
    hold_did: Option<(Instant, usize)>,
    /// The service knows that a video is open, or that none is.
    video_told: bool,
    /// The last presses, for a recorded bug (bug.rs).
    trail: VecDeque<(Instant, String)>,
    #[cfg(feature = "frame-meter")]
    stand_in: bool,
}
#[cfg(feature = "frame-meter")]
const METERED: [Page; 6] = [Home, Tv, Anime, Pc, Home, Tv];
impl Shell {
    pub fn new(panel: bool) -> Self {
        let mut s = Self::with_data(Service::start(), Data::new());
        if panel {
            s.open_panel()
        } else {
            s.recall_wind();
            s.recall(crate::first::recall(&crate::first::folder()));
            s.svc.follow_ports();
            s.svc.follow_buttons();
            s.resume();
        }
        s
    }
    /// Home as it was, until the service answers.
    fn recall(&mut self, last: Vec<(String, Value)>) {
        if last.is_empty() {
            return;
        }
        for (k, v) in last {
            if k == "wallpaper" {
                self.wall = strv(&v["url"]).to_owned()
            }
            self.data.insert(k, v);
        }
        crate::model::dress(&mut self.data);
        self.intro.configure(get(&self.data, "settings")["intro"] == true);
        self.update_clock(true);
        self.rebuild()
    }
    /// My list and what was watched have changed: the shelves and an open title page show it, the focus stays on its episode.
    pub(super) fn list_follows(&mut self) {
        if !self.data.contains_key("browse") || get(&self.data, "browse")["section"] == "Library" {
            self.rebuild()
        }
        for m in self.menus.iter_mut().filter(|m| m.kind == Episodes) {
            let old = m.current().selected().map(|t| t.action.clone());
            m.refresh(&self.data);
            let at = m.current().items.iter().position(|t| Some(&t.action) == old.as_ref()).unwrap_or(0);
            m.groups[m.group].at = at
        }
    }
    /// The TV told what its inputs do. Whether Home or an open menu changes.
    fn take_ports(&mut self, ports: Value, at: Instant) -> bool {
        let renamed = self.ports.as_object().is_some_and(|old| old.iter().any(|(id, v)| ports[id]["label"] != v["label"] || ports[id]["who"] != v["who"]));
        (self.ports, self.ports_at) = (ports, Some(at));
        if renamed {
            self.request("inputs", "/inputs", None)
        }
        let changed = self.data.get_mut("inputs").is_some_and(|v| crate::ports::merge(v, &self.ports));
        if changed {
            if self.page == Home {
                self.rebuild()
            }
            for menu in self.menus.iter_mut().filter(|m| concerns(m.kind, "inputs")) {
                menu.refresh(&self.data)
            }
            // A tab comes, goes, or has another dot.
            self.refresh_drawer();
            self.hdmi_again();
        }
        changed
    }
    /// Until the next try to reach the service: short while it starts together with the TV.
    fn pause(&self) -> Duration {
        Duration::from_millis(if self.answered { 2000 } else { 700 })
    }
    /// Home for the next start, a while after it changed and not more often than every five minutes.
    fn keep_home(&mut self) {
        self.keep_at = None;
        let (apps, inputs) = (get(&self.data, "apps"), get(&self.data, "inputs"));
        let dock = list(&apps["dock"]);
        let icons = list(&apps["apps"])
            .iter()
            .filter(|a| dock.contains(&a["id"]))
            .map(|a| &a["icon"])
            .chain(list(&inputs["inputs"]).iter().map(|v| &v["tvIcon"]))
            .chain(["ps5", "pc", "streamer"].iter().map(|k| &inputs["logos"][*k]))
            .map(|v| strv(v).to_owned());
        let pictures = crate::first::pictures(icons, &self.wall);
        let Some(page) = crate::first::page(&self.data, &pictures).filter(|p| *p != self.kept.0) else { return };
        self.kept = (page.clone(), Some(Instant::now()));
        std::thread::spawn(move || {
            if let Err(e) = crate::first::keep(&crate::first::folder(), &page, &pictures) {
                eprintln!("Home for the next start was not kept: {e}")
            }
        });
    }
    fn with_data(svc: Service, data: Data) -> Self {
        let now = Instant::now();
        Self {
            #[cfg(feature = "frame-meter")]
            stand_in: false,
            player: player::Player::default(),
            magic: Default::default(),
            panel: None,
            unsaved: None,
            caption_keep: None,
            asked: false,
            broken: None,
            pc: pc::State::default(),
            places: vec![],
            intro: intro::Intro::Waiting,
            serial: 0,
            featured_at: now,
            turned: None,
            hero_asked: (String::new(), now),
            headers_again: false,
            submenu: None,
            update_at: None,
            update_known: None,
            led: false,
            port_led: false,
            port_off: false,
            chip: false,
            goal_seen: (0., 0, 0.),
            pointer_turn: None,
            play_featured: None,
            browse_id: 0,
            next_grid: None,
            svc,
            rows: rows(&data, Home),
            data,
            wait: HashSet::new(),
            writes: HashSet::new(),
            outdated: HashSet::new(),
            aside_replies: VecDeque::new(),
            catalog_at: HashMap::new(),
            pictures: HashSet::new(),
            drain_replies: false,
            failed: HashMap::new(),
            wall: String::new(),
            loaded: String::new(),
            glass_at: None,
            page: Home,
            at: 1,
            vertical: 0.,
            episode_scroll: 0.,
            episode_speed: 0.,
            vertical_speed: 0.,
            tops: vec![],
            hero: Default::default(),
            title_hero: Default::default(),
            title_history: Vec::new(),
            menus: vec![],
            slide: 0.,
            closing: false,
            pointer_rest: None,
            hits: Vec::with_capacity(60),
            notice: None,
            clock: clock::Clock::default(),
            last_minute: None,
            weather: clock::Weather::default(),
            sky: None,
            dawn: None,
            aside: 0.,
            clock_aside: 0.,
            bar: Default::default(),
            wheel: timer::Wheel::default(),
            volume_due: None,
            hdmi: Default::default(),
            hdmi_over: false,
            signal_at: None,
            tv_late: vec![],
            tv_due: None,
            tv_waiting: vec![],
            preview_speed: None,
            queued_settings: None,
            saving_settings: false,
            reconnect: None,
            banners: Default::default(),
            answered: false,
            first_launch: None,
            home_row: 0,
            ports: Value::Null,
            ports_at: None,
            keep_at: None,
            kept: (String::new(), None),
            start: now,
            frames: Default::default(),
            unlit: false,
            hold_did: None,
            video_told: false,
            trail: VecDeque::new(),
            held: None,
            ok_down: None,
            context_menu: None,
            context_out: None,
            page_at: now,
            page_shown: false,
            leaving: None,
            idle_hits: vec![],
            moving_dock: false,
            drawer: drawer::Drawer::default(),
            drawer_dress: None,
            queued_picture: None,
            queued_rotation: None,
            rotation_before: None,
            queued_dock: None,
            wall_control: None,
            wall_poll: None,
            recent_lane: 0,
            inputs_poll: None,
            lg_asked: None,
            next_features: Vec::new(),
            scroll_goal: 0.,
            last_dock: None,
            last_port: 0,
            port_stand: None,
            ports_out: None,
            page_glass: false,
        }
    }
    /// Reads or changes My list of the page. False when a change did not go out.
    fn sync_list(&mut self, edit: Option<Value>) -> bool {
        if !self.page.catalog() {
            return false;
        }
        let kind = self.page.kind();
        let key = format!("list-{kind}");
        if edit.is_some() && self.writes.contains(&key) {
            self.say("Updating My list…");
            return false;
        }
        self.request(&key, &format!("/catalog-list/{kind}"), edit);
        self.wait.contains(&key)
    }
    /// My list of the page and, for the search in TV, the titles seen before.
    fn read_saved(&mut self) {
        self.sync_list(None);
        if self.page == Tv {
            if !self.wait.contains("saved-index") {
                self.data.remove("index-delta");
            }
            self.request("saved-index", "/catalog-index/tv", None)
        }
    }
    /// Takes a title out of Continue watching and Recently watched, with its place.
    fn forget_title(&mut self, id: &str) {
        let saved = get(&self.data, &format!("list-{}", self.page.kind()));
        if let Some(entry) = list(&saved["recent"]).iter().find(|v| v["key"] == id || v["anime_id"] == id) {
            let mut body = json!({"revision":saved["revision"],"removeRecent":id});
            for k in ["n", "season", "time"] {
                if !entry[k].is_null() {
                    body[k] = entry[k].clone()
                }
            }
            self.sync_list(Some(body));
        }
    }
    fn toggle_list(&mut self, selected: Value, season: Value) {
        let saved = get(&self.data, &format!("list-{}", self.page.kind()));
        if selected["catalog"] != self.page.kind() {
            return;
        }
        if saved["ready"] != true {
            self.sync_list(None);
            return self.refused("My list is not ready yet. Try again in a moment");
        }
        let id = &selected["initialId"];
        let field = if self.page == Tv { "key" } else { "anime_id" };
        let add = !list(&saved["items"]).iter().any(|v| v[field] == *id);
        let mut item = json!({(field):id,"title":{"english":selected["title"]},"format":selected["format"],"season_year":selected["year"],"anime":selected["anime"]});
        if self.page == Tv {
            item["season"] = if season.is_u64() { season } else { selected["season"].clone() };
            item["cover"] = selected["cover"].clone();
            item["banner"] = selected["banner"].clone()
        } else {
            item["cover_image"] = json!({"large":selected["cover"]});
            item["banner_image"] = selected["banner"].clone()
        }
        self.sync_list(Some(
            json!({"revision":saved["revision"],"add":add,"item":item}),
        ));
    }
    pub fn resume(&mut self) {
        if self.panel_mode() {
            return;
        }
        if get(&self.data, "settings")["scarlet"] == true {
            self.sync_list(None);
        }
        self.renew_catalog();
        self.renew_episodes();
        for (k, u) in [
            ("settings", "/settings"),
            ("home", "/home"),
            ("config", "/config"),
            ("wallpaper", "/wallpaper"),
            ("apps", "/apps?home=1"),
            ("inputs", "/inputs"),
        ] {
            self.request(k, u, None)
        }
        if self.menus.first().is_some_and(|m| m.kind == Quick) {
            self.request("pixel", "/pixel-cleaning", None);
        }
        if !self.menus.is_empty() {
            self.controls()
        }
    }
    fn say(&mut self, t: &str) {
        // Said while another one stands: it goes on from the strength that one has, instead of fading in again.
        let shown = self.notice.as_ref().map_or(0., |(_, end)| {
            let left = end.saturating_duration_since(Instant::now()).as_secs_f32();
            ((3. - left) / 0.25).min(left / 0.25).clamp(0., 1.)
        });
        self.notice = Some((t.into(), Instant::now() + Duration::from_secs_f32(3. - 0.25 * shown)))
    }
    /// A change that was not made: why, and while the service is still starting that is the reason.
    fn refused(&mut self, why: &str) {
        self.say(if self.starting() { STARTING } else { why })
    }
    fn request(&mut self, k: &str, u: &str, b: Option<Value>) {
        if b.is_none() && self.wait.contains(k) {
            return;
        }
        if k == "launch" && self.wait.contains(k) {
            // webOS opens one at a time, for up to 5 s: a press meanwhile is not lost without a word.
            return self.say("The TV is still opening the last one");
        }
        let writing = b.is_some() || u.starts_with("/cmd/");
        if self.svc.request(k, u, b) {
            if let Some(panel) = &mut self.panel {
                if writing {
                    panel.writes.insert(k.to_owned());
                }
            }
            // A change does not wait for a read of the same thing: both go down one lane, and only the later answer counts.
            if !self.wait.insert(k.into()) && writing && !self.writes.contains(k) {
                self.outdated.insert(k.into());
            }
            if writing {
                self.writes.insert(k.into());
            }
        } else {
            self.say("Please try again")
        }
    }
    /// Takes note of an answer. None: it is older than a change under way. Otherwise whether it answers a change.
    fn answered(&mut self, k: &str) -> Option<bool> {
        if self.outdated.remove(k) {
            return None;
        }
        self.wait.remove(k);
        if let Some(p) = &mut self.panel {
            p.writes.remove(k);
        }
        Some(self.writes.remove(k))
    }
    fn controls(&mut self) {
        for k in ["picture", "volume", "sleep"] {
            self.request(k, &format!("/{k}"), None)
        }
    }
    fn send(&mut self, id: &str, v: Value) {
        let launch = json!({"id":id,"params":&v});
        if self.starting() {
            // The TV's own apps and inputs open without the service. The pages and players of Aurora wait for it.
            let own = id.starts_with("menu:") || id.starts_with("com.aurora.") || v.as_object().is_none_or(|v| !v.is_empty());
            self.first_launch = Some(launch.clone());
            // Said for both: while the TV is starting it takes seconds to open one of its own.
            self.say(SOON);
            if own {
                return;
            }
            return self.request("launch", crate::service::DIRECT, Some(launch))
        }
        if self.wait.contains("launch") && self.first_launch.is_some() {
            // webOS is still busy with the one before. When that one does not open, this one does.
            self.first_launch = Some(launch);
            return self.say(SOON)
        }
        self.request("launch", "/launch", Some(launch))
    }
    /// An episode whose server only plays in a page of its own: Scarlet's web player (scarlet/player). It comes back here.
    fn web_player(&mut self, route: Value) {
        let mut params = json!({});
        for k in ["catalog", "initialId", "episode", "season"] {
            if !route[k].is_null() {
                params[k] = route[k].clone()
            }
        }
        self.send("com.aurora.scarlet.player", params)
    }
    /// The settings changed: what is worked out from them follows.
    fn put_settings(&mut self, v: Value) {
        self.data.insert("settings".into(), v);
        crate::model::dress(&mut self.data)
    }
    fn browse(&mut self, requested: &str) {
        if !self.page.catalog() {
            return;
        }
        let old = get(&self.data, "browse");
        if matches!(
            requested,
            "Library" | "My list" | "Recently watched" | "New releases"
        ) || requested == "Refresh" && old["section"] == "Library"
        {
            let (shelf, label) = match requested {
                "Recently watched" => ("recent", "Recently watched"),
                "New releases" => ("releases", "New releases"),
                "Refresh" => (strv(&old["shelf"]), strv(&old["summary"])),
                _ => ("items", "My list"),
            };
            self.browse_id += 1;
            self.next_grid = None;
            self.data.insert(
                "browse".into(),
                json!({"section":"Library","summary":label,"shelf":shelf}),
            );
            self.rows = rows(&self.data, self.page);
            self.at = usize::from(self.rows.len() > 2);
            self.scroll_goal = 0.;
            self.vertical = 0.;
            self.sync_list(None);
            return;
        }
        if requested == "Top" {
            return self.to_top();
        }
        let offset = old["offset"].as_u64().unwrap_or(0);
        let mut pages = if matches!(requested, "Next" | "Previous" | "Refresh") {
            list(&old["pages"]).to_vec()
        } else {
            Vec::new()
        };
        if requested == "Next" {
            pages.push(json!(offset));
        }
        let (section, offset) = match requested {
            "Next" => (
                strv(&old["section"]),
                offset + list(&old["result"]["results"]).len() as u64,
            ),
            "Previous" => (
                strv(&old["section"]),
                pages.pop().and_then(|p| p.as_u64()).unwrap_or(0),
            ),
            "Refresh" => (strv(&old["section"]), offset),
            "Apply" => (strv(&old["section"]), 0),
            _ => (requested, 0),
        };
        let kind = match (self.page, section) {
            (Tv, "Movies") => "movies",
            (Tv, "Shows") => "shows",
            (Tv, "Provider") => "provider",
            (Tv, "Anime") => "anime",
            (Anime, "Discover") | (_, "Search") => "search",
            (_, "Schedule") => "schedule",
            _ => return,
        };
        if requested != "Search"
            && requested != "Provider"
            && requested == section
            && old["section"] == section
            && old["failed"] != true
            && old["result"].is_null()
        {
            return;
        }
        if requested != "Search"
            && requested != "Provider"
            && requested == section
            && old["section"] == section
            && !old["result"].is_null()
        {
            return self.to_top();
        }
        let filters = match requested {
            "Apply" | "Search" => get(&self.data, "filter-draft").clone(),
            "Next" | "Previous" | "Refresh" => old["filters"].clone(),
            _ => json!({}),
        };
        let summary = filters
            .as_object()
            .into_iter()
            .flat_map(|obj| obj.values())
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("  ·  ");
        let mut state = json!({"catalog":self.page.kind(),"section":section,"offset":offset,"pages":pages,"filters":filters,"summary":summary});
        let mut query = filters;
        if section == "Provider" {
            let p = get(&self.data, "provider");
            query["provider"] = p["key"].clone();
            state["label"] = p["name"].clone();
        }
        if self.page == Anime && std::mem::take(&mut self.headers_again) {
            query["headers"] = json!(true)
        }
        query["kind"] = json!(kind);
        query["offset"] = json!(offset);
        query["host"] = catalog_prefs(&self.data, self.page)["host"].clone();
        query["api"] = json!(catalog_prefs(&self.data, self.page)["api"] != false);
        if self.starting() {
            // Nobody answers yet: load() asks as soon as the service is there.
            self.next_grid = None;
            self.data.insert("browse".into(), state);
            self.rows = rows(&self.data, self.page);
            (self.at, self.vertical, self.scroll_goal) = (0, 0., 0.);
            return;
        }
        self.browse_id += 1;
        self.svc.cancel_browse();
        // Keep only the latest destination behind the active read. A long provider
        // timeout must not fill the service queue with abandoned sections.
        if self.page == Tv && section == "Schedule" {
            if self.wait.contains("list-tv") {
                state["waiting"] = json!(true);
                self.next_grid = None;
            } else {
                state["queue"] = search::schedule(&self.data);
                state["dated"] = json!([]);
                self.next_grid = search::next_schedule(&mut state, None);
            }
        } else if self.page == Tv && section == "Search" {
            state["result"] = search::local_results(&self.data, &state["filters"], offset);
            self.next_grid = None;
        } else {
            self.next_grid = Some(query);
        }
        self.data.insert("browse".into(), state);
        self.request_grid();
        self.rows = rows(&self.data, self.page);
        self.at = usize::from(self.rows.len() > 1);
        self.vertical = 0.;
        self.scroll_goal = 0.;
    }
    /// The header of PC, TV and Anime has no arrow: their own Home, pressed while it is on, goes back to the launcher.
    fn leads_home(&self) -> bool {
        !crate::model::arrow_on(get(&self.data, "settings")) && !self.panel_mode() && (self.page.catalog() || crate::model::subpage(get(&self.data, "settings"), self.page))
    }
    /// The first row of the page, for its own tab pressed again.
    fn to_top(&mut self) {
        self.at = usize::from(self.rows.len() > 1);
        if let Some(r) = self.rows.get_mut(self.at) {
            r.at = 0
        }
        self.scroll_goal = 0.;
    }
    fn show_featured(&mut self, index: u64) {
        self.data.insert("featured-index".into(), json!(index));
        if let Some(mut fresh) = featured(&self.data, self.page) {
            fresh.at = self.rows[1].at.min(fresh.items.len() - 1);
            self.rows[1] = fresh;
        }
        self.hits.clear();
    }
    /// The list keeps no text of the title watched last: it is asked for once.
    fn ask_hero(&mut self) {
        let Some(Detail(item)) = self.rows.get(1).filter(|r| r.title == crate::model::LAST_WATCHED).map(|r| &r.items[0].action) else { return };
        let id = strv(&item["initialId"]);
        let known = get(&self.data, &format!("hero-{}", self.page.kind()));
        // Without an answer it is asked again after a minute. One that says nothing about the title is an answer too.
        if self.hero_asked.0 == id && self.hero_asked.1.elapsed() < Duration::from_secs(60) || !strv(&item["description"]).is_empty() || known["key"] == id || known["anime_id"] == id {
            return;
        }
        self.hero_asked = (id.into(), Instant::now());
        let (k, prefs) = (self.page.kind(), catalog_prefs(&self.data, self.page));
        let mut body = json!({"kind":"detail","id":id,"lang":if prefs["lang"]=="sub"{"sub"}else{"dub"},"host":prefs["host"],"api":prefs["api"]!=false});
        if item["season"].is_u64() {
            body["season"] = item["season"].clone()
        }
        // A full lane is no reason to say anything.
        let (key, url) = (format!("hero-{k}"), format!("/catalog/{k}"));
        if self.svc.request(&key, &url, Some(body)) {
            self.wait.insert(key);
        }
    }
    fn request_grid(&mut self) {
        if self.wait.iter().any(|key| key.starts_with("browse-")) {
            return;
        }
        if let Some(body) = self.next_grid.take() {
            let key = format!("browse-{}", self.browse_id);
            self.request(&key, &format!("/catalog/{}", self.page.kind()), Some(body));
            if !self.wait.contains(&key) {
                if let Some(v) = self.data.get_mut("browse") {
                    v["failed"] = json!(true);
                }
            }
        }
    }
    fn load(&mut self) {
        if self.data.contains_key("browse") {
            return self.browse("Refresh");
        }
        let k = self.page.kind();
        if self.page.catalog() {
            self.read_catalog(k)
        } else if self.page == Pc {
            self.open_pc()
        } else if self.page == Walls {
            self.request(k, "/wallpapers", None)
        } else {
            self.resume()
        }
    }
    fn read_catalog(&mut self, key: &str) {
        if !self.wait.contains(key) {
            let (k, prefs) = (self.page.kind(), catalog_prefs(&self.data, self.page));
            let headers = k == "anime" && std::mem::take(&mut self.headers_again);
            let mut body = json!({"kind":"home","host":prefs["host"],"api":prefs["api"]!=false});
            if headers {
                body["headers"] = json!(true)
            }
            self.request(key, &format!("/catalog/{k}"), Some(body));
            if self.page == Anime {
                self.read_shelves(true, headers)
            }
        }
    }
    /// The page opens again after hours: what it has stays on screen until the new titles are there.
    fn renew_catalog(&mut self) {
        let old = |at: &SystemTime| at.elapsed().is_ok_and(|t| t > STALE);
        if self.page.catalog() && self.catalog_at.get(self.page.kind()).is_some_and(old) {
            self.read_catalog(&format!("renew-{}", self.page.kind()))
        }
    }
    fn listen(&mut self) {
        let saver = self
            .sky
            .as_ref()
            .map(|s| s.token.as_str())
            .unwrap_or("ready");
        // The first question says that this Scarlet just started and shows Home already.
        let start = if std::mem::replace(&mut self.asked, true) { "" } else { "&start=1" };
        self.request(
            "keys",
            &format!("/scarlet/keys?saver={saver}&recents=1{start}&page={}{}", self.page.kind(), if self.player.active() { "&video=1" } else { "" }),
            None,
        )
    }
    #[cfg(feature = "frame-meter")]
    pub fn sample_ready(&self, phase: usize) -> bool {
        !self.sleeping()
            && self.page == METERED[phase]
            && match phase {
                0 => true,
                4 => self.menus.last().is_some_and(|m| m.kind == Launcher),
                5 => self.menus.last().is_some_and(|m| m.kind == Episodes),
                _ => self.rows.iter().skip(1).any(|row| {
                    row.items
                        .iter()
                        .any(|t| matches!(t.action, Detail(_) | PcTitle(_) | PcSeries(..)))
                }),
            }
    }
    /// Layout, theme and font of the catalog a phase measures.
    #[cfg(feature = "frame-meter")]
    pub fn metered_look(&self, phase: usize) -> String {
        let p = METERED[phase];
        if !p.catalog() {
            let theme = strv(&get(&self.data, "settings")["theme"]);
            return format!("{theme}{}", if self.stand_in { ", stand-in posters" } else { "" });
        }
        let prefs = catalog_prefs(&self.data, p);
        ["layout", "theme", "font"].map(|k| strv(&prefs[k]).to_owned()).join(", ")
    }
    /// Opens the page a phase of the meter measures. It only looks: nothing is played and no setting changes.
    #[cfg(feature = "frame-meter")]
    pub fn measure_page(&mut self, phase: usize) -> bool {
        let p = METERED[phase];
        if p.catalog() {
            let mode = strv(&get(&self.data, "settings")[format!("{}Tab", p.kind())]);
            if !matches!(mode, "" | "integrated") {
                return false;
            }
        }
        // Without a Plex server the library is empty: the posters of the page before stand in for it.
        let posters: Vec<_> = self
            .rows
            .iter()
            .filter(|r| p == Pc && r.key.is_empty())
            .flat_map(|r| &r.items)
            .filter(|t| matches!(t.action, Detail(_)) && !t.icon.is_empty())
            .take(48)
            .enumerate()
            .map(|(i, t)| json!({"key":(i + 1).to_string(),"type":"movie","title":t.title,"year":2020,"poster":t.icon}))
            .collect();
        self.go(p);
        self.stand_in = posters.len() > 20;
        if self.stand_in {
            self.pc.cancel();
            self.data.insert("pc-sections".into(), json!([{"key":"1","title":"Stand-in"},{"key":"2","title":"Series"}]));
            self.data.insert("pc-library".into(), json!("1"));
            self.data.insert("pc-items".into(), json!(posters));
            self.rebuild()
        }
        if phase == 4 {
            self.show(Launcher)
        }
        if phase == 5 {
            let title = self.rows.iter().skip(2).flat_map(|r| &r.items).find_map(|t| match &t.action {
                Detail(item) => Some(Detail(item.clone())),
                _ => None,
            });
            let Some(title) = title else { return false };
            self.act(title)
        }
        true
    }
    fn go(&mut self, p: Page) {
        self.unlit = false;
        if self.panel_mode() {
            return self.send(&format!("menu:{}", p.kind()), json!({}));
        }
        self.first_launch = None;
        // A tab that opens an app: the page stays as it is under it.
        if p.catalog() {
            let mode = strv(&get(&self.data, "settings")[format!("{}Tab", p.kind())]);
            match mode {
                "app" => {
                    return self.send(
                        if p == Anime {
                            "io.github.kurrokin.reanime"
                        } else {
                            "io.github.kurrokin.rewatched"
                        },
                        json!({}),
                    )
                }
                "browser" if p == Tv => return self.act(Site("https://watched.cx/tvui".into())),
                "livetv" if p == Tv => return self.send("com.webos.app.livetv", json!({})),
                _ => {}
            }
        }
        if self.player.active() {
            self.stop_video()
        }
        if self.page != p {
            // Details still on their way belong to the page that is left.
            self.serial += 1;
            self.data.remove("pending-season");
            self.keep_place()
        }
        self.title_history.clear();
        self.hits.clear();
        self.cancel_press();
        if self.moving_dock {
            self.move_dock(Key::Ok);
        }
        self.context_menu = None;
        self.preview_speed = None;
        if self.page != p {
            self.page_at = Instant::now();
            self.page_shown = false;
            self.hero = Default::default()
        }
        // Nothing of the old page is still on its way out.
        self.leaving = None;
        self.context_out = None;
        self.menus.clear();
        self.slide = 0.;
        self.closing = false;
        if self.page == Home && self.rows.len() == 3 {
            self.last_port = self.rows[1].at;
            if self.page != p && crate::model::layout_of(get(&self.data, "settings"), "home") == "icons" {
                let mut row = Row::new("Inputs", self.rows[1].items.clone());
                row.zoom = self.rows[1].zoom.clone();
                self.ports_out = Some((row, Instant::now()))
            }
        }
        if self.page == Home && self.at == self.rows.len() - 1 {
            if let Some(Launch(id)) = self.rows[self.at].selected().map(|t| &t.action) {
                self.last_dock = Some(id.clone())
            }
        }
        if p != Apps {
            self.data.remove("picking");
        }
        if self.page == Pc {
            self.pc.cancel();
        }
        self.next_grid = None;
        // A list still on its way belongs to the page that is left, not to a list of the page that opens.
        self.browse_id += 1;
        self.svc.cancel_browse();
        self.data.remove("browse");
        self.data.remove("filter-draft");
        self.data.remove("query");
        self.data.remove("gallery-tab");
        self.data.remove("featured-index");
        self.featured_at = Instant::now();
        self.play_featured = None;
        self.page = p;
        if p.catalog() && get(&self.data, "settings")["scarlet"] == true {
            self.read_saved()
        }
        if p == Anime && self.data.contains_key("anime") {
            // Chosen in the settings since the page was here, or not come the last time.
            self.forget_failed_shelves();
            self.read_shelves(false, false)
        }
        self.wall_control = (p == Walls).then(|| {
            FILTERS
                .iter()
                .position(|(id, _)| get(&self.data, "filter") == id)
                .unwrap_or(0)
        });
        self.wall_poll = None;
        self.scroll_goal = 0.;
        self.vertical = 0.;
        self.renew_catalog();
        if self.take_place() {
            if p == Pc {
                // An open series is read again first; the library behind it can wait.
                if self.menus.iter().any(|m| m.kind == Episodes) {
                    if self.data.contains_key("pc-episodes") { self.renew_episodes() } else { self.ask_episodes() }
                } else {
                    self.renew_pc()
                }
            }
            return;
        }
        let tab = self.rows[0].at;
        self.rows = rows(&self.data, p);
        self.rows[0].at = self.rows[0]
            .items
            .iter()
            .position(|v| matches!(v.action,Go(x) if x==p))
            .unwrap_or(if crate::model::subpage(get(&self.data, "settings"), p) { tab_on(&self.rows[0]) } else { tab.min(self.rows[0].items.len() - 1) });
        self.at = if p == Home {
            self.rows.len() - 1
        } else {
            1.min(self.rows.len() - 1)
        };
        if p == Home {
            if self.rows.len() == 3 {
                self.rows[1].at = self.last_port.min(self.rows[1].items.len() - 1)
            }
            if let Some(id) = &self.last_dock {
                let r = &mut self.rows[self.at];
                r.at = r
                    .items
                    .iter()
                    .position(|t| matches!(&t.action,Launch(k) if k==id))
                    .unwrap_or(0);
            }
        }
        if p == Walls {
            self.at = 0;
        }
        if p == Pc {
            self.open_pc();
        }
        if (p.catalog() && !self.data.contains_key(p.kind()))
            || (p == Walls && !cfg!(feature = "diagnostics"))
        {
            self.load()
        }
    }
    fn rebuild(&mut self) {
        self.hits.clear();
        if self.moving_dock {
            return;
        }
        let mut fresh = rows(&self.data, self.page);
        let old_row = self.at;
        let focus = self.rows[self.at].selected().map(|t| &t.action);
        let old_index = self.rows[self.at].at;
        let dock = self.page == Home && self.at == self.rows.len() - 1;
        for (index, r) in fresh.iter_mut().enumerate() {
            if self.page.catalog() && index == 0 {
                if let Some(old) = self.rows[0].selected() {
                    if let Some(pos) = r.items.iter().position(|t| t.action == old.action) {
                        r.at = pos
                    }
                }
                continue;
            }
            if self.page.catalog() && index > 0 {
                // A row that came or went above it moves the others.
                let browse = self.data.contains_key("browse");
                let same = |old: &&Row| old.title == r.title;
                if let Some(old) = self.rows.get(index).filter(same).or_else(|| self.rows.iter().find(same).filter(|_| !browse)) {
                    r.restore(old)
                }
                continue;
            }
            if (self.page == Pc && r.title.is_empty())
                || (self.data.contains_key("browse") && r.title != "Catalog")
            {
                continue;
            }
            if !r.title.is_empty() {
                if let Some(old) = self.rows.iter().find(|v| v.title == r.title) {
                    r.restore(old)
                }
            }
        }
        if self.page != Home
            && self.wall_control.is_none()
            && self.rows.len() == 1
            && fresh.len() > 1
            // Whoever is on their way to another tab stays there.
            && (!(self.page.catalog() || self.page == Pc) || self.rows[0].selected().is_some_and(|t| t.checked))
        {
            self.at = 1
        }
        self.at = if dock {
            fresh.len() - 1
        } else {
            self.at.min(fresh.len() - 1)
        };
        if self.at > 0 && matches!(self.page, Apps | Walls | Home) {
            let mut found = None;
            for (i, row) in fresh.iter().enumerate().skip(1) {
                let j = row.items.iter().position(|t| match (focus, &t.action) {
                    (Some(Launch(a)), Launch(b)) | (Some(Wall(a)), Wall(b)) => a == b,
                    (Some(HiddenApps), HiddenApps) => true,
                    _ => false,
                });
                if let Some(j) = j {
                    found = Some((i, j));
                    break;
                }
            }
            if let Some((i, j)) = found {
                self.at = i;
                fresh[i].at = j;
                // Rows without a name (Apps, Wallpapers) are not restored above: the tile keeps the size it has grown to.
                if fresh[i].title.is_empty() {
                    let grown = self.rows[old_row].zoom.get(old_index).copied().unwrap_or(0.);
                    fresh[i].prepare_zoom();
                    fresh[i].zoom[j] = grown
                }
            } else {
                fresh[self.at].at = old_index.min(fresh[self.at].items.len().saturating_sub(1));
            }
        }
        if self.page.catalog() {
            if let Some(Detail(prev)) = focus {
                let locate = |row: &Row| {
                    row.items.iter().position(
                        |t| matches!(&t.action,Detail(x) if x["initialId"]==prev["initialId"] && x["season"]==prev["season"] && x["targetEpisode"]==prev["targetEpisode"]),
                    )
                };
                let dest = fresh
                    .get(self.at)
                    .and_then(locate)
                    .map(|i| (self.at, i))
                    .or_else(|| {
                        fresh
                            .iter()
                            .enumerate()
                            .skip(1)
                            .find_map(|(i, r)| locate(r).map(|j| (i, j)))
                    });
                if let Some((i, j)) = dest {
                    self.at = i;
                    fresh[i].at = j
                }
            }
        }
        if self.page == Pc {
            for (new, old) in fresh.iter_mut().zip(&self.rows).skip(pc::first(&self.rows)) {
                new.restore(old)
            }
        }
        if self.page == Walls && fresh.len() == 1 && self.wall_control.is_none() {
            self.wall_control = Some(0);
        }
        // A late app/input reply should not dismiss a held-OK menu or
        // silently move its selection to a different destructive command.
        let restore = self.menus.is_empty()
            && self.context_menu.is_some()
            && self.at == old_row
            && fresh[self.at].at == old_index
            && fresh[self.at].selected().map(|tile| &tile.action) == focus;
        self.rows = fresh;
        if self.menus.is_empty() {
            if let Some(old) = self.context_menu.take().filter(|_| restore) {
                self.context();
                if let Some(menu) = &mut self.context_menu {
                    if let Some(at) = menu
                        .items
                        .iter()
                        .position(|i| i.action == old.items[old.at].action)
                    {
                        menu.at = at;
                        menu.anchor = old.anchor;
                        menu.opened = old.opened;
                        menu.shown = old.shown;
                    } else {
                        self.context_menu = None;
                    }
                }
            }
        }
    }
    fn show_recents(&mut self) {
        if self.player.active() {
            self.video_panel(Recent);
        } else {
            self.cancel_press();
            self.context_menu = None;
            self.show(Recent);
        }
    }
    /// A button of the remote that comes by way of the service. False: not one of them.
    fn service_key(&mut self, key: &str) -> bool {
        self.trace(key);
        // Keys as well, though they come another way: the pointer rests until it really moves.
        if matches!(key, "home" | "quick" | "inputs" | "recents" | "tvsettings") {
            self.keys_lead()
        }
        match key {
            "home" => self.go(Home),
            "quick" => self.press(Key::Quick),
            "inputs" => self.press(Key::Inputs),
            "recents" => self.show_recents(),
            "tvsettings" => self.show_television(),
            _ if key.starts_with("player-") => self.player_button(&key[7..]),
            "bug" => self.tell_bug(),
            _ => return false,
        }
        true
    }
    /// The ••• button of the remote: the TV's settings, pressed again closed.
    fn show_television(&mut self) {
        if self.player.active() {
            return self.video_panel(Television);
        }
        if self.menus.iter().any(|m| m.kind == Television) {
            return self.dismiss(Television);
        }
        self.cancel_press();
        self.context_menu = None;
        self.show(Television)
    }
    fn show(&mut self, p: Panel) {
        self.unlit = false;
        if self.moving_dock {
            // The tile that was being moved is put down: the keys belong to what opens.
            self.move_dock(Key::Ok)
        }
        if p != Quick && std::mem::take(&mut self.drawer.sizing) {
            self.drawer.dirty = true
        }
        if self.panel_mode() && matches!(p, Launcher | Television) && home_glass_anywhere(get(&self.data, "settings")) {
            // It may have changed since the panel last asked.
            self.request("panel-wall", "/wallpaper", None)
        }
        if p == Launcher {
            let next = self.submenu.take();
            // Those of another place are open: these come instead of them.
            if get(&self.data, "settings-of").as_str() != next {
                if let Some(i) = self.menus.iter().position(|m| m.kind == Launcher) {
                    self.menus.truncate(i)
                }
            }
            match next {
                Some(kind) => self.data.insert("settings-of".into(), json!(kind)),
                None => self.data.remove("settings-of"),
            };
        }
        // Where the row stands that a list opens beside.
        let row = self.option_anchor([0., 128., 0., 0.]);
        self.hits.clear();
        if p == Television && get(&self.data, "settings")["nativeTvSettings"] == false {
            return self.send("com.palm.app.settings", json!({}));
        }
        if self.closing {
            self.menus.clear();
            self.closing = false
        }
        if self.menus.last().is_some_and(|m| m.kind == p) {
            self.back();
            return;
        }
        if let Some(i) = self.menus.iter().position(|m| m.kind == p) {
            self.menus.truncate(i + 1);
            return;
        }
        // The keyboard types a profile name only when a profile action opened it; otherwise it is search.
        if p == Keyboard {
            match self.data.remove("keyboard-next") {
                Some(purpose) => {
                    self.data.insert("keyboard-for".into(), purpose);
                }
                None => {
                    self.data.remove("keyboard-for");
                }
            }
        }
        if p == Options(Section::Filters) {
            let filters = get(&self.data, "browse")["filters"].clone();
            self.data.insert("filter-draft".into(), filters);
        }
        if let Options(Section::Feed(kind)) = p {
            self.read_feed(kind)
        }
        let plain = !matches!(
            p,
            Options(
                Section::Sleep
                    | Section::Profiles
                    | Section::Privacy(_)
                    | Section::PcEpisodes
                    | Section::Remote
            )
        );
        let from = self.menus.iter().rev().find(|m| matches!(m.kind, Launcher | Television)).map(|m| m.kind);
        let design = crate::settings::design(&self.data, from.unwrap_or(p));
        let from = from.is_some();
        let button = matches!(p, Options(Section::Bind(_) | Section::BindTo(..)));
        let inside = matches!(p, Options(_)) && plain && !dialog::is(p) && design == "columns" && from && !button;
        // From the other designs a list stands at the right edge of the page, level with its row.
        let beside = (matches!(p, Options(s) if s != Section::Remote) && !dialog::is(p) && !inside && from).then(|| {
            // The panel with its gap; Privacy's is wider.
            let wide = if matches!(p, Options(Section::Privacy(_))) { 698. } else { 458. };
            let right = match design {
                "sidebar" | "columns" => 1824.,
                // A tile has the list at its right, or at its left where there is no room.
                "tiles" if row[2] > 0. && row[0] + row[2] + wide <= 1750. => row[0] + row[2] + wide,
                "tiles" if row[2] > 0. => row[0] - 18.,
                "tiles" => 1750.,
                "classic" => 1510.,
                _ => 1836.,
            };
            // A button of the remote: over the column of text on its page, whatever the settings look like.
            if button { (1451., 122.) } else { (right, row[1]) }
        });
        // What failed the last time is asked again: the page says so from its first picture.
        if p == Television && get(&self.data, "tvset")["failed"] == true {
            self.data.remove("tvset");
        }
        self.menus.push(Menu::new(&self.data, p));
        let over = if self.menus.iter().any(|m| m.kind == Quick) && !self.drawer.deck && !self.drawer.card { self.drawer.height } else { 0. };
        let menu = self.menus.last_mut().unwrap();
        (menu.inside, menu.beside) = (inside, beside);
        menu.over = over;
        if p == Options(Section::Sleep) {
            self.wheel = timer::Wheel::new(&self.data)
        }
        if p == Options(Section::Bluetooth) {
            self.inputs_poll = Some(Instant::now() + Duration::from_millis(1500))
        }
        // Over another app the TV settings stand first, as Quick Settings do: reading them starts a dozen processes on the TV.
        if p != Television || !self.panel_stays() {
            self.ask_for(p)
        }
        if p == Recent {
            self.recent_lane = 0
        }
        if p == Inputs && self.layout("picker") {
            // The cards open on the input that is on.
            let now = get(&self.data, "inputs")["current"].clone();
            if let Some(row) = self.menus.last_mut().map(|m| &mut m.groups[0]) {
                let at = row.items.iter().position(|t| matches!(&t.action, Launch(id) if now == id.as_str()));
                row.at = at.unwrap_or(row.at)
            }
        }
        if p == Quick {
            self.drawer = drawer::Drawer::default();
            self.refresh_drawer();
            if !self.drawer.deck && self.drawer.height > self.drawer.most {
                // It scrolls: it opens at its beginning, or the tabs would seem to be switched off.
                if let Some(i) = self.drawer.buttons.iter().position(|b| b.group == "grid") {
                    (self.drawer.at, self.drawer.goal) = (i, 0.);
                    self.drawer.reveal()
                }
            }
            // The tab that is large is so from the first picture on.
            self.drawer.grow_tabs(10.);
            self.drawer.offset = self.drawer.goal
        }
        self.arrows();
        // A panel over another application comes first; what it shows arrived with the button and is read again after that.
        if !self.read_later(p) {
            self.read_for(p)
        }
    }
    /// Anime's News or Community.
    fn read_feed(&mut self, kind: &'static str) {
        if !self.wait.contains(kind) {
            self.data.remove(kind);
            let host = &catalog_prefs(&self.data, Anime)["host"];
            self.request(kind, "/catalog/anime", Some(json!({"kind":kind,"host":host})));
            if !self.wait.contains(kind) {
                self.data.insert(kind.into(), json!({"failed":true}));
            }
        }
    }
    /// What a panel reads as it opens (read_for: what can wait until it stands), and once more when that was before the service.
    fn ask_for(&mut self, p: Panel) {
        let missing: &[(&str, &str)] = match p {
            Launcher => &[("update", "/update"), ("walls", "/wallpapers"), ("inputs", "/inputs")],
            Television => {
                self.read_tv();
                &[("features", "/connection-features"), ("pixel", "/pixel-cleaning"), ("inputs", "/inputs")]
            }
            Options(Section::AddQuick) => &[("apps", "/apps?home=1")],
            _ => &[],
        };
        for (key, url) in missing {
            if !self.data.contains_key(*key) {
                self.request(key, url, None)
            }
        }
        match p {
            Launcher | Television => {
                // Under way when the settings closed, or known for more than an hour: the panel over HDMI lives for weeks.
                let busy = matches!(strv(&get(&self.data, "update")["phase"]), "downloading" | "installing" | "checking");
                if p == Launcher && (busy || self.update_known.is_some_and(|t| t.elapsed() > Duration::from_secs(3600))) {
                    self.request("update", "/update", None)
                }
                self.read_privacy(None)
            }
            Options(Section::Remote) => self.request("remote", "/remote", None),
            // The main privacy page always asks the TV again; the pages opened from it use what it just got.
            Options(Section::Privacy(page)) => {
                let st = get(&self.data, "privacy");
                if page == "main" || !st.is_object() || st["failed"] == true {
                    self.privacy_status()
                }
            }
            Options(Section::Wifi) => self.read_wifi(),
            Options(Section::Cast(_)) => {
                self.request("features", "/connection-features", None);
                self.read_cast()
            }
            Options(Section::Picture) => self.request("picture", "/picture", None),
            Options(Section::Sleep) => self.request("sleep", "/sleep", None),
            Options(Section::Volume) if self.volume_due.is_none() => self.request("volume", "/volume", None),
            Options(Section::Bluetooth) => self.request("bluetooth", "/bluetooth", None),
            _ => {}
        }
    }
    /// A part has one of its other layouts: Blue Crimson or Tempest.
    fn layout(&self, part: &str) -> bool {
        crate::model::crimson(get(&self.data, "settings"), part) || crate::model::tempest(get(&self.data, "settings"), part)
    }
    /// What Recently opened, the inputs and Quick Settings show.
    fn read_for(&mut self, p: Panel) {
        if p == Recent {
            self.request("recent", "/recent", None);
            // The waiting panel lives for weeks: an app installed since then has no name or picture here yet.
            let apps = list(&get(&self.data, "apps")["apps"]);
            // PC, TV and Anime are entries of their own and never in the list of apps.
            let known = |id: &str| id.starts_with("com.webos.app.hdmi") || id.starts_with("menu:");
            let new = |id: &Value| !known(strv(id)) && !apps.iter().any(|a| a["id"] == *id);
            if self.panel.is_some() && list(&get(&self.data, "recent")["recent"]).iter().any(new) {
                self.request("apps", "/apps?home=1", None)
            }
        }
        if matches!(p, Inputs | ManageInputs) {
            self.inputs_poll = Some(Instant::now() + Duration::from_millis(1500));
            self.request("inputs", "/inputs", None)
        }
        if matches!(p, Quick | Hdmi) && self.panel_mode() {
            // Home hears its inputs by itself; the panel asks while the tabs are in sight.
            self.inputs_poll = Some(Instant::now() + Duration::from_millis(2500))
        }
        if p == Hdmi {
            return self.read_hdmi();
        }
        if p == Quick {
            // Home hears the inputs by itself; the panel over another app has nobody who tells it.
            if self.panel_mode() {
                self.request("inputs", "/inputs", None)
            }
            for (key, url) in [
                ("status", "/status"),
                ("pixel", "/pixel-cleaning"),
                ("features", "/connection-features"),
                ("bluetooth", "/bluetooth"),
                ("bugs", "/bugs"),
            ] {
                self.request(key, url, None)
            }
            self.controls()
        }
    }
    /// The arrow keys around the inputs of Icon inputs, wherever they stand. False: as with those above the dock.
    fn port_key(&mut self, k: Key) -> bool {
        use render::still::Spot;
        let cfg = get(&self.data, "settings");
        let (spot, left) = (render::still::spot(cfg), crate::model::bar_left(cfg) && crate::model::bar_used(cfg, Home));
        if spot == Spot::Above {
            return false;
        }
        let upright = self.port_stand.map_or(!matches!(spot, Spot::Clock { under: false } | Spot::Button { under: false }), |s| s.upright);
        let (at, n) = (self.rows[1].at, self.rows[1].items.len());
        let dock = self.rows[2].items.len();
        let head = self.rows[0].at;
        let app = self.rows[2].at;
        let words = render::bar::words(&self.rows[0]);
        let stay = Some((1, at));
        let to = if let Spot::Dock { left } = spot {
            match (self.at, k) {
                (2, Key::Left) if left && app == 0 => Some((1, n - 1)),
                (2, Key::Right) if !left && app + 1 == dock => Some((1, n - 1)),
                // The header is above the dock, the inputs are beside it.
                (2, Key::Up) => Some((0, 0)),
                (1, Key::Up) if at > 0 => Some((1, at - 1)),
                (1, Key::Down) if at + 1 < n => Some((1, at + 1)),
                (1, Key::Right) if left => Some((2, 0)),
                (1, Key::Left) if !left => Some((2, dock - 1)),
                (1, Key::Left | Key::Right) => stay,
                _ => None,
            }
        } else if upright {
            match (self.at, k) {
                // Out of the header into the column under it.
                (0, Key::Down) => Some((1, 0)),
                (1, Key::Up) if at > 0 => Some((1, at - 1)),
                (1, Key::Down) if at + 1 < n => Some((1, at + 1)),
                (1, Key::Left | Key::Right) => stay,
                _ => None,
            }
        } else {
        // In one line with the header: between its words and the button, or at the clock's end.
        let button = matches!(spot, Spot::Button { .. });
        let before = button == left;
        match (self.at, k) {
            (0, Key::Left) if before && head == 0 => Some((1, n - 1)),
            (0, Key::Right) if before && button && head == words => Some((1, 0)),
            (0, Key::Right) if !before && head + 1 == words => Some((1, 0)),
            (0, Key::Left) if !before && button && head == words => Some((1, n - 1)),
            (1, Key::Right) if at + 1 == n => if before { Some((0, 0)) } else if button { Some((0, words)) } else { stay },
            (1, Key::Left) if at == 0 => if !before { Some((0, words - 1)) } else if button { Some((0, words)) } else { stay },
            _ => None,
        }
        };
        let Some((row, at)) = to else { return false };
        if self.at == 2 && row == 0 {
            self.home_row = 2
        }
        self.at = row;
        self.rows[row].at = at;
        true
    }
    fn focus_port_above_dock(&mut self) {
        // The dock can scroll, so compare the presented rectangles, not the indices.
        let dock = self.rows.len() - 1;
        let mut target = 0;
        if let Some(([x, _, w, _], _)) = self
            .hits
            .iter()
            .find(|(_, f)| matches!(f,Focus::Body(i,j) if *i==dock && *j==self.rows[dock].at))
        {
            let mut best = f32::INFINITY;
            for &([l, _, width, _], f) in &self.hits {
                if let Focus::Body(1, j) = f {
                    let gap = 0f32.max(l - x - w).max(x - l - width);
                    let score = gap * 3. + (x + w * 0.5 - l - width * 0.5).abs() * 0.3 + l * 0.05;
                    if score < best {
                        best = score;
                        target = j;
                    }
                }
            }
        }
        self.at = 1;
        self.rows[1].at = target.min(self.rows[1].items.len() - 1);
    }
    fn back(&mut self) {
        // Whoever leaves does not get the preview that is still on its way.
        self.preview_speed = None;
        self.hits.clear();
        if self.menus.last().is_some_and(|m| m.kind == Options(Section::Bluetooth)) && get(&self.data, "bluetooth")["searching"] == true {
            self.request("bluetooth", "/bluetooth", Some(json!({"search":false})))
        }
        if self.menus.last().is_some_and(|m| m.kind == Episodes) {
            if let Some((item, detail, group, at, scroll)) = self.title_history.pop() {
                self.serial += 1;
                self.data.remove("pending-season");
                self.data.remove("still-page");
                self.data.insert("selection".into(), item);
                self.data.insert("detail".into(), detail);
                self.episode_scroll = scroll;
                self.title_hero = Default::default();
                let mut menu = Menu::new(&self.data, Episodes);
                menu.group = group.min(menu.groups.len() - 1);
                menu.groups[menu.group].at = at.min(menu.current().items.len() - 1);
                self.menus.pop();
                self.menus.push(menu);
                return;
            }
        }
        if self.menus.len() > 1 {
            self.leaving = self
                .menus
                .pop()
                .filter(|m| {
                    matches!(m.kind, Inputs | ManageInputs | Hdmi)
                        || matches!(m.kind, Options(s) if s != Section::Remote)
                })
                .map(|m| (m, Instant::now()));
        } else if !self.menus.is_empty() {
            self.closing = true
        } else if self.data.contains_key("browse") {
            self.go(self.page)
        } else if self.page == Pc && self.leave_search() {
        } else if self.page != Home {
            self.go(Home)
        } else {
            self.show(Recent)
        }
    }
    /// Which panels have the way back: what was opened from Quick Settings, whatever lists lie between, and the menu of an input.
    fn arrows(&mut self) {
        self.hdmi_over = self.menus.iter().any(|m| m.kind == Hdmi);
        let cfg = get(&self.data, "settings");
        let choice = [hdmi::arrow_on(cfg, false), hdmi::arrow_on(cfg, true)];
        for i in 0..self.menus.len() {
            let kind = self.menus[i].kind;
            let own = matches!(kind, Options(s) if s != Section::Remote) && !dialog::is(kind) || kind == Inputs && i > 0;
            let from = self.menus[..i].iter().rev().map(|m| m.kind).find(|k| !matches!(k, Options(_) | Inputs));
            let back = own && self.menus[i].beside.is_none() && match from {
                Some(Quick) => choice[0],
                Some(Hdmi) => choice[1],
                _ => false,
            };
            let m = &mut self.menus[i];
            if m.back != back {
                (m.back, m.wrapped.ready) = (back, false);
                m.arrow &= back
            }
        }
    }
    /// The keys on the way back and to it. False: the panel has them as ever.
    fn arrow_key(&mut self, k: Key) -> bool {
        let Some(m) = self.menus.last_mut().filter(|m| m.back) else { return false };
        if m.arrow {
            match k {
                // BACK itself, with all it does in each place.
                Key::Ok => {
                    m.arrow = false;
                    self.press(Key::Back)
                }
                Key::Down | Key::Right => m.arrow = false,
                Key::Up | Key::Left => {}
                _ => return false,
            }
            return true;
        }
        let at = m.current().at;
        let head = matches!(m.kind, Options(Section::Wifi | Section::Bluetooth | Section::Cast(_))) && m.current().items.first().is_some_and(|t| t.toggle);
        let cfg = get(&self.data, "settings");
        let to = match (m.kind, k) {
            // The numbers of the timer turn with Up and Down.
            (Options(Section::Sleep), Key::Left) => at == 0 && self.wheel.column == 0,
            (Options(Section::Sleep), _) => false,
            (Options(Section::Volume | Section::TvBar), Key::Up) => true,
            (Options(Section::Profiles), Key::Up) => at < 3,
            (Inputs, Key::Up) if crate::model::crimson(cfg, "picker") => at + 1 == m.current().items.len(),
            (Inputs, Key::Left) if crate::model::crimson(cfg, "picker") || crate::model::tempest(cfg, "picker") => at == 0 || at + 1 == m.current().items.len() && crate::model::crimson(cfg, "picker"),
            (Options(_), Key::Left) if head => at == 0,
            (_, Key::Up) => at == 0,
            _ => false,
        };
        if to {
            m.arrow = true
        }
        to
    }
    /// Quick Settings, the picker or Recently opened goes, with what was opened from it. The page, title or settings below stay
    /// exactly as they were.
    fn dismiss(&mut self, kind: Panel) {
        self.hits.clear();
        match self.menus.iter().position(|m| m.kind == kind) {
            Some(0) => self.closing = true,
            Some(i) => {
                let gone = self.menus.drain(i..).next();
                self.leaving = gone.filter(|m| matches!(m.kind, Inputs | ManageInputs)).map(|m| (m, Instant::now()))
            }
            None => {}
        }
    }
    /// Title pages keep the catalog's header, except in the layout with a side bar.
    fn has_title_tabs(&self) -> bool {
        self.page == Pc && crate::model::dynamic(get(&self.data, "settings")) || self.page.catalog()
            && (self.data.contains_key("browse")
                || crate::model::dynamic(get(&self.data, "settings"))
                || crate::model::catalog_layout(&self.data, self.page) != "Apple TV")
    }
    /// The header above a title page: its tabs and tools close the page first.
    fn title_tabs(&mut self, k: Key) {
        let cfg = get(&self.data, "settings");
        let (sub, left) = (crate::model::dynamic(cfg), crate::model::bar_left(cfg) && crate::model::dynamic(cfg));
        let row = &mut self.rows[0];
        let end = header_end(row);
        match k {
            Key::Left | Key::Right if left => row.at = render::bar::beside(row, sub, left, if matches!(k, Key::Left) { -1 } else { 1 }),
            Key::Left => row.at = row.at.saturating_sub(1),
            Key::Right => row.at = (row.at + 1).min(end - 1),
            // The current tab leads back to the page below.
            Key::Ok if row.at == tab_on(row) => {
                self.title_history.clear();
                self.back()
            }
            Key::Ok => {
                let action = row.selected().map(|t| t.action.clone());
                row.at = tab_on(row);
                if let Some(a) = action {
                    self.title_history.clear();
                    self.menus.clear();
                    self.hits.clear();
                    self.slide = 0.;
                    self.closing = false;
                    self.page_at = Instant::now();
                    self.page_shown = false;
                    self.act(a)
                }
            }
            Key::Down | Key::Back => {
                row.at = tab_on(row);
                if let Some(m) = self.menus.last_mut() {
                    m.side = false
                }
                if matches!(k, Key::Back) {
                    self.back()
                }
            }
            _ => {}
        }
    }
    /// A press on the last column: into the list of choices, on the one that was pressed.
    fn press_detail(&mut self, i: usize) {
        self.take_hover();
        let n = self.menus.len();
        let Some(m) = self.menus.last().filter(|m| matches!(m.kind, Launcher | Television) && !m.reordering) else { return };
        if m.side {
            return self.press(Key::Ok);
        }
        // Those without a list of their own take the choice at once.
        if let Some(CatalogChange(p, key)) = m.current().selected().map(|t| t.action.clone()) {
            let now = catalog_settings::labels(&self.data, p, key).iter().position(|c| c.1).unwrap_or(0);
            return match i {
                usize::MAX => self.press(Key::Ok),
                i if i != now => self.adjust_catalog(p, key, i as i32 - now as i32),
                _ => {}
            };
        }
        self.press(Key::Ok);
        if self.menus.len() > n && i != usize::MAX {
            let m = self.menus.last_mut().unwrap();
            if i < m.groups[0].items.len() {
                m.groups[0].at = i
            }
        }
    }
    /// A category the pointer has marked opens.
    fn take_hover(&mut self) {
        let before = self.settings_place();
        if let Some(m) = self.menus.last_mut() {
            if let Some(i) = m.hover.take().filter(|i| *i < m.groups.len()) {
                m.turn_to(i);
                m.turned = Instant::now();
                m.side = true;
                self.read_privacy(before)
            }
        }
    }
    /// A season out of the list: this one, instead of the next.
    pub(super) fn pick_season(&mut self, n: Value) {
        self.back();
        self.episode_scroll = 0.;
        if self.page == Pc {
            self.data.insert("pc-season".into(), n);
            return self.season_turned()
        }
        if get(&self.data, "detail")["result"]["title"]["season"] == n && !self.data.contains_key("pending-season") {
            return;
        }
        self.data.insert("pending-season".into(), n.clone());
        if !self.wait.contains(&format!("detail-{}", self.serial)) {
            self.detail(Some(n))
        }
    }
    fn change(&mut self, k: &'static str, dir: i32) {
        let d = &self.data;
        let pic = get(d, "picture");
        let value = match k {
            "season" if self.page == Pc => return self.turn_season(dir),
            "season" => {
                let detail = &get(d, "detail")["result"];
                let options: Vec<_> = list(&detail["seasons"])
                    .iter()
                    .map(|s| s["n"].clone())
                    .collect();
                let current = d
                    .get("pending-season")
                    .unwrap_or(&detail["title"]["season"]);
                if let Some(next) = cycle(&options, current, dir) {
                    self.episode_scroll = 0.;
                    self.data.insert("pending-season".into(), next.clone());
                    if !self.wait.contains(&format!("detail-{}", self.serial)) {
                        self.detail(Some(next))
                    }
                }
                return;
            }
            "pictureMode" => cycle(list(&pic["modes"]), &pic[k], dir),
            "backlight" | "volume" => {
                let src = if k == "volume" { get(d, k) } else { pic };
                src[k].as_i64().map(|v| {
                    json!((v + (if k == "volume" { 1 } else { 5 }) * dir as i64).clamp(0, 100))
                })
            }
            "sleep" => {
                let n = get(d, k)["minutesLeft"].as_i64().unwrap_or(0);
                let options = [0, 15, 30, 45, 60, 90, 120, 180];
                Some(json!(if dir > 0 {
                    options.into_iter().find(|v| *v > n).unwrap_or(0)
                } else {
                    options.into_iter().rev().find(|v| *v < n).unwrap_or(180)
                }))
            }
            "screenGlass" => {
                let v = strv(&get(d, "settings")[k]);
                let next = cycle(
                    &["0", "10", "30", "50", "100"],
                    &if v.is_empty() { "30" } else { v },
                    dir,
                );
                return self.act(Save(k, json!(next)));
            }
            _ => None,
        };
        let Some(v) = value else {
            self.controls();
            self.say("Waiting for the TV");
            return;
        };
        let name = match k {
            "backlight" | "pictureMode" => "picture",
            _ => k,
        };
        if !self.wait.contains(name) {
            self.request(
                name,
                &format!("/{name}"),
                Some(json!({(if k=="sleep"{"minutes"}else{k}):v})),
            )
        }
    }
    fn detail(&mut self, season: Option<Value>) {
        if self.page == Pc {
            return self.ask_episodes();
        }
        let item = get(&self.data, "selection");
        let k = strv(&item["catalog"]);
        let id = strv(&item["initialId"]);
        let opts = catalog_prefs(&self.data, self.page);
        let mut q = json!({"kind":"detail","host":opts["host"],"id":id,"lang":if opts["lang"]=="sub"{"sub"}else{"dub"},"api":opts["api"]!=false});
        let resume = || {
            list(&get(&self.data, "list-tv")["recent"])
                .iter()
                .find(|p| p["key"] == id)
                .and_then(|p| p["season"].as_u64())
        };
        if let Some(season) = season.or_else(|| {
            if item["targetEpisode"].is_number() && item["season"].is_number() {
                return Some(item["season"].clone());
            }
            (k == "tv")
                .then(resume)
                .flatten()
                .or_else(|| item["season"].as_u64())
                .map(Value::from)
        }) {
            q["season"] = season
        }
        let key = format!("detail-{}", self.serial + 1);
        let url = format!("/catalog/{k}");
        let sent = q["season"].clone();
        self.request(&key, &url, Some(q));
        self.serial += 1;
        if self.wait.contains(&key) {
            self.data.insert("sent-season".into(), sent);
        } else {
            self.data.remove("pending-season");
        }
    }
    /// Home shows what it had the last time, and the service is not there yet.
    fn starting(&self) -> bool {
        !self.answered && !self.panel_mode() && (self.reconnect.is_some() || self.wait.contains("home"))
    }
    fn save_settings(&mut self, body: Value) {
        if self.starting() {
            return self.say(STARTING);
        }
        let Some(changes) = body.as_object() else {
            return;
        };
        if self.wait.contains("settings") {
            let queued = self.queued_settings.get_or_insert_with(|| json!({}));
            queued.as_object_mut().unwrap().extend(changes.clone());
        } else {
            self.request("settings", "/settings", Some(body.clone()));
            if !self.wait.contains("settings") {
                return;
            }
        }
        self.saving_settings = true;
        if let Some(cfg) = self.data.get_mut("settings").and_then(Value::as_object_mut) {
            cfg.extend(changes.clone());
            crate::model::dress(&mut self.data);
            // Quick Settings is laid out for what its clock shows: both change with the switch.
            self.update_clock(true);
            self.refresh_drawer();
            for menu in &mut self.menus {
                menu.refresh(&self.data)
            }
            self.arrows();
            self.hdmi_again();
            // PC has other rows with the dynamic header: they change with the switch, not with the service's answer.
            if self.page == Pc && (changes.contains_key("dynamicHeader") || changes.contains_key("headerArrow")) {
                self.rebuild()
            }
        }
    }
    fn switch_profile(&mut self, id: &str) {
        if self.starting() {
            return self.say(STARTING);
        }
        let cfg = get(&self.data, "settings");
        let mut p = customize::profiles(cfg);
        let people = p["list"].as_array_mut().unwrap();
        let Some(next) = people.iter().position(|x| x["id"] == id) else {
            return;
        };
        let old = people
            .iter()
            .position(|x| x["id"] == cfg["activeProfile"])
            .unwrap_or(0);
        let apps = get(&self.data, "apps");
        if !apps["apps"].is_array() || !apps["dock"].is_array() {
            return self.say("Waiting for apps…");
        }
        people[old]["dock"] = apps["dock"].clone();
        people[old]["theme"] = json!(cfg["theme"].as_str().unwrap_or("glass"));
        let theme = people[next]["theme"]
            .as_str()
            .or(cfg["theme"].as_str())
            .unwrap_or("glass")
            .to_owned();
        let dock = people[next]["dock"].as_array().map(|ids| {
            ids.iter()
                .filter(|id| list(&apps["apps"]).iter().any(|a| a["id"] == **id))
                .cloned()
                .collect()
        });
        let label = format!("Profile: {}", strv(&people[next]["name"]));
        self.back();
        self.save_settings(json!({"profiles":p,"activeProfile":id,"theme":theme}));
        if let Some(ids) = dock {
            self.last_dock = None;
            self.save_dock(ids)
        }
        self.say(&label);
    }
    fn act(&mut self, a: Action) {
        if self.data.contains_key("pending-season")
            && matches!(&a,Open(v)|PlayTitle(v) if v["initialId"].is_string())
        {
            return self.say("Loading season…");
        }
        match a {
            PcSync | Library(_) | MorePc | PcTitle(_) | PcSeries(..) | PcLink(_) => self.pc_action(a),
            PcSettings => self.send("com.aurora.pcplayer", json!({"aurora":{"settings":true}})),
            Remap(body) => self.remap(body),
            PrivacyChange(body) => self.privacy(body),
            Type(purpose) => self.type_name(purpose),
            Say(text) => self.say(&text),
            Confirm(id) => self.confirm(id),
            ProfileEdit(id, field, value) => self.profile_edit(&id, field, value),
            DeleteProfile(id) => self.profile_delete(&id),
            SetFilter(k, v) => {
                if let Some(draft) = self
                    .data
                    .get_mut("filter-draft")
                    .and_then(Value::as_object_mut)
                {
                    if v.is_empty() {
                        draft.remove(k);
                    } else {
                        draft.insert(k.into(), json!(v));
                    }
                }
                self.back();
                if let Some(m) = self.menus.last_mut() {
                    m.refresh(&self.data);
                }
            }
            ApplyFilters(reset) => {
                if reset {
                    self.data.remove("query");
                    self.data.insert("filter-draft".into(), json!({}));
                }
                self.back();
                self.browse("Apply");
            }
            Featured(which) => {
                // Pressed in the moment the title changed: the one the viewer saw is meant.
                if let Some((_, was)) = self.turned.take().filter(|(at, _)| which < 3 && at.elapsed() < Duration::from_millis(350)) {
                    self.show_featured(was)
                }
                let Some(row) = self
                    .rows
                    .get(1)
                    .filter(|r| matches!(r.key, "featured" | "hero"))
                else {
                    return;
                };
                let Detail(item) = row.items[0].action.clone() else {
                    return;
                };
                self.featured_at = Instant::now();
                match which {
                    0 | 2 => {
                        self.act(Detail(item));
                        if which == 0 {
                            self.play_featured = Some(self.serial);
                        }
                    }
                    1 => {
                        self.data.insert("selection".into(), item.clone());
                        self.data.remove("detail");
                        self.toggle_list(item, Value::Null);
                    }
                    3 => {
                        let paused = get(&self.data, "featured-paused") != true;
                        self.data.insert("featured-paused".into(), json!(paused));
                    }
                    _ => {
                        self.show_featured(which as u64 - 4)
                    }
                }
            }
            Surprise => {
                if let Some((row, col)) =
                    search::pick(&self.rows, self.start.elapsed().as_nanos() as u64)
                {
                    self.at = row;
                    self.rows[row].at = col;
                    let title = self.rows[row].items[col].action.clone();
                    self.act(title)
                }
            }
            ClearBrowse => {
                self.data.remove("query");
                self.data.insert("filter-draft".into(), json!({}));
                self.browse("Apply");
            }
            CatalogChange(p, k) => self.adjust_catalog(p, k, 1),
            Refresh(kind) => {
                self.say("Reading the catalog again…");
                self.headers_again = true;
                self.catalog_changed(if kind == "tv" { Tv } else { Anime }, true)
            }
            Sub(id) => self.open_page(id),
            Season(n) => self.pick_season(n),
            Related(item) => {
                self.back();
                self.act(Detail(item))
            }
            WifiPower(on) => self.wifi_power(on),
            ReadWifi => self.read_wifi(),
            Network(n) => self.network(n),
            Join(n) => self.join(n),
            Forget(n) => {
                self.data.insert("forgetting".into(), n);
                self.show(Options(Section::Ask("forget")))
            }
            ReadCast => self.read_cast(),
            LgScreen(id, params, why) => self.lg_screen(id, params, why),
            DeleteApp(id, title) => self.delete_app(id, title),
            PortHome(i, on) => {
                let mut all = get(&self.data, "settings")["homeInputs"].clone();
                if !all.is_object() {
                    all = json!({})
                }
                all[PORTS[i]] = json!(on);
                self.save_settings(json!({"homeInputs":all}));
                self.rebuild()
            }
            Connection(id, on) => {
                self.data.remove("connection");
                if let Some(f) = self.data.get_mut("features") {
                    f[&id]["enabled"] = json!(on)
                }
                self.redraw_menus();
                self.refresh_drawer();
                // One takes the TV seconds: the next ones wait their turn, the last wish for each counts.
                if self.writes.contains("features") {
                    self.next_features.retain(|w| w.0 != id);
                    return self.next_features.push((id, on));
                }
                self.request("features", "/connection-features", Some(json!({"id":id,"enabled":on})))
            }
            Channel(i) => {
                if crate::model::catalog_layout(&self.data, self.page) == "Gallery" {
                    self.data.insert("gallery-tab".into(), json!(i));
                    let old = self.rows[0].at;
                    self.rows = rows(&self.data, self.page);
                    self.rows[0].at = old.min(self.rows[0].items.len() - 1);
                    self.at = 0;
                    self.vertical = 0.;
                    self.scroll_goal = 0.;
                } else if i == 0 {
                    self.at = usize::from(self.rows.len() > 1)
                } else if self.page == Tv && i <= 2 {
                    self.browse(if i == 1 { "Shows" } else { "Movies" })
                } else {
                    let filter = match (self.page, i) {
                        (Tv, 3) => json!({"sort":"Top rated"}),
                        (Tv, _) => json!({"sort":"Newest"}),
                        (_, 1) => json!({"format":"TV"}),
                        (_, 2) => json!({"format":"MOVIE"}),
                        (_, 3) => json!({"audio":"dub"}),
                        _ => json!({"sort":"latest"}),
                    };
                    self.data.insert("filter-draft".into(), filter);
                    self.browse("Search")
                }
            }
            Provider(key, name) => {
                self.menus.clear();
                self.slide = 0.;
                self.data
                    .insert("provider".into(), json!({"key":key,"name":name}));
                self.browse("Provider");
            }
            MarkTitle(field, id, value) => {
                let revision = &get(&self.data, &format!("list-{}", self.page.kind()))["revision"];
                let edit = json!({"revision":revision,"mark":{"field":field,"id":id,"value":value}});
                if self.sync_list(Some(edit)) {
                    self.back()
                }
            }
            RemoveRecent => {
                let id = strv(&get(&self.data, "selection")["initialId"]).to_owned();
                self.forget_title(&id)
            }
            ReadPost(title, text) => {
                self.data
                    .insert("article".into(), json!({"title":title,"text":text}));
                self.show(Article)
            }
            ToggleList => {
                let season = get(&self.data, "detail")["result"]["title"]["season"].clone();
                self.toggle_list(get(&self.data, "selection").clone(), season)
            }
            ListTitle(item) => self.toggle_list(item, Value::Null),
            ForgetTitle(id) => self.forget_title(&id),
            Store(k, v) => self.store(k, v),
            CopyStyle(from) => {
                self.request("settings", "/settings", Some(from.map_or(json!({"overallTheme":"mylook"}), |v| json!({"mylookSource":v}))));
            }
            MoveRow => {
                if let Some(m) = self.menus.last_mut() {
                    m.reordering = true
                }
            }
            TypeKey => self.search_key(Key::Ok),
            Browse(section) => self.browse(section),
            Detail(item) => {
                if self.menus.last().is_some_and(|m| m.kind == Episodes) {
                    let menu = self.menus.pop().unwrap();
                    if self.title_history.len() == 3 {
                        self.title_history.remove(0);
                    }
                    self.title_history.push((
                        self.data.remove("selection").unwrap_or_default(),
                        self.data.remove("detail").unwrap_or_default(),
                        menu.group,
                        menu.current().at,
                        self.episode_scroll,
                    ));
                } else {
                    self.title_history.clear()
                }
                self.data.insert("selection".into(), item);
                self.title_hero = Default::default();
                self.episode_scroll = 0.;
                self.data.remove("pending-season");
                self.data.remove("detail");
                self.data.remove("still-page");
                self.show(Episodes);
                self.detail(None);
            }
            Go(p) if p == self.page && p != Home && self.leads_home() && !self.data.contains_key("browse") => self.go(Home),
            Go(p)
                if p.catalog()
                    && self.page == p
                    && !self.data.contains_key("browse")
                    && self.rows.len() > 1 =>
            {
                self.to_top()
            }
            Go(p) => self.go(p),
            Show(p) => self.show(p),
            // PC, TV or Anime from Recently opened, here in Scarlet itself.
            Launch(id) if id.starts_with("menu:") && self.panel.is_none() => self.open_place(&id[5..]),
            Launch(id) => self.send(&id, json!({})),
            Site(url) => self.send("com.webos.app.browser", json!({"target":url})),
            // Pressed before the details arrived: play as soon as they do. When they did not come they are asked for again.
            PlayTitle(route) if route.is_null() => {
                if !self.wait.contains(&format!("detail-{}", self.serial)) {
                    self.detail(None)
                }
                self.play_featured = Some(self.serial)
            }
            Open(params) | PlayTitle(params) => self.open_episode(params),
            Device(v) => self.request("bluetooth", "/bluetooth", Some(v)),
            Command(n) => self.request("cmd", &format!("/cmd/{n}"), None),
            Adjust(k) => self.change(k, 1),
            Choice(k) => self.show(Options(Section::Pick(k))),
            Save(k, v) => self.save_settings(json!({(k):v})),
            SetZone(k, v) => {
                self.back();
                self.store(k, v)
            }
            SwitchProfile(id) => self.switch_profile(&id),
            ClosePanel => self.back(),
            TvSet(id, value) => self.set_tv(id, value),
            TvOpen(id) => self.open_tv(id),
            TvRead => self.read_tv(),
            StartSaver(Some(speed)) => {
                self.preview_speed = Some(speed);
                self.act(Save("fwSpeed", json!(speed)))
            }
            StartSaver(None) => self.act(Command("screensaver-start")),
            ToggleShortcut(grid, id) => self.save_settings(customize::visibility(
                get(&self.data, "settings"),
                grid,
                &id,
            )),
            AddShortcut(id) => {
                let mut apps = list(&get(&self.data, "settings")["ccApps"]).to_vec();
                self.back();
                if !apps.iter().any(|v| v == &id) {
                    apps.push(json!(id));
                    self.act(Save("ccApps", Value::Array(apps)))
                }
                if let Some(m) = self
                    .menus
                    .last_mut()
                    .filter(|m| m.current().key == "quick-apps")
                {
                    m.page_mut().at = m.current().items.len() - 1;
                }
            }
            Wall(id) => {
                if self.writes.contains("wallpaper") {
                    return self.say("One moment…");
                }
                self.request("wallpaper", "/wallpaper", Some(json!({"id":id})))
            }
            Preset(id) => self.apply_preset(&id),
            AdvancedPicture => self.lg_screen("com.palm.app.settings".into(), json!({"target":"AddOptions"}), ""),
            Rotate(k, v) => {
                let Some(w) = self.data.get_mut("walls") else {
                    return;
                };
                if !w["rotation"].is_object() {
                    return;
                }
                self.rotation_before
                    .get_or_insert_with(|| w["rotation"].clone());
                w["rotation"][k] = v;
                let body = json!({"action":"rotation","rotation":w["rotation"]});
                for m in &mut self.menus {
                    m.refresh(&self.data)
                }
                if self.wait.contains("walls") {
                    self.queued_rotation = Some(body);
                } else {
                    self.act(EditWall(body))
                }
            }
            EditWall(body) => {
                if !self.writes.contains("walls") {
                    self.wall_poll = None;
                    self.request("walls", "/wallpapers", Some(body))
                } else {
                    self.say("Updating wallpapers…")
                }
            }
            Hide(id) => self.set_hidden(id, true),
            Restore(id) => self.set_hidden(id, false),
            HiddenApps => self.context(),
            PickApps => {
                self.data.insert("picking".into(), json!(true));
                self.go(Apps);
            }
            MoveDock => self.moving_dock = true,
            MoveControl if self.menus.last().is_some_and(|m| m.kind == Hdmi) => self.hdmi_grab(),
            MoveControl => {
                self.drawer.moving = true;
                self.drawer.dirty = true;
            }
            CancelSleep => self.request("sleep", "/sleep", Some(json!({"minutes":0}))),
            SetLogo(i, large, name) => self.request("inputs", "/inputs", Some(json!({"id":PORTS[i],(if large { "logo" } else { "symbol" }):name}))),
            PortTab(i, on) => self.request("inputs", "/inputs", Some(json!({"id":PORTS[i],"tab":on}))),
            // Its menu is open already: a second time would close it.
            PortMenu(port) if self.menus.last().is_some_and(|m| m.kind == Hdmi) && self.hdmi.port == Some(port) => {}
            PortMenu(port) => self.show_hdmi(Some(port)),
            Visibility(id, hide) => self.request("inputs", "/inputs", Some(json!({"id":id,"hidden":hide}))),
            SetInput(id, kind) => {
                self.request("inputs", "/inputs", Some(json!({"id":id,"kind":kind})))
            }
            Pin(id) => {
                let mut ids = list(&get(&self.data, "apps")["dock"]).to_vec();
                if ids.iter().any(|a| a == &id) {
                    ids.retain(|a| a != &id)
                } else {
                    ids.push(json!(id))
                }
                self.save_dock(ids)
            }
            // Nobody answers yet: the note stays, and the page opens by itself.
            Retry if self.page == Pc && self.starting() => self.say(STARTING),
            Retry => {
                // Refresh also looks for header pictures again.
                self.headers_again = true;
                self.load()
            }
            Update => {
                let u = get(&self.data, "update");
                if matches!(strv(&u["phase"]), "downloading" | "installing" | "checking") {
                    return;
                }
                let action = if u["available"] == true { "install" } else { "check" };
                self.request("update", "/update", Some(json!({"action":action})));
                if self.wait.contains("update") {
                    self.data.entry("update".into()).or_insert_with(|| json!({}))["phase"] = json!(if action == "check" { "checking" } else { "downloading" });
                    self.redraw_menus()
                }
            }
            Submenu(kind) => match crate::settings::at_the_side(&self.data, kind) {
                Some(page) => self.show(Options(Section::Page(page))),
                None => {
                    self.submenu = Some(kind);
                    self.show(Launcher)
                }
            },
            Shelf(slot, v) => self.set_shelf(slot, v),
            HideAnime(id, title, hide) => self.hide_anime(id, title, hide),
        }
    }
    fn rating_target(&self) -> Option<(&str, u64)> {
        let m = self.menus.last()?;
        if !self.page.catalog()
            || m.kind != Episodes
            || !get(&self.data, &format!("list-{}", self.page.kind()))["ratings"].is_object()
        {
            return None;
        }
        if m.side || m.current().at < episode_start(m.current()) || self.data.contains_key("pending-season") {
            return None;
        }
        let tile = m.current().selected()?;
        let Open(route) = &tile.action else {
            return None;
        };
        Some((&tile.title, route["episode"].as_u64()?))
    }
    fn home_target(&self) -> Option<(&str, bool)> {
        if self.unlit {
            return None;
        }
        if !self.closing && self.context_menu.is_none() {
            // Held, the season button lists them all.
            if self.menus.last().is_some_and(|m| m.kind == Episodes && !m.side && matches!(m.current().selected().map(|t| &t.action), Some(Adjust("season")))) {
                return Some(("season", false));
            }
            if let Some((name, _)) = self.rating_target() {
                return Some((name, false));
            }
        }
        // Nothing is held on the way back.
        if self.menus.last().is_some_and(|m| m.arrow) {
            return None;
        }
        if self.menus.last().is_some_and(|m| m.kind == Hdmi) {
            return self.hdmi_target().filter(|_| !self.closing && self.context_menu.is_none()).map(|id| (id, false));
        }
        if !self.closing && self.context_menu.is_none() {
            if let Some(m) = self
                .menus
                .last()
                .filter(|m| m.kind == Options(Section::Picture))
            {
                if let Preset(id) = &m.current().selected()?.action {
                    return Some((id, false));
                }
            }
            if let Some(m) = self
                .menus
                .last()
                .filter(|m| m.kind == Options(Section::Profiles))
            {
                if let SwitchProfile(id) = &m.current().selected()?.action {
                    return Some((id, false));
                }
            }
        }
        if let Some(m) = self
            .menus
            .last()
            .filter(|m| matches!(m.kind, Launcher | Television))
        {
            if self.context_menu.is_none() && !m.reordering && !self.closing {
                if m.side && m.groups[m.group].key != "power" {
                    return Some((m.groups[m.group].key, false));
                }
                // A setting can be moved on its page.
                if !m.side && m.current().items.len() > 1 {
                    if let Some(t) = m.current().selected().filter(|t| !t.id.is_empty()) {
                        return Some((t.id, false));
                    }
                }
            }
        }
        if self.menus.last().is_some_and(|m| m.kind == Quick)
            && self.context_menu.is_none()
            && !self.drawer.moving
            && !self.closing
        {
            let b = self.drawer.buttons.get(self.drawer.at)?;
            return Some((&b.id, false));
        }
        // A held OK on a title opens its menu, on the first page and in every list.
        if self.page.catalog() && self.menus.is_empty() && self.at > 0 && self.context_menu.is_none() && !self.closing {
            let r = &self.rows[self.at];
            if !matches!(r.key, "featured" | "hero") {
                if let Detail(item) = &r.selected()?.action {
                    return Some((strv(&item["initialId"]), false));
                }
            }
        }
        if self.page.catalog()
            || self.page == Pc
            || !self.menus.is_empty()
            || self.at == 0
            || self.context_menu.is_some()
            || self.moving_dock
            || self.wall_control.is_some()
            || get(&self.data, "picking") == true
            || self.ports_dark()
        {
            return None;
        }
        let r = &self.rows[self.at];
        match &r.selected()?.action {
            Launch(id) | Wall(id) => Some((id.as_str(), r.title == "Inputs")),
            _ => None,
        }
    }
    /// Another app comes in front. The service hears which page was left, for the Home button and Recently opened: the question
    /// that tells it otherwise can be 9 s old.
    pub fn leave_note(&mut self) {
        if !self.panel_mode() {
            self.request("left", &format!("/scarlet/left?page={}", self.page.kind()), None)
        }
    }
    /// Something took the keys while Scarlet is still in sight: an app chosen during the start still opens.
    pub fn lose_focus(&mut self) {
        let chosen = self.first_launch.take();
        self.suspend();
        self.first_launch = chosen
    }
    pub fn suspend(&mut self) {
        // Changes that wait for their moment go out now: out of sight nothing is sent any more. Their lanes keep the order.
        if self.volume_due.take().is_some() {
            self.request("volume", "/volume", Some(get(&self.data, "volume").clone()))
        }
        self.send_late();
        self.svc.cancel_signal();
        // Another app is on the screen when Scarlet comes back.
        self.data.remove("signal");
        for (id, on) in std::mem::take(&mut self.next_features) {
            self.request("features", "/connection-features", Some(json!({"id":id,"enabled":on})))
        }
        for change in std::mem::take(&mut self.tv_waiting) {
            self.request("tvset-write", "/tv-settings", Some(tv_settings::body(change)))
        }
        // A password that was half typed does not stay behind.
        if self.data.get("keyboard-for").is_some_and(typing::exact) {
            self.menus.retain(|m| m.kind != Keyboard)
        }
        self.typed_away();
        self.unlit = false;
        // What was chosen, said or shown before another app came in front is over.
        self.first_launch = None;
        self.notice = None;
        self.banner_away();
        if self.answered && self.keep_at.is_some() {
            self.keep_home()
        }
        self.play_featured = None;
        if self.player.active() {
            self.stop_video()
        }
        self.cancel_press();
        self.drop_magic();
        // In the other app the pointer went anywhere.
        self.settle_pointer();
        self.pc.cancel_choice();
        self.drop_episodes()
    }
    pub fn cancel_press(&mut self) {
        self.held = None;
    }
    pub fn begin_ok(&mut self, pointer: bool) {
        self.trace(if pointer { "click" } else { "OK down" });
        if self.panel_locked() {
            return;
        }
        self.take_hover();
        if self.video_front() {
            return self.video_key(Key::Ok);
        }
        if self.held.is_some() {
            return;
        }
        if let Some((id, input)) = self.home_target() {
            self.held = Some(HomePress {
                start: Instant::now(),
                pointer,
                id: id.to_owned(),
                input,
                from: None,
            });
        } else {
            self.press(Key::Ok)
        }
    }
    pub fn wait_ms(&self, max: i32) -> i32 {
        let max = self.player.wait_ms(max);
        let max = if !self.wait.contains("volume") {
            self.volume_due.map_or(max, |at| {
                max.min(at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1)
            })
        } else {
            max
        };
        // While a change is under way its answer rings, not the time.
        let max = self.tv_due.filter(|_| !self.wait.contains("tvset-write")).map_or(max, |at| {
            max.min(at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1)
        });
        // A toast starts to fade a quarter of a second before it goes.
        let max = self.notice.as_ref().map_or(max, |(_, end)| {
            let left = end.saturating_duration_since(Instant::now()).as_millis() as i32;
            max.min(if left > 250 { left - 249 } else { left + 1 })
        });
        let max = self.banner_wait().map_or(max, |ms| max.min(ms));
        self.held.as_ref().map_or(max, |h| {
            max.min(HOLD.saturating_sub(h.start.elapsed()).as_millis() as i32 + 1)
        })
    }
    pub fn finish_ok(&mut self, released: Option<bool>) -> bool {
        if released == Some(true) && self.ok_down.take().is_some() {
            // How far the hand came while it pressed does not count.
            self.settle_pointer()
        }
        let Some(h) = self.held.as_ref() else {
            return false;
        };
        let held = h.start.elapsed() >= HOLD;
        if released.map_or(!held, |pointer| pointer != h.pointer) {
            return false;
        }
        let Some(h) = self.held.take() else {
            return false;
        };
        if self.home_target() != Some((h.id.as_str(), h.input)) {
            return false;
        }
        if held {
            self.hold_action()
        } else {
            self.press(Key::Ok);
        }
        true
    }
    /// What a held OK opens for the item under focus (home_target).
    fn hold_action(&mut self) {
        let Some(id) = self.home_target().map(|(id, _)| id.to_owned()) else {
            return;
        };
        self.hold_did = Some((Instant::now(), self.menus.len()));
        if let Some((_, number)) = self.rating_target() {
            return self.show(Options(Section::Rate(Some(number))));
        }
        if id == "season" && self.menus.last().is_some_and(|m| m.kind == Episodes) {
            return self.show(Options(Section::Seasons));
        }
        match self.menus.last_mut() {
            Some(m) if m.kind == Options(Section::Picture) => self.preset_menu(&id),
            Some(m) if m.kind == Options(Section::Profiles) => self.profile_menu(&id),
            Some(m) if matches!(m.kind, Launcher | Television) => self.setting_menu(),
            Some(m) if m.kind == Quick => self.drawer_hold(),
            Some(m) if m.kind == Hdmi => self.hdmi_hold(),
            _ => self.context(),
        }
    }
    pub fn press(&mut self, k: Key) {
        // What is typed can be a search or a name.
        if !matches!(k, Key::Digit(_)) {
            self.trace(&format!("{k:?}"))
        }
        self.play_featured = None;
        self.hero.turn = None;
        if matches!(k, Key::Up | Key::Down | Key::Left | Key::Right) {
            (self.led, self.chip) = (false, false);
            (self.port_led, self.port_off) = (false, false)
        }
        // The same everywhere, where the light goes with the pointer.
        if std::mem::take(&mut self.unlit) && matches!(k, Key::Ok | Key::Full) && !self.video_front() {
            return;
        }
        // Nothing is opened that is not lit: OK and Blue show first which input it would be.
        if matches!(k, Key::Ok | Key::Full) && (self.menus.is_empty() || self.closing) && self.context_menu.is_none() && self.ports_dark() {
            (self.port_led, self.port_off) = (false, false);
            return;
        }
        if self.panel_locked() {
            if matches!(k, Key::Back) {
                self.panel.as_mut().unwrap().exit = true;
            }
            return;
        }
        if self.player.active() && matches!(k, Key::Quick | Key::Inputs) {
            return self.video_shortcut(k);
        }
        if self.video_front() {
            return self.video_key(k);
        }
        if Self::is_magic(k) {
            return self.magic_key(k);
        }
        // Moving in the episode panel does not cancel the list it is waiting for; leaving it does.
        let episodes = self
            .menus
            .last()
            .is_some_and(|m| matches!(m.kind, Options(Section::PcEpisodes) | Episodes));
        if self.page == Pc && !matches!(k, Key::Ok) && !(episodes && !matches!(k, Key::Back)) {
            self.pc.cancel_choice();
        }
        self.cancel_press();
        if self.page.catalog() && matches!(k, Key::Green) {
            self.pointer_rest = Some((Instant::now(), None));
            return;
        }
        if matches!(k, Key::Back) {
            self.first_launch = None
        }
        if self.context_menu.is_some() {
            match k {
                Key::Full => return self.close_context(),
                Key::Quick | Key::Inputs | Key::Settings => self.close_context(),
                _ => return self.context_key(k),
            }
        }
        if self.moving_dock {
            return self.move_dock(k);
        }
        if self.closing {
            if matches!(k, Key::Back) {
                return;
            }
            self.menus.clear();
            self.closing = false
        }
        match k {
            Key::Quick if self.menus.iter().any(|m| m.kind == Quick) => return self.dismiss(Quick),
            Key::Quick => return self.show(Quick),
            Key::Full => return self.item_options(),
            Key::Inputs if self.menus.iter().any(|m| m.kind == Inputs) => {
                return self.dismiss(Inputs);
            }
            // Stillwater shows the inputs on Home: the button goes to them, and from them back to the apps. With an input that only the
            // picker has, the second press opens the picker: Home would have no way to it.
            Key::Inputs
                if self.panel.is_none()
                    && self.menus.is_empty()
                    && self.page == Home
                    && self.rows.len() == 3
                    && crate::model::layout_of(get(&self.data, "settings"), "home") == "stillwater"
                    && (self.at != 1 || self.ports_dark() || !crate::model::only_in_picker(&self.data)) =>
            {
                // Inputs that are not lit are not reached yet.
                self.at = if self.at == 1 && !self.ports_dark() { 2 } else { 1 };
                (self.port_led, self.port_off) = (false, false);
                return;
            }
            Key::Inputs => return self.show(Inputs),
            Key::Settings => return self.show(Launcher),
            _ => {}
        }
        let dir = if matches!(k, Key::Up | Key::Left) {
            -1
        } else {
            1
        };
        let tabs = self.has_title_tabs();
        if self.arrow_key(k) {
            return;
        }
        if let Some(m) = self.menus.last_mut() {
            if m.kind == Keyboard {
                return self.search_key(k);
            }
            if matches!(m.kind, Launcher | Television) {
                return self.settings_key(k);
            }
            if m.kind == Quick {
                return self.drawer_key(k);
            }
            if m.kind == Hdmi {
                return self.hdmi_key(k);
            }
            if m.kind == Recent {
                return self.recent_key(k);
            }
            if m.current().items.is_empty() {
                if matches!(k, Key::Back) {
                    self.back();
                }
                return;
            }
            if m.kind == Options(Section::Remote) {
                return self.remote_key(k);
            }
            if dialog::is(m.kind) {
                return self.dialog_key(k);
            }
            if m.kind == Options(Section::Sleep) {
                return self.timer_key(k);
            }
            if m.kind == Options(Section::Volume) {
                return self.volume_key(k);
            }
            if m.kind == Options(Section::TvBar) {
                return self.tv_bar_key(k);
            }
            if m.kind == Options(Section::Profiles) {
                let r = &mut m.groups[0];
                let n = r.items.len();
                match k {
                    Key::Up if r.at >= 3 => r.at -= 3,
                    Key::Down if r.at / 3 + 1 < n.div_ceil(3) => r.at = (r.at + 3).min(n - 1),
                    Key::Left if r.at % 3 > 0 => r.at -= 1,
                    Key::Right if r.at % 3 < 2 && r.at + 1 < n => r.at += 1,
                    Key::Back => self.back(),
                    Key::Ok => {
                        let a = r.items[r.at].action.clone();
                        self.act(a)
                    }
                    _ => {}
                }
                return;
            }
            if m.kind == Episodes && m.side {
                return self.title_tabs(k);
            }
            if m.kind == Episodes && m.group > 0 {
                let row = &mut m.groups[m.group];
                match k {
                    Key::Up => m.group -= 1,
                    Key::Down => m.group = (m.group + 1).min(m.groups.len() - 1),
                    Key::Left | Key::Right => row.at = step(row.at, dir, row.items.len()),
                    Key::Ok => {
                        if let Some(a) = row.selected().map(|t| t.action.clone()) {
                            self.act(a)
                        }
                    }
                    Key::Back => self.back(),
                    _ => {}
                }
                return;
            }
            // The inputs as tiles in a row: Up goes to Manage inputs, Down back to the tile.
            if m.kind == Inputs && crate::model::crimson(get(&self.data, "settings"), "picker") && !matches!(k, Key::Ok | Key::Back) {
                let r = &mut m.groups[0];
                let manage = r.items.len() - 1;
                match k {
                    Key::Left | Key::Right if r.at < manage => r.at = step(r.at, dir, manage),
                    Key::Up if r.at < manage => (m.was, r.at) = (r.at, manage),
                    Key::Down if r.at == manage && manage > 0 => r.at = m.was.min(manage - 1),
                    _ => {}
                }
                return;
            }
            let cards = m.kind == Inputs && crate::model::tempest(get(&self.data, "settings"), "picker");
            let groups = m.groups.len();
            let r = &mut m.groups[m.group];
            if m.kind == Episodes && !matches!(k, Key::Ok | Key::Back) {
                // Buttons in a row under the title, episodes in columns, then the shelves below.
                let start = episode_start(r);
                let cols = episode_columns(episode_layout(&self.data, self.page));
                let len = r.items.len();
                if r.at < start {
                    match k {
                        Key::Left => r.at = r.at.saturating_sub(1),
                        Key::Right => r.at = (r.at + 1).min(start - 1),
                        // To the episode Play names on PC, the one in progress, else the first.
                        Key::Down if start < len => {
                            let play = r.items[0].action.clone();
                            let list = &r.items[start..];
                            r.at = start
                                + list
                                    .iter()
                                    .position(|t| matches!(t.action, PcTitle(_)) && t.action == play)
                                    .or_else(|| list.iter().position(|t| t.progress > 0.))
                                    .unwrap_or(0)
                        }
                        Key::Down if groups > 1 => m.group = 1,
                        Key::Up if tabs => {
                            m.side = true;
                            self.rows[0].at = tab_on(&self.rows[0])
                        }
                        _ => {}
                    }
                    return;
                }
                let (row, col) = ((r.at - start) / cols, (r.at - start) % cols);
                match k {
                    Key::Up if row == 0 => r.at = 0,
                    Key::Up => r.at -= cols,
                    Key::Down if start + (row + 1) * cols < len => {
                        r.at = (r.at + cols).min(len - 1)
                    }
                    Key::Down if groups > 1 => m.group = 1,
                    Key::Left if col > 0 => r.at -= 1,
                    Key::Right if col + 1 < cols && r.at + 1 < len => r.at += 1,
                    _ => {}
                }
                return;
            }
            let Some(a) = r.selected().map(|v| v.action.clone()) else {
                return;
            };
            match k {
                Key::Up | Key::Down => r.at = step(r.at, dir, r.items.len()),
                Key::Left | Key::Right if cards => r.at = step(r.at, dir, r.items.len()),
                Key::Back => self.back(),
                Key::Left | Key::Right if matches!(a, CatalogChange(..)) => {
                    if let CatalogChange(p, name) = a {
                        self.adjust_catalog(p, name, dir)
                    }
                }
                Key::Left | Key::Right if matches!(a, Adjust(_)) => {
                    if let Adjust(name) = a {
                        self.change(name, dir)
                    }
                }
                Key::Ok if m.kind == Inputs && matches!(a, Launch(_)) => {
                    if self.panel.is_none() {
                        self.dismiss(Inputs)
                    }
                    self.act(a);
                }
                Key::Ok => self.act(a),
                _ => {}
            }
            return;
        }
        if self.wall_control.is_some() {
            return self.gallery_key(k);
        }
        if matches!(k, Key::Back) {
            return self.back();
        }
        if self.page == Pc && self.pc_move(k) {
            return;
        }
        if self.page == Home {
            let layout = crate::model::layout_of(get(&self.data, "settings"), "home");
            let (water, icons) = (layout == "stillwater", layout == "icons");
            let ports = self.rows.len() == 3;
            // Stillwater: inputs and apps are one row for the keys, the inputs at the end the viewer wants.
            if water && ports && self.at > 0 {
                let right = get(&self.data, "settings")["hdmiSide"] == "right";
                let row = &self.rows[self.at];
                let (first, last) = (row.at == 0, row.at + 1 == row.items.len());
                // Out of the inputs towards the apps, and back.
                let (away, back) = if right { (Key::Left, Key::Right) } else { (Key::Right, Key::Left) };
                let same = |a: Key| std::mem::discriminant(&a) == std::mem::discriminant(&k);
                if self.at == 1 && same(away) && if right { first } else { last } {
                    self.at = 2;
                    self.rows[2].at = if right { self.rows[2].items.len() - 1 } else { 0 };
                    return;
                }
                if self.at == 2 && same(back) && if right { last } else { first } {
                    self.at = 1;
                    self.rows[1].at = if right { 0 } else { self.rows[1].items.len() - 1 };
                    return;
                }
            }
            if icons && ports && self.port_key(k) {
                return;
            }
            match k {
                // To the open input: nothing opens on arrival.
                Key::Up if self.at == 2 && ports && icons => {
                    self.at = 1;
                    return;
                }
                Key::Up if self.at == 2 && ports && !water => return self.focus_port_above_dock(),
                Key::Up => {
                    if self.at > 0 {
                        self.home_row = self.at
                    }
                    self.at = 0;
                    self.rows[0].at = 0;
                    return;
                }
                Key::Down if water && self.at > 0 => return self.go(Apps),
                Key::Down if self.at + 1 < self.rows.len() => {
                    // Down from the header leads back to where it was left.
                    self.at = if water && ports && self.at == 0 && self.home_row == 1 { 1 } else { self.rows.len() - 1 };
                    return;
                }
                Key::Down if water || glass_layout(crate::model::look(&self.data, "home")) => return self.go(Apps),
                _ => {}
            }
        }
        if self.page == Walls
            && ((self.at == 1 && matches!(k, Key::Up)) || (self.at == 0 && matches!(k, Key::Down)))
        {
            self.wall_control = Some(if self.at == 1 {
                [0, 4, 5, 6][self.rows[1].at.min(3)]
            } else {
                0
            });
            self.at = 0;
            return;
        }
        if self.page == Apps
            && get(&self.data, "picking") != true
            && matches!(k, Key::Up)
            && self.at == 1
            && glass_layout(crate::model::look(&self.data, "home"))
        {
            return self.go(Home);
        }
        if self.page.catalog() && !self.data.contains_key("browse") {
            let layout = crate::model::catalog_layout(&self.data, self.page);
            if layout == "Apple TV" && !crate::model::dynamic(get(&self.data, "settings")) {
                if self.at == 0 {
                    let r = &mut self.rows[0];
                    match k {
                        Key::Up | Key::Down => {
                            r.at = step(r.at, dir, r.items.len());
                            return;
                        }
                        Key::Right => {
                            self.at = usize::from(self.rows.len() > 1);
                            return;
                        }
                        Key::Left => return,
                        _ => {}
                    }
                } else if matches!(k, Key::Left) && self.rows[self.at].at == 0 {
                    self.at = 0;
                    return;
                }
            }
            let cfg = get(&self.data, "settings");
            // At the left the buttons come first: from the last of them Right goes on to the words.
            let ends = !(crate::model::bar_left(cfg) && crate::model::dynamic(cfg));
            let h = &mut self.rows[0];
            if let Some(start) = h.items.iter().position(|t| matches!(t.action, Channel(_))) {
                let active = h
                    .items
                    .iter()
                    .rposition(|t| t.checked)
                    .unwrap_or(start)
                    .max(start);
                match (self.at, k) {
                    (0, Key::Down) if h.at < start => {
                        h.at = active;
                        return;
                    }
                    (0, Key::Up) if h.at >= start => {
                        h.at = usize::from(crate::model::arrow(h));
                        return;
                    }
                    (0, Key::Left) if h.at == start => return,
                    (0, Key::Right) if h.at + 1 == start && ends => return,
                    (1, Key::Up) => {
                        h.at = active;
                        self.at = 0;
                        return;
                    }
                    _ => {}
                }
            }
        }
        let cfg = get(&self.data, "settings");
        let left = crate::model::bar_left(cfg) && crate::model::bar_used(cfg, self.page);
        let sub = crate::model::subpage(cfg, self.page);
        let r = &mut self.rows[self.at];
        let Some(a) = r.selected().map(|v| v.action.clone()) else {
            return;
        };
        match k {
            Key::Left | Key::Right if left && self.at == 0 => r.at = render::bar::beside(r, sub, left, dir),
            Key::Left | Key::Right => r.at = step(r.at, dir, r.items.len()),
            Key::Up | Key::Down => {
                let at = r.at;
                let next = step(self.at, dir, self.rows.len());
                if next != self.at
                    && self.at != 0
                    && next != 0
                    && (!self.page.catalog()
                        || self.data.contains_key("browse")
                        || crate::model::catalog_layout(&self.data, self.page) == "Gallery")
                    && self.page != Home
                {
                    self.rows[next].at = at.min(self.rows[next].items.len() - 1)
                } else if next != self.at && self.at != 0 && next != 0 && self.page.catalog() {
                    self.nearest_card(next)
                }
                self.at = next
            }
            Key::Ok => {
                if matches!(r.key, "featured" | "hero") && r.at == 0 {
                    return self.act(Featured(0));
                }
                if self.page == Apps && self.at > 0 && get(&self.data, "picking") == true {
                    if let Launch(id) = a {
                        return self.act(Pin(id));
                    }
                }
                if !self.data.contains_key("browse")
                    && self.rows.len() == 1
                    && matches!(a,Go(p) if p==self.page)
                {
                    self.act(Retry)
                } else {
                    self.act(a)
                }
            }
            Key::Green if self.page == Apps || r.title == "Dock" => {
                if let Launch(id) = a {
                    self.act(Pin(id))
                }
            }
            _ => {}
        }
    }
    /// Up and Down between shelves go to the card straight above or below (Aurora's nearbyCard).
    fn nearest_card(&mut self, next: usize) {
        let layout = crate::model::catalog_layout(&self.data, self.page);
        let (from, to) = (&self.rows[self.at], &self.rows[next]);
        let hero = |r: &Row| matches!(r.key, "featured" | "hero");
        if hero(from) || hero(to) || layout == "Spotlight" || (layout == "Blue Crimson" && self.page == Anime) {
            return;
        }
        let [w, _, pitch, inset, _] = rail(from.key, layout);
        let center = inset + from.at as f32 * pitch - from.target + w / 2.;
        let [w, _, pitch, inset, _] = rail(to.key, layout);
        let at = ((center + to.target - inset - w / 2.) / pitch)
            .round()
            .max(0.) as usize;
        self.rows[next].at = at.min(self.rows[next].items.len() - 1)
    }
    pub fn pointer_locked(&self) -> bool {
        self.video_front() && self.player.lock_pointer()
    }
    pub fn pointer_awake(&mut self, x: f32, y: f32, click: bool) -> bool {
        if self.pointer_locked() && !click {
            return false;
        }
        // The hand that presses OK moves the remote before it lets go: until then the press keeps what it began on, or it is lost
        // without a word (the owner, 2026-12-25). Only far off the item under the pointer it is given up.
        let down = self.ok_down.is_some_and(|at| at.elapsed() < Duration::from_secs(2));
        if !click && (down || self.held.as_ref().is_some_and(|h| h.from.is_some_and(|(a, b)| (x - a).hypot(y - b) < 80.))) {
            return false;
        }
        if let Some((at, anchor)) = &mut self.pointer_rest {
            if !click {
                if at.elapsed() < HOLD {
                    return false;
                }
                let (a, b) = *anchor.get_or_insert((x, y));
                if (x - a).hypot(y - b) < 24. {
                    return false;
                }
            }
            self.pointer_rest = None;
        }
        true
    }
    /// An input of Home stays lit only as long as the pointer is over the inputs (the owner, 2026-12-25). The arrows and OK bring the
    /// light back; a focus they gave stays. True when something changed.
    fn leave_ports(&mut self, (x, y): (f32, f32), over: Option<Focus>) -> bool {
        if self.page != Home || self.moving_dock || self.context_menu.is_some() {
            return false;
        }
        let ports = |i: usize| self.rows.get(i).is_some_and(|r| r.title == "Inputs");
        if !self.menus.is_empty() {
            // Over a panel it is not over the inputs: none is lit when the panel goes.
            let gone = self.port_led && ports(self.at);
            self.port_off |= gone;
            return false;
        }
        if let Some(Focus::Body(i, _)) = over {
            self.port_led = ports(i);
            return std::mem::take(&mut self.port_off);
        }
        if self.port_off || !self.port_led || !ports(self.at) {
            return false;
        }
        // The gap between two of them is no way out.
        let near = self.hits.iter().filter(|h| matches!(h.1, Focus::Body(i, _) if i == self.at)).map(|h| h.0)
            .reduce(|a, b| {
                let (l, t) = (a[0].min(b[0]), a[1].min(b[1]));
                [l, t, (a[0] + a[2]).max(b[0] + b[2]) - l, (a[1] + a[3]).max(b[1] + b[3]) - t]
            })
            // Between two pictures nothing is known.
            .is_none_or(|[l, t, w, h]| x >= l && x < l + w && y >= t && y < t + h);
        self.port_off = !near;
        self.port_off
    }
    /// The pointer is over nothing: with "Light only under the pointer" what it was on goes dark. True when something changed.
    fn leave_light(&mut self, click: bool) -> bool {
        // What Quick Settings was left with says nothing once it is closed.
        let quick = self.menus.iter().any(|m| m.kind == Quick) && (self.drawer.moving || self.drawer.adjusting || self.drawer.sizing);
        let moves = self.moving_dock || quick || self.hdmi_moving() || self.menus.last().is_some_and(|m| m.reordering);
        if click || moves || self.unlit || get(&self.data, "settings")["pointerLeaves"] != true {
            return false;
        }
        if let Some(m) = self.menus.last_mut() {
            m.hover = None
        }
        self.unlit = true;
        true
    }
    /// No input of Home is lit, although one of them has the focus.
    pub(super) fn ports_dark(&self) -> bool {
        self.port_off && self.page == Home && self.rows.get(self.at).is_some_and(|r| r.title == "Inputs")
    }
    /// OK as a click. The TV sends it so as soon as the remote trembled after an arrow, and its pointer can lie anywhere, unseen. Until the
    /// pointer really moved (pointer_rest) the press is for what is lit, not for what happens to be under it (the owner, 2026-12-25).
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        let rests = self.pointer_rest.is_some_and(|(_, from)| from.is_none_or(|(a, b)| (x - a).hypot(y - b) < 24.));
        let free = self.held.is_none();
        let changed = if rests {
            self.begin_ok(true);
            self.ok_down = Some(Instant::now());
            true
        } else {
            self.pointer_awake(x, y, true) && self.pointer(x, y, true)
        };
        if let Some(h) = self.held.as_mut().filter(|h| free && h.pointer) {
            h.from = Some((x, y))
        }
        changed
    }
    /// A click on an empty place of a page is for what is lit as well: a press is never lost without a sign. An input that went dark is lit
    /// again first, and goes dark again when the pointer moves on.
    fn click_beside(&mut self) -> bool {
        if !self.menus.is_empty() || self.context_menu.is_some() {
            return false;
        }
        let dark = self.ports_dark();
        self.begin_ok(true);
        self.ok_down = Some(Instant::now());
        self.port_led |= dark;
        self.settle_pointer();
        true
    }
    pub fn pointer(&mut self, x: f32, y: f32, click: bool) -> bool {
        // A click puts down what is being moved, wherever it lands, and changes nothing else.
        if click && self.hdmi_moving() {
            self.hdmi_drop(true);
            return true;
        }
        if click {
            self.play_featured = None;
        }
        if self.panel_locked() {
            return false;
        }
        self.magic.pointer = Some((x, y));
        self.magic.moved = Some(Instant::now());
        self.led = true;
        // Off the season again, also into empty space.
        let lit = std::mem::take(&mut self.chip);
        if self.video_front() {
            return self.video_pointer(x, y, click);
        }
        if self.closing {
            self.cancel_press();
            return false;
        }
        if !click && self.drag_to(x) {
            return true;
        }
        // The slider of the size belongs to the pointer until the next press: the panel moves under it as the size changes.
        if !click && self.drawer.sizing && self.context_menu.is_none() && self.menus.last().is_some_and(|m| m.kind == Quick) {
            return false;
        }
        let Some(&(_, f)) = self
            .hits
            .iter()
            .rev()
            .find(|([l, t, w, h], _)| x >= *l && x < l + w && y >= *t && y < t + h)
        else {
            if self.held.as_ref().is_some_and(|h| h.pointer) {
                self.cancel_press();
            }
            let left = self.leave_ports((x, y), None) | self.leave_light(click);
            return click && (self.click_outside() || self.click_beside()) || lit || left;
        };
        let left = self.leave_ports((x, y), Some(f));
        if f == Focus::Card {
            // Slid off the pressed button into the gap beside it.
            if self.held.as_ref().is_some_and(|h| h.pointer) {
                self.cancel_press();
            }
            return left | self.leave_light(click);
        }
        if self.moving_dock {
            if click {
                self.move_dock(Key::Ok);
            }
            return click;
        }
        if self.context_menu.is_some() != matches!(f, Focus::Context(_)) {
            return self.leave_light(click);
        }
        let lit = lit | std::mem::take(&mut self.unlit);
        if let Focus::Detail(i) = f {
            // Slid off the pressed row onto the last column: that press is over.
            if self.held.as_ref().is_some_and(|h| h.pointer) {
                self.cancel_press();
            }
            if click {
                self.press_detail(i)
            }
            return click || lit;
        }
        self.pointer_rest = None;
        if self.page == Pc && !self.pc.pending.is_empty() && !self.pc.pending.starts_with("pc-episodes-") {
            let focus = self.menus.last().map_or_else(
                || Focus::Body(self.at, self.rows[self.at].at),
                |m| Focus::Option(m.group, m.current().at),
            );
            if f != focus {
                self.pc.cancel_choice();
            }
        }
        let before = self.settings_place();
        let was = self.passing();
        // Where the categories stand beside their page, passing over one opens it only when the viewer wants that.
        let free = get(&self.data, "settings")["pointerNav"] == "free" || !self.menus.last().is_some_and(|m| matches!(crate::settings::design(&self.data, m.kind), "sidebar" | "columns"));
        match f {
            Focus::Body(0, j) if self.menus.last().is_some_and(|m| m.kind == Episodes) => {
                if j >= header_end(&self.rows[0]) {
                    return false;
                }
                self.rows[0].at = j;
                self.menus.last_mut().unwrap().side = true
            }
            Focus::Body(i, j) => {
                self.wall_control = None;
                if let Some(r) = self.rows.get_mut(i) {
                    if j >= r.items.len() {
                        return false;
                    }
                    self.at = i;
                    r.at = j
                } else {
                    return false;
                }
            }
            Focus::Category(i) => {
                if let Some(m) = self.menus.last_mut() {
                    if i >= m.groups.len() {
                        return false;
                    }
                    if m.reordering {
                        // A picked-up category follows the pointer; a setting does not leave its page.
                        if !m.side {
                            return false;
                        }
                        if m.groups[i].key != "power" && i != m.group {
                            let picked = m.groups.remove(m.group);
                            m.groups.insert(i, picked);
                            m.turn_to(i);
                        }
                    } else if free || i == m.group {
                        m.turn_to(i);
                    } else {
                        // Only marked: a press opens it.
                        m.hover = Some(i)
                    }
                    m.side = true
                }
            }
            Focus::Option(i, j) => {
                if let Some(m) = self.menus.last_mut() {
                    if m.kind == Episodes && i < m.groups.len() && j < m.groups[i].items.len() {
                        m.group = i
                    }
                    if i != m.group || j >= m.current().items.len() {
                        return false;
                    }
                    if m.reordering {
                        // A picked-up setting follows the pointer; a category does not go into its page.
                        if m.side {
                            return false;
                        }
                        let row = m.page_mut();
                        let at = row.at;
                        row.shift(at, j);
                        if click {
                            self.press(Key::Ok)
                        }
                        return true;
                    }
                    m.side = false;
                    m.hover = None;
                    m.arrow = false;
                    if m.kind == Options(Section::Sleep) && j == 0 {
                        // Between the two columns, wherever the panel stands.
                        let middle = self.hits.iter().find(|h| h.1 == f).map_or(1672., |(q, _)| q[0] + q[2] / 2.);
                        self.wheel.column = usize::from(x >= middle)
                    }
                    if matches!(m.kind, Launcher | Television) {
                        m.page_mut().at = j
                    } else {
                        m.groups[i].at = j
                    }
                }
            }
            Focus::Arrow => {
                let Some(m) = self.menus.last_mut().filter(|m| m.back) else { return false };
                m.arrow = true
            }
            Focus::Control(i) if self.menus.last().is_some_and(|m| m.kind == Hdmi) => {
                let Some(c) = self.hdmi.cells.get(i) else { return false };
                // Passing over the pages of the rail opens none of them: a press does.
                let page = matches!(c.what, hdmi::What::Page(p) if self.hdmi.page.is_some_and(|now| now != p));
                if page && click && self.hdmi.moving.is_none() {
                    let to = c.id.clone();
                    self.cancel_press();
                    self.hdmi_go(to);
                    return true;
                }
                if !page && self.hdmi.moving.is_none() && self.hdmi.at != c.id {
                    self.hdmi.at = c.id.clone();
                    self.hdmi.solo = None;
                    self.hdmi.reveal()
                }
            }
            Focus::Control(i) => {
                if !self.menus.last().is_some_and(|m| m.kind == Quick)
                    || i >= self.drawer.buttons.len()
                {
                    return false;
                }
                if !self.drawer.moving {
                    if self.drawer.at != i {
                        self.drawer.adjusting = false;
                        self.drawer.sizing = false;
                    }
                    self.drawer.at = i;
                    self.drawer.reveal();
                }
            }
            Focus::RecentTile(i, lane) => {
                let Some(m) = self.menus.last_mut().filter(|m| m.kind == Recent) else {
                    return false;
                };
                if i >= m.current().items.len() && !m.current().items.is_empty() {
                    return false;
                }
                m.groups[0].at = i;
                self.recent_lane = lane;
            }
            Focus::Context(i) => {
                if let Some(menu) = &mut self.context_menu {
                    if i < menu.items.len() {
                        menu.at = i
                    } else {
                        return false;
                    }
                } else {
                    return false;
                }
            }
            Focus::Gallery(i) => {
                self.wall_control = Some(i);
                self.at = 0;
            }
            Focus::Season if click => {
                self.show(Options(Section::Seasons));
                return true;
            }
            Focus::Season => {
                self.chip = true;
                return true;
            }
            Focus::Card | Focus::Detail(_) => {}
        }
        self.read_privacy(before);
        if self
            .held
            .as_ref()
            .is_some_and(|h| self.home_target() != Some((h.id.as_str(), h.input)))
        {
            self.cancel_press()
        }
        // A pointer that only moves about on the same thing changes nothing, and nothing is drawn for it.
        let changed = click || lit || left || was != self.passing();
        if click && !self.click_part(f, x, y) {
            self.begin_ok(true);
        }
        changed
    }
    /// All that a pointer that passes over something can change on the screen.
    fn passing(&self) -> impl PartialEq {
        (
            (self.at, self.rows.get(self.at).map(|r| r.at), self.rows[0].at, self.wall_control, self.unlit, self.chip, self.menus.len()),
            self.menus.last().map(|m| (m.group, m.current().at, m.side, m.hover, m.arrow)),
            (self.drawer.at, self.drawer.adjusting, self.drawer.sizing, self.recent_lane, self.wheel.column, self.context_menu.as_ref().map(|c| c.at), self.hdmi.at.clone()),
        )
    }
    fn episode_art(&mut self) {
        if self.page != Anime
            || self.closing
            || !matches!(
                episode_layout(&self.data, Anime),
                "Title page" | "Thumbnails"
            )
        {
            return;
        }
        let Some(menu) = self.menus.last().filter(|m| m.kind == Episodes) else {
            return;
        };
        if menu.group != 0 {
            return;
        }
        let r = menu.current();
        let Some(Open(route)) = r.items.get(r.at.max(episode_start(r))).map(|t| &t.action) else {
            return;
        };
        let Some(n) = route["episode"]
            .as_u64()
            .filter(|n| (1..=100000).contains(n))
        else {
            return;
        };
        let from = ((n - 1) / 48) * 48 + 1;
        let key = format!("stills-{}-{from}", self.serial);
        if self.wait.iter().any(|k| k.starts_with("stills-"))
            || get(&self.data, "still-page")[&key] == true
            || get(&self.data, "still-failed") == key.as_str()
        {
            return;
        }
        let a = &get(&self.data, "detail")["result"]["anime"];
        let anilist = if a["anilist_id"].is_null() {
            &a["anilist"]
        } else {
            &a["anilist_id"]
        };
        if anilist.is_null() && a["kitsu_id"].is_null() {
            return;
        }
        let q = json!({"kind":"stills","kitsu":a["kitsu_id"],"anilist":anilist,"from":from,"to":from+47,"single":true});
        if self.svc.request(&key, "/catalog/anime", Some(q)) {
            self.wait.insert(key);
        }
    }
    pub fn update(&mut self, g: &mut Gpu) -> Result<bool, String> {
        self.typed_away();
        // The menu was left another way than with OK or BACK while a button of it was being moved.
        if self.hdmi.moving.is_some() && !self.hdmi_open() {
            self.hdmi_drop(false)
        }
        // At cold boot webOS can start the native app before the local daemon.
        // Retry reads only. Never replay a setting change or another action. An app chosen before
        // the service was there opens once, unless the viewer went elsewhere meanwhile (first_launch).
        if self.reconnect.is_some_and(|at| Instant::now() >= at) {
            self.reconnect = None;
            self.resume();
        }
        if self.answered && self.keep_at.is_some_and(|at| Instant::now() >= at) {
            self.keep_home()
        }
        if self.volume_due.is_some_and(|t| Instant::now() >= t) && !self.wait.contains("volume") {
            self.volume_due = None;
            self.request("volume", "/volume", Some(get(&self.data, "volume").clone()));
        }
        if self.tv_due.is_some_and(|t| Instant::now() >= t) && !self.wait.contains("tvset-write") {
            self.send_late()
        }
        self.follow_signal();
        // A banner and a toast need a frame of their own to come and to go.
        let mut dirty = self.sky.as_ref().is_some_and(fireworks::Sky::due)
            || self.banner_moves()
            || self.notice.as_ref().is_some_and(|(_, end)| end.saturating_duration_since(Instant::now()) <= Duration::from_millis(250));
        if self.page.catalog() && !self.sleeping() {
            self.ask_hero()
        }
        // Also while the focus is on the tabs: only on My list and Details it waits, which act on the title that stands there.
        if self.at <= 1
            && self.page.catalog()
            && !self.sleeping()
            && self.menus.is_empty()
            && self.held.is_none()
            && self
                .rows
                .get(1)
                .is_some_and(|r| matches!(r.key, "featured" | "hero"))
            && self.rows[1].at == 0
            // Only the layout Watched has the button that pauses it; elsewhere nobody could start it again.
            && (self.rows.get(1).is_none_or(|r| r.key != "featured") || get(&self.data, "featured-paused") != true)
        {
            let (stands, due) = (self.featured_at.elapsed(), Duration::from_secs(crate::shell::catalog_settings::hero_seconds(&self.data, self.page)));
            if stands >= due {
                let marks: Vec<&Tile> = self.rows[1].items.iter().filter(|t| matches!(t.action, Featured(4..))).collect();
                let titles = marks.len();
                let n = marks.iter().position(|t| t.checked).unwrap_or(0) as u64;
                // It waits for the next picture, up to 4 s, so text and picture change together.
                let ready = marks.get((n as usize + 1) % titles.max(1)).is_none_or(|t| {
                    let there = |key: &str| g.cached(key) || self.failed.contains_key(key);
                    (t.about.is_empty() || there(&format!("{}#hero", t.about))) && (t.note.is_empty() || there(&t.note)) || stands >= due + Duration::from_secs(4)
                });
                if titles < 2 {
                    self.featured_at = Instant::now()
                } else if ready {
                    self.hero.turn = Some((Instant::now(), self.rows[1].items[0].clone()));
                    self.show_featured((n + 1) % titles as u64);
                    self.featured_at = Instant::now();
                    self.turned = Some((Instant::now(), n));
                    dirty = true;
                }
            }
        } else {
            self.featured_at = Instant::now();
        }
        if self.player.active() {
            dirty |= self.update_video()
        }
        // Whose the coloured buttons are changes with it, and the question for the next button can be 9 s old.
        let video = self.player.active();
        #[cfg(feature = "diagnostics")]
        let video = video && TELL_VIDEO.load(std::sync::atomic::Ordering::Relaxed);
        if !self.panel_mode() && video != self.video_told && !self.wait.contains("video-told") {
            self.video_told = video;
            self.request("video-told", if video { "/scarlet/video?on=1" } else { "/scarlet/video?on=0" }, None)
        }

        if self.inputs_poll.is_some_and(|when| Instant::now() >= when) {
            // Under another panel nothing is asked, but it goes on once that has left.
            // The name of a receiver that just started, or a phone that connects: asked for while the page is open.
            let cast = match self.menus.last().map(|m| m.kind) {
                Some(Options(Section::Cast(id))) if id != "discovery" && get(&self.data, "features")[id]["enabled"] == true => {
                    (id == "miracast" || strv(&get(&self.data, "connection")["name"]).is_empty()).then_some(id)
                }
                _ => None,
            };
            let panel = self.panel_mode() && !self.panel_parked();
            let tabs = panel && self.menus.last().is_some_and(|m| matches!(m.kind, Quick | Hdmi));
            let open = |m: &Menu| matches!(m.kind, Inputs | ManageInputs | Options(Section::Bluetooth)) || panel && matches!(m.kind, Quick | Hdmi);
            let open = !self.closing && (cast.is_some() || self.menus.iter().any(open));
            self.inputs_poll = open.then(|| Instant::now() + Duration::from_millis(if cast.is_some() { 3000 } else if tabs { 2500 } else { 1500 }));
            if let Some(id) = cast.filter(|_| open) {
                self.request(&format!("connection-{id}"), &format!("/connections?id={id}"), None)
            }
            match self.menus.last().filter(|_| open).map(|m| m.kind) {
                Some(Options(Section::Bluetooth)) => self.request("bluetooth", "/bluetooth", None),
                Some(Inputs | ManageInputs) => self.request("inputs", "/inputs", None),
                Some(Quick | Hdmi) if tabs => self.request("inputs", "/inputs", None),
                _ => {}
            }
        }
        self.resync_pc();
        if self.page == Pc && self.pc.poll.is_some_and(|t| Instant::now() >= t) {
            self.ask_plex()
        }
        if self.page == Walls && self.wall_poll.is_some_and(|t| Instant::now() >= t) {
            self.wall_poll = None;
            self.load();
        }
        if self.notice.as_ref().is_some_and(|v| Instant::now() >= v.1) {
            self.notice = None;
            dirty = true
        }
        if !self.panel_mode() {
            dirty |= self.update_clock(false);
        } else {
            self.panel_tick();
            self.panel_wall(g)?;
            // The waiting panel sleeps for hours: panel_event sets the time when it opens, and here it goes on while it is open.
            if !self.panel_parked() {
                dirty |= self.update_clock(false)
            }
        }
        // Workers push an SDL wake when publishing a reply. Several wakes can
        // coalesce before drawing, so recheck once after each texture upload.
        self.drain_replies = false;
        if self.update_at.take_if(|at| *at <= Instant::now()).is_some() && self.menus.iter().any(|m| m.kind == Launcher) {
            self.request("update", "/update", None)
        }
        while let Some(reply) = self.aside_replies.pop_front().or_else(|| self.svc.rx.try_recv().ok()) {
            match reply {
                Reply::Captions(k, track) => {
                    self.wait.remove(&k);
                    dirty |= self.player.captions.receive(&k, track);
                }
                Reply::Ports(ports, at) => dirty |= self.take_ports(ports, at),
                Reply::Button(word) => {
                    let key = match word.as_str() {
                        "control-center" => "quick",
                        "launcher" => "home",
                        "tv-settings" => "tvsettings",
                        other => other,
                    };
                    dirty |= self.stop_saver() | self.service_key(key)
                }
                Reply::Data(k, result) => {
                    let Some(changed) = self.answered(&k) else { continue };
                    let result = result.map(|v| plausible(&k, v));
                    if k == "tvset" && result.as_ref().is_ok_and(|v| v["front"].is_string()) {
                        // The service itself answers again, not its stand-in: it has the menus of the inputs.
                        self.data.remove("no-menu");
                    }
                    if k == "panel-idle" {
                        self.idle_event(result);
                        dirty = true;
                        continue;
                    }
                    if k == "panel-wall" {
                        self.panel_home(strv(&result.as_ref().unwrap_or(&Value::Null)["url"]));
                        dirty = true;
                        continue;
                    }
                    if k == "panel" {
                        // The answer to a session that ended meanwhile says nothing about the next one.
                        if self.panel_parked() {
                            continue;
                        }
                        self.panel_event(result.as_ref().unwrap_or(&Value::Null));
                        dirty = true;
                        continue;
                    }
                    if k == "launch"
                        && self.panel_mode()
                        && result.as_ref().is_ok_and(|r| r["returnValue"] == true)
                    {
                        self.panel.as_mut().unwrap().exit = true;
                    }
                    // Nobody asked for these: when they fail, there is nothing to say.
                    if matches!(k.as_str(), "media-active" | "left" | "bug-state" | "video-told") || k == "libraries" && result.is_err() {
                        continue;
                    }
                    if self.system_reply(&k, &result) {
                        dirty = true;
                        if result.is_err() || k.starts_with("connection-") || matches!(k.as_str(), "wifi-set" | "wifi-join" | "wifi-forget" | "pixel-set" | "app-remove") {
                            continue;
                        }
                    }
                    if k == "signal" {
                        dirty |= self.signal_reply(result);
                        continue;
                    }
                    if k.starts_with("hdmi:") {
                        self.hdmi_reply(&k, result);
                        dirty = true;
                        continue;
                    }
                    if matches!(k.as_str(), "address" | "address-set" | "tvinfo") {
                        match result {
                            Ok(v) => { self.data.insert(if k == "tvinfo" { "tvinfo" } else { "address" }.into(), v); }
                            Err(e) if k == "address-set" => self.say(&e),
                            Err(_) => {}
                        }
                        self.hdmi_again();
                        dirty = true;
                        continue;
                    }
                    if k == "tvset-write" {
                        self.tv_reply(result);
                        dirty = true;
                        continue;
                    }
                    // The page goes on saying that it reads: it is asked for again when the service is there.
                    if k == "tvset" && result.is_err() && self.starting() {
                        continue;
                    }
                    if k == "tvset" && result.is_err() {
                        self.data.insert(k, json!({"failed":true}));
                        self.redraw_menus();
                        self.ask_lg("The TV did not give its settings to Scarlet.");
                        dirty = true;
                        continue;
                    }
                    if k == "privacy-act" {
                        self.privacy_reply(result);
                        dirty = true;
                        continue;
                    }
                    // A read that started before a pending change is older than the drawn prediction.
                    if k == "privacy" && result.is_ok() && self.wait.contains("privacy-act") {
                        continue;
                    }
                    if k == "privacy" && result.is_err() {
                        let busy = result.as_ref().err().is_some_and(|e| e.ends_with("/28)"));
                        if get(&self.data, "privacy")["adblock"].is_object() {
                            // Keep the page and its focus; say what happened.
                            self.say(if busy { "The TV is busy. Try again in a moment." } else { "The TV service did not answer" });
                        } else {
                            self.data.insert(k, json!({"failed":true,"busy":busy}));
                            for menu in &mut self.menus {
                                menu.refresh(&self.data)
                            }
                        }
                        dirty = true;
                        continue;
                    }
                    if k.starts_with("sequel-") {
                        self.sequel_reply(&k, result.unwrap_or(Value::Null));
                        dirty = true;
                        continue;
                    }
                    if k.starts_with("stream-") {
                        self.stream_reply(&k, result);
                        dirty = true;
                        continue;
                    }
                    if matches!(k.as_str(), "news" | "community") {
                        // Too early: its page goes on loading, and asks again with the first answer of the service.
                        if result.is_err() && self.starting() {
                            continue;
                        }
                        self.data
                            .insert(k.clone(), result.unwrap_or_else(|_| json!({"failed":true})));
                        for menu in &mut self.menus {
                            if matches!(menu.kind, Options(Section::Feed(kind)) if kind==k) {
                                menu.refresh(&self.data);
                                dirty = true
                            }
                        }
                        continue;
                    }
                    if k == "bluetooth" && result.is_err() {
                        // Read again every 1.5 s: one message at a time, and none while the service is still starting.
                        if self.notice.is_none() && !self.starting() && self.menus.iter().any(|m| m.kind == Options(Section::Bluetooth)) {
                            let busy = result.as_ref().is_err_and(|e| e.contains("(409/"));
                            self.say(if busy { "Bluetooth is busy. Try again" } else { "Bluetooth did not answer" })
                        }
                        dirty = true;
                        continue;
                    }
                    if k == "saved-index" {
                        if let Ok(mut v) = result {
                            if let Value::Array(mut stored) = v["items"].take() {
                                search::remember(&mut stored, list(get(&self.data, "index-delta")));
                                self.data.insert("tv-index".into(), Value::Array(stored));
                                let browse = get(&self.data, "browse");
                                if self.page == Tv && browse["section"] == "Search" {
                                    let result = search::local_results(
                                        &self.data,
                                        &browse["filters"],
                                        browse["offset"].as_u64().unwrap_or(0),
                                    );
                                    self.data.get_mut("browse").unwrap()["result"] = result;
                                    self.rebuild();
                                    dirty = true;
                                }
                            }
                        }
                        continue;
                    }
                    if k == "list-tv" && self.unsaved.is_some() {
                        self.progress_reply(result.as_ref().ok());
                        // The page follows when the title has ended, and a refusal when the position went out a second time.
                        if self.player.active() || (result.is_err() && self.wait.contains(&k)) {
                            continue;
                        }
                    }
                    if k.starts_with("list-") {
                        let waiting = k == "list-tv"
                            && self.page == Tv
                            && get(&self.data, "browse")["waiting"] == true;
                        let current = k == format!("list-{}", self.page.kind());
                        match result {
                            Ok(v) if v["items"].is_array() => {
                                self.data.insert(k, v);
                                if let Some(view) = self.data.get_mut("browse").filter(|v| current && v["section"] == "Library") {
                                    view["failed"] = Value::Null
                                }
                                if waiting {
                                    self.browse("Refresh");
                                    dirty = true;
                                    continue;
                                }
                                if current {
                                    self.list_follows();
                                    dirty = true
                                }
                            }
                            // It changed somewhere else meanwhile, so this change was refused. The next press works on the new list.
                            Err(e) if changed && e.contains("(409/") => {
                                let url = format!("/catalog-list/{}", &k[5..]);
                                self.request(&k, &url, None);
                                if current {
                                    self.say("My list has just changed. Try again");
                                    dirty = true
                                }
                            }
                            _ if current => {
                                // While the service starts the list is only late: it is asked for again.
                                if !self.starting() {
                                    let unread = get(&self.data, "browse")["section"] == "Library" && !self.data.contains_key(&k);
                                    if waiting || unread {
                                        self.data.get_mut("browse").unwrap()["failed"] = json!(true);
                                        self.rebuild()
                                    }
                                    self.say("My list unavailable. Refresh or open the full library.")
                                }
                                dirty = true
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if k.starts_with("stills-") {
                        if k.starts_with(&format!("stills-{}-", self.serial))
                            && self.page == Anime
                            && self.menus.last().is_some_and(|m| m.kind == Episodes)
                        {
                            if result
                                .as_ref()
                                .is_ok_and(|v| v["result"]["stills"].is_object())
                            {
                                self.data
                                    .entry("still-page".to_string())
                                    .or_insert_with(|| json!({}))[&k] = json!(true);
                            } else {
                                self.data.insert("still-failed".into(), json!(k));
                                continue;
                            }
                            if let (Ok(v), Some(detail)) = (result, self.data.get_mut("detail")) {
                                let still = |n: &Value| {
                                    v["result"]["stills"][n.to_string()]
                                        .as_str()
                                        .filter(|u| u.starts_with("https://"))
                                };
                                for e in detail["result"]["episodes"]
                                    .as_array_mut()
                                    .into_iter()
                                    .flatten()
                                {
                                    if let Some(u) = still(&e["n"]) {
                                        e["still"] = json!(u)
                                    }
                                }
                                // Up to 48 tiles change. Do not rebuild the whole season.
                                if let Some(m) = self.menus.last_mut() {
                                    for t in &mut m.groups[0].items {
                                        if let Open(r) = &t.action {
                                            if let Some(u) = still(&r["episode"]) {
                                                t.icon = u.into()
                                            }
                                        }
                                    }
                                    dirty = true
                                }
                            }
                        }
                        continue;
                    }
                    if k.starts_with("browse-") {
                        self.request_grid();
                        if k == format!("browse-{}", self.browse_id) {
                            if let Some(view) = self.data.get_mut("browse") {
                                if self.page == Tv && view["section"] == "Schedule" {
                                    let detail = result
                                        .as_ref()
                                        .ok()
                                        .map(|r| &r["result"])
                                        .unwrap_or(&Value::Null);
                                    self.next_grid = search::next_schedule(view, Some(detail));
                                    if self.next_grid.is_some() {
                                        self.request_grid();
                                        continue;
                                    }
                                } else {
                                    match result {
                                        Ok(mut response) if response["result"].is_object() => {
                                            if view["section"] == "Anime" {
                                                let rows = response["result"]["rows"].take();
                                                let mut cards = Vec::new();
                                                if let Value::Array(rows) = rows {
                                                    for mut row in rows {
                                                        if let Value::Array(mut items) =
                                                            row["items"].take()
                                                        {
                                                            cards.append(&mut items)
                                                        }
                                                    }
                                                }
                                                response["result"]["results"] = Value::Array(cards)
                                            }
                                            view["result"] = response["result"].take()
                                        }
                                        _ => view["failed"] = json!(true),
                                    }
                                }
                                if self.page == Tv {
                                    let mut index =
                                        self.data.remove("tv-index").unwrap_or_else(|| json!([]));
                                    if let Some(stored) = index.as_array_mut() {
                                        search::remember(
                                            stored,
                                            list(&get(&self.data, "browse")["result"]["results"]),
                                        );
                                    }
                                    if self.wait.contains("saved-index") {
                                        let mut delta = self
                                            .data
                                            .remove("index-delta")
                                            .unwrap_or_else(|| json!([]));
                                        search::remember(
                                            delta.as_array_mut().unwrap(),
                                            list(&get(&self.data, "browse")["result"]["results"]),
                                        );
                                        self.data.insert("index-delta".into(), delta);
                                    }
                                    self.data.insert("tv-index".into(), index);
                                }
                                let at = self.rows[0].at;
                                let follow = self.rows[0].selected().is_some_and(|v| v.checked);
                                self.rows = rows(&self.data, self.page);
                                self.rows[0].at = at.min(self.rows[0].items.len() - 1);
                                if follow && self.rows.len() > 1 {
                                    self.at = 1;
                                }
                                dirty = true;
                            }
                        }
                        continue;
                    }
                    if k.starts_with("pc-") {
                        dirty |= self.pc_reply(&k, result);
                        continue;
                    }
                    let k = if k.starts_with("detail-") {
                        if k != format!("detail-{}", self.serial) {
                            continue;
                        }
                        if let Some(pending) = self.data.get("pending-season").cloned() {
                            if !self.menus.iter().any(|m| m.kind == Episodes) || self.closing {
                                self.data.remove("pending-season");
                                continue;
                            }
                            if pending != *get(&self.data, "sent-season") {
                                self.detail(Some(pending));
                                continue;
                            }
                            self.data.remove("pending-season");
                            if !result
                                .as_ref()
                                .is_ok_and(|v| v["result"]["title"]["season"] == pending)
                            {
                                self.say("Season unavailable. Try again.");
                                dirty = true;
                                continue;
                            }
                        }
                        "detail".into()
                    } else if let Some(kind) = k.strip_prefix("renew-") {
                        // The titles from before are still there; the next opening asks again.
                        if result.is_err() {
                            continue;
                        }
                        kind.to_owned()
                    } else {
                        k
                    };
                    if let Some(token) = k.strip_prefix("saver-") {
                        if self.sky.as_ref().is_some_and(|s| s.token == token) {
                            if result.is_ok_and(|v| v["accepted"] == true) {
                                self.sky.as_mut().unwrap().ready = true
                            } else {
                                self.sky = None
                            }
                            dirty = true;
                        }
                        continue;
                    }
                    if k == "volume" && self.volume_due.is_some() {
                        continue;
                    }
                    if k == "sleep-set" {
                        if let Ok(v) = result {
                            self.data.insert("sleep".into(), v);
                            self.refresh_drawer();
                        } else {
                            self.refused("The TV did not confirm the change")
                        }
                        dirty = true;
                        continue;
                    }
                    if k == "place" {
                        self.place(result);
                        dirty = true;
                        continue;
                    }
                    if k == "report" {
                        self.say(&match result {
                            Ok(r) if r["sent"] == true => match r["number"].as_u64() {
                                Some(n) => format!("Report sent to GitHub (issue #{n})"),
                                None => "Report sent to GitHub".into(),
                            },
                            Ok(_) => "Report kept on the TV; it goes to GitHub with the next deploy from the PC".into(),
                            Err(_) => "Could not make the report".into(),
                        });
                        dirty = true;
                        continue;
                    }
                    if k == "update" && result.is_err() {
                        // While the new service starts nobody answers: it is asked again.
                        if self.update_at.is_some() || strv(&get(&self.data, "update")["phase"]) == "installing" {
                            self.update_at = Some(Instant::now() + Duration::from_secs(3))
                        } else if let Some(u) = self.data.get_mut("update").filter(|u| u["phase"] == "checking") {
                            (u["phase"], u["error"]) = (json!("error"), json!("The service did not answer"));
                            self.redraw_menus();
                            dirty = true
                        }
                        continue;
                    }
                    if k == "update" {
                        self.update_known = Some(Instant::now());
                        let busy = result.as_ref().is_ok_and(|v| matches!(strv(&v["phase"]), "downloading" | "installing"));
                        self.update_at = busy.then(|| Instant::now() + Duration::from_secs(2))
                    }
                    if let Some(kind) = k.strip_prefix("hero-") {
                        // Without an answer the title stands there without its text.
                        if let Ok(v) = result {
                            let r = &v["result"];
                            self.data.insert(k.clone(), if r["title"].is_object() { r["title"].clone() } else { r["anime"].clone() });
                            if self.page.kind() == kind && !self.data.contains_key("browse") {
                                self.rebuild()
                            }
                            dirty = true
                        }
                        continue;
                    }
                    if k == "weather" {
                        dirty |= self.temperature(result);
                        continue;
                    }
                    if k == "config" {
                        if let Ok(v) = result {
                            self.data.insert(k, v);
                            dirty |= self.update_clock(true);
                        }
                        continue;
                    }
                    if k == "features" && result.is_err() && changed {
                        // Drawn ahead, and not so: the TV is asked what it has.
                        self.next_features.clear();
                        self.refused("The TV did not switch it. Try again");
                        self.request("features", "/connection-features", None);
                        dirty = true;
                        continue;
                    }
                    if k == "settings" {
                        if let Some(body) = self.queued_settings.take() {
                            self.request("settings", "/settings", Some(body));
                            if let Err(e) = result {
                                self.say(&e)
                            }
                            continue;
                        }
                        if result.is_err() && self.saving_settings {
                            self.request("settings", "/settings", None);
                        }
                        self.saving_settings = false;
                        if let Some(speed) = self.preview_speed.take() {
                            if !self.closing
                                && result.as_ref().is_ok_and(|v| v["fwSpeed"] == speed)
                            {
                                self.act(StartSaver(None))
                            }
                        }
                    }
                    if k == "walls" {
                        if let Some(body) = self.queued_rotation.take() {
                            if let Ok(w) = result {
                                self.rotation_before = Some(w["rotation"].clone())
                            }
                            self.act(EditWall(body));
                            continue;
                        }
                        if let Some(old) = self.rotation_before.take() {
                            if result.is_err() {
                                if let Some(w) = self.data.get_mut("walls") {
                                    w["rotation"] = old
                                }
                                for m in &mut self.menus {
                                    m.refresh(&self.data)
                                }
                                self.request("walls", "/wallpapers", None);
                                self.refused("Could not save wallpaper rotation");
                                dirty = true;
                                continue;
                            }
                        }
                    }
                    if k == "picture" {
                        if let Some(body) = self.queued_picture.take() {
                            self.request("picture", "/picture", Some(body));
                            continue;
                        }
                        // Refused: what was drawn ahead is not true, so the TV is asked what it has. Until then the values stay.
                        // The same for a picture that belongs to another app or input by now (scarletd picture.rs).
                        if result.is_err() && changed {
                            self.request("picture", "/picture", None);
                            self.refused("The TV did not take this picture setting");
                            dirty = true;
                            continue;
                        }
                    }
                    if k == "dock" {
                        if let Some(body) = self.queued_dock.take() {
                            self.request("dock", "/dock", Some(body));
                        } else if result.is_err() {
                            self.refused("Could not save dock");
                            self.request("apps", "/apps?home=1", None);
                        }
                        dirty = true;
                        continue;
                    }
                    if k == "apps" && self.wait.contains("dock") {
                        continue;
                    }
                    if k == "keys" {
                        if let Ok(event) = result {
                            let key = strv(&event["key"]);
                            if !key.is_empty() {
                                self.intro = intro::Intro::Done;
                            }
                            if key == "fireworks" {
                                // The frame meter presses no real key, so the idle screensaver would cover what it measures.
                                if !cfg!(feature = "frame-meter") {
                                    self.start_saver(&event)
                                }
                            } else if key == "stopFireworks" {
                                self.sky = None
                            } else if !key.is_empty() {
                                self.stop_saver();
                            }
                            self.listen();
                            // The poll also carries the wallpaper on screen, so a rotation reaches Home at once, and an idle
                            // Home looks at its inputs again each time the poll ends (about 9 s). No timer of its own.
                            let id = strv(&event["wallpaper"]);
                            if !id.is_empty() && !self.wall.ends_with(&format!("id={id}")) {
                                self.request("wallpaper", "/wallpaper", None)
                            }
                            if key.is_empty()
                                && self.page == Home
                                && self.menus.is_empty()
                                && !self.sleeping()
                            {
                                self.request("inputs", "/inputs", None)
                            }
                            match key {
                                "fireworks" | "stopFireworks" => {}
                                // The Guide button: the menus at 30 %, again 100 %.
                                "uiLight" => {
                                    let dimmed = crate::model::ui_light(get(&self.data, "settings")) < 100;
                                    self.act(Save("uiLight", json!(if dimmed { 100 } else { 30 })))
                                }
                                // Changed by the service itself, as with Eco mode.
                                "settings" => self.request("settings", "/settings", None),
                                // A submenu chosen in Recently opened over another app.
                                "page" => self.open_place(strv(&event["page"])),
                                _ if self.service_key(key) => {}
                                _ => continue,
                            }
                            dirty = true;
                        } else {
                            dirty |= self.stop_saver();
                            self.reconnect = Some(Instant::now() + self.pause());
                        }
                        continue;
                    }
                    let mut result = result;
                    if let (true, Ok(v)) = (k == "inputs", &mut result) {
                        // The service's answer can be 4 s old: it asks the TV for up to 3 s and keeps what it heard for one.
                        let newer = self.ports_at.is_some_and(|at| at.elapsed() < Duration::from_secs(4));
                        crate::ports::settle(v, &mut self.ports, newer)
                    }
                    // Asked every few seconds while a panel is open: nothing new is no reason to draw it again.
                    if k == "inputs" && !changed && result.as_ref().is_ok_and(|v| self.data.get("inputs") == Some(v)) {
                        // Only the picker says that it is looking.
                        dirty |= self.menus.last().is_some_and(|m| matches!(m.kind, Inputs | ManageInputs));
                        continue;
                    }
                    dirty = true;
                    let v = match result {
                        Ok(mut v) => {
                            if k == "detail" {
                                for field in ["title", "anime"] {
                                    if let Some(text) = v["result"][field]["description"].as_str() {
                                        v["result"][field]["description"] =
                                            Value::String(synopsis(text));
                                    }
                                }
                            }
                            v
                        }
                        Err(_) if k.starts_with("shelf-") => {
                            self.shelf_failed(&k);
                            continue;
                        }
                        Err(e) => {
                            let waiting = !changed && !self.answered && !self.panel_mode() && crate::first::KEPT.contains(&k.as_str());
                            if k == "home"
                                || waiting
                                || ((k == "apps" || k == "settings") && !self.data.contains_key(&k))
                            {
                                self.reconnect = Some(Instant::now() + self.pause());
                            } else if k == "launch" && self.first_launch.is_some() {
                                // webOS did not open it by itself: the service will, as soon as it is there.
                                if self.starting() {
                                    self.say(SOON)
                                } else {
                                    let launch = self.first_launch.take();
                                    self.request("launch", "/launch", launch)
                                }
                            } else if self.starting() {
                                // What is open is read again as soon as the service is there; a change is not made later.
                                if changed && !matches!(k.as_str(), "tv" | "anime") {
                                    self.say(STARTING)
                                }
                            } else {
                                self.say(&e);
                            }
                            if k == "sync" {
                                self.pc.again = None
                            }
                            continue;
                        }
                    };
                    if k == "home" && !self.answered {
                        self.answered = true;
                        // Asked for before the service was there: again now, not in a minute.
                        self.failed.clear();
                        self.read_saved();
                        // A page the remote opened before that is filled now.
                        for p in [Television, Quick, Hdmi, Recent] {
                            if self.menus.iter().any(|m| m.kind == p) {
                                self.ask_for(p);
                                self.read_for(p)
                            }
                        }
                        // The titles of the page can have come before Home did: a list opened since then was not asked for yet.
                        let list = get(&self.data, "browse");
                        let late = list.is_object() && list["section"] != "Library" && list["result"].is_null() && list["failed"] != true;
                        if self.page != Home && (late || !self.data.contains_key(self.page.kind())) {
                            // Nobody pressed a key: the focus stays on the tab it is on.
                            let (at, tab) = (self.at, self.rows[0].at);
                            self.load();
                            self.rows[0].at = tab.min(self.rows[0].items.len().saturating_sub(1));
                            if at == 0 {
                                self.at = 0
                            }
                        }
                        for p in self.menus.iter().map(|m| m.kind).collect::<Vec<_>>() {
                            if let Options(Section::Feed(kind)) = p {
                                self.read_feed(kind)
                            }
                            self.ask_for(p);
                            self.read_for(p)
                        }
                        // One that webOS is opening itself comes back here only when that fails.
                        if !self.wait.contains("launch") {
                            if let Some(launch) = self.first_launch.take() {
                                self.request("launch", "/launch", Some(launch))
                            }
                        }
                    }
                    if !self.panel_mode() && crate::first::KEPT.contains(&k.as_str()) {
                        let now = Instant::now();
                        let next = self.kept.1.map_or(now, |at| at + Duration::from_secs(300));
                        self.keep_at.get_or_insert(next.max(now + Duration::from_secs(20)));
                    }
                    if k == "home" && v["scarlet"] == true {
                        self.listen();
                        self.pc_ahead()
                    }
                    match k.as_str() {
                        // The page itself may know them by now.
                        "libraries" => {
                            if self.page != Pc && v["sections"].is_array() && !self.data.contains_key("pc-sections") {
                                // "Is the PC on?" is answered with it.
                                self.data.remove("pc-note");
                                self.data.insert("pc-sections".into(), v["sections"].clone());
                            }
                        }
                        "wallpaper" if self.panel_mode() => {
                            // Nothing of the wallpaper is on screen here: its name says that it changed.
                            if changed {
                                let name = strv(&v["title"]);
                                self.say(&if name.is_empty() { "Wallpaper changed".to_owned() } else { format!("Wallpaper: {name}") })
                            }
                            continue;
                        }
                        "wallpaper" => {
                            if let Some(walls) = self.data.get_mut("walls") {
                                walls["current"] = v["id"].clone();
                                if self.page == Walls {
                                    self.rebuild();
                                }
                            }
                            self.wall = strv(&v["url"]).to_owned();
                            if self.wall.is_empty() {
                                self.loaded.clear();
                                g.clear_wall()?
                            }
                            // Home for the next start needs it (keep_home).
                            self.data.insert(k, v);
                        }
                        "walls" => {
                            self.wall_poll = (v["refreshing"] == true)
                                .then(|| Instant::now() + Duration::from_millis(1800));
                            if self
                                .data
                                .get("walls")
                                .is_some_and(|old| old["current"] != v["current"])
                            {
                                self.request("wallpaper", "/wallpaper", None);
                            }
                            self.data.insert(k, v);
                            for m in &mut self.menus {
                                m.refresh(&self.data)
                            }
                            if self.page == Walls {
                                self.rebuild();
                            }
                        }
                        "mode" => self.request("picture", "/picture", None),
                        "sync" => self.say("The PC is scanning your libraries for new files"),
                        "launch" => {
                            if self.first_launch.take().is_some() {
                                self.notice = None
                            }
                        }
                        "cmd" => {}
                        _ => {
                            if k == "recent" && v["failed"].as_u64().unwrap_or(0) > 0 {
                                self.say("Some apps could not close");
                            }
                            let shelf = k.starts_with("shelf-");
                            // Refresh was pressed while this answer was on its way.
                            let once_more = k == "anime" && self.page == Anime && self.headers_again && !self.data.contains_key("browse");
                            let rebuild = k == "settings"
                                || shelf && self.page == Anime && !self.data.contains_key("browse")
                                || self.page != Pc && k == self.page.kind()
                                || (!self.page.catalog()
                                    && self.page != Pc
                                    && matches!(k.as_str(), "inputs" | "apps"));
                            let play = k == "detail"
                                && self.play_featured.take() == Some(self.serial)
                                && !self.closing
                                && self.menus.last().is_some_and(|m| m.kind == Episodes);
                            let sleep = k == "sleep";
                            let settings = k == "settings";
                            if matches!(k.as_str(), "tv" | "anime") {
                                self.catalog_at.insert(k.clone(), SystemTime::now());
                            }
                            self.data.insert(k.clone(), v);
                            if k == "features" && changed {
                                // What the TV has by now needs no second round.
                                let f = get(&self.data, "features");
                                self.next_features.retain(|(id, on)| f[id]["enabled"] != *on)
                            }
                            if k == "features" && changed && !self.next_features.is_empty() {
                                // What still waits is drawn as wished, and the first of it goes out.
                                let f = self.data.get_mut("features").unwrap();
                                for (id, on) in &self.next_features {
                                    f[id]["enabled"] = json!(on)
                                }
                                let (id, on) = self.next_features.remove(0);
                                self.request("features", "/connection-features", Some(json!({"id":id,"enabled":on})))
                            }
                            if settings {
                                crate::model::dress(&mut self.data)
                            }
                            if k == "apps" {
                                self.app_banner()
                            }
                            if sleep && !self.wheel.touched {
                                let column = self.wheel.column;
                                self.wheel = timer::Wheel::new(&self.data);
                                self.wheel.column = column;
                            }
                            if settings && !self.panel_mode() {
                                self.intro
                                    .configure(get(&self.data, "settings")["intro"] == true)
                            }
                            // The open panel too: Quick Settings is laid out for what its clock shows.
                            if settings && !self.panel_parked() {
                                self.update_clock(true);
                            }
                            if rebuild {
                                self.rebuild()
                            }
                            if once_more {
                                self.read_catalog("anime")
                            }
                            // Chosen while the old answer was on its way, or by the profile that is on now.
                            if self.page == Anime && (shelf || settings) {
                                self.read_shelves(false, false)
                            }
                            if matches!(
                                k.as_str(),
                                "settings" | "apps" | "picture" | "status" | "features" | "bluetooth" | "sleep" | "pixel" | "volume" | "bugs" | "inputs"
                            ) {
                                self.refresh_drawer()
                            }
                            // Just switched on: who is there is read now.
                            if k == "features" && !self.data.contains_key("connection") {
                                self.read_cast()
                            }
                            for menu in self.menus.iter_mut().filter(|m| concerns(m.kind, &k)) {
                                menu.refresh(&self.data)
                            }
                            if settings {
                                self.arrows()
                            }
                            if k == "picture" {
                                self.picture_known()
                            }
                            if matches!(k.as_str(), "settings" | "inputs" | "status" | "bluetooth" | "sleep" | "apps") {
                                self.hdmi_again()
                            }
                            if play {
                                let choice =
                                    self.menus.last().unwrap().current().items.iter().find_map(
                                        |t| {
                                            if let PlayTitle(route) = &t.action {
                                                Some(route.clone())
                                            } else {
                                                None
                                            }
                                        },
                                    );
                                if let Some(route) = choice {
                                    self.open_episode(route)
                                }
                            }
                        }
                    }
                }
                Reply::Image(k, p) => {
                    dirty = true;
                    if let Some(front) = k.strip_prefix(panel::AHEAD) {
                        self.ahead(g, front, p)?;
                        self.drain_replies = true;
                        break;
                    }
                    let mut crossed = None;
                    self.pictures.remove(&k);
                    if self.panel.is_some() && k.starts_with("/glass-shot.jpg") {
                        match p.as_ref().filter(|p| !p.dark()) {
                            None => self.no_picture(&k),
                            Some(p) => if self.sees_again(g, &k, p)? {
                                self.drain_replies = true;
                                break;
                            }
                        }
                    }
                    // A black picture (protected video, no signal) would only darken the glass: the panel keeps its graphite.
                    let p = p.filter(|p| self.panel.is_none() || k != self.wall || !p.dark());
                    if let Some(p) = p {
                        let wall = k == self.wall;
                        if wall {
                            // Where a remembered picture stood in, the new one only takes its place.
                            let there = self.loaded == panel::KEPT;
                            self.loaded = k.clone();
                            self.glass_at = self.panel.as_ref().filter(|_| !there).map(|_| Instant::now());
                            self.keep_picture(&p);
                            crossed = there.then_some(g.picture);
                            g.picture = p.brightness()
                        }
                        // One that came too late for its panel is never asked for again.
                        if wall || !(k.starts_with("/wallpaper.jpg") || k.starts_with("/glass-shot.jpg")) {
                            g.upload(k, p, wall)?;
                            if let Some(from) = crossed {
                                g.cross_wall(from)
                            }
                        }
                    } else {
                        self.failed.insert(k, Instant::now());
                    }
                    self.drain_replies = true;
                    break; // Never upload a burst of large textures in one frame.
                }
            }
        }
        self.episode_art();
        Ok(dirty)
    }
}
#[cfg(feature = "diagnostics")]
#[path = "navigation_check.rs"]
mod navigation_check;
#[cfg(feature = "diagnostics")]
pub use navigation_check::{cause_bugs, check_frames, verdict};
#[cfg(feature = "diagnostics")]
#[path = "shots.rs"]
mod shots;
#[cfg(feature = "diagnostics")]
pub use shots::shots;
