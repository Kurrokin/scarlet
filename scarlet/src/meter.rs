//! Dedicated non-packaged C4 benchmark. No media launches or settings writes.
use super::{gl, Instant, Key, Shell};
pub struct Meter {
    start: Instant,
    prev: Option<Instant>,
    samples: Vec<f32>,
    step: u128,
    report: String,
}
impl Meter {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            prev: None,
            samples: Vec::with_capacity(2400),
            step: 0,
            report: String::new(),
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
        } else if t >= 5000 {
            let step = (t - 5000) / 250 + 1;
            if step != self.step {
                self.step = step;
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
            let q = [110., 400., 1700., 130.];
            g.rect(q, 22., [0., 0., 0., 1.]);
            g.text(&self.report, q, 35, gl::WHITE, true);
        }
    }
}
