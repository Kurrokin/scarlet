//! Notification banners on Home, as Aurora has them: the weather once after a start and when it changes, strong wind once a
//! day, and apps that were installed. Off with Notification banners or Do Not Disturb. They wait while a panel is open.
use super::*;
use super::render::preferences;
use std::collections::{HashSet, VecDeque};

const STAY: f32 = 6.;
const WIND: &str = "wind.txt";
struct Banner {
    big: String,
    icon: &'static str,
    title: String,
    line: String,
}
#[derive(Default)]
pub(super) struct Banners {
    queue: VecDeque<Banner>,
    since: Option<Instant>,
    /// The weather that was told, and the day strong wind was.
    weather: String,
    windy: String,
    known: Option<HashSet<String>>,
}
/// Aurora's words for the weather codes.
fn words(code: Option<u64>) -> &'static str {
    match code {
        Some(0) => "Clear",
        Some(1) => "Mainly clear",
        Some(2) => "Partly cloudy",
        Some(3) => "Cloudy",
        Some(45 | 48) => "Fog",
        Some(51..=57) => "Drizzle",
        Some(61..=67) => "Rain",
        Some(80..=82) => "Showers",
        Some(71..=77) => "Snow",
        Some(85 | 86) => "Snow showers",
        Some(95..) => "Thunderstorm",
        _ => "",
    }
}
impl Shell {
    pub(super) fn banners_on(&self) -> bool {
        let cfg = get(&self.data, "settings");
        !self.panel_mode() && cfg["notifications"] != false && cfg["dnd"] != true
    }
    fn banner(&mut self, big: String, icon: &'static str, title: String, line: String) {
        if self.banners_on() {
            self.banners.queue.push_back(Banner { big, icon, title, line })
        }
    }
    pub(super) fn weather_banner(&mut self, v: &Value) {
        let (now, day) = (&v["current"], &v["daily"]);
        let text = words(now["weather_code"].as_u64());
        let round = |v: &Value| v.as_f64().map(|n| n.round() as i64);
        let (Some(temp), Some(max), Some(min)) =
            (round(&now["temperature_2m"]), round(&day["temperature_2m_max"][0]), round(&day["temperature_2m_min"][0]))
        else {
            return;
        };
        if text.is_empty() || !self.banners_on() {
            return;
        }
        if self.banners.weather != text {
            let cfg = get(&self.data, "settings");
            let place = cfg["weather"]["city"].as_str().or(get(&self.data, "config")["weather"]["city"].as_str()).unwrap_or("").to_owned();
            self.banners.weather = text.into();
            // Only the newest weather counts.
            if self.banners.since.is_none() {
                self.banners.queue.retain(|b| b.big.is_empty())
            }
            self.banner(format!("{temp}°"), "", text.into(), format!("{place} · max {max}° min {min}°"))
        }
        // From the forecast only: this is not an official weather warning.
        let (gusts, today) = (round(&day["wind_gusts_10m_max"][0]).unwrap_or(0), strv(&day["time"][0]).to_owned());
        if gusts >= 60 && self.banners.windy != today {
            let _ = std::fs::write(crate::first::folder().join(WIND), &today);
            self.banners.windy = today;
            self.banner(String::new(), "storm", "Strong wind in today’s forecast".into(), format!("Gusts up to {gusts} km/h (forecast, not an official warning)"))
        }
    }
    /// The first list only says what is there.
    pub(super) fn app_banner(&mut self) {
        let apps: Vec<(String, String)> =
            list(&get(&self.data, "apps")["apps"]).iter().map(|a| (strv(&a["id"]).to_owned(), strv(&a["title"]).to_owned())).collect();
        if apps.is_empty() {
            return;
        }
        let now = apps.iter().map(|a| a.0.clone()).collect();
        if let Some(known) = self.banners.known.replace(now) {
            for (_, title) in apps.into_iter().filter(|a| !known.contains(&a.0)).take(3) {
                self.banner(String::new(), "apps", format!("{title} was installed"), "Find it in Apps".into())
            }
        }
    }
    fn home_free(&self) -> bool {
        // Under the greeting its seconds would pass unseen.
        let greeting = matches!(self.intro, intro::Intro::Playing { .. });
        self.page == Home && self.menus.is_empty() && self.context_menu.is_none() && self.sky.is_none() && !self.moving_dock && !greeting
    }
    /// Only a new frame brings the banner in or takes it out.
    pub(super) fn banner_moves(&self) -> bool {
        match self.banners.since {
            Some(at) => at.elapsed().as_secs_f32() >= STAY - 0.36,
            None => self.banner_due() && self.home_free(),
        }
    }
    /// Another app is in front: the banner on screen is told again later.
    pub(super) fn banner_away(&mut self) {
        self.banners.since = None
    }
    /// Strong wind is told once a day, also over a restart.
    pub(super) fn recall_wind(&mut self) {
        self.banners.windy = std::fs::read_to_string(crate::first::folder().join(WIND)).unwrap_or_default()
    }
    pub(super) fn banner_due(&self) -> bool {
        !self.banners.queue.is_empty()
    }
    /// Draws the banner that is due; it comes from the left edge and goes back to it.
    pub(super) fn draw_banner(&mut self, g: &mut Gpu) -> bool {
        let clear = self.home_free();
        if !self.banners_on() {
            self.banners.queue.clear()
        }
        let b = &mut self.banners;
        if b.queue.is_empty() || (!clear && b.since.is_none()) {
            return false;
        }
        let since = b.since.get_or_insert_with(Instant::now);
        // Something opens: the banner leaves at once, by its own way out.
        if !clear && since.elapsed().as_secs_f32() < STAY - 0.36 {
            let part = (since.elapsed().as_secs_f32() / 0.36).min(1.);
            *since = Instant::now() - Duration::from_secs_f32(STAY - 0.36 * part)
        }
        let t = since.elapsed().as_secs_f32();
        let shown = (t / 0.36).min((STAY - t) / 0.36);
        if shown < 0. {
            b.queue.pop_front();
            b.since = None;
            return true;
        }
        let shown = shown.min(1.);
        let note = &b.queue[0];
        let x = (40. - 660. * (1. - shown).powi(3)).round();
        // What stands in brackets keeps together on the second line.
        let lines = match note.line.split_once(" (") {
            Some((first, rest)) if g.measure(&note.line, 18) > 428. => vec![first.to_owned(), format!("({rest}")],
            _ => preferences::wrap(g, &note.line, 18, 428.),
        };
        let tall = if lines.len() > 1 { 124. } else { 108. };
        g.alpha = 1.;
        let q = [x, 118., 560., tall];
        g.shadow(q, 34., 18., 44., 0.4);
        g.panel(q, 34., false);
        let column = if note.icon.is_empty() { g.measure(&note.big, 40).max(58.) } else { 58. };
        if note.icon.is_empty() {
            g.text(&note.big, [x + 27., 118., column, tall], 40, WHITE, true)
        } else {
            g.icon(note.icon, [x + 31., 118. + (tall - 50.) / 2., 50., 50.], WHITE)
        }
        let left = x + 27. + column + 20.;
        let top = 118. + (tall - 34. - 24. * lines.len().min(2) as f32) / 2.;
        g.text(&note.title, [left, top, 534. - (left - x), 28.], 22, WHITE, false);
        for (i, line) in lines.iter().take(2).enumerate() {
            g.text(line, [left, top + 32. + 24. * i as f32, 534. - (left - x), 24.], 18, [1., 1., 1., 0.75], false)
        }
        // Rain falls over it for a while.
        let wet = matches!(note.title.as_str(), "Rain" | "Drizzle" | "Showers" | "Thunderstorm") && note.icon.is_empty() && t < STAY - 0.36;
        if wet {
            g.clip(Some([x + 12., 122., 536., tall - 8.]));
            let fall = (t / 0.45).fract() * 40.;
            for column in 0..14 {
                for row in 0..5 {
                    let y = 80. + (row * 40 + column * 17 % 40) as f32 + fall;
                    g.rect([x + 20. + 41. * column as f32 - 0.27 * (y - 118.), y, 1.5, 14.], 0.7, [0.706, 0.824, 1., 0.28])
                }
            }
            g.clip(None)
        }
        shown < 1. || wet
    }
    /// When the banner on screen has to move next.
    pub(super) fn banner_wait(&self) -> Option<i32> {
        let since = self.banners.since?;
        Some(((STAY - 0.36 - since.elapsed().as_secs_f32()) * 1000.).max(0.) as i32 + 1)
    }
}
/// For the pictures.
#[cfg(feature = "diagnostics")]
impl Shell {
    pub(super) fn hold_banner(&mut self) {
        self.banners.since = Some(Instant::now() - Duration::from_secs(1))
    }
    pub(super) fn next_banner(&mut self) {
        self.banners.queue.pop_front();
        self.banners.since = None
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn check(s: &mut Shell, g: &mut Gpu) {
    let forecast = |code: u64, gusts: f64| {
        json!({"current":{"temperature_2m":18.6,"weather_code":code,"is_day":1},
            "daily":{"time":["2026-12-23"],"temperature_2m_max":[21.4],"temperature_2m_min":[9.6],"wind_gusts_10m_max":[gusts]}})
    };
    let before = get(&s.data, "settings").clone();
    s.banners = Banners::default();
    s.data.insert("settings".into(), json!({"notifications":false}));
    s.weather_banner(&forecast(61, 80.));
    assert!(s.banners.queue.is_empty(), "switched off");
    s.data.insert("settings".into(), json!({"weather":{"city":"Oslo"}}));
    s.weather_banner(&forecast(61, 80.));
    s.weather_banner(&forecast(61, 80.));
    let told: Vec<_> = s.banners.queue.iter().map(|b| (b.big.as_str(), b.title.as_str(), b.line.as_str())).collect();
    assert_eq!(told.len(), 2, "each once");
    assert_eq!(told[0], ("19°", "Rain", "Oslo · max 21° min 10°"));
    assert!(told[1].2.contains("80 km/h"));
    let apps = get(&s.data, "apps").clone();
    s.app_banner();
    s.data.get_mut("apps").unwrap()["apps"].as_array_mut().unwrap().push(json!({"id":"new.app","title":"New"}));
    s.app_banner();
    assert_eq!(s.banners.queue.back().unwrap().title, "New was installed");
    s.go(Home);
    assert!(s.update(g).unwrap(), "a waiting banner asks for a frame");
    g.begin();
    s.draw_banner(g);
    assert!(s.banners.since.is_some());
    s.show(Quick);
    s.draw_banner(g);
    assert!(s.banners.since.unwrap().elapsed().as_secs_f32() >= STAY - 0.37, "it leaves for a panel, from where it is");
    s.banners.since = None;
    s.draw_banner(g);
    assert!(s.banners.since.is_none() && s.banners.queue.len() == 3, "it waits behind a panel");
    s.go(Home);
    s.draw_banner(g);
    s.banners.since = Some(Instant::now() - Duration::from_secs_f32(5.7));
    assert!(s.update(g).unwrap(), "and for the way out");
    s.banners.since = Some(Instant::now() - Duration::from_secs(7));
    s.draw_banner(g);
    assert_eq!(s.banners.queue.len(), 2);
    g.flush();
    s.banners = Banners::default();
    s.data.insert("apps".into(), apps);
    s.data.insert("settings".into(), before);
    println!("Notification banners: weather, wind and new apps, each once, only on a free Home OK")
}
