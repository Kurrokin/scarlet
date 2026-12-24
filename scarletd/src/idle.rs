//! Whether something plays (tv/idle.js): what the TV says about media and its pipelines, read carefully, because the answers are often
//! empty or late.
use crate::store::list;
use serde_json::Value;

fn state(v: &Value) -> String {
    let s = ["playState", "playbackState", "mediaState", "pipelineState", "state"].iter().find_map(|k| v[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("").to_lowercase();
    s.strip_prefix("playstate_").map(str::to_owned).unwrap_or(s)
}
fn inactive(s: &str) -> bool {
    matches!(s, "pause" | "paused" | "pauses" | "stop" | "stopp" | "stoped" | "stopped" | "idle" | "ended" | "endofstream" | "suspended" | "closed" | "unloaded" | "ready")
}
fn active(s: &str) -> bool {
    matches!(s, "play" | "playing" | "buffering" | "seeking" | "loading" | "preroll")
}
fn id(v: &Value) -> &str {
    v["mediaId"].as_str().or(v["id"].as_str()).unwrap_or("")
}
fn plays(v: &Value) -> bool {
    v["playing"] == true || active(&state(v))
}
pub fn is_input(app: &str) -> bool {
    let a = app.to_lowercase();
    let Some(rest) = a.strip_prefix("com.webos.app.") else { return false };
    let hdmi = ["ad", "fooddelivery", "nais", "overlaycontainer"].iter().find_map(|p| rest.strip_prefix(p)).unwrap_or(rest);
    hdmi.starts_with("hdmi") || ["externalinput", "tvpassthrough", "livetv", "camera"].iter().any(|p| rest.starts_with(p))
}
/// The pipelines as a list: a bare one, one in a wrapper, or the TV's word that there is none. None when the read failed.
pub fn pipelines(v: &Value) -> Option<&[Value]> {
    if v.is_array() {
        return Some(list(v));
    }
    if v["returnValue"] != true {
        return None;
    }
    if v["pipelines"].is_array() {
        return Some(list(&v["pipelines"]));
    }
    v["data"].as_str().is_some_and(|d| d.to_lowercase().contains("pipeline empty")).then_some(&[])
}
/// The media report's entries, when it is an answer.
fn media(v: &Value) -> Option<&[Value]> {
    (v["returnValue"] == true && v["foregroundAppInfo"].is_array()).then(|| list(&v["foregroundAppInfo"]))
}
/// Nothing plays, as far as both answers tell.
pub fn quiet(report: &Value, pipes: &Value, front: &str) -> bool {
    let (Some(m), Some(p)) = (media(report), pipelines(pipes)) else { return false };
    if is_input(front) {
        return false;
    }
    let mut idle: Vec<&str> = vec![];
    for i in m {
        if i.is_null() || plays(i) {
            return false;
        }
        let (s, id) = (state(i), id(i));
        if i["playing"] == false || inactive(&s) {
            if !id.is_empty() {
                idle.push(id)
            }
            continue;
        }
        // Netflix can go on saying "starting" after it stopped: its pipeline with an idle state settles that.
        if !id.is_empty() && p.iter().any(|q| self::id(q) == id && inactive(&state(q))) {
            continue;
        }
        if !s.is_empty() || !id.is_empty() {
            return false;
        }
    }
    p.iter().all(|i| {
        if i.is_null() || plays(i) {
            return false;
        }
        if i["playing"] == false || inactive(&state(i)) || idle.contains(&id(i)) {
            return true;
        }
        if !i["resource"].is_array() {
            return false;
        }
        let app = i["currentAppId"].as_str().unwrap_or("");
        let behind = i["is_foreground"] == false && i["is_focus"] == false;
        list(&i["resource"]).is_empty() || behind && !front.is_empty() && !app.is_empty() && app != front
            // An HDMI receiver keeps its resources behind the app in front.
            || behind && i["type"] == "tv" && is_input(app) && list(&i["resource"]).iter().any(|r| r["resource"] == "HDMI_INPUT")
    })
}
/// The TV said something definite about the app in front.
pub fn told(report: &Value, pipes: &Value, front: &str) -> bool {
    let definite = |i: &Value| i["playing"].is_boolean() || inactive(&state(i)) || active(&state(i));
    list(&report["foregroundAppInfo"]).iter().any(definite) || pipelines(pipes).unwrap_or(&[]).iter().any(|i| i["currentAppId"] == front && definite(i))
}
/// Many apps report nothing at all while the viewer browses: an empty answer twice, two seconds apart, counts.
#[derive(Default)]
pub struct Empty(Option<(String, u64, f64)>);
impl Empty {
    pub fn confirm(&mut self, report: &Value, pipes: &Value, front: &str, revision: u64, now: f64) -> bool {
        let empty = quiet(report, pipes, front) && list(&report["foregroundAppInfo"]).is_empty()
            && pipelines(pipes).is_some_and(|p| !p.iter().any(|i| i["currentAppId"] == front));
        if !empty {
            self.0 = None;
            return false;
        }
        match &self.0 {
            Some((app, rev, at)) if app == front && *rev == revision => now - at >= 2000.,
            _ => {
                self.0 = Some((front.into(), revision, now));
                false
            }
        }
    }
}
/// The app in front has something paused, and nothing plays anywhere.
pub fn paused(report: &Value, front: &str) -> bool {
    let Some(m) = media(report).filter(|_| !front.is_empty() && !is_input(front)) else { return false };
    !m.iter().any(plays) && m.iter().any(|i| {
        let s = state(i);
        i["appId"].as_str().is_none_or(|a| a.is_empty() || a == front) && !i.is_null()
            && (matches!(s.as_str(), "pause" | "paused" | "pauses") || i["playing"] == false && s.is_empty())
    })
}
pub fn playing(report: &Value) -> bool {
    media(report).is_some_and(|m| m.iter().any(plays))
}
/// YouTube can leave a preview "loaded" that never starts. The same one 8 s later is not playing.
#[derive(Default)]
pub struct Loaded(Option<(String, f64)>);
impl Loaded {
    pub fn stuck(&mut self, report: &Value, front: &str, now: f64) -> bool {
        let item = match media(report) {
            Some([i]) if front.starts_with("youtube.") && i["appId"] == front && i["playing"] != true && state(i) == "loaded" => i,
            _ => {
                self.0 = None;
                return false;
            }
        };
        let name = format!("{front} {}", id(item));
        match &self.0 {
            Some((n, at)) if *n == name => now - at >= 8000.,
            _ => {
                self.0 = Some((name, now));
                false
            }
        }
    }
}
/// Both answers in a few words, for the log.
pub fn summary(report: &Value, pipes: &Value) -> String {
    let m: Vec<String> = list(&report["foregroundAppInfo"]).iter().map(|i| format!("{}:{}", i["appId"].as_str().unwrap_or("?"), match (state(i), &i["playing"]) {
        (s, _) if !s.is_empty() => s,
        (_, Value::Bool(p)) => if *p { "playing" } else { "not playing" }.into(),
        _ => "?".into(),
    })).collect();
    let p: Vec<String> = pipelines(pipes).unwrap_or(&[]).iter().map(|i| {
        let s = state(i);
        format!("{}:{}{}:{}res{}", i["currentAppId"].as_str().unwrap_or("?"), i["type"].as_str().unwrap_or("?"), if i["is_foreground"] == true { ":front" } else { "" },
            list(&i["resource"]).len(), if s.is_empty() { s } else { format!(":{s}") })
    }).collect();
    format!("media [{}] pipelines [{}]", m.join(", "), p.join(", "))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const YT: &str = "youtube.leanback.v4";
    fn m(v: Value) -> Value {
        json!({"returnValue":true,"foregroundAppInfo":v})
    }
    #[test]
    fn what_counts_as_playing() {
        let none = json!([]);
        assert!(playing(&m(json!([{"appId":YT,"playState":"playing"}]))) && !playing(&m(none.clone())) && !playing(&json!({"returnValue":false})));
        assert!(quiet(&m(json!([{"playState":"PLAYSTATE_PAUSED"}])), &none, YT));
        assert!(!quiet(&m(none.clone()), &json!({"returnValue":false}), YT));
        assert!(quiet(&m(none.clone()), &json!({"returnValue":true,"data":"pipeline empty"}), YT));
        assert!(!quiet(&m(none.clone()), &none, "com.webos.app.hdmi3"));
        let prepared = json!([{"currentAppId":"netflix","is_foreground":false,"is_focus":false,"resource":[{"resource":"VDEC"}]}]);
        assert!(quiet(&m(none.clone()), &prepared, YT) && !quiet(&m(none.clone()), &prepared, "netflix"));
        let starting = m(json!([{"mediaId":"a","playState":"starting"}]));
        assert!(!quiet(&starting, &none, "netflix") && quiet(&starting, &json!([{"mediaId":"a","state":"idle","resource":[1]}]), "netflix"));
    }
    #[test]
    fn paused_empty_and_stuck() {
        assert!(paused(&m(json!([{"appId":YT,"playState":"paused"}])), YT) && !paused(&m(json!([{"appId":"x","playState":"paused"}])), YT));
        assert!(!paused(&m(json!([{"appId":YT,"playState":"paused"},{"playing":true}])), YT));
        let (mut e, empty, none) = (Empty::default(), m(json!([])), json!([]));
        assert!(!e.confirm(&empty, &none, YT, 1, 0.) && !e.confirm(&empty, &none, YT, 1, 1500.) && e.confirm(&empty, &none, YT, 1, 2000.));
        assert!(!e.confirm(&empty, &none, YT, 2, 9000.));
        let (mut l, loaded) = (Loaded::default(), m(json!([{"appId":YT,"mediaId":"p","playState":"loaded"}])));
        assert!(!l.stuck(&loaded, YT, 0.) && l.stuck(&loaded, YT, 8000.));
        assert!(!l.stuck(&empty, YT, 8100.) && !l.stuck(&loaded, YT, 8200.) && !l.stuck(&loaded, "netflix", 99999.));
    }
    #[test]
    fn inputs() {
        assert!(["com.webos.app.hdmi1", "com.webos.app.adhdmi2", "com.webos.app.livetv", "com.webos.app.externalinput.av1"].iter().all(|a| is_input(a)));
        assert!(!is_input("com.webos.app.browser") && !is_input("org.hdmi"));
    }
}
