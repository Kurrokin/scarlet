//! The Magic Remote inside Scarlet: number, media, channel and colour keys, the wheel and the pointer. Everything here acts in
//! this process; nothing is handed to Aurora or to an LG screen.
use super::*;

/// A turn of the wheel arrives as many events: one step per this time.
const WHEEL: Duration = Duration::from_millis(80);
/// Two digits of one number follow each other within this time.
const TYPING: Duration = Duration::from_millis(1200);
/// The value bars that can be dragged: left edge and width of the track.
const VOLUME: (f32, f32) = (1488., 305.);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Bar {
    Brightness,
    Volume,
    Tv,
    /// A setting in the menu of an input.
    Row,
    /// The size of Quick Settings. Its bar stays where it was when the press began, or it would run away from the pointer.
    Size,
}
#[derive(Default)]
pub(super) struct Magic {
    wheel: Option<Instant>,
    typed: Option<(u64, Instant)>,
    /// The bar under a pressed OK.
    drag: Option<Bar>,
    /// Where that bar lies, for one of many in a list.
    track: (f32, f32),
    /// Where the pointer is; none after an arrow key took over.
    pub pointer: Option<(f32, f32)>,
    /// When it moved last: the TV takes a resting one away.
    pub moved: Option<Instant>,
}
impl Key {
    /// Keys that keep acting while held.
    pub fn repeats(self) -> bool {
        use Key::*;
        matches!(self, Up | Down | Left | Right | PageUp | PageDown | Rewind | Forward)
    }
    fn magic(self) -> bool {
        use Key::*;
        matches!(
            self,
            Digit(_) | PageUp | PageDown | Play | Pause | Toggle | Stop | Rewind | Forward | Next | Previous | Info | Captions | Audio
        )
    }
}
/// What a key does in Scarlet, for the picture of the remote.
pub(super) fn help(code: &str) -> &'static str {
    match code {
        "wheel" => "Turn it to scroll, or to change a bar under the pointer.",
        "ok" => "Hold it for the options of the item under focus.",
        "num0" => "Tenth item · types 0 · player: from the start",
        k if k.starts_with("num") => "Goes to that item, episode or part of the film.",
        "402" => "The TV’s own: a page up · player: next episode",
        "403" => "The TV’s own: a page down · player: previous episode",
        "412" => "One step back. Hold it for Recently opened.",
        "398" => "Player: the bar · menus: only the pointer",
        "399" => "Player: subtitles · Home: adds to or leaves the dock",
        "400" => "Player: the subtitle list · menus: Launcher settings",
        "401" => "Player: its settings · menus: options, or search",
        "773" => "Back to Home from any screen",
        "139" => "Quick Settings; again closes it",
        "241" => "The inputs; again closes them",
        _ => "",
    }
}
impl Shell {
    pub(super) fn is_magic(k: Key) -> bool {
        k.magic()
    }
    /// An arrow key took over: the hand that pressed it moves the remote a little, which must not bring the pointer back.
    pub fn keys_lead(&mut self) {
        self.magic.pointer = None;
        self.magic.drag = None;
        match &mut self.pointer_rest {
            // From where it is now: the drift of several presses does not add up. Green keeps its own time.
            Some((_, anchor)) => *anchor = None,
            None => self.settle_pointer(),
        }
    }
    /// Up stays inside a vertical side bar.
    fn in_column(&self) -> bool {
        self.rows[self.at].at > 0
            && match self.page {
                Pc => self.at == 1 && pc::railed(&self.rows) && pc::theme(get(&self.data, "settings")) == "cinema",
                p => {
                    p.catalog()
                        && self.at == 0
                        && !self.data.contains_key("browse")
                        && !crate::model::dynamic(get(&self.data, "settings"))
                        && crate::model::catalog_layout(&self.data, p) == "Apple TV"
                }
            }
    }
    pub(super) fn settle_pointer(&mut self) {
        self.pointer_rest = Some((Instant::now() - HOLD, None))
    }
    pub(super) fn drop_magic(&mut self) {
        self.magic = Magic::default()
    }
    /// The options of the item under focus, as held OK opens them; in a catalog, its search.
    pub(super) fn item_options(&mut self) {
        if self.menus.is_empty() && self.page.catalog() {
            self.show(Keyboard)
        } else if self.home_target().is_some() {
            self.hold_action()
        }
    }
    pub(super) fn magic_key(&mut self, k: Key) {
        // Under an open panel a film still pauses and goes on.
        if self.player.active() && matches!(k, Key::Play | Key::Pause | Key::Toggle) {
            return self.video_media(k);
        }
        self.cancel_press();
        if self.closing || self.moving_dock || self.drawer.moving || self.hdmi_moving() || self.menus.last().is_some_and(|m| m.reordering) {
            return;
        }
        match k {
            Key::Digit(n) => self.digit(n),
            _ if self.context_menu.is_some() => {}
            Key::PageUp => self.page_by(Key::Up),
            Key::PageDown => self.page_by(Key::Down),
            Key::Play | Key::Toggle => self.play_key(),
            Key::Info => match self.rows[self.at].selected().map(|t| t.action.clone()) {
                Some(title @ Detail(_)) if self.menus.is_empty() => self.act(title),
                _ if self.menus.is_empty() && !self.page.catalog() => self.item_options(),
                _ => {}
            },
            _ => {}
        }
    }
    fn digit(&mut self, n: u8) {
        let nth = (n as usize + 9) % 10;
        if let Some(menu) = &mut self.context_menu {
            if nth < menu.items.len() {
                menu.at = nth
            }
            return;
        }
        if let Some(m) = self.menus.last_mut() {
            match m.kind {
                Keyboard => {
                    let key = n.to_string();
                    if let Some(at) = m.groups[0].items.iter().position(|t| t.title == key) {
                        m.groups[0].at = at;
                        self.search_key(Key::Ok)
                    }
                }
                Episodes => {
                    let before = self.magic.typed.filter(|(_, at)| at.elapsed() < TYPING).map_or(0, |(v, _)| v);
                    let find = |v: u64| {
                        m.groups[0]
                            .items
                            .iter()
                            .position(|t| matches!(&t.action, Open(r) if r["episode"].as_u64() == Some(v)) || matches!(t.action, PcTitle(_)) && t.id.is_empty() && t.about.ends_with(&format!("E{v}")))
                    };
                    let long = before % 10000 * 10 + n as u64;
                    // 1 then 2 is episode 12; without one, 2 starts a new number.
                    let (number, at) = match find(long) {
                        Some(at) => (long, Some(at)),
                        None => (n as u64, find(n as u64)),
                    };
                    self.magic.typed = Some((number, Instant::now()));
                    if let Some(at) = at {
                        m.side = false;
                        m.group = 0;
                        m.groups[0].at = at
                    }
                }
                Quick | Hdmi | Recent | Options(Section::Remote | Section::Sleep | Section::Volume | Section::TvBar) => {}
                Launcher | Television if m.side => {
                    if nth < m.groups.len() && nth != m.group {
                        m.turn_to(nth);
                        m.turned = Instant::now();
                        self.read_privacy(None)
                    }
                }
                _ => {
                    let row = m.page_mut();
                    if nth < row.items.len() {
                        row.at = nth
                    }
                }
            }
            return;
        }
        if self.page == Pc {
            self.pc.cancel_choice()
        }
        if self.wall_control.is_some() {
            if nth < 8 {
                self.wall_control = Some(nth)
            }
            return;
        }
        if self.page == Home {
            self.at = self.rows.len() - 1
        }
        let row = &mut self.rows[self.at];
        if nth < row.items.len() {
            row.at = nth
        }
    }
    /// A page of a list or grid. It stops at the ends and never leaves the screen it is on.
    fn page_by(&mut self, k: Key) {
        let up = matches!(k, Key::Up);
        if self.menus.last().is_some_and(|m| m.kind == Hdmi) {
            return self.hdmi_turn(if up { -1 } else { 1 });
        }
        match self.menus.last().map(|m| m.kind) {
            None if self.page == Home || self.wall_control.is_some() => return,
            Some(Launcher | Television | Episodes | ManageInputs | Inputs | Article) | None => {}
            Some(Options(s)) if !matches!(s, Section::Remote | Section::Sleep | Section::Volume | Section::TvBar) => {}
            _ => return,
        }
        let steps = if self.menus.is_empty() && self.page != Pc { 2 } else { 5 };
        for _ in 0..steps {
            let stop = match self.menus.last() {
                Some(m) if m.kind == Episodes => up && (m.side || (m.group == 0 && m.current().at < episode_start(m.current()))),
                Some(_) => false,
                None => up && self.at <= 1 && !self.in_column(),
            };
            if stop {
                break;
            }
            self.press(k)
        }
    }
    /// Play: the title under focus, or the title whose page is open.
    fn play_key(&mut self) {
        if let Some(m) = self.menus.last() {
            if m.kind != Episodes {
                return;
            }
            let row = &m.groups[0];
            let episode = (m.group == 0 && !m.side).then(|| row.selected()).flatten();
            let target = episode
                .filter(|t| matches!(t.action, Open(_) | PcTitle(_)))
                .or_else(|| row.items.iter().find(|t| crate::model::plays(t)))
                .map(|t| t.action.clone());
            if let Some(a) = target {
                self.act(a)
            }
            return;
        }
        match self.rows[self.at].selected().map(|t| t.action.clone()) {
            Some(title @ Detail(_)) => {
                self.act(title);
                self.play_featured = Some(self.serial)
            }
            Some(PcTitle(_) | PcSeries(..)) => self.press(Key::Ok),
            _ => {}
        }
    }
    pub fn wheel(&mut self, dx: i32, dy: i32) -> bool {
        if (dx, dy) == (0, 0) || self.panel_locked() || self.closing {
            return false;
        }
        let now = Instant::now();
        if self.magic.wheel.is_some_and(|t| now - t < WHEEL) {
            return false;
        }
        self.magic.wheel = Some(now);
        let mut k = match (dy, dx) {
            (1.., _) => Key::Up,
            (..=-1, _) => Key::Down,
            (_, ..=-1) => Key::Left,
            _ => Key::Right,
        };
        let sideways = |k| match k {
            Key::Up => Key::Left,
            Key::Down => Key::Right,
            k => k,
        };
        // Up makes a bar longer.
        let louder = |k| match k {
            Key::Up => Key::Right,
            Key::Down => Key::Left,
            k => k,
        };
        if self.video_front() {
            return self.video_wheel(k);
        }
        if self.moving_dock {
            k = sideways(k)
        } else if self.context_menu.is_none() {
            match self.menus.last().map(|m| m.kind) {
                None if self.page == Home => {
                    // From the header, and from inputs that are not lit, it goes to the apps.
                    if self.at == 0 || self.ports_dark() {
                        self.unlit = false;
                        self.at = self.rows.len() - 1;
                        self.settle_pointer();
                        return true;
                    }
                    k = sideways(k)
                }
                // The end of the page is the end: the wheel opens no other page and does not climb into the header.
                None if matches!(k, Key::Up) && !self.in_column() && (self.at <= 1 || self.wall_control.is_some()) => return false,
                Some(Recent) if self.recent_lane < 2 && !crate::model::tempest(get(&self.data, "settings"), "recents") => k = sideways(k),
                Some(Options(Section::Volume | Section::TvBar)) => k = louder(k),
                // The inputs of Blue Crimson and the buttons of a question stand side by side.
                Some(Inputs) if crate::model::crimson(get(&self.data, "settings"), "picker") => k = sideways(k),
                Some(kind) if dialog::is(kind) && !matches!(kind, Options(Section::PersonPicture(_))) => k = sideways(k),
                Some(Quick) if self.over_bar() => k = louder(k),
                // While the wallpaper is being changed the wheel changes it as well.
                Some(Quick) if self.drawer.adjusting => k = sideways(k),
                Some(Quick) if self.drawer.sizing => k = louder(k),
                _ => {}
            }
        }
        // The hand that turns it is the one that points: an input it goes to leaves its light with the pointer as well.
        let led = self.port_led;
        self.press(k);
        self.port_led = led;
        // What moved under a resting pointer must not take the focus back.
        self.settle_pointer();
        true
    }
    /// The bar of the volume or a TV setting, on the screen.
    fn volume_bar(&self) -> (f32, f32) {
        match self.menus.last() {
            Some(m) if m.inside => (1262., 460.),
            // Beside a settings page, wherever that ends.
            Some(Menu { beside: Some((edge, _)), .. }) => (edge - 1892. + VOLUME.0, VOLUME.1),
            _ => VOLUME,
        }
    }
    /// The pointer lies on the brightness bar of Quick Settings, which has the focus.
    fn over_bar(&self) -> bool {
        let on = self.drawer.buttons.get(self.drawer.at).is_some_and(|b| b.id == "brightness");
        on && self.magic.pointer.is_some_and(|(x, y)| {
            self.hits
                .iter()
                .any(|([l, t, w, h], f)| *f == Focus::Control(self.drawer.at) && x >= *l && x < l + w && y >= *t && y < t + h)
        })
    }
    pub fn end_drag(&mut self) {
        self.magic.drag = None
    }
    /// A pressed bar follows the pointer, also beside it.
    pub(super) fn drag_to(&mut self, x: f32) -> bool {
        let Some(bar) = self.magic.drag else {
            return false;
        };
        let (left, width) = match bar {
            Bar::Brightness => self.drawer.brightness(),
            Bar::Row | Bar::Size => self.magic.track,
            _ => self.volume_bar(),
        };
        let share = ((x - left) / width).clamp(0., 1.);
        if bar == Bar::Row {
            let id = self.hdmi.at.clone();
            self.hdmi_share(&id, share);
            return true;
        }
        if bar == Bar::Size {
            self.set_size((share * 4.999) as usize + 1);
            return true;
        }
        let value = (share * 100.).round() as i64;
        if bar == Bar::Tv {
            self.slide_tv_share(share)
        } else if bar == Bar::Volume {
            self.set_volume(value)
        } else if get(&self.data, "picture")["backlight"].as_i64().is_some_and(|v| v != value) {
            self.submit_picture(json!({"backlight":value}))
        }
        true
    }
    /// A click on a part of a control that has a meaning of its own: a place on a bar, an arrow, a number.
    pub(super) fn click_part(&mut self, f: Focus, x: f32, y: f32) -> bool {
        let Some(kind) = self.menus.last().map(|m| m.kind) else {
            return false;
        };
        let on = |(left, width): (f32, f32)| x >= left - 10. && x <= left + width + 10.;
        match (kind, f) {
            (Quick, Focus::Control(i)) if !self.drawer.moving => {
                let b = &self.drawer.buttons[i];
                let [l, _, w, _] = b.q;
                let near = self.drawer.scale;
                let place = self.drawer.on_screen([self.drawer.place()[0] + l, 0., w, 1.]);
                let right = place[0] + place[2];
                match b.id.as_str() {
                    // Pressed once it belongs to the pointer: a place on it is a size. Anywhere else on it the press leaves it.
                    "sizeBar" | "quickSize" if self.drawer.sizing => {
                        let from = if self.drawer.card { 68. } else { 64. };
                        let (left, width) = if b.id == "sizeBar" { self.drawer.track("sizeBar") } else { (place[0] + from * near, place[2] - (from + 20.) * near) };
                        if x < left - 10. || x > left + width + 10. {
                            return false;
                        }
                        (self.magic.drag, self.magic.track) = (Some(Bar::Size), (left, width));
                        self.drag_to(x)
                    }
                    "brightness" => {
                        if on(self.drawer.brightness()) {
                            self.magic.drag = Some(Bar::Brightness);
                            self.drag_to(x);
                        }
                        true
                    }
                    "pictureCycle" | "wallpaperCycle"
                        if w > 300. && (b.id == "pictureCycle" || self.drawer.adjusting) && x >= right - 69. * near && x < right - 11. * near =>
                    {
                        self.press(if x < right - 40. * near { Key::Left } else { Key::Right });
                        true
                    }
                    _ => false,
                }
            }
            (Hdmi, Focus::Control(i)) => {
                let Some(c) = self.hdmi.cells.get(i).cloned() else { return false };
                if c.dim {
                    return false;
                }
                let Some(&([l, _, w, _], _)) = self.hits.iter().find(|h| h.1 == f) else { return false };
                let near = self.hdmi.scale;
                if c.kind() == "range" {
                    if let Some((from, long)) = self.hdmi.track(&c) {
                        let (left, width) = (l + from * near, long * near);
                        if on((left, width)) {
                            (self.magic.drag, self.magic.track) = (Some(Bar::Row), (left, width));
                            self.drag_to(x);
                        }
                    }
                    return true;
                }
                // The arrows beside a value.
                if c.steps() && c.kind() == "choice" && w > 300. {
                    let right = l + w;
                    if c.what == hdmi::What::Tile && x >= right - 69. * near && x < right - 11. * near {
                        self.hdmi_step(&c, if x < right - 40. * near { -1 } else { 1 });
                        return true;
                    }
                    if c.what == hdmi::What::Row && x >= right - 40. * near {
                        self.hdmi_step(&c, 1);
                        return true;
                    }
                }
                false
            }
            (Options(Section::Volume), _) => {
                if on(self.volume_bar()) && get(&self.data, "volume")["volume"].is_number() {
                    self.magic.drag = Some(Bar::Volume);
                    self.drag_to(x);
                }
                true
            }
            (Options(Section::TvBar), _) => {
                if on(self.volume_bar()) {
                    self.magic.drag = Some(Bar::Tv);
                    self.drag_to(x);
                }
                true
            }
            // The numbers above and below the chosen time.
            (Options(Section::Sleep), Focus::Option(0, 0)) => {
                // Beside a settings page the panel stands lower: from where its numbers were drawn.
                let middle = self.hits.iter().find(|h| h.1 == f).map_or(295., |(q, _)| q[1] + 179.);
                let steps = ((y - middle) / 68.).round() as i32;
                let k = if steps < 0 { Key::Up } else { Key::Down };
                for _ in 0..steps.abs() {
                    self.press(k)
                }
                steps != 0
            }
            _ => false,
        }
    }
    /// A click beside a popup, panel or dialog closes it; one that ends a move ends it.
    pub(super) fn click_outside(&mut self) -> bool {
        if self.context_menu.is_some() {
            self.close_context();
            return true;
        }
        if self.moving_dock {
            self.move_dock(Key::Ok);
            return true;
        }
        let Some(m) = self.menus.last() else {
            return false;
        };
        if m.kind == Quick && self.drawer.moving {
            self.drawer_key(Key::Ok);
            return true;
        }
        if self.hdmi_moving() {
            self.hdmi_key(Key::Ok);
            return true;
        }
        let page = matches!(m.kind, Launcher | Television | Episodes | Options(Section::Remote));
        // Before the first frame of a panel there is nothing to be beside of.
        if page || !self.hits.iter().any(|(_, f)| *f == Focus::Card) {
            return false;
        }
        self.back();
        true
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn check(s: &mut Shell, g: &mut Gpu) {
    let dock = json!({"apps":(0..6).map(|i| json!({"id":format!("app-{i}")})).collect::<Vec<_>>(),"dock":["app-0","app-1","app-2","app-3","app-4","app-5"]});
    s.data.insert("apps".into(), dock);
    s.data.insert("picture".into(), json!({"backlight":40}));
    s.data.insert("volume".into(), json!({"volume":20}));
    s.go(Home);
    s.page_at -= Duration::from_secs(1);
    let draw = |s: &mut Shell, g: &mut Gpu| {
        for _ in 0..40 {
            s.frame(g, 0.016);
            g.flush();
        }
    };
    draw(s, g);
    let turn = |s: &mut Shell, dy: i32| {
        s.magic.wheel = None;
        s.wheel(0, dy)
    };
    let last = s.rows.len() - 1;
    // Numbers and the wheel on the dock; the wheel never opens another page.
    s.press(Key::Digit(4));
    assert_eq!((s.at, s.rows[last].at), (last, 3));
    s.press(Key::Digit(0));
    assert_eq!(s.rows[last].at, 3);
    assert!(turn(s, -1) && s.rows[last].at == 4);
    assert!(!s.wheel(0, -1), "one step per turn");
    assert!(turn(s, 1) && s.rows[last].at == 3 && s.page == Home);
    // A resting pointer does not take the focus back; a real movement does.
    let place = |s: &Shell, f: Focus| s.hits.iter().find(|h| h.1 == f).map(|(q, _)| (q[0] + q[2] / 2., q[1] + q[3] / 2.)).unwrap();
    draw(s, g);
    let (x, y) = place(s, Focus::Body(last, 0));
    assert!(!s.pointer_awake(x, y, false) && !s.pointer_awake(x + 9., y, false));
    assert!(s.pointer_awake(x + 30., y, false));
    assert!(s.pointer(x, y, false) && s.rows[last].at == 0);
    // Several presses, each with a little drift: the pointer stays out of it.
    s.pointer_rest = None;
    for drift in [0., 20., 40.] {
        s.keys_lead();
        assert!(!s.pointer_awake(x + drift, y, false));
    }
    s.pointer_rest = None;
    // Blue is the menu of held OK; red puts the pointer away and shows it.
    s.player_button("settings");
    assert!(s.context_menu.is_some());
    draw(s, g);
    s.press(Key::Digit(2));
    assert_eq!(s.context_menu.as_ref().unwrap().at, 1);
    assert!(s.pointer(12., 12., true) && s.context_menu.is_none());
    // Blue again closes it, and Quick Settings opens over it.
    s.press(Key::Full);
    draw(s, g);
    s.press(Key::Full);
    assert!(s.context_menu.is_none());
    s.pointer(x, y, false);
    for show in [false, true] {
        s.player_button("bar");
        assert_eq!(s.pointer_turn.take(), Some(show));
    }
    // Quick Settings: a click on the bar, a drag, the wheel over it, a click beside the drawer.
    s.press(Key::Quick);
    draw(s, g);
    let at = s.drawer.buttons.iter().position(|b| b.id == "brightness").unwrap();
    let (_, y) = place(s, Focus::Control(at));
    let light = |s: &Shell| get(&s.data, "picture")["backlight"].as_i64().unwrap();
    s.wait.insert("picture".into());
    // A press that slides off its button into the gap beside it does nothing.
    let round = s.drawer.buttons.iter().position(|b| b.group == "round").unwrap();
    let (bx, by) = place(s, Focus::Control(round));
    assert!(s.pointer(bx, by, true) && s.held.is_some());
    s.pointer(1456., 200., false);
    assert!(s.held.is_none());
    let bar = s.drawer.brightness();
    assert_eq!(bar, (1549., 248.));
    assert!(s.pointer(bar.0 + bar.1 / 2., y, true));
    assert_eq!(light(s), 50);
    assert!(s.pointer(bar.0 + bar.1 * 2., 900., false));
    assert_eq!(light(s), 100);
    s.end_drag();
    s.pointer(bar.0, y, false);
    assert_eq!(light(s), 100);
    assert!(turn(s, -1) && light(s) == 95);
    assert!(!s.pointer(1456., 200., true) && !s.closing, "inside the drawer nothing closes");
    assert!(s.pointer(300., 500., true) && s.closing);
    draw(s, g);
    assert!(s.menus.is_empty());
    s.show(Options(Section::Volume));
    draw(s, g);
    assert!(s.pointer(VOLUME.0 + VOLUME.1, 148., true));
    assert_eq!(get(&s.data, "volume")["volume"], 100);
    s.end_drag();
    assert!(turn(s, -1) && get(&s.data, "volume")["volume"] == 98);
    s.volume_due = None;
    s.press(Key::Back);
    draw(s, g);
    s.show(Options(Section::Sleep));
    draw(s, g);
    let hour = s.wheel.hour;
    assert!(s.pointer(1583., 261. + 68. + 34., true));
    assert_eq!(s.wheel.hour, (hour + 1) % 24);
    s.press(Key::Back);
    draw(s, g);
    // Beside a settings page it stands lower: its middle is still the chosen time, its right half the minutes.
    let before = get(&s.data, "settings").clone();
    for design in ["sidebar", "classic"] {
        s.data.insert("settings".into(), json!({"settingsDesign":design}));
        s.show(Launcher);
        draw(s, g);
        s.show(Options(Section::Sleep));
        for _ in 0..12 {
            draw(s, g)
        }
        let q = s.hits.iter().find(|h| h.1 == Focus::Option(0, 0)).unwrap().0;
        let (hour, minute) = (s.wheel.hour, s.wheel.minute);
        s.pointer(q[0] + q[2] * 0.75, q[1] + 179., false);
        assert_eq!(s.wheel.column, 1, "{design}");
        // A click on the chosen time is OK, which may start the timer; it never moves the numbers.
        s.pointer(q[0] + q[2] * 0.25, q[1] + 179., true);
        assert_eq!((s.wheel.hour, s.wheel.minute, s.wheel.column), (hour, minute, 0), "{design}");
        s.held = None;
        (s.closing, s.leaving) = (false, None);
        s.menus.clear();
        draw(s, g)
    }
    // The wheel goes from input to input in Blue Crimson's picker, and between the buttons of a question.
    s.data.insert("settings".into(), json!({"layouts":{"picker":"crimson"}}));
    let inputs = s.data.insert("inputs".into(), json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1,"shown":"ps5"},{"id":"com.webos.app.hdmi2","port":2,"shown":"pc"}]}));
    s.show(Inputs);
    draw(s, g);
    let at = s.menus.last().unwrap().current().at;
    turn(s, if at == 0 { -1 } else { 1 });
    assert_eq!(s.menus.last().unwrap().current().at, 1 - at);
    s.menus.clear();
    match inputs {
        Some(v) => s.data.insert("inputs".into(), v),
        None => s.data.remove("inputs"),
    };
    s.data.insert("settings".into(), before);
    draw(s, g);
    // The keyboard types the number keys.
    s.data.remove("query");
    s.show(Keyboard);
    s.press(Key::Digit(2));
    s.press(Key::Digit(4));
    assert_eq!(get(&s.data, "query"), "24");
    s.data.remove("query");
    draw(s, g);
    assert!(s.pointer(20., 20., true) && s.closing);
    draw(s, g);
    s.wait.remove("picture");
    s.queued_picture = None;
    s.drop_magic();
    s.pointer_rest = None;
    println!("Magic Remote: numbers, wheel, Blue, bars, dragging and clicks beside a panel OK");
}
