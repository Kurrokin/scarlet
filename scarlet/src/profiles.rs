//! Native profile editing: add, rename, picture and colour, and confirmed deletion. Matches Aurora's features.js
//! (six profiles at most, the active or only profile cannot be deleted, a new profile takes the current dock and theme).
use super::*;

pub(crate) const COLORS: [&str; 6] = [
    "#4a7dff", "#ff8a3d", "#ff7aa8", "#2bb7a3", "#8d6bff", "#f2b632",
];
pub(super) const MAX: usize = 6;
/// The picture dialog's first row: the initial and eight faces. The colours follow.
pub(super) const FACE_COUNT: usize = 9;

fn people(data: &Data) -> Value {
    customize::profiles(get(data, "settings"))
}
fn person(data: &Data, i: usize) -> Value {
    people(data)["list"].get(i).cloned().unwrap_or_default()
}
fn active_id(data: &Data) -> String {
    let p = people(data);
    let cfg = get(data, "settings");
    let list = list(&p["list"]);
    list.iter()
        .find(|x| x["id"] == cfg["activeProfile"])
        .or_else(|| list.first())
        .map(|x| strv(&x["id"]).to_owned())
        .unwrap_or_default()
}
/// Faces first (the first is the name's initial), then colours, each drawn as it would look.
pub(crate) fn picture(data: &Data, i: usize) -> Row {
    let p = person(data, i);
    let (id, name, color, face) = (
        strv(&p["id"]),
        strv(&p["name"]),
        strv(&p["color"]),
        strv(&p["face"]),
    );
    let swatch = |color: &str, face: &str, field: &'static str, value: &str| {
        let mut t = Tile::new("", ProfileEdit(id.into(), field, json!(value)));
        t.background = crate::model::hex_color(color).unwrap_or([0.29, 0.49, 1., 1.]);
        t.note = if face.is_empty() {
            name.chars().next().unwrap_or('?').to_uppercase().collect()
        } else {
            face.into()
        };
        t
    };
    let mut v = vec![swatch(color, "", "face", "")];
    for c in crate::decode::FACES.chars() {
        let f = c.to_string();
        v.push(swatch(color, &f, "face", &f))
    }
    v.extend(COLORS.iter().map(|c| swatch(c, face, "color", c)));
    let mut row = Row::new(&format!("Picture for {name}"), v);
    row.at = crate::decode::FACES
        .chars()
        .position(|c| face.starts_with(c))
        .map_or(0, |n| n + 1);
    row
}
pub(crate) fn delete(data: &Data, i: usize) -> Row {
    let p = person(data, i);
    Row::new(
        &format!("Delete the profile “{}”?", strv(&p["name"])),
        vec![
            Tile::new("Cancel", ClosePanel),
            Tile::new("Delete", DeleteProfile(strv(&p["id"]).into())),
        ],
    )
}

impl Shell {
    /// Hold OK on a profile: the same popup as any other long press.
    pub(super) fn profile_menu(&mut self, id: &str) {
        let all = people(&self.data);
        let all = list(&all["list"]);
        let Some(i) = all.iter().position(|p| p["id"] == id) else {
            return;
        };
        let name = strv(&all[i]["name"]);
        let mut items = vec![
            controls::choice(
                "Change name",
                "user",
                Type(json!({"for":"profile","id":id,"draft":name})),
            ),
            controls::choice(
                "Change picture",
                "image",
                Show(Options(Section::PersonPicture(i))),
            ),
        ];
        if all.len() > 1 && id != active_id(&self.data) {
            items.push(controls::choice(
                "Delete profile",
                "screenOff",
                Show(Options(Section::PersonDelete(i))),
            ))
        }
        let anchor = self.option_anchor([1525., 110., 126., 134.]);
        self.context_menu = Some(controls::Context::new(name, anchor, items));
    }
    /// Done on the keyboard: a new profile, or a new name for one.
    pub(super) fn profile_named(&mut self, id: Option<&str>, name: String) {
        let mut all = people(&self.data);
        let list = all["list"].as_array_mut().unwrap();
        if let Some(id) = id {
            let Some(p) = list.iter_mut().find(|x| x["id"] == id) else {
                return;
            };
            p["name"] = json!(name)
        } else {
            if list.len() >= MAX {
                return;
            }
            let dock = get(&self.data, "apps")["dock"].clone();
            let theme = get(&self.data, "settings")["theme"].as_str().unwrap_or("glass");
            list.push(json!({
                "id":format!("p{}", typing::stamp()), "name":name, "color":COLORS[list.len() % COLORS.len()], "face":"",
                "dock":if dock.is_array() { dock } else { json!([]) }, "theme":theme
            }));
        }
        self.save_settings(json!({ "profiles": all }))
    }
    pub(super) fn profile_edit(&mut self, id: &str, field: &str, value: Value) {
        let mut all = people(&self.data);
        let Some(p) = all["list"]
            .as_array_mut()
            .and_then(|l| l.iter_mut().find(|x| x["id"] == id))
        else {
            return;
        };
        if p[field] == value {
            return;
        }
        p[field] = value;
        self.save_settings(json!({ "profiles": all }))
    }
    pub(super) fn profile_delete(&mut self, id: &str) {
        let mut all = people(&self.data);
        let list = all["list"].as_array_mut().unwrap();
        // Never the active or the only profile, even if the menu was built before a switch.
        if list.len() < 2 || id == active_id(&self.data) {
            return;
        }
        list.retain(|x| x["id"] != id);
        self.save_settings(json!({ "profiles": all }))
    }
}
