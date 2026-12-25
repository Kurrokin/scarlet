//! Scarlet's submenus as the service sees them (tv/scarlet.js): which one an app belongs to, what Recently opened shows of them, and where
//! the Home button goes back to. PC, TV and Anime are one place each, whoever shows them.
use crate::settings;
use serde_json::Value;

pub const SCARLET: &str = "com.aurora.scarlet";
pub const PLAYER: &str = "com.aurora.scarlet.player";
pub const PC_PLAYER: &str = "com.aurora.pcplayer";
pub const PAGES: [&str; 6] = ["home", "plex", "tv", "anime", "apps", "walls"];
const APPS: [(&str, &str); 4] = [(PC_PLAYER, "plex"), ("com.aurora.tvplayer", "tv"), ("io.github.kurrokin.rewatched", "tv"), ("io.github.kurrokin.reanime", "anime")];
fn menu_name(name: &str) -> &'static str {
    ["plex", "tv", "anime"].into_iter().find(|m| *m == name).unwrap_or("")
}
fn of_app(id: &str) -> &'static str {
    APPS.iter().find(|a| a.0 == id).map_or("", |a| a.1)
}
#[derive(Default)]
pub struct Places {
    page: &'static str,
    playing: &'static str,
    /// The app and submenu that were left for something outside of them.
    left: Option<(String, &'static str)>,
}
impl Places {
    /// The submenu an app shows, or "".
    pub fn menu(&self, id: &str) -> &'static str {
        match id {
            SCARLET => self.page,
            PLAYER => self.playing,
            id => of_app(id),
        }
    }
    /// For a recorded bug.
    pub fn describe(&self) -> Value {
        serde_json::json!({"page":self.page,"playing":self.playing,"left":self.left.as_ref().map(|l| format!("{} {}", l.0, l.1))})
    }
    pub fn on_page(&mut self, name: &str) {
        self.page = menu_name(name)
    }
    pub fn on_play(&mut self, kind: &str) {
        self.playing = menu_name(kind)
    }
    pub fn on_front(&mut self, before: &str, now: &str, overlay: bool) {
        if now.is_empty() || overlay {
            return;
        }
        if !self.menu(now).is_empty() || now == SCARLET || now == PLAYER {
            if !self.menu(now).is_empty() {
                self.left = None
            }
        } else if !self.menu(before).is_empty() {
            self.left = Some((before.into(), self.menu(before)))
        } else if before == SCARLET {
            self.left = None
        }
    }
    /// Home pressed outside Scarlet: the app to go back to, or "" for Home itself.
    pub fn back(&self, front: &str, running: &[String], keep: bool) -> String {
        let Some((id, _)) = self.left.as_ref().filter(|_| front != SCARLET && self.menu(front).is_empty()) else { return String::new() };
        // With "keep their place" off the web player lets go of its episode once it is out of sight.
        if id != SCARLET && (id != PLAYER || keep) && running.contains(id) { id.clone() } else { SCARLET.into() }
    }
    pub fn forget(&mut self) {
        self.left = None
    }
    pub fn recent_id(&self, id: &str) -> String {
        match self.menu(id) {
            "" => id.into(),
            m => format!("menu:{m}"),
        }
    }
    /// The apps behind an entry, to close them.
    pub fn apps(&self, entry: &str) -> Vec<&'static str> {
        let m = entry.trim_start_matches("menu:");
        APPS.iter().filter(|a| a.1 == m).map(|a| a.0).chain((!m.is_empty() && self.playing == m).then_some(PLAYER)).collect()
    }
}
/// The list as the viewer sees it: a submenu only where it is wanted.
pub fn shown(list: &[String]) -> Vec<String> {
    let want = settings::get("recentMenus");
    let mut out: Vec<String> = vec![];
    for id in list {
        let id = match of_app(id) {
            "" => id.clone(),
            m => format!("menu:{m}"),
        };
        if !out.contains(&id) && id.strip_prefix("menu:").is_none_or(|m| want[m] == Value::Bool(true)) {
            out.push(id)
        }
    }
    out
}
/// Everything an entry may be written as, to take it off the list.
pub fn names(id: &str) -> Vec<String> {
    let m = id.strip_prefix("menu:").unwrap_or(of_app(id));
    if m.is_empty() {
        return vec![id.into()];
    }
    std::iter::once(format!("menu:{m}")).chain(APPS.iter().filter(|a| a.1 == m).map(|a| a.0.to_owned())).collect()
}
#[cfg(test)]
#[test]
fn where_home_goes_back_to() {
    let mut p = Places::default();
    p.on_page("tv");
    p.on_front(SCARLET, "com.webos.app.hdmi1", false);
    assert_eq!(p.back("com.webos.app.hdmi1", &[], true), SCARLET);
    p.on_play("anime");
    p.on_front("com.webos.app.hdmi1", PLAYER, false);
    assert_eq!(p.back(PLAYER, &[], true), "");
    p.on_front(PLAYER, "netflix", false);
    let running = [PLAYER.to_owned()];
    assert_eq!((p.back("netflix", &running, true).as_str(), p.back("netflix", &running, false).as_str(), p.back("netflix", &[], true).as_str()), (PLAYER, SCARLET, SCARLET));
    p.on_page("home");
    p.on_front(SCARLET, "netflix", false);
    assert_eq!(p.back("netflix", &running, true), "");
    assert_eq!((p.recent_id(PC_PLAYER).as_str(), p.recent_id("netflix").as_str()), ("menu:plex", "netflix"));
    assert_eq!(p.apps("menu:anime"), ["io.github.kurrokin.reanime", PLAYER]);
    assert_eq!(names(PC_PLAYER), ["menu:plex", PC_PLAYER]);
}
