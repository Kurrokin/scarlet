//! GLES2 renderer. One text atlas, batched quads, two small blur passes per wallpaper.
use std::time::Instant;
use crate::decode::Pixels;
use crate::tints::{Look, PLAIN};
use crate::faces::Face;
use fontdue::Metrics;
use std::{
    collections::HashMap,
    ffi::{c_void, CString},
    ptr,
};
type Id = u32;
pub type Color = [f32; 4];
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
    fn glUniform1f(at: i32, v: f32);
    fn glGetUniformLocation(p: Id, s: *const u8) -> i32;
    fn glGetString(k: Id) -> *const u8;
    fn glGetError() -> Id;
    fn glUniform1i(loc: i32, v: i32);
    fn glUniform2f(loc: i32, x: f32, y: f32);
    fn glUniform3f(loc: i32, x: f32, y: f32, z: f32);
    fn glUniform4f(loc: i32, x: f32, y: f32, z: f32, w: f32);
    fn glGenTextures(n: i32, t: *mut Id);
    fn glCopyTexImage2D(t: Id, level: i32, format: Id, x: i32, y: i32, w: i32, h: i32, border: i32);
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
/// The compiled shaders of the last start, beside the program: compiling them takes a third of a second and longer on a TV that
/// is still starting. They only count for the same source and the same graphics driver; anything else compiles as ever.
struct Shaders {
    file: std::path::PathBuf,
    kept: HashMap<u64, (Id, Vec<u8>)>,
    key: u64,
    fresh: bool,
}
type GetBinary = unsafe extern "C" fn(Id, i32, *mut i32, *mut Id, *mut u8);
type PutBinary = unsafe extern "C" fn(Id, Id, *const u8, i32);
pub fn fnv(seed: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(seed ^ 0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}
impl Shaders {
    unsafe fn functions() -> Option<(GetBinary, PutBinary)> {
        let find = |name: &std::ffi::CStr| {
            let f = libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr().cast());
            if !f.is_null() {
                return f;
            }
            let ask = libc::dlsym(libc::RTLD_DEFAULT, c"eglGetProcAddress".as_ptr().cast());
            if ask.is_null() {
                return ask;
            }
            std::mem::transmute::<*mut libc::c_void, unsafe extern "C" fn(*const u8) -> *mut libc::c_void>(ask)(name.as_ptr().cast())
        };
        let (get, put) = (find(c"glGetProgramBinaryOES"), find(c"glProgramBinaryOES"));
        (!get.is_null() && !put.is_null()).then(|| (std::mem::transmute::<*mut libc::c_void, GetBinary>(get), std::mem::transmute::<*mut libc::c_void, PutBinary>(put)))
    }
    unsafe fn open(file: std::path::PathBuf) -> Self {
        let mut key = 0;
        for name in [0x1f00, 0x1f01, 0x1f02] {
            let text = glGetString(name);
            if !text.is_null() {
                key = fnv(key, std::ffi::CStr::from_ptr(text.cast()).to_bytes())
            }
        }
        let mut kept = HashMap::new();
        let all = std::fs::read(&file).unwrap_or_default();
        // The last eight bytes are the sum of all others: a file cut short by a power cut is not used.
        if let Some((mut left, sum)) = all.split_last_chunk::<8>() {
            if u64::from_le_bytes(*sum) == fnv(key, left) {
                while let Some((head, rest)) = left.split_first_chunk::<16>() {
                    let number = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap());
                    let size = number(12) as usize;
                    let Some((code, next)) = rest.split_at_checked(size) else { break };
                    kept.insert(number(0) as u64 | (number(4) as u64) << 32, (number(8), code.to_vec()));
                    left = next
                }
            }
        }
        Self { file, kept, key, fresh: false }
    }
    /// True when the program is ready from the kept code.
    unsafe fn load(&self, p: Id, source: u64) -> bool {
        let (Some((format, code)), Some((_, put))) = (self.kept.get(&source), Self::functions()) else { return false };
        while glGetError() != 0 {}
        put(p, *format, code.as_ptr(), code.len() as i32);
        let mut ok = 0;
        glGetProgramiv(p, 0x8b82, &mut ok);
        glGetError() == 0 && ok != 0
    }
    unsafe fn keep(&mut self, p: Id, source: u64) {
        let Some((get, _)) = Self::functions() else { return };
        let (mut size, mut format) = (0, 0);
        glGetProgramiv(p, 0x8741, &mut size);
        if size <= 0 || size > 1 << 20 {
            return;
        }
        let mut code = vec![0; size as usize];
        get(p, size, &mut size, &mut format, code.as_mut_ptr());
        if glGetError() == 0 && size > 0 {
            code.truncate(size as usize);
            self.kept.insert(source, (format, code));
            self.fresh = true
        }
    }
    fn save(&self) {
        if !self.fresh {
            return;
        }
        let mut out = vec![];
        for (source, (format, code)) in &self.kept {
            out.extend(source.to_le_bytes());
            out.extend(format.to_le_bytes());
            out.extend((code.len() as u32).to_le_bytes());
            out.extend(code)
        }
        out.extend(fnv(self.key, &out).to_le_bytes());
        // Whole or not at all. Where the program may not write there is simply nothing kept.
        let next = self.file.with_extension("new");
        if std::fs::write(&next, out).is_ok() {
            let _ = std::fs::rename(&next, &self.file);
        }
    }
}
unsafe fn program(fragment: &str, shaders: &mut Shaders) -> Result<Id, String> {
    let p = glCreateProgram();
    let source = fnv(fnv(0, include_bytes!("ui.vert")), fragment.as_bytes());
    if shaders.load(p, source) {
        return Ok(ready(p));
    }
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
    shaders.keep(p, source);
    Ok(ready(p))
}
unsafe fn ready(p: Id) -> Id {
    glUseProgram(p);
    glUniform1i(glGetUniformLocation(p, c"picture".as_ptr().cast()), 0);
    glUniform1i(glGetUniformLocation(p, c"glass".as_ptr().cast()), 1);
    p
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
    born: Instant,
}
impl Entry {
    fn bytes(self) -> usize {
        (self.w * self.h * 4) as usize
    }
}
/// Every letter on screen is looked up three times a frame. The standard hash withstands attacks, which nobody makes on letters, and
/// takes several times as long as the rest of the lookup.
#[derive(Default)]
struct Quick(u64);
impl std::hash::Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u32((*b).into())
        }
    }
    fn write_u16(&mut self, v: u16) {
        self.write_u32(v.into())
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(v)).wrapping_mul(0x517c_c1b7_2722_0a95)
    }
    fn write_usize(&mut self, v: usize) {
        self.write_u32(v as u32)
    }
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
}
/// Glyph atlas size: room for two weights and the large headings without starting over.
const ATLAS: [usize; 2] = [2048, 1024];
/// Pictures fade in over this many seconds.
const FADE: f32 = 0.18;
/// Nothing is enlarged. Else: how much now, around which point, and how much in the end.
pub const PLAIN_ZOOM: [f32; 4] = [1., 0., 0., 1.];
pub const PLAIN_FIT: [f32; 3] = [1., 0., 0.];
/// Where a place comes to lie at another size, on whole pixels.
pub fn fitted([s, ox, oy]: [f32; 3], [x, y, w, h]: Rect) -> Rect {
    if s == 1. {
        return [x, y, w, h];
    }
    let at = |v: f32, o: f32| (o + (v - o) * s).round();
    let (l, t) = (at(x, ox), at(y, oy));
    [l, t, at(x + w, ox) - l, at(y + h, oy) - t]
}
/// A colour in the theme Black: greys with blue in them lose it and get darker, the cyan of Midnight's ring and pure white become the warm
/// white. Colours that say something (green, red, a brand) stay.
fn blacken([r, g, b, a]: Color) -> Color {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let warm = [0.925, 0.906, 0.875, a];
    if least > 0.9 || (r - 0.584).abs() + (g - 0.906).abs() + (b - 0.922).abs() < 0.02 {
        return warm;
    }
    // The theme's own greys are warm.
    if a > 0.5 && most < 0.30 && r <= b + 0.005 {
        // Surfaces: the darkest are black, the ones above them keep their steps.
        let v = ((most - 0.12) * 0.55).max(0.);
        return [v, v * 0.98, v * 0.95, a];
    }
    [r, g, b, a]
}
pub struct Gpu {
    /// Letters grow with the button they are on: the scale and the point it grows from.
    pub zoom: [f32; 4],
    /// The glass's border, the lit line under it and the dark line at the bottom (home, render.rs surface).
    pub edge: [f32; 3],
    light: f32,
    light_at: i32,
    /// The colour of the glass (tints.rs).
    pub look: Look,
    look_at: [i32; 3],
    ui: Id,
    blur: Id,
    fbo: Id,
    blur_tex: [Id; 2],
    drawer_tex: Id,
    /// Where the cached drawer lies, and how large its picture is.
    drawer_size: [f32; 2],
    pub drawer_valid: bool,
    /// The face it was drawn with.
    drawer_face: usize,
    drawer_pass: bool,
    /// Its left and bottom edge on the screen.
    drawer_at: [f32; 2],
    atlas: Id,
    icons: Id,
    selected: Id,
    vertices: Vec<f32>,
    fonts: Vec<Face>,
    face: usize,
    /// Letters drawn twice, a hair apart: the TV's own font has no semibold.
    thick: bool,
    /// Letters waiting for the end of the batch, and where their lines are.
    words: Vec<f32>,
    runs: Vec<Rect>,
    dm_sans: usize,
    /// The semibold faces of DM Sans and Outfit.
    heavy: [usize; 2],
    /// The atlas as the CPU sees it, and the rows that still have to go to the GPU. Uploading letter by letter made the
    /// first frame of a page take most of a second: the driver copies a texture that is in use for every change.
    letters: Vec<u8>,
    /// How often the atlas filled up and started over.
    pub restarts: u32,
    #[cfg(any(feature = "diagnostics", feature = "frame-meter"))]
    pub drawn: (u32, f32),
    /// Screens' worth of pixels per kind of quad (diagnostics).
    #[cfg(feature = "diagnostics")]
    pub areas: std::collections::BTreeMap<(u8, bool), f32>,
    /// Leaves out one kind of quad, to see what it costs; and the draw calls so far.
    #[cfg(feature = "diagnostics")]
    pub skip: Option<u8>,
    #[cfg(feature = "diagnostics")]
    pub calls: u32,
    dirty: Option<(usize, usize)>,
    /// A picture is still fading in: another frame is needed.
    pub fading: bool,
    /// Moves everything drawn down by this many pixels (a page coming in).
    pub lift: f32,
    /// The previous wallpaper while the new one fades in over it.
    wall_old: Option<(Entry, Instant)>,
    glyphs: HashMap<(char, u16, usize), (Metrics, Rect), std::hash::BuildHasherDefault<Quick>>,
    pen: [usize; 3],
    images: HashMap<String, Entry>,
    used: usize,
    serial: u64,
    wall: Option<Entry>,
    display: [i32; 2],
    pub liquid: bool,
    /// The part being drawn has a layout of its own, not Aurora's.
    pub own: bool,
    /// The glass lies over a picture of the screen, not over the wallpaper.
    pub over_picture: bool,
    /// How bright the picture of the screen is, 0 to 1 (its brightest twentieth).
    pub picture: f32,
    fade: Option<Instant>,
    /// The page as it was drawn, for the moment its blurred picture is made.
    page: Option<Id>,
    /// Its blurred picture, beside the wallpaper's: the page itself keeps the wallpaper in its glass, only the settings over it have this one.
    page_blur: Id,
    page_on: bool,
    light_from: (f32, f32),
    /// Over another app without glass: nothing of its own lies behind the settings.
    pub bare: bool,
    /// Nothing looks chosen: the pointer has left what was (Shell::unlit).
    pub unlit: bool,
    pub midnight: bool,
    /// "Square corners": whatever is drawn now has none that are round.
    pub square: bool,
    /// Everything drawn now is this much larger or smaller, seen from this point: the size of Quick Settings. Letters are drawn at the size
    /// they end up with, so they are as sharp as the others.
    fit: [f32; 3],
    /// The coloured logos (assets/marks.png), from their first use on.
    marks: Id,
    /// A logo keeps its own colours in every theme.
    own_colour: bool,
    /// Blue Crimson's own background, and its light in the picture behind the glass (not over another app).
    crimson: (bool, bool),
    pub shade: f32,
    pub tint: Color,
    pub alpha: f32,
    /// Only collects the letters a frame needs; nothing is drawn (`Shell::present`).
    pub dry: bool,
}
impl Gpu {
    pub fn new(display: [i32; 2]) -> Result<Self, String> {
        #[cfg(feature = "diagnostics")]
        let (mark, mut marks) = (Instant::now(), vec![]);
        #[cfg(feature = "diagnostics")]
        let mut step = |name: &'static str| marks.push((name, mark.elapsed()));
        let own = |data: &'static [u8]| Face::new(data).ok_or("Invalid font");
        let fallback = own(include_bytes!("../assets/DMSans.ttf"))?;
        #[cfg(feature = "diagnostics")]
        step("DM Sans");
        let glyphs = crate::decode::decode(include_bytes!("../assets/icons.png"), 512, 1024)
            .ok_or("Invalid Aurora icons")?;
        let alpha: Vec<u8> = glyphs
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3])
            .collect();
        #[cfg(feature = "diagnostics")]
        step("icons");
        let mut fonts = vec![];
        for path in [
            "/usr/share/fonts/LG_Smart_UI-Regular.ttf",
            "/usr/share/fonts/LGSmartUI.ttf",
            "/usr/share/fonts/Roboto-Regular.ttf",
        ] {
            if let Ok(data) = std::fs::read(path) {
                if let Some(font) = Face::new(data) {
                    fonts.push(font);
                    break;
                }
            }
        }
        #[cfg(feature = "diagnostics")]
        step("LG font");
        let dm_sans = fonts.len();
        fonts.push(fallback);
        fonts.push(own(include_bytes!("../assets/Outfit.ttf"))?);
        #[cfg(feature = "diagnostics")]
        step("Outfit");
        for name in ["LG_Smart_UI_Dingbat", "LG_Smart_UI_AR_HE_TH-Regular"] {
            if let Ok(data) = std::fs::read(format!("/usr/share/fonts/{name}.ttf")) {
                if let Some(font) = Face::new(data) {
                    fonts.push(font)
                }
            }
        }
        #[cfg(feature = "diagnostics")]
        step("LG signs and scripts");
        // Titles, headings and buttons are semibold in both catalogs. The launcher's own face keeps its regular weight: a
        // second copy of LG's 2.7 MB font would cost more memory than it is worth.
        let heavy = [fonts.len(), fonts.len() + 1];
        for data in [
            include_bytes!("../assets/DMSans-SemiBold.ttf") as &[u8],
            include_bytes!("../assets/Outfit-SemiBold.ttf") as &[u8],
        ] {
            fonts.push(own(data)?)
        }
        #[cfg(feature = "diagnostics")]
        step("semibold");
        unsafe {
            glPixelStorei(0xcf5, 1);
            glActiveTexture(0x84c0);
            let mut shaders = Shaders::open(crate::first::folder().join("shaders.bin"));
            let blur = program(include_str!("blur.frag"), &mut shaders)?;
            let ui = program(include_str!("ui.frag"), &mut shaders)?;
            shaders.save();
            #[cfg(feature = "diagnostics")]
            step("shaders");
            let light_at = glGetUniformLocation(ui, c"light".as_ptr().cast());
            glUniform1f(light_at, 1.);
            let look_at = [c"tintMul", c"tintAdd", c"tintLine"].map(|n| glGetUniformLocation(ui, n.as_ptr().cast()));
            let atlas = texture(ATLAS[0] as u32, ATLAS[1] as u32, ALPHA, None);
            let blur_tex = [texture(320, 180, RGBA, None), texture(320, 180, RGBA, None)];
            let mut fbo = 0;
            glGenFramebuffers(1, &mut fbo);
            for i in 0..5 {
                glEnableVertexAttribArray(i)
            }
            glEnable(0xbe2);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
            let mut g = Self {
                ui,
                light: 1.,
                zoom: PLAIN_ZOOM,
                edge: [0.22, 0.22, 0.],
                light_at,
                look: PLAIN,
                look_at,
                blur,
                fbo,
                blur_tex,
                drawer_tex: 0,
                drawer_size: [0.; 2],
                drawer_pass: false,
                drawer_at: [0.; 2],
                drawer_valid: false,
                drawer_face: 0,
                atlas,
                icons: texture(glyphs.w, glyphs.h, ALPHA, Some(&alpha)),
                selected: atlas,
                vertices: Vec::with_capacity(QUAD_FLOATS * BATCH),
                fonts,
                face: 0,
                thick: false,
                words: vec![],
                runs: vec![],
                dm_sans,
                heavy,
                letters: vec![0; ATLAS[0] * ATLAS[1]],
                dirty: None,
                restarts: 0,
                #[cfg(any(feature = "diagnostics", feature = "frame-meter"))]
                drawn: (0, 0.),
                #[cfg(feature = "diagnostics")]
                areas: Default::default(),
                #[cfg(feature = "diagnostics")]
                skip: None,
                #[cfg(feature = "diagnostics")]
                calls: 0,
                fading: false,
                lift: 0.,
                wall_old: None,
                glyphs: HashMap::default(),
                pen: [1, 1, 0],
                images: HashMap::new(),
                used: 0,
                serial: 0,
                wall: None,
                display,
                liquid: true,
                own: false,
                over_picture: false,
                bare: false,
                unlit: false,
                picture: 0.,
                fade: None,
                page: None,
                page_blur: texture(320, 180, RGBA, None),
                page_on: false,
                light_from: (0., 0.),
                midnight: false,
                square: false,
                fit: PLAIN_FIT,
                marks: 0,
                own_colour: false,
                crimson: (false, false),
                shade: 0.5,
                tint: [0.19, 0.19, 0.2, 1.],
                alpha: 1.,
                dry: false,
            };
            g.send_look();
            g.bake()?;
            #[cfg(feature = "diagnostics")]
            {
                step("textures");
                println!("start: {}", marks.iter().map(|(n, t)| format!("{n} {:.0}", t.as_secs_f32() * 1000.)).collect::<Vec<_>>().join(", "))
            }
            Ok(g)
        }
    }
    /// How bright everything drawn from here on is: 1, or 0.3 with Dim menus.
    pub fn glow(&mut self, light: f32) {
        if self.light != light {
            self.flush();
            self.light = light;
            unsafe { glUniform1f(self.light_at, light) }
        }
    }
    pub fn light(&self) -> f32 {
        self.light
    }
    /// The colour of the glass, and of what lies on it, from here on.
    pub fn set_look(&mut self, look: Look) {
        if self.look != look {
            self.flush();
            self.look = look;
            self.send_look()
        }
    }
    fn send_look(&self) {
        let Look { mul: m, add: a, line: l, gray, .. } = self.look;
        unsafe {
            glUniform3f(self.look_at[0], m[0], m[1], m[2]);
            glUniform4f(self.look_at[1], a[0], a[1], a[2], a[3]);
            glUniform4f(self.look_at[2], l[0], l[1], l[2], gray)
        }
    }
    /// Draws everything collected so far.
    pub fn flush(&mut self) {
        self.flush_quads();
        self.runs.clear();
        if self.words.is_empty() {
            return;
        }
        // The same path with the letters in place of the shapes.
        let texture = std::mem::replace(&mut self.selected, self.atlas);
        std::mem::swap(&mut self.vertices, &mut self.words);
        self.flush_quads();
        std::mem::swap(&mut self.vertices, &mut self.words);
        self.selected = texture
    }
    fn flush_quads(&mut self) {
        if self.dry {
            self.vertices.clear()
        }
        if self.vertices.is_empty() {
            return;
        }
        if let Some((from, to)) = self.dirty.take() {
            unsafe {
                glBindTexture(TEX, self.atlas);
                glTexSubImage2D(
                    TEX,
                    0,
                    0,
                    from as i32,
                    ATLAS[0] as i32,
                    (to - from) as i32,
                    ALPHA,
                    0x1401,
                    self.letters[from * ATLAS[0]..].as_ptr().cast(),
                )
            }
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
            #[cfg(feature = "diagnostics")]
            {
                self.calls += 1
            }
            let count = self.vertices.len() / QUAD_FLOATS * 6;
            glDrawElements(4, count as i32, 0x1403, INDICES.as_ptr().cast());
        }
        self.vertices.clear()
    }
    /// A large rounded shape goes out in pieces: only its corners and a line along its sides need the rounding, which costs four
    /// times as much a pixel. Each piece measures from its own corner or side: far from the middle of a wide shape the GPU's
    /// short numbers are too coarse for a smooth edge.
    fn quad(&mut self, rect: Rect, uv: Rect, mut color: Color, mut params: Rect, tex: Id) {
        // Letters are at their place already (`text`).
        let rect = if self.fit[0] == 1. || tex == self.atlas && params[1] == 2. { rect } else {
            params[0] *= self.fit[0];
            if params[1] == 10. {
                params[2] *= self.fit[0]
            }
            fitted(self.fit, rect)
        };
        let [x, y, w, h] = rect;
        if self.black() && !self.own_colour && matches!(params[1] as u8, 0 | 2) {
            color = blacken(color)
        }
        // A radius over half the side is a circle, as in CSS. The shader's formula would bulge into a lens.
        if params[0] > 0. {
            // A shadow's radius has its blur in it. Not quite 0: that would be a surface without lines.
            let sharp = if params[1] == 10. { params[2] } else { 0.01 };
            // A dot says something by being one.
            params[0] = if self.square && (w != h || w > 14.) { sharp } else { params[0] }.min(w.min(h) * 0.5)
        }
        let [r, mode, ..] = params;
        if params[0] == 0. || !matches!(mode as u8, 0 | 1 | 3) {
            return self.part(rect, rect, uv, color, params, tex);
        }
        let mut piece = |q: Rect, whole: Rect, params: Rect| {
            let part = [
                uv[0] + (q[0] - x) / w * uv[2],
                uv[1] + (q[1] - y) / h * uv[3],
                q[2] / w * uv[2],
                q[3] / h * uv[3],
            ];
            self.part(q, whole, part, color, params, tex)
        };
        // One pixel more on every side: an edge between two pixels fades over both.
        const O: f32 = 1.;
        // The soft edge, and the lines of the glass.
        let k = if mode == 3. {
            3.
        } else if params[2] > 0. {
            2.
        } else {
            1.
        };
        let r = r.max(k);
        if w * h < 20000. || w < 2. * r + 16. || h < 2. * r + 16. {
            return piece([x - O, y - O, w + 2. * O, h + 2. * O], rect, params);
        }
        let (left, top, right, low) = (x + r, y + r, x + w - r, y + h - r);
        let flat = [0., mode, 0., params[3]];
        let near = 2. * r + 16.;
        for (cx, wx) in [(x - O, x), (right, x + w - near)] {
            for (cy, wy) in [(y - O, y), (low, y + h - near)] {
                piece([cx, cy, r + O, r + O], [wx, wy, near, near], params)
            }
        }
        for (line, wy, inner) in [(y - O, y, y + k), (y + h - k, y + h - near, low)] {
            piece([left, line, right - left, k + O], [x, wy, w, near], params);
            piece([left, inner, right - left, r - k], rect, flat)
        }
        for (line, wx) in [(x - O, x), (x + w - k, x + w - near)] {
            piece([line, top, k + O, low - top], [wx, y, near, h], params)
        }
        piece([x + k, top, w - 2. * k, low - top], rect, flat)
    }
    /// Draws one part of a larger shape: `whole` is what the shader rounds and fades.
    fn part(
        &mut self,
        [x, y, w, h]: Rect,
        whole: Rect,
        uv: Rect,
        mut color: Color,
        params: Rect,
        tex: Id,
    ) {
        #[cfg(feature = "diagnostics")]
        if self.skip == Some(params[1] as u8) {
            return;
        }
        // Letters wait until the end of the batch, so a shelf does not change texture for every title. A shape that covers a
        // waiting line sends it out first.
        let letter = tex == self.atlas && params[1] == 2.;
        let full = BATCH * QUAD_FLOATS;
        if letter {
            if self.words.len() == full {
                self.flush()
            }
        } else {
            let top = y + self.lift;
            if self
                .runs
                .iter()
                .any(|r| x < r[0] + r[2] && x + w > r[0] && top < r[1] + r[3] && top + h > r[1])
            {
                self.flush()
            }
            if self.vertices.len() == full || (tex != 0 && self.selected != tex) {
                self.flush_quads()
            }
            if tex != 0 {
                self.selected = tex
            }
        }
        let half = [whole[2] * 0.5, whole[3] * 0.5];
        let from = [x - whole[0] - half[0], y - whole[1] - half[1]];
        let y = y + self.lift;
        #[cfg(feature = "diagnostics")]
        {
            let seen = ((x + w).min(1920.) - x.max(0.)).max(0.) * ((y + h).min(1080.) - y.max(0.)).max(0.);
            *self
                .areas
                .entry((params[1] as u8, params[0] != 0. || params[2] != 0.))
                .or_default() += seen / 2073600.
        }
        color[3] *= self.alpha;
        let batch = if letter {
            &mut self.words
        } else {
            &mut self.vertices
        };
        for (a, b) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)] {
            batch.extend_from_slice(&[
                x + a * w,
                y + b * h,
                uv[0] + a * uv[2],
                uv[1] + b * uv[3],
                from[0] + a * w,
                from[1] + b * h,
                half[0],
                half[1],
            ]);
            batch.extend_from_slice(&color);
            batch.extend_from_slice(&params)
        }
    }
    /// Eight full layers of each kind of quad, to be timed.
    #[cfg(feature = "diagnostics")]
    pub fn kinds(&mut self, mut time: impl FnMut(&str, &mut dyn FnMut())) {
        let full = [0., 0., 1920., 1080.];
        let small = self.images.values().find(|e| e.w < 500 && e.w > 200).map(|e| e.tex);
        let large = self.images.values().find(|e| e.w == 1280).map(|e| e.tex);
        let (small, large) = (small.unwrap_or(0), large.unwrap_or(0));
        for (name, params, tex) in [
            ("flat", [0., 0., 0., 0.], 0),
            ("flat rounded", [30., 0., 0., 0.], 0),
            ("letters", [0., 2., 0., 0.], self.atlas),
            ("picture small", [0., 1., 0., 0.], small),
            ("picture small rounded", [30., 1., 0., 0.], small),
            ("picture large", [0., 1., 0., 0.], large),
            ("glass", [30., 3., 0.12, 0.3], 0),
            ("shadow", [40., 10., 40., 0.], 0),
            ("wallpaper 11", [0., 11., 0.5, 0.], large),
            ("hero 16.0", [0., 16., 0., 0.], large),
            ("hero 16.2", [0., 16., 0., 2.], large),
            ("shade 12", [0., 12., 0., 0.], 0),
            ("fade 9", [0., 9., 0., 2.], 0),
        ] {
            time(name, &mut || {
                self.serial += 1;
                for _ in 0..8 {
                    self.quad(full, [0., 0., 1., 1.], [0.5, 0.5, 0.5, 0.5], params, tex)
                }
                self.flush()
            })
        }
    }
    /// A resting row, tile or button on glass.
    pub fn leaf(&mut self, q: Rect, r: f32) {
        let soft = self.soft();
        self.leaf_of(q, r, soft)
    }
    pub fn leaf_of(&mut self, q: Rect, r: f32, c: Color) {
        if self.black() {
            return self.outline(q, r, c, 0.)
        }
        let lit = if self.liquid && !self.midnight { 0.16 * self.alpha } else { 0. };
        self.quad(q, [0., 0., 1., 1.], c, [r, 0., lit, 0.], 0)
    }
    /// A 1 px line inside the edge, brighter by `lit` just under the top.
    pub fn outline(&mut self, q: Rect, r: f32, c: Color, lit: f32) {
        self.quad(q, [0., 0., 1., 1.], c, [r, 17., (lit * self.alpha).max(0.001), 0.], 0)
    }
    pub fn rect(&mut self, q: Rect, r: f32, c: Color) {
        // What is a white plate elsewhere is an outline in Black: dark letters stand on every other one of them.
        if self.black() && c[0] > 0.9 && c[1] > 0.9 && c[2] > 0.9 && c[3] > 0.85 && q[2].min(q[3]) >= 38. && !self.own_colour {
            self.quad(q, [0., 0., 1., 1.], [0.925, 0.906, 0.875, 1.], [r, 0., 0., 0.], 0);
            let n = 3.;
            return self.quad([q[0] + n, q[1] + n, q[2] - 2. * n, q[3] - 2. * n], [0., 0., 1., 1.], [0., 0., 0., 1.], [(r - n).max(0.), 0., 0., 0.], 0)
        }
        self.quad(q, [0., 0., 1., 1.], c, [r, 0., 0., 0.], 0)
    }
    // Draw the falloff from the same rounded rectangle as the surface. One
    // batched quad, with no additional texture or full-screen blur pass.
    pub fn shadow(&mut self, q: Rect, radius: f32, offset: f32, blur: f32, opacity: f32) {
        self.shadow_of(q, radius, offset, blur, [0., 0., 0., opacity])
    }
    pub fn shadow_of(&mut self, [x, y, w, h]: Rect, radius: f32, offset: f32, blur: f32, color: Color) {
        self.quad(
            [x - blur, y + offset - blur, w + 2. * blur, h + 2. * blur],
            [0.; 4],
            color,
            [radius + blur, 10., blur, 0.],
            0,
        );
    }
    /// The same shadow without the part an opaque surface hides anyway. Under a settings card that is most of the screen.
    fn shadow_around(&mut self, q: Rect, r: f32, offset: f32, blur: f32, opacity: f32) {
        if self.fit[0] != 1. {
            return self.shadow(q, r, offset, blur, opacity)
        }
        let [x, y, w, h] = q;
        let whole = [
            x - blur,
            y + offset - blur,
            w + 2. * blur,
            h + 2. * blur,
        ];
        if w <= 2. * r || h <= 2. * r {
            return self.shadow(q, r, offset, blur, opacity);
        }
        let (left, top) = (x + r, y + r);
        let (right, bottom) = (x + w - r, y + h - r);
        let (end, low) = (whole[0] + whole[2], whole[1] + whole[3]);
        for part in [
            [whole[0], whole[1], whole[2], top - whole[1]],
            [whole[0], bottom, whole[2], low - bottom],
            [whole[0], top, left - whole[0], bottom - top],
            [right, top, end - right, bottom - top],
        ] {
            self.part(
                part,
                whole,
                [0.; 4],
                [0., 0., 0., opacity],
                [r + blur, 10., blur, 0.],
                0,
            )
        }
    }
    pub fn glass(&mut self, q: Rect, r: f32) {
        if self.black() {
            self.quad(q, [0., 0., 1., 1.], [0., 0., 0., 1.], [r, 0., 0., 0.], 0);
            return self.outline(q, r, [0.290, 0.278, 0.267, 1.], 0.)
        }
        if self.midnight {
            self.rect(q, r, [61. / 255., 62. / 255., 70. / 255., 1.]);
            if q[2] > 4. && q[3] > 4. {
                // The border and the line inside it (app/midnight.css).
                self.rect(
                    [q[0] + 2., q[1] + 2., q[2] - 4., q[3] - 4.],
                    (r - 2.).max(0.),
                    [29. / 255., 30. / 255., 40. / 255., 1.],
                );
            }
            return;
        }
        let [border, top, bottom] = self.edge;
        let lines = (top * 100.).round() + border;
        self.quad(q, [lines, 0., 0., 1.], self.tint, [r, 3., bottom, self.shade], 0)
    }
    /// Aurora's full settings screens and Recents: the blurred wallpaper under a dark fill, with nothing of Home left.
    pub fn veil(&mut self, tint: Color, shade: f32) {
        self.quad(
            [0., 0., 1920., 1080.],
            [0., 0., 1., 1.],
            tint,
            [0., 3., 0., shade],
            0,
        )
    }
    /// A panel, dialog or popup: glass or Midnight's plate, else Classic's grey one, with Aurora's depth.
    pub fn panel(&mut self, q: Rect, r: f32, glass: bool) {
        if self.midnight {
            self.shadow_around(q, r, 10., 28., 0.267);
            self.glass(q, r)
        } else if self.navy() && self.tint[3] < 1. {
            // The page shows through: a shadow with a hole in it would show as a frame.
            self.shadow(q, r, 18., 48., 0.30);
            self.glass(q, r)
        } else if self.liquid || glass {
            self.shadow_around(q, r, 18., 48., 0.30);
            self.glass(q, r)
        } else {
            self.shadow_around(q, r, 24., 60., 0.45);
            self.rect(q, r, [0.22, 0.22, 0.22, 1.]);
            self.rect(
                [q[0] + 1., q[1] + 1., q[2] - 2., q[3] - 2.],
                r - 1.,
                [0.114, 0.114, 0.114, 1.],
            )
        }
    }
    /// The surface under focus. Midnight has a dark gap and a cyan ring around it, glass a shadow.
    pub fn focus(&mut self, q: Rect, r: f32) {
        if self.liquid && !self.midnight {
            self.halo(q, r, 8., 22., 0.26)
        }
        self.lit(q, r)
    }
    /// The same without a shadow of its own: tabs, and bars that have one already.
    pub fn lit(&mut self, q: Rect, r: f32) {
        if self.black() {
            return self.rect(q, r, WHITE)
        }
        self.ring(q, r);
        let c = self.look.skin.map_or([1., 1., 1., 0.95], |s| s.focus);
        self.rect(q, r, c)
    }
    /// The colours of a bar: what is left of it, and how far it goes. `on`: on the light plate of the focus.
    pub fn track(&self, on: bool) -> (Color, Color) {
        if self.black() {
            // The focus is an outline there, so the bar stays as it is.
            ([0.169, 0.165, 0.157, 1.], [0.925, 0.906, 0.875, 1.])
        } else if on {
            ([0., 0., 0., 0.16], if self.look.skin.is_some() { self.accent() } else { self.look.on.unwrap_or([0.184, 0.486, 0.94, 1.]) })
        } else {
            ([1., 1., 1., 0.2], if self.look.skin.is_some() { self.accent() } else { self.line(1.) })
        }
    }
    /// The disc of something that is on, with its symbol. Black says it with a light disc and a dark symbol: colour is for logos there.
    pub fn on_disc(&mut self, q: Rect, r: f32, blue: Color, icon: &str, inset: f32) {
        let i = [q[0] + inset, q[1] + inset, q[2] - 2. * inset, q[3] - 2. * inset];
        if self.black() {
            self.coloured(|g| {
                g.rect(q, r, [0.925, 0.906, 0.875, 1.]);
                g.icon(icon, i, [0.07, 0.07, 0.07, 1.])
            })
        } else {
            self.picked(q, r, blue);
            self.icon(icon, i, WHITE)
        }
    }
    /// A switch: a plate with a knob that slides from 0 to 1. In Black on and off are a light plate and an empty one.
    pub fn toggle(&mut self, q: Rect, yes: bool, on: bool, knob: f32) {
        let [x, y, w, h] = q;
        let side = h - 8.;
        let k = [x + 4. + (w - 8. - side) * knob, y + 4., side, side];
        if self.black() {
            return self.coloured(|g| {
                if yes {
                    g.rect(q, h * 0.5, [0.925, 0.906, 0.875, 1.])
                } else {
                    g.rect(q, h * 0.5, [0.467, 0.451, 0.427, 1.]);
                    g.rect([x + 2., y + 2., w - 4., h - 4.], h * 0.5 - 2., [0., 0., 0., 1.])
                }
                g.rect(k, side * 0.5, if yes { [0.05, 0.05, 0.05, 1.] } else { [0.659, 0.643, 0.62, 1.] })
            });
        }
        let plate = match (yes, on) {
            (true, false) => [0.204, 0.78, 0.349, 1.],
            (true, true) => [0.184, 0.694, 0.31, 1.],
            (false, false) => [1., 1., 1., 0.22],
            (false, true) => [0., 0., 0., 0.4],
        };
        if yes { self.picked(q, h * 0.5, plate) } else { self.rect(q, h * 0.5, plate) }
        self.rect(k, side * 0.5, WHITE)
    }
    /// The theme Black is drawn.
    pub fn black(&self) -> bool {
        self.look.skin.is_some_and(|s| s.black)
    }
    /// Blue Crimson's colours are drawn.
    pub fn navy(&self) -> bool {
        self.look.skin.is_some_and(|s| !s.black)
    }
    /// Everything from here on is drawn `scale` times as large, seen from this point; 1 ends it.
    pub fn fit(&mut self, scale: f32, [x, y]: [f32; 2]) {
        (self.fit, self.zoom) = if scale == 1. { (PLAIN_FIT, PLAIN_ZOOM) } else { ([scale, x, y], [scale, x, y, scale]) }
    }
    pub fn fitting(&self) -> [f32; 3] {
        self.fit
    }
    pub fn ring(&mut self, [x, y, w, h]: Rect, r: f32) {
        if self.black() {
            return;
        }
        if self.midnight {
            for (n, c) in [
                (6., [0.584, 0.906, 0.922, 1.]),
                (3., [0.047, 0.051, 0.075, 1.]),
            ] {
                self.rect([x - n, y - n, w + 2. * n, h + 2. * n], r + n, c)
            }
        }
    }
    /// A resting row or button.
    pub fn soft(&self) -> Color {
        if self.look.on.is_some() || self.look.skin.is_some() {
            return self.faint();
        }
        [1., 1., 1., if self.midnight { 0.07 } else if self.liquid { 0.13 } else { 0.10 }]
    }
    /// Small capitals above a group: letters spaced out.
    pub fn label(&mut self, text: &str, q: Rect, size: u16, color: Color, spacing: f32) {
        let mut x = q[0];
        let mut letter = [0u8; 4];
        for c in text.chars().flat_map(char::to_uppercase) {
            let w = self.glyph(c, size).0.advance_width;
            self.text(c.encode_utf8(&mut letter), [x, q[1], w + 2., q[3]], size, color, false);
            x += w + spacing
        }
    }
    pub fn clip(&mut self, area: Option<Rect>) {
        let lift = self.lift;
        let fit = self.fit;
        let area = area.map(|q| fitted(fit, q)).map(|[x, y, w, h]| [x, y + lift, w, h]);
        self.flush();
        unsafe {
            if let Some([x, y, w, h]) = area {
                if self.drawer_pass {
                    glEnable(0xc11);
                    glScissor(
                        (x - self.drawer_at[0]) as i32,
                        (self.drawer_at[1] - y - h) as i32,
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
    pub fn page_fade(&mut self, q: Rect, c: Color) {
        self.quad(q, [0., 0., 1., 1.], c, [0., 9., 0., 2.], 0)
    }
    /// The Liquid Glass catalogs' own background instead of the wallpaper.
    pub fn begin_field(&mut self) {
        self.begin_opaque();
        self.quad(
            [0., 0., 1920., 1080.],
            [0., 0., 1., 1.],
            WHITE,
            [0., 15., 0., 0.],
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
    /// Over the wallpaper: lighter than on a page, and it runs out without an edge.
    pub fn wall_shade(&mut self) {
        self.quad([0., 0., 1920., 240.], [0., 0., 1., 1.], [0.035, 0.039, 0.063, 0.74], [0., 12., 0., 3.], 0)
    }
    /// Dark behind a header without pills (Aurora's header scrim).
    pub fn top_shade(&mut self) {
        self.quad(
            [0., 0., 1920., 150.],
            [0., 0., 1., 1.],
            [0.035, 0.039, 0.063, 0.93],
            [0., 12., 0., 0.],
            0,
        )
    }
    pub fn video(&mut self) {
        self.video_dimmed(0.)
    }
    /// The video or application below, darkened by this much. The clear does it, so it costs nothing.
    pub fn video_dimmed(&mut self, amount: f32) {
        self.flush();
        self.begin_opaque();
        unsafe {
            glClearColor(0., 0., 0., amount);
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
        // The whole screen is drawn anew: the GPU need not read the last picture back first.
        if !self.dry {
            unsafe { glClear(0x4000) }
        }
    }
    pub fn begin(&mut self) {
        self.begin_page([0.; 4], 0.)
    }
    /// The page background; a scrim goes into the same pass instead of a second full-screen layer.
    pub fn begin_page(&mut self, color: Color, amount: f32) {
        let scrim = (color, amount);
        self.begin_opaque();
        // Blue Crimson: Home's wallpaper lies in its light, the other pages have the light alone.
        if self.crimson.0 && (amount > 0. || self.wall.is_none()) {
            return self.crimson_field();
        }
        if self.midnight && amount == 0. {
            // One colour over everything: the clear does it and costs nothing. As a layer it was about half of what a catalog page draws.
            if !self.dry {
                let [r, g, b] = if self.black() { [0.; 3] } else { [12., 13., 19.].map(|v| v / 255. * self.light) };
                unsafe {
                    glClearColor(r, g, b, 1.);
                    glClear(0x4000)
                }
            }
            return;
        }
        if let Some(wall) = self.wall {
            let screen = [0., 0., 1920., 1080.];
            let options = if self.crimson.0 { [0., 18., 0.66, 0.] } else { [0., 11., scrim.1, if self.liquid { 1. } else { 0. }] };
            // A new wallpaper crosses over in 0.3 s.
            let shown = self
                .wall_old
                .map_or(1., |(_, at)| at.elapsed().as_secs_f32() / 0.3);
            if let Some((old, _)) = self.wall_old {
                if shown < 1. {
                    self.image_tinted(old, screen, scrim.0, options);
                    self.alpha = shown;
                    self.fading = true
                } else {
                    self.flush();
                    self.wall_old = None;
                    unsafe { glDeleteTextures(1, &old.tex) }
                }
            }
            self.image_tinted(wall, screen, scrim.0, options);
            self.alpha = 1.;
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
        if amount > 0. {
            self.rect(
                [0., 0., 1920., 1080.],
                0.,
                [color[0], color[1], color[2], amount],
            )
        }
    }
    /// Blue on the left running into crimson on the right.
    pub fn horizon_line(&mut self, q: Rect) {
        self.quad(q, [1., 0., -1., 1.], [0.247, 0.486, 1., 1.], [0., 12., 0., 2.], 0);
        self.quad(q, [0., 0., 1., 1.], [1., 0.302, 0.416, 1.], [0., 12., 0., 2.], 0)
    }
    pub fn crimson_field(&mut self) {
        self.quad([0., 0., 1920., 1080.], [0., 0., 1., 1.], WHITE, [0., 18., 0., 0.], 0)
    }
    /// Blue Crimson on or off, and whether its light lies behind the glass.
    pub fn set_crimson(&mut self, on: bool, behind: bool) {
        if !self.dry && self.crimson != (on, behind) {
            self.crimson = (on, behind);
            if let Err(e) = self.bake() {
                eprintln!("{e}")
            }
        }
    }
    /// A full-screen picture whose shader options carry more than a tint.
    fn image_tinted(&mut self, e: Entry, q: Rect, color: Color, options: Rect) {
        let ratio = (e.w as f32 / e.h as f32) / (q[2] / q[3]);
        let uv = if ratio > 1. {
            [(1. - 1. / ratio) / 2., 0., 1. / ratio, 1.]
        } else {
            [0., (1. - ratio) / 2., 1., ratio]
        };
        self.quad(q, uv, [color[0], color[1], color[2], 1.], options, e.tex)
    }
    /// Hero art, melting into the page. True when it was ready.
    /// `look`: 0 darker on the left, 1 fading out to the left, 2 a title page's shades, 3 a poster: as 1, its upper part.
    pub fn hero(&mut self, key: &str, q: Rect, look: f32) -> bool {
        let Some(e) = self.images.get_mut(key) else {
            return false;
        };
        e.used = self.serial;
        let e = *e;
        if look == 3. {
            // Faces and names stand in the upper half of a poster, not in its middle.
            let high = ((e.w as f32 / e.h as f32) / (q[2] / q[3])).min(1.);
            self.quad(q, [0., (1. - high) * 0.12, 1., high], WHITE, [0., 16., 0., 3.], e.tex);
            return true;
        }
        self.image_tinted(e, q, WHITE, [0., 16., 0., look]);
        true
    }
    /// Frosted glass over a title page: the part of the page's wash that lies under it, already blurred, with a dark tint and
    /// a hairline. Two small quads; no blur while the page moves.
    pub fn frost(&mut self, key: &str, page: Rect, q: Rect, r: f32) {
        self.rect(q, r, [1., 1., 1., 0.16]);
        let q = [q[0] + 1., q[1] + 1., q[2] - 2., q[3] - 2.];
        let r = r - 1.;
        let Some(e) = self.images.get_mut(key) else {
            return self.rect(q, r, [0.071, 0.078, 0.11, 0.9]);
        };
        e.used = self.serial;
        let tex = e.tex;
        let part = [
            (q[0] - page[0]) / page[2],
            (q[1] - page[1]) / page[3],
            q[2] / page[2],
            q[3] / page[3],
        ];
        self.quad(q, part, WHITE, [r, 1., 0., 0.], tex);
        self.rect(q, r, [0.071, 0.078, 0.11, 0.5])
    }
    // The layer is exactly the drawer's area, not a full 1080p framebuffer.
    // Preserve absolute wallpaper UVs with a translated viewport.
    /// `most`: how high it can get while it is open. Its picture is made that high at once: a new one for every height would stutter.
    pub fn start_drawer(&mut self, [x, y, w, h]: Rect, most: f32) -> bool {
        self.flush();
        let [x, y, w, h] = fitted(self.fit, [x, y, w, h.max(most)]);
        let size = [w, h];
        unsafe {
            if self.drawer_size != size {
                if self.drawer_tex != 0 {
                    glDeleteTextures(1, &self.drawer_tex)
                }
                self.drawer_tex = texture(size[0] as u32, size[1] as u32, RGBA, None);
                self.drawer_size = size
            }
            glBindFramebuffer(FB, self.fbo);
            glFramebufferTexture2D(FB, 0x8ce0, TEX, self.drawer_tex, 0);
            if glCheckFramebufferStatus(FB) != 0x8cd5 {
                glBindFramebuffer(FB, 0);
                return false;
            }
            // The cached drawer is as bright as ever: it is dimmed when it is drawn on the screen.
            glUniform1f(self.light_at, 1.);
            glViewport(-x as i32, (y + size[1] - 1080.) as i32, 1920, 1080);
            glClearColor(0., 0., 0., 0.);
            glClear(0x4000);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
            self.selected = self.atlas;
        }
        self.drawer_at = [x, y + size[1]];
        self.drawer_pass = true;
        self.alpha = 1.;
        true
    }
    pub fn end_drawer(&mut self) {
        self.flush();
        unsafe {
            glUniform1f(self.light_at, self.light);
            glBindFramebuffer(FB, 0);
            glViewport(0, 0, self.display[0], self.display[1]);
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
        }
        self.drawer_pass = false;
        self.drawer_valid = !self.dry;
        self.drawer_face = self.face
    }
    /// The drawer's kept picture can be shown: nothing took it away, and it has the letters of now.
    pub fn drawer_ready(&self) -> bool {
        self.drawer_valid && self.drawer_face == self.face
    }
    pub fn draw_drawer(&mut self, x: f32, y: f32, alpha: f32) {
        self.flush();
        self.alpha = alpha;
        // Its picture has the size already.
        let [x, y, ..] = fitted(self.fit, [x, y, 0., 0.]);
        let fit = std::mem::replace(&mut self.fit, PLAIN_FIT);
        unsafe {
            glBlendFunc(1, 0x303);
        }
        self.quad(
            [x, y, self.drawer_size[0], self.drawer_size[1]],
            [0., 1., 1., -1.],
            WHITE,
            [0., 7., 0., 0.],
            self.drawer_tex,
        );
        self.fit = fit;
        self.flush();
        unsafe {
            glBlendFuncSeparate(0x302, 0x303, 1, 0x303);
        }
        self.selected = self.atlas;
        self.alpha = 1.;
    }
    /// The glass gets what is drawn so far instead of the wallpaper: settings over a submenu lie over that submenu.
    pub fn glass_from_page(&mut self) {
        self.flush();
        let mut tex = 0;
        unsafe {
            glGenTextures(1, &mut tex);
            glActiveTexture(0x84c0);
            glBindTexture(TEX, tex);
            for (k, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812f), (0x2803, 0x812f)] {
                glTexParameteri(TEX, k, v)
            }
            glCopyTexImage2D(TEX, 0, 0x1907, 0, 0, self.display[0], self.display[1], 0);
        }
        self.selected = tex;
        self.page = Some(tex);
        // The page's picture stands in the wallpaper's place while it is made; the other of the two is only used on the way.
        let i = usize::from(self.crimson.1 && self.wall.is_some());
        std::mem::swap(&mut self.blur_tex[i], &mut self.page_blur);
        let _ = self.bake();
        self.page = None;
        std::mem::swap(&mut self.blur_tex[i], &mut self.page_blur);
        // The wallpaper's is bound again.
        self.page_on = true;
        self.page_glass(false);
        unsafe { glDeleteTextures(1, &tex) }
    }
    /// How bright the picture behind the glass is on average, 0 to 1.
    #[cfg(feature = "diagnostics")]
    pub fn glass_light(&mut self) -> f32 {
        extern "C" {
            fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, p: *mut u8);
        }
        self.flush();
        let mut sum = 0;
        unsafe {
            glBindFramebuffer(FB, self.fbo);
            glFramebufferTexture2D(FB, 0x8ce0, TEX, self.page_blur, 0);
            for i in 0..64 {
                let mut p = [0; 4];
                glReadPixels(4 + i % 8 * 28, 4 + i / 8 * 15, 1, 1, 0x1908, 0x1401, p.as_mut_ptr());
                sum += p[0] as u32 + p[1] as u32 + p[2] as u32
            }
            glBindFramebuffer(FB, 0)
        }
        sum as f32 / (64. * 3. * 255.)
    }
    /// Which of the two pictures lies behind the glass of what is drawn next.
    pub fn page_glass(&mut self, on: bool) {
        if self.dry || self.page_on == on {
            return;
        }
        self.flush();
        self.page_on = on;
        let tex = if on { self.page_blur } else { self.blur_tex[usize::from(self.crimson.1 && self.wall.is_some())] };
        unsafe {
            glActiveTexture(0x84c1);
            glBindTexture(TEX, tex);
            glActiveTexture(0x84c0)
        }
    }
    /// The picture that just came takes the place of the last one within 0.16 s.
    pub fn cross_wall(&mut self, from: f32) {
        self.light_from = (from, self.picture);
        self.picture = from;
        self.fade = Some(Instant::now());
        let _ = self.bake();
    }
    /// Goes on with that. False: nothing moves.
    pub fn fade_wall(&mut self) -> bool {
        let Some(at) = self.fade else { return false };
        if self.dry {
            // This pass only looks for letters: the picture crosses over in the one that is drawn.
            return true;
        }
        let part = (at.elapsed().as_secs_f32() / 0.16).min(1.);
        self.picture = self.light_from.0 + (self.light_from.1 - self.light_from.0) * part;
        if part >= 1. {
            self.fade = None
        }
        let _ = self.bake();
        self.fade.is_some()
    }
    fn bake(&mut self) -> Result<(), String> {
        self.drawer_valid = false;
        self.page_on = false;
        unsafe {
            self.flush();
            let saved = self.alpha;
            self.alpha = 1.;
            glActiveTexture(0x84c1);
            glBindTexture(TEX, 0);
            glActiveTexture(0x84c0);
            glDisable(0xbe2);
            glUniform1f(self.light_at, 1.);
            glViewport(0, 0, 320, 180);
            glBindFramebuffer(FB, self.fbo);
            for pass in 0..3 {
                glFramebufferTexture2D(FB, 0x8ce0, TEX, self.blur_tex[pass % 2], 0);
                if glCheckFramebufferStatus(FB) != 0x8cd5 {
                    glBindFramebuffer(FB, 0);
                    return Err("Glass framebuffer unavailable".into());
                }
                if pass == 0 {
                    self.selected = self.atlas;
                    if self.wall.is_some() || self.page.is_some() {
                        glUseProgram(self.blur);
                        let loc = glGetUniformLocation(self.blur, c"stepSize".as_ptr().cast());
                        glUniform2f(loc, 0., 0.)
                    }
                    if let Some(tex) = self.page {
                        // The GPU's own picture stands on its head.
                        self.quad([-60., -60., 2040., 1200.], [0., 1., 1., -1.], WHITE, [0., 1., 0., 0.], tex)
                    } else if let Some(e) = self.wall {
                        // Aurora's bake (app/main.js bakeGlass) stretches the picture 60 px over every side.
                        let (whole, all) = ([-60., -60., 2040., 1200.], [0., 0., 1., 1.]);
                        let part = self.fade.map_or(1., |at| at.elapsed().as_secs_f32() / 0.16);
                        if let (Some((old, _)), true) = (self.wall_old, part < 1.) {
                            self.quad(whole, all, WHITE, [0., 1., 0., 0.], old.tex);
                            self.flush();
                            glEnable(0xbe2);
                            self.quad(whole, all, [1., 1., 1., part], [0., 1., 0., 0.], e.tex);
                            self.flush();
                            glDisable(0xbe2)
                        } else {
                            self.quad(whole, all, WHITE, [0., 1., 0., 0.], e.tex)
                        }
                    } else if self.crimson.1 {
                        self.crimson_field()
                    } else {
                        self.base()
                    }
                } else {
                    glUseProgram(self.blur);
                    let loc = glGetUniformLocation(self.blur, c"stepSize".as_ptr().cast());
                    if pass == 1 {
                        glUniform2f(loc, 1. / 320., 0.)
                    } else {
                        glUniform2f(loc, 0., 1. / 180.)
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
            // The blurred wallpaper gets the page's light too.
            let lit = self.crimson.1 && self.wall.is_some();
            if lit {
                glUseProgram(self.ui);
                glFramebufferTexture2D(FB, 0x8ce0, TEX, self.blur_tex[1], 0);
                self.quad([0., 0., 1920., 1080.], [0., 1., 1., -1.], WHITE, [0., 18., 0.66, 0.], self.blur_tex[0]);
                self.flush()
            }
            glBindFramebuffer(FB, 0);
            glViewport(0, 0, self.display[0], self.display[1]);
            glEnable(0xbe2);
            glUseProgram(self.ui);
            glUniform1f(self.light_at, self.light);
            glActiveTexture(0x84c1);
            glBindTexture(TEX, self.blur_tex[usize::from(lit)]);
            glActiveTexture(0x84c0);
            self.selected = self.atlas;
            self.alpha = saved;
            Ok(())
        }
    }
    pub fn clear_wall(&mut self) -> Result<(), String> {
        self.fade = None;
        if let Some((old, _)) = self.wall_old.take() {
            self.flush();
            unsafe { glDeleteTextures(1, &old.tex) }
        }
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
            born: Instant::now(),
        };
        if wall {
            let last = self.wall.replace(e).map(|old| (old, Instant::now()));
            if let Some((old, _)) = std::mem::replace(&mut self.wall_old, last) {
                unsafe { glDeleteTextures(1, &old.tex) }
            }
            return self.bake();
        }
        if let Some(old) = self.images.insert(key, e) {
            self.used -= old.bytes();
            unsafe { glDeleteTextures(1, &old.tex) }
        }
        self.used += e.bytes();
        // Room for the first screens of Home, TV, Anime and PC (27 MB): going back and forth loads nothing again. Not more: the C4 has
        // 2 GB and often less than 100 MB free.
        while self.used > 32 * 1024 * 1024 || self.images.len() > 192 {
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
            self.image(
                &format!("@face:{face}"),
                [
                    q[0] + (q[2] - size) / 2.,
                    q[1] + (q[3] - size) / 2.,
                    size,
                    size,
                ],
                0.,
                false,
            );
            // No bundled font has these; the disc stays empty for the moment the picture needs to load.
            return;
        }
        self.text(face, q, px, WHITE, true);
    }
    /// Loaded, and past its fade-in.
    pub fn settled(&self, k: &str) -> bool {
        self.images
            .get(k)
            .is_some_and(|e| e.born.elapsed().as_secs_f32() >= FADE)
    }
    pub fn cached(&self, k: &str) -> bool {
        self.images.contains_key(k)
    }
    pub fn image(&mut self, key: &str, q: Rect, r: f32, cover: bool) -> bool {
        if let Some(e) = self.images.get_mut(key) {
            e.used = self.serial;
            let tex = *e;
            // Not into the cached drawer: it would keep a half-faded picture.
            let shown = if self.drawer_pass {
                1.
            } else {
                (tex.born.elapsed().as_secs_f32() / FADE).min(1.)
            };
            self.fading |= shown < 1.;
            let alpha = self.alpha;
            self.alpha *= shown;
            if key == "@youtube" {
                // The logo is 344 of the picture's 1860 px: Aurora's zoom of 2.4, less where the tile is narrow or round; and 15 % smaller
                // than that since 2026-12-24.
                let shape = q[2] / q[3].max(1.);
                let w = (1047. / 2.4 * shape).max(555.) / 0.85;
                let (w, h) = (w / 1860., w / shape / 1047.);
                self.quad(
                    q,
                    [(1. - w) * 0.5, (1. - h) * 0.5, w, h],
                    WHITE,
                    [r, 1., 0., 0.],
                    tex.tex,
                );
            } else {
                self.draw_image(tex, q, r, cover);
            }
            self.alpha = alpha;
            true
        } else {
            false
        }
    }
    /// A title logo: as large as fits, on the left and bottom of its box (object-position: left bottom).
    pub fn logo(&mut self, key: &str, q: Rect) -> bool {
        let Some(e) = self.images.get(key) else {
            return false;
        };
        let k = (q[2] / e.w as f32).min(q[3] / e.h as f32);
        let (w, h) = (e.w as f32 * k, e.h as f32 * k);
        self.image(key, [q[0], q[1] + q[3] - h, w, h], 0., true)
    }
    /// Text drawn and measured in semibold.
    pub fn bold<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        let face = self.face;
        if face == self.dm_sans || face == self.dm_sans + 1 {
            self.face = self.heavy[face - self.dm_sans]
        }
        let thick = std::mem::replace(&mut self.thick, face == 0);
        let result = draw(self);
        self.thick = thick;
        self.face = face;
        result
    }
    pub fn title(&mut self, text: &str, q: Rect, size: u16, col: Color, center: bool) {
        self.bold(|g| g.text(text, q, size, col, center))
    }
    /// The font in use: what was measured in one does not fit another.
    pub fn face(&self) -> usize {
        self.face
    }
    /// Back to a font that `face` gave.
    pub fn use_face(&mut self, face: usize) {
        self.face = face
    }
    pub fn select_font(&mut self, name: &str) {
        self.face = match name {
            "DM Sans" => self.dm_sans,
            "Outfit" => self.dm_sans + 1,
            _ => 0,
        }
    }
    fn glyph(&mut self, c: char, size: u16) -> (Metrics, Rect) {
        self.letter(c, size * 16)
    }
    /// `size` in sixteenths of a pixel.
    fn letter(&mut self, c: char, size: u16) -> (Metrics, Rect) {
        if let Some(g) = self.glyphs.get(&(c, size, self.face)) {
            return *g;
        }
        let font = if self.fonts[self.face].has(c) {
            self.face
        } else {
            self.fonts.iter().position(|f| f.has(c)).unwrap_or(0)
        };
        #[cfg(any(feature = "diagnostics", feature = "frame-meter"))]
        let begun = Instant::now();
        let (m, b) = self.fonts[font].rasterize(c, size as f32 / 16.);
        #[cfg(any(feature = "diagnostics", feature = "frame-meter"))]
        {
            self.drawn.0 += 1;
            self.drawn.1 += begun.elapsed().as_secs_f32() * 1000.;
        }
        if self.pen[0] + m.width + 2 > ATLAS[0] {
            self.pen = [1, self.pen[1] + self.pen[2] + 2, 0]
        }
        if self.pen[1] + m.height + 2 > ATLAS[1] {
            self.flush();
            self.glyphs.clear();
            self.pen = [1, 1, 0];
            // Old letters must not show at the edges of new ones.
            self.letters.fill(0);
            self.dirty = Some((0, ATLAS[1]));
            self.restarts += 1;
        }
        let [x, y, _] = self.pen;
        self.pen[0] += m.width + 2;
        self.pen[2] = self.pen[2].max(m.height);
        for (row, line) in b.chunks_exact(m.width.max(1)).enumerate() {
            let at = (y + row) * ATLAS[0] + x;
            self.letters[at..at + m.width].copy_from_slice(line)
        }
        if !b.is_empty() {
            let (from, to) = self.dirty.unwrap_or((y, y));
            self.dirty = Some((from.min(y), to.max(y + m.height)))
        }
        let uv = [
            x as f32 / ATLAS[0] as f32,
            y as f32 / ATLAS[1] as f32,
            m.width as f32 / ATLAS[0] as f32,
            m.height as f32 / ATLAS[1] as f32,
        ];
        self.glyphs.insert((c, size, self.face), (m, uv));
        (m, uv)
    }
    /// Prepares the usual letters of the launcher and of the title pages a few at a time while idle, so the first settings
    /// page or title opens without drawing them inside its animation. True when all are ready.
    pub fn warm(&mut self, step: &mut usize) -> bool {
        let (page, strong) = (self.dm_sans, self.heavy[0]);
        let sizes = [15, 16, 17, 18, 20, 21, 22, 23, 24, 44]
            .map(|size| (0, size))
            .into_iter()
            .chain([18, 19, 20, 22, 25].map(|size| (page, size)))
            .chain([21, 22, 36].map(|size| (strong, size)));
        let face = self.face;
        if *step == 0 {
            // Each from another part of the fonts, which is read when its first letter is drawn (faces.rs).
            for c in "…•★–▼✓".chars() {
                self.glyph(c, 18);
            }
        }
        let mut left = 0;
        for (i, (used, size)) in sizes.enumerate() {
            self.face = used;
            for c in (i * 95).max(*step)..((i + 1) * 95).min(*step + 24) {
                self.glyph((32 + (c % 95) as u8) as char, size);
            }
            left = ((i + 1) * 95).saturating_sub(*step + 24)
        }
        self.face = face;
        *step += 24;
        left == 0
    }
    /// The next numeral of a Top 10 shelf; true while there are more.
    pub fn numerals(&mut self) -> bool {
        self.bold(|g| {
            let next = ('1'..='9')
                .map(|c| (c, 240))
                .chain([('1', 150), ('0', 150)])
                .find(|&(c, size)| !g.glyphs.contains_key(&(c, size * 16, g.face)));
            next.map(|(c, size)| g.glyph(c, size)).is_some()
        })
    }
    /// A coloured logo (assets/marks.png). The sheet comes to the GPU when the first one is drawn.
    pub fn mark(&mut self, name: &str, q: Rect) {
        self.mark_tile(name, q, 0.)
    }
    /// A white logo in another colour.
    pub fn mark_as(&mut self, name: &str, q: Rect, c: Color) {
        self.mark_in(name, q, 0., c)
    }
    pub fn mark_tile(&mut self, name: &str, q: Rect, r: f32) {
        self.mark_in(name, q, r, WHITE)
    }
    fn mark_in(&mut self, name: &str, q: Rect, r: f32, c: Color) {
        let Ok(i) = crate::icons::MARKS.binary_search(&name) else { return };
        if self.marks == 0 && !self.dry {
            let Some(p) = crate::decode::decode(include_bytes!("../assets/marks.png"), 1024, 1024) else { return };
            self.flush();
            self.marks = texture(p.w, p.h, RGBA, Some(&p.rgba));
            self.selected = self.marks
        }
        // Three sizes of each (icons.cjs): the one that is a little larger than the place, as it is on the screen.
        let lines = crate::icons::MARKS.len().div_ceil(6) as f32;
        let wide = q[2] * self.fit[0];
        // The background of a tile is stretched over it, a little inside its edges: they would take in the empty pixels beside it.
        let (cell, left, top, n) = if r > 0. { (128., 0., 0., 4.) } else if wide > 62. { (128., 0., 0., 2.) } else if wide > 30. { (64., 0., lines * 128., 1.) } else { (32., 384., lines * 128., 1.) };
        let (side, high) = (cell - 2. * n, lines * 192.);
        let part = [(left + (i % 6) as f32 * cell + n) / 768., (top + (i / 6) as f32 * cell + n) / high, side / 768., side / high];
        self.quad(q, part, c, [r, 1., 0., 0.], self.marks)
    }
    /// What is drawn inside keeps its colours in the theme Black: the tile of a logo.
    pub fn coloured<R>(&mut self, draw: impl FnOnce(&mut Self) -> R) -> R {
        let was = std::mem::replace(&mut self.own_colour, true);
        let r = draw(self);
        self.own_colour = was;
        r
    }
    pub fn icon(&mut self, name: &str, q: Rect, mut color: Color) {
        if self.black() && !self.own_colour && color[..3].iter().all(|v| *v < 0.2) {
            color = [0.925, 0.906, 0.875, color[3]]
        }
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
        let mut last = None;
        text.chars()
            .take(256)
            .map(|c| self.kern(last.replace(c), c, size) + self.glyph(c, size).0.advance_width)
            .sum::<f32>()
            .ceil()
    }
    /// The font's own correction between two letters; LG's face has one, the catalogs' faces do not in a form this reads.
    fn kern(&self, last: Option<char>, c: char, size: u16) -> f32 {
        match last {
            Some(last) if self.face == 0 && last.is_alphanumeric() && c.is_alphanumeric() => {
                self.fonts[0].kern(last, c, size as f32)
            }
            _ => 0.,
        }
    }
    pub fn text(&mut self, text: &str, q: Rect, size: u16, mut col: Color, center: bool) {
        if let Some(skin) = self.look.skin {
            // Dark letters are for a white plate, and Black has none.
            if skin.black && col[..3].iter().all(|v| *v < 0.2) {
                col = [skin.ink[0], skin.ink[1], skin.ink[2], col[3]]
            } else if col == SUB {
                col = skin.sub
            } else if col == INK {
                col = skin.ink
            }
        } else if col == SUB && self.look.on.is_some() {
            // Second lines read a little stronger on coloured glass.
            col = [1., 1., 1., 0.80]
        }
        // Whole pixels for the line, so its letters keep their spacing while a rail moves.
        let mut x = q[0].round();
        let mut len = 0.;
        let mut count = 0;
        let mut truncated = false;
        let mut last = None;
        for c in text.chars().take(256) {
            let m = self.glyph(c, size).0;
            len += self.kern(last.replace(c), c, size);
            if len + m.advance_width > q[2] {
                let dots = self.glyph('…', size).0.advance_width;
                if dots <= q[2] {
                    truncated = true;
                    len = dots;
                    count = 0;
                    let mut last = None;
                    for prev in text.chars().take(256) {
                        let w = self.kern(last.replace(prev), prev, size) + self.glyph(prev, size).0.advance_width;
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
        let tall = size as f32;
        let run = fitted(self.fit, [x - 4., y - 1.15 * tall, len + 0.1 * tall + 8., 1.6 * tall]);
        let run = [run[0], run[1] + self.lift, run[2], run[3]];
        let mut last = None;
        // The pen of enlarged text goes by the widths its letters have at that size.
        let [k, cx, cy, full] = self.zoom;
        let mut pen = cx + (x - cx) * k;
        for c in text.chars().take(count).chain(truncated.then_some('…')) {
            let (m, uv) = self.glyph(c, size);
            let kern = self.kern(last.replace(c), c, size);
            x += kern;
            pen += kern * k;
            // Drawn at the size it ends up with, so an enlarged button is as sharp as the others once it rests.
            let large = (k != 1. || self.dry && full != 1.).then(|| self.letter(c, (tall * full * 16.).round() as u16));
            if m.width > 0 {
                let (mut at, mut look, mut part) = ([x.round(), y], (m, uv), 1.);
                if let Some(large) = large.filter(|_| k != 1.) {
                    look = large;
                    part = k / full;
                    at = [pen, cy + (y - cy) * k];
                    if (part - 1.).abs() < 0.0005 {
                        (at, part) = (at.map(f32::round), 1.)
                    }
                }
                let (m, uv) = look;
                let q = [
                    at[0] + m.xmin as f32 * part,
                    at[1] - (m.ymin as f32 + m.height as f32) * part,
                    m.width as f32 * part,
                    m.height as f32 * part,
                ];
                self.quad(q, uv, col, [0., 2., 0., 0.], self.atlas);
                if self.thick {
                    let q = [q[0] + (size as f32 / 32.).max(0.6), q[1], q[2], q[3]];
                    self.quad(q, uv, col, [0., 2., 0., 0.], self.atlas)
                }
            }
            x += m.advance_width;
            pen += large.map_or(0., |l| l.0.advance_width * k / full)
        }
        // Known only after its letters: a full batch in between has sent the earlier ones out.
        if count > 0 || truncated {
            self.runs.push(run)
        }
    }
}
/// An empty, clear picture that still gives the graphics chip the work of a real one (lib.rs `hide_trial`).
#[cfg(all(not(test), feature = "diagnostics"))]
pub(super) unsafe fn empty() {
    for _ in 0..40 {
        glClearColor(0., 0., 0., 0.);
        glClear(0x4000)
    }
}
