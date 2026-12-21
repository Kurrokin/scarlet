//! Native profile editing: add, rename, picture and colour, and confirmed deletion. Matches Aurora's features.js
//! (six profiles at most, the active or only profile cannot be deleted, a new profile takes the current dock and theme).
//! Names are typed on Scarlet's own keyboard; nothing is handed to Aurora.
use super::*;

pub(crate) const COLORS: [&str; 6] = ["#4a7dff", "#ff8a3d", "#ff7aa8", "#2bb7a3", "#8d6bff", "#f2b632"];
const MAX: usize = 6;
const NAME_MAX: usize = 24;

fn people(data: &Data) -> Value {
    customize::profiles(get(data, "settings"))
}
fn person(data: &Data, i: usize) -> Option<Value> {
    people(data)["list"].get(i).cloned()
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
fn avatar(name: &str, color: &str, face: &str, action: Action) -> Tile {
    let mut t = Tile::new(name, action);
    t.background = crate::model::hex_color(color).unwrap_or([0.29, 0.49, 1., 1.]);
    t.note = if face.is_empty() {
        name.chars().next().unwrap_or('?').to_uppercase().collect()
    } else {
        face.into()
    };
    t
}
/// Hold OK on a profile: its menu.
pub(crate) fn menu(data: &Data, i: usize) -> Row {
    let Some(p) = person(data, i) else {
        return Row::new("Profile", vec![Tile::new("Back", ClosePanel)]);
    };
    let id = strv(&p["id"]).to_owned();
    let mut v = vec![
        Tile::new("Change name", ProfileName(Some(id.clone()))).note(strv(&p["name"])),
        Tile::new("Change picture", Show(Options(Section::PersonPicture(i)))).note("›"),
    ];
    let count = list(&people(data)["list"]).len();
    if count > 1 && id != active_id(data) {
        v.push(Tile::new("Delete profile", Show(Options(Section::PersonDelete(i)))).note("›"));
    }
    Row::new(strv(&p["name"]), v)
}
/// Faces first (the first is the name's initial), then colours, each drawn as it would look.
pub(crate) fn picture(data: &Data, i: usize) -> Row {
    let Some(p) = person(data, i) else {
        return Row::new("Picture", vec![Tile::new("Back", ClosePanel)]);
    };
    let (id, name, color, face) = (strv(&p["id"]), strv(&p["name"]), strv(&p["color"]), strv(&p["face"]));
    let mut v = Vec::new();
    const ANIMALS: [&str; 8] = ["Fox", "Cat", "Panda", "Unicorn", "Bear", "Tiger", "Dog", "Frog"];
    const SHADES: [&str; 6] = ["Blue", "Orange", "Pink", "Teal", "Purple", "Yellow"];
    let faces = std::iter::once(String::new()).chain(crate::decode::FACES.chars().map(|c| c.to_string()));
    for (n, f) in faces.enumerate() {
        let mut t = avatar(name, color, &f, ProfileEdit(id.into(), "face", json!(f)));
        t.title = if n == 0 { "Initial".into() } else { ANIMALS.get(n - 1).copied().unwrap_or("Picture").into() };
        t.checked = f == face;
        v.push(t);
    }
    for (n, c) in COLORS.into_iter().enumerate() {
        let mut t = avatar(name, c, face, ProfileEdit(id.into(), "color", json!(c)));
        t.title = SHADES[n].into();
        t.checked = c.eq_ignore_ascii_case(color);
        v.push(t);
    }
    let mut row = Row::new(&format!("Picture for {name}"), v);
    row.at = row.items.iter().position(|t| t.checked).unwrap_or(0);
    row
}
pub(crate) fn delete(data: &Data, i: usize) -> Row {
    let name = person(data, i).map(|p| strv(&p["name"]).to_owned()).unwrap_or_default();
    let id = person(data, i).map(|p| strv(&p["id"]).to_owned()).unwrap_or_default();
    Row::new(
        &format!("Delete the profile “{name}”?"),
        vec![Tile::new("Cancel", ClosePanel), Tile::new("Delete", DeleteProfile(id))],
    )
}
/// The keyboard's text as a name: single spaces, each word capitalised, at most 24 characters.
pub(crate) fn tidy(name: &str) -> String {
    let words: Vec<String> = name
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect())
                .unwrap_or_default()
        })
        .collect();
    words.join(" ").chars().take(NAME_MAX).collect()
}

impl Shell {
    /// Opens the keyboard for a new profile (None) or a new name for one.
    pub(super) fn profile_name(&mut self, id: Option<String>) {
        let p = people(&self.data);
        if id.is_none() && list(&p["list"]).len() >= MAX {
            return self.say("Six profiles at most");
        }
        let current = id
            .as_ref()
            .and_then(|id| list(&p["list"]).iter().find(|x| x["id"] == id.as_str()))
            .map(|x| strv(&x["name"]).to_lowercase())
            .unwrap_or_default();
        self.data.insert("name-draft".into(), json!(current));
        self.data.insert("keyboard-next".into(), json!({"profile": id}));
        self.show(Keyboard);
    }
    /// Done on the profile keyboard.
    pub(super) fn profile_typed(&mut self) {
        let purpose = get(&self.data, "keyboard-for").clone();
        let name = tidy(strv(get(&self.data, "name-draft")));
        if name.is_empty() {
            return self.say("Enter a name");
        }
        let cfg = get(&self.data, "settings");
        let mut all = people(&self.data);
        let list = all["list"].as_array_mut().unwrap();
        match purpose["profile"].as_str() {
            Some(id) => match list.iter_mut().find(|x| x["id"] == id) {
                Some(p) => p["name"] = json!(name),
                None => return self.back(),
            },
            None => {
                if list.len() >= MAX {
                    return self.say("Six profiles at most");
                }
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                let dock = get(&self.data, "apps")["dock"].clone();
                list.push(json!({
                    "id": format!("p{stamp}"), "name": name, "color": COLORS[list.len() % COLORS.len()], "face": "",
                    "dock": if dock.is_array() { dock } else { json!([]) },
                    "theme": cfg["theme"].as_str().unwrap_or("glass")
                }));
            }
        }
        self.data.remove("keyboard-for");
        self.data.remove("name-draft");
        self.back();
        self.save_settings(json!({ "profiles": all }));
        self.say(&format!("Profile: {name}"));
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
        self.save_settings(json!({ "profiles": all }));
    }
    pub(super) fn profile_delete(&mut self, id: &str) {
        let mut all = people(&self.data);
        let list = all["list"].as_array_mut().unwrap();
        // Never the active or the only profile, even if the menu was built before a switch.
        if list.len() < 2 || id == active_id(&self.data) {
            return self.say("The profile in use cannot be deleted");
        }
        let before = list.len();
        list.retain(|x| x["id"] != id);
        if list.len() == before {
            return;
        }
        // Back to the profile list: this profile's menu and the confirmation go.
        while self
            .menus
            .last()
            .is_some_and(|m| matches!(m.kind, Options(Section::PersonDelete(_)) | Options(Section::Person(_))))
        {
            self.menus.pop();
        }
        self.save_settings(json!({ "profiles": all }));
    }
}
