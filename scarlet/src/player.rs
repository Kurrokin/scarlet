//! Native playback for progressive streams already accepted by Aurora's local
//! relay. Hosted sources stay in the shared player. External text tracks use the local relay.
use super::*;
use crate::ums::{Control, Event, Session};

const HIDE: Duration = Duration::from_secs(4);
/// aurorad and its relay are back three to four seconds after a restart.
const RELAY_BACK: Duration = Duration::from_secs(5);
const SEEK_SETTLE: Duration = Duration::from_millis(180);
#[derive(Default)]
pub(super) struct Player {
    seq: u64,
    pub(super) captions: crate::captions::Captions,
    pending: Option<String>,
    transition: Option<(Instant, bool, Value)>,
    controls: Option<usize>,
    hover: Option<u64>,
    seek_to: Option<(u64, Instant)>,
    seek_due: Option<(u64, Instant)>,
    auto_next: bool,
    next: Option<Value>,
    season_request: Option<(String, u64)>,
    season_detail: Option<Value>,
    season_boundary: bool,
    episode_label: String,
    poster: String,
    pub(super) opening: Option<Instant>,
    /// How much of the bar, the settings and the leave question shows, and when that last changed.
    fades: [f32; 3],
    faded: Option<Instant>,
    aurora_theme: bool,
    previous: Option<Value>,
    route: Value,
    session: Option<Session>,
    sources: Vec<Value>,
    selected: usize,
    draft: usize,
    switching: Option<Instant>,
    start_paused: bool,
    bar: String,
    title: String,
    clock: u64,
    duration: u64,
    ready: bool,
    playing: bool,
    started: bool,
    hidden: bool,
    advancing: bool,
    confirm: Option<bool>,
    resume_after: bool,
    cancelled_next: bool,
    next_cancel_focus: Option<bool>,
    next_title: String,
    next_art: String,
    next_opened: Option<Instant>,
    wheel: bool,
    option: usize,
    /// The list of subtitles in place of the settings: the row under focus, 0 is Off.
    list: Option<usize>,
    list_scroll: f32,
    hide_at: Option<Instant>,
    checkpoint: u64,
    last_save: Option<Instant>,
    heartbeat: Option<Instant>,
    subtitle_sample: Option<Instant>,
    subtitle_ms: u64,
    last_real: u64,
    /// What the decoder said last: two answers close together are a picture that runs.
    heard: u64,
    saved: Value,
    /// The title as Continue watching keeps it: all its names, its pictures, and whether it is Anime.
    card: Value,
    seek_step: u64,
    waiting: Option<Instant>,
}
/// A position on its way to the service. It goes only when the service has it, or refused it twice.
pub(super) struct Unsaved {
    body: Value,
    /// This one is under way; otherwise it waits for the answer to an earlier one.
    sent: bool,
    refused: bool,
}
/// Rows of the list of subtitles on screen.
const LISTED: usize = 10;
fn adjacent(detail: &Value, route: &Value) -> (Option<Value>, Option<Value>) {
    let Some(current) = route["episode"].as_u64() else {
        return (None, None);
    };
    let mut found = false;
    let (mut prev, mut next) = (None, None);
    for n in list(&detail["result"]["episodes"])
        .iter()
        .filter(|e| e["play"] != false)
        .filter_map(|e| e["n"].as_u64())
        .filter(|n| (1..=999999).contains(n))
    {
        match n.cmp(&current) {
            std::cmp::Ordering::Equal => found = true,
            std::cmp::Ordering::Less => prev = Some(n.max(prev.unwrap_or(n))),
            std::cmp::Ordering::Greater => next = Some(n.min(next.unwrap_or(n))),
        }
    }
    let link = |n: u64| {
        let mut item = route.clone();
        item["episode"] = json!(n);
        item
    };
    if found {
        (prev.map(link), next.map(link))
    } else {
        (None, None)
    }
}
fn following_season(detail: &Value, route: &Value) -> Option<u64> {
    let season = route["season"].as_u64().filter(|n| *n > 0)?;
    let ep = route["episode"].as_u64()?;
    if detail["title"]["season"] != season
        || detail["title"]["key"] != route["initialId"]
        || !list(&detail["episodes"]).iter().any(|v| v["n"] == ep)
        || list(&detail["episodes"])
            .iter()
            .any(|v| v["n"].as_u64().is_some_and(|n| n > ep))
    {
        return None;
    }
    list(&detail["seasons"])
        .iter()
        .filter_map(|v| v["n"].as_u64())
        .filter(|&n| n > season)
        .min()
}
fn first_episode(detail: &Value, id: &Value, season: u64) -> Option<u64> {
    if detail["title"]["season"] != season || detail["title"]["key"] != *id {
        return None;
    }
    list(&detail["episodes"])
        .iter()
        .filter(|e| e["play"] == true)
        .filter_map(|e| e["n"].as_u64())
        .filter(|n| (1..=999999).contains(n))
        .min()
}
fn stream(response: &Value, dub: bool) -> Option<(Vec<Value>, usize)> {
    let plan = &response["result"];

    let sources = list(&plan["sources"]);
    let source = sources
        .iter()
        .find(|v| {
            dub && ["en", "eng", "english"]
                .iter()
                .any(|k| strv(&v["language"]).eq_ignore_ascii_case(k))
        })
        .or_else(|| sources.first())?;
    let selected = relay(source)?;
    let options: Vec<Value> = sources.iter().filter_map(|v| {
        Some(json!({"relay":relay(v)?, "quality":v["quality"], "name":v["name"], "language":v["language"]}))
    }).collect();
    let index = options.iter().position(|v| v["relay"] == selected)?;
    Some((options, index))
}
fn relay(source: &Value) -> Option<&str> {
    let url = source["relay"].as_str()?;
    let tail = url
        .strip_prefix("http://127.0.0.1:7777/relay/")?
        .strip_suffix("/video.mp4")?;
    let (token, path) = tail.split_once('/')?;
    let safe = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    };
    (safe(token) && safe(path)).then_some(url)
}
impl Player {
    pub(super) fn lock_pointer(&self) -> bool {
        // Up next stays on screen when the bar fades by itself, and its buttons need the pointer.
        self.active() && self.hidden && self.countdown().is_none()
    }
    /// For a recorded bug (bug.rs).
    pub(super) fn describe(&self) -> Value {
        json!({"started":self.started,"playing":self.playing,"ready":self.ready,"clock":self.clock,"duration":self.duration,"hidden":self.hidden,"wheel":self.wheel,
            "sources":self.sources.len(),"source":self.selected,"switching":self.switching.map(|t| t.elapsed().as_millis() as u64),"waiting":self.waiting.map(|t| t.elapsed().as_millis() as u64),
            "seek":self.seek_to.map(|s| s.0),"pending":self.pending.is_some(),"session":self.session.is_some(),"asksToLeave":self.confirm.is_some(),
            "catalog":self.route["catalog"],"episode":self.route["episode"],"season":self.route["season"]})
    }
    pub(super) fn active(&self) -> bool {
        self.switching.is_some()
            || self.transition.is_some()
            || self.pending.is_some()
            || self.session.is_some()
    }
    fn send(&self, c: Control) {
        if let Some(session) = &self.session {
            session.send(c)
        }
    }
    fn up_next(&self) -> bool {
        self.auto_next
            && !self.cancelled_next
            && self.next.is_some()
            && self.duration > 30000
            && self.clock.saturating_add(15000) >= self.duration
    }
    // Putting the bar away by hand suppresses the entire HUD until deliberate input.
    // The idle timeout hides the bar but leaves the countdown available.
    fn countdown(&self) -> Option<u64> {
        (self.up_next()
            && !self.wheel
            && self.confirm.is_none()
            && (!self.hidden || self.hide_at.is_some()))
        .then(|| self.duration.saturating_sub(self.clock).div_ceil(1000))
    }
    pub(super) fn upcoming_art(&self) -> Option<&str> {
        if !self.started && !self.poster.is_empty() {
            return Some(&self.poster);
        }
        (self.started
            && self.auto_next
            && self.duration > 30000
            && self.clock.saturating_add(30000) >= self.duration
            && !self.next_art.is_empty())
        .then_some(self.next_art.as_str())
    }
    /// The bar, the settings and the question come in over 0.16 s and leave over 0.32 s, from wherever they are.
    fn fade(&mut self) -> bool {
        let now = Instant::now();
        let dt = self.faded.replace(now).map_or(0., |at| now.duration_since(at).as_secs_f32().min(0.05));
        let open = self.confirm.is_none() && !self.hidden;
        let mut moving = false;
        for (v, on) in self.fades.iter_mut().zip([open && !self.wheel, open && self.wheel, self.confirm.is_some()]) {
            *v = if on { (*v + dt / 0.16).min(1.) } else { (*v - dt / 0.32).max(0.) };
            moving |= *v != f32::from(u8::from(on))
        }
        let goal = self.list_goal();
        if self.fades[1] == 0. {
            self.list_scroll = goal
        } else {
            moving |= super::ease(&mut self.list_scroll, goal, dt)
        }
        if !moving {
            self.faded = None
        }
        moving
    }
    pub(super) fn animate_next(&mut self) -> bool {
        let fading = self.fade();
        if !self.started && self.active() {
            self.opening.get_or_insert_with(Instant::now);
            return true;
        }
        self.opening = None;
        if self.countdown().is_none() || !self.started {
            self.next_opened = None;
            self.next_cancel_focus = None;
            return fading;
        }
        fading | (self.next_opened.get_or_insert_with(Instant::now).elapsed() < Duration::from_millis(450))
    }
    fn next_offset(&self) -> f32 {
        self.next_opened.map_or(0., |at| {
            44. * (1. - (at.elapsed().as_secs_f32() / 0.45).min(1.)).powi(3)
        })
    }
    fn draw_next(&self, g: &mut Gpu, seconds: u64) {
        g.alpha = self.next_opened.map_or(1., |at| (at.elapsed().as_secs_f32() / 0.3).min(1.));
        let x = 1156. + self.next_offset();
        let card = [x, 572., 686., 218.];
        g.rect(card, 28., [0.05, 0.06, 0.09, 0.96]);
        let art = [x + 22., 609., 254., 143.];
        g.rect(art, 17., [0.12, 0.13, 0.18, 1.]);
        if !self.next_art.is_empty() {
            g.image(&self.next_art, art, 17., true);
        }
        g.rect([x + 32., 619., 110., 34.], 8., [0., 0., 0., 0.72]);
        g.text("UP NEXT", [x + 32., 619., 110., 34.], 17, WHITE, true);
        let l = x + 300.;
        let ep = self
            .next
            .as_ref()
            .and_then(|v| v["episode"].as_u64())
            .unwrap_or_default();
        let season = self
            .next
            .as_ref()
            .and_then(|v| v["season"].as_u64())
            .or_else(|| self.route["season"].as_u64())
            .unwrap_or(1);
        g.text(
            &format!("Season {season}  ·  Episode {ep}"),
            [l, 588., 360., 32.],
            20,
            SUB,
            false,
        );
        g.text(&self.next_title, [l, 620., 360., 41.], 27, WHITE, false);
        for (cancel, title, b, w) in [
            (false, "Play now", l, 184.),
            (true, "Cancel", l + 200., 148.),
        ] {
            let q = [b, 672., w, 55.];
            if self.next_cancel_focus == Some(cancel) {
                g.rect([b - 6., 666., w + 12., 67.], 34., WHITE);
                g.rect([b - 3., 669., w + 6., 61.], 31., INK);
            }
            g.rect(q, 27., if cancel { SOFT } else { WHITE });
            g.text(title, q, 22, if cancel { WHITE } else { INK }, true);
        }
        g.text(
            &format!("Starts in {seconds}s"),
            [l, 736., 345., 32.],
            19,
            SUB,
            false,
        );
        let done = 1. - self.duration.saturating_sub(self.clock).min(15000) as f32 / 15000.;
        g.rect([x + 26., 779., 634., 5.], 2., SOFT);
        if done > 0. {
            g.rect([x + 26., 779., 634. * done, 5.], 2., WHITE);
        }
        g.alpha = 1.
    }
    fn stay(&mut self) {
        self.confirm = None;
        self.controls = Some(1);
        self.reveal();
        if self.resume_after {
            self.send(Control::Play)
        }
    }
    fn hide(&mut self) {
        self.next_cancel_focus = None;
        self.next_opened = None;
        self.hide_at = None;
        self.hidden = true;
        self.controls = None;
        self.hover = None;
        self.wheel = false;
        self.list = None
    }
    fn reveal(&mut self) {
        if self.hidden {
            self.controls = Some(1);
        }
        self.hidden = false;
        self.hide_at = Some(Instant::now() + HIDE)
    }
    fn seek(&mut self, t: u64) {
        if !self.ready {
            return;
        }
        let t = if self.duration > 0 {
            t.min(self.duration.saturating_sub(500))
        } else {
            t
        };
        // A held arrow repeats far faster than the pipeline can seek: the first press goes out at once, repeats only where they stop.
        let quick = self
            .seek_to
            .is_some_and(|(_, at)| at.elapsed() < Duration::from_millis(250));
        self.seek_due = quick.then(|| (t, Instant::now() + SEEK_SETTLE));
        if !quick {
            self.send(Control::Seek(t));
        }
        self.seek_to = Some((t, Instant::now()));
        self.subtitle_sample = None;
        self.subtitle_ms = t;
        self.reveal()
    }
    fn accept_time(&mut self, t: u64) -> bool {
        // After a jump that took longer than anybody waits for it, the picture runs on from the new place all the same.
        let steady = t.abs_diff(std::mem::replace(&mut self.heard, t)) < 4000;
        let aim = self.seek_to.map_or(self.last_real, |(t, _)| t);
        if self.duration > 120000
            && t.saturating_add(1500) >= self.duration
            && self.last_real.max(aim).saturating_add(30000) < self.duration
        {
            return false;
        }
        let off = t.abs_diff(aim);
        if self.seek_to.is_some()
            && self.seek_due.is_none()
            && off < 8000
            && off <= t.abs_diff(self.last_real)
        {
            self.last_real = t;
            self.seek_to = None
        } else if steady || t.abs_diff(self.last_real) < 4000 || (self.last_real == 0 && t < 30000) {
            self.last_real = t
        }
        // Keep the requested position while the decoder still reports its old clock.
        if self
            .seek_to
            .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(2))
        {
            self.seek_to = None;
        }
        if self.seek_to.is_none() {
            self.clock = t;
            if self.clock.saturating_add(15000) < self.duration {
                self.cancelled_next = false;
                self.next_cancel_focus = None;
            }
        }
        true
    }
    fn seek_base(&self) -> u64 {
        self.seek_to
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(2))
            .map(|(t, _)| t)
            .unwrap_or(self.clock)
    }
    fn choose_source(&mut self, field: &str, reverse: bool) {
        let Some(current) = self.sources.get(self.draft) else {
            return;
        };
        let mut values = Vec::new();
        for source in &self.sources {
            let v = strv(&source[field]);
            if !v.is_empty() && !values.contains(&v) {
                values.push(v)
            }
        }
        if values.len() < 2 {
            return;
        }
        let at = values
            .iter()
            .position(|v| current[field] == *v)
            .unwrap_or_default();
        let next = values[(at + if reverse { values.len() - 1 } else { 1 }) % values.len()];
        if let Some((index, _)) = self
            .sources
            .iter()
            .enumerate()
            .filter(|(_, v)| v[field] == next)
            .min_by_key(|(_, v)| {
                (
                    v["language"] != current["language"],
                    v["name"] != current["name"],
                    v["quality"] != current["quality"],
                )
            })
        {
            self.draft = index
        }
    }
    fn list_goal(&self) -> f32 {
        self.list.map_or(0., |at| Self::list_from(at, self.captions.names().len()) as f32 * 63.)
    }
    /// The first row of the list on screen: the one under focus stays in the middle while there are more.
    fn list_from(at: usize, all: usize) -> usize {
        at.saturating_sub(LISTED / 2).min(all.saturating_sub(LISTED))
    }
    fn toggle_wheel(&mut self) {
        self.draft = self.selected;
        self.list = None;
        self.wheel = !self.wheel;
        if !self.wheel {
            self.controls = Some(1);
        }
        self.option = 0;
        self.reveal()
    }
    // Only interpolate the display clock. Never write speculative time to history.
    fn caption_position(&self) -> u64 {
        let Some(at) = self.subtitle_sample else {
            return self.clock;
        };
        if !self.playing || self.seek_to.is_some() {
            return self.subtitle_ms;
        }
        self.clock
            .saturating_add(at.elapsed().as_millis().min(1500) as u64)
    }
    pub(super) fn wait_ms(&self, mut max: i32) -> i32 {
        if let Some((_, at)) = self.seek_due {
            max = max.min(at.saturating_duration_since(Instant::now()).as_millis() as i32 + 1);
        }
        if self.playing && self.subtitle_sample.is_some() && self.seek_to.is_none() {
            if let Some(next) = self.captions.next_boundary(self.subtitle_ms) {
                if next <= self.clock.saturating_add(1500) {
                    max = max.min(next.saturating_sub(self.caption_position()).min(1500) as i32)
                }
            }
        }
        max
    }
    fn tick(&mut self) -> bool {
        if let Some((t, _)) = self.seek_due.take_if(|(_, at)| Instant::now() >= *at) {
            self.seek_to = Some((t, Instant::now()));
            self.send(Control::Seek(t));
        }
        let display = self.caption_position();
        let changed = self.captions.changed(self.subtitle_ms, display);
        self.subtitle_ms = display;
        if self.playing
            && !self.wheel
            && self.confirm.is_none()
            && !self.hidden
            && self.hide_at.is_some_and(|t| Instant::now() >= t)
        {
            self.controls = None;
            self.hover = None;
            self.hidden = true;
            return true;
        }
        changed
    }
    fn clock_label(ms: u64) -> String {
        let seconds = ms / 1000;
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        )
    }
    pub(super) fn draw(&self, g: &mut Gpu) {
        g.video();
        let hot = if self.aurora_theme {
            WHITE
        } else {
            [0.584, 0.906, 0.922, 1.]
        };
        if !self.started {
            g.rect([0., 0., 1920., 1080.], 0., [0.043, 0.047, 0.074, 1.]);
            let elapsed = self.opening.map_or(0., |t| t.elapsed().as_secs_f32());
            if !self.poster.is_empty() {
                let alpha = g.alpha;
                g.alpha *= 0.54;
                let drift = 28. * (1. - (1. - (elapsed / 10.).min(1.)).powi(3));
                g.image(
                    &self.poster,
                    [
                        -drift,
                        -drift * 0.5625,
                        1920. + drift * 2.,
                        1080. + drift * 1.125,
                    ],
                    0.,
                    true,
                );
                g.alpha = alpha;
            }
            g.episode_scrim();
            g.text(
                &self.episode_label,
                [115., 592., 1305., 42.],
                23,
                SUB,
                false,
            );
            g.text(
                if self.title.is_empty() {
                    "Opening episode…"
                } else {
                    &self.title
                },
                [115., 644., 1305., 82.],
                60,
                WHITE,
                false,
            );
            g.loading_ring([135., 800.], elapsed * std::f32::consts::TAU / 0.9, hot);
            g.rect([183., 770., 175., 60.], 30., WHITE);
            g.text("Cancel", [183., 770., 175., 60.], 22, INK, true);
            return;
        }
        let [bar, wheel, question] = self.fades;
        for (shown, settings) in [(bar, false), (wheel, true)] {
            if shown > 0. {
                g.alpha = shown;
                g.player_shade(settings);
                g.alpha = 1.
            }
        }
        if !self.wheel {
            self.captions.draw(g, self.subtitle_ms, self.hidden);
        }
        if let Some(seconds) = self.countdown() {
            self.draw_next(g, seconds)
        }
        let auto = format!(
            "{}    {}",
            if self.season_boundary {
                "Auto next season"
            } else {
                "Auto next"
            },
            if self.auto_next { "On" } else { "Off" }
        );

        if bar > 0. {
            g.alpha = bar;
            g.rect([65., 44., 56., 56.], 28., [0.075, 0.08, 0.11, 0.75]);
            g.icon("media-back", [78., 57., 30., 30.], WHITE);
            g.text(&self.title, [143., 40., 1280., 40.], 33, WHITE, false);
            g.text(&self.episode_label, [143., 81., 1280., 28.], 21, SUB, false);
            g.rect(
                [1532., 61., 41., 23.],
                12.,
                if self.auto_next { hot } else { SOFT },
            );
            g.rect(
                [if self.auto_next { 1552. } else { 1535. }, 64., 17., 17.],
                9.,
                if self.auto_next { INK } else { WHITE },
            );
            g.text(
                if self.season_boundary {
                    "Auto next season"
                } else {
                    "Auto next"
                },
                [1585., 43., 256., 58.],
                22,
                WHITE,
                false,
            );
            let line = [65., 913., 1790., 7.];
            g.rect(line, 4., [1., 1., 1., 0.28]);
            if self.duration > 0 {
                let filled =
                    1790. * self.seek_base().min(self.duration) as f32 / self.duration as f32;
                g.rect([65., 913., filled, 7.], 4., hot);
                g.rect([56. + filled, 907., 18., 18.], 9., WHITE);
            }
            if let Some(t) = self.hover.filter(|_| self.duration > 0) {
                let x = (65. + 1790. * t as f32 / self.duration as f32 - 85.).clamp(85., 1665.);
                let q = [x, 768., 170., 58.];
                g.rect(q, 16., [0., 0., 0., 0.9]);
                g.text(&Self::clock_label(t), q, 24, WHITE, true)
            }
            let label = format!(
                "{}   /   {}",
                Self::clock_label(self.seek_base()),
                Self::clock_label(self.duration)
            );
            g.text(&label, [65., 959., 460., 58.], 22, WHITE, false);
            for (i, (x, glyph, available)) in [
                (848., "media-previous", self.previous.is_some()),
                (
                    929.,
                    if self.playing {
                        "media-pause"
                    } else {
                        "media-play"
                    },
                    true,
                ),
                (1010., "media-skip", self.next.is_some()),
                (1793., "media-gear", true),
            ]
            .into_iter()
            .enumerate()
            {
                let on = self.controls == Some(i);
                if i == 1 || on {
                    g.rect([x, 957., 62., 62.], 31., if on { hot } else { WHITE })
                }
                g.icon(
                    glyph,
                    [x + 15., 972., 32., 32.],
                    if on || i == 1 {
                        INK
                    } else if available {
                        WHITE
                    } else {
                        [1., 1., 1., 0.35]
                    },
                );
            }
            if let Some(source) = self.sources.get(self.selected) {
                let server = strv(&source["name"]);
                let lang = strv(&source["language"]);
                let summary = match self.bar.as_str() {
                    "Hide both" => String::new(),
                    "Server only" => server.into(),
                    "Soundtrack only" => lang.into(),
                    _ => [server, lang]
                        .into_iter()
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("   ·   "),
                };
                g.text(&summary, [1236., 959., 524., 58.], 22, SUB, true);
            }
        }
        if let Some(at) = self.list.filter(|_| wheel > 0.) {
            g.alpha = wheel;
            g.rect([1344., 254., 499., 742.], 25., [0.063, 0.071, 0.106, 0.96]);
            g.text("Subtitles", [1394., 274., 393., 54.], 29, WHITE, false);
            let names = self.captions.names();
            let first = Self::list_from(at, names.len());
            if first > 0 {
                g.text("▲", [1376., 317., 435., 14.], 14, SUB, true)
            }
            if first + LISTED < names.len() {
                g.text("▼", [1376., 967., 435., 16.], 14, SUB, true)
            }
            g.clip(Some([1360., 333., 467., 630.]));
            for (i, name) in names.iter().enumerate().skip((self.list_scroll / 63.) as usize).take(LISTED + 1) {
                let q = [1376., 333. + i as f32 * 63. - self.list_scroll, 435., 61.];
                let on = i == at;
                if on {
                    g.rect(q, 13., hot)
                }
                let ink = if on { INK } else { WHITE };
                g.text(name, [q[0] + 16., q[1], 350., q[3]], 22, ink, false);
                if i == self.captions.at() {
                    g.icon("media-check", [q[0] + 386., q[1] + 18., 25., 25.], ink)
                }
            }
            g.clip(None);
        } else if wheel > 0. {
            g.alpha = wheel;
            let source = self.sources.get(self.draft).unwrap_or(&Value::Null);
            let label = |field: &str| {
                if strv(&source[field]).is_empty() {
                    "Default"
                } else {
                    strv(&source[field])
                }
            };
            g.rect([1344., 254., 499., 742.], 25., [0.063, 0.071, 0.106, 0.96]);
            g.text(
                "Player settings",
                [1394., 274., 393., 54.],
                29,
                WHITE,
                false,
            );
            for (i, title) in [
                format!("Seek interval    {} s", self.seek_step / 1000),
                auto,
                format!("Quality    {}", label("quality")),
                format!("Soundtrack    {}", label("language")),
                format!("Video server    {}", label("name")),
                format!("Subtitles    {}", self.captions.label()),
                format!("Subtitle size    {}%", self.captions.size),
                format!(
                    "Subtitle timing    {:+.1} s",
                    self.captions.delay_ms as f64 / 1000.
                ),
                "Full player".into(),
                "Apply & return".into(),
            ]
            .iter()
            .enumerate()
            {
                let q = [1376., 333. + i as f32 * 63., 435., 61.];
                let on = i == self.option;
                if on {
                    g.rect(q, 13., hot)
                }
                let (key, value) = title.split_once("    ").unwrap_or((title, ""));
                g.text(
                    key,
                    [
                        q[0] + 16.,
                        q[1],
                        if value.is_empty() { 389. } else { 193. },
                        q[3],
                    ],
                    22,
                    if on { INK } else { WHITE },
                    false,
                );
                if !value.is_empty() {
                    let width = g.measure(value, 20).min(195.);
                    g.text(
                        value,
                        [q[0] + 410. - width, q[1], width, q[3]],
                        20,
                        if on { INK } else { SUB },
                        false,
                    );
                }
            }
        }
        if question > 0. {
            g.alpha = question;
            self.draw_question(g, self.confirm.unwrap_or(false))
        }
        g.alpha = 1.
    }
    /// Leave this episode?
    fn draw_question(&self, g: &mut Gpu, leave: bool) {
        g.rect([0., 0., 1920., 1080.], 0., [0.02, 0.02, 0.03, 0.66]);
        g.rect([640., 352., 640., 376.], 28., [0.105, 0.11, 0.15, 0.97]);
        g.text(&self.episode_label, [688., 389., 544., 29.], 17, SUB, false);
        g.text(
            "Leave this episode?",
            [688., 428., 544., 52.],
            40,
            WHITE,
            false,
        );
        g.text(&self.title, [688., 487., 544., 32.], 21, SUB, false);
        g.text(
            &Self::clock_label(self.clock),
            [688., 537., 97., 35.],
            18,
            SUB,
            false,
        );
        g.text(
            &Self::clock_label(self.duration),
            [1140., 537., 96., 35.],
            18,
            SUB,
            true,
        );
        g.rect([786., 552., 343., 6.], 3., SOFT);
        if self.duration > 0 {
            let w = 343. * self.clock.min(self.duration) as f32 / self.duration as f32;
            if w > 0. {
                g.rect([786., 552., w, 6.], 3., WHITE)
            }
        }
        for (i, label) in ["Stay", "Back to episodes"].iter().enumerate() {
            let on = leave == (i == 1);
            let q = [688. + i as f32 * 280., 616., 264., 64.];
            g.rect(q, 32., if on { WHITE } else { SOFT });
            g.text(label, q, 20, if on { INK } else { WHITE }, true);
        }
    }
}
impl Shell {
    pub(super) fn video_front(&self) -> bool {
        self.player.active() && self.menus.last().is_none_or(|m| m.kind == Episodes)
    }
    pub(super) fn video_shortcut(&mut self, key: Key) {
        let target = if matches!(key, Key::Quick) {
            Quick
        } else {
            Inputs
        };
        self.video_panel(target);
    }
    pub(super) fn video_panel(&mut self, target: Panel) {
        if self.player.confirm.is_some() {
            return;
        }
        let same = self.menus.iter().any(|m| m.kind == target);
        self.menus.truncate(1);
        self.closing = false;
        self.hits.clear();
        self.player.hide();
        if !same {
            self.slide = 0.;
            self.show(target)
        }
    }
    pub(super) fn open_episode(&mut self, route: Value) {
        let prefs = catalog_prefs(&self.data, Tv);
        if self.page != Tv
            || prefs["nativeVideo"] != true
            || prefs["autoplay"] == false
            || route["catalog"] != "tv"
            || route["detailsOnly"] == true
            || !route["episode"].is_u64()
            || route["initialId"] != get(&self.data, "selection")["initialId"]
            || get(&self.data, "list-tv")["ready"] != true
            || !get(&self.data, "list-tv")["recent"].is_array()
        {
            return self.web_player(route);
        }
        if self.player.active() {
            return;
        }
        // The last checkpoint is still being written: wait for it (update_video), never fall back to the web player.
        if self.wait.contains("list-tv") || self.relay_away() {
            self.player.transition = Some((self.relay_back(), false, route));
            return;
        }
        let seq = self.player.seq + 1;
        let key = format!("stream-{seq}");
        let query = json!({"kind":"play","id":route["initialId"],"ep":route["episode"],"season":route["season"],"host":prefs["host"],"api":prefs["api"]!=false});
        let (previous, next) = adjacent(get(&self.data, "detail"), &route);
        let season = if prefs["nextSeason"] != false && next.is_none() {
            following_season(&get(&self.data, "detail")["result"], &route)
        } else {
            None
        };
        // At the end of a season its own switch counts, also with "Auto next episode" off.
        let auto_next = season.is_some() || prefs["auto"] != false;
        let query_season=season.map(|n|(n,json!({"kind":"detail","id":route["initialId"],"season":n,"host":prefs["host"],"api":prefs["api"]!=false})));
        let selected = get(&self.data, "selection");
        let saved = list(&get(&self.data, "list-tv")["recent"])
            .iter()
            .find(|v| v["key"] == route["initialId"])
            .cloned()
            .unwrap_or(Value::Null);
        let same = saved["n"] == route["episode"] && saved["season"] == route["season"];
        let names = &get(&self.data, "detail")["result"]["title"]["title"];
        let names = if names.is_object() { names.clone() } else { json!({"english":selected["title"]}) };
        let anime = selected["anime"] == true || saved["anime"] == true;
        let card = json!({"title":names,"cover":selected["cover"],"banner":selected["banner"],"format":selected["format"],"season_year":selected["year"],"anime":anime});
        let ms = |k: &str| {
            if same {
                (saved[k].as_f64().unwrap_or(0.) * 1000.) as u64
            } else {
                0
            }
        };
        let clock = ms("time");
        let duration = ms("durationSec");
        let clock = if clock.saturating_add(20000) < duration {
            clock
        } else {
            0
        };
        // After a broken stream: from where it was, also when the last checkpoint could not be written.
        let clock = self
            .broken
            .as_ref()
            .filter(|(at, was, ..)| at.elapsed() < Duration::from_secs(12) && *was == route)
            .map_or(clock, |v| v.2);
        let title = strv(&selected["title"]).to_owned();
        let poster = [&selected["banner"], &selected["cover"]]
            .into_iter()
            .map(strv)
            .find(|url| url.starts_with("https://"))
            .map(|url| format!("{url}#hero"))
            .unwrap_or_default();
        let aurora_theme = !midnight(crate::model::look(&self.data, "tv"))
            && crate::model::theme(crate::model::look(&self.data, "tv")) != "glass";
        let episode_label = if selected["format"] == "Movie" {
            "Movie".to_owned()
        } else {
            let label = list(&get(&self.data, "detail")["result"]["episodes"])
                .iter()
                .find(|v| v["n"] == route["episode"])
                .map(|v| strv(&v["t"]))
                .unwrap_or("");
            let number = format!(
                "S{} E{}",
                route["season"].as_u64().unwrap_or(1),
                route["episode"]
            );
            if label.is_empty() {
                number
            } else {
                format!("{number} · {label}")
            }
        };
        let mut next_art = String::new();
        let mut next_title = String::new();
        if let Some(route) = &next {
            if let Some(ep) = list(&get(&self.data, "detail")["result"]["episodes"])
                .iter()
                .find(|ep| ep["n"] == route["episode"])
            {
                next_title = strv(&ep["t"]).to_owned();
                if next_title.is_empty() {
                    next_title = format!("Episode {}", ep["n"]);
                }
                if let Some(art) = [&ep["still"], &selected["banner"], &selected["cover"]]
                    .into_iter()
                    .map(strv)
                    .find(|s| s.starts_with("https://"))
                {
                    next_art = art.replace("/t/p/original/", "/t/p/w342/");
                }
            }
        }
        self.request(&key, "/catalog/tv", Some(query));
        if !self.wait.contains(&key) {
            return;
        }
        self.hits.clear();
        self.player = Player {
            pending: Some(key),
            previous,
            next,
            next_title,
            next_art,
            auto_next,
            route,
            title,
            episode_label,
            poster,
            aurora_theme,
            seq,
            saved,
            card,
            clock,
            duration,
            bar: strv(&catalog_prefs(&self.data, Tv)["bar"]).to_owned(),
            seek_step: 10000,
            checkpoint: clock,
            last_real: clock,
            last_save: Some(Instant::now()),
            ..Default::default()
        };
        if let Some((n, query)) = query_season {
            let key = format!("sequel-{seq}");
            self.request(&key, "/catalog/tv", Some(query));
            self.player.season_boundary = true;
            self.player.season_request = Some((key, n));
        }
    }
    pub(super) fn sequel_reply(&mut self, key: &str, response: Value) {
        let p = &mut self.player;
        let Some((_, n)) = p.season_request.take_if(|(k, _)| k == key) else {
            return;
        };
        let detail = &response["result"];
        let Some(number) = first_episode(detail, &p.route["initialId"], n) else {
            return;
        };
        let mut route = p.route.clone();
        route["season"] = json!(n);
        route["episode"] = json!(number);
        let ep = list(&detail["episodes"])
            .iter()
            .find(|e| e["n"] == number)
            .unwrap();
        p.next_art = strv(&ep["still"]).replace("/t/p/original/", "/t/p/w342/");
        p.next_title = format!("Next season · {}", strv(&ep["t"]));
        p.next = Some(route);
        p.season_detail = Some(response);
    }
    pub(super) fn stream_reply(&mut self, key: &str, result: Result<Value, String>) {
        if self.player.pending.as_deref() != Some(key) {
            return;
        }
        self.player.pending = None;
        let Some((sources, selected)) = result
            .as_ref()
            .ok()
            .and_then(|v| stream(v, catalog_prefs(&self.data, Tv)["lang"] != "sub"))
        else {
            return self.playback_failed();
        };
        let size = catalog_prefs(&self.data, Tv)["size"].as_u64().unwrap_or(50);
        let Some(captions) = result
            .as_ref()
            .ok()
            .and_then(|v| crate::captions::Captions::plan(v, size))
        else {
            return self.playback_failed();
        };
        self.player.captions = captions;
        self.player.sources = sources;
        self.player.selected = selected;
        // After a broken stream: the server and soundtrack the viewer had chosen.
        if let Some((at, route, _, was)) = &self.broken {
            if at.elapsed() < Duration::from_secs(60) && *route == self.player.route {
                let same = |v: &Value| ["language", "name", "quality"].iter().all(|k| v[*k] == was[*k]);
                let p = &mut self.player;
                p.selected = p.sources.iter().position(same).unwrap_or(p.selected)
            }
        }
        self.start_source();
        if let Some(label) = self.caption_keep.take().filter(|_| self.player.session.is_some()) {
            self.player.seq += 1;
            let key = format!("captions-{}", self.player.seq);
            if let Some(url) = self.player.captions.pick(&label, key.clone()) {
                self.request(&key, &url, None);
                if !self.wait.contains(&key) {
                    self.player.captions.receive(&key, None);
                }
            }
        }
    }
    fn start_source(&mut self) {
        let p = &mut self.player;
        let url = strv(&p.sources[p.selected]["relay"]).to_owned();
        p.session = Session::start(url, p.clock, p.start_paused);
        if p.clock > 0 {
            p.seek_to = Some((p.clock, Instant::now()));
        }
        if self.player.session.is_none() {
            self.playback_failed();
            return;
        }
        self.player.waiting = Some(Instant::now());
        self.player.reveal();
    }
    fn playback_failed(&mut self) {
        // Automatic handoff would start the shared player with sound.
        if self.player.start_paused || (self.player.started && !self.player.playing) {
            self.stop_video();
            self.say("Playback stopped while paused. Select Play to retry.");
        } else {
            self.full_player();
        }
    }
    /// The stream broke while it played (aurorad and its relay restarted, or the server dropped it): ask for a new one and
    /// go on from the same place, once a minute. A second failure ends as before.
    fn recover(&mut self) -> bool {
        let p = &self.player;
        // Where the viewer is going, not where the picture still was: a jump may be what broke it.
        let at = p.seek_to.map_or(p.clock, |(t, _)| t);
        if !p.playing
            || p.confirm.is_some()
            || at < 1000
            || at.saturating_add(20000) >= p.duration
            || self.broken.as_ref().is_some_and(|v| v.0.elapsed() < Duration::from_secs(60))
        {
            return false;
        }
        let route = p.route.clone();
        let source = p.sources.get(p.selected).cloned().unwrap_or(Value::Null);
        self.broken = Some((Instant::now(), route.clone(), at, source));
        self.transition_video(route, false);
        true
    }
    fn relay_away(&self) -> bool {
        self.broken.as_ref().is_some_and(|v| v.0.elapsed() < RELAY_BACK)
    }
    /// When a change of stream starts to count: once the relay is back.
    fn relay_back(&self) -> Instant {
        self.broken.as_ref().map_or_else(Instant::now, |v| Instant::now().max(v.0 + RELAY_BACK))
    }
    fn full_player(&mut self) {
        let route = self.player.route.clone();
        self.transition_video(route, true);
    }
    fn transition_video(&mut self, route: Value, shared: bool) {
        let detail = if !shared && route["season"] != self.player.route["season"] {
            self.player.season_detail.take()
        } else {
            None
        };
        let keep = (!shared)
            .then(|| self.player.captions.chosen().or_else(|| self.caption_keep.take()))
            .flatten();
        self.stop_video();
        self.caption_keep = keep;
        if let Some(detail) = detail {
            self.data.insert("detail".into(), detail);
            self.data
                .insert("sent-season".into(), route["season"].clone());
            if let Some(item) = self.data.get_mut("selection") {
                item["season"] = route["season"].clone();
                item["targetEpisode"] = route["episode"].clone();
            }
            self.episode_scroll = 0.;
            if let Some(menu) = self.menus.last_mut().filter(|m| m.kind == Episodes) {
                *menu = Menu::new(&self.data, Episodes);
            }
        }
        if !route.is_object() {
            return;
        }
        if !crate::ums::busy() && !self.wait.contains("list-tv") && !self.relay_away() {
            if shared {
                self.web_player(route)
            } else {
                self.open_episode(route)
            }
        } else {
            self.player.transition = Some((self.relay_back(), shared, route));
        }
    }
    fn record_video(&mut self) {
        let p = &self.player;
        // Right after a jump the decoder still says the old place: the new one counts.
        let clock = p.seek_base();
        if !p.started || clock < 1000 || (self.unsaved.is_none() && clock == p.checkpoint) {
            return;
        }
        let saved = get(&self.data, "list-tv");
        let mut old = json!({});
        for field in ["n", "season", "time"] {
            if !p.saved[field].is_null() {
                old[field] = p.saved[field].clone()
            }
        }
        let mut mark = p.card.clone();
        for (k, v) in [
            ("key", p.route["initialId"].clone()),
            ("season", p.route["season"].clone()),
            ("n", p.route["episode"].clone()),
            ("time", json!(clock as f64 / 1000.)),
            ("durationSec", json!(p.duration as f64 / 1000.)),
        ] {
            mark[k] = v
        }
        let body = json!({"revision":saved["revision"],"progress":mark,"previous":old});
        // Behind another change of the list it waits for that answer (progress_reply).
        let busy = self.writes.contains("list-tv") || self.unsaved.is_some();
        self.player.last_save = Some(Instant::now());
        self.unsaved = Some(Unsaved { body, sent: false, refused: false });
        if !busy {
            self.send_position()
        }
    }
    fn send_position(&mut self) {
        let Some(position) = &mut self.unsaved else { return };
        position.sent = true;
        let body = position.body.clone();
        self.request("list-tv", "/catalog-list/tv", Some(body));
        if !self.wait.contains("list-tv") {
            self.unsaved = None
        }
    }
    /// An answer about the list while a position is on its way.
    pub(super) fn progress_reply(&mut self, result: Option<&Value>) {
        let Some(Unsaved { mut body, sent, refused }) = self.unsaved.take() else { return };
        let Some(saved) = result.filter(|v| v["recent"].is_array()) else {
            // The list changed somewhere else, or the answer got lost: it is read once more and the position goes out again.
            if !refused {
                self.request("list-tv", "/catalog-list/tv", None);
                self.unsaved = self.wait.contains("list-tv").then_some(Unsaved { body, sent: false, refused: true })
            }
            return;
        };
        self.data.insert("list-tv".into(), saved.clone());
        let entry = |id: &Value| list(&saved["recent"]).iter().find(|v| v["key"] == *id);
        if let Some(card) = entry(&self.player.route["initialId"]) {
            self.player.saved = card.clone();
            self.player.checkpoint = (card["time"].as_f64().unwrap_or(0.) * 1000.).round() as u64;
        }
        // The title may not be in the list yet.
        let card = entry(&body["progress"]["key"]).unwrap_or(&Value::Null);
        let there = ["time", "n", "season"].iter().all(|k| body["progress"][*k].as_f64() == card[*k].as_f64());
        if sent || there {
            return;
        }
        body["previous"] = json!({});
        for k in ["time", "n", "season"] {
            if !card[k].is_null() {
                body["previous"][k] = card[k].clone()
            }
        }
        body["revision"] = saved["revision"].clone();
        self.unsaved = Some(Unsaved { body, sent: false, refused });
        self.send_position()
    }
    pub fn finish_video(&mut self) {
        if self.player.active() {
            self.stop_video()
        }
        let until = Instant::now() + Duration::from_millis(450);
        while self.unsaved.is_some() && Instant::now() < until {
            match self.svc.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(reply) => self.put_aside(reply),
                Err(_) => break,
            }
        }
    }
    /// Out of sight no frame is drawn and no answer read, except for the last position: that must not wait for the viewer to
    /// come back.
    pub fn save_unseen(&mut self) {
        while self.unsaved.is_some() {
            let Ok(reply) = self.svc.rx.try_recv() else { return };
            self.put_aside(reply)
        }
    }
    fn put_aside(&mut self, reply: Reply) {
        match reply {
            Reply::Data(k, result) if k == "list-tv" => {
                if self.answered(&k).is_some() {
                    self.progress_reply(result.as_ref().ok())
                }
            }
            other => self.aside_replies.push_back(other),
        }
    }
    pub(super) fn stop_video(&mut self) {
        self.svc.cancel_stream();
        self.caption_keep = None;
        self.record_video();
        // Saved already, as after a pause: no answer comes that would bring the page up to date.
        let told = self.player.started && self.unsaved.is_none();
        self.player = Player {
            seq: self.player.seq,
            ..Default::default()
        };
        self.hits.clear();
        if told && self.page == Tv {
            self.list_follows()
        }
    }
    pub(super) fn update_video(&mut self) -> bool {
        if let Some(start) = self.player.switching {
            if start.elapsed() > Duration::from_secs(6) {
                self.playback_failed();
                return true;
            }
            if crate::ums::busy() {
                return false;
            }
            self.player.switching = None;
            self.start_source();
            return true;
        }
        if let Some((start, _, _)) = &self.player.transition {
            if start.elapsed() > Duration::from_secs(6) {
                self.stop_video();
                self.say("Player still closing. Please try again.");
                return true;
            }
            if self.wait.contains("list-tv") || crate::ums::busy() || self.relay_away() {
                return false;
            }
            let (_, shared, route) = self.player.transition.take().unwrap();
            self.transition_video(route, shared);
            return true;
        }
        if self.unsaved.is_none()
            && self
                .player
                .last_save
                .is_some_and(|t| t.elapsed() > Duration::from_secs(15))
        {
            self.record_video()
        }
        let mut dirty = self.player.tick();
        if self
            .player
            .waiting
            .is_some_and(|t| t.elapsed() > Duration::from_secs(23))
        {
            self.playback_failed();
            return true;
        }
        while let Some(event) = self.player.session.as_ref().and_then(Session::poll) {
            let p = &mut self.player;
            match event {
                Event::Ready => {
                    p.ready = true;
                    if p.start_paused {
                        p.started = true;
                        p.start_paused = false;
                        p.waiting = None;
                        p.reveal();
                    }
                }
                Event::Playing(on) => {
                    let was_playing = p.playing;
                    p.playing = on;
                    if !on && p.started {
                        p.waiting = None
                    }
                    if on {
                        if !p.advancing && !was_playing {
                            p.waiting = Some(Instant::now())
                        }
                        if !p.started {
                            p.reveal()
                        }
                        p.started = true;
                    }
                }
                Event::Clock(t) => {
                    let countdown = p.countdown();
                    let old_clock = p.subtitle_ms;
                    let advancing = t > p.clock && p.started && p.playing;
                    if advancing {
                        p.advancing = true;
                        p.waiting = None
                    }
                    if !p.accept_time(t) {
                        if !self.recover() {
                            self.playback_failed()
                        }
                        return true;
                    }
                    if p.seek_to.is_none() {
                        p.subtitle_sample = advancing.then(Instant::now);
                        p.subtitle_ms = p.clock;
                    }
                    if advancing
                        && p.heartbeat
                            .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
                    {
                        p.heartbeat = Some(Instant::now());
                        self.request("media-active", "/scarlet/playing", None);
                    }
                    let p = &self.player;
                    if p.hidden
                        && countdown == p.countdown()
                        && !p.captions.changed(old_clock, p.subtitle_ms)
                    {
                        continue;
                    }
                }
                Event::Length(t) => p.duration = t,
                Event::Size(..) => {}
                Event::Error => {
                    if p.started && p.waiting.is_none() && self.recover() {
                        // Goes on by itself.
                    } else if self.player.started && self.player.waiting.is_none() {
                        self.stop_video();
                        self.say("Playback stopped. Open the full player to retry.")
                    } else {
                        self.playback_failed()
                    }
                    return true;
                }
                Event::End => {
                    let genuine = p.started
                        && p.duration > 0
                        && p.last_real.saturating_add(4000) >= p.duration;
                    if p.confirm.is_some() {
                        self.stop_video()
                    } else if !genuine {
                        if !self.recover() {
                            self.playback_failed()
                        }
                    } else if let Some(route) =
                        p.next.take().filter(|_| p.auto_next && !p.cancelled_next)
                    {
                        self.transition_video(route, false)
                    } else {
                        self.stop_video()
                    }
                    return true;
                }
            }
            dirty = true;
        }
        dirty
    }
    /// A coloured button (scarletd/src/buttons.rs has the same for the other players). Outside a film red puts the pointer away or shows it,
    /// and the others are what they are in the menus.
    pub fn player_button(&mut self, name: &str) {
        if !self.video_front() {
            match name {
                "bar" => {
                    let shown = self.magic.pointer.is_some() && self.magic.moved.is_some_and(|at| at.elapsed() < Duration::from_secs(5));
                    self.turn_pointer(!shown)
                }
                "subs" => self.press(Key::Green),
                "list" => self.press(Key::Settings),
                "settings" => self.press(Key::Full),
                _ => {}
            }
            return;
        }
        let p = &mut self.player;
        if !p.started || p.confirm.is_some() {
            return;
        }
        match name {
            "bar" => {
                let show = p.hidden;
                if show {
                    p.reveal()
                } else {
                    p.hide()
                }
                self.turn_pointer(show)
            }
            "subs" => self.change_caption(None),
            "size" => {
                let next = if p.captions.size == 50 { 75 } else { 50 };
                p.captions.size = next;
                self.save_pref(Tv, "size", json!(next))
            }
            "list" => {
                if p.wheel && p.list.is_some() {
                    return p.toggle_wheel();
                }
                p.wheel = true;
                p.list = Some(p.captions.at());
                p.list_scroll = p.list_goal();
                p.reveal()
            }
            "settings" => {
                if p.wheel && p.list.is_some() {
                    p.wheel = false
                }
                p.toggle_wheel()
            }
            "audio" => self.other_soundtrack(),
            "best" => self.best_quality(),
            _ => {}
        }
    }
    /// The event loop does it (lib.rs): the pointer belongs to the TV.
    fn turn_pointer(&mut self, show: bool) {
        self.pointer_turn = Some(show);
        if show {
            self.pointer_rest = None
        } else {
            self.magic.pointer = None;
            self.pointer_rest = Some((Instant::now(), None))
        }
    }
    fn switch_source(&mut self) {
        self.player.clock = self.player.seek_base();
        self.record_video();
        let p = &mut self.player;
        p.subtitle_sample = None;
        p.start_paused = !p.playing;
        p.selected = p.draft;
        p.session = None;
        p.switching = Some(Instant::now());
        p.waiting = None;
        p.started = false;
        p.playing = false;
        p.ready = false;
        p.advancing = false;
        p.seek_to = None;
        p.last_real = p.clock;
        p.hide();
    }

    /// The track of a row of the list, 0 is Off.
    fn choose_caption(&mut self, row: usize) {
        self.with_caption(|c, key| c.choose(row, key))
    }
    fn change_caption(&mut self, reverse: Option<bool>) {
        self.with_caption(|c, key| match reverse {
            Some(back) => c.cycle(back, key),
            None => c.toggle(key),
        })
    }
    fn with_caption(&mut self, turn: impl FnOnce(&mut crate::captions::Captions, String) -> Option<String>) {
        let p = &mut self.player;
        p.seq += 1;
        let key = format!("captions-{}", p.seq);
        self.svc.cancel_stream();
        let url = turn(&mut p.captions, key.clone());
        if let Some(url) = url {
            self.request(&key, &url, None);
            if !self.wait.contains(&key) {
                self.player.captions.receive(&key, None);
            }
        }
    }
    /// From English to the original soundtrack, and back, where the servers have both.
    fn other_soundtrack(&mut self) {
        let p = &mut self.player;
        let Some(current) = p.sources.get(p.selected) else {
            return;
        };
        let language = |v: &Value| {
            let name = strv(&v["language"]);
            match name
                .split(|c: char| !c.is_ascii_alphabetic())
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str()
            {
                "en" | "eng" | "english" => 1,
                "ja" | "jp" | "jpn" | "japanese" => 2,
                _ if name.contains("日本語") => 2,
                _ => 0,
            }
        };
        let english = language(current) != 1;
        if let Some((index, _)) = p
            .sources
            .iter()
            .enumerate()
            .filter(|(_, v)| (language(v) == 1) == english && !strv(&v["language"]).is_empty())
            .min_by_key(|(_, v)| {
                (
                    !english && language(v) != 2,
                    v["quality"] != current["quality"],
                    v["name"] != current["name"],
                )
            })
        {
            p.draft = index;
            self.switch_source();
        }
    }
    /// The most lines there are in the language that plays; the same server where it has them.
    fn best_quality(&mut self) {
        let p = &mut self.player;
        let Some(now) = p.sources.get(p.selected) else { return };
        let best = p
            .sources
            .iter()
            .enumerate()
            .filter(|(_, v)| v["language"] == now["language"])
            .max_by_key(|(i, v)| (lines(strv(&v["quality"])), v["name"] == now["name"], std::cmp::Reverse(*i)));
        if let Some((index, _)) = best.filter(|(_, v)| lines(strv(&v["quality"])) > lines(strv(&now["quality"]))) {
            p.draft = index;
            self.switch_source()
        }
    }
    /// Media, channel and number keys while a title plays.
    pub(super) fn video_media(&mut self, key: Key) {
        let p = &mut self.player;
        let playing = matches!(key, Key::Play | Key::Pause | Key::Toggle);
        if !p.started || (p.wheel && !playing) || (p.confirm.is_some() && !matches!(key, Key::Play | Key::Toggle)) {
            return;
        }
        if p.confirm.is_some() {
            return p.stay();
        }
        let route = match key {
            Key::Next | Key::PageUp => p.next.clone(),
            Key::Previous | Key::PageDown => p.previous.clone(),
            _ => None,
        };
        if let Some(route) = route {
            return self.transition_video(route, false);
        }
        match key {
            Key::Play if p.playing => p.reveal(),
            Key::Pause if !p.playing => p.reveal(),
            Key::Play | Key::Pause | Key::Toggle => {
                p.send(if p.playing { Control::Pause } else { Control::Play });
                p.reveal()
            }
            Key::Stop => self.ask_leave(),
            Key::Rewind => p.seek(p.seek_base().saturating_sub(p.seek_step)),
            Key::Forward => p.seek(p.seek_base().saturating_add(30000)),
            Key::Digit(n) if p.duration > 0 => p.seek(p.duration / 10 * n as u64),
            Key::Captions => self.change_caption(None),
            Key::Audio => self.other_soundtrack(),
            _ => p.reveal(),
        }
    }
    /// The wheel moves through the open player settings; otherwise it only shows the controls.
    pub(super) fn video_wheel(&mut self, key: Key) -> bool {
        let p = &mut self.player;
        if p.wheel {
            self.video_key(key);
            return true;
        }
        if !p.started || p.confirm.is_some() || p.lock_pointer() {
            return false;
        }
        p.reveal();
        true
    }
    fn ask_leave(&mut self) {
        let p = &mut self.player;
        p.confirm = Some(false);
        p.resume_after = p.playing;
        p.reveal();
        p.send(Control::Pause);
        p.waiting = None
    }
    pub(super) fn video_key(&mut self, key: Key) {
        if Self::is_magic(key) {
            return self.video_media(key);
        }
        let p = &mut self.player;
        if !p.started {
            if matches!(key, Key::Back | Key::Ok) {
                self.stop_video()
            }
            return;
        }
        if let Some(leave) = p.confirm {
            match key {
                Key::Back => p.stay(),
                Key::Right | Key::Down => p.confirm = Some(true),
                Key::Left | Key::Up => p.confirm = Some(false),
                Key::Ok if leave => self.stop_video(),
                Key::Ok => p.stay(),
                _ => {}
            }
            return;
        }
        if let Some(at) = p.list.filter(|_| p.wheel) {
            let last = p.captions.names().len() - 1;
            match key {
                Key::Up => p.list = Some(at.saturating_sub(1)),
                Key::Down => p.list = Some((at + 1).min(last)),
                Key::Ok => {
                    p.toggle_wheel();
                    self.choose_caption(at)
                }
                Key::Back | Key::Quick | Key::Settings => p.toggle_wheel(),
                _ => {}
            }
            return;
        }
        if p.wheel {
            match key {
                Key::Up => p.option = p.option.saturating_sub(1),
                Key::Down => p.option = (p.option + 1).min(9),
                Key::Ok if p.option == 1 => {
                    p.auto_next = !p.auto_next;
                    let setting = if p.season_boundary {
                        "nextSeason"
                    } else {
                        "auto"
                    };
                    self.adjust_catalog(Tv, setting, 1)
                }
                Key::Ok | Key::Left | Key::Right if (2..=4).contains(&p.option) => p.choose_source(
                    ["quality", "language", "name"][p.option - 2],
                    matches!(key, Key::Left),
                ),
                Key::Ok | Key::Left | Key::Right if p.option == 5 => {
                    self.change_caption(Some(matches!(key, Key::Left)));
                }
                Key::Ok | Key::Left | Key::Right if p.option == 6 => {
                    self.adjust_catalog(Tv, "size", if matches!(key, Key::Left) { -1 } else { 1 });
                    self.player.captions.size = catalog_prefs(&self.data, Tv)["size"]
                        .as_u64()
                        .unwrap_or(50)
                        .clamp(50, 200);
                }
                Key::Left | Key::Right | Key::Ok if p.option == 7 => {
                    p.captions.delay_ms = match key {
                        Key::Left => (p.captions.delay_ms - 100).max(-10000),
                        Key::Right => (p.captions.delay_ms + 100).min(10000),
                        _ => 0,
                    };
                }
                Key::Ok if p.option == 8 => self.full_player(),
                Key::Ok if p.option == 9 && p.draft != p.selected => {
                    self.switch_source();
                }
                Key::Ok if p.option == 0 => {
                    p.seek_step = match p.seek_step {
                        10000 => 30000,
                        30000 => 5000,
                        _ => 10000,
                    }
                }
                Key::Ok | Key::Back | Key::Quick | Key::Settings => p.toggle_wheel(),
                _ => {}
            }
            return;
        }
        if p.hidden && matches!(key, Key::Up | Key::Down | Key::Left | Key::Right) {
            p.reveal();
            // Left and right move the video at once, with the time bar lit until the bar goes (the owner, 2026-12-26).
            if p.started && p.countdown().is_none() && matches!(key, Key::Left | Key::Right) {
                p.controls = None;
                p.seek(if matches!(key, Key::Left) { p.seek_base().saturating_sub(p.seek_step) } else { p.seek_base().saturating_add(p.seek_step) })
            }
            return;
        }
        if p.countdown().is_some() && p.controls.is_none() {
            match key {
                Key::Ok if p.next_cancel_focus == Some(true) => {
                    p.cancelled_next = true;
                    p.next_cancel_focus = None;
                    return;
                }
                Key::Ok => {
                    if let Some(route) = p.next.clone() {
                        self.transition_video(route, false)
                    }
                    return;
                }
                Key::Up if p.next_cancel_focus.is_none() => {
                    p.next_cancel_focus = Some(false);
                    return;
                }
                Key::Up | Key::Down if p.next_cancel_focus.is_some() => {
                    p.next_cancel_focus = None;
                    return;
                }
                Key::Left | Key::Right if p.next_cancel_focus.is_some() => {
                    p.next_cancel_focus = Some(matches!(key, Key::Right));
                    return;
                }
                _ => {}
            }
        }
        if let Some(at) = p.controls {
            match key {
                Key::Left => {
                    p.controls = Some(at.saturating_sub(1));
                    p.reveal();
                    return;
                }
                Key::Right => {
                    p.controls = Some((at + 1).min(3));
                    p.reveal();
                    return;
                }
                Key::Up => {
                    p.controls = None;
                    p.reveal();
                    return;
                }
                Key::Ok if at == 0 || at == 2 => {
                    if let Some(route) = if at == 0 {
                        p.previous.clone()
                    } else {
                        p.next.clone()
                    } {
                        self.transition_video(route, false)
                    }
                    return;
                }
                Key::Ok if at == 3 => {
                    p.toggle_wheel();
                    return;
                }
                _ => {}
            }
        }
        match key {
            Key::Down if p.started => {
                p.reveal();
                p.controls = Some(1)
            }
            Key::Back if p.countdown().is_some() => p.cancelled_next = true,
            Key::Back => self.ask_leave(),
            Key::Quick | Key::Settings if p.started => p.toggle_wheel(),
            Key::Left => p.seek(p.seek_base().saturating_sub(p.seek_step)),
            Key::Right => p.seek(p.seek_base().saturating_add(p.seek_step)),
            Key::Ok if p.started => {
                p.send(if p.playing {
                    Control::Pause
                } else {
                    Control::Play
                });
                p.reveal()
            }
            _ => p.reveal(),
        }
    }
    pub(super) fn video_pointer(&mut self, x: f32, y: f32, click: bool) -> bool {
        let p = &mut self.player;
        if !p.started {
            if click && (183.0..358.0).contains(&x) && (770.0..830.0).contains(&y) {
                self.stop_video()
            }
            return true;
        }
        if p.confirm.is_some() {
            if (616.0..680.0).contains(&y)
                && ((688.0..952.0).contains(&x) || (968.0..1232.0).contains(&x))
            {
                p.confirm = Some(x >= 968.);
                if click {
                    self.video_key(Key::Ok)
                }
            }
            return true;
        }
        if p.countdown().is_some() {
            let dx = x - 1456. - p.next_offset();
            p.next_cancel_focus = None;
            if (672.0..727.0).contains(&y)
                && ((0.0..184.0).contains(&dx) || (200.0..348.0).contains(&dx))
            {
                p.controls = None;
                p.next_cancel_focus = Some(dx >= 200.);
                if click {
                    self.video_key(Key::Ok)
                }
                return true;
            }
        }
        if p.hidden {
            if click {
                p.reveal()
            }
            return click;
        }
        if p.wheel {
            if (1376.0..1811.0).contains(&x) && (333.0..963.0).contains(&y) {
                let row = ((y - 333.) / 63.) as usize;
                match p.list {
                    None => p.option = row,
                    Some(at) => {
                        let all = p.captions.names().len();
                        if row >= all.min(LISTED) {
                            return true;
                        }
                        // Pointing moves the focus only, not the list under the hand.
                        let to = Player::list_from(at, all) + row;
                        if click {
                            p.list = Some(to)
                        } else if Player::list_from(to, all) == Player::list_from(at, all) {
                            p.list = Some(to);
                        }
                    }
                }
                if click {
                    self.video_key(Key::Ok)
                }
            } else if click {
                p.toggle_wheel()
            }
        } else {
            p.hover = None;
            if click {
                p.controls = None;
            }
            p.reveal();
            if (65.0..=1855.0).contains(&x) && (882.0..=948.0).contains(&y) && p.duration > 0 {
                let at = ((x - 65.) / 1790. * p.duration as f32) as u64;
                p.hover = Some(at);
                if click {
                    p.controls = None;
                }
                if click {
                    p.seek(at)
                }
            } else if (957.0..=1019.0).contains(&y) {
                let hover = [848., 929., 1010., 1793.]
                    .iter()
                    .position(|left| x >= *left && x <= *left + 62.);
                if hover.is_some() {
                    p.controls = hover;
                }
                if click && p.controls.is_some() {
                    self.video_key(Key::Ok)
                }
            } else if click && (40.0..107.0).contains(&y) && (61.0..130.0).contains(&x) {
                self.stop_video()
            } else if click && (40.0..107.0).contains(&y) && (1520.0..1855.0).contains(&x) {
                p.auto_next = !p.auto_next;
                let setting = if p.season_boundary {
                    "nextSeason"
                } else {
                    "auto"
                };
                self.adjust_catalog(Tv, setting, 1)
            } else if click {
                p.controls = None;
                self.video_key(Key::Ok)
            }
        }
        true
    }
}

