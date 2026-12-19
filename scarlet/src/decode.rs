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

#[derive(Debug)]
pub struct Pixels {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}
pub fn valid(w: u32, h: u32) -> bool {
    w > 0 && h > 0 && w <= 1920 && h <= 1080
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
