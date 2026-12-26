//! A separate short-lived process for shortcuts over another application.
//! No Home listener or home background is permitted in this process.
use super::*;
/// Stands for a remembered picture of what is in front, until the new one is there.
pub(super) const KEPT: &str = "kept";
pub(super) const AHEAD: &str = "/glass-shot.jpg?panel=ahead-";
#[derive(Default)]
pub(super) struct Window {
    pub session: String,
    version: u64,
    pub exit: bool,
    shown: bool,
    needs_poll: bool,
    pub writes: HashSet<String>,
    draining: Option<Instant>,
    /// Stays running out of sight between two buttons.
    pub resident: bool,
    /// Since when the backend has not answered the hidden panel, and when to ask again.
    lost: Option<Instant>,
    retry: Option<Instant>,
    /// The panels whose data is read once they stand.
    later: Vec<(Panel, Instant)>,
    /// The window coming back: since when, its last picture, and how many followed each other in time.
    arriving: Option<(Instant, Instant, u8)>,
    standing: bool,
    /// The picture of this session, what is in front, and Home's wallpaper.
    shot: String,
    pub(super) front: String,
    home: String,
    asked: bool,
    /// The picture of the screen that is kept for this app: which session it is from.
    seen: String,
    /// The pictures themselves, small: one for each place, so the glass is there from the first frame on.
    kept: HashMap<String, crate::decode::Pixels>,
    /// Over which apps and inputs the TV gives no picture of the screen: there the glass has Home's wallpaper, so it never goes away.
    blind: HashSet<String>,
}
/// Whether Home's wallpaper lies behind the settings over this app or input.
pub(super) fn home_glass(cfg: &Value, front: &str) -> bool {
    let input = front.starts_with("com.webos.app.hdmi");
    cfg["screenGlass"] != "0" && match strv(&cfg["settingsGlass"]) {
        "everywhere" => true,
        "apps" => !input,
        "hdmi" => input,
        _ => false,
    }
}
impl Shell {
    pub(super) fn panel_on_wallpaper(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| !p.home.is_empty() && self.wall == p.home && self.loaded == p.home)
    }
    /// Which picture lies under the glass now: the settings can have Home's wallpaper, everything else the screen.
    pub(super) fn panel_wall(&mut self, g: &mut Gpu) -> Result<(), String> {
        let Some(p) = self.panel.as_ref().filter(|p| p.shown && !p.exit) else { return Ok(()) };
        let settings = self.menus.iter().any(|m| matches!(m.kind, Launcher | Television));
        let home = settings && home_glass(get(&self.data, "settings"), &p.front) || !p.shot.is_empty() && p.blind.contains(&p.front);
        if home && p.home.is_empty() && !p.asked {
            self.panel.as_mut().unwrap().asked = true;
            self.request("panel-wall", "/wallpaper", None);
            return Ok(());
        }
        // Without a wallpaper the picture of the screen has to do.
        let home = home && !p.home.is_empty();
        let want = if home { p.home.clone() } else { p.shot.clone() };
        if want == self.wall {
            return Ok(());
        }
        self.wall = want;
        let picture = p.kept.get(if home { "home" } else { &p.front }).cloned();
        self.glass_at = None;
        match picture {
            // The one of this session is the screen as it was when the panel opened; an older one only stands in for it.
            Some(px) => {
                g.picture = px.brightness();
                self.loaded = if home || p.seen == self.wall { self.wall.clone() } else { KEPT.into() };
                g.upload(self.wall.clone(), px, true)?
            }
            None => self.loaded.clear(),
        }
        Ok(())
    }
    /// The picture of an input that the service took before any button was pressed.
    fn load_ahead(&self, front: &str) {
        self.svc.image(&format!("{AHEAD}{front}"), 480, 270);
    }
    pub(super) fn ahead(&mut self, g: &mut Gpu, front: &str, px: Option<crate::decode::Pixels>) -> Result<(), String> {
        let (Some(px), Some(p)) = (px.filter(|p| !p.dark()), self.panel.as_mut()) else { return Ok(()) };
        // The panel stands over it already, without a picture yet: this one until the new one is there.
        if p.shown && p.front == front && self.loaded.is_empty() && !self.wall.is_empty() && self.wall == p.shot {
            self.loaded = KEPT.into();
            self.glass_at = None;
            g.picture = px.brightness();
            g.upload(self.wall.clone(), px.clone(), true)?
        }
        if !p.shown || !p.kept.contains_key(front) {
            p.kept.insert(front.to_owned(), px);
            p.blind.remove(front);
        }
        Ok(())
    }
    /// The picture of the screen did not come, or it is black (a protected film, a device that sleeps). One of before goes on standing in for
    /// it, and without one Home's wallpaper does.
    pub(super) fn no_picture(&mut self, url: &str) {
        let Some(p) = self.panel.as_mut().filter(|p| p.shown && p.shot == url) else { return };
        // An input keeps the one of before. An app's was of its own pages, and now a film is there.
        if p.front.starts_with("com.webos.app.hdmi") && p.kept.contains_key(&p.front) {
            return;
        }
        p.kept.remove(&p.front);
        if p.blind.insert(p.front.clone()) {
            self.drain_replies = true
        }
    }
    /// Over a place without a picture there is one now: it takes the wallpaper's place.
    pub(super) fn sees_again(&mut self, g: &mut Gpu, url: &str, px: &crate::decode::Pixels) -> Result<bool, String> {
        let Some(p) = self.panel.as_mut().filter(|p| p.shown && p.shot == url && self.wall != url) else { return Ok(false) };
        if !p.blind.remove(&p.front) {
            return Ok(false);
        }
        p.kept.insert(p.front.clone(), px.clone());
        p.seen = url.to_owned();
        let from = (!self.loaded.is_empty()).then_some(g.picture);
        self.panel_wall(g)?;
        if let Some(from) = from.filter(|_| self.wall == url) {
            g.cross_wall(from)
        }
        Ok(true)
    }
    /// A picture for under the glass arrived.
    pub(super) fn keep_picture(&mut self, px: &crate::decode::Pixels) {
        let Some(p) = &mut self.panel else { return };
        let key = if self.wall == p.home { "home" } else { &p.front };
        if key != "home" {
            p.seen = self.wall.clone()
        }
        if key != "home" && !p.kept.contains_key(key) && p.kept.len() > 6 {
            p.kept.retain(|k, _| k == "home")
        }
        p.kept.insert(key.to_owned(), px.clone());
    }
    pub(super) fn panel_home(&mut self, url: &str) {
        if let Some(p) = self.panel.as_mut().filter(|p| p.home != url) {
            p.home = url.to_owned();
            p.kept.remove("home");
        }
    }
    pub fn panel_mode(&self) -> bool {
        self.panel.is_some()
    }
    pub(super) fn panel_locked(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| {
            p.exit || self.menus.is_empty() || self.closing || self.wait.contains("launch")
        })
    }
    pub fn keep_panel(&mut self, resident: bool) {
        if let Some(p) = &mut self.panel {
            p.resident = resident
        }
    }
    /// Waiting out of sight for a button.
    /// The window is coming back: keep drawing until the entrance has begun.
    pub fn panel_arriving(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.resident && p.shown && !p.standing)
    }
    pub fn panel_stays(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.resident)
    }
    pub fn panel_parked(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.resident && !p.shown && !p.exit)
    }
    /// An input or app was chosen and is being opened.
    pub fn panel_launching(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.resident && p.shown && !p.exit) && self.wait.contains("launch")
    }
    /// The window lost the screen: end this session at once.
    pub fn drop_panel(&mut self) {
        if let Some(p) = self.panel.as_mut().filter(|p| p.shown) {
            p.exit = true
        }
    }
    /// Back out of sight: the next button starts from a clean panel with the data already read.
    pub fn park(&mut self, g: &mut Gpu) -> Result<(), String> {
        let (home, kept, blind) = self.panel.take().map(|p| (p.home, p.kept, p.blind)).unwrap_or_default();
        self.panel = Some(Window { resident: true, home, kept, blind, ..Window::default() });
        self.cancel_press();
        self.drop_magic();
        self.menus.clear();
        self.context_menu = None;
        self.notice = None;
        self.closing = false;
        self.slide = 0.;
        // An input can be pulled out before the next time: a tab that shows and goes again would be worse than one that comes.
        self.data.remove("inputs");
        if self.wait.remove("launch") {
            // Its answer may still come, and must not end the panel that is open by then.
            self.writes.remove("launch");
            self.outdated.insert("launch".into());
        }
        self.glass_at = None;
        if !self.wall.is_empty() {
            self.wall.clear();
            self.loaded.clear();
            g.clear_wall()?
        }
        self.ask_idle();
        Ok(())
    }
    fn ask_idle(&mut self) {
        self.request("panel-idle", "/scarlet/panel?resident=1", None)
    }
    /// The backend's answer to a hidden panel: a button, a change of settings, or nothing yet.
    pub(super) fn idle_event(&mut self, result: Result<Value, String>) {
        if !self.panel_parked() {
            return;
        }
        let state = self.panel.as_mut().unwrap();
        let Ok(event) = result else {
            // The backend restarts after an update: keep asking for a while.
            let since = *state.lost.get_or_insert_with(Instant::now);
            state.retry = Some(Instant::now() + Duration::from_secs(1));
            state.exit = since.elapsed() > Duration::from_secs(60);
            state.resident &= !state.exit;
            return;
        };
        state.lost = None;
        match strv(&event["key"]) {
            "wait" => self.ask_idle(),
            "refresh" => {
                self.read_panel();
                self.ask_idle()
            }
            "ahead" => {
                // One taken hours ago is only for an input this panel has no picture of; an older service always took it just now.
                let front = strv(&event["front"]);
                if event["fresh"] != false || !state.kept.contains_key(front) {
                    self.load_ahead(front)
                }
                self.ask_idle()
            }
            "exit" => {
                state.exit = true;
                state.resident = false
            }
            _ => {
                if let Some(known) = event["data"].as_object() {
                    self.data.extend(known.iter().map(|(k, v)| (k.clone(), v.clone())));
                    crate::model::dress(&mut self.data)
                }
                self.panel_event(&event)
            }
        }
    }
    pub(super) fn read_later(&mut self, kind: Panel) -> bool {
        let Some(p) = self.panel.as_mut().filter(|p| p.resident) else { return false };
        // A page opened inside the panel has nothing to read here and must not take Quick Settings' place.
        if !matches!(kind, Quick | Hdmi | Inputs | ManageInputs | Recent | Television) {
            return true;
        }
        // The entrance takes 0.16 s. Each read costs the TV a process, and those took its frames.
        p.later.retain(|l| l.0 != kind);
        p.later.push((kind, Instant::now() + Duration::from_millis(if matches!(kind, Television) { 450 } else { 300 })));
        true
    }
    pub(super) fn panel_tick(&mut self) {
        let now = Instant::now();
        let Some(p) = self.panel.as_mut() else { return };
        let ask = p.retry.take_if(|t| *t <= now).is_some();
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut p.later).into_iter().partition(|l| l.1 <= now);
        p.later = later;
        if ask {
            self.ask_idle()
        }
        for (kind, _) in due {
            if self.menus.iter().any(|m| m.kind == kind) {
                if kind == Television {
                    self.ask_for(kind)
                }
                self.read_for(kind)
            }
        }
    }
    fn read_panel(&mut self) {
        for (k, u) in [
            ("settings", "/settings"),
            ("apps", "/apps?home=1"),
            ("config", "/config"),
            ("inputs", "/inputs"),
            ("picture", "/picture"),
            ("status", "/status"),
            ("panel-wall", "/wallpaper"),
        ] {
            self.request(k, u, None)
        }
    }
    pub fn panel_finished(&mut self) -> bool {
        let Some(p) = self.panel.as_mut() else {
            return false;
        };
        if !(p.exit
            || (p.shown && self.menus.is_empty())
            || (!p.shown && !p.resident && self.start.elapsed() > Duration::from_secs(4)))
        {
            return false;
        }
        p.exit = true;
        if p.draining.is_none() && !p.session.is_empty() {
            p.draining = Some(Instant::now());
            let url = format!("/scarlet/panel/close?session={}", p.session);
            self.request("panel-close", &url, Some(json!({})));
        }
        let p = self.panel.as_mut().unwrap();
        if self.volume_due.is_some() {
            self.volume_due = Some(Instant::now())
        }
        // The word that this session is over needs no answer where the process stays.
        let pending = p.writes.iter().any(|k| !p.resident || k != "panel-close")
            || !self.tv_late.is_empty()
            || !self.tv_waiting.is_empty()
            || self.queued_picture.is_some()
            || self.queued_settings.is_some()
            || !self.next_features.is_empty()
            || self.volume_due.is_some();
        !pending || p.draining.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(2)
    }
    /// Its session is over, while changes may still be on their way.
    pub fn panel_leaving(&self) -> bool {
        self.panel.as_ref().is_some_and(|p| p.resident && p.exit)
    }
    pub(super) fn open_panel(&mut self) {
        self.panel = Some(Window::default());
        self.data.insert("as-panel".into(), Value::Bool(true));
        self.intro = intro::Intro::Done;
        self.request("panel-idle", "/scarlet/panel?resident=1", None);
        self.read_panel()
    }
    pub(super) fn panel_event(&mut self, event: &Value) {
        let Some(state) = self.panel.as_mut() else {
            return;
        };
        if state.exit {
            return;
        }
        let key = strv(&event["key"]);
        let target = match key {
            "quick" => Some(Quick),
            "inputs" => Some(Inputs),
            "recents" => Some(Recent),
            "tvsettings" => Some(Television),
            "wait" | "back" | "settings" | "bug" if state.shown => None,
            _ => {
                state.exit = true;
                return;
            }
        };
        if let Some(target) = target {
            let session = strv(&event["session"]);
            let version = event["version"].as_u64().unwrap_or_default();
            if session.is_empty()
                || session.len() > 64
                || !session.bytes().all(|c| c.is_ascii_digit() || c == b'-')
                || (state.shown && session != state.session)
                || version <= state.version
            {
                state.exit = true;
                return;
            }
            state.session = session.to_owned();
            state.version = version;
            state.shown = true;
            state.front = strv(&event["front"]).to_owned();
            // What was known of the picture belongs to what was in front the last time.
            let front = state.front.clone();
            if !front.is_empty() && get(&self.data, "signal")["app"] != front.as_str() {
                self.data.remove("signal");
                if let Some(i) = self.data.get_mut("inputs").filter(|i| i.is_object()) {
                    i["current"] = json!(if PORTS.contains(&front.as_str()) { &front } else { "" })
                }
            }
            let Some(state) = self.panel.as_mut() else { return };
            if event["glass"] == true {
                state.shot = format!("/glass-shot.jpg?panel={session}")
            }
            // A panel that has just started remembers nothing.
            let new = (event["glass"] == true && state.front.starts_with("com.webos.app.hdmi") && !state.kept.contains_key(&state.front)).then(|| state.front.clone());
            self.cancel_press();
            self.menus.clear();
            self.context_menu = None;
            self.closing = false;
            self.slide = 0.;
            // The first picture already has the right time, and the drawer is drawn once.
            self.update_clock(true);
            self.show(target);
        // A button opened it: the pointer of before lies anywhere, unseen.
        self.settle_pointer();
            if let Some(front) = new {
                self.load_ahead(&front)
            }
            // The wallpaper stands there from the first picture on. The screen is asked all the same: a film may be over by now.
            if let Some(shot) = self.panel.as_ref().filter(|p| !p.shot.is_empty() && p.blind.contains(&p.front)).map(|p| p.shot.clone()) {
                self.svc.image(&shot, 480, 270);
            }
        }
        if key == "settings" && event["settings"].is_object() {
            // The menu brightness changed: the open panel follows at once.
            self.put_settings(event["settings"].clone());
            self.refresh_drawer();
            self.hdmi_again()
        }
        if key == "back" {
            self.press(Key::Back);
        }
        if key == "bug" {
            self.tell_bug()
        }
        self.panel.as_mut().unwrap().needs_poll = true;
    }
    /// The first frame of a panel or page uploads its text and pictures and can take 30 to 80 ms: its entrance starts after it.
    fn start_entrances(&mut self) {
        let now = Instant::now();
        for m in &mut self.menus {
            if !std::mem::replace(&mut m.shown, true) {
                m.opened = now
            }
        }
        if let Some(m) = &mut self.context_menu {
            if !std::mem::replace(&mut m.shown, true) {
                m.opened = now
            }
        }
        if !std::mem::replace(&mut self.page_shown, true) {
            self.page_at = now
        }
    }
    pub fn panel_swapped(&mut self) {
        // Bringing a hidden window back costs the compositor one or two pictures of 30 to 50 ms. The entrance waits for two in
        // time, at most 0.1 s, so none of it is lost.
        let now = Instant::now();
        if let Some(p) = self.panel.as_mut().filter(|p| p.resident && !p.standing) {
            let (since, last, steady) = p.arriving.unwrap_or((now, now, 0));
            let gap = (now - last).as_secs_f32();
            let steady = if (0.012..0.022).contains(&gap) { steady + 1 } else { 0 };
            p.arriving = Some((since, now, steady));
            p.standing = steady >= 2 || now - since > Duration::from_millis(100);
            for m in self.menus.iter_mut().filter(|m| !m.shown) {
                m.opened = now
            }
        }
        if !self.panel_arriving() {
            self.start_entrances()
        }
        let Some(state) = self.panel.as_mut() else {
            return;
        };
        if state.exit || !std::mem::take(&mut state.needs_poll) {
            return;
        }
        let url = format!(
            "/scarlet/panel?session={}&version={}",
            state.session, state.version
        );
        self.request("panel", &url, None);
        if !self.wait.contains("panel") {
            self.panel.as_mut().unwrap().exit = true
        }
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn check(g: &mut Gpu, d: &Data) {
    let (svc, jobs, tx) = Service::isolated();
    let mut shell = Shell::with_data(svc, d.clone());
    shell.open_panel();
    shell.keep_panel(true);
    assert_eq!(jobs.try_recv().unwrap().url, "/scarlet/panel?resident=1");
    assert!(shell.panel_parked());
    assert!(shell.panel_mode() && !shell.panel_finished());
    for (version, key, panel) in [
        (1, "quick", Quick),
        (2, "inputs", Inputs),
        (3, "tvsettings", Television),
        (4, "recents", Recent),
    ] {
        // The first button wakes the hidden panel, the next ones change the panel on screen.
        let ask = if version == 1 { "panel-idle" } else { "panel" };
        tx.send(Reply::Data(
            ask.into(),
            Ok(json!({"key":key,"session":"12-3","version":version,"glass":false})),
        ))
        .unwrap();
        shell.update(g).unwrap();
        assert!(!shell.clock.time.is_empty(), "the first picture has the time");
        assert!(!shell.wait.contains("panel"));
        for _ in 0..28 {
            shell.frame(g, 0.016);
            g.flush();
            shell.panel_swapped();
        }
        assert_eq!(shell.menus.len(), 1);
        assert_eq!(shell.menus[0].kind, panel);
        if panel == Television {
            // The page stands before the TV is asked for its settings.
            assert!(!jobs.try_iter().any(|j| j.url == "/tv-settings"));
            std::thread::sleep(Duration::from_millis(480));
            shell.update(g).unwrap();
            assert!(jobs.try_iter().any(|j| j.url == "/tv-settings"));
            continue;
        }
        assert!(shell.wall.is_empty());
        if panel == Quick {
            assert_eq!(crate::offscreen::private_pixel(2, 54), [0; 4]);
            assert!(crate::offscreen::drawer_pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 180));
            shell.wall = "/glass-shot.jpg?panel=12-3".to_owned();
            shell.loaded = shell.wall.clone();
            shell.panel.as_mut().unwrap().shot = shell.wall.clone();
            g.upload(
                shell.wall.clone(),
                crate::decode::Pixels {
                    w: 8,
                    h: 8,
                    rgba: [70, 97, 110, 255].repeat(64),
                },
                true,
            )
            .unwrap();
            // As clear as the glass on Home, but never so clear that a bright picture takes the text away; off is graphite.
            let mut before = 2.;
            for (glass, clear) in [("30", "0"), ("30", "50"), ("30", "100"), ("0", "0")] {
                let cfg = shell.data.get_mut("settings").unwrap();
                (cfg["screenGlass"], cfg["glassClear"]) = (json!(glass), json!(clear));
                shell.glass_at = None;
                g.drawer_valid = false;
                shell.frame(g, 0.016);
                g.flush();
                if glass == "0" {
                    assert_eq!(g.shade, 1.);
                } else {
                    assert!((0.42..0.7).contains(&g.shade) && g.shade <= before, "{clear}: {}", g.shade);
                    before = g.shade
                }
                assert_eq!(crate::offscreen::private_pixel(2, 54), [0; 4]);
            }
            // A picture that arrives under the open panel comes in, a black one is left out.
            shell.data.get_mut("settings").unwrap()["screenGlass"] = json!("30");
            shell.data.get_mut("settings").unwrap()["glassClear"] = json!("0");
            let shot = |v: u8| crate::decode::Pixels { w: 8, h: 8, rgba: [v, v, v, 255].repeat(64) };
            shell.loaded.clear();
            tx.send(Reply::Image(shell.wall.clone(), Some(shot(1)))).unwrap();
            shell.update(g).unwrap();
            assert!(shell.loaded.is_empty());
            tx.send(Reply::Image(shell.wall.clone(), Some(shot(90)))).unwrap();
            shell.update(g).unwrap();
            assert!(shell.frame(g, 0.016) && g.shade > 0.42 && g.shade < 1.);
            let coming = g.shade;
            shell.glass_at = Some(Instant::now() - Duration::from_secs(1));
            shell.frame(g, 0.016);
            assert!(g.shade < coming);
            shell.panel.as_mut().unwrap().shot.clear();
            shell.wall.clear();
            shell.loaded.clear();
            g.clear_wall().unwrap();
        }
        let mut polled = false;
        for j in jobs.try_iter() {
            assert!(!matches!(
                j.key.as_str(),
                "home" | "wallpaper" | "keys" | "launch"
            ));
            if j.key == "panel" {
                assert_eq!(
                    j.url,
                    format!("/scarlet/panel?session=12-3&version={version}")
                );
                polled = true;
            }
        }
        assert!(polled);
        if panel == Inputs {
            let at = shell.menus[0]
                .current()
                .items
                .iter()
                .position(|t| matches!(t.action, Launch(_)))
                .unwrap();
            shell.menus[0].groups[0].at = at;
            shell.press(Key::Ok);
            let launch = jobs.try_recv().unwrap();
            assert_eq!(launch.key, "launch");
            assert!(!shell.panel_finished());
            shell.press(Key::Ok);
            assert!(jobs.try_recv().is_err());
            tx.send(Reply::Data("launch".into(), Err("Unavailable".into())))
                .unwrap();
            shell.update(g).unwrap();
            assert_eq!(shell.menus[0].kind, Inputs);
            assert_eq!(shell.menus[0].current().at, at);
            assert!(!shell.panel_finished());
        }
    }
    shell.show(Inputs);
    tx.send(Reply::Data("panel".into(), Ok(json!({"key":"back"}))))
        .unwrap();
    shell.update(g).unwrap();
    assert_eq!(shell.menus.len(), 1);
    assert_eq!(shell.menus[0].kind, Recent);
    for _ in jobs.try_iter() {}
    shell.press(Key::Back);
    shell.press(Key::Down);
    shell.begin_ok(false);
    assert!(shell.closing && shell.held.is_none());
    shell.request("cmd", "/cmd/test", Some(json!({})));
    assert_eq!(jobs.try_recv().unwrap().key, "cmd");
    for _ in 0..90 {
        shell.frame(g, 0.016);
        g.flush();
    }
    assert!(!shell.panel_finished());
    let close = jobs.try_recv().unwrap();
    assert_eq!(close.key, "panel-close");
    tx.send(Reply::Data(close.key, Ok(json!({"retired":true}))))
        .unwrap();
    shell.update(g).unwrap();
    assert!(!shell.panel_finished());
    tx.send(Reply::Data("cmd".into(), Ok(json!({})))).unwrap();
    shell.update(g).unwrap();
    assert!(shell.panel_finished());
    shell.go(Apps);
    let launch = jobs.try_recv().unwrap();
    assert_eq!(launch.url, "/launch");
    assert_eq!(launch.body.unwrap()["id"], "menu:apps");
    // Out of sight, then the next button in a new session; late answers of the old one change nothing.
    shell.wait.remove("panel");
    shell.park(g).unwrap();
    assert!(shell.panel_parked() && !shell.panel_finished());
    assert!(jobs.try_iter().any(|j| j.url == "/scarlet/panel?resident=1"));
    tx.send(Reply::Data("panel".into(), Ok(json!({"key":"exit"})))).unwrap();
    tx.send(Reply::Data("panel-idle".into(), Err("Unavailable".into()))).unwrap();
    shell.update(g).unwrap();
    assert!(shell.panel_parked() && shell.panel.as_ref().unwrap().retry.is_some());
    tx.send(Reply::Data("panel-idle".into(), Ok(json!({"key":"inputs","session":"12-4","version":1}))))
        .unwrap();
    shell.update(g).unwrap();
    assert!(!shell.panel_parked() && shell.menus[0].kind == Inputs);
    println!("Transparent native panel, Quick, Inputs, Recents and Back without Home OK");
}