/// A title that plays, for the pictures.
#[cfg(feature = "diagnostics")]
pub(super) fn sample() -> Player {
    let tracks: Vec<_> = ["English", "English (SDH)", "Deutsch", "Español", "Français", "Italiano", "日本語", "Norsk", "Português", "Svenska", "Türkçe", "Polski"].iter().enumerate()
        .map(|(i, l)| json!({"caption":format!("/scarlet/caption/{i:036x}"),"label":l})).collect();
    let mut captions = crate::captions::Captions::plan(&json!({"result":{"tracks":tracks}}), 50).unwrap();
    captions.choose(1, "x".into());
    Player { pending: Some("sample".into()), started: true, playing: false, ready: true, clock: 93000, duration: 3600000, title: "Northbound".into(), episode_label: "S1 E3 · Chapter 3".into(), captions, sources: vec![json!({"name":"HD-1","language":"English","quality":"1080"})], ..Default::default() }
}

/// The last position reaches the service whatever is under way, with the whole card of its title.
#[cfg(feature = "diagnostics")]
pub(super) fn check_position(g: &mut Gpu) {
    let (svc, jobs, replies) = Service::isolated();
    let mut s = Shell::with_data(svc, Data::new());
    s.intro = intro::Intro::Done;
    let refused = || Err::<Value, String>("Service unavailable (409/0)".into());
    let saved = |revision: u64, time: Option<f64>| {
        let recent = time.map_or(json!([]), |t| json!([{"key":"tv-7","title":{"english":"Name"},"season":1,"n":2,"time":t,"durationSec":1400}]));
        Ok::<Value, String>(json!({"ready":true,"revision":revision,"items":[],"recent":recent}))
    };
    s.data.insert("settings".into(), json!({"scarletTvPrefs":{"nativeVideo":true,"titles":"Original"}}));
    s.data.insert("tv".into(), json!({"result":{"trending":[{"key":"tv-7","title":{"english":"Name","original":"Namae"},"anime":true}]}}));
    s.go(Tv);
    let route = json!({"catalog":"tv","initialId":"tv-7","episode":2,"season":1});
    let play = |s: &mut Shell, clock: u64| {
        s.data.insert("list-tv".into(), saved(4, None).unwrap());
        s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-7","title":"Namae","cover":"https://example.invalid/c","anime":true}));
        s.data.insert("detail".into(), json!({"result":{"title":{"key":"tv-7","season":1,"title":{"english":"Name","original":"Namae"}},"episodes":[{"n":2,"play":true}]}}));
        s.wait.clear();
        s.writes.clear();
        s.unsaved = None;
        while jobs.try_recv().is_ok() {}
        s.open_episode(route.clone());
        assert_eq!(jobs.try_recv().unwrap().body.unwrap()["kind"], "play");
        (s.player.started, s.player.clock, s.player.duration) = (true, clock, 1400000);
    };
    let position = |s: &mut Shell| {
        let _ = &s;
        let job = jobs.try_recv().unwrap();
        assert_eq!(job.url, "/catalog-list/tv");
        job.body
    };
    // The whole card, and a write refused because the list changed: read once, then sent again with what it is now.
    play(&mut s, 60000);
    s.stop_video();
    let body = position(&mut s).unwrap();
    assert_eq!((&body["progress"]["anime"], &body["progress"]["title"]["english"], &body["progress"]["title"]["original"]), (&json!(true), &json!("Name"), &json!("Namae")));
    replies.send(Reply::Data("list-tv".into(), refused())).unwrap();
    s.update(g).unwrap();
    assert!(position(&mut s).is_none(), "the list is read again");
    replies.send(Reply::Data("list-tv".into(), saved(9, Some(20.)))).unwrap();
    s.update(g).unwrap();
    let again = position(&mut s).unwrap();
    assert_eq!((&again["revision"], &again["previous"]["time"], &again["progress"]["time"]), (&json!(9), &json!(20.), &json!(60.)));
    // Refused twice: no third time.
    replies.send(Reply::Data("list-tv".into(), refused())).unwrap();
    s.update(g).unwrap();
    assert!(s.unsaved.is_none());
    // Closed while an earlier position is under way: the last one follows, also when nothing is drawn any more.
    play(&mut s, 60000);
    s.record_video();
    assert_eq!(position(&mut s).unwrap()["progress"]["time"], 60.);
    s.player.clock = 75000;
    s.suspend();
    assert!(jobs.try_recv().is_err() && !s.player.active());
    replies.send(Reply::Data("apps".into(), Ok(json!({"apps":[{"id":"late"}],"dock":[]})))).unwrap();
    replies.send(Reply::Data("list-tv".into(), saved(5, Some(60.)))).unwrap();
    s.save_unseen();
    let last = position(&mut s).unwrap();
    assert_eq!((&last["revision"], &last["previous"]["time"], &last["progress"]["time"]), (&json!(5), &json!(60.), &json!(75.)));
    replies.send(Reply::Data("list-tv".into(), saved(6, Some(75.)))).unwrap();
    s.save_unseen();
    assert!(s.unsaved.is_none() && jobs.try_recv().is_err());
    s.update(g).unwrap();
    assert_eq!(get(&s.data, "apps")["apps"][0]["id"], "late", "other answers wait for the page");
    // Closed while the list is only being read.
    play(&mut s, 60000);
    s.sync_list(None);
    assert!(position(&mut s).is_none());
    s.stop_video();
    assert_eq!(position(&mut s).unwrap()["progress"]["time"], 60.);
    replies.send(Reply::Data("list-tv".into(), saved(4, None))).unwrap();
    s.update(g).unwrap();
    assert!(s.wait.contains("list-tv"), "the older answer does not count");
    // Left right after a jump: the place it went to, not the one before.
    play(&mut s, 60000);
    s.player.seek_to = Some((90000, Instant::now()));
    s.stop_video();
    assert_eq!(position(&mut s).unwrap()["progress"]["time"], 90.);
    println!("The last position: its card, a refusal, closing, leaving and a list being read OK");
}
#[cfg(feature = "diagnostics")]
pub(super) fn check_controls(s: &mut Shell, g: &mut Gpu) {
    let route = json!({"season":1,"episode":12,"initialId":"tv-99"});
    let mut detail = json!({"title":{"season":1,"key":"tv-99"},"seasons":[{"n":0},{"n":3},{"n":2}],"episodes":[{"n":12,"play":true}]});
    assert_eq!(following_season(&detail, &route), Some(2));
    assert_eq!(first_episode(&detail, &route["initialId"], 2), None);
    detail["title"]["season"] = json!(2);
    detail["episodes"] = json!([{"n":3,"play":true},{"n":1,"play":false},{"n":2,"play":true}]);
    assert_eq!(first_episode(&detail, &route["initialId"], 2), Some(2));
    let relay = "http://127.0.0.1:7777/relay/abc/test/video.mp4";
    let (sources,selected) = stream(&json!({"result":{"sources":[
        {"relay":"https://example.invalid/video.mp4","quality":"4K"},
        {"relay":relay,"name":"A","quality":"720","language":"Original"},
        {"relay":"http://127.0.0.1:7777/relay/abc/b/video.mp4","name":"A","quality":"720","language":"English"},
        {"relay":"http://127.0.0.1:7777/relay/abc/c/video.mp4","name":"A","quality":"1080","language":"English"}
    ]}}),true).unwrap();
    assert_eq!(sources.len(), 3);
    assert_eq!(selected, 1);
    s.player.sources = sources;
    s.player.selected = selected;
    s.player.toggle_wheel();
    s.player.choose_source("quality", false);
    assert_eq!(s.player.draft, 2);
    s.player.choose_source("language", true);
    assert_eq!(s.player.draft, 0);
    s.player.toggle_wheel();
    assert_eq!(s.player.draft, selected);
    for bad in [
        "http://localhost:7777/relay/x/y/video.mp4",
        "https://example.invalid/video.mp4",
        "http://127.0.0.1:7777/relay/a/../video.mp4",
    ] {
        assert!(stream(&json!({"result":{"sources":[{"relay":bad}]}}), true).is_none());
    }
    crate::captions::check(g);
    let mut timed = Player {
        clock: 1000,
        subtitle_ms: 1000,
        playing: true,
        subtitle_sample: Some(Instant::now() - Duration::from_millis(500)),
        ..Default::default()
    };
    timed.captions=crate::captions::Captions::plan(&json!({"result":{"tracks":[{"caption":"/scarlet/caption/123456789012345678901234567890123456","lang":"en"}]}}),50).unwrap();
    timed.captions.toggle("test".into());
    timed.captions.receive(
        "test",
        crate::captions::decode(b"00:01.100 --> 00:01.800\nExample"),
    );
    assert_eq!(timed.wait_ms(250), 0);
    assert!(timed.tick());
    timed.playing = false;
    timed.subtitle_sample = Some(Instant::now() - Duration::from_secs(2));
    assert!(!timed.tick());
    timed.playing = true;
    assert!(timed.tick());
    assert_eq!(timed.clock, 1000);
    assert_eq!(timed.subtitle_ms, 2500);
    assert!(crate::captions::Captions::plan(
        &json!({"result":{"sources":[{"relay":relay}],"tracks":[{"lang":"en"}]}}),
        100
    )
    .is_none());
    assert!(s.player.pending.is_some());
    s.player_button("bar");
    assert!(!s.player.hidden, "nothing plays yet");
    s.player.started = true;
    s.player.ready = true;
    s.player.playing = true;
    s.player.duration = 3600000;
    let next = s.player.next.replace(json!({}));
    let auto = s.player.auto_next;
    s.player.auto_next = true;
    s.player.clock = 3585500;
    s.player.hide_at = Some(Instant::now());
    assert!(s.player.tick());
    assert_eq!(s.player.countdown(), Some(15));
    assert!(s.player.animate_next());
    // The bar has faded, the card has not: the pointer reaches its buttons.
    assert!(s.player.hidden && !s.pointer_locked());
    s.video_pointer(1760., 700., false);
    assert_eq!(s.player.next_cancel_focus, Some(true));
    s.player.next_cancel_focus = None;
    s.press(Key::Right);
    assert_eq!(s.player.controls, Some(1));
    s.press(Key::Up);
    s.press(Key::Up);
    s.press(Key::Right);
    assert_eq!(s.player.next_cancel_focus, Some(true));
    s.press(Key::Ok);
    assert!(s.player.cancelled_next);
    assert!(s.player.accept_time(50000));
    assert!(!s.player.cancelled_next);
    s.player.clock = 3585500;
    assert!(s.video_pointer(1760., 700., true));
    assert!(s.player.cancelled_next);
    s.player.cancelled_next = false;
    s.player.draw(g);
    s.press(Key::Back);
    assert!(s.player.cancelled_next && s.player.confirm.is_none());
    s.player.cancelled_next = false;
    s.player.hide();
    assert_eq!(s.player.countdown(), None);
    s.player.reveal();
    s.player.auto_next = auto;
    s.player.next = next;
    s.player.clock = 0;
    assert!(!s.player.accept_time(3600000));
    s.player.seek_to = Some((93000, Instant::now()));
    s.player.clock = 93000;
    assert!(s.player.accept_time(0));
    assert_eq!(s.player.clock, 93000);
    assert!(s.player.accept_time(93000));
    s.player.seek_to = Some((180000, Instant::now() - Duration::from_secs(3)));
    assert!(s.player.accept_time(93000) && s.player.seek_to.is_none());
    assert_eq!(s.player.last_real, 93000);
    // The jump arrives after all, too late: the picture runs on from there, and its end is a real one.
    assert!(s.player.accept_time(180000) && s.player.accept_time(180200));
    assert_eq!(s.player.last_real, 180200);
    s.player.last_real = 93000;
    s.player.clock = 93000;
    s.player.draw(g);
    // The keys of other remotes, and the numbers: tenths of the title.
    s.press(Key::Digit(5));
    assert_eq!(s.player.seek_to.map(|v| v.0), Some(1800000));
    s.press(Key::Rewind);
    assert_eq!(s.player.seek_to.map(|v| v.0), Some(1790000));
    s.press(Key::Forward);
    assert_eq!(s.player.seek_to.map(|v| v.0), Some(1820000));
    s.press(Key::Stop);
    assert_eq!(s.player.confirm, Some(false));
    s.press(Key::Digit(1));
    s.press(Key::Play);
    assert!(s.player.confirm.is_none() && s.player.seek_to.is_some_and(|v| v.0 == 1820000));
    s.player.seek_to = None;
    s.player.clock = 93000;
    s.player.controls = None;
    s.player.reveal();
    s.press(Key::Down);
    s.press(Key::Right);
    assert_eq!(s.player.controls, Some(2));
    s.player_button("bar");
    assert!(s.player.hidden && s.player.controls.is_none() && s.pointer_turn.take() == Some(false));
    // Without the bar an arrow shows it, on the time bar, and moves ten seconds; the next one goes on from there.
    let (step, ready) = (std::mem::replace(&mut s.player.seek_step, 10000), std::mem::replace(&mut s.player.ready, true));
    s.player.seek_to = None;
    s.press(Key::Right);
    assert!(!s.player.hidden && s.player.controls.is_none() && s.player.seek_to.is_some_and(|v| v.0 == 103000), "{:?}", s.player.seek_to);
    s.player.hide();
    s.player.seek_to = None;
    s.press(Key::Left);
    assert!(!s.player.hidden && s.player.controls.is_none() && s.player.seek_to.is_some_and(|v| v.0 == 83000));
    s.player.hide();
    s.press(Key::Down);
    assert_eq!(s.player.controls, Some(1), "the others only show it");
    (s.player.seek_step, s.player.ready, s.player.seek_to, s.player.seek_due) = (step, ready, None, None);
    s.player.hide();
    s.pointer_turn = None;
    assert!(!s.pointer_awake(700., 890., false));
    assert!(!s.video_pointer(700., 890., false));
    assert!(s.player.hidden);
    s.player_button("bar");
    assert!(!s.player.hidden && s.pointer_turn.take() == Some(true));
    for open in [true, false] {
        s.player_button("settings");
        assert!(s.player.wheel == open && s.player.list.is_none());
        s.player.draw(g);
    }
    // The list of subtitles, from the settings and back; the two smallest sizes.
    for (name, list) in [("settings", false), ("list", true), ("settings", false), ("list", true)] {
        s.player_button(name);
        assert!(s.player.wheel && s.player.list.is_some() == list, "{name}");
        s.player.draw(g);
    }
    s.press(Key::Down);
    s.press(Key::Back);
    assert!(!s.player.wheel && s.player.list.is_none());
    let before = s.player.captions.size;
    let sizes: Vec<u64> = (0..3).map(|_| { s.player_button("size"); s.player.captions.size }).collect();
    assert!(sizes == [50, 75, 50] || sizes == [75, 50, 75]);
    s.player.captions.size = before;
    // Saved like any setting; here nobody answers.
    s.queued_settings = None;
    for list in [&mut s.wait, &mut s.writes] {
        list.remove("settings");
    }
    assert_eq!([(0, 3), (4, 21), (12, 21), (20, 21)].map(|(at, n)| Player::list_from(at, n)), [0, 0, 7, 11]);
    s.press(Key::Settings);
    s.press(Key::Down);
    s.press(Key::Down);
    s.press(Key::Right);
    assert_eq!(s.player.draft, 2);
    s.press(Key::Back);
    assert_eq!(s.player.draft, s.player.selected);
    assert!(s.player.switching.is_none());
    let original = std::mem::take(&mut s.player);
    s.player = Player {
        pending: Some("diagnostic".into()),
        started: true,
        ready: true,
        clock: 93000,
        checkpoint: 93000,
        sources: original.sources.clone(),
        selected: 1,
        ..Default::default()
    };
    s.press(Key::Settings);
    s.press(Key::Down);
    s.press(Key::Down);
    s.press(Key::Right);
    for _ in 0..5 {
        s.press(Key::Down);
    }
    s.press(Key::Left);
    assert_eq!(s.player.captions.delay_ms, -100);
    s.press(Key::Ok);
    assert_eq!(s.player.captions.delay_ms, 0);
    s.press(Key::Down);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.player.selected, 2);
    assert_eq!(s.player.clock, 93000);
    assert!(s.player.switching.is_some() && s.player.start_paused && !s.player.started);
    s.playback_failed();
    assert!(!s.player.active() && s.player.transition.is_none());
    assert!(s.notice.as_ref().unwrap().0.contains("paused"));
    s.player = Player {
        pending: Some("remote".into()),
        started: true,
        playing: true,
        clock: 93000,
        checkpoint: 93000,
        sources: original.sources.clone(),
        selected: 1,
        ..Default::default()
    };
    // A stream that breaks while it plays goes on from there, once; a paused one never starts by itself.
    s.player.route = original.route.clone();
    s.player.duration = 3600000;
    s.player.playing = false;
    assert!(!s.recover());
    s.player.playing = true;
    let playing = std::mem::take(&mut s.player);
    s.player = Player {
        started: true,
        playing: true,
        clock: 93000,
        // Written already: nothing goes out before the new stream.
        checkpoint: 1200000,
        duration: 3600000,
        seq: 900,
        route: playing.route.clone(),
        sources: original.sources.clone(),
        selected: 2,
        ..Default::default()
    };
    s.player.confirm = Some(false);
    assert!(!s.recover(), "never under the leave question");
    s.player.confirm = None;
    s.player.seek_to = Some((1200000, Instant::now()));
    assert!(s.recover() && s.player.active() && s.player.transition.is_some());
    assert!(!s.update_video() && s.player.transition.is_some(), "it waits until the relay is back");
    assert_eq!(s.broken.as_ref().map(|v| v.2), Some(1200000), "a jump that broke it is kept");
    s.broken.as_mut().unwrap().0 -= Duration::from_secs(6);
    s.update_video();
    let key = s.player.pending.clone().expect("Scarlet asks for a new stream, not Aurora");
    assert_eq!(key, "stream-901");
    assert_eq!(s.player.clock, 1200000);
    assert_eq!(s.broken.as_ref().unwrap().3["quality"], "1080");
    s.wait.remove(&key);
    s.player = playing;
    assert!(!s.recover(), "once a minute");
    s.broken = None;
    s.player.sources[0]["language"] = json!("ja");
    s.player_button("subs");
    assert!(s.player.started && s.player.captions.label() == "Unavailable");
    s.player_button("audio");
    assert!(s.player.switching.is_some() && !s.player.start_paused);
    assert_eq!(s.player.selected, 0);
    s.press(Key::Back);
    s.player = original;
    println!("WebVTT, SubRip, overlap, caption cancellation, Blue and Yellow shortcuts OK");
    s.press(Key::Quick);
    assert_eq!(s.menus.last().unwrap().kind, Quick);
    assert!(!s.video_front());
    s.frame(g, 0.016);
    s.press(Key::Quick);
    assert!(s.video_front());
    s.show_recents();
    assert_eq!(s.menus.last().unwrap().kind, Recent);
    s.frame(g, 0.016);
    s.show_recents();
    assert!(s.video_front());
    s.press(Key::Inputs);
    assert_eq!(s.menus.last().unwrap().kind, Inputs);
    s.frame(g, 0.016);
    s.press(Key::Back);
    assert!(s.video_front());
    s.press(Key::Settings);
    s.press(Key::Back);
    assert!(!s.player.wheel && s.player.active());
    s.press(Key::Back);
    assert_eq!(s.player.confirm, Some(false));
    s.player.draw(g);
    s.press(Key::Back);
    assert!(s.player.active());
    s.press(Key::Back);
    s.press(Key::Right);
    s.press(Key::Ok);
    assert!(!s.player.active());
}
/// How many lines a quality has by its name: 1080p, 4K, FHD. 0: it does not say.
fn lines(name: &str) -> u32 {
    let s = name.to_ascii_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| s.contains(w));
    let number = s.split(|c: char| !c.is_ascii_digit()).filter(|n| n.len() == 3 || n.len() == 4).find_map(|n| n.parse().ok());
    match number {
        _ if has(&["4k", "uhd", "2160"]) => 2160,
        _ if has(&["2k", "qhd", "1440"]) => 1440,
        _ if has(&["fhd", "full hd"]) => 1080,
        Some(n) => n,
        _ if has(&["hd"]) => 720,
        _ if has(&["sd"]) => 480,
        _ => 0,
    }
}
