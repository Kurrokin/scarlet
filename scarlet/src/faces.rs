//! Fonts that are read a little at a time. The TV's own face has thousands of characters, and preparing all of them took a second
//! before Scarlet's first picture (2026-12-23). Here only the list of characters is read at once; the outlines come a part
//! at a time, when its first letter is drawn, from a small font file made for just those letters. The letters are the same to the pixel (check_faces).
use fontdue::{Font, FontSettings, Metrics};
use std::{borrow::Cow, collections::HashMap};

pub struct Face {
    data: Cow<'static, [u8]>,
    /// Every character the font has, and its glyph.
    glyphs: HashMap<char, u16>,
    /// Each with the turn it was last used in.
    parts: HashMap<u32, (Font, u32)>,
    turn: u32,
}
/// The part with the usual letters. It alone keeps the font's corrections between two letters.
const FIRST: u32 = 0;
/// The basic letters are one part, everything else goes in groups of 16: a page of Korean titles reads many of them.
fn group(c: u32) -> u32 {
    if c < 256 { FIRST } else { c >> 4 }
}
fn members(part: u32) -> std::ops::Range<u32> {
    if part == FIRST { 0..256 } else { part << 4..(part + 1) << 4 }
}
fn long(v: &mut Vec<u8>, n: u32) {
    v.extend(n.to_be_bytes())
}
/// Drawn letters stay in the atlas, so the outlines of parts not used for a while can go.
const KEEP: usize = 64;

