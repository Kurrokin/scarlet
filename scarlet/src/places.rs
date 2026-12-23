//! PC, TV and Anime keep their place: what was on screen there waits while the viewer is on Home, in an app or on an input.
use super::*;

pub(super) struct Place {
    page: Page,
    rows: Vec<Row>,
    at: usize,
    vertical: f32,
    goal: f32,
    menus: Vec<Menu>,
    history: Vec<(Value, Value, usize, usize, f32)>,
    episodes: f32,
    data: Vec<(&'static str, Value)>,
    pc: (f32, f32),
}
/// What a catalog page is made of, beside what its service sent.
const KEPT: [&str; 10] = [
    "browse", "filter-draft", "query", "gallery-tab", "featured-index", "featured-paused", "provider", "selection", "detail", "still-page",
];
impl Place {
    pub(super) fn is(&self, p: Page) -> bool {
        self.page == p
    }
}
impl Shell {
    fn has_place(p: Page) -> bool {
        p.catalog() || p == Pc
    }
    /// Called before the page changes.
    pub(super) fn keep_place(&mut self) {
        let p = self.page;
        self.places.retain(|v| v.page != p);
        // A list that is still on its way has no row yet; it is a place all the same.
        let empty = self.rows.len() < 2 && !self.data.contains_key("browse");
        if !Self::has_place(p) || get(&self.data, "settings")["keepPlaces"] == false || empty {
            return;
        }
        let place = Place {
            page: p,
            rows: std::mem::take(&mut self.rows),
            at: self.at,
            vertical: self.vertical,
            goal: self.scroll_goal,
            // Quick Settings or a list that lay over it is not part of the place; a title page is.
            menus: self.menus.drain(..).filter(|m| m.kind == Episodes).collect(),
            history: std::mem::take(&mut self.title_history),
            episodes: self.episode_scroll,
            data: KEPT.iter().filter_map(|k| self.data.get(*k).map(|v| (*k, v.clone()))).collect(),
            pc: (self.pc.scroll, self.pc.goal),
        };
        self.rows = rows(&self.data, p);
        self.places.push(place)
    }
    /// The page is open: what waited there comes back. False when nothing did.
    pub(super) fn take_place(&mut self) -> bool {
        let Some(i) = self.places.iter().position(|v| v.page == self.page) else { return false };
        let v = self.places.remove(i);
        if get(&self.data, "settings")["keepPlaces"] == false {
            return false;
        }
        // Nothing of the page that was here meanwhile, and no season that was still being asked for when this one was left.
        for k in KEPT.into_iter().chain(["pending-season"]) {
            self.data.remove(k);
        }
        self.data.extend(v.data.into_iter().map(|(k, v)| (k.to_owned(), v)));
        (self.rows, self.at) = (v.rows, v.at);
        (self.vertical, self.scroll_goal, self.vertical_speed) = (v.vertical, v.goal, 0.);
        (self.title_history, self.episode_scroll) = (v.history, v.episodes);
        (self.pc.scroll, self.pc.goal) = v.pc;
        self.menus = v.menus;
        self.slide = if self.menus.is_empty() { 0. } else { 100. };
        self.title_hero = Default::default();
        // Details that were still on their way when the page was left.
        if !self.menus.is_empty() && !self.data.contains_key("detail") {
            self.detail(None)
        }
        // A list that was still on its way: its answer went with the page, so it is asked for again.
        let list = get(&self.data, "browse");
        if list.is_object() && list["section"] != "Library" && list["result"].is_null() && list["failed"] != true {
            self.browse("Refresh")
        }
        // The library may have changed meanwhile.
        for m in &mut self.menus {
            m.refresh(&self.data)
        }
        true
    }
    /// A submenu by its name in Recently opened, or a page chosen from a panel over another app.
    pub(super) fn open_place(&mut self, name: &str) {
        let page = match name {
            "plex" => Pc,
            "tv" => Tv,
            "anime" => Anime,
            "apps" => Apps,
            "walls" => Walls,
            _ => Home,
        };
        self.menus.retain(|m| m.kind == Episodes);
        self.closing = false;
        if page == Pc {
            // The PC tab may be the player app.
            let tab = crate::model::header(get(&self.data, "settings")).items.into_iter().find(|t| t.title == "PC");
            return match tab {
                Some(t) if t.action != Go(Pc) => self.act(t.action),
                _ if self.page != Pc => self.go(Pc),
                _ => {}
            };
        }
        if self.page != page {
            self.go(page)
        }
    }
}
