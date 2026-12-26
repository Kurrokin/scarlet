# Tasks

## Now (2026-12-26, Scarlet 0.11.0 and service 3.6.0): deployed

- [x] Deploy: 15:10, Prime Video stayed in front; service 3.6.0 and Scarlet 0.11.0 are on the TV (2026-12-26).
- [ ] Live checks. Done without touching the screen: every menu page of every input answers, and the settings of the TV stay the same. Open: the list "To see on the real TV" below. Create `picture-locked` in /media/developer/aurora before a test that changes the picture; remove it after (`scarletd/src/luna.rs`).
- [x] Push main (2026-12-26); the push starts the release run on GitHub (`.github/workflows/release.yml`).
- [x] Records for 0.11.0: HANDOFF.md stop point, this file, `docs/release-notes.md`, `docs/ARCHITECTURE.md`, checked against the code (2026-12-26).

## To see on the real TV (open)

- [ ] Quick Settings over HDMI: the tabs, the tiles and the menus of an input; no flicker or gap in the sound as the live frame rate starts; the log has no "the picture went" (`scarletd/src/signal.rs`).
- [ ] One change of a TV setting made by the owner in the input's menu, and its Undo (`scarletd/src/tvset.rs`).
- [ ] Joining a Wi-Fi network: not tried on the TV yet (`scarletd/src/wifi.rs`).
- [ ] A real console turned on and off with Quick Settings open (`scarletd/src/apps.rs`).
- [ ] The pointer on the size slider of Quick Settings.
- [ ] Closing Quick Settings after switching AirPlay: the arrows reach the input at once (`scarlet/src/panel.rs` `panel_leaving`).
- [ ] `voluntary_ctxt_switches` of hidden Home: about 300 per 10 s expected.
- [ ] A jump while paused in Scarlet's player (`scarlet/src/player.rs`).
- [x] `picture-locked` removed from /media/developer/aurora after the tests.

## 2026-12-26, third list of the day (the owner, 15:40, after the deploy of 0.11.0)

- [ ] 55a. **First of all:** the remote froze on Home. A closed Quick Settings or input picker stayed over Home, unseen, and took every button (`scarlet/src/surface.rs` `hide`, `scarlet/src/lib.rs`). Fix the root of it.
- [ ] 55b. The glass of Quick Settings is gone again over HDMI (every "glass capture VIDEO" failed after the TV started at 15:04; `scarletd/src/saver.rs`).
- [ ] 55c. Launcher settings have no glass over HDMI.
- [ ] 55d. The HDMI tabs come late in Quick Settings, and so does the picture info at the bottom.
- [ ] 55e. The menu that opens after a press on an HDMI tab: three layouts to choose from in Launcher settings (Original, Hybrid, Scarlet). They exist; tell the owner where.
- [ ] 55f. A way to edit the menu of an HDMI tab.
- [ ] 55g. (added by the owner at 16:05) The picture info at the bottom of Quick Settings: clear, with no squares around the marks. A switch in Launcher settings brings them back.
- [ ] 55h. (added by the owner at 16:05) The same line in black and white only. A switch in Launcher settings brings the colours back.

## 2026-12-26, fourth list of the day (the owner, 16:20): after all of the above is done

- [ ] 56a. Go back over the owner's old messages: whatever was missed is done.
- [ ] 56b. Layouter goes over Launcher settings: explained and organised.
- [ ] 56c. Layouter goes over the HDMI tabs of Quick Settings in all layouts.
- [ ] 56d. Coder goes over all of Scarlet, every line, so that everything that belongs together agrees: no collisions, no bugs.
- [ ] 56e. Debugger goes over Launcher settings, tries to cause bugs and reports them.
- [ ] 56f. Layouter looks for visual inconsistencies in all of the launcher.
- [ ] 56g. Doco documents everything that changed.

## 2026-12-26, second list of the day: HDMI logos, HDMI tabs, HDMI tab quick settings (Scarlet 0.11.0)

Checked in pictures and tests (hidden checks), not yet seen on the real screen; the live checks are in "To see on the real TV" above. Lines below name only what differs from the wish.

The owner: the streaming app tasks are done, all of them. No questions; nothing below 9.5; Rust, native, 64-bit where the rules say so; Scarlet's own visual style; **do not change the TV's picture** (no picture setting is written in a test, and what is on the screen stays).

**Logos**
- [x] 49a. Large coloured logos in the style of the PlayStation's for: Switch, Switch 2, Xbox, Windows 11 (blue, symmetrical), Windows in the four old colours (same symmetrical shape), Apple TV (the coloured glass logo; background white, black or glass with a slight rainbow, chosen in Launcher settings), PC, keyboard and mouse with a screen, streamer.
- [x] 49b. Small button logos for all of them: white outlines like the ones there are; for the consoles their real logos. All in one style, the consoles above all.
- [x] 49c. The old logos stay to be chosen.
- [x] 49d. Every logo applies by itself to its device (a PC gets the blue Windows one).
- [x] 49e. Launcher settings: swap the logo of each HDMI input, and of its small button.
- [x] 49g. (added by the owner the same day) Screen with keyboard and mouse: both end flush with the sides of the screen.
- [x] 49h. (added by the owner the same day) Layouter looks at all logos made for the PC and the streamer.
- [x] 49f. The input picker has the logos and the dot.

- [x] 49i. (added by the owner the same day) Launcher settings: the order of the inputs in the input picker.

**HDMI tabs in Quick Settings**
- [x] 50a. All tiles move down a little; above them slim tabs for the HDMI inputs that are connected. Together they always fill the width of two tiles, symmetrically, however many there are. With none connected they are gone and the tiles move up again.
- [x] 50b. Launcher settings: thickness of the tabs, from slim to full icon size (all four still on one line; it changes the thickness only).
- [x] 50c. "Dynamic HDMI tab": tabs fully dynamic in size.
- [x] 50d. Switches: HDMI tabs on or off; coloured logo on or off; dot on or off.
- [x] 50e. A press on a tab opens the input, or opens the HDMI tab quick settings (setting).
- [x] 50f. (added by the owner the same day) Launcher settings: how the HDMI tabs look, for every size on its own: with the input name; without the name; logo only; the logo filling all of the glass, with the glass effect on it; the logo filling it without the effect.
  Result: a dynamic tab has no choice of its own for the name: the chosen one always shows its name, and the others have the logo-only, plain, glass and solid looks. Auto (the default) shows the name only where it fits.

