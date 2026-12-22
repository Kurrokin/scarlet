//! Dedicated non-packaged C4 benchmark. No media launches or settings writes.
use super::{gl, Instant, Key, Shell};
pub struct Meter {
    start: Instant,
    prev: Option<Instant>,
    samples: Vec<f32>,
    step: u128,
    report: String,
    phase: usize,
    invalid: bool,
    lines: Vec<String>,
}
impl Meter {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            prev: None,
            samples: Vec::with_capacity(2400),
            step: 0,
            report: String::new(),
            phase: 0,
            invalid: false,
            lines: Vec::new(),
        }
    }
    pub fn hidden(&mut self) {
        if self.start.elapsed().as_secs() >= 5 {
            self.invalid = true
        }
    }
    pub fn report_pending(&self) -> bool {
        self.report.is_empty()
    }
    pub fn drive(&mut self, app: &mut Shell) -> bool {
        if !self.report.is_empty() {
            return false;
        }
        let t = self.start.elapsed().as_millis();
        if t >= 35000 && !self.samples.is_empty() {
            self.samples.sort_unstable_by(f32::total_cmp);
            let a = &self.samples;
            let n = a.len();
            self.report = format!(
                "{} frames    {:.2} fps    p50 {:.1} ms    p99 {:.1} ms    >25 ms {}",
                n,
                n as f32 * 1000. / a.iter().sum::<f32>(),
                a[n / 2],
                a[n * 99 / 100],
                a.iter().filter(|v| **v > 25.).count()
            );
            if self.invalid {
                self.report = "Invalid run (hidden or no catalog content)".into()
            }
            self.lines.push(format!(
                "{}  {}",
                ["Home + drawer", "TV", "Anime", "PC", "Settings", "Title page"][self.phase],
                self.report
            ));
            // A page this TV does not use is left out.
            while self.phase < 5 {
                self.phase += 1;
                if app.measure_page(self.phase) {
                    self.invalid = false;
                    self.prev = None;
                    self.samples.clear();
                    self.step = 0;
                    self.report.clear();
                    self.start = Instant::now();
                    break;
                }
            }
        } else if t >= 5000 {
            self.invalid |= !app.sample_ready(self.phase);
            let step = (t - 5000) / 250 + 1;
            if step != self.step {
                self.step = step;
                if self.phase == 4 {
                    // Up and down only: left and right could change a setting.
                    app.press(if (step - 1) % 12 < 6 { Key::Down } else { Key::Up });
                    return true;
                }
                if self.phase > 0 {
                    app.press(match (step - 1) % 24 {
                        0..=3 | 12..=15 => Key::Down,
                        4..=7 | 16..=19 => Key::Right,
                        8..=11 => Key::Left,
                        _ => Key::Up,
                    });
                    return true;
                }
                app.press(match (step - 1) % 20 {
                    0..=2 => Key::Right,
                    3..=5 => Key::Left,
                    6 | 16 => Key::Quick,
                    7..=10 => Key::Down,
                    11..=14 => Key::Up,
                    _ => return true,
                });
            }
        }
        true
    }
    pub fn swapped(&mut self) {
        let now = Instant::now();
        if self.report.is_empty() && self.start.elapsed().as_secs() >= 5 {
            if let Some(prev) = self.prev.replace(now) {
                self.samples.push((now - prev).as_secs_f32() * 1000.);
            }
        }
    }
    pub fn overlay(&self, g: &mut gl::Gpu) {
        if !self.report.is_empty() {
            let q = [60., 230., 1800., 620.];
            g.rect(q, 22., [0., 0., 0., 1.]);
            for (i, line) in self.lines.iter().enumerate() {
                g.text(
                    line,
                    [60., 255. + i as f32 * 95., 1800., 90.],
                    32,
                    gl::WHITE,
                    true,
                );
            }
        }
    }
}
