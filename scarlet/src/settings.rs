//! A single settings model drives Launcher settings and TV settings.
use crate::customize::Section;
use crate::model::{
    get, list, strv,
    Action::*,
    Data,
    Panel::{self, *},
    Row, Tile,
};
use serde_json::{json, Value};
use std::sync::OnceLock;
/// Whose settings these are: Scarlet's, except in the panel over HDMI and apps while Aurora is Home.
pub(crate) fn brand(data: &Data) -> &'static str {
    if data.contains_key("as-panel") { home(data) } else { "Scarlet" }
}
/// What the Home button and the start of the TV open.
pub(crate) fn home(data: &Data) -> &'static str {
    if get(data, "settings")["scarletHome"] == true { "Scarlet" } else { "Aurora" }
}
/// The heading, the line and the icon of a row. They come from Aurora's settings, where the same row says Aurora.
pub(crate) fn meta(title: &str) -> [std::borrow::Cow<'static, str>; 3] {
    let all = &spec()["meta"];
    let ours = all[title].is_null() && title.contains("Scarlet");
    let row = if ours { &all[title.replace("Scarlet", "Aurora")] } else { &all[title] };
    [0, 1, 2].map(|i| if ours { strv(&row[i]).replace("Aurora", "Scarlet").into() } else { strv(&row[i]).into() })
}
pub fn spec() -> &'static Value {
    static SETTINGS: OnceLock<Value> = OnceLock::new();
    SETTINGS.get_or_init(|| serde_json::from_str(include_str!("../assets/settings.json")).unwrap())
}
pub fn order_key(p: Panel) -> &'static str {
    if p == Television {
        "tvSettingsOrder"
    } else {
        "settingsOrder"
    }
}
pub fn design(data: &Data) -> &str {
    if crate::model::crimson(get(data, "settings"), "settings") {
        return "columns";
    }
    let v = strv(&get(data, "settings")["settingsDesign"]);
    if spec()["designs"][v].is_string() {
        v
    } else {
        "split"
    }
}
pub fn choices(key: &str, cfg: &Value) -> Vec<(&'static str, &'static str)> {
    match key {
        "clockZone" | "ccClockZone" => std::iter::once(("", "Off"))
            .chain(
                list(&spec()["zones"])
                    .iter()
                    .map(|z| (strv(&z[0]), strv(&z[1]))),
            )
            .collect(),
        "overallTheme" => {
            let mut items = vec![
                ("aurora", "Aurora"),
                ("glass", "Liquid Glass"),
                ("midnight", "Midnight"),
            ];
            if cfg["mylookBase"].is_string() {
                items.push(("mylook", "Default"))
            }
            items
        }
        "theme" => vec![("classic", "Classic"), ("glass", "Glass")],
        "glassTint" => vec![
            ("none", "None"),
            ("classic", "Classic"),
            ("blue", "Blue"),
            ("purple", "Purple"),
            ("pink", "Pink"),
            ("red", "Red"),
            ("orange", "Orange"),
            ("gold", "Gold"),
            ("green", "Green"),
            ("teal", "Teal"),
        ],
        "glassTintStrength" => vec![
            ("light", "Light"),
            ("medium", "Medium"),
            ("strong", "Strong"),
        ],
        "screenGlass" | "glassClear" => vec![
            ("0", "Off"),
            ("10", "10%"),
            ("30", "30%"),
            ("50", "50%"),
            ("100", "100%"),
        ],
        "settingsDesign" => vec![
            ("split", "Split view"),
            ("tiles", "Tiles"),
            ("sidebar", "Sidebar"),
            ("classic", "Classic"),
        ],
        "uiLight" => vec![("100", "100%"), ("30", "30%")],
        "youtubeThumbs" => vec![
            ("tiny", "Very small"),
            ("small", "Small"),
            ("normal", "Normal"),
            ("large", "Large"),
        ],
        "hdmiStyle" => vec![("dark", "Dark"), ("glass", "Liquid Glass")],
        "inputPickerTheme" => vec![
            ("overall", "Match overall theme"),
            ("regular", "Regular"),
            ("aurora", "Aurora"),
            ("glass", "Liquid Glass"),
        ],
        "inputPickerSize" => vec![("small", "Small"), ("medium", "Medium"), ("large", "Large")],
        "tvTab" => vec![
            ("integrated", "Integrated · ReWatched"),
            ("app", "ReWatched app"),
            ("browser", "Browser"),
            (
                "livetv",
                if cfg["blockLiveTv"] == false {
                    "Live TV"
                } else {
                    "Live TV · blocked on this TV"
                },
            ),
        ],
        "animeTab" => vec![
            ("integrated", "Integrated · ReAnime"),
            ("app", "ReAnime app"),
        ],
        "pcAppearance" => vec![
            ("native", "PC player"),
            (
                "previous",
                match strv(&cfg["pcTheme"]) {
                    "aurora" => "Aurora Night (previous)",
                    "native" => "Native Stage (previous)",
                    "cinema" => "Home Theater (previous)",
                    "fusion" => "Cinema Mix (previous)",
                    "showcase" => "Showcase (previous)",
                    _ => "Classic (previous)",
                },
            ),
        ],
        "idleSeconds" => vec![
            ("15", "15 seconds"),
            ("30", "30 seconds"),
            ("60", "1 minute"),
            ("120", "2 minutes"),
            ("300", "5 minutes"),
            ("600", "10 minutes"),
            ("1800", "30 minutes"),
            ("0", "Never"),
        ],
        "pausedIdleSeconds" => vec![
            ("15", "15 seconds"),
            ("30", "30 seconds"),
            ("60", "1 minute"),
            ("120", "2 minutes"),
            ("300", "5 minutes"),
            ("600", "10 minutes"),
            ("0", "Same as “starts after”"),
        ],
        _ => vec![],
    }
}
fn select(cfg: &Value, key: &'static str, title: &str, default: &str) -> Tile {
    let v = &cfg[key];
    let val = v
        .as_u64()
        .map(|n| n.to_string())
        .unwrap_or_else(|| v.as_str().unwrap_or(default).to_string());
    let values = choices(key, cfg);
    let current = values
        .iter()
        .find(|(id, _)| *id == val)
        .or_else(|| values.iter().find(|(id, _)| *id == default))
        .unwrap();
    Tile::new(title, Choice(key)).note(current.1)
}
fn switch(cfg: &Value, key: &'static str, title: &str, default: bool) -> Tile {
    let state = cfg[key].as_bool().unwrap_or(default);
    let mut item = Tile::new(title, Save(key, json!(!state)));
    item.checked = state ^ (key == "profilesOff");
    item
}
pub fn pages(data: &Data, p: Panel) -> Vec<Row> {
    let cfg = get(data, "settings");
    let group = if p == Television { "tv" } else { "launcher" };
    let labels = &spec()[group]["labels"];
    let mut ids = if p == Television {
        vec![
            "picture", "motion", "sound", "network", "sources", "gaming", "general", "pointer", "access", "privacy",
        ]
    } else {
        vec![
            "appearance",
            "home",
            "quick",
            "inputs",
            "remote",
            "streaming",
            "pc",
            "apps",
            "screensaver",
            "profiles",
            "privacy",
            "system",
        ]
    };
    let brand = brand(data);
    let service = get(data, "update")["current"].as_str();
    // Scarlet has a version of its own; Aurora is the service behind it.
    let (version, about) = if brand == "Scarlet" {
        let own = env!("CARGO_PKG_VERSION");
        (own, format!("Scarlet {own}{}", service.map_or(String::new(), |v| format!(" · with Aurora {v}"))))
    } else {
        let v = service.unwrap_or("Checking…");
        (v, format!("Aurora {v}"))
    };
    let place = cfg["weather"]["city"]
        .as_str()
        .or(get(data, "config")["weather"]["city"].as_str())
        .unwrap_or("");
    let media = get(data, "media");
    let tmdb = if media["configured"] == true {
        format!("TMDB key found · {}", strv(&media["region"]))
    } else if media.is_object() {
        "TMDB key not set".into()
    } else {
        String::new()
    };
    let order = list(&cfg[order_key(p)]);
    ids.sort_by_key(|id| order.iter().position(|v| v == id).unwrap_or(usize::MAX));
    ids.push("power");
    ids.into_iter().map(|id|{
        let title=labels[id].as_str().unwrap_or("Power");
        let advanced=|label:&str|Tile::new(label,Open(json!({"settingsCategory":id,"settingLabel":label,"television":p==Television}))).note("›");
        let pick=|k,t:&str,v:&str|select(cfg,k,t,v);
        let toggle=|k,t:&str,on|switch(cfg,k,t,on);
        let options=|t:&str,section|Tile::new(t,Show(Options(section))).note("›");
        let hook=|t:&str,h:&str|Tile::new(t,Open(json!({"open":h}))).note("›");
        let lg=|t:&str,app:&str|Tile::new(t,Launch(app.into())).note("›");
        let stock=||lg("All LG settings","com.palm.app.settings");
        let tv=|id:&str|crate::shell::tv_settings::rows(data,id);
        let inputs=||Tile::new("Inputs",Show(Inputs)).note("›");
        let items=match id{
            "appearance"=>{
                let mut items=vec![pick("overallTheme","Overall theme","aurora"),options("Blue Crimson",Section::Crimson),{let t=pick("settingsDesign","Settings pages","split");if crate::model::crimson(cfg,"settings"){t.note("Blue Crimson")}else{t}},options("Restore default appearance",Section::Ask("appearance"))];
                if cfg["overallTheme"]!="glass" && !(cfg["overallTheme"]=="mylook"&&cfg["mylookBase"]=="glass"){items.push(pick("theme","Home layout","glass"));}
                items.push(pick("glassTint","Liquid Glass tint","none"));
                if !matches!(strv(&cfg["glassTint"]),""|"none"|"classic"){items.push(pick("glassTintStrength","Tint strength","medium"));}
                items.extend([pick("glassClear","Glass transparency","10"),pick("screenGlass","Screen glass","30"),toggle("nativePanels","Fast panels over HDMI and apps",true)]);
                items.push(Tile::new("Weather location",Type(json!({"for":"weather"}))).note(place));items
            }
            "home"=>vec![options("Header tabs",Section::Tabs),pick("clockZone","Second clock",""),toggle("clockTemp","Temperature beside the clock",false),
                pick("hdmiStyle","HDMI shortcuts","dark"),toggle("intro","“hello” greeting at start",false)],
            "quick"=>vec![pick("ccClockZone","Second clock in Quick Settings",""),toggle("ccTemp","Temperature in Quick Settings",true),
                options("Quick settings buttons",Section::Buttons),options("Large quick settings shortcuts",Section::Grid),toggle("notifications","Notification banners",true),toggle("dnd","Do Not Disturb",false),pick("uiLight","Menu brightness","100")],
            "inputs"=>vec![pick("inputPickerTheme","Input picker theme","overall"),pick("inputPickerSize","Liquid Glass picker size","medium"),
                Tile::new("Preview input picker",Show(Inputs)).note("›"),Tile::new("Manage picker inputs",Show(ManageInputs)).note("›")],
            "remote"=>vec![options("Remote buttons", Section::Remote)],
            "streaming"=>vec![pick("tvTab","TV tab","integrated"),pick("animeTab","Anime tab","integrated"),toggle("scarletTvGrid","Native TV preview",false),toggle("scarletAnimeGrid","Native Anime preview",false),pick("youtubeThumbs","YouTube thumbnails","normal"),Tile::new("Search & Cinema Mode",Say("Save your TMDB key as tv/tmdb.key, then deploy".into())).note(&tmdb)],
            "pc"=>vec![pick("pcAppearance","PC appearance","native"),Tile::new("PC player settings",PcSettings).note("›"),lg("Open PC player","com.aurora.pcplayer")],
            "apps"=>vec![options("Hidden apps",Section::Hidden)],
            "screensaver"=>vec![pick("idleSeconds","Screensaver starts after","15"),pick("pausedIdleSeconds","After a title is paused","15"),options("Fireworks",Section::Saver)],
            "profiles"=>{let mut v=vec![toggle("profilesOff","Profiles",false)];if cfg["profilesOff"]!=true{
                let a=list(&cfg["profiles"]["list"]);let name=a.iter().find(|p|p["id"]==cfg["activeProfile"]).or_else(||a.first()).and_then(|p|p["name"].as_str()).unwrap_or("Me");
                v.push(options("Profile",Section::Profiles).note(name))
            }v}
            "system"=>vec![toggle("startOnLauncher",&format!("Start on {} at power-on", home(data)),true),
                Tile::new("Home launcher",Save("scarletHome",json!(cfg["scarletHome"]!=true))).note(if data.contains_key("home-switching"){"Switching…"}else if cfg["scarletHome"]==true{"Scarlet"}else{"Aurora"}),
                toggle("nativeTvSettings","Native TV settings",true),Tile::new("TV settings",Show(Television)).note("›"),advanced("Update launcher"),options("Send a report to GitHub",Section::Ask("report")),Tile::new(&format!("{brand} version"),Say(about.clone())).note(version)],
            "picture"=>{let mut v=vec![options("Picture presets",Section::Picture)];v.extend(tv(id));v.push(lg("LG picture settings","com.webos.app.picturesettings"));v}
            "sound"=>{let mut v=tv(id);v.push(lg("LG sound settings","com.webos.app.soundsettings"));v}
            "motion"|"gaming"|"pointer"|"access"=>tv(id),
            "network"=>vec![hook("Wi-Fi","wifi"),stock()],
            "sources"=>vec![inputs(),Tile::new("Manage inputs",Show(ManageInputs)).note("›")],
            "general"=>{let mut v=tv(id);v.push(options("Screensaver",Section::Saver));
                if get(data,"tvset")["changed"].as_u64()>Some(0){v.push(options("Undo all TV changes",Section::Ask("tvundo")))}
                v.push(stock());v}
            "privacy" if p==Television=>vec![options("Privacy controls",Section::Privacy("main")),stock()],
            "privacy"=>vec![options("Privacy & ads",Section::Privacy("main"))],
            "power"=>vec![options("Restart the TV",Section::Ask("restart")),options("Turn off the TV",Section::Ask("off"))],
            _=>unreachable!()
        };
        let mut row=Row::new(title,items);row.key=id;row
    }).collect()
}
