//! Common decoder for ARMv7 and the optional statically linked AArch64 worker.
use image::{
    imageops::FilterType,
    io::{Limits, Reader},
};
use std::io::{self, Cursor, Read, Write};

pub const FACES: &str = "🦊🐱🐼🦄🐻🐯🐶🐸";
pub fn avatar_images() -> std::collections::HashMap<char, Vec<u8>> {
    let mut images = std::collections::HashMap::new();
    let Ok(data) = std::fs::read("/usr/share/fonts/NotoColorEmoji.ttf") else {
        return images;
    };
    let Ok(font) = ttf_parser::Face::parse(&data, 0) else {
        return images;
    };
    for c in FACES.chars() {
        let Some(icon) = font
            .glyph_index(c)
            .and_then(|id| font.glyph_raster_image(id, 64))
        else {
            continue;
        };
        if icon.format == ttf_parser::RasterImageFormat::PNG {
            images.insert(c, icon.data.to_vec());
        }
    }
    images
}

pub const MAX_SOURCE: usize = 12 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}
#[allow(dead_code)]
impl Pixels {
    /// Aurora's page wash: a tiny picture blurred by about 4 px and shaded, to be stretched over a whole page.
    pub fn wash(&mut self) {
        const R: usize = 3;
        // Stretched to the page's shape, as Aurora's canvas does, and never see-through.
        const SIZE: (usize, usize) = (64, 36);
        let (w, h) = (self.w as usize, self.h as usize);
        let rgba = (0..SIZE.0 * SIZE.1)
            .flat_map(|i| {
                let at = ((i / SIZE.0) * h / SIZE.1 * w + (i % SIZE.0) * w / SIZE.0) * 4;
                [self.rgba[at], self.rgba[at + 1], self.rgba[at + 2], 255]
            })
            .collect();
        *self = Self {
            w: SIZE.0 as u32,
            h: SIZE.1 as u32,
            rgba,
        };
        let (w, h) = SIZE;
        for pass in 0..6 {
            let from = self.rgba.clone();
            // Along a row, then along a column.
            let (lines, length, step, next) = if pass % 2 == 0 {
                (h, w, 4, w * 4)
            } else {
                (w, h, w * 4, 4)
            };
            for line in 0..lines {
                for c in 0..3 {
                    let at = |i: usize| from[line * next + i.min(length - 1) * step + c] as u32;
                    let mut sum = at(0) * (R as u32 + 1) + (1..=R).map(at).sum::<u32>();
                    for i in 0..length {
                        self.rgba[line * next + i * step + c] = (sum / (2 * R as u32 + 1)) as u8;
                        sum += at(i + R + 1);
                        sum -= at(i.saturating_sub(R));
                    }
                }
            }
        }
        // Aurora darkens it, and once more towards the bottom, behind the text on the left and at the right edge (.wdWash:after).
        for (i, v) in self.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (i % w) as f32 / w as f32;
            let y = (i / w) as f32 / h as f32;
            let down = if y < 0.56 {
                0.03 + 0.09 * y
            } else {
                0.08 + 0.27 * (y - 0.56)
            };
            let left = (1. - (x / 1.414).hypot((y - 0.34) / 0.933) / 0.52).max(0.);
            let right = (1. - ((1. - x) / 1.414).hypot((y - 0.18) / 1.16) / 0.46).max(0.);
            let k = 0.68 * (1. - down) * (1. - 0.34 * left) * (1. - 0.12 * right);
            // At 78 % over the page's own near-black, so it is the whole background in one opaque layer.
            for (c, page) in v[..3].iter_mut().zip([5.1, 5.1, 8.2]) {
                *c = (*c as f32 * k * 0.78 + page * 0.22) as u8
            }
        }
    }
}
pub fn valid(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= 1920 && h <= 1080
}
impl Pixels {
    /// Black, or nearly.
    #[allow(dead_code)]
    /// How bright the brightest twentieth is, 0 to 1.
    pub fn brightness(&self) -> f32 {
        let mut count = [0u32; 256];
        for p in self.rgba.as_chunks::<4>().0 {
            count[(p[0] as usize * 54 + p[1] as usize * 183 + p[2] as usize * 19) >> 8] += 1
        }
        let mut above = 0;
        (0..256).rev().find(|v| {
            above += count[*v];
            above * 20 >= (self.w * self.h).max(1)
        }).unwrap_or(0) as f32 / 255.
    }
    /// A picture of an input with HDR comes out nearly black (values up to about 55 of 255): it gets the light it has on the screen.
    pub fn expose(&mut self) {
        let mut count = [0u32; 256];
        for p in self.rgba.as_chunks::<4>().0 {
            count[p[0].max(p[1]).max(p[2]) as usize] += 1
        }
        let total = self.w * self.h;
        let mut above = 0;
        // As bright as its brightest fiftieth.
        let peak = (0..256).rev().find(|v| {
            above += count[*v];
            above * 50 >= total.max(1)
        });
        let Some(peak) = peak.filter(|p| (4..110).contains(p)) else { return };
        let to: Vec<u8> = (0..256).map(|v| ((v as f32 / peak as f32).min(1.2).powf(0.6) * 190.) as u8).collect();
        for p in self.rgba.as_chunks_mut::<4>().0 {
            for v in &mut p[..3] {
                *v = to[*v as usize]
            }
        }
    }
    pub fn dark(&self) -> bool {
        let sum: u64 = self.rgba.as_chunks::<4>().0.iter().map(|p| p[..3].iter().map(|v| *v as u64).sum::<u64>()).sum();
        sum < self.w as u64 * self.h as u64 * 6
    }
}
pub fn decode(bytes: &[u8], w: u32, h: u32) -> Option<Pixels> {
    if bytes.len() > MAX_SOURCE || !valid(w, h) {
        return None;
    }
    let mut src = Reader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    src.limits(limits);
    let original = src.decode().ok()?;
    let scaled = if original.width() > w || original.height() > h {
        original.resize(w, h, FilterType::Triangle)
    } else {
        original
    };
    let buf = scaled.into_rgba8();
    Some(Pixels {
        w: buf.width(),
        h: buf.height(),
        rgba: buf.into_raw(),
    })
}
pub fn read_word(r: &mut impl Read) -> io::Result<u32> {
    let mut x = [0; 4];
    r.read_exact(&mut x)?;
    Ok(u32::from_le_bytes(x))
}
pub fn words(out: &mut impl Write, fields: &[u32]) -> io::Result<()> {
    for v in fields {
        out.write_all(&v.to_le_bytes())?
    }
    Ok(())
}
#[cfg(target_arch = "aarch64")]
#[allow(dead_code)]
pub fn serve(mut r: impl Read, mut out: impl Write) -> io::Result<()> {
    out.write_all(b"SCI2")?;
    out.flush()?;
    // A zero-length request is a whitelisted emoji lookup. The worker owns
    // the font and thumbnail cache. No file names cross the pipe.
    let mut avatars = std::collections::HashMap::new();
    // Reuse compressed poster storage while scrolling. A wallpaper or a large
    // original must not pin a multi-megabyte allocation for the rest of Home.
    let mut bytes = Vec::new();
    while let Ok(len) = read_word(&mut r) {
        let w = read_word(&mut r)?;
        let h = read_word(&mut r)?;
        if len == 0 {
            let Some(face) = char::from_u32(w).filter(|c| h == 0 && FACES.contains(*c)) else {
                break;
            };
            if avatars.is_empty() {
                for (c, png) in avatar_images() {
                    avatars.insert(c, decode(&png, 64, 64));
                }
            }
            if let Some(Some(p)) = avatars.get(&face) {
                words(&mut out, &[p.w, p.h])?;
                out.write_all(&p.rgba)?;
            } else {
                words(&mut out, &[0, 0])?;
            }
            out.flush()?;
            continue;
        }
        if len as usize > MAX_SOURCE || !valid(w, h) {
            break;
        }
        bytes.resize(len as usize, 0);
        r.read_exact(&mut bytes)?;
        let pixels = decode(&bytes, w, h);
        if bytes.capacity() > 512 * 1024 {
            bytes = Vec::new()
        }
        if let Some(p) = pixels {
            words(&mut out, &[p.w, p.h])?;
            out.write_all(&p.rgba)?
        } else {
            words(&mut out, &[0, 0])?
        }
        out.flush()?;
    }
    Ok(())
}
