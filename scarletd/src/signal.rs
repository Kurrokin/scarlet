//! What is on the screen now: size, frame rate, range, VRR, sound. Only while somebody looks: GET /signal?since=N answers as soon as
//! something changed, or after 7 s. The open question is the lease. When its connection ends, or nobody asks again, every subscription
//! ends with it, and the TV is asked nothing any more.
use crate::{base::{after, lock, now, spawn}, core, http::{Answer, Bell, Request}, log, luna::{self, Listening}, picture, store};
use serde_json::{json, Value};
use std::{net::TcpStream, sync::Mutex};

const EXT: &str = "luna://com.webos.service.utp.extinputs/";
const VIDEO: &str = "luna://com.webos.service.videooutput/getStatus";
/// The picture on the screen as the TV said it last, listened to all the time, and what else was known the last time somebody looked. So the
/// first picture of a panel has its line (the owner, 2026-12-26).
static LAST: Mutex<(Value, Value)> = Mutex::new((Value::Null, Value::Null));
/// How many pictures for the glass are about to be taken: the live frame rate waits for them.
static HELD: Mutex<u32> = Mutex::new(0);
/// After a change of the input or the picture mode the TV takes a while to make up its mind: a PS5 is a game, no game, and a game again.
const QUIET: f64 = 1500.;
const LONGEST: f64 = 6000.;
#[derive(Default)]
struct Eyes {
    n: u64,
    v: Value,
    bell: Option<Bell>,
    asked: f64,
    /// Raised by every start and end: a word of older ears is not heard.
    turn: u64,
    ears: Vec<Listening>,
    /// Of the HDMI input in front, under the number its pipeline has now.
    inner: Vec<Listening>,
    pipeline: String,
    bound: bool,
    /// The subscription that gives the pipeline's number, when it began, and over which app.
    pipe: Option<Listening>,
    bound_at: f64,
    bound_over: String,
    muted: bool,
    since: f64,
    heard: f64,
}
static EYES: Mutex<Option<Eyes>> = Mutex::new(None);
fn eyes<T>(f: impl FnOnce(&mut Eyes) -> T) -> T {
    f(lock(&EYES).get_or_insert_with(Eyes::default))
}
impl Eyes {
    fn answer(&self) -> Value {
        let mut v = self.v.clone();
        v["n"] = json!(self.n);
        v
    }
    fn put(&mut self, change: Value) {
        if !self.v.is_object() {
            self.v = json!({})
        }
        let mut new = false;
        for (k, v) in change.as_object().into_iter().flatten() {
            if self.v[k] != *v {
                self.v[k] = v.clone();
                new = true
            }
        }
        if new {
            self.n += 1;
            let v = self.answer();
            if let Some(b) = self.bell.take() {
                self.asked = now();
                b.say(v);
            }
        }
    }
    /// What is said now may be wrong for a moment.
    fn doubt(&mut self) {
        self.heard = now();
        if self.v["calm"] != false {
            self.since = self.heard;
            self.put(json!({"calm":false}));
            let turn = self.turn;
            after(QUIET as u64 + 20, move || settle(turn));
        }
    }
    fn deaf(&mut self) {
        if self.v["app"].is_string() {
            lock(&LAST).1 = std::mem::take(&mut self.v)
        }
        self.turn += 1;
        self.ears.clear();
        self.release()
    }
    /// The HDMI input is let go; what is known of it stays.
    fn release(&mut self) {
        self.inner.clear();
        self.pipe = None;
        self.pipeline.clear();
        self.bound = false
    }
}
pub fn watch() {
    luna::subscribe(VIDEO, json!({}), || lock(&LAST).0 = Value::Null, |r| if r["video"].is_array() {
        lock(&LAST).0 = video(&r)
    })
}
/// What is on the screen over this app without asking anybody.
fn remembered(app: &str) -> Option<Value> {
    let (mut v, old) = lock(&LAST).clone();
    if !v.is_object() {
        return None;
    }
    if old["app"] == app {
        // Only what belongs to the same kind of picture; how many frames come has to be said anew.
        for k in ["mode", "game", "out", "vrr", "audio"] {
            if v[k].is_null() && !old[k].is_null() {
                v[k] = old[k].clone()
            }
        }
    }
    (v["app"], v["calm"]) = (json!(app), json!(true));
    Some(v)
}
pub fn known() -> Option<Value> {
    let app = core::front();
    eyes(|e| (!e.ears.is_empty() && e.v["app"] == app.as_str() && !e.v["w"].is_null()).then(|| e.answer())).or_else(|| remembered(&app).map(|mut v| {
        v["n"] = json!(0);
        v
    }))
}
/// While this lives nobody holds the HDMI input: the TV gives no picture of one for the glass as long as the live frame rate is listened to.
pub struct Hold(());
/// The second: whether the input was held until now.
pub fn hold() -> (Hold, bool) {
    *lock(&HELD) += 1;
    (Hold(()), eyes(|e| {
        let was = e.pipe.is_some();
        e.release();
        was
    }))
}
impl Drop for Hold {
    fn drop(&mut self) {
        let left = {
            let mut n = lock(&HELD);
            *n -= 1;
            *n
        };
        if left == 0 {
            eyes(|e| if !e.ears.is_empty() { bind(e) })
        }
    }
}
fn settle(turn: u64) {
    eyes(|e| if e.turn == turn && e.v["calm"] == false {
        let t = now();
        if t - e.heard >= QUIET || t - e.since >= LONGEST {
            e.put(json!({"calm":true}));
            bind(e)
        } else {
            after(200, move || settle(turn));
        }
    })
}
/// The words of the TV for the kind of light.
fn range(hdr: &str) -> &'static str {
    let t = hdr.to_ascii_lowercase();
    if t.contains("dolby") { "Dolby Vision" } else if t.is_empty() || t == "none" || t == "sdr" { "SDR" } else if t.contains("hlg") { "HLG" }
    else if t.contains("10+") || t.contains("10plus") || t.contains("10p") { "HDR10+" } else if t.contains("10") { "HDR10" } else { "HDR" }
}
fn vrr(kind: &str) -> &'static str {
    let t = kind.to_ascii_lowercase();
    if matches!(t.as_str(), "" | "off" | "fixed" | "none") { "" } else if t.contains("free") { "FreeSync" } else if t.contains("sync") { "G-Sync" } else { "VRR" }
}
fn sound(codec: &str) -> &'static str {
    let t = codec.trim_start_matches("AUDIO_CODEC_").to_ascii_lowercase();
    let has = |all: &[&str]| all.iter().any(|w| t.contains(w));
    if has(&["atmos"]) { "Dolby Atmos" } else if has(&["dolby", "ac3", "ac-3", "ac4", "ac-4", "truehd", "mat", "mlp"]) { "Dolby Audio" } else if has(&["dts"]) { "DTS" }
    else if has(&["pcm"]) { "PCM" } else if has(&["aac"]) { "AAC" } else { "" }
}
/// The picture on the screen, out of what the video service says about all of them.
fn video(r: &Value) -> Value {
    let Some(v) = store::list(&r["video"]).iter().find(|v| v["sink"] == "MAIN" && v["connected"] == true && v["width"].as_i64().unwrap_or(0) > 0) else {
        return json!({"w":0,"h":0,"hz":0,"interlaced":false,"source":"","hdr":"","pixel":"","allm":false,"vrr":"","fps":0,"audio":""});
    };
    let i = &v["videoInfo"];
    // The size the source sends; what the TV makes of it is another one.
    let side = |k: &str| v["sourceInput"][k].as_i64().filter(|n| *n > 0).or(v[k].as_i64()).unwrap_or(0);
    let hdmi = v["connectedSource"] == "HDMI";
    let mut out = json!({"w":side("width"),"h":side("height"),"hz":v["frameRate"].as_f64().unwrap_or(0.).round() as i64,"interlaced":v["scanType"].as_str().unwrap_or("").to_ascii_lowercase().contains("interlace"),
        "source":if hdmi { "HDMI" } else { "app" },"hdr":range(i["hdrType"].as_str().unwrap_or("")),"pixel":i["pixelEncoding"].as_str().unwrap_or(""),"allm":i["allmEnabled"] == true});
    if !hdmi {
        for k in ["vrr", "audio"] {
            out[k] = json!("")
        }
        out["fps"] = json!(0)
    }
    out
}
fn listen(turn: u64, uri: String, params: Value, word: impl Fn(&mut Eyes, &Value) + Send + 'static) -> Listening {
    luna::listen(uri, params, move |r| if r["returnValue"] != false { eyes(|e| if e.turn == turn { word(e, &r) }) }, || {})
}
fn start(e: &mut Eyes) {
    e.deaf();
    let turn = e.turn;
    e.v = remembered(&core::front()).unwrap_or_else(|| json!({"calm":true}));
    // Another mode than the last time is no change under way.
    if let Some(v) = e.v.as_object_mut() {
        v.remove("mode");
    }
    e.n += 1;
    e.ears.push(listen(turn, VIDEO.into(), json!({"subscribe":true}), move |e, r| {
        if !r["video"].is_array() {
            return;
        }
        let v = video(r);
        if !e.v["source"].is_null() && e.v["source"] != v["source"] {
            e.doubt()
        }
        let hdmi = v["source"] == "HDMI";
        e.muted = store::list(&r["video"]).iter().any(|v| v["sink"] == "MAIN" && v["muted"] == true);
        e.put(v);
        if e.pipe.is_some() && now() - e.bound_at < TRIAL && (!hdmi || e.muted) && core::front() == e.bound_over {
            // The picture went just as the listening began, and nobody opened anything else.
            strike(e)
        } else {
            bind(e)
        }
    }));
    e.ears.push(listen(turn, "luna://com.webos.settingsservice/getSystemSettings".into(), json!({"category":"picture","keys":["pictureMode"],"subscribe":true}), |e, r| {
        let Some(mode) = r["settings"]["pictureMode"].as_str() else { return };
        if e.v["mode"].is_string() && e.v["mode"] != mode {
            e.doubt()
        }
        e.put(json!({"mode":mode,"game":picture::base(mode) == "game"}))
    }));
    // Where the sound comes from, for the line without a picture.
    spawn(move || {
        let out = luna::settings(json!({"category":"sound","keys":["soundOutput"]}))["soundOutput"].take();
        eyes(|e| if e.turn == turn { e.put(json!({"out":out})) })
    });
    spawn(move || loop {
        crate::base::sleep(1000);
        let done = eyes(|e| {
            if e.turn == turn && e.bell.is_none() && now() - e.asked > 2500. {
                e.deaf()
            }
            e.turn != turn
        });
        if done {
            break;
        }
    })
}
/// The live frame rate and the kind of sound of an HDMI input: asked as LG's own Game Optimizer asks. The number it goes by holds while
/// this subscription does, and changes with the input.
/// Only over a picture that stands: while the TV makes up its mind it goes dark by itself.
fn bind(e: &mut Eyes) {
    if e.v["source"] != "HDMI" || e.muted || e.bound || e.v["calm"] == false || *lock(&HELD) > 0 || store::config()["signalBind"] == false || strikes() > 1 {
        return;
    }
    e.bound = true;
    let turn = e.turn;
    (e.bound_at, e.bound_over) = (now(), core::front());
    after(TRIAL as u64 + 100, move || eyes(|e| if e.turn == turn && e.pipe.is_some() && strikes() > 0 {
        // It stood the test: an earlier strike was a coincidence, such as a console that turned off.
        spawn(|| store::remember("signalStrikes", Value::Null))
    }));
    e.pipe = Some(listen(turn, format!("{EXT}bind"), json!({"subscribe":true}), move |e, r| {
        let id = match &r["broadcastId"] {
            Value::String(s) => s.clone(),
            Value::Null => return,
            v => v.to_string(),
        };
        if id.is_empty() || id == e.pipeline {
            return;
        }
        e.inner.clear();
        e.pipeline = id.clone();
        let mine = id.clone();
        e.inner.push(listen(turn, format!("{EXT}getVRRInfo"), json!({"pipelineId":id,"mode":"GameOptimizer","interval":1000,"subscribe":true}), move |e, r| {
            let v = &r["vrrInfo"];
            if e.pipeline == mine && v.is_object() {
                e.put(json!({"vrr":vrr(v["vrrType"].as_str().unwrap_or("")),"fps":v["frameRate"].as_f64().unwrap_or(0.).round() as i64}))
            }
        }));
        let mine = id.clone();
        e.inner.push(listen(turn, format!("{EXT}getCurrentAudioCodecType"), json!({"pipelineId":id,"subscribe":true}), move |e, r| {
            if let Some(c) = r["audioCodecType"].as_str().filter(|_| e.pipeline == mine) {
                e.put(json!({"audio":sound(c)}))
            }
        }))
    }))
}
/// So long the picture is watched after `bind`. LG's own Game Optimizer (/usr/palm/applications/com.webos.app.gameoptimizer/main.js) makes the
/// same three calls over a running HDMI picture: bind {subscribe:true}, getVRRInfo and getCurrentAudioCodecType. But a picture is worth more
/// than its frame rate.
const TRIAL: f64 = 2500.;
/// How often in a row the picture went with it. A new version of the service tries again.
fn strikes() -> i64 {
    let s = store::remembered("signalStrikes");
    s["n"].as_i64().filter(|_| s["version"] == env!("CARGO_PKG_VERSION")).unwrap_or(0)
}
/// It ends at once. It counts only when the same app is still there a while later: after a press of Home the picture can go before the TV
/// says that another app came. After the second time it is not tried again.
fn strike(e: &mut Eyes) {
    e.inner.clear();
    e.pipe = None;
    e.pipeline.clear();
    e.put(json!({"vrr":"","fps":0,"audio":""}));
    let over = e.bound_over.clone();
    after(1500, move || if core::awake() && core::front() == over {
        let n = strikes() + 1;
        log!("the picture went as the live frame rate was asked for ({n}): {}", if n > 1 { "not asked any more by this version" } else { "asked again the next time" });
        store::remember("signalStrikes", json!({"n":n,"version":env!("CARGO_PKG_VERSION")}))
    });
}
/// GET /signal?since=N
pub fn wait(r: &Request, stream: &TcpStream) -> Answer {
    if !core::awake() && !core::core().power.is_empty() {
        return json!({"off":true}).into();
    }
    let front = core::front();
    let Some((bell, waiter)) = Bell::pair() else { return json!({"off":true}).into() };
    let known = eyes(|e| {
        e.asked = now();
        if e.ears.is_empty() {
            start(e)
        }
        if e.v["app"] != front.as_str() {
            e.put(json!({"app":front}))
        }
        if r.param("since") != e.n.to_string() {
            return Some(e.answer());
        }
        if let Some(b) = e.bell.replace(bell.clone()) {
            b.say(json!({"n":e.n,"off":true}));
        }
        None
    });
    if let Some(v) = known {
        return v.into();
    }
    let (word, left) = waiter.wait(stream, 7000);
    eyes(|e| {
        if e.bell.as_ref().is_some_and(|b| b.same(&bell)) {
            e.bell = None;
            e.asked = now();
            // Whoever looked has gone.
            if left {
                e.deaf()
            }
        }
        word.unwrap_or_else(|| e.answer())
    }).into()
}
/// Something else is in front.
pub fn front(id: &str) {
    let id = id.to_owned();
    eyes(|e| if !e.ears.is_empty() {
        e.doubt();
        e.put(json!({"app":id}))
    })
}
/// The picture mode as the TV said it last; None while nobody listens.
pub fn mode() -> Option<String> {
    eyes(|e| e.v["mode"].as_str().filter(|_| !e.ears.is_empty()).map(str::to_owned))
}
/// The TV turns off, or the screensaver starts.
pub fn stop(why: &str) {
    eyes(|e| if !e.ears.is_empty() {
        log!("nobody looks at the signal any more ({why})");
        e.deaf();
        if let Some(b) = e.bell.take() {
            b.say(json!({"off":true}));
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_of_the_tv() {
        assert_eq!(["dolbyVision", "", "none", "HDR10", "hdr10Plus", "HLG", "technicolor"].map(range), ["Dolby Vision", "SDR", "SDR", "HDR10", "HDR10+", "HLG", "HDR"]);
        assert_eq!(["off", "VRR", "gsync", "FreeSync", "fixed"].map(vrr), ["", "VRR", "G-Sync", "FreeSync", ""]);
        assert_eq!(["AUDIO_CODEC_PCM", "AUDIO_CODEC_DOLBY_ATMOS", "ac3", "DTS", "?"].map(sound), ["PCM", "Dolby Atmos", "Dolby Audio", "DTS", ""]);
        let v = video(&json!({"video":[{"sink":"MAIN","connected":true,"connectedSource":"HDMI","width":3840,"height":2160,"frameRate":119.9,"scanType":"progressive","videoInfo":{"hdrType":"HDR10","allmEnabled":true}}]}));
        assert_eq!((&v["w"], &v["hz"], &v["hdr"], &v["allm"], &v["vrr"]), (&json!(3840), &json!(120), &json!("HDR10"), &json!(true), &Value::Null));
        // Nothing on the screen: what was known of the last picture goes.
        assert_eq!(video(&json!({"video":[{"sink":"MAIN","connected":false,"width":0}]}))["fps"], 0);
    }
    #[test]
    fn a_first_line_out_of_what_is_known() {
        *lock(&LAST) = (Value::Null, json!({"app":"com.webos.app.hdmi3","game":true,"fps":97,"vrr":"VRR","mode":"game"}));
        assert!(remembered("com.webos.app.hdmi3").is_none(), "the TV has said nothing yet");
        lock(&LAST).0 = json!({"w":3840,"h":2160,"hz":120,"source":"HDMI"});
        let v = remembered("com.webos.app.hdmi3").unwrap();
        assert!(v["w"] == 3840 && v["game"] == true && v["vrr"] == "VRR" && v["fps"].is_null() && v["calm"] == true && v["app"] == "com.webos.app.hdmi3");
        let v = remembered("com.webos.app.hdmi1").unwrap();
        assert!(v["w"] == 3840 && v["game"].is_null() && v["app"] == "com.webos.app.hdmi1", "another input knows nothing of a game");
        *lock(&LAST) = (Value::Null, Value::Null)
    }
    /// Alone in this test: the state is one for the whole service.
    #[test]
    fn doubt_and_the_end() {
        eyes(|e| {
            e.turn = 7;
            e.v = json!({"calm":true,"mode":"game"});
            let n = e.n;
            e.put(json!({"mode":"game"}));
            assert_eq!(e.n, n, "the same again wakes nobody");
            e.doubt();
            assert_eq!(e.v["calm"], false);
            (e.heard, e.since) = (now() - 1600., now() - 1600.)
        });
        settle(6);
        assert_eq!(eyes(|e| e.v["calm"].clone()), false, "a word of an older turn");
        settle(7);
        assert_eq!(eyes(|e| e.v["calm"].clone()), true);
        eyes(|e| {
            (e.v["calm"], e.heard, e.since) = (json!(false), now(), now() - 6100.)
        });
        settle(7);
        assert_eq!(eyes(|e| e.v["calm"].clone()), true, "it never waits longer than six seconds");
        let (bell, waiter) = Bell::pair().unwrap();
        eyes(|e| {
            e.bell = Some(bell);
            e.put(json!({"fps":97}))
        });
        let (a, b) = (std::net::TcpListener::bind("127.0.0.1:0").unwrap(), ());
        let _ = b;
        let s = TcpStream::connect(a.local_addr().unwrap()).unwrap();
        assert_eq!(waiter.wait(&s, 10).0.unwrap()["fps"], 97);
        eyes(|e| {
            e.deaf();
            assert!(e.turn == 8 && e.ears.is_empty() && e.pipeline.is_empty())
        })
    }
}
