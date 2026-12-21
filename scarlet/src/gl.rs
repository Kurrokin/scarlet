//! GLES2 renderer. One text atlas, batched quads, two small blur passes per wallpaper.
use crate::decode::Pixels;
use fontdue::{Font, FontSettings, Metrics};
use std::{
    collections::HashMap,
    ffi::{c_void, CString},
    ptr,
};
type Id = u32;
type Color = [f32; 4];
pub type Rect = [f32; 4];
pub const WHITE: Color = [1., 1., 1., 1.];
pub const INK: Color = [0.07, 0.07, 0.08, 1.];
pub const SUB: Color = [0.95, 0.965, 1., 0.72];
pub const SOFT: Color = [1., 1., 1., 0.12];
// GLES2 accepts unsigned-short indices on every target. Share both corners
// on the diagonal and retain the original triangle order for alpha blending.
const BATCH: usize = 512;
const QUAD_FLOATS: usize = 4 * 16;
static INDICES: [u16; BATCH * 6] = {
    let mut indices = [0; BATCH * 6];
    let mut i = 0;
    while i < BATCH * 6 {
        indices[i] = (i / 6 * 4) as u16 + [0, 1, 2, 2, 1, 3][i % 6];
        i += 1;
    }
    indices
};
const TEX: u32 = 0x0de1;
const RGBA: u32 = 0x1908;
const ALPHA: u32 = 0x1906;
const FB: u32 = 0x8d40;
extern "C" {
    fn glCreateShader(t: Id) -> Id;
    fn glShaderSource(s: Id, n: i32, p: *const *const u8, l: *const i32);
    fn glCompileShader(s: Id);
    fn glGetShaderiv(s: Id, k: Id, v: *mut i32);
    fn glGetShaderInfoLog(s: Id, n: i32, l: *mut i32, b: *mut u8);
    fn glDeleteShader(s: Id);
    fn glCreateProgram() -> Id;
    fn glAttachShader(p: Id, s: Id);
    fn glBindAttribLocation(p: Id, i: Id, s: *const u8);
    fn glLinkProgram(p: Id);
    fn glGetProgramiv(p: Id, k: Id, v: *mut i32);
    fn glGetProgramInfoLog(p: Id, n: i32, l: *mut i32, b: *mut u8);
    fn glUseProgram(p: Id);
    fn glGetUniformLocation(p: Id, s: *const u8) -> i32;
    fn glUniform1i(loc: i32, v: i32);
    fn glUniform2f(loc: i32, x: f32, y: f32);
    fn glGenTextures(n: i32, t: *mut Id);
    fn glDeleteTextures(n: i32, t: *const Id);
    fn glActiveTexture(unit: Id);
    fn glBindTexture(t: Id, i: Id);
    fn glTexParameteri(t: Id, p: Id, v: i32);
    fn glPixelStorei(t: Id, v: i32);
    fn glTexImage2D(t: Id, l: i32, f: i32, w: i32, h: i32, b: i32, k: Id, d: Id, p: *const c_void);
    fn glTexSubImage2D(
        t: Id,
        l: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        k: Id,
        d: Id,
        p: *const c_void,
    );
    fn glEnableVertexAttribArray(i: Id);
    fn glVertexAttribPointer(i: Id, n: i32, f: Id, norm: u8, stride: i32, p: *const c_void);
    fn glDrawElements(t: Id, n: i32, kind: Id, indices: *const c_void);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glEnable(t: Id);
    fn glDisable(t: Id);
    fn glBlendFunc(a: Id, b: Id);
    fn glBlendFuncSeparate(src: Id, dst: Id, src_a: Id, dst_a: Id);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: Id);
    fn glScissor(x: i32, y: i32, w: i32, h: i32);
    fn glGenFramebuffers(n: i32, i: *mut Id);
    fn glBindFramebuffer(t: Id, i: Id);
    fn glFramebufferTexture2D(t: Id, a: Id, tt: Id, i: Id, l: i32);
    fn glCheckFramebufferStatus(t: Id) -> Id;
}
unsafe fn program(fragment: &str) -> Result<Id, String> {
    let p = glCreateProgram();
    for (kind, src) in [(0x8b31, include_str!("ui.vert")), (0x8b30, fragment)] {
        let s = glCreateShader(kind);
        glShaderSource(s, 1, &src.as_ptr(), &(src.len() as i32));
        glCompileShader(s);
        let mut ok = 0;
        glGetShaderiv(s, 0x8b81, &mut ok);
        if ok == 0 {
            let mut log = [0; 1024];
            glGetShaderInfoLog(s, 1024, ptr::null_mut(), log.as_mut_ptr());
            return Err(String::from_utf8_lossy(&log).trim_matches('\0').into());
        }
        glAttachShader(p, s);
        glDeleteShader(s);
    }
    for (i, name) in ["position", "uv", "box", "tint", "material"]
        .iter()
        .enumerate()
    {
        let k = CString::new(*name).unwrap();
        glBindAttribLocation(p, i as Id, k.as_ptr().cast())
    }
    glLinkProgram(p);
    let mut ok = 0;
    glGetProgramiv(p, 0x8b82, &mut ok);
    if ok == 0 {
        let mut log = [0; 1024];
        glGetProgramInfoLog(p, 1024, ptr::null_mut(), log.as_mut_ptr());
        return Err(String::from_utf8_lossy(&log).trim_matches('\0').into());
    }
    glUseProgram(p);
    glUniform1i(glGetUniformLocation(p, c"picture".as_ptr().cast()), 0);
    glUniform1i(glGetUniformLocation(p, c"glass".as_ptr().cast()), 1);
    Ok(p)
}
fn texture(w: u32, h: u32, format: Id, pixels: Option<&[u8]>) -> Id {
    unsafe {
        let mut tex = 0;
        glGenTextures(1, &mut tex);
        glBindTexture(TEX, tex);
        for (key, v) in [
            (0x2800, 0x2601),
            (0x2801, 0x2601),
            (0x2802, 0x812f),
            (0x2803, 0x812f),
        ] {
            glTexParameteri(TEX, key, v)
        }
        glTexImage2D(
            TEX,
            0,
            format as i32,
            w as i32,
            h as i32,
            0,
            format,
            0x1401,
            pixels.map_or(ptr::null(), |b| b.as_ptr().cast()),
        );
        tex
    }
}
#[derive(Clone, Copy)]
struct Entry {
    tex: Id,
    w: u32,
    h: u32,
    used: u64,
}
impl Entry {
    fn bytes(self) -> usize {
        (self.w * self.h * 4) as usize
    }
}
pub struct Gpu {
    ui: Id,
    blur: Id,
    fbo: Id,
    blur_tex: [Id; 2],
    drawer_tex: Id,
    pub drawer_valid: bool,
    drawer_pass: bool,
    atlas: Id,
    icons: Id,
    selected: Id,
    vertices: Vec<f32>,
    fonts: Vec<Font>,
    face: usize,
    dm_sans: usize,
    glyphs: HashMap<(char, u16, usize), (Metrics, Rect)>,
    pen: [usize; 3],
    images: HashMap<String, Entry>,
    used: usize,
    serial: u64,
    wall: Option<Entry>,
    display: [i32; 2],
    pub liquid: bool,
    pub midnight: bool,
    pub shade: f32,
    pub tint: Color,
    pub alpha: f32,
}
impl Gpu {
    pub fn new(display: [i32; 2]) -> Result<Self, String> {
        let fallback = Font::from_bytes(
            include_bytes!("../assets/DMSans.ttf") as &[u8],
            FontSettings::default(),
        )
        .map_err(|e| e.to_string())?;
        let glyphs = crate::decode::decode(include_bytes!("../assets/icons.png"), 512, 1024)
            .ok_or("Invalid Aurora icons")?;
        let alpha: Vec<u8> = glyphs
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect();
        let mut fonts = vec![];
        for path in [
            "/usr/share/fonts/LG_Smart_UI-Regular.ttf",
            "/usr/share/fonts/LGSmartUI.ttf",
            "/usr/share/fonts/Roboto-Regular.ttf",
        ] {
            if let Ok(data) = std::fs::read(path) {
                if let Ok(font) = Font::from_bytes(data, FontSettings::default()) {
                    fonts.push(font);
                    break;
                }
            }
        }
        let dm_sans = fonts.len();
        fonts.push(fallback);
        fonts.push(
            Font::from_bytes(
                include_bytes!("../assets/Outfit.ttf") as &[u8],
                FontSettings::default(),
            )
            .map_err(|e| e.to_string())?,
        );
        for name in ["LG_Smart_UI_Dingbat", "LG_Smart_UI_AR_HE_TH-Regular"] {
            if let Ok(data) = std::fs::read(format!("/usr/share/fonts/{name}.ttf")) {
                if let Ok(font) = Font::from_bytes(data, FontSettings::default()) {
                    fonts.push(font)
                }
            }
        }
        unsafe {
            glPixelStorei(0xcf5, 1);
            glActiveTexture(0x84c0);
            let blur = program(include_str!("blur.frag"))?;
            let ui = program(include_str!("ui.frag"))?;
            let atlas = texture(1024, 1024, ALPHA, None);
            let blur_tex = [texture(160, 90, RGBA, None), texture(160, 90, RGBA, None)];
            let mut fbo = 0;
            glGenFramebuffers(1, &mut fbo);
            for i in 0..5 {
                glEnableVertexAttribArray(i)
            }
            glEnable(0xbe2);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
            let mut g = Self {
                ui,
                blur,
                fbo,
                blur_tex,
                drawer_tex: 0,
                drawer_pass: false,
                drawer_valid: false,
                atlas,
                icons: texture(glyphs.w, glyphs.h, ALPHA, Some(&alpha)),
                selected: atlas,
                vertices: Vec::with_capacity(QUAD_FLOATS * BATCH),
                fonts,
                face: 0,
                dm_sans,
                glyphs: HashMap::new(),
                pen: [1, 1, 0],
                images: HashMap::new(),
                used: 0,
                serial: 0,
                wall: None,
                display,
                liquid: true,
                midnight: false,
                shade: 0.5,
                tint: [0.19, 0.19, 0.2, 1.],
                alpha: 1.,
            };
            g.bake()?;
            Ok(g)
        }
    }
    pub fn flush(&mut self) {
        if self.vertices.is_empty() {
            return;
        }
        unsafe {
            glBindTexture(TEX, self.selected);
            for (i, (n, start)) in [(2, 0), (2, 2), (4, 4), (4, 8), (4, 12)]
                .into_iter()
                .enumerate()
            {
                glVertexAttribPointer(
                    i as Id,
                    n,
                    0x1406,
                    0,
                    64,
                    self.vertices.as_ptr().add(start).cast(),
                )
            }
            let count = self.vertices.len() / QUAD_FLOATS * 6;
            glDrawElements(4, count as i32, 0x1403, INDICES.as_ptr().cast());
        }
        self.vertices.clear()
    }
    fn quad(&mut self, rect: Rect, uv: Rect, mut color: Color, params: Rect, tex: Id) {
        if self.vertices.len() == BATCH * QUAD_FLOATS {
            self.flush();
        }
        if tex != 0 && self.selected != tex {
            self.flush();
            self.selected = tex
        }
        let [x, y, w, h] = rect;
        color[3] *= self.alpha;
        for (a, b) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)] {
            self.vertices.extend_from_slice(&[
                x + a * w,
                y + b * h,
                uv[0] + a * uv[2],
                uv[1] + b * uv[3],
                (a - 0.5) * w,
                (b - 0.5) * h,
                w * 0.5,
                h * 0.5,
            ]);
            self.vertices.extend_from_slice(&color);
            self.vertices.extend_from_slice(&params)
        }
    }
    pub fn rect(&mut self, q: Rect, r: f32, c: Color) {
        self.quad(q, [0., 0., 1., 1.], c, [r, 0., 0., 0.], 0)
    }
    // Draw the falloff from the same rounded rectangle as the surface. One
    // batched quad, with no additional texture or full-screen blur pass.
    pub fn shadow(
        &mut self,
        [x, y, w, h]: Rect,
        radius: f32,
        offset: f32,
        blur: f32,
        opacity: f32,
    ) {
        self.quad(
            [x - blur, y + offset - blur, w + 2. * blur, h + 2. * blur],
            [0.; 4],
            [0., 0., 0., opacity],
            [radius + blur, 10., blur, 0.],
            0,
        );
    }
    pub fn glass(&mut self, q: Rect, r: f32) {
        if self.midnight {
            self.rect(q, r, [61. / 255., 62. / 255., 70. / 255., 1.]);
            if q[2] > 2. && q[3] > 2. {
                self.rect(
                    [q[0] + 1., q[1] + 1., q[2] - 2., q[3] - 2.],
                    (r - 1.).max(0.),
                    [29. / 255., 30. / 255., 40. / 255., 1.],
                );
            }
            return;
        }
        self.quad(
            q,
            [0., 0., 1., 1.],
            self.tint,
            [r, 3., if self.liquid { 0.22 } else { 0.12 }, self.shade],
            0,
        )
    }
    pub fn clip(&mut self, area: Option<Rect>) {
        self.flush();
        unsafe {
            if let Some([x, y, w, h]) = area {
                if self.drawer_pass {
                    glEnable(0xc11);
                    glScissor(
                        (x - 1452.) as i32,
                        (1052. - y - h) as i32,
                        w as i32,
                        h as i32,
                    );
                    return;
                }
                let a = self.display[0] as f32 / 1920.;
                let b = self.display[1] as f32 / 1080.;
                glEnable(0xc11);
                glScissor(
                    (x * a) as i32,
                    ((1080. - y - h) * b) as i32,
                    (w * a) as i32,
                    (h * b) as i32,
                )
            } else {
                glDisable(0xc11)
            }
        }
    }
    fn base(&mut self) {
        let full = [0., 0., 1920., 1080.];
        if let Some(e) = self.wall {
            self.draw_image(e, full, 0., true)
        } else {
            self.quad(full, [0., 0., 1., 1.], WHITE, [0., 4., 0., 0.], 0)
        }
    }
    pub fn shade_banner(&mut self, bounds: Rect, featured: bool) {
        self.quad(
            bounds,
            [0., 0., 1., 1.],
            [0.045, 0.045, 0.045, 1.],
            [0., 9., 0., featured as u8 as f32],
            0,
        )
    }
    pub fn episode_scrim(&mut self) {
        self.quad(
            [0., 0., 1920., 1080.],
            [0., 0., 1., 1.],
            WHITE,
            [0., 13., 0., 0.],
            0,
        );
    }
    pub fn loading_ring(&mut self, center: [f32; 2], phase: f32, color: Color) {
        self.quad(
            [center[0] - 20., center[1] - 20., 40., 40.],
            [0., 0., 1., 1.],
            color,
            [0., 14., phase.cos(), phase.sin()],
            0,
        )
    }
    pub fn player_shade(&mut self, wheel: bool) {
        // Only the two edge strips need shading during ordinary playback.
        let mut strip = |q, kind| {
            self.quad(
                q,
                [0., 0., 1., 1.],
                [0.024, 0.027, 0.047, 1.],
                [0., 12., 0., kind],
                0,
            )
        };
        if wheel {
            strip([0., 0., 1920., 1080.], 2.)
        } else {
            strip([0., 0., 1920., 201.], 0.);
            strip([0., 833., 1920., 247.], 1.)
        }
    }
    pub fn video(&mut self) {
        self.flush();
        self.begin_opaque();
        unsafe {
            glClearColor(0., 0., 0., 0.);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
            glClear(0x4000)
        }
    }
    pub fn night(&mut self) {
        self.flush();
        self.alpha = 1.;
        unsafe {
            glClearColor(0., 0., 0., 1.);
            glClear(0x4000);
            glBlendFunc(0x302, 1)
        }
    }
    pub fn spark(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.quad(
            [x - w, y - h, 2. * w, 2. * h],
            [0., 0., 1., 1.],
            c,
            [0., 8., 0., 0.],
            0,
        )
    }
    pub fn finish_night(&mut self) {
        self.flush();
        unsafe { glBlendFuncSeparate(0x302, 0x303, 1, 0x303) }
    }
    pub fn begin_opaque(&mut self) {
        self.serial += 1;
        self.alpha = 1.;
    }
    pub fn begin(&mut self) {
        self.begin_opaque();
        if self.midnight {
            self.rect(
                [0., 0., 1920., 1080.],
                0.,
                [12. / 255., 13. / 255., 19. / 255., 1.],
            );
            return;
        }
        if let Some(wall) = self.wall {
            self.image_mode(
                wall,
                [0., 0., 1920., 1080.],
                true,
                [0., 11., 0., if self.liquid { 1. } else { 0. }],
            );
            return;
        }
        self.base();
        self.quad(
            [0., 0., 1920., 1080.],
            [0., 0., 1., 1.],
            [0., 0., 0., 1.],
            [0., if self.liquid { 6. } else { 5. }, 0., 0.],
            0,
        );
    }
    // The layer is exactly the drawer's area, not a full 1080p framebuffer.
    // Preserve absolute wallpaper UVs with a translated viewport.
    pub fn start_drawer(&mut self) -> bool {
        self.flush();
        unsafe {
            if self.drawer_tex == 0 {
                self.drawer_tex = texture(440, 1024, RGBA, None);
            }
            glBindFramebuffer(FB, self.fbo);
            glFramebufferTexture2D(FB, 0x8ce0, TEX, self.drawer_tex, 0);
            if glCheckFramebufferStatus(FB) != 0x8cd5 {
                glBindFramebuffer(FB, 0);
                return false;
            }
            glViewport(-1452, -28, 1920, 1080);
            glClearColor(0., 0., 0., 0.);
            glClear(0x4000);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
            self.selected = self.atlas;
        }
        self.drawer_pass = true;
        self.alpha = 1.;
        true
    }
    pub fn end_drawer(&mut self) {
        self.flush();
        unsafe {
            glBindFramebuffer(FB, 0);
            glViewport(0, 0, self.display[0], self.display[1]);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
        }
        self.drawer_pass = false;
        self.drawer_valid = true;
    }
    pub fn draw_drawer(&mut self, x: f32, alpha: f32) {
        self.flush();
        self.alpha = alpha;
        unsafe {
            glBlendFunc(1, 0x303);
        }
        self.quad(
            [x, 28., 440., 1024.],
            [0., 1., 1., -1.],
            WHITE,
            [0., 7., 0., 0.],
            self.drawer_tex,
        );
        self.flush();
        unsafe {
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
        }
        self.selected = self.atlas;
        self.alpha = 1.;
    }
    fn bake(&mut self) -> Result<(), String> {
        self.drawer_valid = false;
        unsafe {
            self.flush();
            let saved = self.alpha;
            self.alpha = 1.;
            glActiveTexture(0x84c1);
            glBindTexture(TEX, 0);
            glActiveTexture(0x84c0);
            glDisable(0xbe2);
            glViewport(0, 0, 160, 90);
            glBindFramebuffer(FB, self.fbo);
            for pass in 0..3 {
                glFramebufferTexture2D(FB, 0x8ce0, TEX, self.blur_tex[pass % 2], 0);
                if glCheckFramebufferStatus(FB) != 0x8cd5 {
                    glBindFramebuffer(FB, 0);
                    return Err("Glass framebuffer unavailable".into());
                }
                if pass == 0 {
                    self.selected = self.atlas;
                    self.base()
                } else {
                    glUseProgram(self.blur);
                    let loc = glGetUniformLocation(self.blur, c"stepSize".as_ptr().cast());
                    if pass == 1 {
                        glUniform2f(loc, 1.15 / 160., 0.)
                    } else {
                        glUniform2f(loc, 0., 1.15 / 90.)
                    }
                    self.quad(
                        [0., 0., 1920., 1080.],
                        [0., 1., 1., -1.],
                        WHITE,
                        [0.; 4],
                        self.blur_tex[1 - pass % 2],
                    )
                }
                self.flush();
            }
            glBindFramebuffer(FB, 0);
            glViewport(0, 0, self.display[0], self.display[1]);
            glEnable(0xbe2);
            glUseProgram(self.ui);
            glActiveTexture(0x84c1);
            glBindTexture(TEX, self.blur_tex[0]);
            glActiveTexture(0x84c0);
            self.selected = self.atlas;
            self.alpha = saved;
            Ok(())
        }
    }
    pub fn clear_wall(&mut self) -> Result<(), String> {
        if let Some(old) = self.wall.take() {
            unsafe { glDeleteTextures(1, &old.tex) }
            self.bake()?
        }
        Ok(())
    }
    pub fn upload(&mut self, key: String, p: Pixels, wall: bool) -> Result<(), String> {
        self.flush();
        self.drawer_valid = false;
        let e = Entry {
            tex: texture(p.w, p.h, RGBA, Some(&p.rgba)),
            w: p.w,
            h: p.h,
            used: self.serial,
        };
        if wall {
            if let Some(old) = self.wall.replace(e) {
                unsafe { glDeleteTextures(1, &old.tex) }
            }
            return self.bake();
        }
        if let Some(old) = self.images.insert(key, e) {
            self.used -= old.bytes();
            unsafe { glDeleteTextures(1, &old.tex) }
        }
        self.used += e.bytes();
        while self.used > 20 * 1024 * 1024 || self.images.len() > 96 {
            let id = self
                .images
                .iter()
                .min_by_key(|(_, e)| e.used)
                .unwrap()
                .0
                .clone();
            let old = self.images.remove(&id).unwrap();
            self.used -= old.bytes();
            unsafe { glDeleteTextures(1, &old.tex) }
        }
        Ok(())
    }
    fn draw_image(&mut self, e: Entry, q: Rect, r: f32, cover: bool) {
        self.image_mode(e, q, cover, [r, 1., 0., 0.])
    }
    fn image_mode(&mut self, e: Entry, mut q: Rect, cover: bool, options: Rect) {
        let ratio = (e.w as f32 / e.h as f32) / (q[2] / q[3]);
        let mut uv = [0., 0., 1., 1.];
        if cover {
            if ratio > 1. {
                uv[2] = 1. / ratio;
                uv[0] = (1. - uv[2]) / 2.
            } else {
                uv[3] = ratio;
                uv[1] = (1. - ratio) / 2.
            }
        } else if ratio > 1. {
            q[1] += q[3] * (1. - 1. / ratio) / 2.;
            q[3] /= ratio
        } else {
            q[0] += q[2] * (1. - ratio) / 2.;
            q[2] *= ratio
        }
        self.quad(q, uv, WHITE, options, e.tex)
    }
    pub fn avatar(&mut self, face: &str, q: Rect, px: u16) {
        if face.chars().count() == 1 && crate::service::FACES.contains(face) {
            let size = px as f32 * 1.16;
            if self.image(
                &format!("@face:{face}"),
                [
                    q[0] + (q[2] - size) / 2.,
                    q[1] + (q[3] - size) / 2.,
                    size,
                    size,
                ],
                0.,
                false,
            ) {
                return;
            }
        }
        self.text(face, q, px, WHITE, true);
    }
    pub fn cached(&self, k: &str) -> bool {
        self.images.contains_key(k)
    }
    pub fn image(&mut self, key: &str, q: Rect, r: f32, cover: bool) -> bool {
        if let Some(e) = self.images.get_mut(key) {
            e.used = self.serial;
            let tex = *e;
            if key == "@youtube" {
                let side = 1. / 1.18;
                let inset = (1. - side) * 0.5;
                self.quad(
                    q,
                    [inset, inset, side, side],
                    WHITE,
                    [r, 1., 0., 0.],
                    tex.tex,
                );
            } else {
                self.draw_image(tex, q, r, cover);
            }
            true
        } else {
            false
        }
    }
    pub fn select_font(&mut self, name: &str) {
        let face = match name {
            "DM Sans" => self.dm_sans,
            "Outfit" => self.dm_sans + 1,
            _ => 0,
        };
        if self.face != face {
            self.drawer_valid = false;
            self.face = face
        }
    }
    fn glyph(&mut self, c: char, size: u16) -> (Metrics, Rect) {
        if let Some(g) = self.glyphs.get(&(c, size, self.face)) {
            return *g;
        }
        let font = if self.fonts[self.face].has_glyph(c) {
            &self.fonts[self.face]
        } else {
            self.fonts
                .iter()
                .find(|f| f.has_glyph(c))
                .unwrap_or(&self.fonts[0])
        };
        let (m, b) = font.rasterize(c, size as f32);
        if self.pen[0] + m.width + 2 > 1024 {
            self.pen = [1, self.pen[1] + self.pen[2] + 2, 0]
        }
        if self.pen[1] + m.height + 2 > 1024 {
            self.flush();
            self.glyphs.clear();
            self.pen = [1, 1, 0];
        }
        let [x, y, _] = self.pen;
        self.pen[0] += m.width + 2;
        self.pen[2] = self.pen[2].max(m.height);
        if !b.is_empty() {
            unsafe {
                glBindTexture(TEX, self.atlas);
                glTexSubImage2D(
                    TEX,
                    0,
                    x as i32,
                    y as i32,
                    m.width as i32,
                    m.height as i32,
                    ALPHA,
                    0x1401,
                    b.as_ptr().cast(),
                )
            }
        }
        let uv = [
            x as f32 / 1024.,
            y as f32 / 1024.,
            m.width as f32 / 1024.,
            m.height as f32 / 1024.,
        ];
        self.glyphs.insert((c, size, self.face), (m, uv));
        (m, uv)
    }
    pub fn icon(&mut self, name: &str, q: Rect, color: Color) {
        let Ok(i) = crate::icons::ICONS.binary_search(&name) else {
            return;
        };
        let height = crate::icons::ICONS.len().div_ceil(8) as f32 * 64.;
        self.quad(
            q,
            [
                ((i % 8) * 64 + 2) as f32 / 512.,
                ((i / 8) * 64 + 2) as f32 / height,
                60. / 512.,
                60. / height,
            ],
            color,
            [0., 2., 0., 0.],
            self.icons,
        )
    }
    // Scale the five cached glyphs as a group. Re-rasterizing a font on
    // every scale step would make the startup animation unnecessarily heavy.
    pub fn greeting(&mut self, enter: f32, opacity: f32) {
        let grey = 13. / 255. * 0.45;
        self.quad(
            [0., 0., 1920., 1080.],
            [0., 0., 1., 1.],
            [grey, grey, grey, opacity],
            [0., 3., 0., 0.45],
            0,
        );
        let scale = 0.96 + enter * 0.04;
        let width = self.measure("hello", 170) + 16.;
        let mut x = 960. - scale * width * 0.5;
        let y = 540. + 24. * (1. - enter) + 170. * 0.34 * scale;
        for c in "hello".chars() {
            let (m, uv) = self.glyph(c, 170);
            self.quad(
                [
                    x + m.xmin as f32 * scale,
                    y - (m.ymin as f32 + m.height as f32) * scale,
                    m.width as f32 * scale,
                    m.height as f32 * scale,
                ],
                uv,
                [1., 1., 1., opacity * enter],
                [0., 2., 0., 0.],
                self.atlas,
            );
            x += (m.advance_width + 4.) * scale;
        }
    }
    pub fn measure(&mut self, text: &str, size: u16) -> f32 {
        text.chars()
            .take(256)
            .map(|c| self.glyph(c, size).0.advance_width)
            .sum::<f32>()
            .ceil()
    }
    pub fn text(&mut self, text: &str, q: Rect, size: u16, col: Color, center: bool) {
        let mut x = q[0];
        let mut len = 0.;
        let mut count = 0;
        let mut truncated = false;
        for c in text.chars().take(256) {
            let m = self.glyph(c, size).0;
            if len + m.advance_width > q[2] {
                let dots = self.glyph('…', size).0.advance_width;
                if dots <= q[2] {
                    truncated = true;
                    len = dots;
                    count = 0;
                    for prev in text.chars().take(256) {
                        let w = self.glyph(prev, size).0.advance_width;
                        if len + w > q[2] {
                            break;
                        }
                        len += w;
                        count += 1;
                    }
                }
                break;
            }
            len += m.advance_width;
            count += 1
        }
        if center {
            x += ((q[2] - len) * 0.5).round()
        }
        let y = (q[1] + q[3] * 0.5 + size as f32 * 0.34).round();
        for c in text.chars().take(count).chain(truncated.then_some('…')) {
            let (m, uv) = self.glyph(c, size);
            if m.width > 0 {
                self.quad(
                    [
                        x.round() + m.xmin as f32,
                        y - m.ymin as f32 - m.height as f32,
                        m.width as f32,
                        m.height as f32,
                    ],
                    uv,
                    col,
                    [0., 2., 0., 0.],
                    self.atlas,
                )
            }
            x += m.advance_width;
        }
    }
}