/// The glass over an input: there from the first picture on once the input was seen, and Home's wallpaper behind the settings.
#[cfg(feature = "diagnostics")]
pub(super) fn check_glass(g: &mut Gpu, d: &Data) {
    let picture = |v: u8| crate::decode::Pixels { w: 8, h: 8, rgba: [v, v, v / 2, 255].repeat(64) };
    let mut p = picture(30);
    p.expose();
    assert!(p.rgba[0] > 150 && p.rgba[2] < p.rgba[0], "HDR comes out dark and gets its light back");
    let mut p = picture(180);
    p.expose();
    assert_eq!(p.rgba[0], 180);
    let mut p = picture(1);
    p.expose();
    assert!(p.dark(), "a black picture stays black");
    let (svc, jobs, tx) = Service::isolated();
    let mut s = Shell::with_data(svc, d.clone());
    s.data.insert("settings".into(), json!({"overallTheme":"glass","screenGlass":"30"}));
    s.open_panel();
    s.keep_panel(true);
    let open = |s: &mut Shell, g: &mut Gpu, key: &str, n: u32, front: &str| {
        s.idle_event(Ok(json!({"key":key,"session":format!("20-{n}"),"version":1,"glass":true,"front":front})));
        s.update(g).unwrap();
        s.frame(g, 0.016);
    };
    let hdmi = "com.webos.app.hdmi3";
    open(&mut s, g, "quick", 1, hdmi);
    assert!(s.loaded.is_empty(), "never seen: graphite until its picture is there");
    tx.send(Reply::Image(s.wall.clone(), Some(picture(120)))).unwrap();
    s.update(g).unwrap();
    assert_eq!(s.loaded, s.wall);
    s.park(g).unwrap();
    open(&mut s, g, "quick", 2, hdmi);
    assert!(s.loaded == KEPT && s.glass_at.is_none() && g.shade < 1., "glass from the first picture on");
    tx.send(Reply::Image(s.wall.clone(), Some(picture(90)))).unwrap();
    s.update(g).unwrap();
    assert!(s.loaded == s.wall && s.glass_at.is_none());
    s.park(g).unwrap();
    open(&mut s, g, "quick", 3, "youtube.leanback.v4");
    assert!(s.loaded.is_empty(), "another app has a picture of its own");
    s.park(g).unwrap();
    // A picture taken ahead: the very first panel has its glass at once, and one that has just started asks for it.
    s.idle_event(Ok(json!({"key":"ahead","front":"com.webos.app.hdmi2"})));
    tx.send(Reply::Image(format!("{AHEAD}com.webos.app.hdmi2"), Some(picture(120)))).unwrap();
    s.update(g).unwrap();
    open(&mut s, g, "quick", 4, "com.webos.app.hdmi2");
    assert!(s.loaded == KEPT && g.shade < 1., "never opened over it, and glass from the first picture on");
    s.park(g).unwrap();
    open(&mut s, g, "quick", 5, "com.webos.app.hdmi1");
    assert!(s.loaded.is_empty());
    tx.send(Reply::Image(format!("{AHEAD}com.webos.app.hdmi1"), Some(picture(120)))).unwrap();
    s.update(g).unwrap();
    assert!(s.loaded == KEPT);
    s.park(g).unwrap();
    // Over a place that gives no picture the glass has Home's wallpaper; from the second time on at once, until there is a picture again.
    let url = "/wallpaper.jpg?id=2026-12-25";
    let film = "amazon";
    s.panel_home(url);
    for (n, none) in [(6, true), (7, false)] {
        open(&mut s, g, "quick", n, film);
        if none {
            assert!(s.loaded.is_empty());
            tx.send(Reply::Image(s.wall.clone(), None)).unwrap();
            s.update(g).unwrap();
            s.update(g).unwrap();
            assert_eq!(s.wall, url, "no picture of the screen: the wallpaper");
            tx.send(Reply::Image(url.into(), Some(picture(100)))).unwrap();
            s.update(g).unwrap();
        } else {
            assert!(s.wall == url && s.loaded == url, "from the first picture on");
            let shot = s.panel.as_ref().unwrap().shot.clone();
            tx.send(Reply::Image(shot.clone(), Some(picture(120)))).unwrap();
            s.update(g).unwrap();
            assert!(s.wall == shot && s.loaded == shot, "the film is over: its picture takes the place")
        }
        s.frame(g, 0.016);
        assert!(!s.loaded.is_empty() && g.shade < 1.);
        s.park(g).unwrap()
    }
    // An app's own pages first, and then a film in it: not those pages under the glass, but the wallpaper.
    s.panel.as_mut().unwrap().kept.insert("netflix".into(), picture(120));
    open(&mut s, g, "quick", 8, "netflix");
    assert_eq!(s.loaded, KEPT);
    tx.send(Reply::Image(s.wall.clone(), None)).unwrap();
    s.update(g).unwrap();
    s.update(g).unwrap();
    assert_eq!(s.wall, url);
    s.park(g).unwrap();
    s.panel.as_mut().unwrap().blind.clear();
    s.panel_home("");
    // Home's wallpaper behind the settings, where the viewer wants it.
    let url = "/wallpaper.jpg?id=2026-12-25";
    for (n, (v, front, home)) in [("", hdmi, false), ("everywhere", hdmi, true), ("apps", hdmi, false), ("hdmi", hdmi, true), ("apps", "netflix", true), ("hdmi", "netflix", false)].into_iter().enumerate() {
        s.data.get_mut("settings").unwrap()["settingsGlass"] = json!(v);
        while jobs.try_recv().is_ok() {}
        s.wait.clear();
        open(&mut s, g, "tvsettings", 10 + n as u32, front);
        tx.send(Reply::Data("panel-wall".into(), Ok(json!({"url":url})))).unwrap();
        s.wait.insert("panel-wall".into());
        s.update(g).unwrap();
        s.update(g).unwrap();
        assert_eq!(s.wall == url, home, "{v} over {front}");
        tx.send(Reply::Image(s.wall.clone(), Some(picture(100)))).unwrap();
        s.update(g).unwrap();
        s.frame(g, 0.016);
        assert_eq!(s.panel_on_wallpaper(), home);
        assert!(!g.bare, "the page has glass of its own over {front}");
        // Quick Settings over the same app has the picture of the screen again.
        s.show(Quick);
        s.menus.retain(|m| m.kind == Quick);
        s.update(g).unwrap();
        assert!(s.wall.starts_with("/glass-shot.jpg"));
        s.park(g).unwrap();
    }
    g.clear_wall().unwrap();
}
