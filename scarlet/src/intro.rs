//! Once per cold start, using the same timing and easing as #intro in themes.css.
use super::*;
pub(super) enum Intro {
    Waiting,
    Playing { start: Instant, fade: Instant },
    Done,
}

fn curve(t: f32, a: f32, b: f32) -> f32 {
    let u = 1. - t;
    t * (3. * u * (u * a + t * b) + t * t)
}
fn ease(x: f32, p: [f32; 4]) -> f32 {
    if x <= 0. || x >= 1. {
        return x.clamp(0., 1.);
    }
    let (mut left, mut right) = (0., 1.);
    for _ in 0..13 {
        let t = (left + right) * 0.5;
        if curve(t, p[0], p[2]) < x {
            left = t;
        } else {
            right = t;
        }
    }
    curve((left + right) * 0.5, p[1], p[3])
}

impl Intro {
    pub(super) fn configure(&mut self, enabled: bool) {
        if !enabled {
            *self = Self::Done;
        } else if matches!(self, Self::Waiting) {
            let start = Instant::now();
            *self = Self::Playing {
                start,
                fade: start + Duration::from_millis(2600),
            };
        }
    }
    pub(super) fn draw(&mut self, g: &mut Gpu) -> bool {
        let Self::Playing { start, fade } = *self else {
            return false;
        };
        let now = Instant::now();
        let out = now.saturating_duration_since(fade).as_secs_f32() / 0.8;
        if out >= 1. {
            *self = Self::Done;
            return false;
        }
        let enter = ease((now - start).as_secs_f32() / 1.3, [0.2, 0.8, 0.2, 1.]);
        g.greeting(enter, 1. - ease(out, [0.25, 0.1, 0.25, 1.]));
        true
    }
}
impl Shell {
    pub fn dismiss_intro(&mut self) -> bool {
        let now = Instant::now();
        match &mut self.intro {
            Intro::Waiting => {
                self.intro = Intro::Done;
                false
            }
            Intro::Playing { fade, .. } if now < *fade => {
                *fade = now;
                true
            }
            _ => false,
        }
    }
}

#[cfg(feature = "diagnostics")]
pub(super) fn check(s: &mut Shell, g: &mut Gpu) {
    let mut intro = Intro::Waiting;
    intro.configure(false);
    intro.configure(true);
    assert!(!intro.draw(g));
    s.intro.configure(true);
    if let Intro::Playing { start, .. } = &mut s.intro {
        *start -= Duration::from_millis(1450);
    }
    g.begin();
    assert!(s.intro.draw(g));
    g.flush();
    assert!(s.dismiss_intro());
    assert!(!s.dismiss_intro());
    if let Intro::Playing { fade, .. } = &mut s.intro {
        *fade -= Duration::from_secs(1);
    }
    assert!(!s.intro.draw(g));
    s.intro.configure(true);
    assert!(!s.intro.draw(g));
}
