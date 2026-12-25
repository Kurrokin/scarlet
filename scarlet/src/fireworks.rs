//! Aurora's ballistic fireworks, using an additive GLES pass and no retained trails.
use super::*;
use std::f32::consts::TAU;
const PALETTE: [[f32; 3]; 8] = [
    [1., 0., 0.],
    [1., 0.5, 0.],
    [1., 0.833, 0.],
    [0., 1., 0.],
    [0., 0.833, 1.],
    [0., 0.333, 1.],
    [0.667, 0., 1.],
    [1., 0., 0.667],
];
struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.next() >> 8) as f32 / 16777216.
    }
    fn hue(&mut self) -> [f32; 3] {
        PALETTE[(self.next() & 7) as usize]
    }
}
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    age: f32,
    r: f32,
    color: [f32; 3],
    twinkle: bool,
}
impl Particle {
    fn draw(&self, g: &mut Gpu, r: f32, h: f32, a: f32) {
        let [red, green, blue] = self.color;
        g.spark(self.x, self.y, r, h, [red, green, blue, a]);
    }
}
pub(super) struct Sky {
    pub token: String,
    pub ready: bool,
    /// When it came over the page: that goes dark first.
    pub since: Option<Instant>,
    rng: Random,
    rockets: Vec<Particle>,
    sparks: Vec<Particle>,
    speed: f32,
    gap: [f32; 2],
    pair: f32,
    next: Option<Instant>,
}
impl Sky {
    pub(super) fn new(token: &str, name: &str) -> Self {
        let (speed, gap, pair) = match name {
            "off" => (0., [0., 0.], 0.),
            "calm" => (0.45, [1.3, 2.4], 0.),
            "normal" => (1., [0.5, 1.3], 0.2),
            "lively" => (1.15, [0.28, 0.85], 0.4),
            _ => (0.62, [0.6, 1.4], 0.),
        };
        let seed = u32::from_str_radix(token.get(..8).unwrap_or(""), 16)
            .unwrap_or(42)
            .max(1);
        Self {
            token: token.into(),
            ready: false,
            since: None,
            rng: Random(seed),
            rockets: Vec::with_capacity(8),
            sparks: Vec::with_capacity(384),
            speed,
            gap,
            pair,
            next: Some(Instant::now()),
        }
    }
    pub(super) fn due(&self) -> bool {
        self.ready && self.speed > 0. && self.next.is_some_and(|t| t <= Instant::now())
    }
    fn launch(&mut self) {
        let r = &mut self.rng;
        self.rockets.push(Particle {
            x: r.range(192., 1728.),
            y: r.range(237.6, 993.6),
            vx: r.range(-20., 20.),
            vy: r.range(-330., -220.),
            life: 1.2,
            age: 0.,
            color: r.hue(),
            r: 3.,
            twinkle: false,
        });
    }
    fn burst(&mut self, p: Particle) {
        let rng = &mut self.rng;
        let n = 34 + rng.next() % 22;
        let ring = rng.range(0., 1.) < 0.3;
        let hue = rng.hue();
        for i in 0..n {
            let angle = (i as f32 / n as f32) * TAU + rng.range(-0.06, 0.06);
            let v = if ring { 120. } else { rng.range(25., 135.) };
            self.sparks.push(Particle {
                x: p.x,
                y: p.y,
                vx: v * angle.cos(),
                vy: v * angle.sin(),
                life: rng.range(0.9, 1.5),
                age: 0.,
                color: if rng.range(0., 1.) < 0.25 {
                    hue
                } else {
                    p.color
                },
                r: rng.range(2., 3.4),
                twinkle: rng.range(0., 1.) < 0.3,
            });
        }
    }
    fn delay(&mut self) {
        self.next = Some(
            Instant::now() + Duration::from_secs_f32(self.rng.range(self.gap[0], self.gap[1])),
        );
    }
    pub(super) fn draw(&mut self, g: &mut Gpu, dt: f32) -> bool {
        g.night();
        if self.due() {
            self.launch();
            if self.pair > 0. {
                if self.rng.range(0., 1.) < self.pair {
                    self.launch()
                }
                self.delay()
            } else {
                self.next = None
            }
        }
        let dt = dt.min(0.05) * self.speed;
        let drag = 0.982_f32.powf(dt * 60.);
        for i in (0..self.rockets.len()).rev() {
            let p = &mut self.rockets[i];
            p.age += dt;
            p.vy += 420. * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.draw(g, 3., 5., 0.9);
            if p.vy > -40. || p.age > p.life {
                let rocket = self.rockets.swap_remove(i);
                self.burst(rocket)
            }
        }
        let rng = &mut self.rng;
        self.sparks.retain_mut(|s| {
            s.age += dt;
            if s.age > s.life {
                return false;
            }
            s.vx *= drag;
            s.vy = s.vy * drag + 70. * dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            if !s.twinkle || rng.range(0., 1.) >= 0.3 {
                let k = 1. - s.age / s.life;
                let r = s.r * (0.6 + k * 0.6);
                s.draw(g, r, r, k)
            }
            true
        });
        g.finish_night();
        let moving = !self.rockets.is_empty() || !self.sparks.is_empty();
        if !moving && self.next.is_none() {
            self.delay()
        }
        moving
    }
}
impl Shell {
    /// How dark the page is while the fireworks come and go (0.4 s), and None in between.
    pub(super) fn dusk(&mut self) -> Option<f32> {
        let share = |at: Instant| at.elapsed().as_secs_f32() / 0.4;
        if let Some(sky) = self.sky.as_mut().filter(|s| s.ready) {
            let t = share(*sky.since.get_or_insert_with(Instant::now));
            return (t < 1.).then_some(t);
        }
        let t = share(self.dawn?);
        if t >= 1. {
            self.dawn = None;
            return None;
        }
        Some(1. - t)
    }
    pub fn sleeping(&self) -> bool {
        self.sky.as_ref().is_some_and(|s| s.ready)
    }
    pub fn stop_saver(&mut self) -> bool {
        let Some(s) = self.sky.take() else {
            return false;
        };
        if s.ready {
            self.dawn = Some(Instant::now())
        }
        self.request(
            "saver-stop",
            "/screensaver",
            Some(json!({"native":true,"showing":false,"token":s.token})),
        );
        true
    }
    /// A press on the dark screen only brings the page back. One that comes while the fireworks are still on their way is a press like any
    /// other: nothing on the screen would say that it was lost.
    pub fn wake(&mut self) -> bool {
        let dark = self.sleeping();
        self.stop_saver();
        if dark {
            // The pointer was put away with the page.
            self.settle_pointer()
        }
        dark
    }
    pub(super) fn start_saver(&mut self, v: &Value) {
        let token = strv(&v["token"]);
        if token.len() != 16 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return;
        }
        self.cancel_press();
        self.sky = Some(Sky::new(token, strv(&v["speed"])));
        self.request(
            &format!("saver-{token}"),
            "/screensaver",
            Some(json!({"native":true,"showing":true,"token":token})),
        );
    }
}
