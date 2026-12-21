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
    pub fn panel_finished(&mut self) -> bool {
        let Some(p) = self.panel.as_mut() else {
            return false;
        };
        if !(p.exit
            || (p.shown && self.menus.is_empty())
            || (!p.shown && self.start.elapsed() > Duration::from_secs(4)))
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
            || self.volume_due.is_some();
        !pending || p.draining.get_or_insert_with(Instant::now).elapsed() >= Duration::from_secs(2)
    }
    pub(super) fn open_panel(&mut self) {
        self.panel = Some(Window::default());
        self.intro = intro::Intro::Done;
        self.request("panel", "/scarlet/panel", None);
        self.request("settings", "/settings", None);
        self.request("apps", "/apps?home=1", None);
        self.request("config", "/config", None);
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
            "wait" | "back" if state.shown => None,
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
            self.show(target);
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
        self.start_entrances();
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
    assert_eq!(jobs.try_recv().unwrap().url, "/scarlet/panel");
    assert!(shell.panel_mode() && !shell.panel_finished());
    for (version, key, panel) in [
        (1, "quick", Quick),
        (2, "inputs", Inputs),
        (3, "recents", Recent),
    ] {
        tx.send(Reply::Data(
            "panel".into(),
            Ok(json!({"key":key,"session":"12-3","version":version,"glass":false})),
        ))
        .unwrap();
        shell.update(g).unwrap();
        assert!(!shell.wait.contains("panel"));
        for _ in 0..28 {
            shell.frame(g, 0.016);
            g.flush();
            shell.panel_swapped();
        }
        assert_eq!(shell.menus.len(), 1);
        assert_eq!(shell.menus[0].kind, panel);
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
                g.drawer_valid = false;
                shell.frame(g, 0.016);
                g.flush();
                assert!((g.shade - (1. - amount as f32 / 100.)).abs() < 0.001);
                assert_eq!(crate::offscreen::private_pixel(2, 54), [0; 4]);
            }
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
    assert_eq!(launch.body.unwrap()["params"]["view"], Apps.kind());
    println!("Transparent native panel, Quick, Inputs, Recents and Back without Home OK");
}
