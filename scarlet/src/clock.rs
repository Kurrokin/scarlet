//! Home and Quick Settings use the same cities and seasonal rules as app/main.js.
use super::*;
#[derive(Default, PartialEq)]
pub(super) struct Clock {
    pub time: String,
    pub icon: &'static str,
    /// The weather beside the clock has no symbol.
    pub bare: bool,
    pub home: String,
    pub temp: String,
    pub quick: String,
    pub quick_temp: String,
    /// The time and the date in Quick Settings; empty where they are switched off.
    pub quick_time: String,
    pub quick_date: String,
    /// The date with Home's large clock.
    pub date: String,
}
fn sunday(year: i32, month: i32, nth: i32, hour: i32) -> i64 {
    // Calculate the first or last Sunday in UTC without altering the TV time zone.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    tm.tm_year = year;
    tm.tm_mon = month + i32::from(nth < 0);
    tm.tm_mday = i32::from(nth > 0);
    let midnight = unsafe { libc::timegm(&mut tm) } as i64;
    let days = if nth < 0 {
        -tm.tm_wday
    } else {
        (7 - tm.tm_wday) % 7 + (nth - 1) * 7
    };
    midnight + i64::from(days * 24 + hour) * 3600
}
fn city(zone: &str, at: i64, short: bool) -> String {
    let Some(z) = list(&crate::settings::spec()["zones"])
        .iter()
        .find(|z| z[0] == zone)
    else {
        return String::new();
    };
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::gmtime_r(&(at as _), &mut tm) }.is_null() {
        return String::new();
    }
    let off = z[3].as_i64().unwrap_or_default() as i32;
    let sun = |m, n, h| sunday(tm.tm_year, m, n, h);
    let dst = match strv(&z[4]) {
        "eu" => at >= sun(2, -1, 1) && at < sun(9, -1, 1),
        "us" => at >= sun(2, 2, 2 - off / 60) && at < sun(10, 1, 1 - off / 60),
        "il" => at >= sun(2, -1, 0) - 172800 && at < sun(9, -1, 1 - off / 60),
        "au" => at >= sun(9, 1, 2 - off / 60) || at < sun(3, 1, 2 - off / 60),
        "nz" => at >= sun(8, -1, 2 - off / 60) || at < sun(3, 1, 2 - off / 60),
        _ => false,
    };
    let m = (at / 60 + i64::from(off) + i64::from(dst) * 60).rem_euclid(1440);
    format!(
        "{} {:02}:{:02}",
        strv(&z[if short { 2 } else { 1 }]),
        m / 60,
        m % 60
    )
}
impl Clock {
    fn read(cfg: &Value, temp: Option<i32>, now: i64) -> Self {
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        if unsafe { libc::localtime_r(&(now as _), &mut tm) }.is_null() {
            return Self::default();
        }
        let time = format!("{:02}:{:02}", tm.tm_hour, tm.tm_min);
        let date = drawer::date(None);
        let on = |key: &str, text: &String| if cfg[key] == false { String::new() } else { text.clone() };
        Self {
            icon: "",
            bare: true,
            quick_time: on("ccTime", &time),
            quick_date: on("ccDate", &date),
            home: city(strv(&cfg["clockZone"]), now, false),
            quick: city(strv(&cfg["ccClockZone"]), now, false),
            temp: temp
                .filter(|_| matches!(strv(&cfg["clockWeather"]), "temp" | "both"))
                .map(|t| format!("{t}°"))
                .unwrap_or_default(),
            quick_temp: if cfg["ccTemp"] == false {
                String::new()
            } else {
                temp.map(|t| format!("{t}°")).unwrap_or_default()
            },
            date: on("clockDate", &date),
            time,
        }
    }
}
#[derive(Default)]
pub(super) struct Weather {
    place: Option<(f64, f64)>,
    requested: Option<(f64, f64)>,
    temp: Option<i32>,
    icon: &'static str,
    next: Option<Instant>,
}
fn symbol(cur: &Value) -> &'static str {
    match cur["weather_code"].as_u64() {
        Some(0..=2) if cur["is_day"] == 1 => "sun",
        Some(0..=2) => "moon",
        Some(45 | 48) => "fog",
        Some(51..=57 | 61..=67 | 80..=82) => "rain",
        Some(71..=77 | 85 | 86) => "snow",
        Some(95..=99) => "storm",
        Some(_) => "cloud",
        None => "",
    }
}
impl Shell {
    /// Home's large clock steps aside: the deck and the card have the time themselves, unless it is switched off there, and seven
    /// recent apps or more reach up to the date. At the right the card or the panel would lie on it.
    pub(super) fn clock_taken(&self) -> bool {
        let cfg = get(&self.data, "settings");
        self.menus.iter().any(|m| match m.kind {
            Quick => (self.drawer.deck || self.drawer.card) && !self.clock.quick_time.is_empty() || !self.drawer.deck && crate::model::bar_left(cfg),
            Recent => crate::model::tempest(cfg, "recents") && m.groups[0].items.len() > 6,
            _ => false,
        })
    }
    pub(super) fn update_clock(&mut self, force: bool) -> bool {
        let now = unsafe { libc::time(std::ptr::null_mut()) } as i64;
        if !force && self.last_minute == Some(now / 60) {
            return false;
        }
        self.last_minute = Some(now / 60);
        let banners = self.banners_on();
        let cfg = get(&self.data, "settings");
        let w = &mut self.weather;
        let place = if cfg["weather"].is_object() {
            &cfg["weather"]
        } else {
            &get(&self.data, "config")["weather"]
        };
        let location = place["lat"]
            .as_f64()
            .zip(place["lon"].as_f64())
            .filter(|(a, b)| a.abs() <= 90. && b.abs() <= 180.);
        if location != w.place {
            w.place = location;
            w.next = None;
            w.temp = None;
            w.icon = "";
        }
        let mut c = Clock::read(cfg, w.temp, now);
        c.icon = w.icon;
        c.bare = cfg["clockWeather"] != "both";
        let changed = self.clock != c;
        if changed {
            self.clock = c;
            self.drawer.dirty = true
        }
        if let Some((lat, lon)) = location {
            if (matches!(strv(&cfg["clockWeather"]), "temp" | "both") || cfg["ccTemp"] != false || banners)
                && !self.wait.contains("weather")
                && w.next.is_none_or(|at| Instant::now() >= at)
            {
                w.requested = location;
                w.next = Some(Instant::now() + Duration::from_secs(1200));
                self.request("weather",&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,wind_gusts_10m_max&timezone=auto&forecast_days=1"),None);
            }
        }
        changed
    }
    pub(super) fn temperature(&mut self, result: Result<Value, String>) -> bool {
        if self.weather.requested == self.weather.place {
            let current = result
                .as_ref()
                .ok()
                .map(|v| &v["current"])
                .unwrap_or(&Value::Null);
            if let Some(t) = result
                .as_ref()
                .ok()
                .and_then(|v| v["current"]["temperature_2m"].as_f64())
                .filter(|t| (-120.0..=80.0).contains(t))
            {
                self.weather.temp = Some((t + 0.5).floor() as i32);
                self.weather.icon = symbol(current);
                if let Ok(v) = &result {
                    self.weather_banner(v)
                }
            } else {
                self.weather.next = Some(Instant::now() + Duration::from_secs(300))
            }
        }
        self.update_clock(true)
    }
}
#[cfg(feature = "diagnostics")]
impl Shell {
    /// For the pictures.
    pub(super) fn fine_weather(&mut self) {
        self.weather.place = Some((59.9, 10.7));
        self.weather.requested = self.weather.place;
        self.temperature(Ok(serde_json::json!({"current":{"temperature_2m":18.2,"weather_code":2,"is_day":1}})));
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn check() {
    for (code, day, name) in [
        (0, 1, "sun"),
        (1, 0, "moon"),
        (3, 1, "cloud"),
        (45, 1, "fog"),
        (61, 0, "rain"),
        (71, 0, "snow"),
        (95, 1, "storm"),
    ] {
        assert_eq!(symbol(&json!({"weather_code":code,"is_day":day})), name);
        assert!(crate::icons::ICONS.contains(&name));
    }
    let jan = 1704067200;
    let july = 1719792000;
    assert_eq!(city("Asia/Kolkata", jan, true), "DEL 05:30");
    assert_eq!(city("America/New_York", jan, true), "NYC 19:00");
    assert_eq!(city("America/New_York", july, false), "New York 20:00");
    assert_eq!(city("Australia/Sydney", jan, false), "Sydney 11:00");
    assert_eq!(city("Europe/London", july, true), "LON 01:00");
    assert_eq!(city("Asia/Jerusalem", july, true), "TLV 03:00");
    assert!(city("invalid", jan, false).is_empty());
}
