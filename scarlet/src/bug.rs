//! What Scarlet knows of itself when the viewer records a bug (scarletd/src/capture.rs): the page, the focus, what is open over it, what it waits
//! for, the player and the last frames. Read by who looks for the bug, never shown.
use super::*;
/// The last pictures drawn while something moved: when, how long the work took and how long since the one before, in ms.
#[derive(Default)]
pub struct Frames(VecDeque<(Instant, f32, f32)>);
impl Frames {
    pub fn note(&mut self, begun: Instant, work: f32, gap: f32) {
        if self.0.len() == 300 {
            self.0.pop_front();
        }
        self.0.push_back((begun, work, gap))
    }
    fn describe(&self) -> Value {
        let one = |v: f32| (v * 10.).round() / 10.;
        let late: Vec<Value> = self.0.iter().filter(|f| f.2 > 25.).map(|f| json!({"ago":f.0.elapsed().as_millis() as u64,"work":one(f.1),"gap":one(f.2)})).collect();
        let mut work: Vec<f32> = self.0.iter().map(|f| f.1).collect();
        work.sort_by(f32::total_cmp);
        json!({"moving":self.0.len(),"middle":work.get(work.len() / 2).map(|v| one(*v)),"longest":work.last().map(|v| one(*v)),"late":late})
    }
}
fn row(r: &Row) -> Value {
    json!({"title":r.title,"key":r.key,"items":r.items.len(),"at":r.at,"on":r.selected().map(|t| &t.title),"action":r.selected().map(|t| format!("{:?}", t.action).chars().take(160).collect::<String>()),"scroll":r.scroll})
}
impl Shell {
    /// A password or the name of a network is being typed.
    fn secret_keys(&self) -> bool {
        self.menus.last().is_some_and(|m| m.kind == Keyboard) && self.data.get("keyboard-for").is_some_and(typing::exact)
    }
    /// One press, with where it was made: holding OK itself can change the page before the bug is recorded.
    pub(super) fn trace(&mut self, what: &str) {
        // The arrows tell which keys were chosen.
        if self.secret_keys() {
            return;
        }
        if self.trail.len() == 120 {
            self.trail.pop_front();
        }
        let menu = self.menus.last().map_or(String::new(), |m| format!(", {:?}", m.kind));
        // Not the letters of what is being typed.
        let typing = self.menus.last().is_some_and(|m| m.kind == Keyboard);
        let on = if typing { None } else { self.menus.last().map(|m| m.current()) }.or(self.rows.get(self.at)).and_then(|r| r.selected()).map_or("", |t| &t.title);
        let line = format!("{what} on {}{menu}, \"{on}\"", self.page.kind());
        self.trail.push_back((Instant::now(), line))
    }
    /// The frames of a movement, for "it was not smooth".
    pub fn note_frame(&mut self, begun: Instant, work: f32, gap: f32) {
        self.frames.note(begun, work, gap)
    }
    /// The service records a bug. The menu that holding OK opened on the way to it goes, so that the picture shows what the viewer saw.
    pub(super) fn tell_bug(&mut self) {
        let mut state = self.describe();
        let held = self.hold_did.take().filter(|(at, _)| at.elapsed() > Duration::from_secs(3) && at.elapsed() < Duration::from_secs(5));
        if let Some((_, before)) = held {
            if let Some(menu) = self.context_menu.take() {
                state["heldMenu"] = json!(menu.title);
                self.context_out = None
            } else if self.drawer.moving || self.hdmi_moving() || self.menus.last().is_some_and(|m| m.reordering) || self.menus.len() > before {
                state["heldMenu"] = json!("moving, or a page of its own");
                self.press(Key::Back)
            }
        }
        self.cancel_press();
        self.request("bug-state", "/bugs", Some(state))
    }
    pub(super) fn describe(&self) -> Value {
        let sorted = |s: &HashSet<String>| {
            let mut v: Vec<&String> = s.iter().collect();
            v.sort();
            json!(v)
        };
        let mut failed: Vec<Value> = self.failed.iter().filter(|f| f.1.elapsed() < Duration::from_secs(120)).map(|(k, at)| json!([k.chars().take(120).collect::<String>(), at.elapsed().as_secs()])).collect();
        failed.truncate(20);
        let browse = get(&self.data, "browse");
        json!({
            "version":env!("CARGO_PKG_VERSION"),"runs":self.start.elapsed().as_secs(),"page":self.page.kind(),"row":self.at,"scroll":self.vertical,"unlit":self.unlit,
            "rows":self.rows.iter().take(12).map(row).collect::<Vec<_>>(),
            "menus":self.menus.iter().map(|m| json!({"kind":format!("{:?}", m.kind),"group":m.group,"side":m.side,"pages":m.sub.iter().map(|r| r.key).collect::<Vec<_>>(),"row":if self.secret_keys() { Value::Null } else { row(m.current()) },"scroll":m.scroll,"moving":m.reordering})).collect::<Vec<_>>(),
            "closing":self.closing,"drawer":self.drawer.buttons.get(self.drawer.at).filter(|_| self.menus.iter().any(|m| m.kind == Quick)).map(|b| &b.id),
            "context":self.context_menu.as_ref().map(|m| json!({"title":m.title,"at":m.at})),"says":self.notice.as_ref().map(|n| &n.0),
            "pointer":self.magic.pointer.map(|p| [p.0, p.1]),"pointerRests":self.pointer_rest.is_some(),"serviceAnswered":self.answered,
            "waits":sorted(&self.wait),"changes":sorted(&self.writes),"failed":failed,
            "browse":{"section":browse["section"],"shelf":browse["shelf"],"failed":browse["failed"],"waiting":browse["waiting"]},
            "selection":{"catalog":get(&self.data, "selection")["catalog"],"id":get(&self.data, "selection")["initialId"]},
            "wallpaper":self.wall,"player":if self.player.active() { self.player.describe() } else { Value::Null },"frames":self.frames.describe(),
            "trail":self.trail.iter().map(|(at, what)| json!([at.elapsed().as_millis() as u64, what])).collect::<Vec<_>>(),
        })
    }
}
