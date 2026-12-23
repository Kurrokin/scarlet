//! A separate short-lived process for shortcuts over another application.
//! No Home listener or home background is permitted in this process.
use super::*;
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
}
impl Shell {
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
        self.panel = Some(Window { resident: true, ..Window::default() });
        self.cancel_press();
        self.drop_magic();
        self.menus.clear();
        self.context_menu = None;
        self.notice = None;
        self.closing = false;
        self.slide = 0.;
        self.wait.remove("launch");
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
        if !matches!(kind, Quick | Inputs | ManageInputs | Recent | Television) {
            return true;
        }
        // The entrance takes 0.16 s. Each read costs the TV a process, and those took its frames.
        p.later.retain(|l| l.0 != kind);
        p.later.push((kind, Instant::now() + Duration::from_millis(300)));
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
        let pending = !p.writes.is_empty()
            || self.queued_picture.is_some()
            || self.queued_settings.is_some()
            || !self.next_features.is_empty()
            || self.volume_due.is_some();
        !pending || p.draining.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(2)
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
            "wait" | "back" | "settings" if state.shown => None,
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
            if event["glass"] == true {
                self.wall = format!("/glass-shot.jpg?panel={session}");
            }
            self.cancel_press();
            self.menus.clear();
            self.context_menu = None;
            self.closing = false;
            self.slide = 0.;
            // The first picture already has the right time, and the drawer is drawn once.
            self.update_clock(true);
            self.show(target);
        }
        if key == "settings" && event["settings"].is_object() {
            // The menu brightness changed: the open panel follows at once.
            self.put_settings(event["settings"].clone());
            self.refresh_drawer()
        }
        if key == "back" {
            self.press(Key::Back);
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
            std::thread::sleep(Duration::from_millis(310));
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
            for amount in [10, 30, 50, 100, 0] {
                shell.data.get_mut("settings").unwrap()["screenGlass"] = json!(amount.to_string());
                shell.glass_at = None;
                g.drawer_valid = false;
                shell.frame(g, 0.016);
                g.flush();
                let tint = match amount {
                    10 => 0.70,
                    30 => 0.45,
                    50 => 0.28,
                    100 => 0.10,
                    _ => 1.,
                };
                assert!((g.shade - tint).abs() < 0.001, "{amount}: {}", g.shade);
                assert_eq!(crate::offscreen::private_pixel(2, 54), [0; 4]);
            }
            // A picture that arrives under the open panel comes in, a black one is left out.
            shell.data.get_mut("settings").unwrap()["screenGlass"] = json!("30");
            let shot = |v: u8| crate::decode::Pixels { w: 8, h: 8, rgba: [v, v, v, 255].repeat(64) };
            shell.loaded.clear();
            tx.send(Reply::Image(shell.wall.clone(), Some(shot(1)))).unwrap();
            shell.update(g).unwrap();
            assert!(shell.loaded.is_empty());
            tx.send(Reply::Image(shell.wall.clone(), Some(shot(90)))).unwrap();
            shell.update(g).unwrap();
            assert!(shell.frame(g, 0.016) && g.shade > 0.45 && g.shade < 1.);
            shell.glass_at = Some(Instant::now() - Duration::from_secs(1));
            shell.frame(g, 0.016);
            assert!((g.shade - 0.45).abs() < 0.001);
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
