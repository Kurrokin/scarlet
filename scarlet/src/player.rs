//! Native playback for progressive streams already accepted by Aurora's local
//! relay. Hosted sources and streams with external subtitles retain their player.
use super::*;
use crate::ums::{Control, Event, Session};

const HIDE: Duration = Duration::from_secs(4);
const HOLD_GREEN: Duration = Duration::from_millis(650);
#[derive(Default)]
pub(super) struct Player {
    seq: u64,
    pub(super) captions: crate::captions::Captions,
    pending: Option<String>,
    transition: Option<(Instant, bool, Value)>,
    controls: Option<usize>,
    hover: Option<u64>,
    seek_to: Option<(u64, Instant)>,
    auto_next: bool,
    next: Option<Value>,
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
    green: Option<Instant>,
    hide_at: Option<Instant>,
    checkpoint: u64,
    last_save: Option<Instant>,
    heartbeat: Option<Instant>,
    subtitle_sample: Option<Instant>,
    subtitle_ms: u64,
    last_real: u64,
    saved: Value,
    seek_step: u64,
    waiting: Option<Instant>,
}
fn adjacent(detail: &Value, route: &Value) -> (Option<Value>, Option<Value>) {
    let mut previous = None;
    let mut found = false;
    for ep in list(&detail["result"]["episodes"]) {
        let Some(n) = ep["n"].as_u64().filter(|n| *n > 0 && *n <= 999999) else {
            continue;
        };
        if ep["play"] == false {
            continue;
        }
        if route["episode"] == n {
            found = true;
            continue;
        }
        let mut link = route.clone();
        link["episode"] = json!(n);
        if found {
            return (previous, Some(link));
        }
        previous = Some(link)
    }
    if found {
        (previous, None)
    } else {
        (None, None)
    }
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
        self.active() && (self.green.is_some() || self.hidden)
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
    // A manual Green press suppresses the entire HUD until deliberate input.
    // The idle timeout hides the bar but leaves the countdown available.
    fn countdown(&self) -> Option<u64> {
        (self.up_next()
            && !self.wheel
            && self.confirm.is_none()
            && (!self.hidden || self.hide_at.is_some()))
        .then(|| self.duration.saturating_sub(self.clock).div_ceil(1000))
    }
    pub(super) fn upcoming_art(&self) -> Option<&str> {
        (self.started
            && self.auto_next
            && self.duration > 30000
            && self.clock.saturating_add(30000) >= self.duration
            && !self.next_art.is_empty())
        .then_some(self.next_art.as_str())
    }
    pub(super) fn animate_next(&mut self) -> bool {
        if self.countdown().is_none() || !self.started {
            self.next_opened = None;
            self.next_cancel_focus = None;
            return false;
        }
        self.next_opened.get_or_insert_with(Instant::now).elapsed() < Duration::from_millis(450)
    }
    fn next_offset(&self) -> f32 {
        self.next_opened.map_or(0., |at| {
            44. * (1. - (at.elapsed().as_secs_f32() / 0.45).min(1.)).powi(3)
        })
    }
    fn draw_next(&self, g: &mut Gpu, seconds: u64) {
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
        let season = self.route["season"].as_u64().unwrap_or(1);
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
    }
    fn stay(&mut self) {
        self.confirm = None;
        self.controls = None;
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
        self.wheel = false
    }
    fn reveal(&mut self) {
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
        self.seek_to = Some((t, Instant::now()));
        self.send(Control::Seek(t));
        self.reveal()
    }
    fn accept_time(&mut self, t: u64) -> bool {
        let aim = self.seek_to.map_or(self.last_real, |(t, _)| t);
        if self.duration > 120000
            && t.saturating_add(1500) >= self.duration
            && self.last_real.max(aim).saturating_add(30000) < self.duration
        {
            return false;
        }
        if self.seek_to.is_some() && t.abs_diff(aim) < 8000 {
            self.last_real = t;
            self.seek_to = None
        } else if t.abs_diff(self.last_real) < 4000 || (self.last_real == 0 && t < 30000) {
            self.last_real = t
        }
        // Keep the requested position while the decoder still reports its old clock.
        if self
            .seek_to
            .is_none_or(|(_, at)| at.elapsed() >= Duration::from_secs(2))
        {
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
    fn toggle_wheel(&mut self) {
        self.draft = self.selected;
        self.wheel = !self.wheel;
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
        if let Some(pressed) = self.green {
            max = max.min(HOLD_GREEN.saturating_sub(pressed.elapsed()).as_millis() as i32 + 1);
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
        let display = self.caption_position();
        let changed = self.captions.changed(self.subtitle_ms, display);
        self.subtitle_ms = display;
        if self
            .green
            .is_some_and(|start| start.elapsed() >= HOLD_GREEN)
        {
            self.green = None;
            self.toggle_wheel();
            return true;
        }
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
        if !self.started {
            g.rect([0., 0., 1920., 1080.], 0., [0.025, 0.026, 0.045, 1.]);
            g.text(
                "Opening episode…",
                [120., 470., 1680., 92.],
                42,
                WHITE,
                true,
            );
            g.text("Back to cancel", [120., 565., 1680., 58.], 24, SUB, true);
            return;
        }
        if let Some(leave) = self.confirm {
            g.rect([0., 0., 1920., 1080.], 0., [0., 0., 0., 0.62]);
            g.rect([530., 315., 860., 450.], 34., [0.07, 0.075, 0.1, 0.98]);
            g.text(
                "Leave this episode?",
                [584., 361., 750., 78.],
                46,
                WHITE,
                false,
            );
            g.text(&self.title, [584., 455., 750., 55.], 29, SUB, false);
            g.text(
                &format!(
                    "{}  /  {}",
                    Self::clock_label(self.clock),
                    Self::clock_label(self.duration)
                ),
                [584., 526., 740., 50.],
                23,
                SUB,
                false,
            );
            for (i, label) in ["Stay", "Back to episodes"].iter().enumerate() {
                let on = leave == (i == 1);
                let q = [584. + i as f32 * 382., 620., 365., 86.];
                g.rect(q, 24., if on { WHITE } else { SOFT });
                g.text(label, q, 27, if on { INK } else { WHITE }, true)
            }
            return;
        }
        if !self.wheel {
            self.captions.draw(g, self.subtitle_ms, self.hidden);
        }
        if let Some(seconds) = self.countdown() {
            self.draw_next(g, seconds)
        }
        if self.hidden {
            return;
        }
        let panel = [85., 834., 1750., 186.];
        g.rect([85., 48., 1750., 98.], 24., [0.038, 0.043, 0.065, 0.94]);
        g.icon("media-back", [121., 76., 38., 38.], WHITE);
        g.text(&self.title, [185., 61., 1170., 66.], 32, WHITE, false);
        let auto = if self.auto_next {
            "Auto next   On"
        } else {
            "Auto next   Off"
        };
        g.text(auto, [1460., 61., 330., 66.], 25, SUB, true);
        g.rect(panel, 27., [0.038, 0.043, 0.065, 0.94]);
        let line = [130., 891., 1660., 9.];
        g.rect(line, 4., [1., 1., 1., 0.28]);
        if self.duration > 0 {
            let filled = 1660. * self.seek_base().min(self.duration) as f32 / self.duration as f32;
            g.rect([130., 891., filled, 9.], 4., [1., 0.16, 0.26, 1.]);
            g.rect([119. + filled, 884., 22., 22.], 11., WHITE);
        }
        if let Some(t) = self.hover.filter(|_| self.duration > 0) {
            let x = (130. + 1660. * t as f32 / self.duration as f32 - 85.).clamp(85., 1665.);
            let q = [x, 768., 170., 58.];
            g.rect(q, 16., [0., 0., 0., 0.9]);
            g.text(&Self::clock_label(t), q, 24, WHITE, true)
        }
        let label = format!(
            "{}   /   {}",
            Self::clock_label(self.seek_base()),
            Self::clock_label(self.duration)
        );
        g.text(&label, [130., 923., 460., 58.], 25, WHITE, false);
        for (i, (x, glyph, available)) in [
            (815., "media-previous", self.previous.is_some()),
            (
                916.,
                if self.playing {
                    "media-pause"
                } else {
                    "media-play"
                },
                true,
            ),
            (1017., "media-skip", self.next.is_some()),
            (1698., "media-gear", true),
        ]
        .into_iter()
        .enumerate()
        {
            let on = self.controls == Some(i);
            g.rect([x, 916., 84., 78.], 36., if on { WHITE } else { SOFT });
            g.icon(
                glyph,
                [x + 24., 936., 36., 36.],
                if on {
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
            g.text(&summary, [1140., 923., 524., 58.], 24, SUB, true);
        }
        if self.wheel {
            let source = self.sources.get(self.draft).unwrap_or(&Value::Null);
            let label = |field: &str| {
                if strv(&source[field]).is_empty() {
                    "Default"
                } else {
                    strv(&source[field])
                }
            };
            g.rect([1140., 152., 672., 660.], 28., [0.04, 0.048, 0.07, 0.98]);
            g.text(
                "Player settings",
                [1180., 164., 600., 54.],
                31,
                WHITE,
                false,
            );
            for (i, title) in [
                format!("Seek interval    {} s", self.seek_step / 1000),
                auto.into(),
                format!("Quality    {}", label("quality")),
                format!("Soundtrack    {}", label("language")),
                format!("Video server    {}", label("name")),
                format!("Subtitles    {}", self.captions.label()),
                format!("Subtitle size    {}%", self.captions.size),
                "Full player".into(),
                "Apply & return".into(),
            ]
            .iter()
            .enumerate()
            {
                let q = [1166., 230. + i as f32 * 64., 620., 58.];
                let on = i == self.option;
                g.rect(q, 18., if on { WHITE } else { SOFT });
                g.text(title, q, 28, if on { INK } else { WHITE }, true);
            }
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
        self.player.green = None;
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
            || self.wait.contains("list-tv")
        {
            self.aurora(route);
            return;
        }
        if self.player.active() {
            return;
        }
        let seq = self.player.seq + 1;
        let key = format!("stream-{seq}");
        let query = json!({"kind":"play","id":route["initialId"],"ep":route["episode"],"season":route["season"],"host":prefs["host"],"api":prefs["api"]!=false});
        let (previous, next) = adjacent(get(&self.data, "detail"), &route);
        let auto_next = prefs["auto"] != false;
        let selected = get(&self.data, "selection");
        let saved = list(&get(&self.data, "list-tv")["recent"])
            .iter()
            .find(|v| v["key"] == route["initialId"])
            .cloned()
            .unwrap_or(Value::Null);
        let same = saved["n"] == route["episode"] && saved["season"] == route["season"];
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
        let title = format!(
            "{}   ·   Episode {}",
            strv(&selected["title"]),
            route["episode"]
        );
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
            seq,
            saved,
            clock,
            duration,
            bar: strv(&catalog_prefs(&self.data, Tv)["bar"]).to_owned(),
            seek_step: 10000,
            checkpoint: clock,
            last_real: clock,
            last_save: Some(Instant::now()),
            ..Default::default()
        };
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
        self.start_source();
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
    fn full_player(&mut self) {
        let route = self.player.route.clone();
        self.transition_video(route, true);
    }
    fn transition_video(&mut self, route: Value, shared: bool) {
        self.stop_video();
        if !route.is_object() {
            return;
        }
        if !crate::ums::busy() && !self.wait.contains("list-tv") {
            if shared {
                self.aurora(route)
            } else {
                self.open_episode(route)
            }
        } else {
            self.player.transition = Some((Instant::now(), shared, route));
        }
    }
    fn record_video(&mut self) {
        let p = &self.player;
        if !p.started || p.clock < 1000 || (!self.writing_progress && p.clock == p.checkpoint) {
            return;
        }
        let saved = get(&self.data, "list-tv");
        let card = get(&self.data, "selection");
        let mut old = json!({});
        for field in ["n", "season", "time"] {
            if !p.saved[field].is_null() {
                old[field] = p.saved[field].clone()
            }
        }
        let mark = json!({"key":p.route["initialId"],"title":{"english":card["title"]},"cover":card["cover"],"banner":card["banner"],"format":card["format"],"season_year":card["year"],"season":p.route["season"],"n":p.route["episode"],"time":p.clock as f64/1000.,"durationSec":p.duration as f64/1000.});
        let body = json!({"revision":saved["revision"],"progress":mark,"previous":old});
        if self.writing_progress {
            self.final_position = Some(body);
            return;
        }
        if self.wait.contains("list-tv") {
            return;
        }
        self.request("list-tv", "/catalog-list/tv", Some(body));
        self.writing_progress = self.wait.contains("list-tv");
        self.player.last_save = Some(Instant::now());
    }
    pub(super) fn progress_reply(&mut self, result: Option<&Value>) {
        self.writing_progress = false;
        let Some(saved) = result.filter(|v| v["recent"].is_array()) else {
            self.final_position = None;
            return;
        };
        self.data.insert("list-tv".into(), saved.clone());
        let entry = |id: &Value| list(&saved["recent"]).iter().find(|v| v["key"] == *id);
        if let Some(card) = entry(&self.player.route["initialId"]) {
            self.player.saved = card.clone();
            self.player.checkpoint = (card["time"].as_f64().unwrap_or(0.) * 1000.).round() as u64;
        }
        if let Some(mut body) = self.final_position.take() {
            if let Some(card) = entry(&body["progress"]["key"]) {
                if ["time", "n", "season"]
                    .iter()
                    .all(|k| body["progress"][*k] == card[*k])
                {
                    return;
                }
                body["previous"] = json!({});
                for k in ["time", "n", "season"] {
                    if !card[k].is_null() {
                        body["previous"][k] = card[k].clone()
                    }
                }
                body["revision"] = saved["revision"].clone();
                self.request("list-tv", "/catalog-list/tv", Some(body));
                self.writing_progress = self.wait.contains("list-tv");
            }
        }
    }
    pub fn finish_video(&mut self) {
        if self.player.active() {
            self.stop_video()
        }
        let until = Instant::now() + Duration::from_millis(450);
        while self.writing_progress && Instant::now() < until {
            match self
                .svc
                .rx
                .recv_timeout(until.saturating_duration_since(Instant::now()))
            {
                Ok(Reply::Data(k, result)) if k == "list-tv" => {
                    self.wait.remove(&k);
                    self.progress_reply(result.as_ref().ok());
                }
                Err(_) => break,
                _ => {}
            }
        }
    }
    pub(super) fn stop_video(&mut self) {
        self.svc.cancel_stream();
        self.record_video();
        self.player = Player {
            seq: self.player.seq,
            ..Default::default()
        };
        self.hits.clear()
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
            if self.wait.contains("list-tv") || crate::ums::busy() {
                return false;
            }
            let (_, shared, route) = self.player.transition.take().unwrap();
            self.transition_video(route, shared);
            return true;
        }
        if !self.writing_progress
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
                        self.playback_failed();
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
                    if p.started && p.waiting.is_none() {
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
                        self.playback_failed()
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
    pub fn green(&mut self, down: bool) {
        if !self.video_front() {
            if down {
                self.press(Key::Green)
            }
            return;
        }
        let p = &mut self.player;
        if !p.started || p.confirm.is_some() {
            return;
        }
        if down {
            p.green = Some(Instant::now());
            self.pointer_rest = Some((Instant::now(), None))
        } else if let Some(at) = p.green.take() {
            if at.elapsed() >= HOLD_GREEN || p.wheel {
                p.toggle_wheel()
            } else if p.hidden {
                p.reveal()
            } else {
                p.hide()
            }
        }
    }
    fn switch_source(&mut self) {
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

    fn change_caption(&mut self, reverse: Option<bool>) {
        let p = &mut self.player;
        p.seq += 1;
        let key = format!("captions-{}", p.seq);
        self.svc.cancel_stream();
        let url = match reverse {
            Some(back) => p.captions.cycle(back, key.clone()),
            None => p.captions.toggle(key.clone()),
        };
        if let Some(url) = url {
            self.request(&key, &url, None);
            if !self.wait.contains(&key) {
                self.player.captions.receive(&key, None);
            }
        }
    }
    // SDL reports Yellow and Blue as Settings and Full outside the player.
    pub fn remote_color(&mut self, key: Key) {
        if !self.video_front() {
            self.press(key);
            return;
        }
        let p = &mut self.player;
        if !p.started || p.wheel || p.confirm.is_some() {
            return;
        }
        if matches!(key, Key::Full) {
            self.change_caption(None);
            return;
        }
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
        let wanted = if language(current) == 1 { 2 } else { 1 };
        if let Some((index, _)) = p
            .sources
            .iter()
            .enumerate()
            .filter(|(_, v)| language(v) == wanted)
            .min_by_key(|(_, v)| {
                (
                    v["quality"] != current["quality"],
                    v["name"] != current["name"],
                )
            })
        {
            p.draft = index;
            self.switch_source();
        }
    }
    pub(super) fn video_key(&mut self, key: Key) {
        let p = &mut self.player;
        if !p.started {
            if matches!(key, Key::Back) {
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
        if p.wheel {
            match key {
                Key::Up => p.option = p.option.saturating_sub(1),
                Key::Down => p.option = (p.option + 1).min(8),
                Key::Ok if p.option == 1 => {
                    p.auto_next = !p.auto_next;
                    self.adjust_catalog("auto", 1)
                }
                Key::Ok | Key::Left | Key::Right if (2..=4).contains(&p.option) => p.choose_source(
                    ["quality", "language", "name"][p.option - 2],
                    matches!(key, Key::Left),
                ),
                Key::Ok | Key::Left | Key::Right if p.option == 5 => {
                    self.change_caption(Some(matches!(key, Key::Left)));
                }
                Key::Ok | Key::Left | Key::Right if p.option == 6 => {
                    self.adjust_catalog("size", if matches!(key, Key::Left) { -1 } else { 1 });
                    self.player.captions.size = catalog_prefs(&self.data, Tv)["size"]
                        .as_u64()
                        .unwrap_or(50)
                        .clamp(50, 200);
                }
                Key::Ok if p.option == 7 => self.full_player(),
                Key::Ok if p.option == 8 && p.draft != p.selected => {
                    self.switch_source();
                }
                Key::Ok if p.option == 0 => {
                    p.seek_step = match p.seek_step {
                        10000 => 30000,
                        30000 => 5000,
                        _ => 10000,
                    }
                }
                Key::Ok | Key::Back | Key::Green | Key::Quick | Key::Settings => p.toggle_wheel(),
                _ => {}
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
            Key::Back => {
                p.confirm = Some(false);
                p.green = None;
                p.resume_after = p.playing;
                p.reveal();
                p.send(Control::Pause);
                p.waiting = None
            }
            Key::Green => {
                if p.hidden {
                    p.reveal()
                } else {
                    p.hide()
                }
                self.pointer_rest = Some((Instant::now(), None))
            }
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
        if p.confirm.is_some() {
            if (620.0..706.0).contains(&y) && (584.0..1331.0).contains(&x) {
                p.confirm = Some(x >= 966.);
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
            if (1166.0..1786.0).contains(&x) && (230.0..806.0).contains(&y) {
                p.option = ((y - 230.) / 64.) as usize;
                if click {
                    self.video_key(Key::Ok)
                }
            } else if click {
                p.toggle_wheel()
            }
        } else {
            p.hover = None;
            p.controls = None;
            if !p.started {
                return false;
            }
            p.reveal();
            if (130.0..=1790.0).contains(&x) && (852.0..=913.0).contains(&y) && p.duration > 0 {
                let at = ((x - 130.) / 1660. * p.duration as f32) as u64;
                p.hover = Some(at);
                p.controls = None;
                if click {
                    p.seek(at)
                }
            } else if (916.0..=994.0).contains(&y) {
                p.controls = [815., 916., 1017., 1698.]
                    .iter()
                    .position(|left| x >= *left && x <= *left + 84.);
                if click && p.controls.is_some() {
                    self.video_key(Key::Ok)
                }
            } else if click && (48.0..146.0).contains(&y) && (85.0..184.0).contains(&x) {
                self.stop_video()
            } else if click && (48.0..146.0).contains(&y) && (1460.0..1790.0).contains(&x) {
                p.auto_next = !p.auto_next;
                self.adjust_catalog("auto", 1)
            } else if click {
                p.controls = None;
                self.video_key(Key::Ok)
            }
        }
        true
    }
}

#[cfg(feature = "diagnostics")]
pub(super) fn check_controls(s: &mut Shell, g: &mut Gpu) {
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
    s.green(true);
    assert!(s.player.green.is_none());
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
    assert_eq!(s.player.last_real, 93000);
    s.player.clock = 93000;
    s.player.draw(g);
    s.press(Key::Down);
    s.press(Key::Right);
    assert_eq!(s.player.controls, Some(2));
    s.green(true);
    s.green(false);
    assert!(s.player.hidden && s.player.controls.is_none());
    assert!(!s.pointer_awake(700., 890., false));
    assert!(!s.video_pointer(700., 890., false));
    assert!(s.player.hidden);
    for open in [true, false] {
        s.green(true);
        *s.player.green.as_mut().unwrap() -= HOLD_GREEN;
        assert!(s.player.tick());
        s.green(false);
        assert_eq!(s.player.wheel, open);
        s.player.draw(g);
    }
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
    for _ in 0..6 {
        s.press(Key::Down);
    }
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
    s.player.sources[0]["language"] = json!("ja");
    s.remote_color(Key::Full);
    assert!(s.player.started && s.player.captions.label() == "Unavailable");
    s.remote_color(Key::Settings);
    assert!(s.player.switching.is_some() && !s.player.start_paused);
    assert_eq!(s.player.selected, 0);
    s.press(Key::Back);
    s.player = original;
    println!("WebVTT, SubRip, overlap, caption cancellation, Blue and Yellow shortcuts OK");
    s.press(Key::Quick);
    assert_eq!(s.menus.last().unwrap().kind, Quick);
    assert!(!s.video_front());
    s.green(true);
    assert!(s.player.green.is_none());
    s.green(false);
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
