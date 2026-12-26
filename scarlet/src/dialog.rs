//! Aurora's centred dialogs (themes.css .backdrop, .dialog and .dialog.small): questions with Cancel first, and the
//! profile picture picker. Colours, radii and spacing are the web ones.
use super::*;

/// (question, the first button, the others with what they confirm, explanation)
type Question = (&'static str, &'static str, &'static [(&'static str, &'static str)], &'static str);
fn ask(id: &str) -> Question {
    match id {
        "restart" => ("Restart the TV now?", "Cancel", &[("Restart", "restart")], ""),
        "off" => (
            "Turn the TV off now?",
            "Cancel",
            &[("Turn off", "off")],
            "Every open app is closed first (the browser, the PC player, streaming apps), so nothing is left running.",
        ),
        "tvundo" => (
            "Put back every TV setting changed here?",
            "Cancel",
            &[("Put back", "tvundo")],
            "Each value the TV had before its first change in these pages comes back, also for other inputs and picture modes.",
        ),
        "report" => (
            "Send a report to GitHub?",
            "Cancel",
            &[("Send", "report")],
            "The report holds the version, the TV’s memory, the app in front and the recent log, with addresses, titles and keys removed. A restart after a kernel fault sends one by itself.",
        ),
        "pixel" => (
            "Run Pixel Cleaning?",
            "Cancel",
            &[("When the TV is off", "pixel-later"), ("Light, now", "pixel-light"), ("Now", "pixel-now")],
            "It takes about ten minutes. The screen goes dark and the TV must stay plugged in. Light is the TV’s gentler run.",
        ),
        "lg" => ("Open LG’s own settings?", "Cancel", &[("Open", "lg")], "Scarlet’s TV settings do not have this."),
        "buttons" => ("Change all buttons?", "Cancel", &[("Scarlet’s preset", "buttons-on"), ("As LG has them", "buttons-off")], "Your own choices on this page are replaced."),
        "remove" => ("Delete this app?", "Cancel", &[("Delete", "remove")], "The app and what it saved on this TV go. It can be installed again from its store."),
        "copy" => ("Copy this picture to the other inputs?", "Cancel", &[("Copy", "copy")], "The values of this picture mode go to the same mode of the other HDMI inputs. Home and the apps keep theirs."),
        "mode" => ("Reset this picture mode?", "Cancel", &[("Reset", "mode")], "Only the mode in use now, on this input. LG’s values come back."),
        "forget" => ("Forget this network?", "Cancel", &[("Forget", "forget")], "The TV forgets its password, and leaves the network if it is on it now."),
        "skin-on" => ("Use the Blue Crimson layouts too?", "Only the colours", &[("Layouts too", "skin-on")], "Each one can be changed under Layouts."),
        "skin-off" => ("Put the ordinary layouts back too?", "Keep them", &[("Put back", "skin-off")], "Some parts still have the Blue Crimson layout."),
        _ => (
            "Restore the default look?",
            "Cancel",
            &[("Restore", "appearance")],
            "Themes, layouts and glass go back to how Scarlet came. Your apps, wallpapers and other settings stay.",
        ),
    }
}
pub(crate) fn question(data: &Data, id: &'static str) -> Row {
    let (title, no, yes, _) = ask(id);
    let name = strv(&get(data, "removing")["title"]);
    let network = strv(&get(data, "forgetting")["ssid"]);
    let title = if id == "remove" && !name.is_empty() {
        format!("Delete {name}?")
    } else if id == "forget" && !network.is_empty() {
        format!("Forget {network}?")
    } else {
        title.into()
    };
    let mut v = vec![Tile::new(no, ClosePanel)];
    v.extend(yes.iter().map(|(label, what)| Tile::new(label, Confirm(what))));
    Row::new(&title, v)
}
pub(super) fn is(kind: Panel) -> bool {
    matches!(
        kind,
        Options(
            Section::Ask(_)
                | Section::PersonPicture(_)
                | Section::PersonDelete(_)
                | Section::Privacy("lockdown")
        )
    )
}
/// The explanation under the question.
pub(super) fn detail(data: &Data, kind: Panel) -> String {
    match kind {
        Options(Section::Ask("lg")) if !strv(&get(data, "lg-ask")["why"]).is_empty() => strv(&get(data, "lg-ask")["why"]).into(),
        Options(Section::Ask(id)) => ask(id).3.into(),
        Options(Section::Cast(id)) => system::cast_help(data, id),
        Options(Section::Bluetooth) => match get(data, "bluetooth") {
            v if v.is_null() => "Reading the TV’s devices…",
            v if v["on"] == false => "Bluetooth is off on this TV.",
            _ if get(data, "settings")["btOpen"] == false => "Off: nothing new can find or join the TV. What is connected stays, and so does the remote.",
            _ => "OK connects or disconnects a device. A new one must be in pairing mode.",
        }
        .into(),
        Options(Section::TvPick) => strv(&tv_settings::open_item(data)["about"]).into(),
        Options(Section::Privacy(page)) => privacy::help(data, page),
        Options(Section::Wifi) => match get(data, "wifi") {
            _ if data.contains_key("wifi-switching") => "Switching Wi-Fi…",
            v if v["switching"] == true => "Switching Wi-Fi…",
            v if v["enabled"] == false => "Wi-Fi is off.",
            _ if data.contains_key("wifi-joining") => "Connecting… This can take half a minute.",
            _ => "OK joins a network. On a known one it also offers to forget it.",
        }
        .into(),
        Options(Section::Picture) => "Hold OK on a preset to rename, hide or remove it.".into(),
        Options(Section::AddQuick) => "Hold OK on a tile or button in Quick Settings to move or remove it.".into(),
        Options(Section::Bind(i)) => remote::help(i, 0).into(),
        Options(Section::BindTo(i, way)) => remote::help(i, way).into(),
        Options(Section::Pick(key)) => match key {
            "glassTint" => "None keeps the plain glass. Classic is the first look of the dock.",
            "glassClear" => "Higher shows more of the wallpaper, or of the picture over HDMI.",
            "screenGlass" => "Higher shows more of the picture. Off opens the panels a little sooner.",
            "layouts.settings" => "Sidebar and Blue Crimson keep the categories beside the settings.",
            "layouts.all" => "Tempest has Home, Quick Settings, the input picker and Recently opened.",
            "tvTab" | "animeTab" => "The apps have a library and settings of their own and must be installed.",
            _ => "",
        }
        .into(),
        _ => String::new(),
    }
}
pub(super) fn backdrop(g: &mut Gpu) {
    g.rect(
        [0., 0., 1920., 1080.],
        0.,
        if g.liquid {
            [0.047, 0.047, 0.047, 0.42]
        } else {
            [0., 0., 0., 0.62]
        },
    )
}
/// Rows of 80 px swatches: nine faces, then six colours.
const SWATCH: f32 = 102.;
pub(super) fn draw(g: &mut Gpu, m: &Menu, hits: &mut Vec<(Rect, Focus)>, progress: f32) {
    let row = &m.groups[0];
    let picture = matches!(m.kind, Options(Section::PersonPicture(_)));
    backdrop(g);
    let help = m.wrapped.help.len() as f32;
    let (w, h) = if picture {
        (1100., 307.)
    } else {
        let help = if help > 0. { 16. + 24. * help } else { 0. };
        let title = 30. * m.wrapped.title.len().max(1) as f32;
        // Wider where the buttons need it.
        let buttons: f32 = row.items.iter().map(|t| g.measure(&t.title, 20) + 74.).sum::<f32>() - 14.;
        ((buttons + 68.).max(640.), 34. + title + help + 22. + 56. + 34.)
    };
    let s = 0.96 + 0.04 * progress;
    let (x, y) = (960. - w / 2., 540. - h / 2.);
    let card = [960. - w * s / 2., 540. - h * s / 2., w * s, h * s];
    if g.navy() {
        g.rect(card, 34., render::preferences::UNDER)
    }
    g.panel(card, 34., false);
    hits.push((card, Focus::Card));
    let mut top = y + 34.;
    for line in &m.wrapped.title {
        g.text(line, [x + 34., top, w - 68., 30.], 24, WHITE, false);
        top += 30.;
    }
    if picture {
        for (i, t) in row.items.iter().enumerate() {
            let (n, k, y) = if i < profiles::FACE_COUNT {
                (profiles::FACE_COUNT, i, y + 88.)
            } else {
                (row.items.len() - profiles::FACE_COUNT, i - profiles::FACE_COUNT, y + 192.)
            };
            let cx = 960. - (n as f32 * SWATCH - 22.) / 2. + 40. + k as f32 * SWATCH;
            let cy = y + 40.;
            let on = row.at == i && !g.unlit;
            let r = if on { 45.6 } else { 40. };
            if on {
                g.rect([cx - r - 4., cy - r - 4., 2. * r + 8., 2. * r + 8.], r + 4., WHITE)
            }
            let q = [cx - r, cy - r, 2. * r, 2. * r];
            g.rect(q, r, t.background);
            g.avatar(&t.note, q, if on { 41 } else { 36 });
            hits.push(([cx - 51., y - 11., SWATCH, SWATCH], Focus::Option(0, i)))
        }
        return;
    }
    if help > 0. {
        top += 16.;
        for line in &m.wrapped.help {
            g.text(line, [x + 34., top, w - 68., 24.], 18, [1., 1., 1., 0.78], false);
            top += 24.;
        }
    }
    top += 22.;
    let mut right = x + w - 34.;
    for (i, t) in row.items.iter().enumerate().rev() {
        let on = row.at == i && !g.unlit;
        let wide = g.measure(&t.title, 20) + 60.;
        let q = [right - wide, top, wide, 56.];
        if on {
            g.focus(q, 28.)
        } else {
            g.rect(q, 28., [1., 1., 1., if g.midnight { 0.07 } else { 0.14 }])
        }
        g.text(&t.title, q, 20, if on { INK } else { WHITE }, true);
        hits.push((q, Focus::Option(0, i)));
        right -= wide + 14.;
    }
}
impl Shell {
    pub(super) fn dialog_key(&mut self, k: Key) {
        let m = self.menus.last_mut().unwrap();
        let picture = matches!(m.kind, Options(Section::PersonPicture(_)));
        let r = &mut m.groups[0];
        let last = r.items.len() - 1;
        const F: usize = profiles::FACE_COUNT;
        match k {
            Key::Back => self.back(),
            Key::Ok => {
                let action = r.items[r.at].action.clone();
                // Cancel closes by itself.
                if action != ClosePanel {
                    self.back()
                }
                self.act(action)
            }
            Key::Left if r.at > 0 && !(picture && r.at == F) => r.at -= 1,
            Key::Right if r.at < last && !(picture && r.at + 1 == F) => r.at += 1,
            // The six colours sit centred under the nine faces.
            Key::Down if picture && r.at < F => r.at = F + r.at.saturating_sub(1).min(last - F),
            Key::Up if picture && r.at >= F => r.at = r.at - F + 1,
            _ => {}
        }
    }
    pub(super) fn confirm(&mut self, id: &str) {
        match id {
            "restart" => {
                self.request("cmd", "/reboot", Some(json!({})));
                self.say("Restarting the TV…")
            }
            "off" => {
                self.request("cmd", "/power-off", Some(json!({})));
                self.say("Closing the apps and turning the TV off…")
            }
            "buttons-on" | "buttons-off" => self.remap(json!({"all":id == "buttons-on"})),
            "tvundo" => {
                self.request("tvset-write", "/tv-settings", Some(json!({"undo":true})));
                self.say("Putting the TV’s settings back…")
            }
            "lg" => {
                let v = self.data.remove("lg-ask").unwrap_or_default();
                self.send(strv(&v["id"]), v["params"].clone())
            }
            "report" => {
                self.request("report", "/report", Some(json!({"kind":"report"})));
                self.say("Preparing the report…")
            }
            "copy" | "mode" => {
                let at = self.data.remove("asked-for").unwrap_or_default();
                self.request("tvset-write", "/tv-settings", Some(json!({(if id == "copy" { "copy" } else { "reset" }):true,"at":at})));
                self.say(if id == "copy" { "Copying to the other inputs…" } else { "Resetting this picture mode…" })
            }
            "forget" => {
                let n = self.data.remove("forgetting").unwrap_or_default();
                self.request("wifi-forget", "/wifi/forget", Some(json!({"profile":n["profile"]})))
            }
            "pixel-now" | "pixel-later" | "pixel-light" => {
                let body = match id {
                    "pixel-now" => json!({"start":true}),
                    "pixel-light" => json!({"light":true}),
                    _ => json!({"schedule":true}),
                };
                self.request("pixel-set", "/pixel-cleaning", Some(body))
            }
            "remove" => {
                let app = get(&self.data, "removing")["id"].clone();
                self.request("app-remove", "/apps/uninstall", Some(json!({"id":app})));
                self.say("Deleting the app…")
            }
            "skin-on" => {
                let all: serde_json::Map<_, _> = crate::model::PARTS.iter().map(|p| (p.0.to_owned(), json!("crimson"))).collect();
                self.save_settings(json!({"layouts":all}));
                self.rebuild()
            }
            "skin-off" => {
                let mut all = get(&self.data, "settings")["layouts"].clone();
                if let Some(map) = all.as_object_mut() {
                    map.retain(|_, v| v != "crimson")
                }
                self.save_settings(json!({"layouts":all}));
                self.rebuild()
            }
            _ => {
                // The look Scarlet starts with; a catalog keeps its own other choices, which the service puts in.
                let mut look = crate::settings::dynamic_default()["look"].clone();
                if let Some(all) = look.as_object_mut() {
                    all.retain(|k, _| !matches!(k.as_str(), "scarletTvPrefs" | "scarletAnimePrefs"))
                }
                self.save_settings(look);
                self.rebuild()
            }
        }
    }
}
