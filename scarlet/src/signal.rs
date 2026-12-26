//! What is on the screen now, for the line at the bottom of Quick Settings and of the menu of an input: size, frame rate, range, VRR,
//! game mode, sound. The service listens to the TV as long as the question here is open (scarletd/src/signal.rs), and only then.
use super::*;

/// One mark of the line.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Mark {
    pub text: String,
    /// What is left of it where there is no room.
    pub short: String,
    pub glyph: &'static str,
    pub colour: [f32; 4],
}
#[derive(Clone, PartialEq, Debug, Default)]
pub(crate) struct Line {
    pub text: String,
    /// The same with the widest numbers.
    pub room: String,
    pub marks: Vec<Mark>,
    /// Which marks give up room first.
    pub order: Vec<usize>,
    /// A box around each mark; else a dot between them.
    pub boxes: bool,
}
impl Line {
    /// Plain words in white, unless the viewer wants the boxes or the colours back (the owner, 2026-12-26).
    pub fn dressed(mut self, cfg: &Value) -> Self {
        self.boxes = cfg["quickInfoBoxes"] == true;
        if cfg["quickInfoColour"] != true {
            for m in &mut self.marks {
                m.colour = PLAIN
            }
        }
        self
    }
}
pub(crate) const PLAIN: [f32; 4] = [0.902, 0.902, 0.918, 1.];
/// 4K is told by the width: Apple TV sends 3840 x 1920 for a wide film.
fn size(w: i64, h: i64, interlaced: bool) -> String {
    match w {
        7600.. => "8K".into(),
        3800.. => "4K".into(),
        2540..=2580 => "1440p".into(),
        1900..=1940 if !interlaced => "1080p".into(),
        1260..=1300 => "720p".into(),
        _ => format!("{h}{}", if interlaced { "i" } else { "p" }),
    }
}
/// The line for what the service said. `out`: the name of the sound output, for a screen without a video.
pub(crate) fn line(s: &Value, out: &str) -> Line {
    let mark = |text: &str, short: &str, colour| Mark { text: text.into(), short: short.into(), glyph: "", colour };
    let n = |k: &str| s[k].as_i64().unwrap_or(0);
    if s["w"].is_null() {
        return Line::default();
    }
    if n("w") == 0 {
        let port = strv(&s["app"]).strip_prefix("com.webos.app.hdmi").unwrap_or("");
        let text = if port.is_empty() { "Nothing is playing".to_owned() } else { format!("HDMI {port} · No signal") };
        let marks: Vec<Mark> = if out.is_empty() || !port.is_empty() { vec![] } else { vec![Mark { glyph: "volume", ..mark(out, out, PLAIN) }] };
        return Line { room: text.clone(), text, marks, ..Line::default() };
    }
    let what = size(n("w"), n("h"), s["interlaced"] == true);
    // Over HDMI the frames a console really makes, where the TV follows them; else the rate the picture comes at.
    let vrr = strv(&s["vrr"]);
    let (number, unit) = if n("fps") > 0 && !vrr.is_empty() { (n("fps"), "fps") } else if s["source"] == "HDMI" { (n("hz"), "Hz") } else { (n("hz"), "fps") };
    let (text, room) = if number > 0 { (format!("{what} · {number} {unit}"), format!("{what} · {} {unit}", if number > 99 || !vrr.is_empty() { "000" } else { "00" })) } else { (what.clone(), what) };
    let mut marks = vec![];
    let mut order = vec![];
    let range = strv(&s["hdr"]);
    if !range.is_empty() {
        marks.push(mark(range, if range == "Dolby Vision" { "DV" } else { range }, match range { "SDR" => PLAIN, "Dolby Vision" => [0.788, 0.651, 1., 1.], _ => [1., 0.769, 0.420, 1.] }))
    }
    if !vrr.is_empty() {
        marks.push(mark(vrr, vrr, [0.498, 0.878, 0.651, 1.]))
    }
    let (game, low) = (s["game"] == true, s["allm"] == true);
    if game || low {
        // The gamepad says game mode; the words are LG's name for what a console asks for.
        order.push(marks.len());
        marks.push(Mark { glyph: if game { "game" } else { "bolt" }, ..mark(if low { "Low latency" } else { "" }, "", PLAIN) })
    }
    let sound = strv(&s["audio"]);
    if range == "Dolby Vision" {
        order.push(0)
    }
    if !sound.is_empty() {
        let short = sound.strip_prefix("Dolby ").unwrap_or(sound);
        order.push(marks.len());
        marks.push(mark(sound, if short == "Audio" { "Dolby" } else { short }, if sound.starts_with("Dolby") { [0.549, 0.769, 1., 1.] } else if sound == "DTS" { [1., 0.620, 0.490, 1.] } else { PLAIN }))
    }
    Line { text, room, marks, order, boxes: false }
}
/// The names of the sound outputs (tv/tv-settings.js).
pub(crate) fn output(s: &Value) -> &'static str {
    match strv(&s["out"]) {
        "tv_speaker" => "TV speakers",
        "external_arc" => "HDMI sound",
        "external_optical" => "Optical",
        "bt_soundbar" | "tv_speaker_bluetooth" => "Bluetooth",
        "headphone" => "Headphones",
        "" => "",
        _ => "Sound",
    }
}
/// The checks from before 2026-12-26 count the questions that go out.
#[cfg(feature = "diagnostics")]
pub(crate) static ASK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
impl Shell {
    /// Keeps the question open while something shows the answer, and hangs up when nothing does.
    pub(super) fn follow_signal(&mut self) {
        #[cfg(feature = "diagnostics")]
        if !ASK.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let now = Instant::now();
        let info = get(&self.data, "settings")["quickInfo"] != false;
        let shows = |m: &Menu| m.kind == Hdmi || m.kind == Quick && info;
        // The way in belongs to the picture alone: every listener costs the TV a process.
        let wanted = !self.closing && !self.panel_parked() && self.sky.is_none() && !self.starting() && self.menus.iter().any(|m| shows(m) && now - m.opened > Duration::from_millis(300));
        let asked = self.wait.contains("signal");
        if wanted && !asked && self.signal_at.is_none_or(|t| now >= t) {
            self.signal_at = None;
            let n = get(&self.data, "signal")["n"].as_u64().unwrap_or(0);
            self.request("signal", &format!("/signal?since={n}"), None)
        } else if !wanted && asked {
            self.svc.cancel_signal()
        }
    }
    /// True when something that is drawn changed.
    pub(super) fn signal_reply(&mut self, result: Result<Value, String>) -> bool {
        let v = match result {
            Ok(v) if v["off"] != true => v,
            _ => {
                self.signal_at = Some(Instant::now() + Duration::from_secs(2));
                return false;
            }
        };
        let old = get(&self.data, "signal").clone();
        // While the TV makes up its mind the numbers go on, and what stands beside them waits, so all of it changes in one go.
        let mut new = v;
        if new["calm"] == false && old["w"].is_number() && old["app"] == new["app"] {
            for k in ["mode", "game", "hdr", "vrr", "allm", "audio"] {
                new[k] = old[k].clone()
            }
        }
        let changed = ["app", "mode", "game", "calm"].map(|k| old[k] != new[k]);
        let seen = line(&old, output(&old)) != line(&new, output(&new));
        self.data.insert("signal".into(), new);
        if changed[0] {
            self.refresh_drawer()
        }
        if changed.contains(&true) {
            self.hdmi_moved()
        }
        seen || changed.contains(&true)
    }
}
#[cfg(feature = "diagnostics")]
pub(super) fn check() {
    let words = |v: Value| { let l = line(&v, "Optical"); (l.text, l.marks.iter().map(|m| if m.text.is_empty() { format!("@{}", m.glyph) } else { m.text.clone() }).collect::<Vec<_>>().join(", ")) };
    let hdmi = |more: Value| { let mut v = json!({"app":"com.webos.app.hdmi1","source":"HDMI","w":3840,"h":2160,"hz":120,"hdr":"HDR10","vrr":"","fps":0,"audio":"PCM","allm":false,"game":false}); v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); v };
    assert_eq!(words(hdmi(json!({}))), ("4K · 120 Hz".into(), "HDR10, PCM".into()));
    assert_eq!(words(hdmi(json!({"vrr":"G-Sync","fps":97,"game":true,"allm":true}))), ("4K · 97 fps".into(), "HDR10, G-Sync, Low latency, PCM".into()));
    assert_eq!(words(hdmi(json!({"game":true}))).1, "HDR10, @game, PCM");
    // A wide film of Apple TV is 4K as well; an old recorder sends half pictures.
    assert_eq!(words(json!({"source":"app","w":3840,"h":1920,"hz":24,"hdr":"Dolby Vision"})), ("4K · 24 fps".into(), "Dolby Vision".into()));
    assert_eq!(words(hdmi(json!({"w":1920,"h":1080,"hz":50,"interlaced":true,"hdr":"SDR"}))).0, "1080i · 50 Hz");
    assert_eq!(words(json!({"app":"com.aurora.scarlet","w":0})), ("Nothing is playing".into(), "Optical".into()));
    assert_eq!(words(json!({"app":"com.webos.app.hdmi2","w":0})).0, "HDMI 2 · No signal");
    assert_eq!(line(&Value::Null, ""), Line::default());
    let one = |cfg: Value| line(&hdmi(json!({"vrr":"VRR","fps":97})), "").dressed(&cfg);
    assert!(!one(json!({})).boxes && one(json!({})).marks.iter().all(|m| m.colour == PLAIN), "clear, in black and white");
    let old = one(json!({"quickInfoBoxes":true,"quickInfoColour":true}));
    assert!(old.boxes && old.marks[0].colour != PLAIN);
    // The marks do not move with the numbers.
    assert_eq!(line(&hdmi(json!({"vrr":"VRR","fps":97})), "").room, line(&hdmi(json!({"vrr":"VRR","fps":119})), "").room);
    println!("The line about the picture OK")
}