**HDMI tab quick settings** (after https://github.com/Luciano-Gert/webos-quick-menu, MIT; made our own, every feature kept)
- [x] 51a. A press on an HDMI tab changes the tiles and all below them to the menus of that input.
- [x] 51b. The TV settings button of Quick Settings opens the TV settings in the new style.
  Result: the button opens the input's menu by default; the setting "TV settings button" makes it open the TV settings pages instead.
- [x] 51c. At the bottom of Quick Settings: what is on the screen now (SDR, HDR, Dolby Vision, resolution, frames a second live, VRR, game mode with the gamepad, low latency, PCM and so on). In the HDMI tab quick settings: the same for that input.
- [x] 51d. Three layouts: Original, Hybrid, Scarlet; in Launcher settings, and a Quick Settings button.
- [x] 51e. (added by the owner the same day) Quick Settings: inside a tab, an arrow in the top left corner leads back. Launcher settings: the arrow on, off, or only in the HDMI tabs.

**Size of Quick Settings** (added by the owner the same day)
- [x] 54a. Launcher settings: the size of Quick Settings on a slider with 5 steps; the size of today is step 4, one before the largest.
- [x] 54b. A slider for that in Quick Settings itself, switched on or off in Launcher settings. A press activates it; only then the arrows or the pointer change the size. Another press, or BACK, leaves it.
- [x] 54c. Also a big tab (large tile) for the slider.
- [x] 54d. Three styles for the slider of Quick Settings (not for the big tab).

**Looks and settings**
- [x] 52a. A square layout for everything.
- [x] 52b. A black theme for the launcher in the style of the HDMI tab quick settings.
- [x] 52c. Input picker, smallest size, as a list: layouter goes over it; words are cut in half.
- [x] 52d. Launcher settings, menus and submenus, reordered where needed; new things explained; grey where they cannot be used now.
- [x] 52e. No conflicts: two styles of the TV settings save to the same place, and nothing works against something else (as HDMI 3 and Home once did).

**Reviews and the end**
- [x] 53a. Layouter and coder plan it first, then are part of each step.
- [x] 53b. Layouter, coder and debugger sweep these tasks, then all of the launcher's code.
- [x] 53c. After the usual checks the debugger hunts for bugs and tries to cause them.
- [x] 53d. Deploy, records, push to main (2026-12-26).

## Earlier (2026-12-26, first list; the streaming app items are closed by the owner)

- [x] Scarlet app 0.10.0, web player 3.5.0 and then 3.5.1, and the PC player of GitHub's build (`pc-player-build-3`, sha256 checked) are on the TV.
- [x] A real update from GitHub: the TV found 3.5.0, installed it in about 20 s and showed "complete".
- [x] Seen on the TV: 4.5 s hold (simulated in the hook's log) records a bug; ••• 2 s restarts Scarlet; left and right with the bar hidden in the Anime player (787 to 797, back 813 to 803); Subscriptions signed in with small thumbnails; the four coloured buttons in YouTube; an LG service switched off while YouTube plays (the video went on).
- [x] Coloured buttons in Prime Video and Apple TV (`scarletd/src/buttons.rs` `stream`): each opens its list, a second press closes it.
- [x] The last lines of YouTube's extended settings hung out of the panel (`tv/youtube-page.js`).
- [x] Aurora's measuring tools, `scarlet/bundle.sh` and `scarlet/verify-kits.sh` are gone.
- [x] Prime Video retested with the last review fixes: green, blue, and BACK, an arrow, then green (2026-12-26).
- [x] (closed by the owner 2026-12-26) Netflix: the first press stopped one row short; a third DOWN is in (3.5.2), not yet pressed on the TV. Apple TV: not pressed again since 3.5.1.
- [x] (closed by the owner 2026-12-26) Highest quality (blue held 1 s) does nothing in Netflix, Prime Video and Apple TV: none of the apps has a quality setting on the TV. Measured with `com.webos.service.videooutput/getStatus` (sourceInput): Apple TV 3840x1920 Dolby Vision, Prime Video 3840x2160 HDR10, Netflix 1920x1080 Dolby Vision for 40 s on a fast line. Netflix's limit is the account's (plan, or "Data usage per screen" on the website): the owner has to look there.
- [x] Owner's decision 2026-12-26: no work on previews in the streaming apps.
- [ ] PC player: a film from the PC page, resume, Next, left and right with the bar hidden, back to the PC page. Its own tests were not run.
- [ ] Quick Settings: press "Record a bug" and "Restart Scarlet" there. A coloured button with an own shortcut outside a video. Left and right in Scarlet's TV player with 3.5.1.
- [ ] Glass over a visible HDMI picture.
- [ ] With the owner's hand: the pointer highlight (`pointerLeaves`), the real wheel held 4.5 s, the real ••• held 2 s.
- [x] (closed by the owner 2026-12-26) Disney+: skipped by the owner; green, yellow and blue do nothing known there.
- [ ] Bugs: when the owner says bugs were recorded, run `tools\get-bugs.ps1`, read `bugs\`, find the cause, fix (46c).
- [ ] GitHub Support answer; old YouTube apps on a first install (unit tests only); LG's panels in the first 16 s after power-on (33j); switching an LG service on whose mask systemd has read still reloads (42e).

## Now (2026-12-25, history)

- [x] Dynamic Default: settled by the owner; the first installation starts with the owner's look (`tv/dynamic-default.json`).
- [x] Push of main with 0.9.1 (coordinator, 2026-12-25 after the deploy).
- [x] The cleaned history is on GitHub (2026-12-25, with the owner's yes). Older clones must be cloned again, never pushed from. Originals only on the PC, outside Git.
- [x] Four old releases deleted, signed in with the owner's yes (2026-12-25).
- [x] GitHub's two email privacy settings are on (2026-12-25).
- [x] GitHub's build of v3.4.1: `scarlet/build.cjs` makes `target/wide` before both builds start; published (2026-12-25).
- [ ] Answer of GitHub Support to the clean-up request (sent 2026-12-25); then check it.
- [x] Off fixed 2026-12-26 (`core.rs` `web_waits`); on still reloads where systemd has read the mask. Was: switching an LG service or AirPlay/Chromecast on or off in the settings still reloads systemd, so a web app paused in the background ends; not yet seen with a real YouTube session after a standby.
- [x] GitHub builds Scarlet: release v3.4.0 with Scarlet 0.9.1 is published (2026-12-25). The build machine had no working linker for Rust's build scripts; `.github/workflows/release.yml` installs one, `.github/note.sh` makes errors readable. The TV finds the release and says it is up to date. A real update is seen with the next version (raise `app/appinfo.json` and `tv/release.json`).
- [x] The repository is public.

## New from the owner (2026-12-25 night and 2026-12-26; done in code)

- [x] 44a. Quick Settings: a button that restarts the launcher. Done 2026-12-26 (Restart Scarlet); in code and in hidden checks; not yet pressed on the TV.
- [x] 44b. Remote: a very long press (2 seconds) on the button to the right of 0 restarts the launcher. Done 2026-12-26; in code and tested; not yet pressed on the real remote.
- [x] 44c. Launcher settings: every setting says what it does and what it works with (which layout, page or feature). Done 2026-12-26 (fourth field "works with" in `settings.json`).
- [x] 44d. `layouter-2.0` goes over the remote remapping: its page, the list in it, and the way a button is remapped. Done 2026-12-26: 6.8, then 9.2, final 9.6.
- [x] 44e. Coloured buttons while media plays: the owner's own shortcuts on them are bypassed then. Make it so, say it in the settings, and explain what the coloured buttons do in the player. A toggle turns this off. Done 2026-12-26 (setting `mediaColours`); in code, unit tests and hidden checks, not yet with own shortcuts on the real remote.
- [x] 44f. While 44e is on, the remapping page does not show the coloured buttons as mapped: it shows nothing, or their original function. A toggle chooses which. Done 2026-12-26 (setting `coloursShow`).
- [x] 44g. Remapping explains the delayed (long) presses, and that each button can be mapped twice, with the restrictions. Done 2026-12-26.
- [x] 44h. Launcher settings: settings that cannot be used now (wrong layout and so on) are grey. Done 2026-12-26, with the reason shown.
- [x] 44i. The launcher menu is easy to understand. Done 2026-12-26 (layouter-2.0 went over it with 44d and 44j).
- [x] 44j. The settings of the PC, Anime and TV pages are easy to understand, and grey where they cannot be used. Done 2026-12-26.
- [x] 44k. A toggle in Launcher settings and in Quick Settings: the pointer's highlight does not stick. When the pointer leaves an item, icon or setting, it is no longer lit. Done 2026-12-26 (setting `pointerLeaves`, off until switched on); the highlight setting not yet seen on the real screen.
- [x] 46a. (2026-12-25, later) Capture a bug by a button: holding the wheel button (OK) for 4.5 seconds records the bug, for the coder to go over together with the code. Done 2026-12-26 (`scarletd/src/capture.rs`); one bug recorded live in 0.65 s through the service; the real wheel hold not yet tried.
- [x] 46b. A Quick Settings button that does the same. Done 2026-12-26 ("Record a bug").
- [x] 46c. `coder-2.0` goes over this code and how it works, and says whether it can be made better. Done 2026-12-26: 7.9, then 9.4, 9.6 with its last patch, which is in.
- [x] 47. (2026-12-26) Remote buttons: the button "VIVO go" is called "Movies", and the button "Apps" (1038) "Prime Video". Done 2026-12-26.
- [x] 48. (2026-12-26) PC, TV and Anime, while something plays: LEFT or RIGHT with the playback bar off the screen shows the bar and moves the playback 10 seconds that way. Done 2026-12-26: TV, Anime web players and Scarlet's TV player on the TV; PC player with its next build.
- [x] 48. (2026-12-26) Players of PC, TV and Anime: while a video plays and the playback bar is off the screen, left and right show the bar and move the video 10 seconds in that direction; the time bar is highlighted until the bar goes. Same as the line above (done 2026-12-26).
- [x] 44l. Afterwards: test on the TV (the owner allows full control), document, deploy, push. Done 2026-12-26: tested, documented, deployed except the two packages that wait on the TV (see Now); push follows the record.

## Lost OK on Home (2026-12-25 night)

- [x] 45a. OK did nothing although an app was lit. Seen live by the owner; on the TV all five lost presses came while the pointer was awake (kernel log of the cursor against the remote's log). Cause: such an OK is a mouse click, and when the hand moved the pointer by 24 px before letting go, `pointer()` gave the press up. Pressing HOME put the pointer away, so OK worked again.
- [x] 45b. Fix (`scarlet/src/shell.rs`: `ok_down`, `HomePress.from`, `pointer_awake`): until OK is let go the press keeps what it began on; on an item under the pointer it is given up only 80 px away.
- [x] 45c. Test in `check_presses` (`SCARLET_CHECK=presses` runs it alone): fails with the old code on the TV, passes with the new.
- [x] 45d. (0.9.3 went in on 2026-12-26 at 00:17; the files are in the backups.) 0.9.3 waits on the TV (`kits/`); the service installs it when an app or input other than Scarlet and its players was in front for 20 s. Then the owner tries OK. Not pushed; the release 3.4.2 on GitHub does not have this fix, the next one needs a new service version. After 0.9.3 runs: delete the theme files with the old name on the TV.

## Open after Scarlet 0.9.0 (2026-12-25, not proven)

- [x] (closed by the owner 2026-12-26) Coloured buttons in Netflix, Prime Video, Apple TV and Disney+ while something plays (39q).
- [ ] Glass over a visible HDMI picture (40f, 39e): not seen live; the computer on HDMI 3 showed black then.
- [ ] Subscriptions of YouTube seen signed in (39v).
- [ ] A real update from GitHub (39k; the release is there, seen with the version after 3.4.1). `scarletd/src/update.rs`
- [ ] Removal of old YouTube apps on a first install, run on a TV (37a). `extras/youtube`
- [ ] PC player, next build on GitHub: the curtain hides a profile picker or sign-in and quits after 12 s (`deeplink.rs` curtain); Next is lost when a waiting film is brought back with `{"aurora":{"resume":true}}` (`note_aurora`); account language preferences are replaced by empty ones when plex.tv does not answer (`load_pc`).
- [x] Fallback service (`tv/*.js`) without the Anime rows by genre and without coloured buttons. Done 2026-12-26 (`tv/player-keys.js`, shelf in `tv/catalog-anime.js`).
- [ ] Owner decides about deleting `scarlet/bundle.sh`, `scarlet/verify-kits.sh` and Aurora's tools (`tools/check-launcher.js`, `tools/measure-*.js`).

## Service 3.4.2, Scarlet 0.9.2 (2026-12-25 night)

- [x] 43a. The saved Default theme's internal name is `mylook` everywhere. A TV with the older name needs its files renamed once by hand (`mylook-theme.json`, `wallpaper/mylook.*`); only the owner's TV has them.
- [ ] 43b. On the TV.

## Service 3.4.1 (2026-12-25 evening; Scarlet app unchanged, 0.9.1)

- [x] 42a. YouTube closed by itself in the middle of a video. Not the thumbnail size (that was at 9, YouTube's own).
- [x] 42b. Cause: LG starts its uploader (uploadd) again after every standby although its unit is masked. Scarlet's 5-minute check (`scarletd/src/services.rs`, `tv/services.js`) then ran `systemctl daemon-reload`; after a reload lsm-ready.path starts lsm-ready.service, which stops and starts webapp-mgr.service, so every web app ends. Evidence on the TV: YouTube gone at uptime 66117.14 with no key pressed, the same second as the check; again at 69128.9.
- [x] 42c. Fix: `enforce` in `services.rs` reloads only for a new mask (or one systemd has not read yet); a masked service that runs again only gets its process ended. `core::web_free()`: without the viewer's own switch, a reload (`services.rs`, `connect.rs`) waits until Scarlet or an input is in front. `tv/services.js`: no reload when the mask exists.
- [x] 42d. Tests: scarletd 76 of 76 on the TV; all JavaScript tests pass; a new test in each (the JavaScript one fails with the old code). Live: a stand-in `uploadd` was ended by the check, the web engine kept running.
- [x] 42e. Switching OFF an LG service or AirPlay/Chromecast no longer reloads systemd while a web app is open (done 2026-12-26, 0.10.0). Still open: switching ON one whose mask systemd has read still reloads. Not seen with a real YouTube session after a standby.

## Scarlet 0.9.1, service 3.4.0 (2026-12-25)

- [x] 41a. HDMI buttons on Home are lit only while the pointer is over them; arrows or OK bring the light back; OK opens nothing that is not lit.
- [x] 41b. Home sometimes did not react to OK: a trembling remote sent OK as a click at the unseen pointer, and the press was lost. Now a click while the pointer rests is OK for what is lit (`shell.rs` `click()`); Home, Quick Settings and Input over the service put the pointer to rest; a click on an empty place of a page opens what is lit; a second launch says "The TV is still opening the last one"; a press while the screensaver is only being asked for counts. `check_presses` fails on the old behaviour and passes now.
- [x] 41c. The owner's launcher settings and dock are what a first installation starts with (`tv/dynamic-default.json`, new part "dock"; no weather place, profile, input names or the two private apps). An update keeps what is there.
- [x] 41d. The click case with the real remote: tested by the owner, works (2026-12-25).
- Deployed to the TV 2026-12-25 16:25; pushed to main (coordinator). Checks: native exit 0; 75 service tests; 378 and 23 JavaScript tests; no failures.

## Scarlet 0.9.0, service 3.4.0 (2026-12-25)

- Deployed to the TV 2026-12-25; committed locally up to 7692c65; not pushed.
- What came with it (`git log 8ac5b59..HEAD`): inputs in line with the header; PC "Title page" before the series' poster at the right, with the numbers under the title (checked with six real posters off-screen on the TV); the PS5's blue tile in Recently opened in all three looks; the glass of the page under the settings has its own texture (`gl.rs` `page_blur`), also over a title page; the picture under the glass taken ahead at most once in six hours, never black; sleep timer under the pointer; wheel in pickers and questions; TV player goes back to where the video was after a skip that failed; anime pages with numbers like .5; wallpaper on time after standby; an install goes on where LG's Home cannot be blocked; Dim menus for the player's wheel; PC player with the coloured buttons installed (sha256 f388cf93...).
- Checks: native checks exit 0 on the TV; 75 service tests; 396 JavaScript tests; every tv/player/catalog script passes `node --check` on the TV; Quick Settings and Recently opened opened and closed live over HDMI 3 (29 and 6 ms), input stayed in front; settings of the viewer unchanged.

## Scarlet 0.8.0, service 3.3.0 (2026-12-25)

- 0.7.0 and service 3.2.0 (2026-12-24, between 0.6.1 and 0.8.0): HDMI dot or whole button, Anime rows by genre or studio, hidden anime, header arrow off, coloured buttons with holds, PC title pages, YouTube in ten sizes, YouTube on a first install, settings pages of PC, TV and Anime with their own layouts, TV player's wheel like Anime's, also on the streaming site's page, Server 1 and 2 names swapped.
- 0.8.0: HDMI buttons on Home small, dynamic or open; "Glass over HDMI and apps" in the Glass tab; "Home glass launcher settings page"; pointer navigation Pressed or Free; gentle pages under the pointer; lists of seasons; YouTube size for its home page or all of YouTube; coloured buttons (Red bar, Green subtitles, Yellow list, Blue settings); Update Scarlet from GitHub; Messages is a page of its own.
- Root causes fixed: Home stayed on 0.6.1 while the panels were 0.7.0 (`scarletd/src/apps.rs` `catch_up()`); the remote stopped over HDMI because each new panel was killed with its request's thread (`scarletd/src/base.rs` `child()`, with a test).
- Checks: native checks exit 0 on the C4; scarletd 74 of 74; JavaScript 396 of 396.

## The owner's last list, 2026-12-24 evening ("this is the last message from me, about scarlet")

Order of the end: everything built and tested, rules checked, layouter-2.0, coder-2.0 and debugger over all of it, then ONE deploy, then main.

**HDMI on Home**
- [x] 35a. Launcher settings: the dot of an input that is off is red or grey, as chosen.
- [x] 35b. Until the TV has told the state, the dot has the other colour: grey while red/green is chosen, red while grey/green is chosen.
- [x] 35c. Option: instead of a dot the whole HDMI button has the colour of its state.
- [x] 35d. Stillwater and Icon inputs: every input is closed unless it is highlighted.
- [x] 35e. Stillwater and Icon inputs: closed, the dot stands below the icon.
- [x] 35f. Stillwater: the dock in its usual place, its apps in line with the docks of the other layouts, the inputs left of them.

**Anime submenu**
- [x] 35g. Option not to see "New since your last visit".
- [x] 35i. Rows such as Coming soon, New since your last visit and Trending can be swapped for others: by studio or by genres (up to 5 genres for each row, chosen in the settings).
- [x] 35j. Header pictures for every show without one, when it is added; Refresh checks the header pictures of all shows too.
- [x] 35k. Settings: a list of the hidden anime.
- [x] 35l. Hide an anime from the list of a long press.

**Remote** (press; long press = 1 s; very long press = 1.5 s; the long ones never disturb the press; long and very long never on the same button; in every player and app)
- [x] 35n. The rules above.
- [x] 35o. Red: a press shows and hides the pointer and the playback bar.
- [x] 35p. Green: a press shows and hides the subtitles; a long press goes between the two smallest subtitle sizes.
- [x] 35q. Yellow: a press shows and hides the list of subtitles.
- [x] 35r. Blue: a press shows the playback settings (the list behind the wheel); a very long press goes between English and the original soundtrack.
- [x] 35s. All of these can be chosen under Remote buttons.

**YouTube**
- [x] 35h. A video sometimes opens black until Play is pressed.
- [x] 35t. The thumbnail size flickers from the old to the new one when YouTube opens.
- [x] 35u. A Quick Settings button that goes through the sizes.
- [x] 35x. The size is a slider with 10 levels: Normal is 9, the smallest so far is 2; with the word and the percentage.
- [x] 35y. YouTube's own coloured buttons do nothing, except the one that opens its extended settings: from green to blue.
- [x] 35z. The logo in the YouTube icon 15 % smaller.

**Scarlet**
- [x] 35m. Option: no arrow in the header; Home in the header of a submenu, pressed on the submenu's own Home page, goes to Scarlet's Home.
- [x] 35v. Glass over HDMI works for Quick Settings, the input picker and Recently opened, with a switch in Launcher settings under HDMI.
- [x] 35w. "Input picker size" changes the size.

PC submenu (added by the owner on 2026-12-24):

- [x] 36a. Episode lists: the time left and the watched mark stand under the episode name and do not overlap it.
- [x] 36b. All episode list layouts of the TV and Anime submenus are there for PC too.
- [x] 36c. layouter-2.0 looks at the present episode list layout.

New installs (added by the owner on 2026-12-24):

- [x] 37. The first time Scarlet comes to a TV, the YouTube app of the owner's TV (youtube-webos 0.5.3) comes with it, from wherever Scarlet is installed. The installer is in `extras/youtube`.
- [x] 37a. The owner, 2026-12-24: it then deletes the old YouTube app, "officials and unofficials, unless its the same exactly version of my youtube app". Note (2026-12-25): the removal on a first install was never run on a TV.
- [x] 37b. The owner, 2026-12-24: Aurora does not count as Scarlet. "if i install scarlet on aurora it should delete aurora, and its still considered a new install."

Settings of the submenus and the TV player (added by the owner on 2026-12-24):

- [x] 38a. The settings pages of PC, Anime and TV, and every setting in them, look as in Dynamic Default; at least one more layout to choose from.
- [x] 38b. layouter-2.0 opens the settings page of each of the three and all settings within them.
- [x] 38c. TV: the settings behind the wheel of the player have the style of the Anime submenu's, and everything in them works.
- [x] 38d. Anime: Server 2 is called Server 1 and the other way round.

The owner's list of 2026-12-25:

- [x] 39a. HDMI buttons on Home close to the icon (and the dot) when none of them is highlighted, in every layout that can.
- [x] 39b. Launcher settings > HDMI: "Dynamic HDMI buttons": always small, dynamic, always expanded.
- [x] 39c. Over HDMI 3 the HDMI tab of Launcher settings lacks options that Home has, and the remote can stop answering: find the root cause and fix it.
- [x] 39d. "Glass over HDMI" moves to the Glass tab.
- [x] 39e. With "Glass over HDMI" on, the active glass look is the same over HDMI, apps and everything, Launcher settings included.
- [x] 39f. Launcher settings have glass everywhere, not only from Home.
- [x] 39g. Glass tab: "Home glass launcher settings page" (Home's wallpaper behind it): everywhere; everywhere except HDMI; HDMI and Home; Home only.
- [x] 39h. The delay before the glass over HDMI shows.
- [x] 39i. TV and Anime: the pointer moves the page less violently between titles, with a gentler animation.
- [x] 39j. TV title pages: a long press on the season button, and a press on the season above the episodes, open a list of seasons; Anime likewise, with its related titles.
- [x] 39k. Scarlet updates itself from GitHub. Note: a real update from GitHub not run yet (needs a public repository and a release).
- [x] 39l. YouTube's thumbnail size affects YouTube's home screen only.
- [x] 39m. A switch for the thumbnail size in all of YouTube, with as many in a row as fit, so that no part of the screen stays black.
- [x] 39v. Subscriptions and channel pages: no empty part of the screen beside smaller thumbnails (the owner, 2026-12-25). Note: Subscriptions not seen signed in.
- [x] 39n. In Launcher settings and TV settings the pointer only highlights an option; a press opens it. System: "Pointer navigation", free or pressed.
- [x] 39o. Red shows and hides the playback bar (it does not). Done: the press shows and hides the bar (0.8.0).
- [x] 39p. A long press on Blue chooses the highest quality of the stream.
- [x] 39q. The coloured buttons work in PC, Anime and TV, YouTube, and streaming apps such as Netflix, Prime Video, Apple TV and Disney+. Note: not tried in Netflix, Prime Video, Apple TV or Disney+ while something plays. The PC player with the coloured buttons is built by GitHub after the push and is not installed yet.
- [x] 39r. debugger, coder-2.0 and layouter-2.0 go over all of this and the fixes.
- [x] 39s. layouter-2.0 goes over Launcher settings and each tab: is everything organized?
- [x] 39t. Frame rates of Quick Settings, Recently opened, the input picker and Launcher settings opening over HDMI 3 with the glass on; better where they are low.
- [ ] 39u. Rules, tests, deploy, documents, push, and the repository becomes public. Note: records, rules, tests and the documents are done; the deploy, the push and the public repository are open (see HANDOFF.md).

The owner's list of 2026-12-25, second:

- [ ] 40a. Clean the owner's GitHub from personal data that people can see. Nothing is pushed before the owner says so.
- [x] 40b. Icon inputs on Home: icons and circles as large as they were before, the icon in the middle; the dot a little smaller if it has to be, under the icon.
- [x] 40c. Stillwater: a switch for the side of the dock on which the HDMI inputs stand.
- [x] 40d. Icon inputs: choose the place of the inputs: either side of the dock, under or beside the clock, under or beside the Quick Settings button, or where they are now; neatly in the corner when that corner is empty or holds clock and button in one; they leave elegantly when a submenu opens.
- [x] 40e. PC, TV and Anime without the arrow back to Home: Home pressed on the submenu's own Home leads to Scarlet's Home. A switch in Launcher settings brings the arrow back.
- [x] 40f. The glass over HDMI 3 still comes with a delay.
- [x] 40g. "Home glass launcher settings page": "Home only" without the submenus, and a new choice Home and submenus.
- [x] 40h. Test and deploy. No push yet.
- [x] 40i. Settings with the list at the side: a press on the last list, where the setting itself is changed, enters it, without a press on the setting's row first.
- [x] 40j. PC, episodes as "Title page": the large picture behind a series is its poster, not the photo of the episode.
- [x] 40k. Recently opened: HDMI 1, the PS5, has the blue PlayStation 5 icon.
- [ ] 40l. Everything completely finished; everything on par with the rules.
- [x] 40m. coder-2.0 sweeps every line of Scarlet and of what was made for it.
- [x] 40n. debugger sweeps every line of Scarlet.
- [x] 40o. Deploy. No push: before a push the owner is asked whether Dynamic Default is saved again. Done: deployed 2026-12-25; not pushed.

State of 40, 2026-12-25 (0.9.0, service 3.4.0; deployed to the TV 2026-12-25, committed locally up to 7692c65, NOT pushed):
- On the TV: Scarlet 0.9.0 and service 3.4.0. Done: 40b to 40k. 40l done except the open points under "Open after Scarlet 0.9.0".
- Reviews: coder-2.0 and debugger read every line of scarlet/src, scarletd/src, tv/, the player and the installers (partly read: tv.css, anime.css, some old test files); all findings fixed. Last scores: layouter inputs 9.6, page glass 9.6, PC title page 9.5, PS5 tile 9.6; coder: all points of the last reviews (9.2 to 9.3) applied, by its word a pass with them.
- 40a: cleaned copies of all 7 repositories are ready on the PC; nothing pushed.
- Checks: native checks exit 0 on the TV; 75 service tests; 396 JavaScript tests; every tv/player/catalog script passes `node --check` on the TV.

## Scarlet 0.6.1 and service 3.1.1 (2026-12-24 evening)

Stop state: branch main (the only one). Push to main with these records. Checks: native exit 0 on the C4; scarletd 65 of 65 unit tests; 383 JavaScript tests on the PC; three restarts. Details in HANDOFF.md.

- [x] 34a. Red dot for an input that is off (no signal, nothing plugged in) on Home, the picker, Stillwater and Icon inputs (`model.rs`, `still.rs`). It was grey since 0.4.3. Reviewed: layouter 9.6, coder 9.8.
- [x] 34b. Quick Settings: buttons of a new installation fit whole (1012 of 1024 px) in every look; with more buttons, a cut row is a faint hint until scrolled to (`drawer.rs` `lay`, `cut`). Reviewed: layouter 9.4 HOLD, then 9.6; hint 9.6; coder 9.7.
- [x] 34c. Settings and ••• buttons: Scarlet asks lginputhook for the hook itself once the TV's input program has run 3 s (`scarlet/src/early.rs`); hook in at about 16 s (15.7 and 16.0 s in two restarts). Over an input the panel waits for the service and opens once. Safety note `hook-tried`, `hook_went_well` after a minute up (`boot.rs`), `tv/init.d/aurora` repair. Reviewed: coder 8.9 HOLD, then 9.6 with its patch.
- [x] 34d. `hook_went_well` and the `tvctl.sh` input (`tv/tvctl.sh` writes `/tmp/aurora-key`): reviewed by coder-2.0 2026-12-26 (hook_went_well and tvctl.sh input 9.6), in with the 0.10.0 work.
- [ ] 33j. Settings and ••• buttons in the first 16 s after power-on still open LG's panels (open); from about 16 s Scarlet's hook is in. Before the service is there (27 to 34 s) Scarlet in front takes the button itself.
- [ ] 33a. Time to the HDMI dots after a cold start: not measured on the screen.
- [ ] 35a. NOT tested: a real remote press between 16 and 30 s after power-on (the presses in tests were made by the script the hook runs).
- [ ] 35b. NOT tested: the start after the last change (no fourth restart; the owner was at the TV).
- [ ] 35c. NOT tested: the repair in `tv/init.d/aurora` on the real TV.

## Earlier: Scarlet finished 2026-12-24 (Scarlet 0.6.0, service 3.1.0; superseded by the block above)

**Final state.** Scarlet is finished in the owner's words ("That it we are finishing scarlet, No new task will be added."). Commits after 6bb04c9: b7239e3, 9cda6c2, 8094482, the coder-2.0 commit after it, 8d7dc12 and the last one with coder-2.0's patch for it. Details in HANDOFF.md.

**The six wishes, done:**
- [x] 32a. Large title of TV and Anime turns every 3 s ("Next large title after", 1 to 5 s); stands still on My list, Details, under the screensaver and on a shelf focus. "Large title": Featured or Last watched.
- [x] 32b. Plex app opens only to play; a series shows its episodes in Scarlet; "PC tab: PC player app" and "Open the PC player" are gone; the PC player's settings are reached only from PC tab settings and BACK leads to Scarlet's PC page.
- [x] 32c. A paused film stays when Home is pressed, is reached again by the same film, by PC in Recently opened, or by "Home goes back to where you were"; when it ends the PC page comes.
- [x] 32d. Eco mode turns the menus to 15 % and back; follows the picture mode of the app or input on screen; a brightness chosen meanwhile stays.
- [x] 32e. Anime player settings behind the gear: a small corner panel (442 px wide, at most 661 px high); the picture stays in view.

**Reviews.** Debugger's sweep: 5 findings, all fixed. layouter-2.0: list, turning title and Last watched 9.6. coder-2.0: 9.6 for the PC player, Eco and large title; 9.7 for series and list. BACK out of the player's settings: 9.7 with coder-2.0's patch.

**Checks.** scarletd 64 of 64 unit tests on the C4; native checks exit 0; 380 JavaScript tests on the PC. Frames of a turn 5.5 to 7.9 ms (middle, quiet TV, hidden test).

**Open, small (nobody works on it):**
- [ ] 33a. Time to the HDMI dots after a cold start: not measured on the screen.
- [ ] 33b. Recently opened growing out of Stillwater's plate.
- [ ] 33c. A run of the service over days.
- [ ] 33d. The fallback `aurorad.js` still closes a paused film.
- [ ] 33e. Frames of a turn measured hidden, not with the on-screen meter.
- [x] 33f. The owner's added task: layouter-2.0 went over the list behind the wheel twice: 9.2 HOLD with four changes, all in, then 9.6. Seen over a real episode on the TV.
- [x] 33g. BACK out of the player's settings (8d7dc12): coder-2.0 9.2 HOLD, 9.7 with its patch, which is in (choosing a profile no longer counts as leaving).
- [ ] 33h. Standby: the TV needs the owner's hand to turn on (Wake-on-LAN did not wake it in the test; rule 8).
- [ ] 33i. Never tried, because it takes the owner or their things: a headphone or gamepad connecting while Bluetooth's switch is off; a phone playing over AirPlay, Cast or Miracast; a firmware update of the TV (first run `node /media/developer/aurora/first-app.js off` on the TV); a really new installation.
- [ ] 33j. Known and small: until the service is up (about 33 s after power-on) the remote's Settings and ••• buttons open LG's own panels; the last row of round buttons in the default Quick Settings is cut and scrolls.

**Every unticked box below this line is history**: repeated from round to round, replaced by later work, or contained in 33a to 33j.

## Earlier: round of 2026-12-24, Scarlet 0.5.0 (superseded by the block above)

Stop state: Scarlet 0.5.0 and `scarletd` 3.0.0 are installed and running on the TV (since 09:47 UTC). Checks: native exit 0 on the C4; 379 JavaScript tests on the PC; 62 of 62 service unit tests on the TV.

- [x] 31a. Dots of the inputs on Home (0.4.4, ab4ccfe): Scarlet asks webOS (`scarlet/src/ports.rs`, `ports_state.rs`); answer 7 to 10 ms. Time to the dots after a cold start: not measured on the screen (open, 31m).
- [x] 31b. The service is `scarletd/` (Rust, 64-bit, 3.9 MB, TLS in Rust). Started by `tv/init.d/aurora` while Scarlet is Home; `aurorad.js` while Aurora is Home and as the fallback. Closes item 30j (the move from Node to Rust).
- [x] 31c. Stillwater and Icon inputs (`scarlet/src/still.rs`); the owner's Home is unchanged until chosen. Closes item 30i. Frames 5.0 to 5.6 ms middle, 9.7 ms longest. Seen on the real screen.
- [x] 31d. Debugger: 11 findings, all fixed (de33d69). coder-2.0 dots 9.7; scarletd second half 8.7 HOLD, then 9.6 with its patch (5d75ef2). layouter-2.0 both layouts 9.6.
- [x] 31e. Backups on the TV of what was there before: `/media/developer/aurora/backups/` (`settings-before-scarletd.json`, `state-before-scarletd.json`, `before-scarletd/`).
- [x] 31f. coder-2.0 on Stillwater's Input button (4e133ff): 9.7 with its change, which is in: the second press opens the picker when it has an input that Home does not show.
- [ ] 31g. Standby and wake: turning off from the service works (3 s) and one start from standby went right (Scarlet opened by itself). The second time Wake-on-LAN did not wake the TV (5 minutes of tries): do not turn it off again from the PC. Open: whether the first start came from Wake-on-LAN or from the remote.
- [x] 31h. Captions through `scarletd`: three titles, 1,060 to 1,909 lines each; a changed address is refused (404).
- [x] 31i. The page guard of `com.aurora.tvplayer`: Scarlet does open that player (`scarlet/player/host.js`) for titles that only play in their own window; the guard was tested live in 0.6.0. Its own (`com.aurora.scarlet.player`) ran 40 minutes in real use with `scarletd`.
- [x] 31j. A film paused in the PC player and left with Home was closed: the player gives its video back 0.3 s after another app is in front, so the service saw no film. `scarletd` now looks at the moment Home is pressed (`home.rs` `look_for_film`, `tidy_player`). On the TV: the player stays and the film is back, paused, on its spot; without a film the player still closes. The fallback `aurorad.js` still closes it.
- [x] 31k. Long run: `scarletd` ran 3.5 hours in real use on 2026-12-24 without a restart. A run over days is still to be seen.
- [ ] 31l. NOT tested: playback in the relay by a real player.
- [ ] 31m. Time to the dots after a cold start: not measured on the screen.
- [ ] 31n. Recently opened growing out of the Stillwater plate (it also opens over HDMI, where there is no plate).
- [ ] 31o. Cold start with 0.5.0: service answers 34 s after power-on; the visible time is not in this record.
- [ ] 26d. Real remote with the Bluetooth switch off, and after standby (from 0.3.7).
- [ ] 26e. A real headphone or gamepad while the switch is off (from 0.3.7).
- [ ] 26f. The 0.3.7 pages not yet seen on the TV's screen.
- [ ] 26g. Default drawer taller than the screen: last row of round buttons cut (older). The owner decides on the Wallpaper tile.
- [ ] 26i. Older open items: the remote ••• press in a normal session; Settings and ••• open LG's panels until the service is up (about 32 to 49 s; now the service answers at 34 s); AirPlay page asks for the name again after another page lies over it; a reopened panel shows old switch states briefly; Bluetooth connect and disconnect with the owner's headphones; a phone playing over AirPlay, Cast or Miracast; strong-wind and new-app banners; Privacy page reads (measure first); a TV firmware update (run `node /media/developer/aurora/first-app.js off` first); GitHub release workflow; the PC-focus idea (not built).
- [ ] 29i. The 0.4.2 square and edge looks on the TV's screen (drawn pictures only so far).
- [ ] 28f. Look at the new clock switches and the PC settings page with the remote (not done; YouTube was in front).
- [ ] 27o. Going into HDMI 3 passes "eco" for about 0.6 s.

## Earlier: round of 2026-12-24, Scarlet 0.4.3 (superseded by the block above; on Crimson and main as d890ff0)

Stop state: Scarlet 0.4.3 and service 2.9.3 are installed. Checks: native exit 0 on the C4; all JavaScript tests on the PC and on the TV's Node. layouter-2.0 9.6; coder-2.0 9.7.

- [x] 30a. Security: `/icon` on port 7777 served only real pictures (no links followed as root); LG's `chmod -R 777` under `/media/developer` taken back for the service's folder (`tv/private-files.js`, `init.d/aurora`); private files 600. Closes the 0.4.2 finding (confirm on the TV).
- [x] 30b. Damaged `settings.json`: `settings.json.bak` used; the damaged file kept as `settings-damaged.json`.
- [x] 30c. PC: search with "the"; two shows of one name; BACK out of a search to the first library; search and focus while the PC is off; focus kept when the libraries arrive; refresh does not repeat its error.
- [x] 30d. Dynamic Default out of Blue Crimson keeps its layouts; "Undo all changes made here" gives back the picture mode between two inputs; first TV settings of a new installation wait until Home is in front.
- [x] 30e. Speed: Home to TV, Anime or PC 14 to 32 % less per frame (TV 6.2 to 4.2 ms, Anime 7.0 to 5.1, PC out 7.2 to 5.1; hidden test on the C4). More pictures stay loaded (32 MB, 192). The 18 to 21 ms of 0.4.0 not seen again: closed (27q).
- [x] 30f. Looks (layouter-2.0): the picker over Quick Settings, drawer comes back softly, no name twice on a loading card, Midnight's empty-card colour, dot instead of an empty progress bar, "Discover" with its filter, larger second line on input pills, grey for an input that is off, loading dots in the page's colour, no title counts beside Anime's shelves.
- [x] 30g. Blend header mode: the owner's word, good (closed in 0.4.2).
- [x] 30h. `docs/scarlet-architecture.md`: table of what runs on the TV (Rust 32-bit GPU, Rust 64-bit images, Plyn native 32-bit, Node 32-bit service, Chromium 32-bit only for provider pages and episodes, Aurora fallback not running).
- [ ] 30i. Owner: layout "Stillwater" (layouter-2.0: inputs as icons under focus, apps on one glass plate at Home's bottom, about 17 % more wallpaper free), or first the small step "Icon inputs".
- [ ] 30j. Owner: move the service from Node to Rust (`scarletd`)?
- [ ] 30k. One look on the TV: does a film paused in the PC player and left with Home stay open (`aurorad.js` `tidyPcPlayer`)?
- [ ] 30l. Coder-2.0's final score for 0.4.3 (filled in by the owner's session).
- [ ] 29i. The 0.4.2 square and edge looks on the TV's screen (drawn pictures only so far).
- [ ] 27m. Cold start with 0.4.0 to 0.4.3 not measured.
- [ ] 27n. A really new installation (Dynamic Default) not tried.
- [ ] 27o. Going into HDMI 3 passes "eco" for about 0.6 s.
- [ ] 28f. Look at the new clock switches and the PC settings page with the remote (not done; YouTube was in front).
- [ ] 26d. Real remote with the Bluetooth switch off, and after standby (from 0.3.7).
- [ ] 26e. A real headphone or gamepad while the switch is off (from 0.3.7).
- [ ] 26f. The 0.3.7 pages not yet seen on the TV's screen.
- [ ] 26g. Default drawer taller than the screen: last row of round buttons cut (older). The owner decides on the Wallpaper tile.
- [ ] 26i. Older open items: the remote ••• press in a normal session; Settings and ••• open LG's panels until the service is up (about 32 to 49 s); AirPlay page asks for the name again after another page lies over it; a reopened panel shows old switch states briefly; Bluetooth connect and disconnect with the owner's headphones; a phone playing over AirPlay, Cast or Miracast; strong-wind and new-app banners; Privacy page reads (measure first); a TV firmware update (run `node /media/developer/aurora/first-app.js off` first); GitHub release workflow; the PC-focus idea (not built).

## Earlier: round of 2026-12-24, Scarlet 0.4.2 (superseded by the block above; on Crimson and main as d890ff0)

Stop state: Scarlet 0.4.2 and service 2.9.2 are installed. Checks: native exit 0 on the C4; 370 JavaScript tests on the PC. layouter-2.0 9.6; coder-2.0 9.7.

- [x] 29a. Smoother round edges everywhere; Quick Settings soft edge up to 1.8 px on curves, 1 px on straight sides; one border colour and thickness (`scarlet/src/ui.frag` `edge()`, `within()`).
- [x] 29b. Square corners really square: input picker, Manage inputs, Quick Settings (`layouts.quick` "square"; `gl.rs` `square`, `render.rs` `squared()`).
- [x] 29c. Dynamic Default for new installations: clock and button in one; Anime's header on glass.
- [x] 29d. A card cut off at the end of Home's dock no longer runs over the dock's border.
- [x] 29e. Blend header mode looked at on the TV by the owner: good. Closed.
- [x] 29f. RULES.md rule 9 updated: `node --check` on the PC and on the TV's Node.
- [ ] 29g. Owner's list, in order: (1) rules check with a report of what is Rust, native on the GPU, 64-bit, 32-bit and Chromium, and the rules in RULES.md; (2) a suggestion for a new layout (layouter); (3) a last check by debugger, coder-2.0 and layouter-2.0 on everything; (4) raise the scores towards 10; (5) records, upload and deploy.
- [ ] 29h. Security finding: service files on the TV, among them `plex.json` (the Plex sign-in), are readable and writable by every app on the TV. Fix with the owner's OK.
- [ ] 29i. The new square and edge looks on the TV's screen (drawn pictures only so far).
- [ ] 27m. Cold start with 0.4.0 to 0.4.2 not measured.
- [ ] 27n. A really new installation (Dynamic Default) not tried.
- [ ] 27o. Going into HDMI 3 passes "eco" for about 0.6 s.
- [ ] 27q. TV and Anime frames 18 to 21 ms in the hidden test; not on the screen.
- [ ] 28f. Look at the new clock switches and the PC settings page with the remote (not done; YouTube was in front).
- [ ] 26d. Real remote with the Bluetooth switch off, and after standby (from 0.3.7).
- [ ] 26e. A real headphone or gamepad while the switch is off (from 0.3.7).
- [ ] 26f. The 0.3.7 pages not yet seen on the TV's screen.
- [ ] 26g. Default drawer taller than the screen: last row of round buttons cut (older). The owner decides on the Wallpaper tile.
- [ ] 26i. Older open items: the remote ••• press in a normal session; Settings and ••• open LG's panels until the service is up (about 32 to 49 s); AirPlay page asks for the name again after another page lies over it; a reopened panel shows old switch states briefly; Bluetooth connect and disconnect with the owner's headphones; a phone playing over AirPlay, Cast or Miracast; strong-wind and new-app banners; Privacy page reads (measure first); a TV firmware update (run `node /media/developer/aurora/first-app.js off` first); GitHub release workflow; the PC-focus idea (not built).

## Earlier: round of 2026-12-24, Scarlet 0.4.1 (superseded by the block above; on Crimson and main as e133cf9)

Stop state: Scarlet 0.4.1 and service 2.9.1 are installed. Checks: native exit 0 on the C4; 369 JavaScript tests on the PC; 48 test files on the TV's Node.

- [x] 28a. Clock in Quick Settings: switches for time, date, temperature and the alternate clock (`ccTime`, `ccDate`, `ccTemp`, `ccClockZone`); all off shows the panel's name. Home's large clock stays while Quick Settings is open if the time is off there. "Date with the large clock" (`clockDate`). Layouter 9.6. Not looked at on the TV with the remote.
- [x] 28b. The Quick Settings clock follows its switch at once, also over an app or input (before: up to a minute).
- [x] 28c. PC tab settings: "All layouts" and "All themes" removed; Layout, Theme and Header mode on the first page with their names; dimmed with the reason while the PC tab opens the player app; choice lists titled "PC layout", "PC theme" and so on. Not looked at on the TV (YouTube was in front).
- [x] 28d. Labels: "Clock and button in one"; "Weather on Home"; dimmed rows in side panels have dimmed words.
- [x] 28e. Checks: coder-2.0 9.4 (its patch and one further fix are in); native exit 0 on the C4.
- [ ] 28f. Look at the new clock switches and the PC settings page with the remote (not done; YouTube was in front).
- [ ] 26d. Real remote with the Bluetooth switch off, and after standby (from 0.3.7).
- [ ] 26e. A real headphone or gamepad while the switch is off (from 0.3.7).
- [ ] 26f. The 0.3.7 pages not yet seen on the TV's screen.
- [ ] 26g. Default drawer taller than the screen: last row of round buttons cut (older). The owner decides on the Wallpaper tile.
- [ ] 27m. Cold start with 0.4.0 and 0.4.1 not measured.
- [ ] 27n. A really new installation (Dynamic Default) not tried.
- [ ] 27o. Going into HDMI 3 passes "eco" for about 0.6 s.
- [ ] 27p. Header mode Blend over the owner's own photographs, and moving between a glass page and a Blend page: not looked at on the TV.
- [ ] 27q. TV and Anime frames 18 to 21 ms in the hidden test; not on the screen.
- [ ] 26i. Older open items: the remote ••• press in a normal session; Settings and ••• open LG's panels until the service is up (about 32 to 49 s); AirPlay page asks for the name again after another page lies over it; a reopened panel shows old switch states briefly; Bluetooth connect and disconnect with the owner's headphones; a phone playing over AirPlay, Cast or Miracast; strong-wind and new-app banners; Privacy page reads (measure first); a TV firmware update (run `node /media/developer/aurora/first-app.js off` first); GitHub release workflow; the PC-focus idea (not built).

## Earlier: round of 2026-12-23, Scarlet 0.4.0 (superseded by the block above; on Crimson and main as 5c5477d)

Stop state: Scarlet 0.4.0 and service 2.9.0 are installed on the TV. Checks: native exit 0 on the C4; 368 JavaScript tests on the PC; 48 test files on the TV's Node (before the last Rust-only header fixes).

- [x] 27a. Dynamic header (`scarlet/src/bar.rs`), on by default; off = as before. Layouter-2.0 9.6 on the header mode.
- [x] 27b. Header mode Glass header or Blend, per page (`headerModes`). Anime Blend until chosen; others Glass header. Coder-2.0 9.4, then 9.6 with its patch.
- [x] 27c. Clock merged with the Quick Settings button, either side (left or right).
- [x] 27d. PC page: own settings, search in all libraries, refresh asks the PC again, libraries in the header; the player's settings screen no longer appears.
- [x] 27e. PC player Plyn 0.11.0 as `com.aurora.pcplayer` (commit 5d479ce); player closed before a new film; Scarlet in front 0.16 s and 0.23 s after the player closes (1.5 s black before).
- [x] 27f. HDMI 3 to Home no longer flashes (`tv/steady-picture.js`).
- [x] 27g. Dynamic Default look for new installations, TV settings included (`tv/dynamic-default.json`, `tv/first-look.js`).
- [x] 27h. Hidden apps: icon beside the Quick Settings icon in Apps; ReAnime and ReWatched in no list.
- [x] 27i. Wallpapers: duplicates removed and prevented; names cleaned and in English (101 to 82; 17 of 17 favourites kept). Coder-2.0 9.6.
- [x] 27j. Plyn app (`com.beb.plxnative`) removed from the TV on the owner's request; backup in `/media/developer/aurora/backups/`. `plexPlayer` is "auto".
- [x] 27k. Plyn source: afb4b47 is Plyn's own commit for 0.11.0, 5d479ce is our commit with the patch and the build.
- [ ] 27l. Owner's answer: may git-pusher push main when asked? Its file says Crimson only.
- [ ] 27m. Cold start with 0.4.0 not measured.
- [ ] 27n. A really new installation (Dynamic Default) not tried.
- [ ] 27o. Going INTO HDMI 3 passes "eco" for about 0.6 s.
- [ ] 27p. Header mode Blend over the owner's own photographs, and moving between a glass page and a Blend page: not looked at on the TV.
- [ ] 27q. TV and Anime frames 18 to 21 ms in the hidden test; not on the screen.
- [ ] 26d. Real remote with the Bluetooth switch off, and after standby (from 0.3.7).
- [ ] 26e. A real headphone or gamepad while the switch is off (from 0.3.7).
- [ ] 26f. The 0.3.7 pages not yet seen on the TV's screen.
- [ ] 26g. Default drawer taller than the screen: last row of round buttons cut (older). The owner decides on the Wallpaper tile.
- [ ] 26i. Older open items: the remote ••• press in a normal session; Settings and ••• open LG's panels until the service is up (about 32 to 49 s); AirPlay page asks for the name again after another page lies over it; a reopened panel shows old switch states briefly; Bluetooth connect and disconnect with the owner's headphones; a phone playing over AirPlay, Cast or Miracast; strong-wind and new-app banners; Privacy page reads (measure first); a TV firmware update (run `node /media/developer/aurora/first-app.js off` first); GitHub release workflow; the PC-focus idea (not built).

## Earlier: round of 2026-12-23, Scarlet 0.3.7 (superseded by the block above; main follows Crimson with 0.3.7)

Stop state: Scarlet 0.3.7 is on the TV. 78 of 78 files match the kit; the five service pages answer 200. Tests: 352 of 352 JavaScript on the PC; 44 of 44 files on the TV's Node; native checks exit 0.

- [x] 26a. TV page tabs at the left edge, search/refresh/settings at the right; list name not repeated beside the tabs (`catalog.rs` `Theme.left`, `beside_tabs()`; `crimson_pages.rs` `heading()`). Anime unchanged. Reviewed: layouter 9.6. Seen only in hidden pictures.
- [x] 26b. Bluetooth switch `btOpen` (Bluetooth page, across from the title). Off: no search, TV not found, new connections refused (409), self-connecting headphones or gamepads disconnected again; connected devices stay; power untouched; Magic Remote and nameless inputs never disconnected; counts only in Home (`tv/bluetooth.js`, `tv/aurorad.js` `btOpen()`). Tested on the TV with the switch off: hidden, search refused, remote still paired; hidden again within 2.5 s when made visible from outside; on again: visible. Layouter 9.6.
- [x] 26c. Wallpaper icon next to the power button in Quick Settings, all three designs: OK holds (blue, white ring); ◀ ▶ or wheel change; OK without a change opens the gallery; OK after a change keeps it; Back lets go; over an input the name is said. Second city moved under the clock; corner buttons 48 px there (`drawer.rs`, `quick.rs`, `crimson.rs`, `check_wall_icon`). The owner first asked for it next to the clock, then changed it. Coder 9.7; layouter 9.5. Seen only in hidden pictures.
- [ ] 26d. Bluetooth switch off: keys of the real remote not confirmed; also after standby and waking with it (nobody pressed a key during the 90 s test).
- [ ] 26e. A real headphone or gamepad connecting while off not confirmed (in the simulation one that never gives up stays connected most of the time).
- [ ] 26f. The 0.3.7 pages (tabs, Bluetooth page, wallpaper icon) not seen on the TV's screen; only hidden pictures.
- [ ] 26g. Default drawer taller than the screen: the last row of round buttons is cut (it scrolls); older than 0.3.7. Layouter suggests taking the Wallpaper tile out of the default; the owner decides.
- [ ] 26h. If the remote fails with the switch off: `btOpen` true in the service's `settings.json` over SSH, or POST `{"btOpen":true}` to `/settings`.
- [ ] 26i. Older open items: the real ••• press in a normal session; the Settings and ••• buttons open LG's panels until the service is up (about 32 to 49 s); AirPlay page stops asking for the name after another page lies over it; a reopened panel shows old switch states briefly; Bluetooth connect and disconnect with the owner's headphones; a phone playing over AirPlay, Cast or Miracast; strong-wind and new-app banners; Privacy page reads (measure first); TV firmware update (run `node /media/developer/aurora/first-app.js off` first); GitHub release workflow; the PC-focus idea (not built).

## Earlier: round of 2026-12-23, Scarlet 0.3.6 (superseded by the block above; main at 3768ca8 is 0.3.6, not 070dc15)

Stop state: Scarlet 0.3.6 is on the TV, restarted about 17:56 local. Visible 10.89 s after power-on. Tests: 345 of 345 JavaScript on the PC; 331 passed, 0 failed on the TV's Node; native checks exit 0.

- [x] 25a. 0.3.6 ••• page reads 0.3 s after it stands (read_later): acknowledged in 6 to 17 ms (was 570 ms) (`tv/aurorad.js`, `scarlet/src/tv_settings.rs`).
- [x] 25b. Switches pressed in quick succession drawn at once and wait their turn (`next_features`).
- [x] 25c. AirPlay and Chromecast pages ask again every 3 s until the name is there.
- [x] 25d. Miracast page no longer offers LG's Screen Share app; it says who is connected or that it waits.
- [x] 25e. YouTube small thumbnails: rows corrected by their real position, at most 40 times (`tv/youtube-page.js`).
- [x] 25f. Reviews: coder-2.0 0.3.6 9.6, 9.4, 9.5 PASS (last nit in). Layouter has not scored 0.3.6's Miracast row.
- [x] 25g. Cold start with 0.3.6 measured once: launch 10.21 s, process 10.32 s, visible 10.89 s after power-on (0.3.4: 10.26 s; 0.3.2: 10.51 s). Service answers at about 32 s; AirPlay and Chromecast receivers ended within about 2 s after it.
- [x] 25h. Screen tests done (see HANDOFF.md "Seen on the real screen"): Home, PC, TV, Anime, streaming list, YouTube sizes, four tiles, AirPlay/Chromecast/Miracast/Devices on and off, ••• over HDMI and screensaver, question before LG's settings, Wi-Fi off and on, Bluetooth list and search, themes, weather banner, episode player, 26 settings changed and put back.
- [x] 25i. Eco: three presses at once right after a start alternate.
- [x] 25j. A real press of ••• on the remote: the owner at 17:59 local with 0.3.6; the page stood after 27 ms.
- [ ] 25k. Until the service is up (about 32 to 49 s), the remote's Settings and ••• buttons still open LG's own panels (the button hook starts with it).
- [ ] 25l. Small: the AirPlay page stops asking for the name after another page lies over it; a panel reopened while switches wait shows old states for a moment.
- [ ] 25m. Bluetooth connect and disconnect: not tried (it would take the owner's headphones from their phone).
- [ ] 25n. A phone really playing over AirPlay, Cast or Miracast: not tried.
- [ ] 25o. Strong-wind and new-app banners: not seen. Plex linking by a code: already linked, not re-tried.
- [ ] 25p. Privacy page reads at each entry (about 7 processes): measure with the frame meter, then cap if needed.
- [ ] 25q. TV firmware update not tried. Before one: `node /media/developer/aurora/first-app.js off` on the TV.
- [ ] 25r. GitHub release workflow cannot finish (it does not build Scarlet's kit). Releases from the PC only.
- [ ] 25s. Idea, not built: while starting, PC's focus could begin on "Open PC player".

## Earlier: round of 2026-12-23, Scarlet 0.3.5 (superseded by the block above; commit 0fc8df6)

- [x] 24a. AirPlay, Chromecast, Miracast, Devices: off is off, tiles, pages, switches.
- [x] 24b. ••• button opens Scarlet's TV settings; question before LG's own, with a switch.
- [x] 21c. Eco presses run one after another.
- [x] 24c. The screen tests still open, listed in HANDOFF.md.
- [x] 24d. The ••• page appears after 0.6 to 0.9 s: make it as quick as Quick Settings.
- [x] 24e. README, ARCHITECTURE and the round's record for 0.3.5 (doco).

## Earlier: round of 2026-12-23, Scarlet 0.3.4 (superseded by the blocks above; 0.3.3 and 0.3.4 committed as 100c3e2)

Stop state: Scarlet 0.3.4 is on the TV, restarted about 15:46 local (0.3.3 from about 15:25). HDMI 3 was in front and stayed. Cold start with 0.3.4, measured once: visible 10.26 s after power-on (0.3.2: 10.51 s). Where to continue is in [HANDOFF.md](HANDOFF.md); the facts are in [the round's record](docs/verification/round-2026-12-23.md).

- [x] 23a. "Still starting" state (0.3.4): until the service answers, TV, Anime and their lists say "The TV is still starting…" with the spinner instead of "No titles available" with Try again, and are asked for when it answers. PC says "The TV is still starting. Your libraries appear in a moment." A change that cannot be made says "The TV is still starting. Try again in a moment" (profile, weather place, sleep timer, dock, picture, wallpaper rotation, Wi-Fi, TV settings). News and Community wait and are read again (closes 22j). Same message shown twice does not fade in twice; focus stays on a tab the viewer moved to; messages at y 126 under Blue Crimson's and Tempest's header. Files: `scarlet/src/shell.rs`, `model.rs`, `render.rs`, `pc.rs`, `typing.rs`, `system.rs`, `tv_settings.rs`. Picture mode `SCARLET_EARLY=1` in `scarlet/src/shots.rs`; 20 pictures drawn hidden on the TV. Not seen on the real screen.
- [x] 23b. Reviews: coder-2.0 9.4, then 9.6 PASS for the whole change. layouter-2.0: starting texts 8.9, 9.3, 9.6 PASS; Caps key 9.6 PASS (closes 22f); Recents clock fade 9.6 PASS (from the code only; closes 22f). Old re-score task closed.
- [x] 23c. Checks: 336 of 336 JavaScript tests on the PC; on the TV's Node 322 passed, 0 failed (0.3.4 changed no JavaScript). Native checks exit 0 on the TV with the final code (`check_early` extended).
- [x] 23d. 0.3.3 and 0.3.4 committed and pushed to Crimson as 100c3e2. main untouched unless the owner says so.
- [x] 23e. Restart onto 0.3.4 about 15:46 local (owner: "Restart it"); one measurement: launch 9.68 s, process 9.79 s, visible 10.26 s after power-on (0.3.2: 10.51 s). HDMI 3 launched 17.09 s, visible 17.64 s, about 30 s before the service answered (47 to 49 s); it stayed in front. webOS system message 22.97 to 27.02 s, answered with the remote.
- [x] 23f. Starting texts and the 0.3.3 and 0.3.4 fixes on the real screen (none seen).
- [ ] 23g. Idea, not built: while starting, the PC page's focus could begin on "Open PC player".
- [ ] 22g. Privacy page reads at each entry (about 7 processes): measure with the frame meter, then maybe at most every 5 s.
- [x] 21c. Eco: three presses at once right after a start alternate (closed 25i).
- [ ] 21g. TV firmware update not tried; firmware updates: run `node /media/developer/aurora/first-app.js off` first (warning in README and ARCHITECTURE). If the update removes root, LG's start file copy `/var/luna/preferences/bootd.json` stays and nothing refreshes it.
- [ ] 22h. GitHub release workflow cannot finish: it does not build Scarlet's kit (`.github/workflows/release.yml`, `native/package-release.cjs`). Releases from the PC only for now.
- [ ] 22k, 22l, 22m. Small open items: a hosted next episode left within 10 s without BACK keeps the previous one in the list; an order saved under Launcher > Power by the old bug stays until moved; after an unreported suspend, up to 30 s "asleep".
- [ ] 21b. File the reports kept on the TV once GitHub CLI is on the PC.
- [x] On-screen checks from the list under Open (seen 2026-12-23 in the 0.3.6 session; see HANDOFF) (Wi-Fi switch, PC heading and Plex linking, banners, "Loading…" in Blue Crimson, last review fixes, every 0.3.3 and 0.3.4 fix).

## Earlier: round of 2026-12-23, Scarlet 0.3.3 (superseded by the block above; 0.3.3 was on the TV from about 15:25 local; committed together with 0.3.4)

Stop state: Scarlet 0.3.3 is on the TV since about 15:25 local, installed with HDMI 3 in front (it stayed). 78 installed files match the kit. No cold start measured with 0.3.3. Where to continue is in [HANDOFF.md](HANDOFF.md); the facts are in [the round's record](docs/verification/round-2026-12-23.md).

- [x] 22a. Full debugger sweep over 27456f7..070dc15 (it had only covered 27456f7, before 0.3.0). Service and web player 13 findings, Rust 12. Two coder-2.0 runs fixed 11 and 12, plus one more RULES 4 fault found on the way and the review findings. 336 of 336 JavaScript tests on the PC; 322 on the TV's Node, 0 failed, 44 files (all but `install.test`); native checks exit 0 on the TV.
- [x] 22b. Fixed in the service and web player: hosted titles missing from Continue watching or saved with the previous episode's position; hosted position lost on Home, Input or power-off; "Home goes back to where you were" applied to wake and Close all (`launchHome(pressed)`); an earlier episode brought back the later one (`nowShown`); Home over an input opened right after a suspend webOS did not report; Wi-Fi repair gave up when switching on failed (`state.wifiRejoin`, retries 30 s doubling to 10 min; `wifiState.answered`); BACK during a slow start could still open the player; empty player with keepPlaces off; media-active closed the fireworks; the player counted as no video for the panel glass; `home-launcher.ps1` says when a newer Scarlet waits (`note`); the web player closing itself could bring Scarlet over an input (`leaving:true`, leftFor); sleep timer ends with a confirmed power-off; a Bluetooth TV that does not answer no longer counts as disconnected. Not seen on the screen.
- [x] 22c. Fixed in Scarlet: "Change every" and "Wallpaper category" closed the whole settings; Restore default look kept part themes and layouts and changed the wallpaper (`snapshot:false`); a list left while loading came back empty, and a late answer could land in the other catalog's list; pointer on another settings category left the old sub page or reordered categories during a row move; TV settings > Power row order was saved under Launcher's; sleep timer's "Turn off the TV now" skipped closing apps; pages opened before the service showed raw errors, and My list and Continue watching stayed missing; Privacy page showed old values; Blue Crimson to Tempest with the drawer open; `icons.cjs --check`; app list read at each Recently opened; hidden Scarlet could spin; number keys on settings sub pages. Not seen on the screen.
- [x] 22d. Reviews: coder-2.0 9.3 (two more RULES 4 paths, Bluetooth), then 9.6 PASS; `tv/bluetooth.js` 9.6 PASS; `first-app.js` 9.7 PASS (closes the old re-score item for sound routing).
- [x] 22e. Real use: a second real Wi-Fi dropout after the wake at 12:57:53 UTC, repaired by the TV itself (12:58:17 to 12:58:27 UTC).
- [x] 22f. layouter-2.0 Caps key and Recents clock fade: 9.6 PASS each (closed in 23b).
- [ ] 22g. Privacy page reads at each entry (about 7 processes): measure with the frame meter, then maybe at most every 5 s.
- [ ] 22h. GitHub release workflow cannot finish: it does not build Scarlet's kit (`.github/workflows/release.yml`, `native/package-release.cjs`). Releases from the PC only for now.
- [ ] 22i. Firmware updates: if an update removes root, LG's start file copy `/var/luna/preferences/bootd.json` stays and nothing refreshes it. Run `node /media/developer/aurora/first-app.js off` before installing a firmware update. Warning is in README and ARCHITECTURE.
- [x] 22j. News and Community opened before the service said "Could not load"; fixed in 0.3.4 (23a).
- [ ] 22k. A hosted next episode left within its first 10 s without BACK keeps the previous one in the list.
- [ ] 22l. An order saved under Launcher > Power by the old bug stays until moved.
- [ ] 22m. Small: after an unreported suspend, one unanswered power question means up to 30 s "asleep".
- [ ] 22n. Restart onto 0.3.3 not done; cold start not measured with it. Ask the owner first.
- [x] 21c. Eco: three presses at once right after a start alternate (closed 25i).
- [ ] 21f. Home's picture in the 0.3.2 start not seen; Aurora pages chosen before the service is up not tried in a real start.
- [ ] 21g. TV firmware update not tried: from the code, the first start then uses the old copy of LG's start file until the service refreshes it about 2 minutes later.
- [ ] 21b. File the reports kept on the TV once GitHub CLI is on the PC.
- [x] On-screen checks from the list under Open (seen 2026-12-23 in the 0.3.6 session; see HANDOFF) (Wi-Fi switch, PC heading and Plex linking, banners, "Loading…" in Blue Crimson, last review fixes, every 0.3.3 fix).

## Earlier: round of 2026-12-23, Scarlet 0.3.2 (superseded by the block above; main was fast-forwarded to 070dc15 by git-pusher on the owner's word)

Stop state: Scarlet 0.3.2 is on the TV since about 12:46 local. Scarlet is Home and the first app webOS opens at a cold start (owner's requests: cold start under 15 s; Scarlet first to load; both done). Restarted about 13:58 local with the owner's word: Scarlet visible 10.51 s after power-on (0.3.1 as Home only: 36.36 s; 0.3.0: 41.07 s). Where to continue is in [HANDOFF.md](HANDOFF.md); the facts are in [the round's record](docs/verification/round-2026-12-23.md).

- [x] 21d. Scarlet is the first app at a cold start (owner, 2026-12-23: "make scarlet the first app to load"). `tv/first-app.js` (new, with `test/first-app.test.js`) sets LG's start input to Scarlet; `off` undoes it. `scarlet/appinfo.json` `lockable: false`, `checkUpdateOnLaunch: false`. Opens TV apps and HDMI inputs before the service answers (`scarlet/src/ums.rs` `open_app`, `service.rs` lane `@launch`, `shell.rs` `send()`). Measured once: visible 10.51 s after power-on (0.3.1 as first app: 14.83 s). 315 of 315 JavaScript tests on the PC.
- [x] 21e. Undo of the first-app setting tried on the TV: `node /media/developer/aurora/first-app.js off` set the start input back to `off` and removed the start file. Switched on again afterwards, start file the same as before.
- [ ] 21f. Home's picture in the 0.3.2 start not seen (HDMI 3 was in front by the time SSH answered); Aurora pages chosen before the service is up not tried in a real start.
- [ ] 21g. TV firmware update not tried: from the code, the first start then uses the old copy of LG's start file until the service refreshes it about 2 minutes later.

Done in 0.3.1:
- [x] A. Cold start shortened: fonts read a part at a time (`scarlet/src/faces.rs`); compiled shaders kept in `shaders.bin` (`scarlet/src/gl.rs`); Home kept and shown until the service answers (`scarlet/src/first.rs`). Baseline 0.3.0 (restart at 11:10): Scarlet visible 41.07 s after power-on. Relaunch to visible: 0.3.0 1546 to 1945 ms; 0.3.1 245 and 256 ms warm, 405 and 430 ms with empty caches. Measured after the restart at 12:18:37: visible 36.36 s after power-on (1.10 s of its own).
- [x] B. Highlighted HDMI button text on Home was blurry: enlarged text is drawn at its final size (`scarlet/src/gl.rs`, `text()`). Seen on the screen.
- [x] C. Blue Crimson list pages: TV eight across with the title under focus; Anime seven across with covers that open (`scarlet/src/crimson_pages.rs`). Seen on the screen: TV and Movies, Anime and Discover. "Loading…" and a streaming service's list not seen.
- [x] D. Scarlet is Home on the TV (`tools/home-launcher.ps1 -To scarlet`). Seen on the screen.
- [x] E. Quick Settings: add by long press (hold menu and the add list) (`scarlet/src/drawer.rs`). Seen on the screen.
- [x] F. Wi-Fi panel has Aurora's switch (`scarlet/src/system.rs`). Panel seen; the switch itself not pressed (it is the only connection).
- [x] G. Parity with Aurora, every past request and the fixes they ask for: [docs/parity-2026-12-23.md](docs/parity-2026-12-23.md).
- [x] H. PC page says why it is empty and links Plex by a code (`scarlet/src/pc.rs`). Message seen on the screen; heading and linking with a real code not seen.
- [x] I. New files `scarlet/src/banners.rs`, `faces.rs`, `first.rs`. Banners not seen on the screen.
- [x] J. Reviews: layouter-2.0 8.3, 9.3, 9.6 PASS; coder-2.0 8.3, 9.3, 9.0, 9.6 PASS.
- [x] K. Checks: 304 of 304 JavaScript tests on the PC; native checks exit 0 on the TV. Frame meter on the screen, before the last review fixes: Home with drawer 59.95 fps, TV 59.94, Anime 59.95, at most one late frame per 30 s.
- [x] L. Deployed about 12:16 local; installed files compared with the checkout (78 the same). The reports kept on the TV were not filed: GitHub CLI not found on the PC.
- [x] M. Wi-Fi repair of 2.8.0 (task 4 below) fixed a real dropout after the wake at 09:09:47 UTC; the TV answers again 11 s later. Seen on the TV.

Open:
- [x] 21a. Restart with 0.3.1 done (owner: "Restart it"): power-on 12:18:37 local; Scarlet launched 35.26 s, visible 36.36 s (1.10 s of its own; 0.3.0 took 2.84 s); aurorad listening about 41 s. Before, with 0.3.0: visible 41.07 s. One measurement each; about 3 s of the gain is webOS starting Scarlet earlier, which varies. Second start (12:20:34): visible 39.30 s, 1.07 s of its own.
- [ ] 21c. Eco button right after a start: the first press takes about 5 s, and quick presses in that time read the same picture mode instead of alternating (`/cmd/eco`, `tv/aurorad.js`). Run them one after another.
- [ ] 21b. File the reports kept on the TV once GitHub CLI is on the PC.
- [ ] Wi-Fi switch pressed on the screen (`scarlet/src/system.rs`).
- [ ] PC heading and Plex linking with a real code; PC page with the real Plex server (`scarlet/src/pc.rs`).
- [ ] Banners on the screen (`scarlet/src/banners.rs`).
- [ ] "Loading…" and a streaming service's list in Blue Crimson (`scarlet/src/crimson_pages.rs`).
- [ ] Last review fixes on the screen.
- [ ] Idea from coder-2.0: read single characters instead of groups of 16 in `scarlet/src/faces.rs`. First measure 50 different syllables on the C4.
- [ ] Not tried on the screen: sound, HDMI-signal and voice TV settings (ask first); Bluetooth disconnect (`tv/bluetooth.js`); hosted episode player; Tempest and other themes.

## Earlier: round of 2026-12-23, Scarlet 0.3.0 (superseded by the block above)

Stop state: the owner's 23 tasks of this round are built, reviewed (both gates 9.6), checked and deployed (2026-12-23 07:10; Aurora stayed Home). Tasks 1 to 20, 22 and 23 are not seen on the screen yet. Task 21 (cold start) is put aside until the owner gives full control of the TV. Closed by this round: Blue Crimson parts B1 to B10 (now layouts and themes per part, first designs Tempest), the setting `crimson`, the native previews (`scarletTvGrid`, `scarletAnimeGrid`) and the Fast panels setting (`nativePanels`). The deploy result is added at the end of the round. Details in [HANDOFF.md](HANDOFF.md) and [the round's facts](docs/verification/round-2026-12-23.md).

- [x] 1. Debugger agent (`.claude/agents/debugger.md`) went over the Rust code and the service. Findings only; the main session confirmed them and coder-2.0 fixed them (install goes on past a skipped package; reports carry no Wi-Fi name, Plex server name, IPv6 address or plex.direct host; power state asked every 30 s; the old SSH self-check is gone; more in HANDOFF). Not seen on the screen yet.
- [x] 2. Aurora and Scarlet are separate. Home is chosen on the PC with `tools/home-launcher.ps1 -To scarlet|aurora` (POST `/scarlet/home`, `tv/aurorad.js`). Safety nets: Aurora opens when Scarlet does not start; the web overlay answers when the native panel fails twice. Not seen on the screen yet.
- [x] 3. Aurora parts left Scarlet: catalogs and title pages are always native; hosted episodes play in Scarlet's own web player (`scarlet/player/`); `settings.json` and `drawer.json` are Scarlet's own (`scarlet/assets/`). Removed: `aurora-ui.json`, `verify-ui.cjs`, the settings `scarletTvGrid`, `scarletAnimeGrid`, `nativePanels`, `crimson`, the TMDB row and "Check for updates" (the last still has a row in `app/settings-ui.js`, to confirm). Not seen on the screen yet.
- [x] 4. SSH dropout, root cause: the TV's Wi-Fi link stays up and the router answers, but nothing passes to the router's wired side until the TV joins Wi-Fi again. Fix: `lanPresence` in `tv/ssh.js` (ARP to the computers that used SSH; if none answers but the router does, the TV rejoins Wi-Fi; rest 2 min, 30 min after three tries; while something plays at most one short try of 0.3 s, and Wi-Fi is never switched off and on then). `tv/plex-route.js`: the static route to the Plex computer goes while that computer answers directly. Tested live on the TV: the SSH session survived the rejoin. A real dropout after the wake at 09:09:47 UTC is fixed: the TV answers again 11 s later.
- [x] 5. Pointer: the Magic Remote sends absolute coordinates (EV_ABS); a move of 24 units or more now counts as activity (`pointerMoved`, `tv/aurorad.js`). Not seen on the screen yet.
- [x] 6. YouTube: the service listens to media events (`com.webos.media`, getForegroundAppInfo subscription); when a preview ends, the countdown starts from zero (`noteMedia`, `tv/aurorad.js`). Not seen on the screen yet.
- [x] 7. Recently opened: PC, TV and Anime are not listed; a switch for each under Launcher settings > Recently opened (`recentMenus`, `tv/scarlet.js`; names `menu:plex`, `menu:tv`, `menu:anime`). Not seen on the screen yet.
- [x] 8. PC, TV and Anime keep their place (`keepPlaces`, default on): page, row, scroll and title page wait (`scarlet/src/places.rs`); a hosted episode waits paused in the web player. Not seen on the screen yet.
- [x] 9. Home returns to where you were (`homeReturns`, default off): from another app or input, Home goes back to the submenu that was left; pressed again, it is Home (`tv/aurorad.js`, `tv/scarlet.js`). Not seen on the screen yet.
- [x] 10. Quick Settings, the input picker and Recently opened never leave the page, submenu or settings page under them. Checked for 7 pages x 3 layouts x every way to close them (`scarlet/src/navigation_check.rs`). Not seen on the screen yet.
- [x] 11. Blue Crimson has new designs for Home, Quick Settings, Recently opened and Inputs (`scarlet/src/crimson.rs`, `scarlet/src/crimson_pages.rs`, `docs/design-blue-crimson.md`). The first is the layout Tempest (`scarlet/src/tempest.rs`, `docs/design-tempest.md`). Not seen on the screen yet.
- [x] 12. Launcher settings: 13 categories in a new order; TV settings 12; at most 9 rows a page; pages inside pages; hold OK on a category or setting to move it (`settingsRows`, `scarlet/src/settings.rs`, `scarlet/assets/settings.json`). Not seen on the screen yet.
- [x] 13. Every part of Blue Crimson is its own option: `layouts.<part>` and `themes.<part>` for home, quick, picker, recents, tv, anime, pc and settings; Blue Crimson is a theme in the list (`scarlet/src/settings.rs`, `tv/scarlet.js`). Not seen on the screen yet.
- [x] 14. A theme for each part (Launcher settings > Themes): Same as overall, Scarlet, Liquid Glass, Midnight, Blue Crimson. Not seen on the screen yet.
- [x] 15. "Alternate clock" instead of the second clock; the quick button shows only its icon, without clock and temperature (`scarlet/src/clock.rs`). Not seen on the screen yet.
- [x] 16. Clock & weather > Weather beside the clock: off, temperature, icon and temperature (`clockWeather`, `scarlet/src/clock.rs`). Not seen on the screen yet.
- [x] 17. The jump when entering TV or Anime is gone: it opened Aurora's page first; now it is one native page. Not seen on the screen yet.
- [x] 18. Anime's settings wheel asks again every 0.7 s while it is open and empty (it used to read once and give up). In Scarlet's player the service answered only while Aurora was in front; fixed (`catalogInFront`, `tv/aurorad.js`). Not seen on the screen yet.
- [x] 19. Settings used in Aurora carried over at the first start (`migrate`, `tv/scarlet.js`) and once by hand after the deploy (TV catalogue preferences, the wheel's order, Midnight for TV and Anime). Not seen on the screen yet.
- [x] 20. HDMI 4 ready everywhere and hidden. HDMI inputs > HDMI 1 to 4: show on Home, show in the picker, name and icon (`scarlet/src/settings.rs`). Not seen on the screen yet.
- [x] 21. Cold start: shortened in 0.3.1 (see Now, item A). The restart with 0.3.1 is measured (21a). Known: Aurora is in front 40 to 42 s after power-on (39.9 to 41.9 s on 2026-12-08 and 2026-12-12); webOS shows its first app at 13 s and starts nothing of ours before about 35 s. Scarlet's own start takes 47 to 50 ms once launched, so about the same 40 to 42 s is expected. Measured with Scarlet as Home: 0.3.1 as Home only 36.36 s; 0.3.2 as first app 10.51 s (see Now, 21d).
- [x] 22. Layouter went over every setting; structure accepted as in 12. Not seen on the screen yet.
- [x] 23. Rules: native Rust everywhere except hosted episodes; image decoding 64-bit; the shell stays 32-bit (webOS SDL, GLES and luna libraries); the service is still Node (moving it to scarletd, 64-bit Rust, stays a long-term item). Not seen on the screen yet.

## Open from before, need the screen

- [ ] YouTube sizes on the TV: thumbnail size and logo (`tv/youtube.js`, `tv/youtube-page.js`).
- [ ] Frame meter on the screen: Home, an open Anime card, PC, settings in columns, the deck opening, a Recents row closing (`node scarlet/build.cjs --frame-meter`).
- [ ] Sound, HDMI signal and voice guidance TV settings not tried (`tv/tv-settings.js`, `scarlet/src/tv_settings.rs`). They interrupt what is on; ask the owner first.
- [ ] Bluetooth: disconnect by name not tried (`tv/bluetooth.js`).
- [ ] Re-score of two small changes, with coder-2.0 and layouter-2.0: sound routing in `tv/bluetooth.js` and the Recents clock fade (file not named in the round notes).
- [ ] Still open from the earlier block below: slow first title page (not seen on the screen; longest opening frame 19.5 ms); screen glass delays the native panels by about 0.25 s, and screen glass 10, 50, 100 % and Midnight over HDMI are not checked; Recents loses 1 to 5 frames over HDMI; Picture mode panel height; PC page with the real Plex server; GitHub label `crash-report` missing, so deploy cannot file the TV's bug report.

## Earlier round (2026-12-22, history; open items kept)

- [x] N. (owner, 2026-12-23) Menu brightness only 100 or 30 %, on the Guide button (left of 0) instead of GREEN held.
- [x] O. (owner, 2026-12-23) The remote's pointer did not work on Scarlet's Home: `SDL_ShowCursor(0)` removed (`scarlet/src/lib.rs`). The owner clicked with it on Home on 2026-12-23.
- [x] P. (owner, 2026-12-23) Scarlet's launcher settings say Scarlet instead of Aurora, with Scarlet's own version.

Earlier items of this block (deployed round, history):

- [x] 1. Home switch (`tv/aurorad.js` `swapHome` / `launchHome`): direct launch with a 5 s wait; refusal keeps Aurora Home and answers ok:false; otherwise `watchScarletStart()` with 15 s. Tests in `test/scarlet-home.test.js`.
- [x] 2. Home switch: one miss no longer sets `scarletHome:false` for good; resume, `confirmFront` and the power guard use `launchHome`.
- [x] 3. Home switch, minor: `performance.now()` for the timers; foreground rechecked after `closeApp`; kit hash cached.
- [x] 4. Title pages, high: the hero follows Aurora's scroll and shades; short lists no longer leave black space (`scarlet/src/title_page.rs`).
- [x] 5. Title pages, high: the left shade is back on Page and Thumbnails (`title_page.rs`, `ui.frag`).
- [x] 6. Title pages, medium: frosted facts panel, one Play pill with icon capsule, season chip, films without an episode list, cast as portraits, long titles on two lines.
- [x] 7. Midnight catalog hero: card inset removed (`scarlet/src/catalog.rs`).
- [x] 8. Grid, Classic and List show readable dates (`scarlet/src/model.rs`).
- [x] 9. PC tab marked current (`scarlet/src/pc_grid.rs`, `home.rs`).
- [x] 10. Quick Settings: last icon row inside the panel; dock focus ring hidden behind the open panel.
- [x] 11. Wash moved off the render thread; large rounded shapes in five pieces, letters batched (`scarlet/src/gl.rs`, `ui.frag`); about half the draw calls.
- [x] 12. scarletd: unit tests added (7 of 7); `compare` now also checks /services.
- [x] 13. Critics re-run, rounds 5 to 7. Round 7: Layouter 2.0 TV, Anime, PC, launcher 9.5, title pages 9.4; Coder 2.0 launcher and PC 9.5, scarletd 9.5, TV, Anime and this change 9.3. Gate 9.5 not passed.
- [x] Checks on the final tree on the C4: 225 of 225 JavaScript tests, 29 of 29 native checks, 7 of 7 scarletd tests, `compare` 0 differences (/settings, /privacy, /services), 55 pictures drawn.
- [x] 14. Deploy 17874dc at 11:19 with HDMI 3 in front. The install succeeded; `deploy.ps1` exit 1 only because the bug report could not be filed (label `crash-report` missing).
- [x] 15. Frame meter on the TV, 2026-12-22, owner present (17874dc): Home with drawer 59.91 fps, TV 59.88, Anime 59.81, Settings 59.91, Title page 59.88; 3 to 5 frames above 25 ms per 30 s page. PC INVALID (Plex unreachable, page empty). The first 5 s of each page were not measured in that run. The `/tmp/scarlet-meter.txt` logging (page openings, late frames) came after 17874dc and is not in that run.
- [x] 16. Home switch on the TV screen, both ways, through `POST /scarlet/home` with the owner present: passed (Scarlet installed, opened, stayed Home 20 s; back to Aurora; settings.json unchanged). Not tried: the Launcher settings click; Scarlet refusing, hanging or crashing.
- [x] 17. Critics: GATE PASSED. Layouter 2.0: TV, Anime, Launcher, Title pages, PC, Quick Settings / input picker / Recents over HDMI 3 all 9.5. Coder 2.0: TV 9.6, PC 9.6, Launcher 9.6, Anime 9.6, Title pages 9.5, native panels 9.5, whole change 9.5.
- [x] 18. Late frame every 10 s: gone. Cause proven: 19 empty `/dev/input` nodes opened every 10 s (`tv/aurorad.js` `scanInputs`); now `/sys/class/input`. Test `test/input-nodes.test.js`.
- [x] 19. Meter on screen (30 s per page): Home 59.95 fps, TV 59.94, Anime 59.91 to 59.94, Settings 59.95, Title page 59.95, PC 59.95 (stand-in posters, Plex off); 0 to 2 late frames a page. Scarlet's own start 47 to 50 ms; Scarlet dying returns Aurora in about 3 s; Scarlet unable to start, Aurora Home after 15 s.
- [x] 20. Native panels over HDMI 3 and other apps (`scarlet/src/surface.rs`, `panel.rs`, `lib.rs`, `tv/scarlet-panel.js`, `startPanel` in `tv/aurorad.js`, setting `nativePanels`, default on): Quick Settings, input picker and Recently opened, tested on screen. Details in [docs/scarlet-panel.md](docs/scarlet-panel.md). Not tried: full standby with a panel open, memory shortage, another SDL version.
- [x] 21. YouTube screensaver: a preview is never interrupted; the screensaver starts after it ends (`loadedConfirmation` in `tv/idle.js`, `pausedScreensaver` in `tv/aurorad.js`). Stuck "loaded" case: unit test only.
- [x] 22. Checks: 238 of 238 JavaScript tests on the C4 (before the last two-line change) and on the PC after it; 29 of 29 native checks; 63 pictures.
- [ ] 23. Slow first title page: not seen on screen (longest opening frame 19.5 ms). Keep watching.
- [ ] 24. Open: screen glass delays the panels by about 0.25 s (idea: bring up the empty window during the capture); Recently opened loses 1 to 5 frames over HDMI 3 (idea: a 0.26 s slide as in Aurora); PC page with the real Plex server; Picture mode panel as tall as its rows; Quick Settings starting on Picture mode instead of Soundbar; screen glass 10, 50, 100 % and Midnight over HDMI 3 not yet checked.
- [x] 25. GitHub label `crash-report` is missing: `tools/upload-reports.ps1` now files the report without it (2026-12-23).

### New from the owner (2026-12-22), in progress (state of each: HANDOFF.md, top)

Follow the round 4 fixes above; the owner gave no other order. "Built" below means: deployed on 2026-12-22, passed by the critics (9.5 or more), not yet looked at on the TV screen. Critics (coder-2.0, layouter-2.0) design and review only; the main session implements. The 9.5 gate applies.

- [ ] A. Built, not seen on the TV yet. Full native Magic Remote control in Scarlet (`scarlet/src/magic.rs`). Every Magic Remote key and the remote's pointer work natively in Scarlet, with no hand-off to Aurora or LG for them.
- [x] B. Replaced on 2026-12-23 by layouts and themes per part (first designs Tempest; the setting `crimson` is retired). Earlier text: Blue Crimson layout, designed by the critics, for Home, PC, Anime and TV submenus, Launcher settings, Quick Settings, the input picker and Recents. It works with the default theme and also gets its own special Blue Crimson theme. Make it smooth and beautiful.
  - [x] (replaced 2026-12-23) B1. Home layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B2. PC submenu layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B3. Anime submenu layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B4. TV submenu layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B5. Launcher settings layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B6. Quick Settings layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B7. Input picker layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B8. Recents layout. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B9. Blue Crimson special theme. Built, not seen on the TV yet.
  - [x] (replaced 2026-12-23) B10. Each part (each screen's layout and the theme) applies individually, on its own. Built (setting `crimson`), not seen on the TV yet.
- [ ] C. Audit done, fixes built, not seen on the TV yet. Critics audit the Anime submenu and the playback wheel. Everything there works flawlessly.
  - [ ] C1. Every Anime submenu item and action works. Built, not seen on the TV yet (13 audit fixes, subtitle timing steps).
  - [ ] C2. Every playback wheel option works. Built, not seen on the TV yet.
- [ ] D. Built in Scarlet and in Aurora (`scarlet/assets/tints.json`, `scarlet/src/tints.rs`, `stain` in `ui.frag`, `body.tinted` in `app/themes.css`, `test/tints.test.js`). Built, not seen on the TV yet. Redesign the Liquid Glass tints: every colour, but not Classic and None, which stay exactly as they are. (The owner, 2026-12-22: this replaces the earlier task D, a redesign of the old themes, which is dropped. The Blue Crimson tasks are unchanged.)
- [ ] E. Built, not seen on the TV yet. Critics audit and fix Screen glass, Glass transparency and Liquid Glass tint. The owner reports all three as buggy; make them work correctly and better.
  - [ ] E1. Screen glass. Note 2026-12-22: it delays the native panels by about 0.25 s; idea: bring up the empty window during the capture.
  - [ ] E2. Glass transparency.
  - [ ] E3. Liquid Glass tint.
- [ ] F. Built; visible and audible settings not verified. Replace the LG TV settings with native TV settings in our own style, following RULES.md. Fast, smooth, and every setting works and is verified.
  - [x] F1. FIRST save all current TV settings, so the state can be restored exactly when the settings work is done.
  - [ ] F2. Native TV settings built in our style under RULES.md (`tv/tv-settings.js`, `scarlet/src/tv_settings.rs`). Built, not seen on the TV yet: 25 invisible settings were written, read back and undone; the visible and audible ones (picture, motion, sound, HDMI, pointer) are NOT verified. Ask the owner first.
  - [ ] F3. Restore the saved TV settings to exactly the state saved in F1 when the work is done.
  - [ ] F4. The owner can swap back to LG's TV settings in Launcher settings. Built, not seen on the TV yet.
- [ ] G. Built. Remove the existing Liquid Glass restyling of LG's TV settings. This is the owner's explicit request for that feature only. Expected files, to confirm: `tv/tv-settings-glass.js`, `tv/tv-settings-glass.css`, and their switch in `app/settings-ui.js`.
  - [x] G1. Removed: `tv/tv-settings-glass.js`, `tv/tv-settings-glass.css`, `test/tv-settings-glass.test.js`; settings `glassTvSettings`, `ccGlassButtonManaged`, `tvSettingsLayout`.
  - [ ] G2. Add a separate toggle for the new native TV settings (from F). Built, not seen on the TV yet.
- [ ] H. Built, not seen on the TV yet. YouTube icon: make the YouTube logo inside the icon bigger (`tv/youtube.js`, `tv/youtube-page.js`).
- [ ] I. Built, not seen on the TV yet. YouTube: an option to change the thumbnail size.
- [ ] J. Built, not seen on the TV yet. Menu brightness: setting `uiLight` (30, 50, 100 %) replaces the earlier `uiDim` (50 %). It applies to everything the brightness bar does not affect (for example the YouTube UI).
- [ ] K. Built, not seen on the TV yet. Home exactly like Aurora: layouter-2.0 looks at the Home screen, the edges of the glass effect get better, and Home becomes a 1 to 1 match with Aurora. The owner sees it is not a perfect match yet but cannot name what differs.
- [ ] L. (owner, 2026-12-22, later) Real Bluetooth from the Quick Settings shortcut: a list of devices; pressing a device's name connects or disconnects it. Built, not seen on the TV yet; no real device was connected or disconnected. `tv/bluetooth.js`, GET/POST `/bluetooth`, `Section::Bluetooth`, `hooks.bluetooth`; uses LG's `btaudiosrc` and `bthidmanager`. The Magic Remote is not in the list. Sound goes to Bluetooth on connect and back afterwards (`bluetooth-before.json`).
- [ ] M. (owner, 2026-12-22, later) Make sure the LG hook (lginputhook) and its Aurora setting are on. If so, holding GREEN steps the UI brightness 30, 50, 100 %, one step per long press. It must not clash with holding GREEN in the video player. Built, not seen on the TV yet: 0.6 s hold (`greenKey` in `tv/aurorad.js`, setting `greenHold`); not in players. The LG hook was checked read-only: running, binding file with Aurora's commands in place. In YouTube a held GREEN also opens the YouTube app's own options.
- Order from the owner (2026-12-22, second message): work locally, start with A (Magic Remote), then keep going until every task is finished.
- [x] Deploy Scarlet 0.2.0 in background with HDMI 3 in front. Installed files match the checkout by SHA-256; /privacy answers and acr2 does not start; LG Sports process not running. Aurora's version number is still 2.6.10.
- [ ] Bug report on the TV was not filed: label `crash-report` does not exist in the repository.
- [ ] Slow first title-page frame: 199, 52.8, 129.5 and 24.5 ms in four runs earlier (one page read from storage in the letters pass). Not seen on screen on 2026-12-22 (longest opening frame 19.5 ms). Still open; time the dry pass in `Shell::present` in `scarlet/src/render.rs` if it returns.
- [x] 60 FPS over HDMI, with Quick Settings, input picker and Recents, 2026-12-22: panels now native. Quick Settings and the picker appear in 83 to 140 ms and are fully shown at 243 to 300 ms with screen glass off (58 to 60 fps focus); Recents loses 1 to 5 frames. Home, TV, Anime, Settings, Title page and PC at 59.9 fps (Now item 19). PC with the real Plex server still open.
- [x] Deploy in background: `node scarlet/build.cjs`, `sh build.sh`, `.\deploy.ps1`; read-only checks done for /privacy and /scarlet/home. The LG Sports stubs are mounted (14 entries in mountinfo) and sportsalarm is not running.
- [x] Bug in `tv/privacy.js` (on-demand services folder; /privacy started acr2): fixed with a test and live on the TV since the 2026-12-21 deploy.
- [x] Round 2 Layouter and Coder patches applied (title tabs, batched letter uploads in `Shell::present`, picker close rule).
- [x] Round 3 patches applied: title wash, scarletd threads and timeouts, PC pill width, "Episodes" fade. Re-scored in round 4 (above).
- [x] 29 of 29 native checks and 212 of 212 JS tests on the C4 (JS run just before the last two Rust edits).
- [ ] Player fades (`scarlet/src/player.rs`): bar, wheel and leave card .16/.32 s; Up Next fade .3 s.
- [ ] Tiles settings: wrap long titles and descriptions; row height by tallest tile.
- [ ] Recents: tile and × scale ease; fireworks fade in and out 0.4 s.
- [ ] Coder ideas not done: release textures after 20 s hidden; subscribe to HDMI status in aurorad; fewer idle luna-send polls; faster glyph hash; prefetch next hero; upload heroes in strips. Web TV player loses the subtitle choice on auto next.
- [ ] Remaining web hand-offs: Update launcher, Wi-Fi, app removal confirm, AdvancedPicture, full catalog views, hosted playback, Plex view.

## Scarlet plan (Rust · 64-bit · GPU)

Direction: [docs/scarlet-architecture.md](docs/scarlet-architecture.md). Migration order:

- [ ] Rust AArch64 backend daemon (scarletd) beside aurorad: port these Node modules first — tv/privacy.js (Glasshouse status/actions, LG ads and tips holds), tv/services.js (incl. the LG Sports stub hold-down), the LG Sports foreground guard and /scarlet/home swap in tv/aurorad.js, tv/anime-wheel.js.
- [ ] scarletd takes the read-heavy endpoints one at a time behind the same paths (`/settings`, `/apps`, `/inputs`, `/status`, `/privacy`), then the writes. aurorad keeps BACK, the input hook and the overlay until each replacement is verified (RULES.md 7).
- [ ] Catalog processing in Rust: page parsing, the 1,400-title index, search and schedule.
- [ ] Native playback paths for hosted TV and Anime where a direct stream exists; the provider page stays only as a fallback.
- [x] Native HDMI overlay: done on the C4 on 2026-12-22 for Quick Settings, the input picker and Recently opened (`scarlet-panel`, see [docs/scarlet-panel.md](docs/scarlet-panel.md)). Screen glass levels 10, 50, 100 % and Midnight over HDMI 3 still open.
- [ ] Retire the web launcher and overlay from the Scarlet kit when every screen is native and measured at 60 FPS.
- [ ] Remaining web hand-offs in native screens (plan audit 2026-12-21): the `advanced(...)` rows Restore default appearance, Weather location, Search and Cinema Mode, PC player settings, Open PC player, Update launcher, Send a report and Restart the TV.
- [ ] Wi-Fi screen still hands off to the web.
- [ ] Picture preset Rename and Add still hand off to the web in `scarlet/src/drawer.rs:492` and `scarlet/src/picture.rs:116`.
- [ ] Drawer restartTv still hands off to the web (`scarlet/src/drawer.rs`).
- [ ] The Plex view still hands off to the web.

## Done 2026-12-21

Done in code and offscreen-checked on the C4 (212 of 212 JavaScript tests, `scarlet-check` with `SCARLET_PBUFFER=1`). Not yet deployed.

- [ ] 1. (done in code, in review, not yet 9.5) Subtitle swap in Title C S2E6: the Anime wheel answers at once and updates the tooltip when the track loads; a pick during a background read is queued (`tv/anime-wheel.js`, `app/catalog/anime.js`). Coder 8.6, fixes applied.
- [ ] 2. (done in code, in review, not yet 9.5) LG Sports blocked: on-demand services held down with stubs (`tv/services.js`), and the LG Sports apps closed if they come to the front (`tv/aurorad.js`, `blockLgSports`, default on).
- [ ] 3. (done in code, in review, not yet 9.5) Glasshouse on Scarlet: every privacy option native in `scarlet/src/privacy.rs`; status asked in parallel (3.3–5.4 s before), LG ads and tips held off by default, "The TV is busy" and Retry instead of "needs the backend" (`tv/privacy.js`, `app/privacy-ui.js`).
- [ ] 4. (done in code, in review, not yet 9.5) Home launcher swap: `/scarlet/home` in `tv/aurorad.js` installs Scarlet from `kits/` on demand; Launcher settings → System → Home launcher switches both ways (`build.sh`, `tv/install.sh`, `app/settings-ui.js`).
- [ ] 5. (done in code, in review, not yet 9.5) Native profiles: add, rename (own keyboard), picture, colour and confirmed delete; never the active or only profile; six at most (`scarlet/src/profiles.rs`).

## 2.6.10 checkpoint

- [x] Reviewed both submenus with the critic, fixed source recovery, added wheel editing and tested in isolation.
- [x] Installed Aurora over HDMI 3 without launching a player.
- [ ] Complete [live playback and remote checks](docs/verification/2.6.10.md) when authorized.

Status: ✅ done and verified on the TV · 🟡 done in code, not deployed or not verified · 🔨 in progress · ⬜ not started · ⏸ deferred at the owner's request · ⛔ declined

## Remaining work for full Scarlet parity

This is the current checklist. Older dated reports below are historical evidence. A new change needs its own live result before it can be marked visually verified.

### Implementation

- [ ] Finish native playback for supported hosted TV and Anime paths, preserving phone authentication, account state, source selection, login persistence and the current hosted fallback.
- [ ] Complete native playback controls for embedded audio and subtitle tracks, speed, mute, chapter skip, playback toggles, server changes, caption formatting and provider-specific options. Carry across the shared Anime wheel editor wherever playback becomes native.
- [ ] Finish native profile creation, renaming, picture editing and confirmed deletion. Audit remaining shared advanced actions in Home, PC, TV, Anime, launcher settings, TV settings and app management.
- [ ] Finish the optional native overlay on HDMI and external apps. Preserve focus, Back, screen glass, transparency, rapid shortcut changes, safe dismissal and fallback during startup failures.
- [ ] Reconcile remaining differences found by same-content comparisons. Keep the working shared paths until replacements pass.

### Physical C4 checks requiring an uninterrupted test window

- [ ] Compare Home, app icons including YouTube, dock, header, clock, weather, inputs, profiles, wallpapers, recents and the two settings navigation styles against Aurora.
- [ ] Compare every launcher theme and both catalog palettes including Midnight, typography, glass Off and 10/30/50/100%, light and dark backgrounds, focus edges, transitions and pointer hitboxes.
- [ ] Exercise all six PC layouts, Plex playback, cancellation, server selection, details, episode return and remembered positions.
- [ ] Compare TV Watched and both catalogs’ Cinema, Gallery, Spotlight, Netflix, Prime Video and Apple TV layouts. Check hero rotation, providers, cards, badges, ranks, logos, detail facts, cast, related titles and scrolling.
- [ ] Exercise TV Watched, Anime Title page and Thumbnails, Classic, List and Grid episode views. Cover Specials, pagination, dates and incomplete rows.
- [ ] Verify each search and filter, reset, cancellation, pagination, Surprise me, news, community, saved lists, ratings, history removal, conflicting edits, schedule and synchronization after real playback.
- [ ] Test TV and Anime switches together and separately, including selected apps and return from shared playback. Check actual decoder output, audio, progress, seek accuracy, language, subtitles, paused source switching, cancellation, network recovery and the next season.
- [ ] Reproduce Title C S2E6 on both relevant servers. Verify real track names, Blue, single captions, timing, opening skip, Up Next, Cancel and Edit persistence. Check Green, pointer sleep, Back, Done and the first D-pad arrow after reveal.
- [ ] Confirm HDMI 3 stays selected beneath the panel. Exercise PC and hosted movies, app switches, unavailable inputs and launch failures. Verify no stale panel or lost shortcuts.
- [ ] Record comparable sustained FPS, frame times, missed frames, warm and cold starts, memory, worker fallback and recovery. Include fast direction reversals, repeated Home and drawer use, twelve rapid section changes, standby and crash logs.
- [ ] Re-run critical review, verify both release bundles, restore Aurora and the original input after the approved comparison and record exact build IDs and results.

## Open tasks — consolidated 2026-12-07 (updated 2026-12-12; new items 2026-12-12 and 2026-12-11)

## Scarlet 0.1 · Tests to complete

Use the physical C4 for runtime checks. No emulator. Check each item only after recording the build and actual result in [verification](docs/verification/scarlet-0.1.md).

### Native panel, playback controls and catalog follow-up

- [x] Run 202 JavaScript tests in an isolated directory on the physical C4.
- [x] Check external WebVTT and SRT parsing, overlapping cues, timing between media reports, paused time, delayed replies and bounded downloads. Exercise Yellow and Blue with fixtures.
- [x] Check native Quick Settings, Inputs, Recently opened, nested Back, failed input launch, deferred exit, glass strengths and transparent pixels offscreen. Cover Back during startup and over both movie players in the service tests.
- [x] Exercise Watched featured rotation, opening cancellation and providers. Check edited search filters and Surprise me candidate selection. Exercise Up Next focus, pointer cancellation and seeking back.
- [ ] Verify a real decoder and audio with the external caption relay. Check language coverage, full player handoff, embedded tracks, caption size, Up Next and paused resume.
- [ ] Compare the featured area, provider rail, card artwork, title logos, badges and animated scrolling with Aurora on the same content.
- [x] (2026-12-22, partly) Confirm the optional panel stays above the original input without replacing it: checked over HDMI 3 for the three panels; screen glass levels 10, 50, 100 % and Midnight still open. Verify real transparency, shortcut switching and focus recovery on HDMI, PC playback and hosted TV playback. Repeat with screen glass off, every strength and Midnight. Verify automatic fallback if the panel fails before presenting.
- [ ] Complete hosted player and advanced option parity. Preserve the shared player and authentication until each native path is verified.

### December 20 · Native playback and review

- [x] Measure native Home and Quick Settings, TV and Anime separately on the C4 and record shell memory.
- [x] Restore Aurora and HDMI 3 and compare all backed-up files and settings.
- [x] Add TV title cache, My schedule, ratings for both catalogs, season and episode targeting, and cancellation of stale player requests.
- [x] Run 188 JavaScript checks in an isolated C4 directory. Include conflicting edits, failed acknowledgements and Specials.
- [x] Exercise the native player controls offscreen with real playback disabled. Check GL alpha, seek protection, Green, cancellation and fallback separately.
- [x] Exercise native source selection, draft cancellation, paused switching, stale clocks and countdown suppression with offscreen fixtures.
- [ ] On a multi-source title, change quality, soundtrack and server while paused and playing. Check that the first decoded timestamp, actual soundtrack, pause state and labels agree.
- [ ] Verify the native video plane with a permitted progressive test clip, including user pause before the first timestamp, seek, forced early end, loss of foreground, natural completion, queued progress and return. Check subtitle and hosted fallback separately.
- [ ] Compare the corrected Outfit weight, cast, related titles, facts, logos and new controls on the panel.
- [ ] Finish remaining native coverage for hosted playback, external tracks, advanced settings and cross-app overlays. Preserve authentication and the original controls until replacements are verified.

### Midnight preview follow-up

- [x] Restore the original launcher and service, remove the preview and confirm the live idle delays. Preserve settings changed after testing began.
- [x] Compare 30-second dock and Quick Settings runs with identical input timing. Both measured 49.92 FPS.
- [x] Inspect Midnight Home in the shared and native builds and open TV Watched and Anime Cinema on the C4.
- [x] Run the C4 diagnostics for Gallery focus, all six episode layout choices, the catalog keyboard and provider navigation. Repeat the JavaScript suite after the Live TV routing change.
- [x] Rerun offscreen title pages, resume, News and Community, and synchronization checks on the C4.
- [ ] Compare wide episode cards, Netflix ranks, Apple TV navigation, Prime Video channels, Gallery category selection, Spotlight and title panels. Check stills on page boundaries, long titles, empty filters and season changes.
- [x] Add native remote search, My list edits and catalog preferences.
- [ ] Verify list changes across a real shared player round trip, test a conflicting edit, compare the saved TV index and check resumed playback after an episode ends.
- [ ] Finish native player controls, advanced actions and the HDMI overlay.
- [ ] Time the final build over a longer session with catalog navigation, HDMI overlay and repeated drawer transitions. Measure memory and frame intervals separately.

### 1. Native GPU

- [x] Run the private EGL diagnostic. Verify both shaders link, 513 square fills cross the indexed batch boundary, the center pixel is red, the cached drawer matches the original and GLES reports no errors.
- [ ] Compare identical Home, Quick Settings and catalog input sequences before and after. Record cold-open latency, average FPS, slowest 1% of frames and dropped frames. Repeat on HDMI 3 with the same source and glass strength.
- [ ] Check rapid repeated arrows, direction reversals, twelve fast section changes, returning Home mid-load and two queued texture replies. Check memory over a long scroll and app switching session.

### 2. 64-bit worker

- [x] Compare all eight profile avatars and PNG, WebP and JPEG output with ARMv7. Verify corrupt input rejection and recovery from worker exit between requests.
- [ ] Check alpha edges on the physical panel with light and dark backgrounds.
- [x] Repeat decoder checks without the worker.
- [x] Interrupt a 4 MiB transfer and verify fallback plus the next request.
- [ ] Check repeated interruptions, memory recovery and responsiveness during foreground scrolling.

### 3. Features

- [ ] Test native TV and Anime independently and together. Verify app mode and the shared catalog remain available. Check Movies, Shows, Discover and Schedule with real results, empty replies and offline errors.
- [ ] Check every filter, Any, Reset, Show results, Back without applying, Next and Previous on partial pages. Confirm filters persist across paging and clear between sections.
- [ ] Verify live playback and login persistence in both catalogs. Check the settings wheel, Done, Back, short and long Green, timeline hover and pointer sleep with the physical remote.
- [ ] Verify all six PC layouts, selection restoration after actual playback, cancellation, episode queues, library names and pagination. Test Pixel Cleaning Cancel and Back on both shortcuts. Keep Now and Later on mock services.
- [x] Run the full JavaScript suite and syntax checks on the C4.
- [ ] Confirm no unexpected launches, new crash reports or stalled return paths.

### 4. Layout and restoration

- [ ] Compare the same catalog titles, seven-column grid, dates, applied filter summaries, final row, footer, long titles and pointer targets with Aurora. Cover both base themes, Default, glass strengths, both clocks, weather and avatar.
- [ ] Compare settings designs, dock artwork, HDMI inputs and playback overlays. Record any differences and capture timings without storing private content in Git.
- [x] After a temporary preview, remove it, restore the original settings and Aurora packages, check the Home target and leave HDMI 3 selected.

## Scarlet 0.1 · Implementation status

- ✅ The C4 ran the indexed GPU renderer, the 64-bit worker, the four native sections, a TV genre filter and Discover pagination. That earlier restoration preceded the Midnight preview.
- ✅ Dedicated grid reads, replacement of queued tab selections and event-driven worker replies passed isolated checks including twelve fast section changes and two queued images.
- ✅ The full JavaScript suite passed 182 checks. The updated Schedule parser returned 21 unique releases from a feed that had repeated two entries.
- 🟡 Keep the native TV and Anime switches off by default until the outstanding tests above are complete.

### December 18 · Scarlet 0.1 preview

- ✅ Checked the C4 with the native preview in front. Native keyboard events honor webOS inputSource. Network remote keys navigated PC and both streaming menus. Back restored the selected PC poster and returned from each streaming menu to Scarlet.
- ✅ Aurora 2.6.8 includes the Anime settings and pointer fixes, both hidden HUD guards and the Pixel Cleaning choice. Cancel was the only option exercised against LG on the C4.
- 🟡 The PC library supports six layouts. The Home Theater layout used the real C4 library. The other five used diagnostic fixtures on the C4 GPU.

- ✅ Removed Scarlet and restored Aurora 2.6.8 for Home and startup. Confirmed the original settings byte for byte, a single Aurora boot activity and the return to HDMI 3.
- ✅ The C4 passed [GPU and foreground checks](docs/verification/scarlet-0.1.md) with the AArch64 worker and ARMv7 fallback, plus 181 automated checks.
- 🟡 Local native preview covers Home, Apps, the themed PC library, Wallpapers, recent apps, Inputs, Quick Settings, four Launcher and TV settings layouts, profile switching, shortcut customization, wallpaper rotation, picture presets, volume, sleep and foreground fireworks. The TV settings layout switch restores the LG interface.
- 🟡 Green puts the pointer to sleep in both integrated catalogs. A manual hide blocks pointer movement, timeline hover, player updates and webOS cursor notices. The long press keeps its settings action. Check with a physical Magic Remote when permitted.
- 🟡 Home and Quick Settings use weather symbols beside enabled temperature labels. Check actual spacing on the C4 with the second clock and avatar visible.
- 🔨 Complete remaining native title actions, persistent search indexing, playback, advanced settings and HDMI overlay work. Compare the remaining layouts and verify playback returns, authentication, frame timing and endurance before replacing Aurora.

### December 17 (2.6.7)

- ✅ Installed 2.6.7 on the C4. All 158 automated checks passed. The installed launcher, overlay and backend changes matched the staged files.
- 🟡 [Crash reports and follow-up](docs/verification/2.6.7.md). The owner approved pausing idle Wi-Fi Direct discovery with Miracast off. The recurring channel messages stopped, ordinary Wi-Fi stayed connected and the fault archive has not changed. Automatic restoration passed tests. A live Miracast session and long-term recurrence are unverified.
- ✅ Faster memory-pressure checks, foreground protection and fault summaries that distinguish post-restart state from the original panic.
- 🟡 Quick Settings batches reads, overlaps them with opening and reduces glass processing. Measurements of intermediate builds are recorded. Playback takes priority. Leave on-screen testing paused until separately authorized. A matched final comparison needs stable, nonblack HDMI content.

### December 17 (2.6.6)

- ✅ Updated from GitHub 2.6.5, installed 2.6.6 on the C4 and checked the five version records. Configured and used the read-only Astra 6.3 critic at extra-high effort.
- ✅ Screen glass stays at the original picker reference of 30% by default. The owner's request resolves the picker choice below. The setting takes effect on relaunch and Off skips capture. Both menus avoided recapture on close. The picker stayed ready after dismissal.
- ✅ [HDMI 3 renderer measurements](docs/verification/2.6.6.md) include the opening and following interval. The final run used the fallback glass. A matched run with a stable, nonblack HDMI image is still desirable.
- 🟡 TV and Anime D-pad improvements, lazy episode stills, failed-season recovery, wallpaper release, switch semantics and Glasshouse optimizations shipped. All 149 automated checks passed on the TV. No hands-on catalog or settings tests this round.
- 🟡 Reviewed [#2](https://github.com/Kurrokin/aurora-tv-os/issues/2) and [#3](https://github.com/Kurrokin/aurora-tv-os/issues/3). The latest retained kernel fault is still December 12. Keep both reports for follow-up.
- ⬜ Longer memory comparison, physical playback and remote checks, and TV Player relay recovery through a restart during playback remain open. No new tracking or service policy was selected.

### December 17 (2.6.5)

- ✅ **Anime title page** (episode layout "Title page", the default) like the TV menu's, with Kitsu / AniList episode stills; **Thumbnails** layout (the classic page with stills). Closes the two anime tasks of December 16.
- ✅ **Arrow moves glide** in the TV and Anime menus; **wheel** scrolls the anime (and TV) menu up and down also over a shelf.
- ✅ **Player bar** (TV and Anime): time left, previous / play / next centred, the rest right.
- ✅ **Green on the timeline**: a pointer twitch no longer brings the hidden controls back.
- ✅ **Glass transparency** (Appearance): Off / 10 % (default) / 30 % / 50 % / 100 %.
- ✅ **Screen glass** (Appearance): Off / 10 % / 30 % (default, the picker's look until now) / 50 % / 100 %; Quick Settings and the picker over HDMI show a blurred picture of the screen. Checked on the TV at every level. The capture takes about 0.25 s, so Quick Settings opens that much later with it on.
- ✅ **Speed and memory** (Codec and Layoutc reviews): Quick Settings 51–58 fps and the picker 56 fps over HDMI in their first second, aurorad 37 MB RSS. [Evidence](docs/verification/2.6.5.md).
- ✅ **Launcher settings Sidebar** (Layoutc): column focus, Power pane, wheel, switch, type scale, scrolling, fade.
- 🟡 **Measure first (Codec)**. The old wallpaper is released in 2.6.6. See the 2.6.6 checks for the settings and EIM probes. Runtime flags and shared storage remain experiments pending longer measurements.
- ✅ **Owner's call (Layoutc B2)**. Keep captured glass with 30% as the reference and Off as an option.
- 🟡 **Aurora TV Player after an aurorad restart** moves a relayed stream to the new relay: covered by a test, not run on the TV.

### December 17 (2.6.4)

- ✅ **2.6.4 · Quick Settings Wi-Fi switch** across from the title: off and on, rejoining the saved network (checked on the TV twice: off, then on and connected to the saved network in 1–2 s). Codec review applied (the radio is checked after switching, a saved network without AutoConnect is rejoined, focus starts on the list, a switch still running is shown when the panel reopens).
- ✅ **2.6.4 · Anime player: Server 1 / Server 2** instead of HD-1 / HD-2 (checked on the TV).
- ✅ **2.6.4 · No −10 / +10 / +30 buttons** in the TV and Anime players (checked on the TV).
- ✅ **Check of every request in the session:** [docs/owner-requests-check-2026-12-17.md](docs/owner-requests-check-2026-12-17.md).

### December 16

- ✅ **2.6.3 · TV episodes jumped to the next one on their own.** Root cause found on the C4 with the owner's own seek clicks (A Quiet Series S6 E4): the CDN answers a seek's open range with a 2.35 MB piece; the TV's pipeline took it for the end of the file and reported `ended`, and watched.cx opened the next episode. Fixed with a stream relay in aurorad (seek to 20:00 keeps playing on the TV) and a false-end guard in Aurora TV Player. [Evidence](docs/verification/2.6.3.md). Checked on the TV in both players.
- ✅ **2.6.3 · Watched API setting** (TV menu Settings → Connection, default on): catalog and direct streams from the app API (owner's OpenAPI file); pages and Aurora TV Player as fallback. Checked on the TV: switch, catalog, own player through the relay with a seek and a pause. The API has no cast photos, scores or air dates (My schedule reads the pages).
- ✅ **2.6.3 · TV exit route like Anime** (checked on the TV in both players). BACK in a TV episode → **Leave this episode?** → Back to episodes (that episode selected) → BACK → TV Home → BACK → launcher.
- ✅ **2.6.3 · New TV title page after watched.cx/browse/tv/100001** (logo, facts panel, rating, Mark as watched, episode cards with stills, Cast, More like this, season drop-down, smooth glide). Font setting: DM Sans, Outfit or the launcher's font. Checked on the TV (glide 46–53 fps) and in desktop Chromium; reviewed by Codec and Layoutc (findings applied).
- ✅ **2.6.3 · Anime next episode sometimes did not start** (checked on the TV: Up next → OK → next episode). OK on the Up next prompt paused the episode instead; now it plays the next one, the end advances also on Paused, one lookup retry. New Up next card (Anime and TV) and the same Leave card in both players.
- ✅ **2.6.3 · Launcher settings switches** printed On/Off under the knob; fixed (checked on the TV, 2026-12-17).
- ✅ **Anime submenu: an episode layout with each episode's thumbnail** (2.6.5: Thumbnails and Title page) (owner, 2026-12-16).
- ✅ **Anime submenu: an episode layout like the new TV title page** (2.6.5: Title page, the default) (owner, 2026-12-16).

### December 14

- 🟡 **2.6.2.** Integrated ReWatched keeps direct video in its existing controls. Hosted movie and episode playback now uses Aurora TV Player, a hidden component bundled with Aurora. It opens the provider’s own player at watched.cx without launching LG Browser. Website shortcuts and Live TV still use the browser. Persistent site storage is enabled through a stable player identity. Permanent approval cannot be guaranteed. No device tests by request.

- 🟡 **2.6.1.** Launcher settings → TV & streaming now contains both TV tab and Anime tab. Each independently chooses Integrated or the corresponding standalone app. Watched 26 has been removed from the choices. Its saved selection falls back to integrated ReWatched. The TV accepted the uninstall request. Tests and verification omitted by request.

- 🟡 **2.6.0 installed, local checks passed.** Built-in TV and Anime, app selection, dedicated Anime settings, shared Liquid Glass, permanent YouTube artwork, animated opening spinner, combined history removal, Green hold and removal of More shipped together. Catalog parsing runs away from the remote event loop. Device testing excluded by owner request. [Verification](docs/verification/2.6.0.md).

### December 13

- ✅ **2.5.9 · LG broadcast restarts.** Blocked new starts of the legacy DVB backend on this C4. Verified removal, reapplication and persistence across an Aurora restart. The logs show repeated starts without an exit reason. [Checks and undo](docs/verification/2.5.9.md).

- ✅ **2.5.9 · Quick Settings on HDMI.** Replaced the overlay slide with native show and hide. Two live opens reached the fully open position in 221 and 129 ms. webOS delivery time can still vary. Home skips the slide for delayed commands. Installed and verified on HDMI 3.

- ✅ **2.5.8 · Quick Settings on HDMI.** The C4 prepares a hidden page on HDMI when resources permit, reuses it on normal dismissal and defers status reads. Live checks confirmed reuse but showed stalls addressed in 2.5.9. [Measurements and limits](docs/verification/2.5.8.md).

**2.5.7 installed on the C4 at 08:01 UTC.** [Checks and measurements](docs/verification/2.5.7.md). GitHub remains at 2.5.6.

- 🟡 **Quick Settings opening and closing.** Removed the wait for screen capture over HDMI, shortened slides to 140/100 ms and eliminated an early layout. Median overlay setup fell from 67 to 52 ms. Visible motion and end-to-end remote latency still need observation.
- 🟡 **Reported launcher crash.** Reproduced and fixed startup failure on damaged profile data and loss of focus when toggling Settings over Picture. Both cases now pass in both windows. No matching crash was logged during the reported session. The older kernel trace points to Wi-Fi Direct channel expiry. Its relationship to this report is unknown.
- ✅ **Launcher stability and setup.** Early error logging covers the overlay, a failed deferred update no longer blocks the queue, and suspending a slide settles it. Median cached Home setup fell from 72 to 42 ms and empty-storage setup from 65 to 32 ms in the TV's background frame. 67 Node tests and eight background cases passed.

- ✅ **Aurora version in System settings.** The old 2.5.5 label and popup are gone. Both read the installed version, verified as 2.5.6 in all four designs on the C4. The release uses `main` and tag `v2.5.6`.

### New from the owner — 2026-12-12

**2026-12-13 · 2.5.6 deployed to the C4.** All three code changes are implemented and deployed. The installed files match the tested source. HDMI 3 stayed in front. All 67 tests passed again before installation. [Physical TV measurements and outstanding checks](docs/verification/2.5.6.md).

- 🟡 **Faster cold start.** Home starts reading apps, inputs and settings immediately. It can display cached dock icons before the backend is up. The initial Home payload shrank by 77,195 bytes. The service pass scans processes once per phase. Empty storage setup measured 124 → 67 ms on the C4. A real power cycle remains unmeasured.
- 🟡 **Faster, smoother Quick Settings.** Status reads start on open. The drawer slides using a transform while glass and status updates wait. Focus survives rapid reopen and late settings. The prepared drawer measured 32 → 14 ms in Home. Overlay setup measured 73 → 65 ms with overlapping ranges. Visible motion and total time from a remote press remain unmeasured.
- 🟡 **Launcher-wide efficiency.** Cached Home setup measured 150 → 74 ms. Updated dock, Apps, HDMI, wallpaper, settings, recents, media, PC, privacy, idle work and fireworks scheduling. On the C4 all 67 tests passed, as did isolated launcher and package checks. Both packages are installed. The release branch is `main` and the tag is `v2.5.6`.

- ✅ **Helper apps hidden from Apps** (owner, 2026-12-12: "do not delete plxnativ app" and "make the tiles for pc player and lg hook invisible completely from apps"). Deployed to the C4 at about 16:22 UTC (`.\deploy.ps1`, Aurora on screen, reopened). `com.aurora.pcplayer` and `org.webosbrew.inputhook` are kept in `S.apps` and `S.known` but left out of `S.all`: no tile in Apps, the Quick Settings app picker or the app list, and not in Hidden apps. Recent apps and messages still show them. `tv/aurorad.js` `NOT_RECENT` drops LG Input Hook from the saved recent list (it came in front only when Aurora restarted its service). The PC player stays in recent apps. Nothing uninstalled; PlxNative stays installed and visible. Checks: node --check; 64 of 64 Node tests on the C4; desktop Chromium with `/settings`, `/launch` and `/cmd` intercepted. Not verified on the TV screen: the Apps view as drawn there. Evidence: [docs/verification/2.5.5.md](docs/verification/2.5.5.md), "Helper apps hidden from Apps".
- ✅ **Delete the TV submenu and the Watched app; leave only the browser for now** (owner, 2026-12-12: "delete from the aurora everything
  related to tv submenu (the app integration and the app itself) leave only browser for now, we gonna make a new one"). Done in code
  and deployed to the C4 at about 16:07 UTC (`.\deploy.ps1`, Aurora on screen, reopened with the new version). The TV tab opens
  watched.cx in LG's browser (`openTv`, `openSiteTrip`); the TV tab choice came later (see below). Removed: the TV submenu and its player, the standalone Watched app, the
  watched resolver, library and media relay, the TV tab's Watched and PlxNative modes and the Streaming theme setting.
  Kept: the browser path, the memory guard and the TV's `watched-library.json`. Checks: node --check passed; 64 of 64 Node tests on the
  C4; the launcher and the four settings designs checked in desktop Chromium; the deployed files match by SHA-256. Not verified: the TV
  tab pressed on the TV itself. Evidence: [docs/verification/2.5.5.md](docs/verification/2.5.5.md), "TV submenu removed".
- 🟡 **TV tab: Watched 26, Browser or Live TV** (owner, 2026-12-12, after the removal). Launcher settings > TV & streaming > **TV tab** (first row): Watched 26 (the default), Browser or Live TV (`com.webos.app.livetv`); setting `tvTab`, saved values `watched`, `browser`, `livetv`. Browser opens watched.cx in LG's browser (`openSiteTrip`). Live TV is blocked on the C4 (`blockLiveTv: true`): the TV tab then shows "Live TV is blocked on this TV" and launches nothing. Built and deployed to the C4 at about 16:41 UTC (`.\deploy.ps1`); the C4 now opens Watched 26. Checks: node --check; 64 of 64 Node tests on the C4; desktop Chromium with `/settings` and `/launch` intercepted (nothing sent to the TV). Not verified on the TV: pressing the TV tab with each choice. Evidence: [docs/verification/2.5.5.md](docs/verification/2.5.5.md), "TV tab choice" and "Watched 26 as the TV tab".
- 🟡 **New TV submenu: Watched 26 inside it** (owner, 2026-12-12: "implement the new watched 26 app into tv submenu. make the transition smooth and fast."). Done in code and deployed to the C4 at about 16:41 UTC; not checked on the TV screen. The TV tab opens `cx.watched.webos` (Watched 26, version 1.0.34, vendor "Watched webOS port", a web app; not Aurora's, its source is a separate project on the PC and was not changed). Aurora fades in 0.14 s to Watched 26's own start screen (#090a0e with a red spinner, as its page), and the launch is sent 60 ms into the fade. The curtain stays while Aurora is hidden and fades out 0.2 s after Aurora is back; BACK lifts it and keys wait while it is up. A refused launch lifts it at once with "Could not open Watched 26"; if Aurora is still in front 8 s after an accepted launch, it lifts by itself. The launch uses `noSplash` (falls back to the plain launch only if webOS refuses the flags). The C4 log showed LG's splash for about 1.5 s on a cold open (15:53:08 UTC); a warm reopen showed the app 24 ms after the launch. Only the first open after a TV start is cold. No hidden preload: an open option for the first open only, not done. Checks: node --check; 64 of 64 Node tests on the C4; desktop Chromium with the backend's calls intercepted (curtain opacity, return fade, BACK, refused launch). Not verified on the TV: the TV tab pressed, whether this firmware honours `noSplash`, how the fade and the return look, the first-open time. The owner checks these at the TV (RULES.md 3). Evidence: [docs/verification/2.5.5.md](docs/verification/2.5.5.md), "Watched 26 as the TV tab".
- 🟡 **Watched 26 hidden from Apps** (owner, 2026-12-12: "make the app also invisible from apps"). Done in code and deployed to the C4 at about 16:41 UTC. `cx.watched.webos` is in `HELPER_APPS` in `app/main.js`, like the PC player and LG Input Hook: no tile in Apps, the Quick Settings app picker or the app list, and not in Hidden apps. It stays in `S.apps` and `S.known` (recent apps and messages still name it) and stays installed; it was never in the C4's dock. Checked in desktop Chromium against the C4 backend (Apps and Hidden apps do not list it; PlxNative is still listed). Not verified on the TV screen. Evidence: [docs/verification/2.5.5.md](docs/verification/2.5.5.md), "Watched 26 as the TV tab".

- ✅ **PC submenu: exit to the app after playback ends.** Closed by the owner's decision on 2026-12-12: "Keep as now". A film from the PC submenu keeps returning to Aurora's PC submenu when it ends. The C4 log of 2026-12-11 shows that path: `PC player: BACK passed to the film (open)`, then `nothing in front after com.aurora.pcplayer -> Aurora's PC submenu`.
- 🟡 **Remote buttons picture: match the owner's photo.** Redrawn after the photo (LG Magic-style remote: power key, 1–9, 0, LIST / QUICK ACCESS / AD/SAP, rockers with mute and mic, Home, Input, the OK wheel, Back, Settings, four colour keys, NETFLIX, Apps, Disney+, VIVO go, LG Channels, alexa and the NFC mark). Done in code and deployed to the C4 (2.5.5). Checked in desktop Chromium at 1920x1080 against the C4's backend. Not yet judged by the owner on the TV screen. Codes from the button check (2026-12-12): LIST 362, ••• (AD/SAP) 994 and Apps 1038 (both remappable), VIVO go 1083.
- ✅ **Remote button check.** Done with the owner on 2026-12-12 (about 07:35 UTC) in a quiet mode (every key but Power bound to `ignore`, restored afterwards; a systemd timer as the safety net). All 33 presses were read from lginputhook's log. Three codes differed from Aurora's guesses: LIST sends 362 (not 787), ••• (AD/SAP) 994, Apps 1038 (not 1098); VIVO go is 1083. Fixed in the picture and `tv/remote.js`; table in [docs/verification/2.5.5.md](docs/verification/2.5.5.md).
- 🟡 **Remote picture: the channel ▲ ▼ arrows are missing** (owner, 2026-12-12). Cause: the rocker used the ⌃ ⌄ characters, which the TV's fonts do not have, so the keys looked blank on the C4 (desktop Chromium has them, which is why the check there missed it). Fixed: the arrows are drawn as icons (`KEY_ICONS.chUp` / `chDown` in `app/features.js`). Deployed to the C4 (2.5.5); the owner to confirm on the screen.
- 🟡 **Sidebar design: the main settings menu matches too** (owner, 2026-12-12). With Appearance > Settings pages > Sidebar, Launcher settings opens as the sidebar itself (title "Aurora settings", focus on the first category); hold OK on a category picks it up (▲ ▼ move it, OK puts it here, BACK cancels); BACK closes the settings. Switching the design rebuilds the whole settings screen on the same setting. Checked in desktop Chromium (switch to Sidebar and back, hold-to-move saved). Deployed to the C4; the owner to judge on the screen.
- **Earlier Quick Settings work on 2.5.5** (owner, 2026-12-12). **Reverted to 2.5.4 at the owner's request** ("much slower and much choppier than prior", after the fade-in round). Everything tried this day is undone: the direct page channel in Aurora, keepAlive and the preloaded overlay, the glass picture taken in parallel, the glide and the fade, the steady-frame wait, the timing and frame logs. What was learned (docs/verification/2.5.5.md): over HDMI an opening is about 0.3 s to webOS's launch, about 0.5 s until the overlay window shows, then 0.9-1.6 s while a new overlay page loads (`main.js` about 2 ms on a desktop but 0.4-0.8 s on the C4) and its first frames (often 33-167 ms apart). Preloading cut the total to 0.4-0.9 s in the logs, yet the owner found it slower and choppier. The new 2.5.6 work above starts from that reverted implementation. **Earlier request** (owner, 2026-12-12: "keep open task for the faster and smoother quick menu settings").
- 🟡 **Theme name: Default → Default** (owner, 2026-12-12). Launcher settings now shows the saved theme as "Default" (Overall theme, its hold menu and messages); the stored id stays `mylook`, so the current choice keeps working. Deployed.
- 🟡 **Deploy even with Aurora on screen** (owner, 2026-12-12). `tv/install.sh` no longer waits when Aurora is in front: it replaces Aurora's pages and reopens Aurora with the new version; inputs and other apps are still left alone. RULES.md rule 4 updated.
- **Earlier cold start work on 2.5.5** (owner, 2026-12-12). **Kept open** (owner, 2026-12-12: "keep open task for faster load time on cold start"): the first round below is deployed, and the load after a cold start should get faster still. The first open of Watched 26 after a TV start is cold as well (about 1.2 s until its window shows; see "New TV submenu: Watched 26 inside it"). Two restarts measured on the C4. Cause found: after Aurora showed (39.9–41.9 s), Aurora's privacy pass held five LG services down one at a time (mask, `systemctl daemon-reload` of about 6 s, stop), and each round was followed by systemd restarting WebAppMgr, which closed Aurora: it disappeared and reloaded four times between 70 s and 100 s, steady only at 101 s. Fixed: all held services in one reload and one stop (`tv/services.js` `holdDownAll`), so WebAppMgr restarts once. Also six leftover boot activities (five launches of Aurora at 36.5 s) are cancelled by name before arming (`armBootLaunch`). After the fix (restart at 08:27 UTC): one launch at 35.0 s, Aurora visible at 39.9 s, one WebAppMgr restart at 56 s, Aurora steady at **58 s instead of 101 s**. The boot launch cannot come earlier than webOS's activity manager (about 35 s). Deployed.

### Aurora 2.5.5 — 2026-12-12

Evidence: [docs/verification/2.5.5.md](docs/verification/2.5.5.md). Version 2.5.5 (`app/appinfo.json`, `tv/release.json`).
Later on 2026-12-12 the TV submenu and the Watched app were removed (first block of this date; evidence section "TV submenu removed").
Before that, deployed to the C4 (10.0.0.6) at about 23:45 UTC on 2026-12-11 with `.\deploy.ps1` (web packages launcher, cc, watched and the
backend). The PC player package was left out, because its build was not final. HDMI 3 stayed in front. Deployed hashes (first
12) match the local build: `app/features.js` abc7307eff1c, `app/themes.css` 0bb520f8a9c2, `app/pc-catalog.js` cae6d7b4f6ab,
`tv/aurorad.js` a0f0b4816ebe, `tv/remote.js` 5653c2817b84. 87 of 87 Node tests passed on the C4's Node v20.12.2; every `.js`
passed `node --check`; `sh -n` passed for `install.sh`, `apply-update.sh`, `init.d/aurora` and `tvctl.sh`.

- TV logs: no launcher errors. SSH answered all evening (2026-12-11, 22:09–22:24 UTC: `SSH on 10.0.0.6: answers`). The SSH
  failure is still not reproduced.
- Not judged on the TV screen yet: the remote picture and the four settings designs.
- Not verified: Next episode with a real Torrents episode on the C4.

### New from the owner — 2026-12-11 (after Aurora 2.5.3)

Status after Aurora 2.5.4 (2026-12-11, about 21:40 to 22:25 UTC, deployed to the C4): see [docs/verification/2.5.4.md](docs/verification/2.5.4.md). Items marked "reopened" were already on the list and the owner reports them again.

- 🟡 **SSH not reachable (reopened).** Reproduced on 2026-12-12 (about 07:44 to 07:49 UTC, the TV on and in use): no ping and no SSH from the PC, while the TV stayed associated to its access point (no disconnect or channel switch in the kernel log) and its own SSH check kept answering; the PC's ARP entry for the TV sat in "Probe". Broadcast ARP from the TV gets no reply on this network; a unicast ping to the router does. Mitigation in 2.5.5 (deployed): aurorad pings the router every 15 s and announces the TV's address (`tv/ssh.js` `lanPresence`), and logs `LAN: router 10.0.0.138 answers / does not answer` in the kept log. Open: whether outages stop; check `logs/aurorad.log` after the next one. Evidence: docs/verification/2.5.5.md, "SSH not reachable".
- 🟡 **Screensaver does not start after paused media (reopened).** Checked on the C4: a paused PC film got the screensaver 15 s after the pause. Fixed: pointer motion no longer restarts the paused wait; new setting "After a title is paused" (`pausedIdleSeconds`, 0 = same as "starts after"); BACK while the screensaver overlay is up only ends it; the overlay closes whatever is in front. Not checked: a remote held in the hand, other apps.
- ✅ **Pixel Cleaning quick-menu description: last successful run.** Checked on the C4: "Pixel Cleaning · last completed Dec 11, 11:13 PM · hold OK to move".
- ✅ **Launcher settings: merge Restart and Turn off into one entry.** Power entry with Restart the TV and Turn off the TV. Checked in Chromium and on the C4 screen; Turn off itself not run.
- 🟡 **Quick launcher: remove "Reorganize" and allow free moving** (covers the hold-to-move settings categories and the removed "Reorder categories"). Hold OK picks a category up; ◀ ▶ ▲ ▼ or the pointer moves it; OK saves; BACK puts it back. Checked in Chromium against the C4 backend (the owner's order restored afterwards); seen on the C4 screen.
- ✅ **PC player shows a black screen after exiting media.** Reproduced and fixed on the C4: an empty foreground opens Aurora's PC submenu after 1.2 s; an input in front makes Aurora wait up to 5 s for the player to quit. Evidence section 3.
- 🟡 **Picture mode shows renamed presets (bug).** Fixed: the preset you chose names the picture (`presetId`), or one with the TV's mode. Checked in Chromium with the launcher state set by hand; no Dolby Vision picture was on screen.
- 🟡 **Picture mode: show or hide all presets.** "Show all presets" and Hide / Show in each preset's hold menu. Checked in Chromium against the C4 backend (settings put back); seen on the C4 screen.
- 🟡 **Remote buttons in Quick Settings: picture of the remote.** Checked in Chromium against the C4 backend (Yellow → Nothing → the TV's own) and on the C4 screen. A real press on a remapped button not tried.
- 🟡 **Launcher settings submenus: redesign.** Four designs, chosen in Launcher settings > Appearance > Settings pages: Split view (default), Tiles, Sidebar and Classic (the 2.5.4 look). The owner asked for all designs, so the owner chooses. Checked in desktop Chromium against the C4 backend (each design drawn, the choice saved and reopened, Sidebar arrows, Classic unchanged). Deployed to the C4 (2.5.5); not judged on the TV screen yet. The C4's saved `settingsDesign` was left at `split`.

### New from the owner — 2026-12-10 (Aurora 2.5.3)

Evidence: [docs/verification/2.5.3.md](docs/verification/2.5.3.md). Deployed to the C4 at about 18:25 UTC. The "failed" PC player check (run 48612291607) concluded success; see the 2.5.5 evidence.

- 🟡 **Screensaver in apps without media and after a pause (Apple TV, YouTube).** The reason is now logged (`no screensaver in <app>`); empty pipeline replies count as no media. Idle in YouTube with no media worked on the C4 in 2.5.4 (`idle 60s in youtube.leanback.v4 -> screensaver`); see [docs/verification/2.5.4.md](docs/verification/2.5.4.md) (section 2). Still 🟡: a paused title with the remote held was not checked.
- 🟡 **Turn off the TV** next to Restart (closes open apps first). Built; not run on the TV.
- 🟡 **Caps key** on the launcher keyboard. Checked in Chromium; not checked on the C4 screen.
- 🟡 **Remote buttons page** (all or one, with what each does). Checked on the emulator and in Chromium.
- ✅ **Send a report to GitHub**, and the GitHub side (label `crash-report`, issue template, triage workflow). The 2.5.4 deploy filed a kept report as https://github.com/Kurrokin/aurora-tv-os/issues/2 (the TV keeps reports; `deploy.ps1` files them).
- 🟡 **Launcher updater** for the public repository. Built; no 2.5.3 release exists yet.
- 🟡 **PC submenu transitions** (no PC player menu flash). Built; verify on the C4.
- 🟡 **Next episode button in the PC submenu player bar.** Done in code (`native/pc-next.patch`) for the Torrents episodes Aurora groups from file names (the owner chose "Torrents episodes" on 2026-12-12). GitHub runs: Build 48898239325 ok / Check 48898243013 failed (upstream wall gate: no `Instant::now` in the app layer), fixed in `0ead2ae`; Build 48899829836 ok / Check 48899833171 failed (upstream list-caps gate on a fixed `.take(200)`), fixed in `3305754`; third try Build 48901834623 and Check 48901837824 passed (152 of 152 steps; the two new Rust tests ran). Installed on the C4 (`com.aurora.pcplayer` sha256 `be243011…`). Not yet tried with a real Torrents episode.
- ✅ **Film from the PC submenu returns to Aurora when it ends** (`native/pc-return.patch`). The "failed" check (run 48612291607) concluded success. The `build-bench: FAILED ... TMPDIR` lines are printed on purpose by upstream's self-test `ci/test_build_bench.py`; they also appear in the passing 2.4.0 run 47912760041. The return itself was seen on the C4 on 2026-12-11 (`PC player: BACK passed to the film (open)`, then `nothing in front after com.aurora.pcplayer -> Aurora's PC submenu`).
- 🟡 **SSH reachability** (from 2.5.2): reproduced and mitigated in 2.5.5; see the 2026-12-11 item above.

### New from the owner — 2026-12-09 (Aurora 2.5.2 round, deployed to the C4)

Evidence: [docs/verification/2.5.2.md](docs/verification/2.5.2.md). Version 2.5.2 (`app/appinfo.json`, `tv/release.json`), deployed
to the C4 at about 16:19 UTC with HDMI 3 in front. 81 of 81 Node tests passed on the C4. Everything since commit `72feb0b` is
committed and pushed to GitHub branch `aurora-2.4` on 2026-12-09 at the owner's request.

- 🟡 **"My TV crashed today": root cause found and fixed.** The kernel ran out of memory (`vm.panic_on_oom=1`), so the whole TV
  restarted at 07:41 TV clock. The LG browser on watched.cx held about 950 MB, and the TV tab had been switched to Browser
  mode two minutes before. Fixed in `tv/aurorad.js`: a fresh browser for each watched.cx trip, heavy background apps closed
  first, the browser closed 3 s after the viewer leaves it, and a memory guard every 2 s (critical with the browser in front:
  the browser is closed and Aurora opens with a note). Checked on the C4 except the guard's last resort, which was not
  triggered on purpose. The TV tab was in Browser mode (the owner's choice); since 2026-12-12 the TV tab is browser only (the TV submenu was removed).
  Section 1 of the evidence.
- ✅ **Screensaver 15 s after media is paused, in every app.** Cause: the idle check saw the paused player's decoders as
  playback. Fixed with `pausedIdleSeconds` (default 15, 0 = off). Checked on the C4 in the TV submenu's player, the PC player
  and YouTube (section 2). The launcher's Screensaver help text says so.
- ✅ **"Watch on watched.cx" in the TV submenu's playback settings.** Checked on the C4: the row is in the Playback settings
  menu, and Home returns to the same player (section 3). The look on the screen was read through the page only.
- 🟡 **SSH not answering while the TV is on Wi-Fi.** Reproduced and mitigated in 2.5.5 (see the 2026-12-11 item). Earlier: The TV was off or restarting at about 16:00 UTC.
  With the TV on: Wi-Fi power saving is off, port 22 listens, and the SSH keeper checks every 15 s. The C4 is on Wi-Fi
  channel 60, a DFS channel, which the router can leave when it detects radar. aurorad now logs each connection change
  (`network: ...`), so the next failure shows what the network did. Section 4 of the evidence.

### New from the owner — 2026-12-08, next session (2.5.1 round, deployed to the C4)

Evidence: [docs/verification/2.5.1.md](docs/verification/2.5.1.md). Nothing below is committed yet.

- 🟡 **Audit all launcher code: why loading is slow and why the crashes happen, then optimise.** Done in 2.5.1 (evidence
  section 1): the black screen was the idle screensaver closing every screen under it; it now keeps the screen in place.
  The 2.5.2 round found the crash itself: kernel out-of-memory from the watched.cx browser (see the 2.5.2 block above).
  Cold-start dark dock tiles fixed (icon retry), a screen-size wallpaper copy (loaded at 1.2 s), PC player closed after a
  stopped film, and aurorad logs each app change and launcher error. Home from YouTube accepted in 66 ms, page ready at
  415 ms. Owner to confirm on use: no black screen or Home reload again (no page restart was seen in this session).
- ✅ **Quick Settings from the TV submenu kicks the viewer to the Home screen.** Fixed and checked on the C4 (evidence
  section 2): the drawer opens over the submenu, BACK and the Settings button close only the drawer, and a playing title
  keeps playing under it. Not judged on the screen: the look of the drawer over the submenu (owner to check).
- ✅ **Add the human check to the TV submenu.** Checked on the C4 (section 5): the player keeps "Play on watched.cx" with a
  note that watched.cx may ask to confirm a human and that Aurora does not answer it. Home from the browser returns to the
  same submenu and player, which asks again. The wait shows a seconds count from 4 s. Aurora does not solve the check.
- 🟡 **Stop on the PC player goes to the TV submenu on the Home Screen.** Done and checked on the C4 (section 4): after
  Stop (or BACK on a paused film) Aurora opens its PC submenu, the one the film came from, and closes the PC player.
  Owner to confirm: the PC submenu is the wanted place, since the film starts from the PC tab.
- 🟡 **Fix Home Screen repeated crashes.** Causes found and fixed in 2.5.1 (section 1); the diagnostics are in
  `/tmp/aurorad.log`. No launcher page restart was seen in this session. Owner to confirm on use.
- 🟡 **Cold start under 10 s: not reached.** Measured on a real restart in 2.5.1 (section 7): Aurora in front at 41.9 s
  (62.3 s before 2.5.0). webOS shows its first app at 13 s, so under 10 s is not reachable on a cold start with the files
  available.
- ✅ **PC player reaches Plex on the home network (fixed 2026-12-08).** `tv/plex-route.js` follows the server's home
  address (10.0.0.4 → 10.0.0.5). Films played on the C4 again in the 2.5.1 checks ([section 4](docs/verification/2.5.1.md)).
- ✅ **Watchlist and Search on the C4 (2.5.0).** Hold OK adds and removes; Refresh says "Everything is up to date" in 1.9 s;
  the Watchlist's first card is no longer cut off; Search "overgear" shows both results (2.5.0 addendum).
- 🟡 **Privacy decisions.** Checked read only in 2.5.1 (section 8): `homeprv.lge.com` and `rdl.lge.com` no longer resolve
  (NXDOMAIN), so blocking them changes nothing. `ngfts.lge.com` (an LG platform server) is decided: the owner chose on
  2026-12-12 to leave it unblocked. Consent writes and service masks work on this firmware. Still open: the "Switch off
  everything that tracks me" choice.

### Aurora 2.5.1 — 2026-12-08

Version 2.5.1 (`app/appinfo.json`, `tv/release.json`), deployed to the C4 at about 19:57 UTC. Every deployed file matches the
local build by SHA-256. 80 of 80 Node tests passed on the C4. Everything since commit `72feb0b` is uncommitted on branch
`aurora-2.4`. The TV was left on HDMI 3.

- Checked on the C4: Quick Settings over the TV submenu and over a playing title; the screensaver keeps the screen; Home
  from the watched.cx browser returns to the TV submenu; PC player Stop returns Aurora to the PC submenu and closes the
  player; English captions over Title A S1E10 (Phoenix); cold start at 41.9 s; screen off with SSH reachable.
- Deployed and checked in code or logs, not judged on the screen: screen-size wallpaper, icon retry at cold start, the
  diagnostics in `/tmp/aurorad.log`, and the PC player closed after a stopped film.
- Owner to check: the look of Quick Settings over the submenu and of the player's note (closed: removed with the TV submenu, 2026-12-12, the owner's request); the PC submenu after Stop; Green
  key, Small subtitles and PC-only language choices; a Dolby Vision title; picture-preset editing; the `ngfts.lge.com`
  choice. Kitsune still answers 502 (not rechecked in 2.5.1; Title A S1E11 still has no server).


This is the active open list. It merges the duplicate open items from the older sections below, which remain as history.
Items marked "Merged" were folded into the entry above them. Details of the 2.4.0 work: the section below and
[docs/verification/2.4.0.md](docs/verification/2.4.0.md).

### New from the owner — 2026-12-08, Aurora 2.5.0

Evidence: [docs/verification/2.5.0.md](docs/verification/2.5.0.md). Version 2.5.0 (`app/appinfo.json`, `tv/release.json`).
Deployed to the C4 at about 15:20 and 15:35 UTC; YouTube stayed in front. 78 of 78 Node tests passed on the C4's Node.
Code is not committed yet (everything since commit `72feb0b`). Nothing below has been seen on the C4 screen.

- ⛔ **TV submenu too buggy (a rewrite was allowed).** Closed: removed with the TV submenu, 2026-12-12, the owner's request. Refresh, streams, new episodes and the Watchlist were changed as
  below. Desktop Chromium against the C4's backend only. The submenu on the TV itself was not checked.
- ✅ **Refresh must update all catalogs completely.** Refresh forgets every catalog, title, season copy, AniList count and
  down-provider entry (aurorad and the session), reads every open page again (the one on screen first), then Home, Movies,
  Shows and Anime one after another, syncs the library and looks for new episodes. The rail shows "Refreshing…" and then
  "Everything is up to date". Checked on the C4 in the 2.5.0 addendum: "Everything is up to date" in 1.9 s.
- ⛔ **Not all catalogs or episodes can stream: root cause found, honest limit.** Closed: removed with the TV submenu, 2026-12-12, the owner's request. Watched's TV API offers only Kitsune
  (box) and Phoenix (API) for anime. Kitsune's segments answer HTTP 502 for every episode on every box, so they cannot play.
  Phoenix has only the episodes Watched lists from TMDB, so many current anime episodes answer "This title isn't on watched
  yet". The site plays them through Tanuki and Prism via `/api/vod/access`, which is behind Cloudflare Turnstile. Aurora does
  not bypass that check. Those titles now show "Play on watched.cx" (see the next item). Movies and most regular shows play
  (Phoenix and Vega worked in a sample of 12 titles; Raf for most).
- ✅ **New episodes do not play (Title A episode 11): root cause found.** The site lists S1E11 (aired 2026-12-06), TMDB
  does not have it yet, and Kitsune answers 502, so nothing in the TV API can play it. Aurora now answers in 1.3 s with
  "None of Aurora's servers has this episode yet" and offers **Play on watched.cx** (opens
  https://watched.cx/tv/100001?s=1&e=11 in the TV's browser). Title A S1E10 still plays (Phoenix, 1080p, English captions).
  Checked on the C4 (2.5.0 addendum, 2.5.1 section 5): the message and the button work; the LG browser shows watched.cx's own
  "Verify you are human" check, which Aurora does not answer.
- ✅ **Long-press on a title adds or removes it from the Watchlist.** Checked on the C4 (2.5.0 addendum: "The Odyssey"). Hold OK (or the pointer, 550 ms in the standalone app)
  on any title card. A note says which; saved titles wear a bookmark badge; the Watchlist page's cards leave when removed.
  Desktop check: hold added "The Man with the Bag", a second hold removed it; a short press still opens the title.
- ⛔ **Polish everything.** Closed: removed with the TV submenu, 2026-12-12, the owner's request. Done with the 2.5.0 submenu work: the player's no-source state hides the seek buttons and timeline and
  focuses Play on watched.cx; clearer messages (no server has it, Phoenix at its limit); saved-title badges; Refresh progress in
  the rail; browsing no longer opens Phoenix sessions. The layout was kept (no rewrite was needed for the root causes). Not judged
  on the C4 screen yet.
- 🟡 **Startup over 40 s; the target is under 10 s.** Measured on the C4's boot log (2.4.1 cold start): Aurora in front 62.3 s,
  boot-done 67.6 s. Webos shows its first app (HDMI 3) at 13.1 s, and bootd's rules and LG's input app are read-only, so
  Aurora cannot be first. 2.5.0 keeps a persisted activity (`bootActivity` in `state.json`, id 239 on the C4) that launches
  Aurora at the next cold start; expected about 40 s, not measured. **Under 10 s is not reached and is not reachable on a
  cold start with the files available.** Wake from standby: Aurora in front 0.94 s after the TV became active. A real restart in 2.5.1
  measured Aurora in front at 41.9 s (docs/verification/2.5.1.md, section 7).
- ✅ **PC player Stop question still does not appear: root cause found.** With the themed PC catalog, a short BACK in the PC
  player was turned into STOP by aurorad, which ended the film before the player's "Stop watching?" card could show. Now,
  while a film is open, BACK goes to the player (it asks while playing; a paused film leaves). Checked on the C4 in 2.5.1
  (docs/verification/2.5.1.md, section 4): BACK asks "Stop watching?", and Stop returns Aurora to the PC submenu.
- ⬜ **Privacy decisions (Round 4).** The `ngfts.lge.com` decision is made: the owner chose on 2026-12-12 to leave it unblocked.
  `homeprv.lge.com` and `rdl.lge.com` no longer resolve. Still open: the "Switch off everything that tracks me" choice.

### New from the owner — 2026-12-08, fourth batch (in 2.4.1, deployed)

Evidence: [docs/verification/2.4.1.md](docs/verification/2.4.1.md), "Fourth batch". Code changes are not committed yet
(`app/main.js`, `app/pc-appearance.css`, `app/pc-catalog.js`, `app/themes.css`).

- ✅ **Make the PC submenu match the theme.** Approved by the owner 2026-12-08. The saved PC theme now sets only the layout (columns; Home Theater's library
  rail). Colours and material follow the launcher theme. Aurora layout: neutral dark rail and clear buttons, white focus.
  Glass layout: the rail is the dock's glass lined up with the wallpaper (`.viewGlass`, `placeGlass()`); library buttons and
  the selected library are clear leaves; the blue fallback and the episode panel's blue override are gone. Desktop Chromium
  against the C4's backend and Plex libraries only; deployed at about 14:03 UTC. C4: not captured on the screen (the launcher
  was not running after the deploy and the owner was watching YouTube).

### New from the owner — 2026-12-08, third batch (in 2.4.1, deployed; checked on the C4 where noted)

- 🟡 **Liquid Glass tint "Classic" and None.** Classic is the look before the tints (`glass-tint: rgba(40,40,40,.40)` for
  HDMI, the earlier dock tint elsewhere). None gives the dock, tabs and clock the same tint as Quick Settings. Desktop
  Chromium: the two compared side by side (Classic rgba(40,40,40,.40), None rgba(53,53,53,.50)). Not compared with an
  earlier screenshot.
- 🟡 **Quick Settings blackish see-through (superseded for Quick Settings in 2.5.7).** Over HDMI 3 and other apps the overlay previously blurred a 480×270 capture of the
  screen taken just before it opens (`/glass-shot.jpg`, about 30 ms), so it reads as glass. A protected app captures
  black; the overlay then keeps graphite glass. C4: Quick Settings over HDMI 3 shows the picture blurred behind it.
- ✅ **HDMI shortcuts Liquid Glass option.** Approved by the owner 2026-12-08. Launcher settings > Home & header > HDMI shortcuts: Dark or Liquid Glass
  (the dock's material, lined up with the wallpaper). C4: setting saved; not captured in Liquid Glass on the C4. Desktop
  Chromium against the C4's settings: the Liquid Glass shortcuts shown next to the dock with the dock's material.
- 🟡 **TV settings Liquid Glass "big square box".** A full-height container of LG's settings app (left as LG paints it)
  was painted as glass, which made one large box. Those containers are now skipped. C4: the Picture panel shows glass
  panels over the screen with no big square; the General and Advanced pages were captured in the earlier round.
- 🟡 **Launcher settings look.** Shared rows and panels follow the tint. The Appearance page was captured on the C4. Desktop
  Chromium: every settings page was opened (index, Appearance, Home & header, TV & streaming, Inputs, PC, Quick Settings,
  Apps, Profiles, Screensaver, Privacy, System) and the Hidden apps scroll panel. All are the same glass card with leaf
  rows and a white focus. Scroll panels inside glass panels were squeezed to 280px; fixed in `app/themes.css`.

### New from the owner — 2026-12-08, second batch (in 2.4.1, deployed and checked on the C4)

- ✅ **Input button kicked the viewer to Home.** In Aurora the Input button now opens the picker over whatever is on screen
  (the TV submenu, a playing title, settings) and a second press closes only the picker; before, it closed every screen.
  Over the TV submenu the picker uses the plain glass instead of the wallpaper glass. C4: picker over the TV submenu, then
  the submenu still there after the second press.
- ✅ **Home HDMI shortcuts: dark tint back, faster dots.** The shortcuts are dark again (`rgba(10,10,10,.72)`, glass edge) in the
  Glass layout; the red/green dots are read from the TV as Home starts and whenever Aurora comes back (the TV answers in
  about 20 ms), then every 2 s on Home (was: up to 60 s after coming back, then every 5 s). C4: PS5 red, Streamer and PC green.
- ✅ **Tint colours for Liquid Glass.** Launcher settings > Appearance > Liquid Glass tint (None, Blue, Purple, Pink, Red,
  Orange, Gold, Green, Teal) and Tint strength (Light, Medium, Strong). It colours the dock, tabs, Quick Settings, panels,
  dialogs, settings, the input picker, notes, menus, the TV submenu's Liquid Glass theme and Glass TV settings. C4: Blue on
  Home, Quick Settings and the input picker, then set back to None. Glass TV settings with a tint was not seen on the C4
  (the owner switched Glass TV settings off during the check); a test covers it.

### New from the owner — 2026-12-08 (Aurora 2.4.1, deployed and checked on the C4)

Evidence: [docs/verification/2.4.1.md](docs/verification/2.4.1.md). 75/75 Node tests on the C4.

- ✅ **TV submenu does not show newly released episodes.** Long seasons open by pages of 40 with range pills, episode
  copies last 2 minutes (Refresh reads at once), anime episodes AniList reports as aired are added before TMDB lists them
  ("New"), Continue watching brings a caught-up show back with "New episode", Next episode crosses pages and seasons.
  C4: Title A's page shows Episode 11 "New" after Episode 10.
- ✅ **TV submenu does not open streams.** Watched's new regional box hosts are accepted, a box provider whose segments fail
  is skipped (Kitsune answered 502 for every segment), a server at its stream limit (Phoenix 429) no longer stops playback,
  the player leaves a failing server after three opens. C4: Title D (Vega) and Title A S1E10 (Phoenix, English audio,
  ±10 s seeking) played.
- ✅ **Theme still has a bluish tint.** The C4's theme is Default without a base (Aurora palette, Glass layout): Liquid Glass now
  follows the Glass layout too, and every surface colour is neutral grey. C4 captures: Home, input picker and Quick Settings
  over HDMI 3. The TV submenu keeps the owner's Midnight Cinema choice.
- ✅ **TV settings do not show as Liquid Glass.** aurorad derives glass rules for the C4 settings app's own panels from its
  stylesheet. C4: Settings > Picture opened as translucent glass panels over HDMI 3. (LG's Flutter Quick Settings panel
  cannot be restyled.)
- 🟡 **Finish everything and check everything on the TV.** Done on the C4: the items above, current wallpaper copy, live
  subtitle downloads, idle screensaver, PC player final build installed. Also fixed: Aurora did not stay in front after
  today's cold start (aurorad now checks again); captions never showed on the C4 (now timed by Aurora). Open: the items
  listed under "Not verified" in docs/verification/2.4.1.md.

### New from the owner

- ✅ **Rebuild the TV submenu from scratch.** Done in 2.4.0; fixed and extended in 2.4.1. C4 (2026-12-08): Home rows and
  spotlight, Search typed with keys, a title page with episodes, Featured → Play and episode playback. Watchlist and Refresh
  were not pressed on the C4.
- ✅ **Liquid Glass consistent across the whole launcher**, especially the input picker and the TV submenu. 2.4.1: follows the
  Glass layout too; neutral surfaces. C4 captures of Home, the input picker and Quick Settings (see the 2.4.1 item above).
- 🟡 **Make the launcher load faster on restart and when the TV turns on, and work better; review the code.** Done in 2.4.0 and
  deployed (startup and boot changes, review fixes; see 2.4.0). C4 cold start on 2026-12-08: up about 07:49:40 UTC, aurorad
  listening 07:50:35, Aurora launched 07:50:38 (but HDMI 3 stayed; fixed in 2.4.1). Open: repeated Home presses timed.
- 🟡 **Clock options on the home screen** (another time zone and the temperature) with a matching Quick Settings option. Done in
  2.4.0 and deployed. C4: Quick Settings shows the date and temperature; the second clock is off in the owner's settings, so
  it was not seen.
- 🟡 **Smoother, faster animations,** starting with Quick Settings open and close. Done in 2.4.0 and deployed. Open: judge the
  smoothness on the C4, in the launcher and in the overlay over HDMI.
- ✅ **Quick Settings option for Liquid Glass TV settings.** On on the C4; 2.4.1 paints the settings app's real panels as
  glass (C4 capture of Settings > Picture). The C4's Quick Settings app is Flutter and cannot be restyled.
- 🟡 **Always start on the launcher, never HDMI.** The C4's cold start on 2026-12-08 logged `Aurora opened on boot over
  com.webos.app.hdmi3` but HDMI 3 stayed in front; 2.4.1 looks again and reopens Aurora (`Aurora is not in front after
  power-on`). 2.5.1 restart: Aurora in front at 41.9 s (docs/verification/2.5.1.md, section 7). Open: one wake from standby on the C4.

### Carried open tasks

- 🟡 **Native PC player on the C4.** The final build (run 47912754176, the one the v2.4.0 release packages) is installed:
  the C4's `plxnative` SHA-256 `8b3b38c2…` matches it. Open: check the Stop question, Green key, Small subtitles, saved
  PC-only language choices and unchanged Plex account preferences with the owner.
- ✅ **Release packaging:** the release workflow published v2.4.0 (run 47915636361) with the three web packages, the update
  archive and manifest, and the verified PC player build with its source bundle and provenance (run 47912754176).
- ⬜ **PC player on the C4:** PC resume with the real player (2.3.0), and a Dolby Vision Profile 8 title in the final player.
- 🟡 **Streaming on the C4:** 2026-12-08: a Vega movie and a Phoenix episode played at 1080p, English audio was chosen
  (`en*` of `en`, `ja`), and both ten-second buttons seeked while playing. Open: pointer seeking, the quality menu, and both
  anime audio languages through Kitsune (its segments answered 502 all day).
- ✅ **Input picker on the C4:** the Input button's request showed the picker with inputs within 1.15–1.24 s (five warm runs,
  measured through DevTools, which adds a few hundred milliseconds).
- 🟡 **Quick Settings picture presets on the C4:** a preset added, renamed and removed through aurorad was stored and the owner's
  presets (renamed earlier in Quick Settings: "Darker", "Dark", "Tv", "Game mode") were restored. Open: external picture-mode
  refresh and HDMI connection refresh.
- ✅ **Current wallpaper on the TV:** `startup-wallpaper/current.jpg` matches today's selected daily image (same SHA-256), which
  was applied on 2026-12-08.
- 🟡 **Idle and screensaver on the TV:** 2026-12-08: the saver started after 15 s idle in Aurora and a key press closed it.
  2.5.1: the screensaver keeps the screen in place on the C4 and screen-off with SSH reachable is confirmed (docs/verification/2.5.1.md, sections 3 and 8). Open: paused and active playback. The intermittent SSH hang is still not reproduced. Merged: the 2.2.0 idle item, the restart-idle item
  and the Round 2 screensaver deploy check.
- 🟡 **Live subtitles:** English WebVTT downloads with HTTP 200 on the C4 (backend and launcher page); captions are now timed by
  Aurora, checked inside the C4's launcher. Desktop Chromium through the C4's backend: Title A S1E10 played from Phoenix
  (1080p MP4 relayed by aurorad, English and Japanese audio) and English captions from `app/captions.js` showed over the
  video at 17 s and 21 s. Captions on the C4 are checked in 2.5.1 (docs/verification/2.5.1.md, section 6). Open: Kitsune playback with both anime audio languages.
- ✅ **Emulator regression** with the last backend guards: 68/68 Node tests and the 2.4.0 emulator checks passed.
- ✅ **Boot path on a real TV restart (remote hook):** after the owner's restart at about 20:19 UTC on 2026-12-07,
  `[aurora boot] Started the remote button hook.` was logged at 20:20:15 and Home presses were accepted.
- 🟡 **Privacy (Round 4):** the consent write and service masks are checked on the C4 (docs/verification/2.5.1.md, section 8).
  Decided 2026-12-12: `ngfts.lge.com` stays unblocked (`homeprv.lge.com` and `rdl.lge.com` no longer resolve). Open: the
  "Switch off everything that tracks me" choice.

### Deferred or declined (not open)

- ⏸ Private GitHub TV credential and authenticated on-TV self-update: deferred at the owner's request.
- ⛔ Live TV in the TV submenu: declined, since it needs a signed-in Watched account.

## Aurora 2.4.0 — 2026-12-07

Web packages and backend deployed to the LG C4 at 20:29 UTC with the PC player in front (it stayed). The C4 was used only for
read-only checks and background actions. Evidence: [docs/verification/2.4.0.md](docs/verification/2.4.0.md).

- 🟡 **TV submenu rebuilt** (`app/tv-submenu.js`): same layout and API, composited row and page motion, artwork loaded near the
  screen, session copies of pages, titles and seasons, Home read behind the TV header. Player moved to `app/watched-player.js`.
- 🟡 **Liquid Glass, one material** for every surface (themes.css, streaming.css; `placeGlass` lines up each surface).
- 🟡 **Second clock and temperature** for Home and Quick Settings (21 cities; the fallback table matches Intl for 2026–2028).
- 🟡 **Motion:** Quick Settings 0.22 s in / 0.17 s out; overlay drawer slides in once its window shows; panels and screens fade out.
- 🟡 **Glass TV settings:** Quick Settings button and Launcher settings > Appearance; aurorad bind-mounts styled copies of the TV
  settings app's stylesheets (`tv/tv-settings-glass.js`, 3 new tests). Emulator settings app shown in Liquid Glass; C4 mount
  and unmount verified in the background.
- 🟡 **Always start on Aurora** at a start or wake (`home.opensOnPower`, tested; `powerGuard` for an input that comes up late).
- 🟡 **Startup:** no PC catalog unless chosen, TV header not gated on Watched, idle-time script loading, Privacy screen on
  demand, boot privacy pass at lower CPU priority.
- ✅ 68/68 Node tests on the emulator's Node v20.12.2; every changed file passed `node --check` and the shell scripts `sh -n`.
- 🟡 **Native PC player:** upstream checks pass (run 47912760041) after aligning them in `native/prepare-pc-player.py`;
  build 47912754176 verified; the earlier verified build is installed on the C4 and the final one is queued.

## Aurora 2.3.0 — 2026-12-07

Web packages and backend are deployed to the LG C4. All checks ran only in the webOS OSE 2.28.0 emulator, as the owner asked.
Evidence: [docs/verification/2.3.0.md](docs/verification/2.3.0.md). The C4 was not used for checks.

- 🟡 **Deployed, verified in the emulator only.** TV submenu overhaul, TV submenu playback defaults, faster input picker and
  PC player resume. Installed hashes match the build; `release.json` reads 2.3.0; `/watched-library` answers.
- ✅ Node tests: 64 of 64 passed on the emulator's Node v20.12.2, including the new `test/watched-library.test.js`. Not run on the C4.
- 🔨 **Native PC player build** (Stop question and Green key): build running (run 47860775765). Its result is not known yet.
  The native IPK is not installed; the C4 still has the earlier diagnostic native build.
- ⬜ **Physical checks on the C4** (partly done: Watchlist, Refresh and the PC Stop question in 2.5.0 and 2.5.1, see
  docs/verification/2.5.1.md; the rest is not done; the owner asked for emulator checks only at the time): the new TV submenu layout, search keyboard,
  title pages, Watchlist and Refresh; playback defaults with live streams; input picker button-to-picker time; PC player resume
  with the real player; the native build's install, Stop question and Green key.
- ✅ **Live subtitles on the C4 (2.5.1):** English captions show over Title A S1E10 (Phoenix). Phoenix's subtitle links
  redirect a page's request to a decoy video, so Aurora now reads subtitles through the backend first
  (docs/verification/2.5.1.md, section 6). Kitsune with both anime audio languages is still open.

## New tasks from the owner — 2026-12-07

- 🟡 **TV submenu overhaul.** Superseded 2026-12-07: the owner asked for a full rebuild (see Open tasks). Done in code and deployed. Verified in the webOS emulator; not exercised on the C4.
  - "The site" is `https://watched.cx/tvui`. The TV submenu follows its layout: a left rail (Home, Search, Movies, Shows, Anime,
    Watchlist, Refresh, Back) that widens with labels when focused; a spotlight over the focused title's backdrop (kicker, title
    logo or name, facts, 3-line overview, Play or Resume, More info, Watchlist); titled rows, with rank numbers on Top 10 rows;
    title pages with season pills, episode cards (stills, runtime, progress, Watched) and More like this; Search with an on-screen
    a–z/0–9 keyboard and typed keys, results as you type, and "Popular right now" when empty; a Watchlist page; Continue watching on Home.
  - Refresh reloads the current page past the backend's 5-minute catalog cache and re-syncs the library. Focus stays on Refresh.
  - BACK: from content goes to the rail, from the rail to Home, from Home closes. A title page returns to the page it came from.
  - Decided: live TV is not included. On the site it needs a signed-in Watched account (device code), which the webOS port does not have.
    Streaming themes, remote and pointer focus, seeking, Green and Back in the player are kept.
  - Library: the watchlist and resume positions are stored by `tv/watched-library.js` and aurorad `GET/POST /watched-library` in
    `/media/developer/aurora/watched-library.json` (newer copy wins). Both apps also keep a local copy.
  - Code: `app/watched.js`, `app/streaming.css`, `watched/standalone.js`, `tv/watched.js`, `tv/watched-library.js`.
- 🟡 **Faster input screen.** Done in code and deployed. Cause: the picker's first read waited for its 1.5 s poll while webOS was still
  showing the overlay, and the overlay did not use the cached list. Fixed in `app/features.js` (first read immediately),
  `app/main.js` (overlay shows the last known list) and `tv/aurorad.js` (the Input button starts the EIM read early; the result is
  reused for 0.8 s). Emulator: inputs shown after 1.6–1.8 s before, 0.12–0.21 s after (0.12 s without the cache).
  Button-to-picker time on the C4 is not measured.
- 🟡 **TV submenu playback defaults.** Done in `app/watched.js` and deployed, for the TV submenu player only. The PC player keeps its
  own Small subtitle default.
  - Quality: highest resolution first (fixed renditions ranked by height; Auto and unlabelled sources as fallbacks). The existing
    stall fallback still steps down.
  - Audio: the English rendition when the stream has one (also an in-band English track); otherwise the stream default.
  - Subtitles: on by default. English non-forced tracks first (up to three tried quietly), otherwise the first track, at 50% size.
  - Choices made in the player menu win for that playback.

## New tasks from the owner — 2026-12-07 (second batch)

- 🔨 **PC player exit confirmation.** Done in code: `native/pc-controls.patch`, applied by `native/prepare-pc-player.py` after
  `pc-audio.patch`. A BACK that would end a film that is playing (not paused or loading) shows the card "Stop watching?" with
  "Keep watching" (focused) and "Stop". BACK on the card keeps watching. STOP and a paused film leave at once. Only the ARM TV
  build asks; the host suites keep the upstream one-press exit.
  - Build: the Dec 5 run built the IPK but failed `make check` ("ld: library 'SDL2' not found"). `.github/workflows/pc-player.yml`
    now installs sdl2 and sdl2_ttf with Homebrew, has a 150 min timeout and records a `controlsPatch` hash, which
    `native/package-release.cjs` checks. Build running (run 47860775765); not installed on the C4.
- 🟡 **PC player resume position.** Done in code and deployed. Cause: the retail TV replays an app's previous launch parameters when
  it is relaunched with none, so each return sent `deeplink: Play rk=4134`, which restarted films from Plex's older position.
  Fix: `tv/aurorad.js` `launch()` and `app/main.js` `tryLaunch` send `{aurora:{resume:true}, _t}` with every PC player launch that
  names no title. Verified in the emulator with a stand-in app. Not verified with the real player on the C4.
  The themed PC catalog's short-Back path still sends STOP (immediate exit) by design.
- 🔨 **Green hides the PC player's playback menu.** Done in `native/pc-controls.patch`. GREEN is scancode 487 on the C4 (its
  `libSDL2-2.0.so.0.14.0` maps the colour keys to 486–489; the event log recorded 487). It closes an open player section; otherwise
  it hides the transport when shown and raises it when hidden. It never leaves the film. Build running (run 47860775765); not installed on the C4.

## Home button stopped opening Aurora — 2026-12-07

- ✅ Found the cause: lginputhook's boot script (`/var/lib/webosbrew/init.d/inputhook`) had deleted itself after a failed
  start call during a TV start. The hook was not loaded after the 16:01 boot, so Home had no route to Aurora. LG Home is blocked.
- ✅ Restored it on the TV over SSH without launching an app: started the hook service, which injected into `lginput2`
  and `micomservice`, and recreated its boot script. HDMI 3 stayed in front. Home presses then reached Aurora
  (`Home request accepted` in `/tmp/aurorad.log`).
- ✅ Boot hardening: `init.d/aurora` now checks the hook after every TV start and restores lginputhook's boot script.
  `install.sh` runs the same check (`--inputhook`). 61/61 Node tests passed on the C4, including 5 new ones in
  `test/boot-inputhook.test.js`. Deployed; the installed boot script matches the source, and the deploy reported the hook as loaded.
- ✅ Observed the boot path on a real TV restart: `[aurora boot] Started the remote button hook.` at 20:20:15 UTC on
  2026-12-07, after the owner restarted the TV; Home presses were accepted from 20:20:42.

## Open tasks recorded before the requested upload and deployment — 2026-12-05

This is an in-progress **2.2.0 checkpoint**, not a claim that the whole batch is complete.

- 🔨 Finish the native PC player build and full upstream regression checks at `e496bd6`; install an artifact matching both
  integration patch hashes. The C4 currently has the earlier diagnostic native build, which does **not** contain the local
  audio/subtitle preference write fix. Verify Small subtitles, saved PC-only language choices and unchanged Plex account preferences.
- ⬜ Play the identified Dolby Vision Profile 8 library title in the final PC player and verify the TV's actual playback pipeline.
  Auto is present in the diagnostic player's settings; that alone is not decoded Dolby Vision proof.
- ⬜ Verify the new resolution choices on the physical TV, including both anime audio languages and pointer/button seeking.
  OSE live-stream resolution, audio selection, seeking and Green/Back evidence is already saved.
- ⬜ Complete end-to-end picture-preset add/rename/remove checks, external picture-mode refresh, and HDMI connection refresh.
  Retail LG hardware behavior must be checked on the C4; controlled OSE renderer responses cannot prove it.
- ⬜ Check the final input/PC Liquid Glass screens and the native Settings entry. The themed PC catalog retains its layout.
- ⬜ Measure a real restart and repeated physical Home presses. OSE renderer startup and four warm app-manager launches passed;
  these do not measure a TV power cycle.
- ⬜ Verify the separate current-wallpaper file is replaced correctly on the TV, and retain the existing 7 AM daily schedule.
- ⬜ Exercise idle browsing, paused/active playback, saver dismissal and screen-off with SSH still reachable. The intermittent
  hung SSH failure has not been reproduced; bounded watchdog recovery is covered by automated tests.
- ✅ Uploaded source checkpoint `0f5f8cc` and deployed all three 2.2.0 web packages plus the backend. Final C4 preflight passed
  56/56 tests. Installed app/backend hashes and staged Home match the candidate; HDMI 3 and idle 15 seconds were preserved.
  Deployment proof is saved in `docs/verification/2.2.0/deployed-checkpoint.json`.
- ⬜ Repeat the emulator tests with the last two backend guards and finish the separate hardware/native checks above.
- 🟡 Finish native-source-matched release packaging and exercise the GitHub release workflow after the final native build passes.
- ⏸ Private GitHub TV credential setup and authenticated on-TV self-update are deferred by the user's “skip for now” instruction.

## PC player, launcher performance and update delivery

- 🟡 Show the anime stream's advertised resolutions in Quality. OSE played Title A E2 at 1080p, 720p, 480p and 360p
  with English and Japanese, then passed seeking/Green/Back. Physical-TV streaming deployment remains pending.
- 🔨 Add the Plex settings to the PC submenu and isolate their effect to the PC player.
- 🔨 Default PC player subtitles to Small and retain the native Dolby Vision Auto engine. Native checks and TV validation underway.
- 🟡 Rename the Aurora PC submenu player to **PC player**. Separate native package installed for diagnostics.
- 🟡 Add, remove and rename Quick Settings picture-mode presets; save the selected mode and backlight independently.
- 🟡 Apply Liquid Glass materials to input and PC surfaces while preserving their layout rules. Merged into Open tasks (Liquid Glass).
- 🟡 Remove the connecting caption in the native player and loading caption in the themed PC entry.
- 🟡 Load the launcher first, then prepare PC/TV assets and catalogs, keeping their header actions disabled until preparation settles. Merged into Open tasks (launcher speed).
- 🟡 Add one fixed current-wallpaper copy in `startup-wallpaper/`, replacing it atomically when the selection changes.
- 🟡 Poll the open input picker and management list; suspend their requests when hidden. The picker part is extended by "Faster input screen" (2.3.0, above).
- 🟡 Refresh Quick Settings picture state while the picture panel is open, including when the drawer is closed.
- 🟡 Launcher updater UI and private GitHub release pipeline are implemented. The user deferred the TV-only credential;
  authenticated on-TV self-update is consequently deferred, not a deployment blocker.
- 🟡 Detect a listening SSH service that stops answering and recover only its verified Homebrew parent after three failures.
  Automated recovery tests passed; the intermittent physical failure has not been reproduced.
- 🔨 Restart idle timing during playback; confirm empty media twice in browsing apps. Physical screensaver checks remain pending.
- 🟡 Defer catalog preparation and share picture-preset state and updater installation paths. OSE Home became visible before
  deferred catalog requests; four app-manager launches reused the live document. Physical restart timing remains pending.
- ⬜ Verify the completed version in the emulator and on the TV, check regressions, upload to GitHub and deploy.

## 2.1.1 physical TV playback and audio correction

- ✅ Compared the pre-2.0 source, found the missing dual-audio request and changed anime source priority.
- ✅ Played Title A S1E1 and S1E2 and Title B S2E6 and S2E7 in the installed LG C4 app and webOS emulator.
  Switched each episode between real Japanese and English audio. Native TV track states and independent audio decoding confirmed the selections.
- ✅ Fixed native HLS delivery, premature pointer-capture cancellation and stale seek acknowledgements on the C4.
  Verified both pointer drag directions, both ten-second buttons during playback, Green and Back.
- ✅ Checked concurrent episode resolution, captions, TV/movie media and byte-identical MP4 seeking data.
  All 49 Node tests passed on the LG C4 and in webOS OSE.
- ✅ Deployed all three 2.1.1 packages, refreshed the staged Home copy, saved traces and display captures,
  and restored the original idle setting and HDMI 3. [Verification evidence](docs/verification/2.1.1.md)

## 2.1b TV streaming and audio

- ✅ Restored the signed Kitsune routes through Watched's current host. The installed webOS emulator played both reported
  Title A episodes and both reported Title B episodes. FFmpeg decoded video and Japanese AAC from each live source.
  The deployed LG C4 backend fetched the media data for all four.
- 🟡 Verified a bilingual HLS fixture in webOS and confirmed playback resumed after selecting English and Japanese.
  English audio for the four reported Watched streams remains unverified because the inspected streams supplied Japanese.
- 🟡 Checked catalog navigation, Back to the episode list, Green, both pointer drag directions, both ten-second buttons
  during playback and recovery from a provider's HTTP 404. [Verification evidence](docs/verification/2.1b.md)
- ✅ All three `2.1.0` packages deployed and installed on the LG C4 after 46 passing Node tests. HDMI 3 stayed in front.

## December 5 TV tab API reapplication

- ✅ Redeployed Aurora 2.0.4 and reapplied **Watched in Aurora** to the TV tab with HDMI 3 in front.
- ✅ Verified Home, TV, Movies and Anime catalogs from the deployed backend and fetched media bytes for a TV episode,
  a movie and an anime episode.
- ✅ Repeated the requested TV deployment and confirmed the three installed packages, streaming file hashes and representative streams.
- ✅ The 2.0.4 reapplication reproduced the Title A failure when the former Kitsune hostname stopped resolving.
  Aurora 2.1b restored playback through Kitsune's current host.

## Deployed 2.0.4 anime provider fix

- ✅ Reproduced the missing source for Title A season 1, episode 2 and added the signed Kitsune provider route.
  The deployed backend resolved two HLS sources and 13 subtitle tracks. The TV fetched a stream segment and a WebVTT subtitle.
- 🟡 Played the episode in the installed webOS emulator app and verified six seeks, including both ten-second buttons
  during playback.
- ✅ All 43 Node test entries passed on the LG C4. All three 2.0.4 packages were rebuilt and redeployed. HDMI 3 stayed in front,
  and the MP4 seek relay still served a Vega movie.

## Deployed 2.0.3 Watched streaming seek fix

- 🟡 Reproduced the streaming seek failure with a real Watched TV episode in the installed webOS emulator app.
  The native player reported an unknown duration and emitted no seek completion.
- 🟡 Verified seeking outside the initial buffer, seeking backward, and both ten-second buttons against the same
  Watched episode through the new byte-range relay. Repeated the seek checks with a real Anime episode and verified
  both ten-second buttons during playback.
- ✅ Ran all 41 Node test entries on the LG C4 and deployed the three 2.0.3 packages with HDMI 3 in front.
  Byte-range requests for deployed TV, Movie and Anime streams matched their provider bytes exactly.

## Deployed 2.0.2 after checkpoint 2.0

- 🟡 Reproduced the timeline drag failure in the installed Aurora 2.0.1 launcher inside webOS OSE. The video stayed at 10 seconds
  and the browser emitted no seek completion event.
- 🟡 The timeline now follows the captured pointer, previews during the drag and commits on release.
  Verified forward and backward dragging, timeline clicks, both on-screen ten-second buttons and D-pad seeking in the installed
  2.0.2 launcher inside the emulator. Twelve native seeks passed against a real MP4, including both ten-second buttons while playing.
- ✅ Installed all three 2.0.2 packages on the LG C4 and matched the deployed code to the release. The backend answered,
  HDMI 3 stayed in front, and all 39 tests passed on the TV.
- 🟡 Confirmed Green and both Quick Settings widths in the installed emulator apps, and Screensaver toggling
  with simulated Luna and input-hook events. The 7 AM scheduler passed clock-controlled tests, and the TV reported
  the December 4 daily wallpaper as applied.
- **Total after checkpoint 2.0** — 4 bugs fixed and 2 performance improvements across 2.0.1 and 2.0.2.

## Deployed 2.0.1 after checkpoint 2.0

- ✅ Fixed the stale daily marker and verified that the deployed TV now serves the December 4 daily wallpaper.
- 🟡 Fixed mixed-width tile reordering and the Green-hidden playback bar reopening after playback recovered. Verified both in Chromium.
- 🟡 Reduced DOM work by preserving unchanged Quick Settings shortcuts and skipping repeated playback timeline and label writes.
  The Chromium checks verified that shortcut elements were reused and that 20 identical playback events produced zero control-bar DOM mutations.
- ✅ Installed all three 2.0.1 packages with HDMI 3 in front. All 39 backend tests passed on the TV and inside the webOS OSE emulator.
- **Count after checkpoint 2.0:** 3 bugs fixed and 2 performance improvements.

## Deployed checkpoint 2.0

- 🟡 Verified pointer click and drag seeking, both ten-second buttons and the Green playback bar toggle in Chromium.
- 🟡 Verified the Fireworks toggle with mock Luna and remote input, and full-width and half-width Quick Settings
  tiles in Chromium.
- 🟡 Verified that the daily wallpaper changes at 7 AM local time, uses a same-day regional fallback and retries
  late feeds in clock-controlled tests. The next real 7 AM rollover has yet to occur.
- ✅ Verified the three 2.0.0 packages and the running backend. All 38 Node tests passed on the TV. HDMI 3 stayed in front.
- ✅ Pushed the `v2.0.0` checkpoint tag to GitHub. The 2.0.1 section records the work that followed.

## Deployed package version 1.18.5

- ✅ Integrated the Watched browse and playback-server endpoints from the supplied API. The deployed backend
  returned a playable video source for a sample selected from each of Home, TV, Movies and Anime.
  Chromium decoded video frames from the four samples.
- ✅ Installed the large and small Pixel Cleaning shortcuts. Verified the last completion timestamp on the TV and the
  confirmation actions in Chromium. Earlier activation history is unavailable, and future activations can be recorded.
- 🟡 The native Pixel Cleaning start and completion sequence still needs physical verification when the TV is free.
- ✅ Verified all three packages and ran the 37 test entries on the TV. Installation left Prime Video in front.

## Deployed package version 1.18.4

- ✅ Installed the three packages and verified the backend, live catalogs and Netflix foreground. The 35 test entries
  passed on the TV.
- 🟡 Added **Cancel sleep timer** to the picker and the Sleep tile's hold menu. Checked cancellation with Chromium and mock Luna.
- 🟡 Changed the themed PC catalog's entry to **Settings** and provided access to the native app's gear.
  The installed PlxNative release has no direct Settings link.
- 🟡 Routed short Back from a movie opened in the themed PC catalog back to its saved library and focus. Chromium and
  mock Luna passed. A physical Plex title and remote have yet to be used for this check.
- 🟡 Enabled webOS keep-alive for Aurora and deferred streaming assets until TV opens. Checked the relaunch and lazy loading in Chromium.
- ✅ Added live Watched TV, Movies and Anime categories. The deployed backend returned titles in all three.
- 🟡 Added playback stall detection and quality fallback with position restoration. Chromium passed the controlled stall test.
- ✅ Fixed the stale Aurora listener that blocked a backend restart during deployment. Verified a single healthy daemon afterward.

## Deployed package version 1.18.3

- ✅ Blocked unsolicited Live TV launches through webOS and removed the blocked target from Aurora's app list.
  Verified the SAM block and preserved HDMI 3 through deployment.
- 🟡 Removed background Home launches, guarded automatic fireworks against ambiguous playback state and HDMI aliases,
  and closed stalled fireworks windows. Made Screen off a single panel-only request. Browser and mock Luna checks passed.
- 🟡 Added recovery for the configured Homebrew SSH listener and verified SSH access after deployment. The screen-off
  and screensaver recovery paths passed controlled tests. The previous intermittent lockout remains unobserved on the TV.
- ✅ Installed all three Aurora packages and checked the recovery files. All 34 Node test entries passed on the TV.

## Deployed package version 1.18.2

- ✅ Disabled the PlxNative splash and spinner. Verified both flags in webOS and matched the installed binary to the
  official release.
- 🟡 Added the saved PC appearance in Launcher Settings. Checked both PC launch paths in Chromium.
- 🟡 Reused the running Home page, coalesced Home requests, deferred the UHD paint, and fixed short and long dock presses.
  Added backend recovery from a separate copy and started the supervisor ahead of privacy work.
- 🟡 Routed the sleep timer and immediate power action to shutdown. Verified timer cancellation and the immediate action
  with Chromium, and both shutdown reasons with mocked Luna.
- ✅ Added six small Quick Settings toggles. Verified that the six retail service units for the five features are
  masked and stopped, and that Optional webOS services remains on.
- ✅ Installed and verified the three Aurora IPKs, daemon and recovery copies. Ran all 32 Node test entries on the TV.
  HDMI 3 remained in front for the final deployment.
- 🟡 Downloaded the webOS OSE emulator launcher. Browser and mock Luna verification passed. Physical shutdown,
  cold-start timing and native playback still need a live TV session.

## Deployed package version 1.18.1

- ✅ Replaced the PC header's embedded library and player with the full PlxNative 0.10.1 app. Checked the installed native
  binary against the official release and confirmed the new PC header in both deployed Aurora launcher packages.
- ✅ Deployed the launcher, overlay, Watched package and daemon over SSH. YouTube stayed in front.
- 🟡 Restart the screensaver countdown on app, input and power changes. Verify the same foreground before and after the
  playback probes. Keep HDMI and other live inputs excluded, and dismiss fireworks without relaunching the app underneath.
- 🟡 Recover Plex from a failed connection or a stale server token. Recheck the configured PC route on wake, during recovery,
  and after a network-interface change. Exercise route and token recovery with local fixtures.
- 🟡 Clear stale blackout and fireworks state on relaunch and recover from invalid cached launcher data.
- 🟡 Select the configured market's daily Bing wallpaper at 06:00 TV time. Retry late feeds and catch up after standby.
  Preserve manual picks for the rest of the day and keep gallery rotation available.
- 🟡 Repair the early Home launch command and protect the current app or input during boot and wake. Coalesce app and input
  requests, skip redundant wallpaper copies and stream image files off the daemon's main thread.
- ✅ Ran all 29 Node test entries on the TV and checked the Chromium launcher and mock Luna flows on the PC.
- ⬜ Verify native Plex playback, physical app and HDMI transitions, and actual cold-boot timing when the TV is free.

## Deployed release Aurora 1.3

- 🟡 Reworked wheel and D-pad scrolling across the catalog, search and playback settings in the launcher and standalone app.
- 🟡 Exercised a 16-shelf catalog with rapid wheel and key input, focus restoration and reduced motion. Live desktop
  playback, seeking and the Settings gear passed in both entry points.
- ✅ Verified all three `1.18.0` packages and matching installed motion scripts. HDMI 3 remained in front.

## Default theme

- ✅ Captured the current appearance, copied the UHD wallpaper, deployed under the existing `1.17.0` package version, and
  selected Default. Verified the saved settings and identical UHD image on the TV.
- 🟡 Added long-press copying from Aurora or Liquid Glass. Desktop remote-style navigation verified the picker and
  confirmed Default kept its snapshot settings after copying.
- ✅ Ran the read-only TV audit after deployment and recorded the privacy settings, running services, and public-socket sample.

## Deployed release Aurora 1.2

- 🟡 Redesigned the launcher and standalone streaming catalog and player with featured titles, poster rows and streamlined controls.
- 🟡 Hid native scrollbars on the catalog, searches and playback settings. Desktop checks covered programmatic wheel scrolling and D-pad focus.
- 🟡 Added independent Aurora, Liquid Glass and Midnight Cinema streaming themes and a Match overall theme setting.
- ✅ Verified all three `1.17.0` packages and matching streaming stylesheets on the TV. HDMI 3 remained in front.

## Aurora 1.1 checkpoint

- 🟡 Added Live TV as an OS Settings TV-tab target. Desktop testing checked the native app ID.
- 🟡 Added random selection to the small Wallpaper shortcut and a manual gallery refresh.
- 🟡 Imported 50 verified 4K Bing images across eight regions in a live check. Automated tests cover favorite retention,
  eviction, persistence, permanent removal and rotation after restarting the service.
- 🟡 Added wallpaper categories, favorite and removal actions on hold, and rotation with interval, category and random order.
- 🟡 Added the appearance reset and long-press resets for visual settings. Desktop checks confirmed unrelated TV and rotation
  preferences survive a restore.

## True 1.0 checkpoint

- 🟡 Grouped launcher settings into reorderable categories and added Aurora and Liquid Glass overall themes.
- 🟡 Added three HDMI picker themes and Liquid Glass sizing. Home keeps HDMI 1–3 visible with cable and power indicators.
- 🟡 Added Apps hide and restore, surfaced deletion for removable apps, and added **Close all** to Recently opened.
- 🟡 Removed PC Home and Continue, and cleared background art from grouped Torrent episode lists.
- 🟡 Reworked Watched seeking and remote navigation across the transport buttons. Desktop playback of *Metropolis* exercised both seek directions.
- ✅ Completed the read-only audit after the True 1.0 checkpoint. Confirmed the LG ACR and upload settings, checked
  running services and boot scripts, and sampled internet sockets for 50 seconds. See the audit summary in HANDOFF.md.

Releases below this checkpoint retain their original version numbers as beta builds.

## Deployed release v1.14.1

- 🟡 Verified the YouTube Home label in a desktop browser using the TV's installed app and dock data.
- 🟡 Routed the Magic Remote Input button to the HDMI-only picker. Desktop checks covered HDMI ports without a
  signal, Back in Quick Settings and the standalone overlay, and keeping inactive shortcuts visible on Home.

## Deployed release v1.14.0

- ✅ SAM blocked LG Home persistently and the installed Aurora launcher remains available.
- ✅ Aurora opened automatically after a full restart and after waking from Active Standby. On the cold boot it became
  visible at roughly 121 seconds. The stock Home launch was rejected after reboot. The Home command opened Aurora from HDMI 3.
- ✅ The installed interface hid and restored a large tile and opened the Wallpaper gallery on the second OK press.
  Desktop checks also covered Left and Right cycling during adjustment.

## Deployed release v1.13.0

- ✅ Restart is the last item in Launcher Settings. Launcher Settings stayed inside the Quick Settings overlay over HDMI 3.
  Holding Screen Off opened the restart confirmation. Confirming it restarted the TV.
- ✅ The TV booted to HDMI 3 with zero visible Home events in the boot log. Aurora took over the Home identity in the background.
- ✅ Aurora routed an Original-quality Dolby Vision Profile 8 MKV to PlxNative. The TV reported Dolby Vision during playback.
  HDMI 3 was restored, and the microphone button's `ignore` binding remained in place after the reboot.
- 🟡 The six PC themes, header visibility, individual and inactive HDMI visibility, and large quick shortcut visibility passed
  desktop checks. Wallpaper cycling and opening the gallery with its tab hidden also passed on desktop.
- 🟡 The TV tab can launch the full installed PlxNative client for Plex libraries. Watched uses Aurora's webOS player.

## Release v1.12.0

- 🟡 Aurora Streaming uses poster shelves and a remote-navigable player settings menu. Desktop Chrome played, paused and
  sought in *Metropolis* and loaded a subtitle. Server, quality and audio choices depend on availability for each stream.
- 🟡 PC playback has separate controls, saved defaults, subtitle sizes from 25% to 125% and named presets. Desktop and
  backend checks cover loading text subtitles without refreshing the video and grouping Torrent episodes.
- 🟡 A short Back press on Home opens Recently opened. SmartTube shows as YouTube in the Home dock. Quick Settings
  refreshes its mode list when the range changes. Media state checks recognize inactive Netflix pipelines.
- 🟡 The build has a deploy switch for the microphone binding. TV deployment and hardware checks are pending SSH access.

## Release v1.11

- ✅ Standalone Watched opened its own catalog and played, paused and sought in *Metropolis* on the TV.
- 🟡 Warm HDMI-to-Home captures showed the wallpaper immediately. A Home restart could still produce black frames.

## Release v1.10.1

- ✅ Backed up original firmware Home and the duplicate Aurora package on TV and PC, with matching SHA-256 digests.
- ✅ Kept Aurora under `com.webos.app.home` and uninstalled `com.aurora.launcher`. Future deployments update the retained
  Home files directly. The original LG Home remains in read-only firmware and is replaced in the active Home entry.

## Release v1.10.0

- 🟡 Watched in Aurora opens the catalog, search, season picker and player from the TV tab. A desktop check played
  *Metropolis* through the live API and verified pause, forward and backward seeking, and Back to the selected poster.
  Installed all three packages and backend over SSH. HDMI 3 stayed on screen. The backend loaded ten Watched collections.

## Release v1.9.1

- ✅ A red-button press with the Magic Remote aimed at the Samsung HW-F450 woke the soundbar. The deployed Power handler logged
  the press and LG's acceptance. The round Soundbar power shortcut uses the same handler and passed the browser check.
- Installed over SSH while HDMI 3 remained on screen. The first remote software test did not wake the soundbar. The TV reported
  no connected IR-blaster cable and no active Magic Remote connection during diagnostics.

## Release v1.9.0

- 🟡 Apps → hold OK includes **Uninstall app** for removable apps and asks for confirmation. The browser smoke test verified
  cancel and confirm against mocked app data. No installed TV apps were removed.
- 🟡 **PC player** settings lets users choose Aurora or PlxNative. Aurora includes playback controls, audio and subtitle tracks,
  subtitle size, quality, and screen fit. The Plex fixture checks and browser launcher smoke checks passed.
- 🟡 **TV tab** settings offers Browser or an installed webOS app. The supplied Fire TV API describes protected playback and
  does not provide authorization for Aurora.
- 🟡 The red button and Quick Settings Soundbar tile switch optical audio. The installer updated the red binding alone and the TV
  reported active optical audio afterward. Physical soundbar wake and standby were not tested.

## Release v1.8.5

- 🟡 Game Optimizer beside Sync PC updates LG's native switch and the picture preset on supported inputs. The shortcut and Dashboard
  use the same native state. The installer left HDMI 3 on screen. No functional test was run.

## Release v1.8.4

- 🟡 Automatic screensaver covers Aurora and other foreground apps once the TV reports that media is idle, paused or stopped.
  HDMI is excluded. Dismissing the screensaver overlay reveals the running app without relaunching it.
- Installation completed with HDMI 3 still in front. Playback and dismissal were not tested in this deployment.

## Release v1.8.3

- 🟡 The idle screensaver supports Aurora Home and idle YouTube. The guard skips foreground HDMI and active media, and accepts a
  background HDMI receiver behind Aurora. Quick Settings → Fireworks includes a zero-firework black screen.
- 🟡 The Glass header and dock are smaller. The moving home clock was removed, and Quick Settings shows the date and temperature
  beside the time. Do Not Disturb can be added in Aurora settings → Quick settings buttons.
- The owner requested deployment without testing this release. Installation completed with HDMI 3 still in front.
- ✅ Verified on v1.8.2 that Dashboard uses the current input's real Game Optimizer state, opens the native Game Dashboard when on,
  and opens LG's Game Optimizer panel when off.
- ✅ The TV has a persistent Plex host route through the LAN router. A launcher-selected episode played in PlxNative directly at
  original 1080p with the profile's existing English audio preference.
- 🟡 Both Watched shortcuts use LG Web Browser's existing Watched session. The signed-in catalog loaded without an API key.
  Playback and seeking remain unverified in the browser.

## Release v1.8.0

- ✅ Recently opened renders over HDMI or another app. The TV stayed on HDMI 3 while the overlay opened and closed.
- ✅ Quick Settings focus scrolls within the drawer. The TV viewport stayed at horizontal offset zero when the drawer opened.
- ✅ Watched opens its full-screen TV page without an address bar. The player displayed 10-second forward and backward controls.
- 🟡 The sampled Watched streams did not start during testing, so time jumps and playback smoothness are unverified.
- ✅ PC playback opens the selected title in the installed PlxNative player using its documented launch link. On-TV playback and
  the native playback controls were observed. A cold launch initially timed out connecting to the server and playback worked
  on retry. The PC's LAN address is still unreachable from the TV.

## Release v1.7.0

- ✅ Implemented and deployed the six requested engineering tasks. The critic review is in [docs/REVIEW.md](docs/REVIEW.md).
- ✅ Automatic fireworks require Aurora in front and idle media pipelines. YouTube and browsers keep their own idle behavior.
- ✅ Quick settings uses a reduced overlay startup with immediate rendering and a transparent background.
- ✅ The larger Picture mode tile cycles available modes with ◀ ▶. Advanced picture settings uses LG's AddOptions route.
- ✅ Remote remapping is opt-in through deploy.ps1 -RemoteButtons. A normal deploy preserves the installed bindings.
- ✅ Fixed the critic's asynchronous library, playback, Privacy focus and service-persistence findings.
- ✅ User declined the historical debloat plan and chose to keep the installed apps.
- ✅ TV smoke checks confirmed Home, Apps, Wallpapers, PC posters, picture cycling, LG Advanced Settings, overlay rendering over
  HDMI 3 and the Watched TV interface opened through the header. Plex playback advanced past 27 seconds without fireworks.
- ✅ Cold-launch parameters are handled after feature modules load, including opening PC directly.
- 🟡 TMDB search and Cinema Mode need the user's own key, currently absent. Watched streaming sources and every physical remote
  button have not been exhaustively tested.
- 🟡 A separate 15-second idle check was interrupted by app switching. The user's original Never setting was restored.
- 🟡 Plex LAN throughput depends on the home network. The existing relay path remains available.

## Historical record

The rounds below preserve the status reported at the time. Later rounds supersede earlier implementation and deployment notes.
The current release summary above is the active task status.

## Round 1 (original request)

- ✅ Channel ▲/▼ → brightness ±5
- 🟡 LIST (left of 0) → screen off that stays off in every app incl. YouTube (bound, not pressed yet)
- ✅ Alexa → brightness 0 (press again restores)
- 🟡 LG Channels (1043) → Eco picture mode (bound, not pressed yet)
- 🟡 Movies (1083) → fireworks screensaver (bound, not pressed yet)
- ✅ Launcher that looks like the user's screenshot (clock, date, weather, app dock)
- ✅ Daily Bing wallpaper
- ✅ Long-press OK on an app: Open / Move / Remove / Add apps
- ✅ Home button opens Aurora; Aurora opens at boot
- ✅ Screensaver after 15 s idle, never during video, HDMI or live TV
- ✅ ACR / ad hosts blocked (HDMI untouched). User should still turn off **Live Plus** in the TV menu.

## Round 2 (2026-11-26)

- 🟡 **[HIGH]** Screensaver popping up when switching screens and ignoring the remote
  - ✅ backend: own fireworks + `returnTo`, idle reset on app switch, lginputhook log as activity signal
  - 🟡 `app/main.js`: any key / click / wheel during fireworks relaunches `returnTo`
  - ⬜ deploy + verify: idle 15 s in another app → fireworks; press any key → back where you were
- 🟡 No brightness toast from the remote buttons
- 🟡 Eco button toggles back to the last non-Eco picture mode
- 🟡 Weather in London
- 🟡 Everything smaller; clock moves every 2 minutes
- 🟡 New look from the reference video (v1.1.0; tested in desktop Chromium only)
  - ✅ markup, styles, spatial focus navigation, long-press OK, control center, Apps and Wallpapers views
  - ✅ `index.next.html` is now `index.html`
  - ⬜ deploy, then run the TV checklist in HANDOFF.md
- 🟡 Wallpaper swap backend (`POST /wallpaper`, `GET /wallpapers`)
- 🟡 **Debloat**: script written (`tv/debloat.sh` + `tv/debloat.conf`), tested on a fake filesystem only, **never run on the TV**
  - ⬜ run `debloat.sh plan` on the TV and review the matches
  - ⬜ **user approves the list**
  - ⬜ `debloat.sh apply --yes`, reboot, check that everything still works
  - User apps in the list (backed up to `/media/developer/aurora/backup/`, then uninstalled): Apple TV, Disney+ (two copies),
    PlxNative, Watched Stream, Homebrew Channel Updater
  - Built-in LG apps (hidden with a bind mount, reversible): ad overlays, `aipromotion`, `sportsalarm`, `store-demo`, `sync-demo`,
    `helpandtips`, `homeoffice`, `seniorhome`, `kidshome`, `livedmost`, `liveginga`, `crb`, `masterbrand`, `lifeonscreen`,
    `sportsteamsettings`, `homeconnect`. "Food-delivery overlays" are **not** in the list: their app IDs aren't known.
- ⛔ Movie/TV search header playing from watched.cx (unlicensed streaming). Offered instead: search that opens Jellyfin / official apps.

## Round 3 (2026-11-27)

All 🟡: tested in desktop headless Chromium against a fake TV and a fake TMDB, **not on the TV**.

- 🟡 HDMI shortcuts above the app bar (PS5 / PC / streamer icons, hold OK to change or hide)
- 🟡 Themes: Classic and Glass (from the reference video)
- 🟡 “hello” greeting, new control center, Wi-Fi list, volume and picture panels
- 🟡 Sleep time picker, Do Not Disturb, notification banners
- 🟡 Profiles, recent apps (hold BACK), Aurora settings
- 🟡 Search, content shelf and Cinema Mode (need the user's TMDB key: `tv/TMDB_KEY.txt`)
- 🟡 Backend refuses requests from ordinary websites
- ⬜ deploy and run the TV checklist in HANDOFF.md (items 8-13 are new)

## Round 4 (2026-11-27): privacy, debloating and ad & telemetry blocking ported from Glasshouse (MIT)

Source: https://github.com/rorygallagher2024/glasshouse. Credit and license: `THIRD_PARTY_NOTICES.md`. Details: `docs/PRIVACY.md`.
All 🟡: 27 unit tests pass (in-memory filesystem, fake settings service) and the Privacy screen was driven in a browser against a mock
backend. **Not deployed, not run on the TV** (the TV was off / unreachable when this was written).

- 🟡 Ad & telemetry blocker: Glasshouse's host lists with regional names, written in place over `/etc/hosts`, kept in step in app sandboxes,
  Homebrew Channel's update-block lines preserved, optional `hosts-custom.txt`. On by default. Replaces the 20-name v1 list.
- 🟡 Privacy switches: ACR (Live Plus + the consent flags the ACR client names), consent flags, Limit ad tracking, LG's on-screen ad and
  diagnostics-upload settings (uploads are put back if the TV re-enables them), one "switch off everything that tracks me" action
- 🟡 Background-service debloat: telemetry / promotion daemons held down with runtime masks, nothing deleted, nothing off until chosen
- 🟡 Privacy & ads screen in Aurora settings (`app/privacy-ui.js`) and `privacyctl.sh` for ssh
- 🟡 `debloat.sh` refuses to touch Glasshouse's core-app list (+ system shells)
- ⬜ Deploy, run the checklist in `docs/PRIVACY.md`, then decide whether to use "Switch off everything that tracks me"
- ⬜ Check on the TV that the consent write and the service masks work on this firmware (never seen there)
- ⬜ Decide about `ngfts.lge.com`, `homeprv.lge.com`, `rdl.lge.com` (v1 blocked them; Glasshouse treats them as platform servers). They can go in `hosts-custom.txt`
- ⛔ Glasshouse's "Everything" blocker tier: it blocks the server the TV's clock comes from and needs a clock-sync wait. Not ported.

## Round 5 (2026-11-28)

- ✅ **Recent apps on hold BACK in every app**: aurorad reads lginputhook's log as it grows (press/release of 412) and opens Aurora
  with `{recents:true}` after 650 ms held. Checked on the TV (the user's own long presses and injected ones; a short BACK does not open it).
  Side effect: the app in front also gets that BACK. In Aurora, BACK now acts on the press (no more waiting for the release).
- ✅ **Recent apps follow the theme**: Glass = frosted card over the wallpaper, Classic = dark full screen. (Browser mock + TV launch path.)
- 🟡 App Store in the launcher: LG's Content Store (`com.webos.app.discovery`, titled “Apps” by LG) is shown as **App Store**, first in the Apps view with the Homebrew Channel, and in the default dock.
- ✅ Reapplied after the user temporarily removed root (it wiped `/media/developer`): backend, launcher, lginputhook + button bindings, boot scripts. See HANDOFF.md.

## Round 6 (2026-11-27), v1.4.0, deployed

- ✅ **LG's Home replaced by Aurora** (`tv/home.js`, method from Glasshouse): bind mount over `com.webos.app.home`, sam reread with
  block + release (webOS 11.2 needs `forceBlockSystemApp:false`). On the TV: sam reports Home as web/`appCategory home`, LG's Flutter
  Home stopped, Home not left blocked. Reversible: `homeTakeover:false` in config.json, or `node home.js release`. Boot script releases Home at every start.
- 🟡 **Smoother launcher**: live backdrop blur replaced by a blur baked once per wallpaper ("liquid glass" at no per-frame cost); views
  and pop-ups slide/fade in (transform + opacity only); grids and rows scroll smoothly; focus scale 200 ms. Checked in the browser; feel on the TV unverified.
- 🟡 **Fireworks slower** by default, with Calm / Slow / Normal / Lively in the control center (screensaver button: OK = speed, hold = start).
  Sparks are drawn from pre-rendered glows (cheaper). Not yet seen on the TV by the user.
- 🟡 **Disney+ button (1042) toggles the screensaver**, like Movies (1083); every hook-mapped button (brightness, Eco, screen off...) also
  closes it. Toggle + close checked on the TV via the backend; the Disney+ ID itself is from lginputhook's list and **not yet confirmed**.
- ✅ **Glass is the default theme**, with the top tabs now shown in Glass; the "hello" greeting is off by default.
- ✅ **TV tab** (empty for now) and **Plex tab** in the header. Plex: link by code (plex.tv/link), libraries, Continue, posters with
  progress/watched/unwatched counts, shows → episodes (first unwatched focused), Aurora's own player (direct play when the TV takes the
  codecs, otherwise the server's HLS transcoder; resume, ◀ 10 s / 30 s ▶, progress and watched status reported to Plex).
  The user linked Plex on the TV (server "PC", local). **Playback not yet tried on the TV.**
- ✅ **Removals the user asked for** (all reversible from Aurora settings → Privacy & ads):
  - background tracking services held down: uploadd, rdxd, contentminer, nudge (killed: it ignores SIGTERM), remotelogger
  - sports alerts (`sportsalarm`) removed; the "Sports" settings tile cannot be blocked (LG keeps a fixed tile) → hidden in Aurora
  - welcome/tips: Tips, Learning, Learn Remote Control, AI Promotion removed; Aurora's "hello" greeting off. First Use/setup deliberately kept
  - demo apps: Store Demo, Sync Demo removed
  - LG Channels: no app on this TV (not offered in this country); its servers are blocked
  - Live Plus off and held off; ACR consent flag off; Live Promotion and all LG ad/tip/upload settings off and held off
  - `additional3Allowed` left on: it rests only on the basic Terms of Use + Privacy Policy and only sam reads it
- ⬜ **User test** (see HANDOFF.md "Test round 6")

## Round 7 (2026-11-27), v1.5.0, deployed (the TV was on HDMI 3 the whole time: nothing was pressed or opened on it)

Buttons (codes from LG's own `/etc/webos-profile/common/profile_keymap.json` on the TV):
- 🟡 Button left of 0: **ignored** (`"action": "ignore"`). It is Channel List (787) or Guide (362) depending on the remote; both are ignored
  (no live TV is used). 787 never showed up in the hook log, so it was never the screen-off button before.
- 🟡 Disney+ (1042, confirmed in the hook log) → **screen off** (was: fireworks). Movies (1083) still toggles the fireworks.
- 🟡 LG Channels (1043) → Eco, pressed again → **Cinema**. Picture modes are now named per picture: SDR `eco`/`cinema`/`normal`,
  HDR `hdrEco`/`hdrCinema`/`hdrStandard`, Dolby Vision `dolbyHdr*` (no Eco). The old code always sent the SDR name, which is why it
  did not toggle back on HDR content (the PC on HDMI 3 sends HDR). `GET /picture` returns `{pictureMode: base, raw, range}`.
- 🟡 No pop-ups from remote shortcuts (Eco no longer toasts; brightness never did).
- 🟡 Home inside Aurora → always the Home tab (closes pop-ups, the control center and the fireworks; does not go back to the app
  behind the fireworks).

Screensaver / launch parameters:
- 🟡 **Fireworks popping up right after HDMI → Home**: webOS hands Aurora its *previous* launch parameters again on a relaunch without
  any. After fireworks started over HDMI (Movies/Disney+), the next Home press started them again (the log shows 5-8 Home presses in a
  row). Every launch of Aurora now carries `_t` (aurorad `launch()`); the launcher acts only on launches newer than any it has handled
  and younger than 30 s. Checked in the browser by replaying the old parameters.
- 🟡 aurorad's 25 s "open Aurora after boot" no longer opens it over an HDMI input or an app (deploys start aurorad with `--boot`).
  ✅ Seen in the log on all three deploys: `boot: com.webos.app.hdmi3 is in front, not opening Aurora`.
- 🟡 Idle watcher: no luna calls every 2 s while an HDMI input is in front.

Wallpaper:
- 🟡 Launcher: tracks the picture really on screen; a failed load (backend not up yet) is retried 5 s, 10 s, 20 s… (before: never, until
  the next day). Checks every 10 min and after midnight. Backend: checks Bing every 10 min, retries 1, 2, 4… min after a failure.

Fireworks:
- 🟡 Smaller (fewer, slower, smaller sparks; bursts between 25 % and 56 % of the height). Default ("slow", now labelled **One at a
  time**) sends the next rocket only after the last sparks are gone. Calm is one at a time too; Normal/Lively overlap.

Animations:
- 🟡 Control center: own GPU layer (`will-change`), shown at once / hidden after the slide, no layers for its 17 buttons, Wi-Fi and picture
  are read after the slide. Pop-up screens start their transition two frames after being added (`.pre`), not in the frame they are built.
  Recent apps open from the list sent with the launch (no round trip). Dock/app refresh waits 700 ms after Aurora comes to the front.
  Not felt on the TV yet.

Header / control center / recent apps (second request of the day):
- 🟡 Tabs: Home, Plex, TV, Apps, Wallpapers.
- 🟡 Control center: Cinema, Plex, Search, All apps and Recently opened removed. Round buttons: Picture mode, Sound, Inputs, TV settings /
  Fireworks, Wallpaper, Eco, Launcher settings. **Hold OK on any tile or round button → Move** (arrows, OK puts it down); the order is
  saved in `settings.json` (`ccOrder`). Wallpaper and Fireworks keep their extra hold action in the same menu. Checked in the browser
  against the TV's backend (moved, saved, put back to this order).
- 🟡 Recently opened: an × above each app (▲ from the app). It stops the app (`applicationManager/closeByAppId`, else
  `webappmanager/killApp`; an HDMI input is only taken off the list) and removes it from the list. Not pressed on the TV yet.
- 🟡 Picking an app in Recently opened fades to black for a moment before the app opens (no glimpse of the home screen in between).
  Read as a request from "make the screen go black for a split second when pressing the button"; ask the user if that was meant as a bug.

Plex:
- ✅ **Why it was slow / stuck**: the TV cannot reach the Plex PC on the LAN. `10.0.0.4` answers this dev PC (wired) but from the TV
  (Wi-Fi) ARP fails (`EHOSTUNREACH`, `ip neigh` FAILED), and the server's internet address does not loop back. So everything went
  through Plex's relay. Likely router Wi-Fi client isolation, or the PC on another Wi-Fi network. **Fix on the network side**: turn off
  AP/client isolation on the router (10.0.0.138), or put the TV or the PC on Ethernet. Aurora switches to the LAN by itself within 5 min.
- 🟡 Server choice: all addresses tried at once (LAN plex.direct, LAN `http://ip:32400`, internet, relay), best answer in ≤ 5 s, one search
  at a time; the LAN is tried again every 5 min while on the relay. The Plex tab shows a one-line note while on the relay.
- 🟡 Over the relay: no direct play; HLS at 720p / 2 Mbit/s (the relay carries only a few Mbit/s). A toast says so when playback starts.
- ✅ Libraries: torrent libraries first (Torrents, TV torrent, Movies, TV Shows, then Continue); the first one opens by default.
- ✅ Posters, not frames: episodes show their show's poster. The Torrents library has no metadata agent (`tv.plex.agents.none`): file names
  are read (`quiet.valley.s05e01…` → Quiet Valley S5 E1, `Lanterns 2021 S06E02` → Lanterns), matched to the user's own matched shows and
  films, else to Plex's search (`discover.provider.plex.tv`); a frame stays only when neither knows it. Checked on the TV: 80 of the first
  120 Torrents items got posters before the "year in the name" fix (12 misses in that sample were that case).
- ✅ Posters through aurorad (`/plex/img`), kept in `plex-cache/` (≤ 2500 files): 0.3-0.5 s the first time over the relay, 3 ms after.
  The first page of every library is cached 60 s after aurorad starts.
- 🟡 Launcher waits 25 s for Plex answers (was 8 s) and every failure ends on a screen with Try again.

## Round 8 (2026-11-27), v1.5.1, deployed (TV on HDMI 3, untouched)

- ✅ **LG's clock screensaver off**: it is LG's own (`general/screenSaverEnabled` "on", `option/screenSaverTimer` 3 min) and came up over
  Aurora's fireworks. aurorad switches it off (checked every 30 min; the old value is kept in `state.json` → `lgScreensaverWas`;
  `"lgScreensaver": true` in config.json gives it back). If `com.webos.app.screensaver` still comes to the front, aurorad closes it and
  starts the fireworks over what was on screen. Checked on the TV: `LG screensaver on -> off`.
- 🟡 **Fireworks without trails**: the canvas is cleared every frame (a pixel a spark left is black at once). Smaller bursts (~120-260 px
  across, 34-56 sparks of 2-3.4 px). Each firework appears at a random place (a 60-150 px rise from a random point). Checked in the
  browser: at most ~1100 lit pixels at a time in Normal speed.
- 🟡 **Quick settings drawer**: always drawn, waiting 560 px past the right edge on its own layer (no `visibility`/`opacity` change, so
  opening never has to draw it first); focus changes inside it are instant; profile/DND/Wi-Fi/picture are written after the slide.
  Not felt on the TV yet. Note from the WebAppMgr command line: webOS purges a background web app after 10-15 s
  (`--min-delay-to-purge-after-backgrounded-in-seconds=10`), so Aurora is drawn from scratch whenever it comes back from another app.
- 🟡 **Recently opened from a BACK hold**: hold time 650 → 450 ms. The launcher ignores the held BACK's auto-repeat and webOS's own
  relaunch until BACK is let go (4 s at most): both closed the screen right after it opened. It appears at once (no slide) when coming
  from another app. If webOS's long-BACK action takes the screen to another app while BACK is held, aurorad opens Recently opened
  again when BACK is let go, and logs what happened (`during the BACK hold: … -> …`).
- ✅ **BACK taken over, webOS's long-BACK action gone** (tested on the TV with the user's OK). The long-BACK action ("back to the last
  app" after ~1.5 s) is inside `/usr/bin/surface-manager`, with no setting. Now lginputhook keeps BACK (412 → `tvctl.sh back`) and
  aurorad decides from the hook log (watched with inotify + read every 100 ms):
  - short press → one BACK is sent on release with `luna://com.webos.service.networkinput/sendSpecialKey {"key":"BACK"}`
    (network-input-service's own input device, created at boot: webOS reads it, the hook does not see it, so no loop)
  - held 450 ms → Recently opened; the app on screen gets no BACK at all (YouTube no longer closes its video on a hold)
  - aurorad not answering within 1 s (`curl -f`) → `tvctl.sh` sends the BACK itself at once, so BACK keeps working during restarts
  - To give BACK back to webOS: remove "412" from `tv/keybinds.json` and deploy (`backTaken()` reads that file).
  Checked on the TV by replaying hook lines: short BACK over the fireworks → back on HDMI 3 within 0.25 s of release; held BACK on
  HDMI 3 → Recently opened, still there 1.5 s after release. Not yet pressed on the real remote by the user.
  What did not work: a new uinput device (python3) is never opened by surface-manager (it reads only event0-12 from boot);
  `/tmp/netinput.pointer.sock` with the text protocol had no visible effect.
- Note: WebAppMgr runs with `--remote-debugging-port=9998`, but Aurora as `com.webos.app.home` is not listed there (system apps).

## Rounds 9-10 (2026-11-27), v1.5.2-1.6.0, deployed (TV on HDMI 3, untouched)

- 🟡 Quick settings: **Sync PC** (`/plex/refresh`: the server scans every library) and **Game Optimizer** (on, pressed again back to the
  mode before; also **blue held 600 ms**, the short blue press is untouched). New buttons go after a saved order.
- ✅ Wallpaper **4K only**: `<date>.uhd.jpg`, size read from the JPEG header (≥ 3840 wide), 1080p files removed; the gallery lists only
  pictures whose 4K file exists (first 32 KB read once, remembered in `wallpaper/uhd.json`). Checked: 15 of 15 are 4K today.
- 🟡 Launcher settings (now two columns): **Weather location** (Open-Meteo place search, kept in settings.json), **Profiles** on/off (off:
  no circle next to the clock, no profile button), **Screensaver starts after** (15 s … 30 min, Never; also in the Fireworks panel of
  quick settings), **Quick settings buttons** (built-in buttons on/off + app shortcuts; hold OK on a button → Move / Remove),
  **PC libraries: order and names**, **Restart the TV** (tvpower/power/reboot, else /usr/sbin/reboot; nothing deleted; not tried).
- ✅ PC header order by name: Torrents, TV torrent, Movies Torrent, TV Shows, Movies, Continue. "Plex" is called **PC** everywhere on screen.
- 🟡 24-hour clock. Gear icon for TV settings.
- ✅ **Screensaver quitting after ~5 s**: webOS sends keydown 1536/1537 when the Magic Remote pointer appears/hides (it hides ~5 s
  after the remote stops moving); any key closed the fireworks. Those two codes are ignored now.
- 🟡 **Settings button (139) → control center over the current app**: a second app, `com.aurora.cc` (build.sh makes it from the same
  files: `defaultWindowType: overlay`, `transparent`, like LG's own overlays), shows only the control center over whatever is on screen;
  the app below keeps playing. Pressing Settings again or BACK closes it; launching something from it ends it; full-screen things
  (settings, apps, wallpapers, PC) are handed to the launcher. If the overlay cannot open, the launcher shows the control center and
  BACK returns to the app. Registered on the TV as overlay + transparent; **not yet seen on screen**.

## Ideas / later

- 🟡 Control center from a remote button: `tvctl.sh control-center` works in tests. **Not bound** to a button yet, because the
  Settings/gear button ID is unknown (read it from the hook log, then add it to `tv/keybinds.json`)
- 🟡 Sleep timer tile in the control center
- 🟡 Per-app idle exceptions: `idleIgnoreApps` in `tv/config.json` (list of app IDs)

## Current external dependencies

- Configure a personal TMDB key to enable live Search and Cinema Mode results.
- The router or cabling must permit direct TV-to-PC access for LAN-speed Plex playback.
- The user chose to retain the apps matched by the historical debloat plan.
