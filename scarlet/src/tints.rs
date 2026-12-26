//! The Liquid Glass colours. One table (assets/tints.json) for both launchers; test/tints.test.js compares it with app/themes.css.
use crate::gl::{Color, Gpu};
use serde_json::Value;
use std::sync::OnceLock;

/// The colours of a theme that brings its own: Blue Crimson.
#[derive(PartialEq)]
pub struct Skin {
    pub sub: Color,
    pub ink: Color,
    /// A resting row or button, one that is chosen, and one that is switched on.
    pub rest: Color,
    pub chosen: Color,
    pub on: Color,
    /// The surface under focus and the light around it.
    pub focus: Color,
    pub halo: Color,
    pub accent: Color,
    /// The accent as text.
    pub kicker: Color,
    /// Black: nothing but true black, a warm white and thin lines; what has the focus has an outline (gl.rs `blacken`).
    pub black: bool,
}
/// The theme Black, after the menu of webos-quick-menu: pixels that are off, on an OLED.
pub const BLACK_SKIN: Skin = Skin {
    sub: [0.659, 0.643, 0.620, 1.],
    ink: [0.925, 0.906, 0.875, 1.],
    rest: [0.169, 0.165, 0.157, 1.],
    chosen: [0.290, 0.278, 0.267, 1.],
    on: [0.227, 0.216, 0.204, 1.],
    focus: [0.925, 0.906, 0.875, 1.],
    halo: [0., 0., 0., 0.],
    accent: [0.925, 0.906, 0.875, 1.],
    kicker: [0.659, 0.643, 0.620, 1.],
    black: true,
};
pub static BLACK: Look = Look { skin: Some(&BLACK_SKIN), ..PLAIN };
pub const CRIMSON: Skin = Skin {
    sub: [0.80, 0.84, 1., 0.74],
    ink: [0.043, 0.055, 0.133, 1.],
    rest: [0.72, 0.80, 1., 0.11],
    chosen: [0.357, 0.549, 1., 0.30],
    on: [0.247, 0.486, 1., 1.],
    focus: [0.965, 0.972, 1., 0.96],
    halo: [1., 0.18, 0.33, 0.42],
    accent: [1., 0.302, 0.416, 1.],
    kicker: [1., 0.478, 0.565, 1.],
    black: false,
};
/// What a coloured glass does with the picture behind it (ui.frag `stain`), and the colours of the parts that lie on it.
#[derive(Clone, Copy, PartialEq)]
pub struct Look {
    /// The brightest each channel can get, and the light added from above (its fourth number: how much is left at the bottom).
    pub mul: [f32; 3],
    pub add: [f32; 4],
    /// How much of the picture's own colour goes. Below 0 nothing is done: None, Classic and Midnight.
    pub gray: f32,
    /// The glass's border and lit lines.
    pub line: [f32; 3],
    /// Switched on, chosen, the page that is open.
    pub on: Option<Color>,
    /// The glass with no picture behind it.
    pub fill: [f32; 3],
    pub skin: Option<&'static Skin>,
}
pub const PLAIN: Look = Look { mul: [1.; 3], add: [0., 0., 0., 1.], gray: -1., line: [1.; 3], on: None, fill: [0.13; 3], skin: None };
pub static BLUE_CRIMSON: Look = Look { skin: Some(&CRIMSON), ..PLAIN };
/// Over a picture that may be white, second lines are white as well.
static CRIMSON_BRIGHT: Skin = Skin { sub: [1., 1., 1., 0.84], ..CRIMSON };
pub static BLUE_CRIMSON_BRIGHT: Look = Look { skin: Some(&CRIMSON_BRIGHT), ..PLAIN };

