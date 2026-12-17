"""Apply Aurora's small integration patch to the pinned, complete PlxNative source.

Preserve upstream layouts, media engines, settings, licenses and source notices.
The separate identity also separates account/profile preferences and runtime files.
"""
import json
import pathlib
import subprocess
import sys

root = pathlib.Path(sys.argv[1]).resolve()
pin = 'f1fdf6bc63ecc8091d2cd359b6ffa39b066948a7'
if subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip() != pin:
    raise SystemExit('Unexpected PC player source revision')

for name in subprocess.check_output(['git', 'ls-files'], cwd=root, text=True).splitlines():
    file = root / name
    if not file.is_file():
        continue
    try:
        text = file.read_text(encoding='utf-8')
    except UnicodeError:
        continue
    changed = text.replace('com.beb.plxnative', 'com.aurora.pcplayer').replace('plxstate.', 'apcstate.')
    if changed != text:
        file.write_text(changed, encoding='utf-8', newline='\n')

def edit(name, before, after, count=1):
    file = root / name
    text = file.read_text(encoding='utf-8')
    if text.count(before) != count:
        raise SystemExit('PC player patch context changed: ' + name + ': ' + before[:70])
    file.write_text(text.replace(before, after), encoding='utf-8', newline='\n')

manifest = root / 'pkg/appinfo.json'
info = json.loads(manifest.read_text())
info.update(title='PC player', vendor='Aurora', noSplashOnLaunch=True, spinnerOnLaunch=False)
manifest.write_text(json.dumps(info, indent=2) + '\n')
for localized in (root / 'pkg/resources').glob('*/appinfo.json'):
    descriptor = json.loads(localized.read_text(encoding='utf-8'))
    descriptor['title'] = info['title']
    localized.write_text(json.dumps(descriptor, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')

edit('rust-modules/base/src/paths.rs',
     '    if app_id == STABLE_APP_ID {\n        return PathBuf::from(DEFAULT_RUNTIME_DIR);\n    }\n', '')
edit('Makefile', 'RUNDIR       = $(if $(filter stable,$(FLAVOR)),/tmp,/tmp/$(APPID))', 'RUNDIR       = /tmp/$(APPID)')
edit('rust-modules/base/src/paths.rs', 'std::path::Path::new("/tmp")',
     'std::path::Path::new("/tmp/com.aurora.pcplayer")', count=4)
flavor = root / 'ci/flavor.py'
text = flavor.read_text(encoding='utf-8')
start = text.index('    mk_rundir = re.search(')
end = text.index('\n    print()', start)
text = text[:start] + '''    check("RUNDIR       = /tmp/$(APPID)" in mk,
          "every PC player install has an app-specific runtime root")
    check('const DEFAULT_RUNTIME_DIR: &str = "/tmp"' in rust
          and "if app_id == STABLE_APP_ID {" not in rust
          and "Path::new(DEFAULT_RUNTIME_DIR).join(app_id)" in rust,
          "Rust and Makefile use the same app-specific runtime rule")
''' + text[end:]
flavor.write_text(text, encoding='utf-8', newline='\n')

edit('rust-modules/plex/src/plex/session.rs',
     '#[serde(rename = "small")]\n    Small,\n    #[default]\n    #[serde(rename = "medium")]',
     '#[default]\n    #[serde(rename = "small")]\n    Small,\n    #[serde(rename = "medium")]')
edit('rust-modules/plex/src/plex/session.rs',
     'Self::LADDER.get(i as usize).copied().unwrap_or(SubtitleSize::Medium)',
     'Self::LADDER.get(i as usize).copied().unwrap_or(SubtitleSize::Small)')
edit('rust-modules/plex/src/plex/session/prefs.rs', 'return Ok(SubtitleSize::Medium);', 'return Ok(SubtitleSize::Small);')
edit('rust-modules/plex/src/plex/session/v0.rs', 'subtitle_size: SubtitleSize::Medium,', 'subtitle_size: SubtitleSize::Small,')

# Update only default/invalid-value assertions. Explicit Medium choices retain their meaning.
for name, numbers in {
    'rust-modules/plex/src/plex/session/prefs_characterisation_tests.rs': [409],
    'rust-modules/plex/src/plex/session/prefs/profile_prefs_tests.rs': [142, 174, 213, 216, 482, 492],
    'rust-modules/media/src/route/decision_prefs_characterisation_tests.rs': [814],
}.items():
    file = root / name
    lines = file.read_text(encoding='utf-8').splitlines()
    for number in numbers:
        if 'SubtitleSize::Medium' not in lines[number - 1]:
            raise SystemExit('Subtitle default assertion context changed: ' + name + ':' + str(number))
        lines[number - 1] = lines[number - 1].replace('SubtitleSize::Medium', 'SubtitleSize::Small')
    file.write_text('\n'.join(lines) + '\n', encoding='utf-8')
# The same Small default in the upstream suites that read the default size (an empty record, a fresh
# session, a profile that never picked). Explicit Medium picks keep their meaning.
edit('rust-modules/media/src/route/prefs_tests.rs',
     'Cells(Quality::Original, DirectPlayMode::Auto, SubtitleSize::Medium, SubtitlePosition::Low,',
     'Cells(Quality::Original, DirectPlayMode::Auto, SubtitleSize::Small, SubtitlePosition::Low,')
edit('rust-modules/media/src/route/prefs_tests.rs',
     'assert_eq!(subtitle_size(), SubtitleSize::Medium, "and it is u1\'s, not u2\'s");',
     'assert_eq!(subtitle_size(), SubtitleSize::Small, "and it is u1\'s, not u2\'s");')
edit('rust-modules/screens/src/preferences/picker_tests.rs',
     'plx_media::route::SubtitleSize::Medium,\n        "the legacy key says Medium");',
     'plx_media::route::SubtitleSize::Small,\n        "the legacy key holds the default");')
edit('rust-modules/screens/src/preferences_tests.rs',
     '    plx_media::route::restore_subtitle_size(plx_media::route::SubtitleSize::Medium);\n'
     '    plx_media::route::restore_subtitle_position(plx_media::route::SubtitlePosition::Low);\n'
     '    let account = Account::new("pref-parent-look"',
     '    plx_media::route::restore_subtitle_size(plx_media::route::SubtitleSize::Small);\n'
     '    plx_media::route::restore_subtitle_position(plx_media::route::SubtitlePosition::Low);\n'
     '    let account = Account::new("pref-parent-look"')
edit('rust-modules/screens/src/preferences_tests.rs',
     'assert_eq!(parent.state.values[size_row], plx_os::i18n::msg::settings_playback_subtitle_size_medium());',
     'assert_eq!(parent.state.values[size_row], plx_os::i18n::msg::settings_playback_subtitle_size_small());')
edit('rust-modules/plex/src/plex/session/prefs_characterisation_tests.rs',
     'assert_eq!(stored_effective::<SubtitleSizePref>(&fresh, &seat), SubtitleSize::Medium,',
     'assert_eq!(stored_effective::<SubtitleSizePref>(&fresh, &seat), SubtitleSize::Small,')
file = 'rust-modules/src/app/restore_characterisation_tests.rs'
edit(file, 'const DEFAULTS: Cells = Cells {\n    quality: PlaybackQuality::Original,\n    direct_play: DirectPlayMode::Auto,\n    size: SubtitleSize::Medium,',
     'const DEFAULTS: Cells = Cells {\n    quality: PlaybackQuality::Original,\n    direct_play: DirectPlayMode::Auto,\n    size: SubtitleSize::Small,')
edit(file, 'assert_eq!(session::peek().prefs.subtitle_size, SubtitleSize::Medium, "the legacy key chose nothing");',
     'assert_eq!(session::peek().prefs.subtitle_size, SubtitleSize::Small, "the legacy key chose nothing");')
edit(file, 'assert_eq!((a.subtitle_size(), a.direct_play_mode()), (SubtitleSize::Medium, DirectPlayMode::Auto),',
     'assert_eq!((a.subtitle_size(), a.direct_play_mode()), (SubtitleSize::Small, DirectPlayMode::Auto),')
edit(file, 'assert_eq!(plx_media::route::subtitle_size(), SubtitleSize::Medium, "B reads Medium, not A\'s Large");',
     'assert_eq!(plx_media::route::subtitle_size(), SubtitleSize::Small, "B reads the default, not A\'s Large");')
edit(file, 'assert_eq!(plx_media::route::subtitle_size(), SubtitleSize::Medium, "B reads the fallback, not A\'s Large");',
     'assert_eq!(plx_media::route::subtitle_size(), SubtitleSize::Small, "B reads the fallback, not A\'s Large");')
# The language pickers save to this television's PC player profile, so they carry no Plex account note.
edit('rust-modules/screens/src/preferences_text_fit_tests.rs',
     '&Whose::Nobody), plx_os::i18n::msg::settings_audio_account_note(), "{tag} {field:?}");',
     '&Whose::Nobody), "", "{tag} {field:?}");')
edit('rust-modules/screens/src/login.rs',
     '_ => self.draw_working(f, p, &env, plx_os::i18n::msg::browse_login_connecting(), focus),',
     '_ => self.draw_working(f, p, &env, "", focus),')
edit('rust-modules/screens/src/preferences.rs',
     '=> plx_os::i18n::msg::settings_audio_account_note(),', '=> "",')

file = 'rust-modules/src/app/deeplink.rs'
edit(file, '    Link(Link),\n}', '    Link(Link),\n    Settings,\n}')
edit(file, '    let Some(plex) = v.get("parameters").and_then(|p| p.get("plex")) else {',
     '    if v.pointer("/parameters/aurora/settings").and_then(|v| v.as_bool()) == Some(true) {\n'
     '        return Parsed::Settings;\n    }\n'
     '    let Some(plex) = v.get("parameters").and_then(|p| p.get("plex")) else {')
edit(file, '    pub(crate) leaves_playback: bool,', '    pub(crate) leaves_playback: bool,\n    pub(crate) open_settings: bool,')
edit(file, '    pub(crate) surface_up: bool,', '    pub(crate) surface_up: bool,\n    pub(crate) settings_up: bool,')
edit(file, '        surface_up: pages.surface_up(),', '        surface_up: pages.surface_up(),\n        settings_up: super::bridge::settings_up(pages),')
edit(file, '            surface_up: false,', '            surface_up: false,\n            settings_up: false,')
edit(file, '    Idle,\n    /// Parsed, waiting to act.', '    Idle,\n    Settings,\n    /// Parsed, waiting to act.')
edit(file, '                Parsed::None => {}', '                Parsed::None => {}\n                Parsed::Settings => self.0 = LinkState::Settings,')
edit(file, '        if matches!(self.0, LinkState::Leaving { .. }) {',
     '        if matches!(self.0, LinkState::Settings) {\n'
     '            if env.foreground && env.root == Root::Home && (!env.surface_up || env.settings_up) && !env.nav_pending {\n'
     '                self.0 = LinkState::Idle;\n                out.open_settings = true;\n            }\n            return out;\n        }\n'
     '        if matches!(self.0, LinkState::Leaving { .. }) {')
edit(file, '            (_, link @ Parsed::Link(_)) => Some(link),',
     '            (_, intent @ (Parsed::Link(_) | Parsed::Settings)) => Some(intent),')
edit(file, '            (Some(link @ Parsed::Link(_)), _) => Some(link),',
     '            (Some(intent @ (Parsed::Link(_) | Parsed::Settings)), _) => Some(intent),')
edit(file, '            LinkEvent::Arrived(Parsed::Bad) => "bad".into(),',
     '            LinkEvent::Arrived(Parsed::Settings) => "settings".into(),\n'
     '            LinkEvent::Arrived(Parsed::Bad) => "bad".into(),')
edit(file, '        assert_eq!(rk_of(fold_arrivals(&[plain, bad])), "bad");',
     '        let settings = r#"{"parameters":{"aurora":{"settings":true}}}"#.to_owned();\n'
     '        assert_eq!(rk_of(fold_arrivals(&[settings.clone(), plain.clone()])), "settings");\n'
     '        assert_eq!(rk_of(fold_arrivals(&[l("1"), settings.clone()])), "settings");\n'
     '        assert_eq!(rk_of(fold_arrivals(&[settings, l("2")])), "2");\n'
     '        assert_eq!(rk_of(fold_arrivals(&[plain, bad])), "bad");')
edit(file, '    for fx in out.fx {', '    if out.open_settings { super::bridge::open_settings(pages); }\n    for fx in out.fx {')
edit(file, '    fn fx_names(fx: &[Fx<AppHost>]) -> Vec<String> {',
     '    #[test]\n    fn aurora_settings_waits_for_foreground_and_uses_no_plex_roster() {\n'
     '        assert_eq!(parse(r#"{"parameters":{"aurora":{"settings":true}}}"#), Parsed::Settings);\n'
     '        let mut link = DeepLink::default();\n        let mut e = env(&EMPTY);\n        e.foreground = false;\n'
     '        assert!(!link.step(LinkEvent::Arrived(Parsed::Settings), &e).open_settings);\n'
     '        e.foreground = true;\n        assert!(link.step(LinkEvent::Frame, &e).open_settings);\n'
     '        assert!(!link.step(LinkEvent::Frame, &e).open_settings);\n    }\n\n'
     '    fn fx_names(fx: &[Fx<AppHost>]) -> Vec<String> {')

subprocess.run(['git', 'apply', '--ignore-space-change', '--whitespace=error', str(pathlib.Path(__file__).with_name('pc-audio.patch').resolve())], cwd=root, check=True)
# Aurora's playback controls: a BACK that would end a playing film asks first, and GREEN shows or hides the transport.
subprocess.run(['git', 'apply', '--ignore-space-change', '--whitespace=error', str(pathlib.Path(__file__).with_name('pc-controls.patch').resolve())], cwd=root, check=True)
# Aurora 2.5.3: a film Aurora's PC submenu started (parameters.aurora.returnOnStop) goes back to Aurora when it ends (the
# app quits), and the screen stays black between Aurora and the film, so the player's own Home never shows in between.
subprocess.run(['git', 'apply', '--ignore-space-change', '--whitespace=error', str(pathlib.Path(__file__).with_name('pc-return.patch').resolve())], cwd=root, check=True)
# Aurora 2.5.5: Next in the player bar for an episode Aurora's PC submenu grouped from file names (parameters.aurora.next):
# Plex keeps such a file as a film with no queue successor, so Aurora names the ones after it.
subprocess.run(['git', 'apply', '--ignore-space-change', '--whitespace=error', str(pathlib.Path(__file__).with_name('pc-next.patch').resolve())], cwd=root, check=True)
print('Prepared isolated PC player with local language settings, the stop question, the Green key, the return to Aurora and Next for Aurora\'s episodes. Dolby Vision remains upstream Auto. Native layouts and engines preserved.')
