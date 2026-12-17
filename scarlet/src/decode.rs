//! Common decoder for ARMv7 and the optional statically linked AArch64 worker.
use image::{
    imageops::FilterType,
    io::{Limits, Reader},
};
use std::io::{self, Cursor, Read, Write};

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
    out.write_all(b"SCI1")?;
    out.flush()?;
    while let Ok(len) = read_word(&mut r) {
        let w = read_word(&mut r)?;
        let h = read_word(&mut r)?;
        if len as usize > MAX_SOURCE || !valid(w, h) {
            break;
        }
        let mut bytes = vec![0; len as usize];
        r.read_exact(&mut bytes)?;
        if let Some(p) = decode(&bytes, w, h) {
            words(&mut out, &[p.w, p.h])?;
            out.write_all(&p.rgba)?
        } else {
            words(&mut out, &[0, 0])?
        }
        out.flush()?;
    }
    Ok(())
}