impl Look {
    /// Part of the way from `from` to this one, while a picture arrives under a panel.
    pub fn arriving(self, from: Look, k: f32) -> Look {
        if self.gray < 0. {
            return self;
        }
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let mut look = self;
        for i in 0..3 {
            look.mul[i] = mix(from.mul[i], self.mul[i])
        }
        for i in 0..4 {
            look.add[i] = mix(from.add[i], self.add[i])
        }
        look.gray = mix(from.gray, self.gray);
        look
    }
}
/// A colour of the viewer's choice: its look for a surface that may get `most` bright with `light` of the added colour, and
/// the flat colour for glass with no picture behind it.
pub struct Tint {
    pub look: Look,
    pub flat: Look,
}
pub fn of(cfg: &Value, most: f32, light: f32, low: f32) -> Option<Tint> {
    static TABLE: OnceLock<Value> = OnceLock::new();
    let table = TABLE.get_or_init(|| serde_json::from_str(include_str!("../assets/tints.json")).unwrap());
    let name = cfg["glassTint"].as_str()?;
    if name == "strength" {
        return None;
    }
    let tint = table.get(name)?;
    let strength = match cfg["glassTintStrength"].as_str() {
        Some(s @ ("light" | "strong")) => s,
        _ => "medium",
    };
    let rgb = |v: &Value| [0, 1, 2].map(|i| v[i].as_f64().unwrap_or(0.) as f32 / 255.);
    let [r, g, b] = rgb(&tint[strength][0]).map(|v| v * light);
    let [on_r, on_g, on_b] = rgb(&tint["on"]);
    let look = Look {
        mul: rgb(&tint[strength][1]).map(|v| v * most),
        add: [r, g, b, low],
        gray: table["strength"][strength].as_f64().unwrap_or(0.55) as f32,
        line: rgb(&tint["line"]),
        on: Some([on_r, on_g, on_b, 1.]),
        fill: rgb(&tint[strength][2]),
        skin: None,
    };
    let flat = Look { mul: PLAIN.mul, add: PLAIN.add, gray: 0., ..look };
    Some(Tint { look, flat })
}
impl Gpu {
    /// The light parts of the glass in its own colour.
    pub fn line(&self, alpha: f32) -> Color {
        let [r, g, b] = self.look.line;
        [r, g, b, alpha]
    }
    /// A resting button, a little fainter than `soft`.
    pub fn faint(&self) -> Color {
        self.look.skin.map_or(self.line(0.12), |s| s.rest)
    }
    /// The colour of progress bars and marks.
    pub fn accent(&self) -> Color {
        match self.look.skin {
            Some(skin) => skin.accent,
            None if self.midnight => [0.584, 0.906, 0.922, 1.],
            None => [1.; 4],
        }
    }
    /// A large thing that is switched on: the tint's colour, calmer than on its small round button.
    pub fn switched_on(&mut self, q: crate::gl::Rect, r: f32, usual: Color) {
        if let Some(skin) = self.look.skin.filter(|s| s.black) {
            self.rect(q, r, [0.086, 0.082, 0.078, 1.]);
            return self.outline(q, r, skin.chosen, 0.)
        }
        match self.look.on {
            Some([red, green, blue, _]) => {
                self.leaf_of(q, r, [red, green, blue, 0.45]);
                let line = self.line(0.40);
                self.outline(q, r, line, 0.)
            }
            None => self.leaf_of(q, r, usual),
        }
    }
    /// The light or shadow around what has the focus.
    pub fn halo(&mut self, q: crate::gl::Rect, r: f32, offset: f32, blur: f32, dark: f32) {
        match self.look.skin {
            // Rows and buttons lie close together: a small light stays clear of the edges of their list.
            Some(skin) => self.shadow_of(q, r, 0., if blur < 24. { 18. } else { 36. }, skin.halo),
            None => self.shadow(q, r, offset, blur, dark),
        }
    }
    /// Something switched on or chosen: `usual`, or the tint's own colour with a line around it.
    pub fn picked(&mut self, q: crate::gl::Rect, r: f32, usual: Color) {
        if let Some(skin) = self.look.skin {
            return self.rect(q, r, if usual[3] < 1. { skin.chosen } else { skin.on });
        }
        let Some(on) = self.look.on else {
            return self.rect(q, r, usual);
        };
        self.rect(q, r, on);
        let line = self.line(0.55);
        self.outline(q, r, line, 0.)
    }
}
