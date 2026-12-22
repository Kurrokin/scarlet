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
    began: f32,
    /// Processor time of this frame: up to the end of `Shell::update`, and in all.
    update: f32,
    work: f32,
    works: Vec<f32>,
    letters: (u32, f32),
    last: Option<Instant>,
    /// Longest frame and frames above 25 ms in the five seconds after a page opens.
    opening: (f32, u32),
    late: Vec<String>,
    detail: String,
}
/// Processor time of this thread in ms; a wait for the screen or the graphics driver does not count.
fn worked(clock: i32) -> f32 {
    extern "C" {
        fn clock_gettime(clock: i32, time: *mut [i32; 2]) -> i32;
    }
    let mut t = [0; 2];
    unsafe { clock_gettime(clock, &mut t) };
    (t[0] % 1000) as f32 * 1000. + t[1] as f32 / 1e6
}
fn uptime() -> f64 {
    let text = std::fs::read_to_string("/proc/uptime").unwrap_or_default();
    text.split(' ').next().and_then(|v| v.parse().ok()).unwrap_or(0.)
}
/// The last page to measure: /tmp/scarlet-meter.last on the TV holds its number (0 Home to 5 Title page), else all.
fn last_phase() -> usize {
    let text = std::fs::read_to_string("/tmp/scarlet-meter.last").unwrap_or_default();
    text.trim().parse().map_or(5, |n: usize| n.min(5))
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
            began: 0.,
            update: 0.,
            work: 0.,
            works: Vec::with_capacity(2400),
            letters: (0, 0.),
            last: None,
            opening: (0., 0),
            late: Vec::new(),
            detail: String::new(),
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
        self.began = worked(3);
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
            self.works.sort_unstable_by(f32::total_cmp);
            let w = &self.works;
            self.detail.push_str(&format!(
                "{}\n  look: {}\n  opening: longest {:.1} ms, {} above 25 ms\n  processor p50 {:.1} p99 {:.1} max {:.1} ms\n{}",
                self.lines[self.lines.len() - 1],
                app.metered_look(self.phase),
                self.opening.0,
                self.opening.1,
                w[w.len() / 2],
                w[w.len() * 99 / 100],
                w[w.len() - 1],
                self.late.concat()
            ));
            let _ = std::fs::write("/tmp/scarlet-meter.txt", &self.detail);
            // A page this TV does not use is left out.
            while self.phase < last_phase() {
                self.phase += 1;
                if app.measure_page(self.phase) {
                    self.invalid = false;
                    self.prev = None;
                    self.samples.clear();
                    self.works.clear();
                    self.opening = (0., 0);
                    self.late.clear();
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
    pub fn frame(&mut self) {
        self.began = worked(3)
    }
    pub fn work(&self) -> f32 {
        self.work
    }
    pub fn updated(&mut self) {
        self.update = worked(3) - self.began
    }
    /// Everything of this frame has been handed over; what follows is the wait for the screen.
    pub fn drawn(&mut self) {
        self.work = worked(3) - self.began
    }
    pub fn swapped(&mut self, g: &gl::Gpu) {
        let now = Instant::now();
        let letters = (g.drawn.0 - self.letters.0, g.drawn.1 - self.letters.1);
        self.letters = g.drawn;
        let last = self.last.replace(now);
        if !self.report.is_empty() {
            return;
        }
        let ms = last.map_or(0., |t| (now - t).as_secs_f32() * 1000.);
        let steady = self.start.elapsed().as_secs() >= 5;
        if steady {
            if self.prev.replace(now).is_none() {
                return;
            }
            self.samples.push(ms);
            self.works.push(self.work)
        } else {
            self.opening.0 = self.opening.0.max(ms);
            self.opening.1 += (ms > 25.) as u32
        }
        if ms > 25. {
            // The time since the TV started finds the same moment in the kernel log.
            self.late.push(format!(
                "  {} step {} at {:.2} s: {:.1} ms, processor {:.1} (update {:.1}), {} new letters {:.1} ms\n",
                if steady { "late" } else { "opening" },
                self.step,
                uptime(),
                ms,
                self.work,
                self.update,
                letters.0,
                letters.1
            ))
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
/// How a panel comes over another application: from the button's arrival to the first picture, then two seconds of frames.
#[derive(Default)]
pub struct Opening {
    begun: Option<(Instant, u128)>,
    first: f32,
    last: Option<Instant>,
    gaps: Vec<(f32, f32)>,
    /// From the button until the entrance began: what came before was an empty window.
    visible: f32,
    closing: Vec<f32>,
}
impl Opening {
    pub fn begin(&mut self) {
        let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        *self = Self { begun: Some((Instant::now(), clock)), ..Self::default() }
    }
    /// The entrance has begun.
    pub fn entered(&mut self) {
        if let (Some((begun, _)), true) = (self.begun, self.visible == 0.) {
            self.visible = begun.elapsed().as_secs_f32() * 1000.
        }
    }
    /// The panel left the screen: the last frames, its exit among them.
    pub fn left(&mut self) {
        let from = self.closing.len().saturating_sub(12);
        self.write(&format!("{{\"closing\":{:?}}}", &self.closing[from..]));
        self.closing.clear()
    }
    fn write(&self, line: &str) {
        use std::io::Write;
        if let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open("/tmp/scarlet-panel.txt") {
            let _ = writeln!(out, "{line}");
        }
    }
    pub fn running(&self) -> bool {
        self.begun.is_some()
    }
    pub fn swapped(&mut self, work: f32) {
        let now = Instant::now();
        let Some((begun, clock)) = self.begun else {
            // Standing still draws nothing, so only frames that follow each other count.
            if let Some(last) = self.last.replace(now) {
                self.closing.push(((now - last).as_secs_f32() * 10000.).round() / 10.)
            }
            return;
        };
        match self.last.replace(now) {
            None => self.first = (now - begun).as_secs_f32() * 1000.,
            Some(last) => self.gaps.push(((now - last).as_secs_f32() * 1000., work)),
        }
        if begun.elapsed().as_secs_f32() < 2.1 {
            return;
        }
        self.begun = None;
        let gaps: Vec<_> = self.gaps.iter().map(|g| [g.0, g.1].map(|v| (v * 10.).round() / 10.)).collect();
        self.write(&format!(
            "{{\"at\":{clock},\"first\":{:.1},\"visible\":{:.1},\"gaps\":{gaps:?}}}",
            self.first, self.visible
        ))
    }
}
