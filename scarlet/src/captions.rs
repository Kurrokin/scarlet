//! Bounded UTF-8 WebVTT and SubRip decoding. The service worker handles parsing.
use crate::{
    gl::{Gpu, WHITE},
    model::{list, strv, synopsis},
};
use serde_json::Value;

struct Cue {
    start: u64,
    end: u64,
    text: String,
}
#[derive(Default)]
pub struct Track(Vec<Cue>, Vec<(u64, u64)>);
const BLOCK: usize = 32;

fn timestamp(s: &str) -> Option<u64> {
    let (whole, ms) = s.split_once(['.', ','])?;
    let mut parts = whole.rsplit(':');
    let seconds = parts.next()?.parse::<u64>().ok()?;
    let minutes = parts.next()?.parse::<u64>().ok()?;
    let hours = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some()
        || ms.len() != 3
        || !ms.bytes().all(|b| b.is_ascii_digit())
        || minutes >= 60
        || seconds >= 60
        || hours > 168
    {
        return None;
    }
    Some(((hours * 60 + minutes) * 60 + seconds) * 1000 + ms.parse::<u64>().ok()?)
}
pub fn decode(bytes: &[u8]) -> Option<Track> {
    if bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    let mut lines = std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim);
    let mut cues = Vec::new();
    while let Some(line) = lines.next() {
        if line == "NOTE" || line.starts_with("NOTE ") || matches!(line, "STYLE" | "REGION") {
            for s in lines.by_ref() {
                if s.is_empty() {
                    break;
                }
            }
            continue;
        }
        let Some((lo, hi)) = line.split_once("-->") else {
            continue;
        };
        let (Some(start), Some(end)) = (
            timestamp(lo.trim()),
            hi.split_whitespace().next().and_then(timestamp),
        ) else {
            continue;
        };
        if start >= end {
            continue;
        }
        let mut text = String::new();
        for line in lines.by_ref() {
            if line.is_empty() {
                break;
            }
            if text.len() > 1024 {
                continue;
            }
            let plain = synopsis(line);
            if !plain.is_empty() {
                if !text.is_empty() {
                    text.push('\n')
                }
                text.push_str(&plain)
            }
        }
        if !text.is_empty() {
            cues.push(Cue { start, end, text })
        }
        if cues.len() > 16000 {
            return None;
        }
    }
    cues.sort_by_key(|cue| cue.start);
    // Each block records its last expiry and that of the entire prefix.
    // This keeps long-running cues visible across many short dialogue lines.
    let mut latest = 0;
    let ends = cues
        .chunks(BLOCK)
        .map(|chunk| {
            let end = chunk.iter().map(|cue| cue.end).max().unwrap();
            latest = latest.max(end);
            (end, latest)
        })
        .collect();
    (!cues.is_empty()).then_some(Track(cues, ends))
}
impl Track {
    // Compare visible indices to avoid redrawing on every clock event.
    fn active(&self, ms: u64) -> [Option<usize>; 3] {
        let hi = self.0.partition_point(|cue| cue.start <= ms);
        let mut found = [None; 3];
        let mut count = 0;
        for b in (0..hi.div_ceil(BLOCK)).rev() {
            let (end, prefix) = self.1[b];
            if prefix <= ms {
                break;
            }
            if end <= ms {
                continue;
            }
            for i in (b * BLOCK..hi.min((b + 1) * BLOCK)).rev() {
                if ms < self.0[i].end {
                    found[count] = Some(i);
                    count += 1;
                    if count == found.len() {
                        return found;
                    }
                }
            }
        }
        found
    }
}
/// The fonts have no Asian or Arabic letters: such a name is told in English.
fn readable(label: &str, lang: &str) -> String {
    if !label.chars().any(|c| c >= '\u{590}' && !('\u{1e00}'..'\u{2c00}').contains(&c)) {
        return label.chars().take(60).collect();
    }
    let known = [("ja", "Japanese"), ("jp", "Japanese"), ("ko", "Korean"), ("zh", "Chinese"), ("ar", "Arabic"), ("he", "Hebrew"), ("th", "Thai"), ("hi", "Hindi"), ("fa", "Persian")];
    let name = known.iter().find(|k| lang.to_ascii_lowercase().starts_with(k.0)).map_or("", |k| k.1);
    // Without a language code the letters say it.
    let any = |from: char, to: char| label.chars().any(|c| (from..=to).contains(&c));
    let letters = if any('\u{3040}', '\u{30ff}') || label.contains("日本") {
        "Japanese"
    } else if any('\u{ac00}', '\u{d7af}') {
        "Korean"
    } else if any('\u{4e00}', '\u{9fff}') {
        "Chinese"
    } else {
        ""
    };
    let name = if !name.is_empty() { name } else if !letters.is_empty() { letters } else if lang.is_ascii() && !lang.is_empty() { lang } else { "Subtitles" };
    name.chars().take(60).collect()
}
#[derive(Default)]
pub struct Captions {
    choices: Vec<(String, String)>,
    choice: usize,
    preferred: usize,
    cached: usize,
    key: Option<String>,
    track: Track,
    pub size: u64,
    pub delay_ms: i64,
    failed: bool,
}
impl Captions {
    pub fn plan(response: &Value, size: u64) -> Option<Self> {
        let tracks = &response["result"]["tracks"];
        if !tracks.is_null() && !tracks.is_array() {
            return None;
        }
        let mut choices = Vec::new();
        let mut preferred = 0;
        // Some titles have more than anybody looks through.
        for item in list(&response["result"]["tracks"]).iter().take(20) {
            let url = item["caption"].as_str()?;
            let id = url.strip_prefix("/scarlet/caption/")?;
            if id.len() != 36 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let label = [strv(&item["label"]), strv(&item["lang"]), "Subtitles"]
                .into_iter()
                .find(|s| !s.is_empty())?;
            if preferred == 0
                && [label, strv(&item["lang"])].iter().any(|v| {
                    matches!(
                        v.split(|c: char| !c.is_ascii_alphabetic())
                            .next()
                            .unwrap_or("")
                            .to_ascii_lowercase()
                            .as_str(),
                        "en" | "eng" | "english"
                    )
                })
            {
                preferred = choices.len() + 1
            }
            choices.push((readable(label, strv(&item["lang"])), url.to_owned()));
        }
        Some(Self {
            preferred: if choices.is_empty() {
                0
            } else {
                preferred.max(1)
            },
            choices,
            size: size.clamp(50, 200),
            ..Default::default()
        })
    }
    pub fn label(&self) -> &str {
        if self.choices.is_empty() {
            "Unavailable"
        } else if self.failed {
            "Unavailable · Full player"
        } else if self.key.is_some() {
            "Loading…"
        } else if self.choice == 0 {
            "Off"
        } else {
            &self.choices[self.choice - 1].0
        }
    }
    pub fn chosen(&self) -> Option<String> {
        Some(self.choices.get(self.choice.checked_sub(1)?)?.0.clone())
    }
    /// Off, then every track.
    pub fn names(&self) -> Vec<&str> {
        std::iter::once("Off").chain(self.choices.iter().map(|c| c.0.as_str())).collect()
    }
    /// The row of names() that is on.
    pub fn at(&self) -> usize {
        self.choice
    }
    pub fn choose(&mut self, row: usize, key: String) -> Option<String> {
        self.choice = row.min(self.choices.len());
        self.select(key)
    }
    pub fn pick(&mut self, label: &str, key: String) -> Option<String> {
        self.choice = self.choices.iter().position(|c| c.0 == label)? + 1;
        self.select(key)
    }
    pub fn cycle(&mut self, reverse: bool, key: String) -> Option<String> {
        let n = self.choices.len() + 1;
        self.choice = (self.choice + if reverse { n - 1 } else { 1 }) % n;
        self.select(key)
    }
    pub fn toggle(&mut self, key: String) -> Option<String> {
        self.choice = if self.choice == 0 { self.preferred } else { 0 };
        self.select(key)
    }
    fn select(&mut self, key: String) -> Option<String> {
        self.failed = false;
        if self.choice == 0 || self.choice == self.cached {
            self.key = None;
            return None;
        }
        self.key = (self.choice != 0).then_some(key);
        self.choice
            .checked_sub(1)
            .map(|i| self.choices[i].1.clone())
    }
    pub fn receive(&mut self, key: &str, track: Option<Track>) -> bool {
        if self.key.as_deref() != Some(key) {
            return false;
        }
        self.key = None;
        self.failed = track.is_none();
        if let Some(track) = track {
            self.track = track;
            self.cached = self.choice;
            self.preferred = self.choice;
        }
        true
    }
    fn cue_time(&self, ms: u64) -> Option<u64> {
        ms.checked_add_signed(-self.delay_ms)
    }
    fn visible(&self, ms: u64) -> [Option<usize>; 3] {
        self.cue_time(ms)
            .map_or([None; 3], |t| self.track.active(t))
    }
    pub fn next_boundary(&self, ms: u64) -> Option<u64> {
        if self.choice == 0 || self.choice != self.cached {
            return None;
        }
        let track = &self.track;
        let Some(ms) = self.cue_time(ms) else {
            return track.0.first()?.start.checked_add_signed(self.delay_ms);
        };
        let next = track.0.partition_point(|cue| cue.start <= ms);
        track
            .0
            .get(next)
            .map(|cue| cue.start)
            .into_iter()
            .chain(
                track
                    .active(ms)
                    .into_iter()
                    .flatten()
                    .map(|i| track.0[i].end),
            )
            .min()?
            .checked_add_signed(self.delay_ms)
    }
    pub fn changed(&self, a: u64, b: u64) -> bool {
        self.choice != 0 && self.choice == self.cached && self.visible(a) != self.visible(b)
    }
    fn wrap(g: &mut Gpu, text: &str, size: u16, lines: &mut Vec<String>) {
        const WIDTH: f32 = 1610.;
        let mut line = String::new();
        let mut width = 0.;
        let gap = g.measure(" ", size);
        for word in text.split_whitespace() {
            let w = g.measure(word, size);
            if !line.is_empty() && width + gap + w > WIDTH {
                lines.push(std::mem::take(&mut line));
                width = 0.;
            }
            if w > WIDTH || word.chars().nth(256).is_some() {
                // A subtitle without spaces still needs to wrap before the GPU clips it.
                let mut count = 0;
                for c in word.chars() {
                    let advance = g.measure(c.encode_utf8(&mut [0; 4]), size);
                    if width + advance > WIDTH || count == 256 {
                        lines.push(std::mem::take(&mut line));
                        width = 0.;
                        count = 0;
                    }
                    line.push(c);
                    width += advance;
                    count += 1;
                }
            } else {
                if !line.is_empty() {
                    line.push(' ');
                    width += gap;
                }
                line.push_str(word);
                width += w;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    pub fn draw(&self, g: &mut Gpu, ms: u64, hidden: bool) {
        if self.choice == 0 || self.choice != self.cached {
            return;
        }
        let size = (self.size * 42 / 100) as u16;
        let height = size as f32 * 1.27;
        let mut lines = Vec::new();
        for i in self.visible(ms).into_iter().rev().flatten() {
            for text in self.track.0[i].text.lines() {
                Self::wrap(g, text, size, &mut lines);
            }
        }
        for (i, line) in lines.iter().rev().take(3).enumerate() {
            let w = g.measure(line, size).min(1620.) + 36.;
            let y = if hidden { 1008. } else { 807. } - (i + 1) as f32 * height;
            let q = [960. - w / 2., y, w, height];
            g.rect(q, 6., [0., 0., 0., 0.78]);
            g.text(line, q, size, WHITE, true);
        }
    }
}
#[cfg(feature = "diagnostics")]
pub fn check(g: &mut Gpu) {
    let vtt="\u{feff}WEBVTT\r\n\r\nNOTE note\r\n00:00.000 --> 00:09.000\r\nignore\r\n\r\nid\r\n00:01.250 --> 00:03.000 align:start\r\n<i>Hello</i>\r\nworld\r\n\r\n00:02.000 --> 00:04.000\r\nAnother\r\n";
    let track = decode(vtt.as_bytes()).unwrap();
    assert_eq!(track.0.len(), 2);
    assert_eq!(track.0[0].text, "Hello\nworld");
    assert_eq!(track.active(2000), [Some(1), Some(0), None]);
    assert_eq!(track.active(3000), [Some(1), None, None]);
    assert_eq!(track.active(4000), [None; 3]);
    assert_eq!(
        decode(b"1\n01:02:03,456 --> 01:02:04,500\nExample")
            .unwrap()
            .0[0]
            .start,
        3723456
    );
    assert!(decode(b"00:60.000 --> 00:01.000\nno").is_none());
    assert!(decode(&[0xff]).is_none());
    let layered = String::from("00:00.000 --> 00:50.000\nsign\n\n")
        + &"00:01.000 --> 00:02.000\ntext\n\n".repeat(80);
    let layered = decode(layered.as_bytes()).unwrap();
    assert_eq!(layered.active(1000), [Some(80), Some(79), Some(78)]);
    assert_eq!(layered.active(2000), [Some(0), None, None]);
    assert_eq!(layered.active(50000), [None; 3]);
    let mut c=Captions::plan(&serde_json::json!({"result":{"tracks":[{"caption":"/scarlet/caption/123456789012345678901234567890123456","lang":"en"}]}}),100).unwrap();
    assert!(c.cycle(false, "a".into()).is_some());
    assert!(c.cycle(false, "b".into()).is_none());
    assert!(!c.receive("a", None));
    c.cycle(true, "c".into());
    assert!(c.receive("c", Some(track)));
    assert_eq!(c.next_boundary(1000), Some(1250));
    assert_eq!(c.next_boundary(1250), Some(2000));
    assert_eq!(c.next_boundary(2200), Some(3000));
    assert_eq!(c.next_boundary(3200), Some(4000));
    assert_eq!(c.next_boundary(4000), None);
    assert!(c.changed(1249, 1250) && !c.changed(1250, 1999) && c.changed(3999, 4000));
    let mut lines = Vec::new();
    let long = "字幕".repeat(100);
    Captions::wrap(g, &long, 84, &mut lines);
    assert!(lines.len() > 1 && lines.concat() == long);
    assert!(lines.iter().all(|line| g.measure(line, 84) <= 1610.));
    c.delay_ms = 1500;
    assert_eq!(c.next_boundary(500), Some(2750));
    assert!(c.changed(2749, 2750));
    c.delay_ms = -500;
    assert_eq!(c.next_boundary(500), Some(750));
    assert!(c.changed(749, 750));
    c.delay_ms = 0;
    c.draw(g, 2000, true);
    c.draw(g, 1250, false);
    assert!(c.toggle("d".into()).is_none());
    assert!(!c.changed(1000, 2000));
    assert!(c.toggle("e".into()).is_none());
    assert!(c.changed(1000, 2000));
}
