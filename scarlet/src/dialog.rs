//! Aurora's centred dialogs (themes.css .backdrop, .dialog and .dialog.small): questions with Cancel first, and the
//! profile picture picker. Colours, radii and spacing are the web ones.
use super::*;

/// (question, button, explanation)
fn ask(id: &str) -> (&'static str, &'static str, &'static str) {
    match id {
        "restart" => ("Restart the TV now?", "Restart", ""),
        "off" => (
            "Turn the TV off now?",
            "Turn off",
            "Every open app is closed first (the browser, the PC player, streaming apps), so nothing is left running.",
        ),
        "tvundo" => ("Put back every TV setting changed here?", "Put back", "Each value the TV had before its first change in these pages comes back, also for other inputs and picture modes."),
        "report" => (
            "Send a report to GitHub?",
            "Send",
            "The repository is public. The report holds the version, the TV's memory, the app in front and the recent log, with addresses, titles and keys removed. A restart after a kernel fault sends one by itself.",
        ),
        _ => ("", "Reset", ""),
    }
}
pub(crate) fn question(data: &Data, id: &'static str) -> Row {
    let (mut title, mut yes, _) = ask(id);
    if id == "appearance" {
        title = match strv(&get(data, "settings")["overallTheme"]) {
            "mylook" => {
                yes = "Restore";
                "Restore the Default theme’s saved appearance?"
            }
            "glass" => "Reset Liquid Glass appearance to defaults?",
            "midnight" => "Reset Midnight appearance to defaults?",
            _ => "Reset Aurora appearance to defaults?",
        }
    }
    Row::new(
        title,
        vec![Tile::new("Cancel", ClosePanel), Tile::new(yes, Confirm(id))],
    )
}
pub(super) fn is(kind: Panel) -> bool {
    matches!(
        kind,
        Options(
            Section::Ask(_)
                | Section::Power
                | Section::PersonPicture(_)
                | Section::PersonDelete(_)
                | Section::Privacy("lockdown")
        )
    )
}
/// The explanation under the question.
pub(super) fn detail(data: &Data, kind: Panel) -> String {
    match kind {
        Options(Section::Ask(id)) => ask(id).2.into(),
        Options(Section::Bluetooth) => match get(data, "bluetooth") {
            v if v.is_null() => "Reading the TV’s devices…",
            v if v["on"] == false => "Bluetooth is off on this TV.",
            _ => "OK connects or disconnects a device. A new one must be in pairing mode.",
        }
        .into(),
        Options(Section::Crimson) => "A theme and a layout for each screen, one by one or all together. The layouts work with every theme.".into(),
        Options(Section::TvPick) => strv(&tv_settings::open_item(data)["about"]).into(),
        Options(Section::Privacy(page)) => privacy::help(data, page),
        Options(Section::Pick(key)) => match key {
            "glassTint" => "Classic is the glass as it was before the tints. None gives the dock the same tint as Quick Settings; a colour tints every glass surface.",
            "glassClear" => "How much of the glass surfaces’ tint is taken away: more of the frosted wallpaper (or the picture, over HDMI) shows through. Off is the look before 2.6.5.",
            "screenGlass" => "Quick Settings and the input picker blur a snapshot of the screen behind them. Choose how much shows through. 30% matches the original input picker. Off skips the snapshot.",
            "settingsDesign" => "How each Launcher settings page looks. Classic is the look from before 2.5.5. The main Launcher settings list stays the same in all of them.",
            "youtubeThumbs" => "How large the videos on YouTube’s pages are. Also inside YouTube: press GREEN, then Thumbnail size.",
            "tvTab" | "animeTab" => "Integrated opens inside the launcher. Choose the app to use its own library and preferences. The app must be installed.",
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
        let help = if help > 0. { 16. + 20. * help } else { 0. };
        let title = 30. * m.wrapped.title.len().max(1) as f32;
        (640., 34. + title + help + 22. + 56. + 34.)
    };
    let s = 0.96 + 0.04 * progress;
    let (x, y) = (960. - w / 2., 540. - h / 2.);
    let card = [960. - w * s / 2., 540. - h * s / 2., w * s, h * s];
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
            let on = row.at == i;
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
            g.text(line, [x + 34., top, w - 68., 20.], 15, [1., 1., 1., 0.65], true);
            top += 20.;
        }
    }
    top += 22.;
    let mut right = x + w - 34.;
    for (i, t) in row.items.iter().enumerate().rev() {
        let on = row.at == i;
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
                // Cancel closes by itself; ConfirmPower checks that its question is still open.
                if !matches!(action, ClosePanel | ConfirmPower) {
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
            "tvundo" => {
                self.request("tvset-write", "/tv-settings", Some(json!({"undo":true})));
                self.say("Putting the TV’s settings back…")
            }
            "report" => {
                self.request("report", "/report", Some(json!({"kind":"report"})));
                self.say("Preparing the report…")
            }
            _ => {
                let theme = strv(&get(&self.data, "settings")["overallTheme"]).to_owned();
                self.save_settings(if theme == "mylook" {
                    json!({"overallTheme":"mylook"})
                } else {
                    let theme = if theme.is_empty() { "aurora" } else { &theme };
                    json!({"overallTheme":theme,"theme":"glass","inputPickerTheme":"overall","inputPickerSize":"medium"})
                })
            }
        }
    }
}