/// A character list: one table, format 12, one group for each character.
fn cmap(chars: &[(u32, u16)]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 1, 0, 3, 0, 10, 0, 0, 0, 12, 0, 12, 0, 0];
    for v in [16 + 12 * chars.len() as u32, 0, chars.len() as u32] {
        long(&mut out, v)
    }
    for (c, glyph) in chars {
        for v in [*c, *c, *glyph as u32] {
            long(&mut out, v)
        }
    }
    out
}
impl Face {
    pub fn new(data: impl Into<Cow<'static, [u8]>>) -> Option<Self> {
        let data = data.into();
        let mut glyphs = HashMap::new();
        {
            let face = ttf_parser::Face::parse(&data, 0).ok()?;
            for table in face.tables().cmap?.subtables {
                table.codepoints(|code| {
                    let glyph = table.glyph_index(code).map_or(0, |g| g.0);
                    if let (Some(c), true) = (char::from_u32(code), glyph != 0) {
                        glyphs.insert(c, glyph);
                    }
                })
            }
        }
        let mut face = Self { data, glyphs, parts: HashMap::new(), turn: 0 };
        face.part(FIRST)?;
        Some(face)
    }
    pub fn has(&self, c: char) -> bool {
        self.glyphs.contains_key(&c)
    }
    /// A character the font does not have is drawn as its empty box.
    pub fn rasterize(&mut self, c: char, size: f32) -> (Metrics, Vec<u8>) {
        let part = if self.has(c) { group(c as u32) } else { FIRST };
        match self.part(part) {
            Some(font) => font.rasterize(c, size),
            None => (Metrics::default(), vec![]),
        }
    }
    pub fn kern(&self, left: char, right: char, size: f32) -> f32 {
        let glyph = |c| self.glyphs.get(&c).copied().unwrap_or(0);
        self.parts[&FIRST].0.horizontal_kern_indexed(glyph(left), glyph(right), size).unwrap_or(0.)
    }
    fn part(&mut self, part: u32) -> Option<&Font> {
        if !self.parts.contains_key(&part) {
            let settings = FontSettings { load_substitutions: false, ..FontSettings::default() };
            let small = if part == FIRST { None } else { self.small(part).and_then(|b| Font::from_bytes(b, settings).ok()) };
            let font = match small {
                Some(font) => font,
                None => Font::from_bytes(self.only(part)?, settings).ok()?,
            };
            if self.parts.len() > KEEP {
                let old = self.parts.iter().filter(|p| *p.0 != FIRST).min_by_key(|p| p.1 .1).map(|p| *p.0);
                if let Some(old) = old {
                    self.parts.remove(&old);
                }
            }
            self.parts.insert(part, (font, 0));
        }
        self.turn += 1;
        let turn = self.turn;
        self.parts.get_mut(&part).map(|p| {
            p.1 = turn;
            &p.0
        })
    }
    fn chars(&self, part: u32) -> Vec<(u32, u16)> {
        members(part).filter_map(|c| Some((c, *self.glyphs.get(&char::from_u32(c)?)?))).collect()
    }
    fn table(&self, name: &[u8; 4]) -> Option<&[u8]> {
        let count = u16::from_be_bytes(self.data.get(4..6)?.try_into().ok()?) as usize;
        let record = self.data.get(12..12 + 16 * count)?.chunks_exact(16).find(|r| &r[..4] == name)?;
        let number = |i: usize| u32::from_be_bytes(record[i..i + 4].try_into().unwrap()) as usize;
        self.data.get(number(8)..number(8).checked_add(number(12))?)
    }
    /// A font file with nothing but the letters of one part, and what those are put together from. Copying and reading LG's whole
    /// file took 13 ms for each part (2026-12-23); this takes what its letters take.
    fn small(&self, part: u32) -> Option<Vec<u8>> {
        let word = |t: &[u8], i: usize| Some(u16::from_be_bytes(t.get(i..i + 2)?.try_into().ok()?));
        let (head, hhea, maxp) = (self.table(b"head")?, self.table(b"hhea")?, self.table(b"maxp")?);
        let (hmtx, loca, glyf) = (self.table(b"hmtx")?, self.table(b"loca")?, self.table(b"glyf")?);
        let wide = word(head, 50)? != 0;
        let place = |g: usize| {
            Some(if wide { u32::from_be_bytes(loca.get(4 * g..4 * g + 4)?.try_into().ok()?) as usize } else { 2 * word(loca, 2 * g)? as usize })
        };
        let mut chars = self.chars(part);
        // Its glyphs, numbered anew from 0; a letter with an accent brings its parts along.
        let mut used = vec![0u16];
        let number = |used: &mut Vec<u16>, g: u16| {
            used.iter().position(|v| *v == g).unwrap_or_else(|| {
                used.push(g);
                used.len() - 1
            }) as u16
        };
        for (_, g) in &mut chars {
            *g = number(&mut used, *g)
        }
        let (mut shapes, mut places, mut widths) = (vec![], vec![], vec![]);
        let metrics = word(hhea, 34)? as usize;
        let mut i = 0;
        while let Some(g) = used.get(i).map(|g| *g as usize) {
            i += 1;
            long(&mut places, shapes.len() as u32);
            let mut shape = glyf.get(place(g)?..place(g + 1)?)?.to_vec();
            if shape.first().is_some_and(|b| b & 0x80 != 0) {
                let mut at = 10;
                loop {
                    let flags = word(&shape, at)?;
                    let new = number(&mut used, word(&shape, at + 2)?);
                    shape[at + 2..at + 4].copy_from_slice(&new.to_be_bytes());
                    at += 4 + if flags & 1 != 0 { 4 } else { 2 };
                    at += if flags & 8 != 0 { 2 } else if flags & 0x40 != 0 { 4 } else if flags & 0x80 != 0 { 8 } else { 0 };
                    if flags & 0x20 == 0 {
                        break;
                    }
                }
            }
            shape.resize(shape.len().next_multiple_of(4), 0);
            shapes.extend(shape);
            widths.extend(word(hmtx, 4 * g.min(metrics.checked_sub(1)?))?.to_be_bytes());
            let side = if g < metrics { 4 * g + 2 } else { 4 * metrics + 2 * (g - metrics) };
            widths.extend(word(hmtx, side)?.to_be_bytes());
            if i > 4096 {
                return None;
            }
        }
        long(&mut places, shapes.len() as u32);
        let count = (used.len() as u16).to_be_bytes();
        let (mut head, mut hhea, mut maxp) = (head.to_vec(), hhea.to_vec(), maxp.to_vec());
        head[50..52].copy_from_slice(&[0, 1]);
        hhea[34..36].copy_from_slice(&count);
        maxp.get_mut(4..6)?.copy_from_slice(&count);
        let tables = [(b"cmap", cmap(&chars)), (b"glyf", shapes), (b"head", head), (b"hhea", hhea), (b"hmtx", widths), (b"loca", places), (b"maxp", maxp)];
        let mut out = vec![0, 1, 0, 0, 0, tables.len() as u8, 0, 0, 0, 0, 0, 0];
        let mut at = 12 + 16 * tables.len();
        for (name, t) in &tables {
            out.extend(*name);
            for v in [0, at as u32, t.len() as u32] {
                long(&mut out, v)
            }
            at += t.len().next_multiple_of(4)
        }
        for (_, t) in tables {
            out.extend(t);
            out.resize(out.len().next_multiple_of(4), 0)
        }
        Some(out)
    }
    /// The font file with a character list of its own that names nothing but one part.
    fn only(&self, part: u32) -> Option<Vec<u8>> {
        let chars = self.chars(part);
        let mut out = Vec::with_capacity(self.data.len() + 64 + chars.len() * 12);
        out.extend_from_slice(&self.data);
        out.resize(out.len().next_multiple_of(4), 0);
        let at = out.len() as u32;
        out.extend(cmap(&chars));
        let size = out.len() as u32 - at;
        let tables = u16::from_be_bytes(out.get(4..6)?.try_into().ok()?) as usize;
        let mut found = false;
        for record in out.get_mut(12..12 + 16 * tables)?.chunks_exact_mut(16) {
            match &record[..4] {
                b"cmap" => {
                    record[8..12].copy_from_slice(&at.to_be_bytes());
                    record[12..].copy_from_slice(&size.to_be_bytes());
                    found = true
                }
                // Read once is enough. The new name keeps the tables in order.
                b"kern" if part != FIRST => record[..4].copy_from_slice(b"keaa"),
                _ => {}
            }
        }
        found.then_some(out)
    }
}
/// Every kind of character of every font, against the font read as a whole.
#[cfg(feature = "diagnostics")]
pub fn check() {
    let read = |p: &str| std::fs::read(format!("/usr/share/fonts/{p}.ttf")).map(Cow::Owned);
    let own: [&'static [u8]; 2] = [include_bytes!("../assets/DMSans.ttf"), include_bytes!("../assets/Outfit-SemiBold.ttf")];
    let fonts = ["LG_Smart_UI-Regular", "LG_Smart_UI_Dingbat", "LG_Smart_UI_AR_HE_TH-Regular"].into_iter().filter_map(|p| read(p).ok()).chain(own.map(Cow::Borrowed));
    let mut seen = 0;
    for data in fonts {
        let whole = Font::from_bytes(&data[..], FontSettings::default()).unwrap();
        let mut face = Face::new(data).unwrap();
        assert_eq!(face.glyphs.len(), whole.chars().len());
        let slowest = |face: &mut Face, all: &[char]| {
            let mut parts: Vec<u32> = all.iter().map(|c| group(*c as u32)).collect();
            parts.dedup();
            // The basic letters are read at the start.
            parts.retain(|p| *p != FIRST);
            let count = parts.len();
            let worst = parts.into_iter().map(|p| {
                let at = std::time::Instant::now();
                face.part(p);
                at.elapsed().as_secs_f32() * 1000.
            });
            let mut all: Vec<f32> = worst.collect();
            all.sort_by(f32::total_cmp);
            println!("  middle {:.1} ms, nine of ten under {:.1} ms", all[count / 2], all[count * 9 / 10]);
            assert!((0x20..0x3000).chain(0xac00..0xd7a4).map(group).filter(|p| *p != FIRST && !face.chars(*p).is_empty()).all(|p| face.small(p).is_some()));
            (count, all[count - 1])
        };
        let mut chars: Vec<char> = whole.chars().keys().copied().collect();
        chars.sort_unstable();
        let (count, worst) = slowest(&mut face, &chars);
        println!("  {} characters in {count} parts, the slowest read in {worst:.1} ms", chars.len());
        let some = chars.len().div_ceil(400);
        for (i, c) in chars.iter().copied().enumerate().filter(|(i, c)| *c < '\u{250}' || i % some == 0) {
            let size = [15., 22., 44.][i % 3];
            assert!(face.has(c));
            let (a, b) = (face.rasterize(c, size), whole.rasterize(c, size));
            assert_eq!(a.0, b.0, "{c:?}");
            assert!(a.1 == b.1, "{c:?} looks different");
            seen += 1
        }
        for pair in "AVATaToYoPaKoLTéàßØvÅwЖАТУ".chars().collect::<Vec<_>>().windows(2) {
            assert_eq!(face.kern(pair[0], pair[1], 44.), whole.horizontal_kern(pair[0], pair[1], 44.).unwrap_or(0.))
        }
        assert!(face.parts.len() <= KEEP + 1 && face.parts.contains_key(&FIRST));
        let nobody = '\u{10FFFD}';
        assert!(!face.has(nobody) && face.rasterize(nobody, 22.).1 == whole.rasterize(nobody, 22.).1)
    }
    println!("Fonts read in parts: {seen} characters the same to the pixel OK");
}
