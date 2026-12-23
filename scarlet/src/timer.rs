//! Wall-clock sleep time picker. Keep a selected local time across slow TV reads.
use super::*;
#[derive(Default)]
pub(super) struct Wheel {
    pub hour: i32,
    pub minute: i32,
    pub column: usize,
    pub touched: bool,
}
fn local(t: i64) -> libc::tm {
    let mut tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&(t as _), &mut tm) };
    tm
}
fn now() -> i64 {
    unsafe { libc::time(std::ptr::null_mut()) as i64 }
}
impl Wheel {
    pub(super) fn new(data: &Data) -> Self {
        let remaining = get(data, "sleep")["minutesLeft"]
            .as_i64()
            .filter(|n| (1..=1440).contains(n))
            .unwrap_or(30);
        let t = local(now() + remaining * 60);
        let m = (t.tm_min + 4) / 5 * 5;
        Self {
            hour: (t.tm_hour + m / 60) % 24,
            minute: m % 60,
            ..Self::default()
        }
    }
    pub(super) fn duration(&self) -> i64 {
        let at = now();
        let mut tm = local(at);
        tm.tm_hour = self.hour;
        tm.tm_min = self.minute;
        tm.tm_sec = 0;
        tm.tm_isdst = -1;
        let mut end = unsafe { libc::mktime(&mut tm) } as i64;
        if end <= at {
            tm.tm_mday += 1;
            tm.tm_isdst = -1;
            end = unsafe { libc::mktime(&mut tm) } as i64;
        }
        ((end - at + 59) / 60).clamp(1, 1440)
    }
}
impl Shell {
    pub(super) fn timer_key(&mut self, k: Key) {
        let m = self.menus.last_mut().unwrap();
        let row = &mut m.groups[0];
        let wheel = &mut self.wheel;
        let dir = if matches!(k, Key::Up) { -1 } else { 1 };
        match k {
            Key::Back => self.back(),
            Key::Left if row.at != 0 => row.at = 0,
            Key::Left => wheel.column = 0,
            Key::Right if row.at == 0 && wheel.column == 0 => wheel.column = 1,
            Key::Right if row.at == 0 => row.at = 1,
            Key::Up | Key::Down if row.at == 0 => {
                wheel.touched = true;
                if wheel.column == 0 {
                    wheel.hour = (wheel.hour + dir).rem_euclid(24)
                } else {
                    wheel.minute = (wheel.minute + 5 * dir).rem_euclid(60)
                }
            }
            Key::Up | Key::Down => row.at = step(row.at, dir, row.items.len()),
            Key::Ok if row.at == 2 => {
                let action = row.items[row.at].action.clone();
                self.act(action)
            }
            Key::Ok => {
                let n = if row.at == 0 { wheel.duration() } else { 0 };
                self.request("sleep-set", "/sleep", Some(json!({"minutes":n})));
                self.back();
            }
            _ => {}
        }
    }
    pub(super) fn volume_key(&mut self, k: Key) {
        if matches!(k, Key::Back) {
            return self.back();
        }
        if !matches!(k, Key::Left | Key::Right) {
            return;
        }
        if let Some(v) = get(&self.data, "volume")["volume"].as_i64() {
            self.set_volume(v + if matches!(k, Key::Left) { -2 } else { 2 })
        }
    }
    pub(super) fn set_volume(&mut self, next: i64) {
        let next = next.clamp(0, 100);
        if get(&self.data, "volume")["volume"].as_i64().is_some_and(|v| v != next) {
            self.data.insert("volume".into(), json!({"volume":next}));
            // Not later with every step, so a drag is heard while it goes on.
            self.volume_due.get_or_insert(Instant::now() + Duration::from_millis(150));
        }
    }
}
