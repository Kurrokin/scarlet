# Handoff for Scarlet

_Round of 2026-12-26 · service 3.6.0 built, 3.5.2 on the TV (Rust, `scarletd`) · Scarlet 0.11.0 built, 0.10.0 on the TV · branch main (the only one)_

## Stop point 2026-12-26 · branch main · Scarlet 0.11.0 · service 3.6.0 (built, not deployed)

**Date, branch, TV.** 2026-12-26, branch main. On the TV: service 3.5.2 and Scarlet 0.10.0. Nothing of 3.6.0 or 0.11.0 is on it yet. Both are built, reviewed, tested and packed (`dist/`, `scarlet/dist/`), and not deployed: at 14:02 the TV was in standby, and the installer rightly refuses without a confirmed app or input in front.

**Commit state.** The 0.11.0 work and these records are committed locally on main and not pushed: the push publishes the release on GitHub, so it follows the deploy.

**What 0.11.0 and 3.6.0 add.** Large coloured logos for the consoles, PC, Windows, Apple TV, the keyboard-and-mouse screen and the streamer, with small symbols, a logo for each HDMI input, and the input picker with logos, a status dot and its own order. HDMI tabs in Quick Settings, one per connected input, with their thickness, look and status dot in Launcher settings. A press on a tab opens the menu of that input (picture, sound, network, gaming, tone, motion, calibration, TV) with three layouts; the TV settings button opens the same. A line at the bottom with what is on the screen. A back arrow. A size slider with five steps. Square corners, a Black theme. Wi-Fi joins and forgets networks in Scarlet's panel, with a fixed address and name servers. Both styles of TV settings save the same values, and a change goes only to the input and picture mode it was made for. Fixes: the brightness in Quick Settings; the panel's farewell; and the faults a viewer would notice (the end of an episode after a slow jump; TV and Anime no longer wait for a PC that is off; the lit app keeps its size; the remote works at once after Quick Settings closes over HDMI). Facts for users: `docs/release-notes.md`; code: `docs/ARCHITECTURE.md`, "Scarlet 0.11.0 and service 3.6.0". Tasks: TASKS.md, "Now" and the list of 2026-12-26 below it.

**Where to continue, in this order.**
(a) With the TV on and an app or input in front, run `.\deploy.ps1` on the PC. If Aurora itself is on screen, the deploy replaces its pages and Aurora reopens with the new version (rule 4 in RULES.md). Check on the TV that the service reports 3.6.0 and Scarlet 0.11.0.
(b) Live checks, the list "To see on the real TV" in TASKS.md. Before a test that changes the picture, create the file `picture-locked` in `/media/developer/aurora`; it blocks changes of picture, aiPicture, aspectRatio and other. Remove it afterwards and check that it is gone. The owner makes one change of a TV setting in the input's menu, and its Undo.
(c) Push main with the `git-pusher` agent, then watch the release run on GitHub (the push publishes the release). Then take the open items of the first list of 2026-12-26 in TASKS.md (PC player, Restart Scarlet, glass over HDMI, the owner's hand checks, bugs when they are recorded, GitHub Support).

**Roll-back.** If the deployed version misbehaves, put back 3.5.2 and 0.10.0. Square corners and Black are lost; nothing else breaks.

**Verified and how.** Service: 92 tests on the TV. Native checks: 77 groups on the TV, hidden. JavaScript: 385 tests and 18 installer tests. Random tests (`scarlet/src/chaos.rs`, `SCARLET_CHAOS=<seconds>`, `SCARLET_SEED`): about 127,000 steps without a break after one fix. Frame times on the TV at 1920x1080: 7.2 to 9.5 ms on average for the new motions; the slowest single frame 18.2 ms (Blue Crimson card, largest size). Scores: coder service 9.6; today's launcher work 9.6; launcher core 9.6; pages and players 9.4, with 9.6 given for the last three points, which are in (no fourth look). Layouter: tabs 9.6, menu Scarlet 9.6, Hybrid 9.5, Original 9.6, picker and logos 9.6, Black 9.6, square 9.6, keyboard and dialogs 9.5, settings 9.6. Debugger: 18 findings, then 4 low ones; all worked in.

**Not verified.** Everything in the list "To see on the real TV" in TASKS.md. Joining a Wi-Fi network has not been tried on the TV. The tabs, menus, logos and looks were checked in pictures (hidden checks), not on the real screen.

## Earlier stop point 2026-12-26 · branch main · Scarlet 0.10.0 · service 3.5.2 (superseded)

**On the TV:** everything of 3.5.2, Scarlet 0.10.0, the PC player of `pc-player-build-3`. The owner took the TV over at 01:10, so the live checks stopped there; the last two review fixes in `buttons.rs` went in after that.

**What 3.5.1 changes.** Netflix, Prime Video and Apple TV know no keys for subtitles or sound. `stream` in `scarletd/src/buttons.rs` walks to the lists with arrow keys. UP before every BACK, so BACK never meets a hidden bar and leaves the film; a walk stops when the viewer presses something. Keys the service sends arrive on /dev/input like the remote's (`OURS`).

**Where to continue:** the open points of "Now (2026-12-26)" in TASKS.md, first Netflix and the PC player. In streaming apps look at the screen before each OK: their front pages change by themselves.

## Earlier stop point 2026-12-26 · Scarlet 0.10.0 · service 3.5.0 (superseded)

**Date, branch, TV.** 2026-12-26, branch main. Local commit bb4f872, not pushed yet; the push follows this record. Deployed at 00:23 local with an episode in front, which stayed. On the TV: service 3.5.0 (`scarletd`), with the panel, launcher, overlay, TV player and scripts of 0.10.0. Still waiting on the TV: the Scarlet app 0.10.0 (0.9.3 runs; it goes in by itself when something other than Scarlet and its players has been in front for 20 s), and `com.aurora.scarlet.player` 3.5.0 (it was on screen and was skipped).

**What 0.10.0 adds.** Bug capture: holding the wheel button (OK) for 4.5 s, or "Record a bug" in Quick Settings, records a bug (`scarletd/src/capture.rs`, `scarlet/src/bug.rs`). Restart Scarlet: in Quick Settings, a row under Power, and the ••• button held 2 s. Coloured buttons control the video while one is open. Light only under the pointer. Settings say what they work with, and a grey one says why it cannot be used. Left and right with the playback bar hidden move the video 10 s in the players. Switching AirPlay, Chromecast or an LG service off no longer ends a web app that waits in the background (switching one on, whose mask systemd has read, still reloads: open). PC player fixes are in `native/pc-player.patch`. Tasks 44a to 44l, 46a to 46c, 47, 48 and 34d are in TASKS.md. Facts for users: docs/release-notes.md; for the code: docs/ARCHITECTURE.md, "Scarlet 0.10.0".

**Verified and how.** Native checks exit 0 on the TV (hidden). 80 service tests on the TV. 401 JavaScript tests on the PC, 0 failed; 52 test files on the TV's Node. Debugger: 7 findings, all fixed. Layouter over the remote page: 6.8, then 9.2, final 9.6. Coder-2.0 over the bug capture: 7.9, then 9.4, then 9.6 with its last patch, which is in. Live on the TV: one bug recorded through the service in 0.65 s and fetched with `tools/get-bugs.ps1`. Left and right with the bar hidden were seen on the TV, the Anime web players and Scarlet's TV player (bar shown, time bar lit, 10 s). The hosted site page `com.aurora.tvplayer` keeps the site's own keys.

**Not verified live.** Holding the real wheel for 4.5 s; ••• held 2 s; Restart Scarlet; coloured buttons with their own shortcuts; the highlight setting; left and right in the players (except as above); the new pages on the real screen. The PC player's own tests were not run; its package comes from GitHub's build after the push and must then be installed.

**Where to continue, in order.**
1. Run `.\deploy.ps1` again when `com.aurora.scarlet.player` is not in front (3.5.0). Check that the Scarlet app shows 0.10.0 once it goes in by itself.
2. Push main (the push follows this record). Then install the PC player package that GitHub builds for it (branch `pc-player-build-<run>`), and check its sha256 before installing. It holds the three PC player fixes of `native/pc-player.patch`, not yet seen live.
3. Live checks on the real screen, with the owner present: the real wheel held 4.5 s; ••• held 2 s; Restart Scarlet; coloured buttons with own shortcuts; the highlight setting; left and right in the players; the new pages.
4. When the owner says bugs were recorded: run `tools\get-bugs.ps1`, read `bugs\`, find the cause in the code, fix it.
5. The open list in TASKS.md ("Open after Scarlet 0.9.0", 33j). Nothing else is waiting.

## Earlier stop point 2026-12-25 evening · branch main · Scarlet 0.9.1 · service 3.4.1 (superseded by the stop point above)

**Date, branch, TV.** 2026-12-25 evening, branch main. Service 3.4.1 is on the TV since 18:12; the Scarlet app is unchanged (0.9.1).

**What 3.4.1 fixes.** YouTube closed by itself mid-video. Cause: after every standby LG starts `uploadd` again although its unit is masked; Scarlet's 5-minute check then ran `systemctl daemon-reload`, which makes `lsm-ready.service` restart `webapp-mgr.service` and ends every web app. Now `enforce` in `scarletd/src/services.rs` reloads only for a new mask; a reload waits until Scarlet or an input is in front (`core::web_free()`); `tv/services.js` does not reload when the mask exists. Rule: never call `systemctl daemon-reload` without need; it restarts the web engine (in ARCHITECTURE.md).

**Verified.** scarletd 76 of 76 on the TV; all JavaScript tests pass; a new test in each (the JavaScript one fails on the old code). Live on the TV: a stand-in process named `uploadd` was ended by the 5-minute check at uptime 81588; the web engine kept running and HDMI 3 stayed in front.

**Not verified / open.** Switching an LG service or AirPlay/Chromecast on or off still reloads (paused web app ends). Not seen with a real YouTube session after a standby.

**GitHub.** Main is the cleaned history (replaced 2026-12-25 with the owner's yes). Commit numbers in older records no longer exist; clone again and never push from an older clone. Four old releases were deleted with the owner's yes (aurora-tv-os 2.4.0, 2.5.6, 2.6.0 and scarlet-0.1.0); the tag v2.5.6 of aurora-tv-os went with them. A clean-up request is with GitHub Support; the answer comes to the owner. The owner's email is private there and pushes that show it are blocked: commit with the noreply address.

**Release build.** v3.4.1 is published. Its first build failed: two cargos started at once on a machine without `scarlet/target`, and one replaced the other's folder. `scarlet/build.cjs` now makes `target/wide` first. A push that replaces the history starts no build; the next ordinary push must change one of the paths in `.github/workflows/release.yml`.

**PC player: three open bugs, for its next build on GitHub** (`native/pc-player.patch`; found by reading the code, not fixed, not seen live).
1. *The curtain hides a profile picker or sign-in and quits.* `deeplink.rs` `curtain()`: for a film Scarlet started, every frame that is not the player is black, and after `CURTAIN_MS` (12 s) `AURORA_QUIT` ends the app. To do: lift the curtain and do not quit while a picker or sign-in is the route.
2. *Next is lost after a resume.* `deeplink.rs` `note_aurora()`: a launch with `{"aurora":{"resume":true}}` has no `ratingKey`, so it counts as "any other launch": `AURORA_RETURN` is cleared and `aurora_next_set("", None, [])` forgets the following episodes. The film then also does not return to Scarlet when it ends. To do: return early for a resume.
3. *Language preferences replaced by empty ones.* `load_pc()`: when plex.tv fails or times out, `AudioPreferences::default()` is used and saved by `persist_profile_audio`. To do: use the default for this run only, never save it, and ask again next time.

**Lost OK on Home, 0.9.3.** An OK that comes as a click was given up when the hand moved the pointer before letting go. Fixed in `shell.rs`; TASKS.md 45a to 45c.

**Where to continue.** The owner's new list, TASKS.md 44a to 44l (not started; the owner said to stop after writing it down). Then: 0. The three PC player bugs above. 1. "Now" and "Open after Scarlet 0.9.0" in TASKS.md. 2. See YouTube play through a standby. OK on Home with the real remote is tested by the owner: works. 3. The next version shows the first real update from GitHub on the TV (3.4.1 was installed directly).

## Earlier stop point · 2026-12-25 · Scarlet 0.9.1 (service 3.4.0) (superseded by the stop point above)

**Date, branch, TV.** 2026-12-25, branch main (the only one). Scarlet 0.9.1 and service 3.4.0 are on the TV since 16:25. Main is pushed with 0.9.1 (coordinator). The force push of the cleaned history (seven repositories) is not done; it needs the owner's yes.

**What 0.9.1 changed.** HDMI buttons on Home are lit only under the pointer. A trembling remote's OK-as-click at the unseen pointer no longer loses presses (`shell.rs` `click()`). Launcher settings and dock of a first installation come from `tv/dynamic-default.json` (part "dock"). Details in TASKS.md, "Scarlet 0.9.1".

**Verified live.** OK on Home with the real remote (the owner, 2026-12-25).

**Verified.** Native checks exit 0; 75 service tests; 378 and 23 JavaScript tests; no failures.

**Where to continue.** 1. The owner's yes for the cleaned-history force push. 2. The next version shows whether the TV updates itself from GitHub: the release build works since d5062a5 (v3.4.0). 3. The open items under "Open after Scarlet 0.9.0" in TASKS.md.

**Earlier, 2026-12-25, Scarlet 0.9.0 (service 3.4.0):** text below kept for history.

**Date, branch, TV (0.9.0).** Scarlet 0.9.0 and service 3.4.0 were deployed to the TV (2026-12-25). Committed locally up to 7692c65.

**Where work stopped.** Items 40a to 40o in TASKS.md. 40b to 40k are done and on the TV. 40a is ready on the PC: cleaned copies of all seven repositories exist, nothing is pushed. 40l is open on the points under "Open after Scarlet 0.9.0" in TASKS.md. Nothing in the code is half-done.

**Where to continue, in this order.**
1. Ask the owner whether Dynamic Default is saved again. The push needs the owner's yes.
2. With the owner's yes, push to main with git-pusher. The push replaces the history by the cleaned one, for all seven repositories. Old releases are deleted by the owner, signed in on GitHub.
3. GitHub "Release Scarlet": done, v3.4.0 is published.
4. Next PC player build on GitHub: fix the curtain (`deeplink.rs`), Next after `{"aurora":{"resume":true}}` (`note_aurora`), and the account language preferences (`load_pc`), as listed in TASKS.md.
5. Fallback service `tv/*.js`: the Anime rows by genre and the coloured buttons are missing there.
6. Owner decides on deleting `scarlet/bundle.sh`, `scarlet/verify-kits.sh` and Aurora's tools.
7. Live checks not yet seen: glass over a visible HDMI picture; coloured buttons in Netflix, Prime Video, Apple TV and Disney+ while something plays; YouTube Subscriptions signed in; removal of old YouTube apps on a first install.

**What was verified and how.** Native checks exit 0 on the TV. 75 service tests (scarletd). 396 JavaScript tests. Every tv/player/catalog script passes `node --check` on the TV. Quick Settings and Recently opened opened and closed live over HDMI 3 (29 and 6 ms); the input stayed in front; the viewer's settings unchanged. Coder-2.0 and debugger read every line of scarlet/src, scarletd/src, tv/, the player and the installers (partly read: tv.css, anime.css, some old test files); all findings fixed. Last scores: layouter inputs 9.6, page glass 9.6, PC title page 9.5, PS5 tile 9.6. Coder: all points of the last reviews (9.2 to 9.3) applied, by its word a pass with them. The PC player with the coloured buttons is installed (sha256 f388cf93...).

**What was not verified.** Glass over a visible HDMI picture. Coloured buttons in the streaming apps while something plays. YouTube Subscriptions signed in. A real update from GitHub. Removal of old YouTube apps on a first install. The GitHub release build (only after the push). The next PC player build.

## Earlier stop point · 2026-12-25 · Scarlet 0.8.0 (service 3.3.0) (superseded by the stop point above)

**Date, branch, TV.** 2026-12-25, branch main (the only one). Scarlet 0.8.0 and service 3.3.0 are in the code and committed locally; they are not on the TV yet. The TV last had Scarlet 0.6.1 on Home, with the panels of 0.7.0 (root cause 1 below).

**Where work stopped.** Every item 35a to 39v in TASKS.md is done and marked. Nothing is half-done in the code. The records pass (this file, TASKS.md, README.md, docs/) is the last step of the round. The stop point is exactly: deploy of 0.8.0, then push to main, then the repository becomes public after the owner has confirmed what that shows.

**Where to continue, in this order.**
1. Deploy 0.8.0 to the TV with `deploy.ps1`. The TV is in use: ask the owner before the deploy (RULES 16).
2. Push to main with the git-pusher agent (RULES 14).
3. Check the PC player build that GitHub makes after the push (it has the coloured buttons), then install it. It is not installed yet.
4. Make the repository public only after the owner has confirmed what the push shows.
5. Then the open checks in TASKS.md ("Open after Scarlet 0.8.0"): the coloured buttons in Netflix, Prime Video, Apple TV and Disney+ while something plays; Subscriptions signed in; a real update from GitHub (needs the public repository and a release); the removal of old YouTube apps on a first install, on a TV.

**Root causes found this round.**
1. **Home had 0.6.1 and the panels 0.7.0.** A deploy skipped the app while it was on screen and never tried again. Now `scarletd/src/apps.rs` `catch_up()` installs it once something else is in front.
2. **The remote stopped answering over HDMI** (the HDMI tabs and the frozen remote). The panel ends with its parent (PR_SET_PDEATHSIG), and on Linux that means the thread. The thread was the one of the button's request, so every freshly started panel was killed after about 0.12 s. Now `scarletd/src/base.rs` `child()` starts the panel from the thread that waits for it. A test covers it.

**What was verified and how.** Native checks exit 0 on the C4. scarletd 74 of 74 unit tests. JavaScript 396 of 396. Reviews: layouter-2.0 gave tabs 9.6, HDMI buttons 9.6, glass 9.2, pointer 9.1, seasons 9.0, and its exact changes went in; coder-2.0 gave self-update 9.6, catch_up 9.3, glass 9.6, pointer 9.4, buttons 9.6, YouTube 9.6, frozen remote 9.3, and its patches are in; debugger reported 8 findings, all fixed. No third look was asked for.

**What was not verified.** Coloured buttons in Netflix, Prime Video, Apple TV and Disney+ while something plays. Subscriptions of YouTube signed in. A real update from GitHub. The removal of old YouTube apps on a first install (never run on a TV). The PC player with the coloured buttons (built by GitHub after the push, not installed).

**Frame rates over HDMI 3 with the glass on** (C4, 2026-12-25; the first 30 frames of an opening, before and after the picture of the screen waits until the panel stands): Quick Settings 53-54, then 49 with a first quarter second without a late frame; input picker 48-55, then 57-60; TV settings (the same page as Launcher settings) 42, then 46-48; Recently opened 51-54, then 43-52. Scarlet's own work is 1 to 6 ms a frame; the late ones fall together with the TV's screenshot (0.17 s) and its reads. The glass over a visible HDMI picture was not looked at live: the computer on HDMI 3 showed black then.

## Earlier stop point · 2026-12-24, evening · Scarlet 0.6.1 (service 3.1.1) (superseded by the stop point above)

**Branch:** main, the only one. **Push to main:** with these records (the coordinator confirms the commit).

**Owner's fixes after "finished", done:**
1. **Red dot.** An input that is off, with no signal or nothing plugged in, has a red dot. It was grey since 0.4.3. Applies on Home, the input picker, Stillwater and Icon inputs (`scarlet/src/model.rs`, `still.rs`).
2. **Settings and ••• buttons after power-on.** The buttons are redirected by lginputhook, which Homebrew starts about 42 s after power-on, while Scarlet is there at about 10 s. Now Scarlet asks for it itself (`scarlet/src/early.rs`, `luna://org.webosbrew.inputhook.service/start`) once the TV's input program has run for 3 s: the hook is in at about 16 s, measured in two restarts (15.7 and 16.0 s). Before that, LG's own panels still open. Until the service is there (27 to 34 s), Scarlet in front takes the button itself: `tv/tvctl.sh` writes it to `/tmp/aurora-key` (owned by root); over an input the panel waits for the service and opens once. BACK goes the shortest way.
   - **Safety:** a note `hook-tried` in Scarlet's folder is written to the disk before the hook is asked. A TV that restarts because of it leaves the hook to Homebrew at the next start; after the second time, for good until Scarlet is installed again. The service removes the note once the TV has been up for a minute (`boot.rs` `hook_went_well`), because webOS ends Scarlet when an input opens that early (found in the third restart: the hook was skipped once). `tv/init.d/aurora` repairs a hook that was loaded too early.
3. **Quick Settings.** Tighter sizes when needed: the buttons of a new installation fit whole (1012 of 1024 px) in every look. With more buttons, a cut row is only a faint hint until it is scrolled to (`drawer.rs` `lay`, `cut`).

**Reviews.** layouter-2.0: Quick Settings 9.4 HOLD, then 9.6 with its one change (in); the hint 9.6; the red dot 9.6. coder-2.0: buttons 8.9 HOLD, then 9.6 with its patch (in); Quick Settings 9.7; red dot 9.8. **In review:** the change after that, `hook_went_well` and the `tvctl.sh` input. Not yet reviewed.

**Checks.** Native checks exit 0 on the C4; scarletd 65 of 65 unit tests; 383 JavaScript tests on the PC; three restarts.

**NOT tested:**
- A real press on the remote between 16 and 30 s after power-on (the presses were made by the script the hook runs).
- The start after the last change: `hook_went_well` is tested as a unit; no fourth restart (the owner was at the TV).
- The repair in `tv/init.d/aurora` on the real TV.
- The first 16 s after power-on: LG's panels still open there (open).

**Where to continue:** review of `hook_went_well` and the `tvctl.sh` input (coder-2.0); one restart to test the last change with the owner at the TV; the NOT TESTED list.

## Earlier stop point · 2026-12-24 · Scarlet 0.6.0 (superseded by the stop point above)

**Scarlet is finished** (owner, 2026-12-24: "That it we are finishing scarlet, No new task will be added."). Only main is used from now on, and Crimson is deleted (owner's word; RULES.md, git-pusher.md, doco.md). Commits after 6bb04c9: b7239e3, 9cda6c2, 8094482, the coder-2.0 commit after it, 8d7dc12 and the last one with coder-2.0's patch for it.

**On the TV:** Scarlet 0.6.0 and service 3.1.0 (`scarletd`, Rust). Standby tested: turning off from Scarlet works (3 s); after the start the service is ready 29 to 33 s after power-on and Scarlet came by itself. Wake-on-LAN did not wake the TV: the TV had been turned off for the test, against rule 8, and the owner had to turn it on. Rule 8 is kept in mind for the next test.

**What 0.6.0 gives:**
1. **Large title of TV and Anime** turns by itself every 3 s; setting "Next large title after", 1 to 5 s (TV and Anime tab settings > look). It stands still on My list and Details, under the screensaver and while focus is on a shelf (then it shows that title, as before). Words and picture cross over in 0.3 s; the next picture and logo are fetched ahead; 6 titles take turns in Watched (12 did not fit the picture cache). Setting "Large title": Featured or Last watched (the episode, its text, three buttons).
2. **Plex app opens only to play.** A series shows its episodes in Scarlet ("Watched", "n min left"; opens on the first unwatched one). "PC tab: PC player app" and "Open the PC player" are gone; the only other way in is PC tab settings > PC player settings, which only the player has; BACK out of them leads to Scarlet's PC page. A paused film stays when Home is pressed (it was closed before) and is reached again by the same film, by PC in Recently opened, or by "Home goes back to where you were". When it ends, the PC page comes, not the player's Home.
3. **Eco mode** turns the menus to 15 % and back to what they were; it follows the picture mode of the app or input on screen; a brightness chosen meanwhile stays.
4. **Anime player:** the settings behind the gear are a small panel in the corner (442 px wide instead of 768, at most 661 px high); the picture stays in view.
5. **YouTube thumbnail size:** the owner's word: "found it. its perfect".

**Reviews.** Debugger's sweep: 5 findings, all fixed, plus rules. layouter-2.0: list 9.6, turning title 9.6, Last watched 9.6. coder-2.0: 8.9, then 9.4 HOLD, then with its two patches 9.6 for the PC player, 9.6 Eco, 9.6 large title, 9.7 series and list. BACK out of the player's settings (8d7dc12): 9.2 HOLD, 9.7 with coder-2.0's patch, which is in.

**Checks.** scarletd 64 of 64 unit tests on the C4; native checks exit 0; 380 JavaScript tests on the PC. Frames of a turn 5.5 to 7.9 ms in the middle on the quiet TV (at rest 4.6 to 6.7).

**Live on the TV:** Eco on, YouTube, Home, Eco off; film paused, Home, back, screensaver over it, key, stop, PC page after 1 to 2 s; same film again; player settings with a page inside, BACK twice; the app itself without a film opens the PC page; the title turning in Anime; Last watched in Anime and TV; the small list over a real episode with OK and BACK; captions of three titles; the hosted player (`com.aurora.tvplayer`): guard attached, "Leave this episode?", Back to episodes. Correction to an earlier line: Scarlet does open `com.aurora.tvplayer`; `scarlet/player/host.js` does, for titles that only play in their own window.

**Open, small, nobody works on it:**
- The time to the HDMI dots after a cold start was not measured on the screen.
- Recently opened growing out of Stillwater's plate.
- A run of the service over days.
- The fallback `aurorad.js` still closes a paused film.
- Frames of a turn were measured hidden, not with the on-screen meter.

**Where things stand:** Scarlet is finished in the owner's words; no new task is added. The last test pass, the bug sweep and the rules check are done as written above.

## Earlier stop point · 2026-12-24 · Scarlet 0.5.0 (superseded by the stop point above)

**On the TV:** Scarlet 0.5.0 and service 3.0.0 (Rust) installed and running since 2026-12-24 09:47 UTC; the service is `scarletd`. Scarlet 0.4.4 (the dots) went before it. Commits on Crimson: ab4ccfe (0.4.4), 53c0284, 135c602, de33d69, 243cc8b, 5d75ef2, 4e133ff, 2984d61. On Crimson and, on the owner's word ("Update main"), on main with this record. The TV was in use again in the afternoon of 2026-12-24: ask before a test that changes the screen.

**What changed:**
1. **Dots of the inputs on Home (0.4.4, ab4ccfe).** The green and red dots waited for the service (about 47 s after power-on), while Home was up about 11 s. Now Scarlet asks webOS itself (`scarlet/src/ports.rs`, `com.webos.service.eim/getAllInputStatus`; `ports_state.rs`, shared with `scarletd`). The answer takes 7 to 10 ms (`scarlet --ports`). Time to the dots after a cold start: not measured on the screen.
2. **The service is in Rust (3.0.0).** `scarletd/` is Scarlet's whole service: static 64-bit AArch64 (musl), 3.9 MB, TLS in Rust (rustls and graviola). Memory 2 to 8 MB resident (Node was about 47 MB), about 17 MB for a moment when a new 4K wallpaper is copied (on the PC, a new wallpaper went from 98 to 19 MB after the patch in 5d75ef2). Panels on screen 3 to 10 ms after the request (45 to 67 ms before).
   - Who runs: `tv/init.d/aurora` starts `scarletd` while Scarlet is Home. `tv/aurorad.js` (Node) runs while Aurora is Home, and as a stand-in when `scarletd` ends three times in a row within 60 s of its start (marker `/tmp/scarletd-failed`, until the TV starts again). Exit 75 means handover to Aurora. The way back by hand: `touch /tmp/scarletd-failed` and end `scarletd`.
   - Left out on purpose (Scarlet does not use them): `/media`, `/tvplayer/last`, `/launcher-event`, `/plex/play`, `/plex/subtitle`, `/plex/progress` and Aurora's launcher pages.
   - New rule for work: a change to the service goes into `scarletd/`; `tv/*.js` only for Aurora and the fallback. Tests: `sh scarletd/build.sh --test` (runs on the TV), `--compare` (answers of both). `tables.json` is made by `scarletd/tables.cjs`.
   - Checks: 62 of 62 unit tests on the TV. 29 GET answers and 35 catalogue, Plex, picture and icon questions the same as aurorad's, apart from what differs by nature.
   - Live on the TV: Home, input picker, Quick Settings, Recently opened, BACK short and held, menu brightness, YouTube and its page script, Eco and back, sleep timer, Bluetooth search on and off, volume, a new wallpaper, screen off and on, screensaver after 15 s, stream relay (first MB, seek to the middle, last bytes, wrong token refused), Scarlet's own update by the service (under 1 s), handover to Aurora and back (1 to 2 s), three crashes (aurorad after about 3 s, then back), and a cold start: the service answers 34 s after power-on (about 47 s before); remote hook loaded; blockers on; pages 200. HDMI 3 was in front after that start, as at earlier starts.
3. **Layouts** (Launcher settings > Layouts > Home): **Stillwater** (inputs and apps on one glass plate at the bottom; the Input button goes to the inputs and back; LEFT and RIGHT move along one row, UP the header, DOWN Apps) and **Icon inputs** (the row stays above the dock; inputs are icons, and the one in focus opens). The input that was open stays open when coming back to Home (`scarlet/src/still.rs`). The owner's Home is unchanged until a layout is chosen. Frames of the movement: middle 5.0 to 5.6 ms, longest 9.7 ms. Both seen on the real screen. Waiting: Recently opened growing out of the plate (it also opens over HDMI, where there is no plate).

**Reviews.** Debugger: 11 findings, all fixed (de33d69). coder-2.0: dots 9.7; scarletd second half 8.7 HOLD, then 9.6 with its patch, in 5d75ef2. layouter-2.0: both layouts 9.6. The Input button in Stillwater (4e133ff): coder-2.0 9.2 HOLD, 9.7 with its change, which is in: with an input that only the picker shows (HDMI 4 from the beginning), the second press opens the picker, the third closes it (`only_in_picker` in `model.rs`, with a native check).

**Checks.** Native checks exit 0 on the C4. 379 JavaScript tests on the PC; `node --check` on the TV's Node. 78 files on the TV the same as in the package.

**Copies on the TV of what was there before:** `/media/developer/aurora/backups/` (`settings-before-scarletd.json`, `state-before-scarletd.json`, `before-scarletd/`).

**NOT tested (open):**
- Standby and wake.
- (Tested later on 2026-12-24: captions, and a paused PC film with Home, which was closed and now stays; TASKS.md 31h to 31j. Wake-on-LAN is not a sure way to wake the TV: never turn it off from the PC.)
- A run over days (3.5 hours in real use, with an episode and YouTube, went without a restart of the service).
- Playback in the relay by a real player.
- The time to the dots after a cold start (not measured on the screen).
- Recently opened growing out of the Stillwater plate.
- The real remote with the Bluetooth switch off, and after standby; a real headphone while it is off (from 0.3.7).
- Cold start time with 0.5.0 measured once (34 s to the service; the visible time is not in this record).

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. The NOT tested list above, on the TV.
2. The older open items in TASKS.md "Now".

## Earlier stop point · 2026-12-24 · Scarlet 0.4.3 (superseded by the stop point above)

**On the TV:** Scarlet 0.4.3 and service 2.9.3, installed, on Crimson and main with this record. 0.4.2 is on Crimson and main as d890ff0.

**Owner's last check (debugger, coder-2.0, layouter-2.0 over everything) and what 0.4.3 fixes:**
1. **Security.** `/icon` on port 7777 followed links as root, so an app on the TV could read any file under a picture's name; now only real pictures are served. LG's developer mode opens everything under `/media/developer` to every app at each boot (`chmod -R 777`); the service takes that back in its own folder (`tv/private-files.js`, and `init.d/aurora` before Node starts). Private files are mode 600.
2. **A damaged `settings.json`** no longer costs every choice: `settings.json.bak` from the last good start is used; the damaged file is kept as `settings-damaged.json`.
3. **PC:** search with "the"; two shows of one name; BACK out of a search leads to the first library; search and focus while the PC is off; focus kept when the libraries arrive; refresh does not repeat its error.
4. **Dynamic Default** chosen out of Blue Crimson keeps its layouts. "Undo all changes made here" also gives back the picture mode between two inputs. The first TV settings of a new installation wait until Home is in front.
5. **Speed:** moving between Home and TV, Anime or PC costs 14 to 32 % less per frame (middle, hidden test on the C4: TV 6.2 to 4.2 ms, Anime 7.0 to 5.1, PC out 7.2 to 5.1). More pictures stay loaded (32 MB, 192). The 18 to 21 ms seen for 0.4.0 were not seen again: 6 to 8 ms before these changes. Closed.
6. **Looks (layouter-2.0):** the picker over Quick Settings no longer lies on the drawer, and the drawer comes back softly; no name twice on a card that loads; Midnight's own colour for empty cards; a dot instead of an empty progress bar; "Discover" and its filter stand together; larger second line on the input pills, grey instead of red for an input that is off; loading dots in the page's colour; no title counts beside Anime's shelves.

**Checks.** Native checks exit 0 on the C4. All JavaScript tests on the PC and on the TV's Node. layouter-2.0 9.6; coder-2.0 9.7 (its last patch is in).

**Open, for the owner:**
- Layout proposal "Stillwater" from layouter-2.0: inputs as icons that open under focus, and the apps on one glass plate at the bottom of Home; about 17 % more of the wallpaper free. Or first the small step "Icon inputs".
- Whether the service moves from Node to Rust (`scarletd`).
- One look on the TV whether a film paused in the PC player and left with Home stays open (`aurorad.js` `tidyPcPlayer`).
- Security finding of 0.4.2 (service files readable and writable by every app; `plex.json`): fixed in 0.4.3 by item 1 above (private files 600); confirm on the TV.

**Not verified on the TV:** the 0.4.3 looks beyond the hidden pictures; the speed numbers are from the hidden test.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. The owner's answers on the open points above.
2. The older open items in TASKS.md "Now".

## Earlier stop point · 2026-12-24 · Scarlet 0.4.2 (superseded by the stop point above)

**On the TV:** Scarlet 0.4.2 and service 2.9.2, installed, on Crimson and main with this record. 0.4.1 is on Crimson and main as e133cf9. Plyn 0.11.0 stays the PC player; afb4b47 is Plyn's own commit and 5d479ce is ours (settled, not to be reopened).

**What 0.4.2 changes** (on the owner's wish):
1. **Smoother round edges everywhere**, above all in Quick Settings: the soft edge is up to 1.8 px wide on curves and stays 1 px on straight sides; the glass border has one colour and one thickness all round (`scarlet/src/ui.frag` `edge()`, `within()`). Same number of roots per pixel as before.
2. **Square corners** of the input picker are really square (they had radius 16 and 9), and so is "Manage inputs". Quick Settings has the same choice (Layouts > Quick Settings > Square corners, `layouts.quick` "square"), for every page that opens from it (`gl.rs` `square`, `render.rs` `squared()`).
3. **Dynamic Default** for new installations: clock and button in one, Anime's header on glass, as the owner has them.
4. **A card cut off at the end of Home's dock** no longer runs over the dock's border.

**Owner's word:** header mode Blend was looked at on the TV and is good. Taken off the open items.

**Checks.** Native checks exit 0 on the C4. 370 JavaScript tests on the PC. layouter-2.0 9.6; coder-2.0 9.7.

**Not verified on the TV:** the new square and edge looks on the TV's screen beyond the hidden pictures; these were looked at only as drawn pictures unless the owner says otherwise.

**Finding to fix (open, security):** files of the service on the TV, among them `plex.json` (the Plex sign-in), are readable and writable by every app on the TV. Not changed in this round.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. The owner's list (TASKS.md "Now"): rules check with a report of what is Rust, native on the GPU, 64-bit, 32-bit and Chromium; a suggestion for a new layout; a last check by debugger, coder-2.0 and layouter-2.0 on everything; raise the scores towards 10; records, upload and deploy.
2. Fix the file permissions of the service files, plex.json first, with the owner's OK.
3. The older open items in TASKS.md "Now".

**Notes.** RULES.md rule 9 now says `node --check` on the PC and on the TV's Node, since the PC has Node (`C:\Users\Admin\tools\node`).

## Earlier stop point · 2026-12-24 · Scarlet 0.4.1 (superseded by the stop point above)

**On the TV (0.4.1, earlier):** Scarlet 0.4.1 and service 2.9.1, installed on Crimson and main as e133cf9. Scarlet 0.4.0 and service 2.9.0 are on Crimson and main as 5c5477d (the owner's word). Plyn 0.11.0 stays the PC player.

**What 0.4.1 changes** (on the owner's wish):
1. **Clock in Quick Settings** (Launcher settings > Clock & weather > "Clock in Quick Settings"): switches for time, date and temperature, and the alternate clock (`ccTime`, `ccDate`, `ccTemp`, `ccClockZone`). With everything off the panel shows its name. Home's large clock (Blue Crimson, Tempest) stays while Quick Settings is open if the time is off there. "Date with the large clock" switches the date on Home (`clockDate`).
2. **The clock in Quick Settings follows its switch at once**, also over an app or input; before, it could take up to a minute.
3. **PC tab settings:** "All layouts" and "All themes" are gone. Layout, Theme and Header mode stand on the first page with their names (both used to say "PC"). They rest dimmed, with the reason, while the PC tab opens the player app. Each list of choices is titled for its part ("PC layout", "PC theme", and so on).
4. **Labels:** "Clock and button in one" (was "Clock in one piece with Quick Settings"); "Weather on Home" (was "Weather beside the clock"). Dimmed rows in side panels have dimmed words.

**Checks.** Native checks exit 0 on the C4. 369 JavaScript tests on the PC. 48 test files on the TV's Node. layouter-2.0 9.6. coder-2.0 9.4; its patch and one further fix are in.

**Not looked at on the TV with the remote:** the new clock switches and the PC settings page (YouTube was in front). The 0.4.0 open items below stay open.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. Look at the new clock switches and the PC settings page with the remote.
2. Open items of 0.4.0 (below), then the older items in TASKS.md "Now".

**Open from 0.4.0 (not verified):** real remote with the Bluetooth switch off and after standby; a real headphone while off; cold start time with 0.4.0 (not measured); a really new installation; going into HDMI 3 passes "eco" for about 0.6 s; header mode Blend over the owner's own photographs and moving between a glass page and a Blend page; TV and Anime frames 18 to 21 ms in the hidden test.

**Notes.** `dist/pc-player-build.json` names Plyn's own commit for 0.11.0 (afb4b47); 5d479ce is ours, with the patch and the build.

## Earlier stop point · 2026-12-23 · Scarlet 0.4.0 (superseded by the stop point above)

**Scope (the owner, 2026-12-23).** Only Scarlet is built from now on. Aurora is finished (RULES.md, "Scope").

**On the TV:** Scarlet 0.4.0 and service 2.9.0, all installed. Committed on Crimson with this record; main follows fast-forward, on the owner's word ("deploy to tv and upload to main").

**What 0.4.0 / 2.9.0 does:**
1. **Dynamic header** (Launcher settings > Home > Dynamic header, on by default; off = as before). One header for launcher, PC, TV and Anime: Home stays in its place, the words swap with an animation, arrow up goes back to the launcher, the search, refresh and settings group unfolds from the settings button, the clock fades (`scarlet/src/bar.rs`).
2. **Header mode:** "Glass header" or "Blend" (no glass), for Home, PC, TV and Anime each by itself. Set in each page's own Look settings; Home's only in Launcher settings. Until chosen: Anime Blend (with a text header), the others Glass header. Setting `headerModes` {home, pc, tv, anime}.
3. **Clock** can be merged with the Quick Settings button; both can stand left or right.
4. **PC page:** its own settings (layout, theme, header mode, full PC settings); search in all libraries; refresh asks the PC again; libraries in the header ("Torrents" is Home). The player's own settings screen no longer appears.
5. **PC player is Plyn 0.11.0** (formerly PlexNative) as `com.aurora.pcplayer`; its source and one patch are in the repo and built on GitHub (commit 5d479ce, pushed). A player still running is closed before a new film. After a film Scarlet comes back at once: 0.16 s and 0.23 s measured on the TV between the player closing and Scarlet in front (1.5 s of black before).
6. **HDMI 3 to Home no longer flashes:** the picture slot of that moment gets Home's picture mode (`tv/steady-picture.js`); the old value is remembered.
7. **Dynamic Default:** the owner's look is the default for new installations, including TV settings (`tv/dynamic-default.json`, `tv/first-look.js`).
8. **Hidden apps** is an icon beside the Quick Settings icon in Apps. ReAnime and ReWatched appear in no list.
9. **Wallpapers:** duplicates removed and prevented; names cleaned and translated into English (101 to 82 entries; all 17 favourites kept). The translator MyMemory gets only the picture's caption (`tv/wallpapers.js`, `translate()`; see docs/PRIVACY.md and THIRD_PARTY_NOTICES.md).
10. **Plyn app removed from the TV** on the owner's request (it was the separately installed `com.beb.plxnative`). Backup on the TV: `/media/developer/aurora/backups/plyn-0.11.0-2026-12-23.tar.gz`; its image cache in `backups/plyn-leftovers`. The player option `plexPlayer` was "plxnative" and is now "auto"; nothing reads it to pick a player.

**Checks.** Native checks exit 0 on the C4. 368 JavaScript tests on the PC. 48 test files on the TV's Node; that TV run was before the last header fixes, which touched only Rust. Reviews: layouter-2.0 9.6 on the header mode; coder-2.0 9.6 on wallpapers; coder-2.0 on the header mode 9.4, then 9.6 with its patch (in).

**Not verified (open):**
- The real remote with the Bluetooth switch off, and after standby (from 0.3.7).
- A real headphone or gamepad while the switch is off (from 0.3.7).
- Cold start time with 0.4.0: not measured.
- A really new installation (the Dynamic Default) not tried.
- Going INTO HDMI 3 passes "eco" for about 0.6 s.
- Header mode Blend over the owner's own photographs, and the movement between a glass page and a Blend page: not looked at on the TV.
- TV and Anime frames 18 to 21 ms in the hidden test.

**Notes for the next session.**
- PC player source: `afb4b47` is Plyn's own commit for 0.11.0 (pinned in `native/prepare-pc-player.py` and in `dist/pc-player-build.json`); 5d479ce is our commit that carries the patch and the build.
- Open question to the owner: may git-pusher push main when asked? Its own file says Crimson only.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. Done with this record: 0.4.0 on Crimson and main.
2. Measure the cold start with 0.4.0 once, when the owner asks.
3. The open items above, then the older items in TASKS.md "Now".

## Earlier stop point · 2026-12-23 · Scarlet 0.3.7 (superseded by the stop point above)

**On the TV:** Scarlet 0.3.7, service and Aurora 2.8.5. Installed at 19:04 local. The input in front stayed in front. 78 of 78 installed files match the kit; all five service pages answer 200. Committed on Crimson with this record. main follows Crimson with 0.3.7 (code commit 3d3648e): the owner said "Update main" on 2026-12-23; a plain fast-forward, pushed right after this record.

**What 0.3.7 changes:**
1. **TV page tabs.** Home to Services and Filters stand at the left edge; search, refresh and settings stay at the right. In lists the name is not repeated beside the tabs; only the filters stand there. Anime is unchanged. (`scarlet/src/catalog.rs` `Theme.left`, `beside_tabs()`; `scarlet/src/crimson_pages.rs` `heading()`.)
2. **Bluetooth switch** (owner's request), on the Bluetooth page across from the title, kept as setting `btOpen`. Off: no search, the TV cannot be found, new connections from the list are refused (409), and a headphone or gamepad that connects by itself is disconnected again, with its sound going back. What was connected stays. Bluetooth power is never touched; only "discoverable" is sent. The Magic Remote is a paired BLE device on the same adapter: it never reaches the list, and LG remote names and nameless input devices are never disconnected. The switch counts only while Scarlet is Home. The tile names the connected device and says On or Off; Quick Settings read it when they open. (`tv/bluetooth.js` `open()`/`guard()`, `tv/aurorad.js` `btOpen()`, `listen(..., onEnd)`.)
3. **Wallpaper icon in Quick Settings, next to the power button**, in all three designs. (The owner first asked for it next to the clock, then changed it.) OK holds it (blue, white ring); ◀ ▶ or the wheel change the wallpaper; OK without a change opens the gallery; OK after a change keeps it (our decision); Back lets go. Over an input the wallpaper's name is said. The Wallpaper tile stays as it was. The second city moved under the clock in the ordinary drawer; the corner buttons are 48 px there. (`wallTop` in `scarlet/src/drawer.rs`, `quick.rs`, `crimson.rs`; `check_wall_icon`.)

**If the remote ever fails with the switch off:** set `btOpen` to true in the service's `settings.json` over SSH, or POST `{"btOpen":true}` to `/settings`

**Checks.** 352 of 352 JavaScript tests on the PC; 44 of 44 files on the TV's Node; native checks exit 0 on the TV. coder-2.0 9.7. layouter-2.0: tabs 9.6, Bluetooth page 9.6, wallpaper icon 9.5. On the TV with the switch off: hidden; power on; search refused; the remote still paired. Made visible from outside, it was hidden again within 2.5 s. With the switch on: visible again.

**Not confirmed, still open:**
- The keys of the real remote while the switch is off, and after standby and waking with it (nobody pressed a key during the 90 s test).
- A real headphone or gamepad connecting while off (in the simulation one that never gives up stays connected most of the time).
- The new pages were seen in hidden pictures only, not on the TV's screen.
- Open, older than this change: with the default choice of tiles the ordinary drawer is taller than the screen and its last row of round buttons is cut (it scrolls). Layouter suggests taking the Wallpaper tile out of the default; that is the owner's decision.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. Done: main follows Crimson with 0.3.7 (code commit 3d3648e, fast-forward, owner's "Update main"). Nothing more to do here unless the owner asks.
2. Press the remote with the Bluetooth switch off, then after standby and wake, and note the result.
3. Look at the new pages and the wallpaper icon on the TV's screen.
4. The owner decides about the default drawer height and the Wallpaper tile.
5. The older open items in TASKS.md "Now" (remote ••• press, Privacy page reads, firmware update, release workflow, and the rest).

**Verified and how.** See "Checks" above. The older checks of 0.3.6 are in the stop point below.

## Earlier stop point · 2026-12-23 · Scarlet 0.3.6 (superseded by the stop point above)

**On the TV:** Scarlet 0.3.6, service and Aurora 2.8.4. Installed and restarted about 17:56 local (one restart). HDMI 3 was in front and stayed. Scarlet 0.3.5 (commit 0fc8df6, service 2.8.3) was before it. Committed and pushed to Crimson as 6e169b1; main fast-forwarded to Crimson with this record by git-pusher on the owner's word ("Update main").

**Cold start with 0.3.6, measured once:** Scarlet launched 10.21 s after power-on, process 10.32 s, visible 10.89 s (0.3.4: 10.26 s; 0.3.2: 10.51 s). The service answers at about 32 s. AirPlay's and Chromecast's receivers ended within about 2 s after it. After the start: root there, both start scripts there, failsafe flag gone, all pages 200, ports 7000, 8008, 8009 and 8443 closed.

**What 0.3.5 and 0.3.6 do** (owner, 2026-12-23: AirPlay, Chromecast and others off by default; tiles with on/off switches and lists of what to connect to; the ••• button must not open LG's old TV functions; what the new TV settings cannot do asks before opening LG's, with a switch in Launcher settings). Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), "Scarlet 0.3.5" and "Scarlet 0.3.6".
- 0.3.5: receivers (AirPlay, Chromecast, Miracast, others) are off by default and blocked by `/run/aurora-cast.block` (RAM only, gone at a restart); `endPrograms` ends them; again after 10 s when `systemctl` is too slow at the start; `GET /connections` and an SSDP device list with limits; keybind 994 for ••• with a one-time step in `install.sh`; `tv-settings` command; the question before LG's settings (`askLgSettings`); live picture darkened to 0.90 behind settings over another app; Eco presses queued (`ecoQueue`).
- 0.3.6: (1) the ••• page was acknowledged after 570 ms because it asked for all TV settings at once; it now reads 0.3 s after it stands (read_later): 6 to 17 ms. (2) Switches pressed in quick succession are drawn at once and wait their turn (next_features). (3) AirPlay and Chromecast pages ask again every 3 s until the name is there. (4) Miracast's page no longer offers LG's Screen Share app, which closes itself; it says who is connected or that it waits. (5) YouTube with small thumbnails: rows are corrected by their real position, at most 40 times.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3; the owner has said the TV is free to use for these tests):
1. Remaining open items are listed in TASKS.md "Now". Do not redo the on-screen checks already seen (listed below).
2. Done: the owner pressed ••• on the remote at 17:59 local with 0.3.6; the page stood after 27 ms and LG's panel stayed away.
3. Until the service is up (about 32 to 49 s), the remote's Settings and ••• buttons still open LG's own panels, because the button hook starts with it. Fix if it matters.
4. Small known issues from coder-2.0: the AirPlay page stops asking for the name after another page lies over it; a panel reopened while switches wait shows old states for a moment.
5. Bluetooth connect and disconnect: not tried (it would take the owner's headphones from their phone).
6. A phone really playing over AirPlay, Cast or Miracast: not tried.
7. Strong-wind and new-app banners: not seen.
8. Before any TV firmware update: `node /media/developer/aurora/first-app.js off` on the TV. If the update removes root, LG's start file copy stays and nothing refreshes it.
9. Privacy page reads: measure with the frame meter, then cap if needed.
10. The GitHub release workflow cannot finish (it does not build Scarlet's kit). Releases come from the PC for now.
11. Layouter has not scored 0.3.6's Miracast row.

**Verified and how.** 345 of 345 JavaScript tests on the PC. On the TV's Node, 331 passed and 0 failed in 44 files (all but `install.test`). Native checks exit 0 on the TV. Reviews: coder-2.0 0.3.5 8.4, then 9.6 PASS; 0.3.6 9.6, 9.4, 9.5 PASS (last nit in). layouter-2.0 0.3.5 8.8, 9.3, 9.5 PASS.

**Seen on the real screen:** Home; PC with the real Plex libraries; TV; Anime; a streaming service's list and "Loading…"; YouTube Small, Normal, Large and Small from a fresh start; the four tiles; the pages of AirPlay, Chromecast, Miracast and Devices switched on and off by remote keys; ••• over HDMI and over the screensaver; the question before LG's settings; Wi-Fi off and on (connected again about 1 s after switching on); Bluetooth list and search; Tempest (Home, Quick Settings, inputs, Recently opened), Blue Crimson, Liquid Glass, Midnight; the weather banner after a start; the episode player (resume, subtitles, leave question, back to the title page, position saved). 26 sound, HDMI signal, gaming and accessibility settings changed and put back, all taken by the TV; six skipped (three not available now, three volume or speaker). Eco: three presses at once right after a start alternate. The owner's settings and Continue watching were put back and compared: the same.

**Not seen:** the starting texts and the 0.3.3 to 0.3.6 fixes were seen only in part (HDMI 3 was in front at the 0.3.4 start).

## Earlier stop point · 2026-12-23 · Scarlet 0.3.5 (superseded by the stop point above)

**What 0.3.5 / service 2.8.3 does** (owner, 2026-12-23): AirPlay, Chromecast, Miracast and device discovery are large Quick Settings tiles with a page each (switch, what to choose on the phone, LG's page; Devices lists what answers over SSDP); voice listener and webOS services can be added as tiles. All off by default. "Off" was not off: ls-hubd starts /usr/sbin/airplay and Chromecast's cell and core on demand, and ports 7000, 8008, 8009, 8443 answered. `tv/connectivity.js` now covers the programs with an empty file in RAM (`/run/aurora-cast.block`, also at the jail's path) and ends them; seen on the TV: all four ports closed, AirPlay on again within 20 s, off within 1 s. The ••• button (994) opens TV settings in Scarlet's look over any app, on a darkened live picture; `install.sh` binds it once. What the TV settings do not have asks before LG's own open (`askLgSettings`, Launcher settings > System > LG's own settings). Eco presses run one after another (21c). YouTube with small thumbnails: the first card was cut off, fixed (`settle()` in `tv/youtube-page.js`).

**Checks.** 345 of 345 JavaScript tests on the PC (not run on the TV's Node for this version), native checks exit 0 on the TV. coder-2.0 8.4, then 9.6 PASS; layouter-2.0 8.8, 9.3, then 9.5 PASS. Installed about 16:27 local; 78 files the same.

**Seen on the real screen:** Home, PC with the real Plex server, TV, Anime, a streaming service's list and "Loading…", YouTube sizes, the four tiles, AirPlay's page on and off, ••• over HDMI and over the screensaver, the question before LG's settings.

**Still to do on the screen:** a real press of ••• on the remote; Chromecast's, Miracast's and Devices' pages on; LG's Screen Share page closed itself when opened by its id; YouTube Small after the fix from a fresh start; Eco three times right after a start; Wi-Fi switch; Bluetooth disconnect; banners; sound, HDMI-signal and voice settings; the episode player; Tempest and other themes. The ••• page takes 0.6 to 0.9 s to appear, Quick Settings 0.01 to 0.08 s: cause not found yet (start at `panel.rs` and the requests in `ask_for(Television)`). No cold start measured with 0.3.5.

**Git.** Committed and pushed to Crimson with this record; main is at 070dc15 (0.3.2). Next: the list above, then README, ARCHITECTURE and the round's record in full (doco).

## Earlier stop point · 2026-12-23 · Scarlet 0.3.4 (superseded by the stop point above)

**On the TV:** Scarlet 0.3.4, service and Aurora 2.8.2. Scarlet 0.3.3 was on the TV from about 15:25 local. 0.3.4 was restarted about 15:46 local (owner: "Restart it"). HDMI 3 was in front and stayed. Cold start with 0.3.4, measured once: launch 9.68 s, process 9.79 s, visible 10.26 s after power-on (0.3.2: 10.51 s). The owner pressed OK at 16.89 s; HDMI 3 launched at 17.09 s and was visible at 17.64 s, about 30 s before the service answered (47 to 49 s), and stayed in front. A webOS system message stood from 22.97 to 27.02 s and was answered with the remote; its text is not known.

**Git.** 0.3.3 and 0.3.4 are committed and pushed to Crimson as 100c3e2. main is at 070dc15 (0.3.2), fast-forwarded by git-pusher on the owner's word; it stays there until the owner says otherwise.

**Where work stopped.** Nothing in the code is half-done. The last change (0.3.4) is the "still starting" state: until the service answers, TV, Anime and their lists show "The TV is still starting…" with a spinner instead of "No titles available" with Try again, and ask for their data again when the service answers. Changed files: `scarlet/src/shell.rs`, `model.rs`, `render.rs`, `pc.rs`, `typing.rs`, `system.rs`, `tv_settings.rs`. A change that cannot be made now says "The TV is still starting. Try again in a moment" instead of looking saved. Debugger findings of 0.3.3 (the full sweep over 27456f7..070dc15: service and web player 13, Rust 12) are fixed; the list is in the round record.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. Done: 0.3.3 and 0.3.4 are on Crimson. main only on the owner's word.
2. Done: cold start with 0.3.4 measured once (visible 10.26 s). Measure again only if the owner asks.
3. Look at the starting texts and the 0.3.3 and 0.3.4 fixes on the real screen (none seen yet). The pictures drawn hidden are `SCARLET_EARLY=1` in `scarlet/src/shots.rs` (20 pictures of the starting state).
4. Privacy page: it reads about 7 processes at each entry. Measure with the frame meter, then cap at most every 5 s if it costs frames.
5. Eco button (21c): still waiting on the owner.
6. Idea, not built: while starting, the PC page's focus could begin on "Open PC player".
7. Before any TV firmware update, run `node /media/developer/aurora/first-app.js off` on the TV (see README and ARCHITECTURE). If the update removes root, LG's start file copy stays and nothing refreshes it.
8. The GitHub release workflow cannot finish: it does not build Scarlet's kit (`.github/workflows/release.yml`, `native/package-release.cjs`). Releases come from the PC for now.

**Verified and how.** 336 of 336 JavaScript tests on the PC. On the TV's Node, 322 passed and 0 failed in 44 files (all but `install.test`); 0.3.4 changed no JavaScript, so this count stands. Native checks exit 0 on the TV with the final code (`check_early` extended). Reviews: coder-2.0 9.3 and 9.6 PASS for 0.3.3; 9.4, then 9.6 PASS for the whole 0.3.4 change; `tv/bluetooth.js` 9.6 PASS; `first-app.js` 9.7 PASS. layouter-2.0: Caps key 9.6 PASS, Recents clock fade 9.6 PASS (from the code only), starting texts 8.9, 9.3, 9.6 PASS. Everything reviewed is at 9.5 or more. Not seen on the screen: the 0.3.3 and 0.3.4 fixes and the starting texts (drawn or simulated only). Seen in real use: a second real Wi-Fi dropout after the wake at 12:57:53 UTC, repaired by the TV itself (12:58:17 to 12:58:27 UTC).

## Earlier stop point · 2026-12-23 · Scarlet 0.3.3 (superseded by the stop point above)

**On the TV since about 15:25 local:** Scarlet 0.3.3, service and Aurora 2.8.2. HDMI 3 was in front and stayed. Installed files compared with the kit: 78 the same. Panel running; settings, tv-settings, bluetooth, privacy and status pages all 200; first-app setting still SCARLET. Committed together with 0.3.4.

**Where work stopped.** Nothing half-done. Full debugger sweep over 27456f7..070dc15 (13 service and web player findings, 12 Rust) fixed by two coder-2.0 runs, one more RULES 4 fault, and review findings. Layouter-2.0 was still scoring the Caps key and the Recents clock fade.

**Verified.** 336 of 336 JavaScript tests on the PC; 322 on the TV's Node, 0 failed, 44 files (all but `install.test`). Native checks exit 0 on the TV. coder-2.0 9.3, then 9.6 PASS; `tv/bluetooth.js` 9.6 PASS; `first-app.js` 9.7 PASS. Not seen on the screen: the fixes (drawn or simulated only).

## Earlier stop point · 2026-12-23 · Scarlet 0.3.2 (superseded by the stop point above)

**On the TV since about 12:46 local:** Scarlet 0.3.2, service and Aurora 2.8.1. Scarlet is Home and is now the first app webOS opens at a cold start (the owner's two requests of 2026-12-23: cold start under 15 seconds, and Scarlet first to load; both done). Another app was in front at the deploy and stayed. Installed files compared with the checkout: 78 the same. Restarted about 13:58 local with the owner's word ("Restart it"). Committed and pushed to Crimson with this record. Correction: main was fast-forwarded to 070dc15 (this version) by git-pusher on the owner's word, not left unchanged.

**Where work stopped.** Nothing in the code is half-done. The change is in `tv/first-app.js` (new: keeps a copy of LG's `/etc/palm/bootd.json` with Scarlet as one more input app, and names it as the start input; `off` undoes it), `test/first-app.test.js` (new), `scarlet/appinfo.json` (`lockable: false`, `checkUpdateOnLaunch: false`: with 0.3.1 webOS waited for its app-lock check before starting the process), `scarlet/src/ums.rs` (`open_app`), `scarlet/src/service.rs` (lane `@launch`), `scarlet/src/shell.rs` (`send()`), `scarlet/src/first.rs` (writes `/tmp/scarlet-first` when shown within 30 s of power-on). Before the service answers, Scarlet opens TV apps and HDMI inputs itself; Aurora's own pages, menus and launches with parameters still wait for the service. Measured with one restart: launch begins 9.74 s after power-on, process 9.79 s, visible 10.51 s (0.3.1 as first app: visible 14.83 s; 0.3.1 as Home only: 36.36 s and 39.30 s; 0.3.0: 41.07 s).

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. Done: cold start with Scarlet as first app, measured (TASKS.md "Now", item 21d).
2. Ask the owner whether to do the Eco button task (TASKS.md 21c: the first press after a start takes about 5 s, and quick presses in that time read the same mode). Not started; the owner has not answered.
3. Still open from 0.3.1, each with the owner present: the Wi-Fi switch pressed; the PC heading and Plex linking with a real code; banners; "Loading…" and a streaming service's list in Blue Crimson; the last review fixes; Blue Crimson and Tempest on the screen.

**Verified and how.** 315 of 315 JavaScript tests on the PC (repeated after the last one-line fix in `tv/first-app.js`). On the TV's Node, 301 passed and 0 failed in 43 files (all but `install.test`), before that last line changed; the first-app tests were repeated after it. Native checks exit 0 on the TV. coder-2.0 reviewed the change: 8.4, 9.3, 9.6 PASS. One fault was found after review and fixed: `first-app.js status` showed no setting, because ending stdin made luna-send quit. After the start: root there, both start scripts (aurora, inputhook) there, failsafe flag gone, and /home, /settings, /tv-settings, /bluetooth, /privacy and /status all answer 200. HDMI 3 was in front when the service answered, and Home did not come over it.

**Undo, tried on the TV.** `node /media/developer/aurora/first-app.js off` set the start input back to `off` and removed the start file (`status` shows both). Switched on again afterwards, start file the same as before.

**Not verified.** Home's picture in the 0.3.2 start (HDMI 3 was in front by the time SSH answered; the 0.3.1 first-app start's Home was seen complete in a screenshot). Aurora pages chosen before the service is up in a real start. A TV firmware update: from the code, the first start then still uses the old copy of LG's start file, and the service refreshes it about 2 minutes later.

## Earlier stop point · 2026-12-23 · Scarlet 0.3.1 (superseded by the stop point above)

**On the TV since about 12:16 local:** Scarlet 0.3.1, service and Aurora 2.8.0. Scarlet is Home by the owner's request; HDMI 3 was in front at the deploy and stayed. Installed files compared with the checkout: 78 the same. Committed as 6f1aa19; Crimson and main are the same on GitHub (main updated on the owner's word). Numbers are in [the round's record](docs/verification/round-2026-12-23.md).

**Where work stopped.** Code, deploy and checks are finished for 0.3.1. Nothing in the code is half-done. The cold-start restart is done (owner: "Restart it"): power-on 12:18:37 local, Scarlet visible 36.36 s after power-on, against 41.07 s with 0.3.0; HDMI 3 came in front at 43.42 s and Scarlet stayed running. The baseline is 0.3.0 with Scarlet visible 41.07 s after power-on (restart at 11:10 local); expected with 0.3.1 about 39 s. Changes: `scarlet/src/faces.rs` (fonts a part at a time), `scarlet/src/gl.rs` (`Shaders` keeps compiled shaders in `shaders.bin`; `text()` draws enlarged text at its final size), `scarlet/src/first.rs` (Home kept in Scarlet's own folder, mode 600, and shown until the service answers; settings refused with a message until then), `scarlet/src/crimson_pages.rs` (TV eight across, Anime seven across), `scarlet/src/pc.rs` (says why the PC page is empty and links Plex by a code), new `scarlet/src/banners.rs`.

**Where to continue, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. Done: the cold-start restart with 0.3.1 is measured and recorded in TASKS.md item 21a.
2. With the owner present, look on the screen at what is not yet seen: the Wi-Fi switch pressed (`scarlet/src/system.rs`); the PC heading and Plex linking with a real code, then the PC page with the real Plex server; banners; "Loading…" and a streaming service's list in Blue Crimson; the last review fixes.
3. Measure 50 different syllables on the C4 before any change to `scarlet/src/faces.rs`. Only then consider the coder-2.0 idea of reading single characters instead of groups of 16.
4. File the reports kept on the TV once GitHub CLI is installed on the PC (not found on 2026-12-23).
5. Still not tried on the screen, each only with the owner's OK: sound, HDMI-signal and voice TV settings; Bluetooth disconnect; the hosted episode player; Tempest and other themes.

**Verified and how.** 304 of 304 JavaScript tests on the PC. Native checks exit 0 on the TV (offscreen, `SCARLET_PBUFFER=1`). Frame meter on the screen before the last review fixes: Home with drawer 59.95 fps, TV 59.94, Anime 59.95, at most one late frame per 30 s. Fonts: slowest part 2.8 ms (LG's font) and 6.1 ms (the signs); 2268 characters compared to the pixel. On the screen: Home with the highlighted HDMI button, TV and Movies, Anime and Discover, Quick Settings with the hold menu and the add list, the Wi-Fi panel, Launcher settings with the hold menu, the PC page's message, Quick Settings and the input picker over HDMI 3 (on screen after 20 and 4 ms in the service log), YouTube thumbnails Normal and Small (setting restored). The Wi-Fi repair of 2.8.0 fixed a real dropout after the wake at 09:09:47 UTC; the TV answered again 11 s later.

**Not verified.** The Wi-Fi switch pressed, banners, "Loading…", a streaming service's list, the PC heading, Plex linking with a real code, and the last review fixes on the screen.

## Earlier stop point · 2026-12-23 · Scarlet 0.3.0 (superseded by the stop point above)

**On the TV since 2026-12-23 07:10:** service and Aurora 2.8.0, Scarlet 0.3.0 installed and matching the checkout. Aurora is Home: the owner set it back at 05:06, and the deploy left that alone. To make Scarlet Home: `.\tools\home-launcher.ps1 -To scarlet` (it opens Scarlet at once). Settings from before: `/media/developer/aurora/settings-before-2.8.0.json`. Both gates passed at 9.6; numbers in the [round's record](docs/verification/round-2026-12-23.md).

**What is built** (the owner's 23 tasks, numbered as in [TASKS.md](TASKS.md) and the [round's facts](docs/verification/round-2026-12-23.md); none of it is seen on the TV screen yet except where the facts say so):
- Separate programs: Home is chosen on the PC with `tools/home-launcher.ps1 -To scarlet|aurora` (POST `/scarlet/home`, `tv/aurorad.js`). Aurora opens when Scarlet does not start; the web overlay answers when the native panel fails twice.
- Scarlet's own parts: `scarlet/player/` (its web player, package com.aurora.scarlet.player), `scarlet/assets/settings.json` and `drawer.json`. Catalogs and title pages are native (`scarlet/src/catalog.rs`, `title_page.rs`).
- Settings and places: `scarlet/src/settings.rs` with `scarlet/assets/settings.json` (13 Launcher categories, 12 TV categories, per-part `layouts.<part>` and `themes.<part>`), `tv/scarlet.js` (settings bridge, `migrate`, `recentMenus`, `homeReturns`), `scarlet/src/places.rs` (`keepPlaces`), `scarlet/src/system.rs` (Wi-Fi, Pixel Cleaning and app deletion panels).
- Blue Crimson designs: `scarlet/src/crimson.rs` and `crimson_pages.rs` (design in `docs/design-blue-crimson.md`); the first layout Tempest in `scarlet/src/tempest.rs` (`docs/design-tempest.md`). Clock and weather beside the clock: `scarlet/src/clock.rs` (`clockWeather`, "Alternate clock").
- Navigation check: `scarlet/src/navigation_check.rs` (7 pages x 3 layouts, every way to close Quick Settings, the picker and Recently opened).
- Service: `tv/ssh.js` (`lanPresence`), `tv/plex-route.js` (static route goes while the Plex computer answers directly), `tv/aurorad.js` (`pointerMoved`, `noteMedia`, `catalogInFront`, `fromScarlet` and `authorizedApp`, power poll every 30 s, `launchHome`, `watchScarletStart`). Removed: `checkSshOutside` and its log line; `nativePanels`, `scarletTvGrid`, `scarletAnimeGrid` and `crimson` are retired settings (`RETIRED_SETTINGS`).
- Install and release: `tv/install.sh` goes on past a package that cannot be installed and says so at the end; the release archive content is set in `native/package-release.cjs` (Scarlet's kit, panel and player).
- Review: `.claude/agents/debugger.md` (Sonnet, high effort) ran first; the main session confirmed, coder-2.0 fixed.

**How to test.**
- JavaScript: `node --check` on every changed `.js` file, then `test/*.test.js` on the TV's Node (RULES 9). Run one test run at a time (RULES 16).
- Native, offscreen: `node scarlet/build.cjs --diagnostics` builds `scarlet-check`. On the TV, run it with `SCARLET_PBUFFER=1`, one run at a time, and never while the picture is being watched without the owner's OK.
- Pictures: add `SCARLET_SHOTS=<folder>`. Choose a theme with `SCARLET_CRIMSON=<bc|scarlet|liquid|midnight|tempest>` or a set of pages with `SCARLET_PAGES=<own-l|own-t|other>`.
- Full build: `node scarlet/build.cjs` builds the 32-bit and 64-bit programs together.
- Last results: 304 of 304 JavaScript tests, all native checks exit 0 on the TV ([record](docs/verification/round-2026-12-23.md)).

**What to do next, in order** (anything on the TV needs the owner's OK first, RULES 3):
1. With the owner present, look at the round on the screen: Home, Quick Settings, the picker, Recently opened, TV, Anime, PC and the settings, in each layout and theme (Tempest first). Check the navigation of task 10 and the places of task 8.
2. Frame meter on the screen (open list in TASKS.md).
3. Cold start (task 21): only when the owner gives full control of the TV.
4. Older screen checks, each with the owner: YouTube sizes; sound, HDMI signal and voice TV settings (ask first); Bluetooth disconnect by name; the slow first title page; screen glass 10, 50, 100 % and Midnight over HDMI; the PC page with the real Plex server.
5. "Check for updates" is gone from Scarlet only. Aurora keeps its own row (`app/settings-ui.js`), and the service refuses to install Aurora's release while Scarlet is Home.
6. Re-score with coder-2.0 and layouter-2.0 the two small changes from the 2026-12-22 round (`tv/bluetooth.js` sound routing; the Recents clock fade).

**Checked and not checked.** Checked: the offline checks above, the pictures drawn offscreen on the TV and reviewed, the live SSH test. Not checked: anything on the TV screen (everything visible of this round), frame times, and a real Wi-Fi dropout with the new repair. Keep the TV on after tests (RULES 8).

## Earlier stop point · 2026-12-22, evening · branch Crimson · Aurora 2.7.2 (superseded by the stop point above)

Version on the TV: Aurora 2.7.2 and the newest Scarlet, installed on 2026-12-23 with HDMI 3 in front, which stayed in front. **Scarlet is Home**: the owner chose it with the Home launcher switch, which worked. The launcher's and the service's files match the checkout, `/scarlet/home` says `latest: true`, and 259 of 259 JavaScript tests pass on the C4. Launcher settings from before: `backups/settings-before-2.7.0.json`. The first deploy of this round was on 2026-12-22 at 19:18. Checked read-only afterwards: 66 of 66 installed files match the checkout (`install.sh` is not installed, by design); /settings, /tv-settings, /bluetooth, /privacy and /scarlet/home answer; one waiting `scarlet-panel` of the new build; the launcher settings are unchanged except the three retired keys. Copy of the launcher settings from before: `backups/settings-before-2026-12-22-evening.json` in Aurora's folder on the TV. `deploy.ps1` bundles all of `dist/`: move `dist/private` out first and back afterwards. The release packages are built in `dist/` (ignored by Git). Keep the TV on after tests (RULES.md 8).

Checked: 252 of 252 JavaScript tests on the C4 (Node 20.12.2) and on the PC; all native checks pass offscreen on the C4 (exit 0). Critics, final round: Layouter 2.0 gives every part 9.5 or more (Home 9.7, tints 9.6, Blue Crimson theme 9.6, Quick Settings, picker, Recents, TV, Anime, PC 9.6, settings 9.5). Coder 2.0 gives 9.6 overall and PASS (Bluetooth 9.5, code only). After those scores two small changes were made and tested, not re-scored: safer sound routing in `tv/bluetooth.js`, and the clock's fade under Recents.

Seen on the TV (2026-12-22, 19:21 to 19:29, pictures of the menu layer over HDMI 3 and in Aurora): Quick Settings, picker and Recents with a tint and in Blue Crimson; Screen glass 10, 30, 100 %; menu brightness 30, 50, 100 % live in an open panel; Aurora Home and the picker with the blue tint. The Bluetooth list showed a real pair of earbuds; the owner connected them with OK, the sound went to them, and back to Optical when they left. A search ended with BACK.
Found there and fixed: the clock in the waiting panel stood still (`shell.rs`, `update_clock` in panel mode); Aurora threw an error when it should read its settings again (`app/main.js`, `readSettings`); the Bluetooth tile in Aurora still said "TV settings". Aurora 2.7.0 also hides Fast panels, Blue Crimson and Home launcher where Scarlet's package is missing (`scarletKit` in `settingsResponse`).

Aurora's release notes from 2.5.3 to 2.6.10 were compared with Scarlet's own screens (2026-12-22). Two fixes were missing and are in now: the Caps key for names, and a stream that breaks goes on from the same place. Aurora's `main` had no fix that the shared code lacks. Reviews: coder 9.6; layouter 9.3 for the Caps key, 9.6 expected with its fix, which is in (not scored again).
A real break during playback has not been seen on the TV.

From the owner on 2026-12-23, done and used by the owner on the TV: the Magic Remote's pointer works on Scarlet's Home (the cause was `SDL_ShowCursor(0)`, see docs/ARCHITECTURE.md), and the Guide button switches the menu brightness between 100 and 30 %. Also fixed: Home from another app lands on Scarlet's Home and not on the page it was left on (`launchHome`, `scarletHomeDue`, `asked`); the Blue Crimson page in Aurora's settings opens (`test/undefined-names.test.js` finds such names in every script). Coder 2.0: 9.6, PASS.
Scarlet's launcher settings say Scarlet, with its own version (`brand` and `meta` in `scarlet/src/settings.rs`); the version is in `scarlet/Cargo.toml`, `Cargo.lock`, `appinfo.json`, `panel.json` and the package names in `bundle.sh`: raise all together.

Where work stopped: nothing is half-done in the code. Still open:
- Frame meter on screen: Home, an open Anime card, PC, settings in columns, the deck opening, a Recents row closing.
- Bluetooth: disconnecting by name was not tried; the earbuds left by themselves.
- F2: 33 TV settings (picture, motion, screen, pointer, general) were changed one step on the TV, read back and undone on 2026-12-23. F3: 2,205 values compared before and after; the pointer's shape was the only one left over, was put back and is now covered by the undo (`put` in `tv/tv-settings.js`). Not tried: sound, HDMI signal (deep colour, input delay, SIMPLINK) and voice guidance, because they interrupt what is on.
- YouTube thumbnail size on the real TV.

Built, per task (not seen on the TV yet unless stated):
- A Magic Remote: `scarlet/src/magic.rs`.
- B Blue Crimson, parts B1 to B10: setting `crimson` (switches: theme, home, quick, picker, recents, tv, anime, pc, settings). Code in `scarlet/src/crimson.rs` and `scarlet/src/crimson_pages.rs`, colours in `scarlet/src/tints.rs`. Switches are in Launcher settings > Appearance > Blue Crimson, in both launchers. Drawn by Scarlet only.
- C Anime audit fixes, including the subtitle timing steps.
- D Tints in both launchers: `scarlet/assets/tints.json`, `scarlet/src/tints.rs`, `stain` in `scarlet/src/ui.frag`, `body.tinted` in `app/themes.css`, `test/tints.test.js`.
- E Screen glass, Glass transparency and Liquid Glass tint.
- F Native TV settings: `tv/tv-settings.js`, `scarlet/src/tv_settings.rs`. F1 done: backup `/media/developer/aurora/backups/tv-settings-2026-12-22.json` (keep it).
- G LG restyling removed (G1). The toggle for the native settings (G2) and the swap back (F4) are built, not checked on screen.
- H and I YouTube: logo size and thumbnail size in `tv/youtube.js` and `tv/youtube-page.js`.
- J Menu brightness: setting `uiLight` (100 or 30 %) replaces `uiDim`.
- K Home 1 to 1 with Aurora.
- L Bluetooth list: `tv/bluetooth.js`, GET/POST `/bluetooth`, `Section::Bluetooth`, `hooks.bluetooth`. It uses LG's own services `btaudiosrc` and `bthidmanager`, read from LG's settings page. The Magic Remote is not in the list. Sound goes to Bluetooth on connect and back afterwards (saved state in `bluetooth-before.json`).
- M The Guide button (362) switches the menu brightness (`stepUiLight` in `tv/aurorad.js`); GREEN held did it until 2.7.1.
- Older items done: player bar, wheel and question fades, Recents tile and × ease, fireworks fade in and out 0.4 s.

Continue in this order (anything on the TV needs the owner's OK first):
1. Done: deployed on 2026-12-22 at 19:18. `tv/install.sh` got one small change just before: a leftover style mount that cannot be removed no longer stops the install.
2. With the owner present, check on screen: the frame meter list above, Blue Crimson pages, tints, Magic Remote keys and the pointer.
3. Bluetooth: with the owner's device and OK, connect and disconnect one device; check the sound goes to Bluetooth and back.
4. F2: ask the owner, then check each visible and audible setting. F3: restore exactly from the backup above and keep the backup file.
5. Re-score the two small changes (`tv/bluetooth.js` sound routing, the Recents clock fade) with coder-2.0 and layouter-2.0 (RULES.md 15).
6. After the doco pass, commit and push to Crimson with git-pusher, when the owner agrees.

Checked and not checked: the JavaScript and native checks above are offline checks. Not verified: anything on the TV screen, Bluetooth with a real device, F2 settings, YouTube sizes and GREEN on the TV, and the deploy.

### Afternoon stop point (superseded by the evening stop point above)

Checked: JS tests on the PC all pass; native checks pass offscreen on the C4 (exit 0). Not run yet: JS tests on the TV's Node, release build.

Built, waiting for a new critic score (last: Home 8.9, code 9.0, Anime 9.0; all findings applied):
- Magic Remote (`scarlet/src/magic.rs`), YouTube logo and thumbnail size (`tv/youtube.js`, `tv/youtube-page.js`), Dim menus (`uiDim`), Home and glass edges, Screen glass and Glass transparency.
- Native TV settings (`tv/tv-settings.js`, `scarlet/src/tv_settings.rs`, web pages in `app/settings-ui.js`). 25 invisible settings were written, read back and undone on the TV. The visible and audible ones (picture, motion, sound, HDMI, pointer) are NOT verified: ask the owner first.
- LG restyling removed: `tv/tv-settings-glass.js`, `tv/tv-settings-glass.css`, `test/tv-settings-glass.test.js`, settings `glassTvSettings`, `ccGlassButtonManaged`, `tvSettingsLayout`.
- 13 Anime audit fixes, and BACK to Scarlet for the TV catalog too. Not seen on the TV. Not done: two quick relative subtitle-offset picks can lose one step.
- Tints: the new colours are in Scarlet only (`scarlet/assets/tints.json`, `scarlet/src/tints.rs`, `stain` in `ui.frag`, `stained` in `render.rs`). No picture of them has been looked at.

Continue here:
1. Tints in Aurora: `docs/design-tints.md` section 7. `app/themes.css` (the eight `--glass-color` lines), `glassAt()` in `app/main.js` (background positions), `app/pc-appearance.css`, `app/catalog/glass.css`, the property list in `app/catalog.js`. Until then the two launchers show different tints. Add `test/tints.test.js` (tints.rs names it; it does not exist yet), fix the glassTint text in `scarlet/src/dialog.rs:60` (still names Glass TV settings), refresh `scarlet/aurora-ui.json`.
2. Blue Crimson: `docs/design-blue-crimson.md` (ignore its old-themes part; background shader mode 18, because 17 is the outline). Nothing built.
3. Smaller open tasks, critic rounds to 9.5, a test for `tv/tv-settings.js`, docs, release build, deploy only when the owner agrees.

On the TV from this work: the settings backup `/media/developer/aurora/backups/tv-settings-2026-12-22.json` (keep it, F3 needs it) and the temporary folder `/tmp/scarlet-probe`.

## Earlier stop point · 2026-12-22 · branch Crimson · gate passed, native panels on the C4

Version on the TV: Aurora 2.6.10 is Home (version number unchanged) and HDMI 3 is in front. Its content is the tree at commit 17874dc plus the later round (native panels, the YouTube screensaver rule, the PC and TV shelf text fixes). All of it is deployed on the C4 on 2026-12-22 and will be committed after this records pass. Scarlet 0.2.0 is installed, but one build older than the kit the last deploy put there: `GET /scarlet/home` reports latest false. The next Home switch installs the newest kit first. The `scarlet-panel` process already runs the newest build. The TV is under the agent's control until the owner asks for it back. Keep it on and use screen off when needed; do not switch it off after tests.

Gate PASSED. Layouter 2.0: TV, Anime, Launcher, Title pages, PC, and Quick Settings, input picker and Recents over HDMI 3, all 9.5. Coder 2.0: TV 9.6, PC 9.6, Launcher 9.6, Anime 9.6, Title pages 9.5, native panels 9.5, whole change 9.5. The critic round that started with round 4 is finished.

Measured on screen: frame meter (30 s per page) Home 59.95 fps, TV 59.94, Anime 59.91 to 59.94, Settings 59.95, Title page 59.95, PC 59.95 (stand-in posters from the Anime page, because the Plex server was off); 0 to 2 late frames a page; longest frame while a page opens 19.5 to 25 ms; Scarlet's own start 47 to 50 ms. The late frame every 10 s is gone; cause proven: aurorad opened 19 empty `/dev/input` nodes every 10 s (it now reads `/sys/class/input`). The slow first title page did not show on screen (longest opening frame 19.5 ms). Scarlet dying after the Home switch: Aurora in front in about 3 s. Scarlet unable to start: Aurora Home again after 15 s.

Native panels over HDMI 3 and other apps (setting `nativePanels`, on by default): Quick Settings, the input picker and Recently opened run as the `scarlet-panel` process (see [native panels](docs/scarlet-panel.md)). Screen glass off: starts to show 83 to 140 ms after the button, fully shown at 243 to 300 ms, focus at 58 to 60 fps; Recently opened loses 1 to 5 frames. Screen glass 30 %: 344 to 403 ms. The old web overlay for comparison: 104 to 1783 ms, 1.3 to 46 fps, freezes of 200 to 766 ms. Tested on screen: frozen process, killed process, a binary that cannot start, five quick presses, the setting off and on, the screensaver (idle and the Movies button), screen off with a panel open. Not tried: full standby with a panel open, a memory shortage, another SDL version.

YouTube and the screensaver: a preview is never interrupted; the screensaver starts after the preview ends (on the TV: 40 s of preview with no screensaver, then 9 s after its end). A preview stuck at "loaded" counts as not playing after a full idle time; that case is covered by a unit test only.

Other fixes: the PC page no longer cuts names at the top edge when scrolled; TV shelves no longer cut text for any shelf order. The meter build reads `/tmp/scarlet-meter.last` to limit pages; panel openings go to `/tmp/scarlet-panel.txt`.

Checks: 238 of 238 JavaScript tests on the C4 before the last two-line change (longer idle times kept in the stuck case), 238 of 238 on the PC after it; 29 of 29 native checks; 63 pictures.

Open: the owner's tasks A to G (not started; see TASKS.md); screen glass delays the panels by about 0.25 s (idea: bring up the empty window during the capture); Recently opened loses frames over HDMI 3 (idea: a 0.26 s slide as in Aurora); the PC page with the real Plex server; the Picture mode panel height; Quick Settings starting on Picture mode instead of Soundbar; the GitHub label `crash-report` is still missing.

Not verified: the PC page with Plex; the slow first title page on screen; the panels in full standby or with a memory shortage; another SDL version; screen glass levels 10, 50 and 100 % and Midnight over HDMI 3.

### Earlier stop point (17874dc, round 8, 2026-12-22)

Version on the TV at that point: Aurora 2.6.10 is Home (version number unchanged) and runs the content of commit 17874dc, deployed at 11:19 with HDMI 3 in front. `deploy.ps1` ended with exit code 1 only because the stored bug report could not be filed (GitHub label `crash-report` is missing); the install succeeded. Scarlet 0.2.0 is installed with the release binary (SHA-256 checked after the meter run). The TV was put back afterwards: Aurora Home, HDMI 3, screen off, temporary files removed. Nothing after 17874dc is deployed. Gate 9.5 is NOT passed.

Done on the screen on 2026-12-22, with the owner's OK. Home switch, driven through `POST /scarlet/home` (the Launcher settings click was not tried): switching to Scarlet installed the latest kit and opened it, and it was still Home 20 s later; Home from HDMI 3 opened Scarlet; switching back opened Aurora and closed Scarlet; Home from HDMI 3 then opened Aurora; `settings.json` was the same as before. Not tried on screen: Scarlet refusing to open, hanging or crashing (unit tests only). Frame meter on 17874dc (30 s per page, a key every 250 ms; the first 5 s of each page were not measured in that run): Home with the drawer 59.91 fps, p99 18.6 ms, 3 frames above 25 ms; TV 59.88 / 19.0 / 4; Anime 59.81 / 19.3 / 5; Settings 59.91 / 18.1 / 3; Title page 59.88 / 18.1 / 3. PC INVALID: the Plex server was unreachable and the page was empty. The meter draws each frame twice (letters pass plus real pass), so its processor times are higher than in normal use.

Round 8 scores (on 17874dc). Layouter: Anime 9.5 PASS; PC 9.5 HOLD (only the missing measurement); TV 9.4; Launcher 9.4; Title pages 9.4 HOLD. Coder: Launcher 9.5 PASS; Anime 9.5 PASS; PC 9.5 HOLD (measurement); TV 9.4; Title pages 9.2; this change 9.3 HOLD. Smoothness while navigating is no longer a reason to hold.

Fixed after round 8: built and checked in the background, NOT deployed, NOT scored again.
- `tv/aurorad.js` `inputNodes` / `scanInputs`: every 10 s the backend opened 19 empty `/dev/input` nodes (273 ms and 77 processes per scan on the C4). It now reads `/sys/class/input` (0.8 ms, no processes). This is the likely cause of the one late frame every 10 s seen on every page; the timing fits, but it is proven only once the meter runs again. New test `test/input-nodes.test.js` (3 tests).
- `scarlet/src/render.rs`: TV Watched no longer cuts the next shelf's names at the bottom edge; Top 10 numerals are prepared one per frame (`Gpu::numerals`).
- `scarlet/src/title_page.rs`: the cast shelf draws every visible face (it left out the 11th); a shelf heading no longer stands alone on the bottom edge.
- `scarlet/src/gl.rs` `bake`: the glass uses the wallpaper drawn 60 px larger on each side, as Aurora does; `warm` also prepares the title pages' letters while idle.
- `scarlet/src/meter.rs`: logs to `/tmp/scarlet-meter.txt` on the TV: layout, theme, font, page openings (first 5 s), and for each late frame its uptime, processor time, update time and new letters. The meter build ignores the idle screensaver.
- `scarlet/src/shots.rs`: 14 cast members; new picture `title-cast` with an assert.

Checks on the C4 for this tree: 228 of 228 JavaScript tests; syntax clean; 29 of 29 native checks; 56 pictures drawn. Release packages and the meter were rebuilt. The 17874dc checks (225 JavaScript, 7 scarletd tests, `compare` with 0 differences for /settings, /privacy and /services) were not repeated after the fixes.

Slow first title page: NOT gone. It took 199, 52.8, 129.5 and 24.5 ms in four runs; each time one page was read from storage in the letters pass. Not yet measured on screen; the meter now logs it.

Where work stopped: no code is half-done. The fixes above are in the tree only. The late-frame cause is open until a meter run on the TV.

Continue in this order (anything on the screen needs the owner's OK first; ask before each):
1. About 6 minutes of TV screen with the owner present: deploy the tree in the background with HDMI 3 in front (`node scarlet/build.cjs`, `sh build.sh`, `.\deploy.ps1`). Then run the meter (see below). Check that the 10 s late frame is gone, the TV frame at step 3 (41 ms, with 19.8 ms processor time in an earlier run) and the page openings. Capture Scarlet's and Aurora's Home side by side for the glass colour. Run the PC page only if the Plex server is on.
2. Both critics' last score, with the meter and the Home results added. Gate 9.5 needs 9.5 on the items they still hold (PC and title pages).
3. Then the owner's tasks A to G (see [TASKS.md](TASKS.md), "New from the owner (2026-12-22), not started"). Nothing in them is started.

How to run the meter (owner's OK needed): build with `node scarlet/build.cjs --frame-meter`; keep a copy of the installed `/media/developer/apps/usr/palm/applications/com.aurora.scarlet/scarlet`; close Scarlet; put `scarlet-meter` in its place under the same name; launch `com.aurora.scarlet`; wait about 4 minutes without polling; read `/tmp/scarlet-meter.txt`; then restore the release binary and compare its SHA-256.

Not verified: the Launcher settings click for the Home switch; Scarlet refusing, hanging or crashing; the PC page; the late-frame cause; the first title-page frame on screen; the critics' scores after the fixes; the fixed build on the TV (not deployed).

### Earlier stop point (23:33 deploy)

On 2026-12-21 (23:33 local), branch Crimson, the owner asked for a deploy of this tree. It was deployed with HDMI 3 in front, and HDMI 3 stayed in front. The critic gate was NOT passed (last scores 9.1 to 9.5). Aurora still reports version 2.6.10, but its content is now this tree. Scarlet 0.2.0 is installed on the TV in the background and has not been opened. `GET /scarlet/home` reports installed true, latest true, scarletHome false; Aurora is still Home.

What was checked: the installed aurorad.js, privacy.js, services.js, wallpapers.js, settings-ui.js, catalog/tv.js and the Scarlet kit match this checkout by SHA-256. The privacy fix is live: GET /privacy answered and acr2 did not start. The LG Sports alerts process was not running. 219 of 219 JavaScript tests pass on the C4 (new: `test/scarlet-home.test.js`, 7 tests). The 29 native checks last ran before the version number change, on the same Rust source. The deploy script could not file the TV's stored bug report on GitHub because the label `crash-report` does not exist in the repository; the report stays on the TV.

NOT done: the Home switch has not been tried on the TV screen in either direction, because HDMI 3 was being watched. This change has not been reviewed by the critics. Home swap: Launcher settings → System → Home launcher, in both launchers. Switching to Scarlet installs the kit from `/media/developer/aurora/kits` when it differs from the installed copy, so the switch always opens the version of the last deploy. If Scarlet is already Home when a new version is deployed, the new one is installed only at the next switch. New safety: `watchScarletStart` in `tv/aurorad.js` makes Aurora Home again 15 s after Scarlet opens as Home if Scarlet has not asked for its keys.

Continue in this order: (1) with the owner present, try the Home switch both ways on screen. (2) Then the round 3 list below. Its first items are the critic re-runs and the slow first title frame.

Earlier entry, before the deploy (kept for history): on 2026-12-21 (late evening local), branch Crimson, the session stopped at about 91 % of the owner's 5-hour limit. Work was in round 3 of the 2.0 critics. The TV then ran Aurora 2.6.10 and nothing was deployed.

Last critic scores (given before the final fixes). Coder: change 9.5, launcher 9.5, PC 9.5, TV 9.4, Anime 9.4, scarletd 8.6. Layouter: change 9.3, launcher 9.4, PC 9.4, TV 9.1, Anime 9.1. The 9.5 gate is NOT passed. Round 3 fixes were applied after those scores and have not been re-scored: a blurred wash of the title's art on title pages (`Pixels::wash` in `scarlet/src/gl.rs`); scarletd one thread per connection, at most 48, write timeout, no polling; PC library pills no longer cut short names (`scarlet/src/pc_grid.rs`); the "Episodes" heading fades before the header (`scarlet/src/title_page.rs`). The last two Rust edits were not drawn or looked at. All 29 native checks passed after them; 212 JavaScript tests passed just before them.

Checks on the final tree, on the C4: 29 of 29 native checks (`SCARLET_PBUFFER=1`) and 212 of 212 JavaScript tests. Frame times: with Aurora idle in front, 95 % of frames took 7 to 16.5 ms (measured before this round's last changes). With HDMI 3 in front, about 30 to 40 ms per frame in a test that waits for the GPU on every frame. 60 FPS over HDMI is NOT shown. First title-page frame CPU time varied from 23 to 595 ms between runs; the cause is unknown. Not verified: anything on the live screen, deploy, live playback, frame rate over HDMI, scarletd on the TV.

Bug found through scarletd: `tv/privacy.js` looked for on-demand services in `/usr/share/dbus-1/system-services`, but webOS keeps them in `/usr/share/luna-service2/services.d`. So every GET /privacy (opening the privacy page) started LG's screen-recognition client acr2. The guard in resetAdId could never refuse. Fixed in the checkout with a test; the installed 2.6.10 still does it until deploy. During this session, read-only status requests (including my own comparison) started acr2 on the TV for a short time; it was off again afterwards. Consents and Live Plus were off; it was not active.

scarletd (new, `scarletd/`): static 64-bit AArch64 musl Rust backend, 629 KB, about 0.6 MB resident. Answers read-only GET /settings, /privacy, /services and /health (`serve`, port 7790); every write returns 405. Not installed, not in the kit, not packaged. `/privacy` has 0 differences from `tv/privacy.js` on the C4 (140 ms against 591 ms for a fresh Node process). `/settings` differs in one field, `scarlet`, because the installed aurorad 2.6.10 does not send it. It has no unit tests. `tables.json` is generated by `scarletd/tables.cjs`; `build.sh` refuses a stale one.

Commands (the scratch scripts are temporary; use these instead): `node scarlet/build.cjs --diagnostics` builds `scarlet-check`; run it on the C4 with `SCARLET_PBUFFER=1` for the checks, and add `SCARLET_SHOTS=<folder>` for pictures and frame times; `sh scarletd/build.sh --compare` builds and compares the backend. Toolchain is on this PC only: `PATH=~/.cargo/bin:/c/Users/Admin/tools/node` and `WEBOS_SDK=C:/Users/Admin/tools/webos-sdk`.

Continue next session, in this order: (1) re-run both critics. Give Layouter the pictures drawn by the diagnostics build (`SCARLET_SHOTS`), including pc-cinema, pc-showcase, pc-midnight-pill and the title-* pictures. (2) Find the slow first title frame: time the dry pass in `Shell::present` (`scarlet/src/render.rs`), and draw title-classic before title-page. (3) Measure 60 FPS over HDMI with the `--frame-meter` build, only with the owner's OK, because it shows on the TV. (4) Build with `node scarlet/build.cjs`, then `sh build.sh`, then deploy in the background (`.\deploy.ps1`), with HDMI 3 in front. Verify read-only: mountinfo stubs, sportsalarm gone, /privacy does not start acr2, /scarlet/home. (5) Then the open list in TASKS.md: player fades, tiles wrapping, Recents and fireworks easing, texture release while hidden, HDMI status subscription, remaining web hand-offs, hosted playback, HDMI overlay, and on-screen checks with the owner. scarletd still needs unit tests and a `compare` that checks more than the number of blocked names before it may replace aurorad.

Rule: review agents must not run `git checkout-index --prefix="C:/..."` from the checkout. It creates a folder named `C:` in the repository, which `git add -A` could follow into the real drive. It happened twice and was removed; nothing from it was staged.

Older history is kept below.

This file tells whoever picks this up next (a person or an AI session) where things stand.
**Read [RULES.md](RULES.md) first.** For current status, see [TASKS.md](TASKS.md). For how the parts
fit together, see [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md); for using it, [README.md](README.md).

## Earlier TV state (2026-12-22; superseded by the stop point 2026-12-23 above)

**The owner gave the agent control of the TV for tests (2026-12-22), until the owner asks for it back.** Aurora 2.6.10 is installed and is Home; its content is commit 17874dc plus the later round (all deployed 2026-12-22). Scarlet 0.2.0 is installed; it was opened on screen on 2026-12-22 for the Home switch test, and the release binary was restored afterwards. Both idle delays are 15 seconds. HDMI 3 was in front during the deploy. Keep the TV on; use screen off when needed, do not switch it off after tests. Do not change the input without a test reason.

## Latest background work

The C4 passed 202 isolated JavaScript tests. The offscreen native checks cover the Watched featured area and services, search edits, Surprise me, Up Next, simulated caption timing and panel navigation. See [native playback](docs/scarlet-playback.md) and [the optional panel](docs/scarlet-panel.md). The panel IPK is in the native kit's optional directory. Never install it as part of the regular preview. Its compositor behavior is unverified. The active service and TV picture have not been changed in this round.

The next foreground comparison needs separate approval. First compare the current Watched layout and scrolling. Then check real media, pause, captions, language switching and exit. Test the optional panel last, with the web overlay retained and the original foreground recorded. Keep the device on Aurora outside those tests.

See the [C4 measurements](docs/verification/scarlet-0.1.md) and [outstanding tests](TASKS.md). The three foreground phases reached 59.85–59.88 FPS before later playback and layout changes. Previous runs were at a different cadence. No HDMI overlay speedup has been established.

The native player is an opt-in TV preview. The wheel can select quality, soundtrack and server from eligible relay sources. Back discards a draft. Apply waits for the old media session to close. Source selection and paused handoff passed isolated checks. Actual decoding and audio are still untested. The media thread owns the webOS Luna session, while SDL owns the window and GLES controls. Diagnostics disable real session creation. Native image processing uses the AArch64 helper and has an ARMv7 fallback. Keep the graphics process ARMv7 for the C4’s installed SDL, GLES and media libraries. Preserve the shared path for hosted sources, incompatible subtitle tracks and Anime.

The shared launcher, overlay, catalog-list module and backend belong to one build. The mirrored data is separate from the shared catalog storage. The shared document must run to seed the library and search cache. Pending per-title changes are reapplied on entry. Do not commit screenshots, viewing history or stream addresses. The latest test notes take precedence over older entries below.

## Earlier session

**State on 2026-12-18.** The C4 uses the original Aurora 2.6.8 for Home and startup. Scarlet was uninstalled, the saved preferences match the earlier backup and the TV was returned to HDMI 3. This is the private Kurrokin/scarlet repository. The upstream Aurora repository stays separate. The owner authorized the temporary testing session, which has ended. Do not open menus, switch inputs, relaunch apps, deploy or restart services during viewing. The Wi-Fi Direct guard is enabled locally with permission. Miracast is off. See [the crash investigation and measurements](docs/verification/2.6.7.md). Future on-screen testing needs separate permission.

**Latest C4 session.** SSH recovered. The C4 ran the indexed GLES renderer and native Movies, Shows, Discover and Schedule in a temporary preview. Network remote keys applied an Action filter in Shows and moved to the next Discover page and back. The two-second testing mode ended. Aurora 2.6.8, the original settings and HDMI 3 were restored. The last schedule fix ran from an isolated directory. No Scarlet package remains installed.

**Next work.** Follow the [ordered test checklist](TASKS.md). Keep the preview opt-in. Check actual playback, frame times and the remaining layout combinations before changing defaults. The new SCI2 worker and shell ship together. The graphics shell requires the C4’s ARMv7 libraries.

**Current development.** See [the build guide](scarlet/README.md) and [C4 results](docs/verification/scarlet-0.1.md). The reference is Aurora 2.6.8 at b06aef7. The C4 passed 182 JavaScript checks and both decoder modes. The foreground checks cover a subset of catalog actions. The C4 runs the separate Aurora release. Testing mode used a two-second idle timeout. After the comparison the original settings were restored byte for byte. The saved normal timeout is 60 seconds.

The native shell now draws the main launcher screens, six PC library layouts, foreground Quick Settings, both settings menus, profile switching, timer, volume and fireworks. The two integrated players share the green-button pointer guard in app/catalog/motion.js. The full catalog and playback routes still use the existing webOS components. Keep the GPU catalog preview opt-in until its layouts, library, player and user preferences match. Further work includes physical remote checks and measuring frame timing and application returns. Get permission before changing what is on screen.

**2.6.5 · 2026-12-17.** Anime title page (default episode layout "Title page", stills from Kitsu / AniList through `tv/catalog-anime.js` kind `stills`) and "Thumbnails" layout; arrow moves glide in both catalogs (`glide()` / `focusScroll()` in `app/catalog/tv.js` and `anime.js`; new pages are drawn without a glide); wheel scrolls pages over shelves; player bar re-laid out (time left, transport centred); green on the timeline ignores a pointer twitch (`quietPointer`); Glass transparency (`glassClear`, `--glass-keep` in `app/themes.css`); Screen glass (`screenGlass`: Quick Settings and the picker over HDMI on a blurred screen picture, 30 % = the picker's old look; aurorad captures before opening, about 0.25 s); Codec and Layoutc reviews applied (instant picker over HDMI, Quick Settings first-frame values and slide-and-fade, `/status` from the subscription, deferred picker glass bake, `MALLOC_ARENA_MAX=2` in `tv/init.d/aurora`, batched catalog index saves, fireworks buffer release, catalog scrolling layers, settings Sidebar focus / Power pane / wheel / type / switch). Numbers in [docs/verification/2.6.5.md](docs/verification/2.6.5.md); open "measure first" items in TASKS.md (December 17, 2.6.5). 144 tests pass on the TV.

**2.6.4 · 2026-12-17.** Quick Settings → Wi-Fi has a switch across from the title (aurorad `/wifi/state` and `/wifi/power`; LG's connection manager, connman as the fallback; the TV rejoined its saved network in 1–2 s on the C4; the network it was on is kept in `state.json` as `wifiJoined`). Focus opens on the list, so a stray OK cannot cut the TV's only connection (no cable). The anime player shows Server 1 / Server 2 for HD-1 / HD-2; both players lost the −10 / +10 / +30 buttons (the timeline arrows and the remote's rewind / forward keys still jump). Codec reviewed it (findings applied); 142 tests pass on the TV. Every request of the 2.6.3 / 2.6.4 session is checked in [docs/owner-requests-check-2026-12-17.md](docs/owner-requests-check-2026-12-17.md).

**2.6.3 · 2026-12-16.** Local `main` was fast-forwarded to GitHub's 2.6.2 (`edad409`) first; the older local `aurora-2.4` commits (2.5.6 YouTube/Anime-tab items) stay on that branch and are superseded by 2.6.x. What changed and why: [release notes](docs/release-notes.md), [architecture](docs/ARCHITECTURE.md) (2.6.3), evidence in [docs/verification/2.6.3.md](docs/verification/2.6.3.md).
- TV episode skip: root cause found on the C4: the CDN answers a seek's open range with a 2.35 MB piece, the TV's media pipeline takes it for the end of the file and reports `ended`, and watched.cx then opens the next episode. Fixed with a stream relay in aurorad (`tv/stream-relay.js`, verified on the TV: a seek to 20:00 keeps playing) plus the Aurora TV Player guard as a safety net (aurorad attaches to the player page over the TV's DevTools port and installs `tv/tvplayer-page.js`). This lifts 2.6.2's "no script in the hosted page" rule for this one guard (no key, no launcher API, binding accepted only from the page's own main frame).
- TV exit route like Anime; new watched.cx-style title page (default episode layout, Font setting); anime next-episode fix and new Up next / Leave cards; settings switch text fix.
- Reviews: Codec (code) and Layoutc (layout and motion) are project agents in `.claude/agents/` (not in Git: `.claude` is ignored globally). Their findings were applied before deploying; both asked for checks on the TV that are listed under Not verified in the evidence file.
- Watched API setting (TV menu Settings → Connection, default on), from the owner's OpenAPI file of the Watched Fire TV app: catalog from the app API, direct streams in Aurora's own player; the website pages and Aurora TV Player are the fallback. Its stream lookup (`/server`) is rate limited ("Too many streams", 429) after many plays in a row.
- Measurements for the owner's questions (RAM, frame rates) are in docs/verification/2.6.3.md; the answers are in docs/owner-answers-2026-12-16.md.
- Owner's anime tasks of December 16 (episode thumbnails; a layout like the TV title page): done in 2.6.5.
- The owner allows Claude to take over the TV for Aurora tests without asking (2026-12-16); put it back on HDMI 3 afterwards.

**2.6.2.** Integrated ReWatched keeps direct video in its existing controls. Hosted movie and episode playback now uses Aurora TV Player, a hidden component bundled with Aurora. It opens the provider’s own player at watched.cx without launching LG Browser. Website shortcuts and Live TV still use the browser. The player has its own webOS storage. Phone approval from a different browser or app may not carry over. Sign in once in the new player when prompted. Watched controls session expiry and can require another confirmation. Aurora does not copy credentials or change that expiry.

**2.6.1 · December 14.** Launcher settings → TV & streaming now contains both TV tab and Anime tab. Each independently chooses Integrated or the corresponding standalone app. Watched 26 has been removed from the choices. Its saved selection falls back to integrated ReWatched. The C4 accepted the Watched 26 removal request. No tests or follow-up verification requested.

**Previous build, December 14.** The C4 installer reported success for Aurora 2.6.0, ReAnime 1.0.9 and ReWatched 1.0.3. HDMI 3 stayed selected. All 122 Aurora tests and 25 tests per standalone app passed locally. No device or emulator testing of this release was performed. [Release record](docs/verification/2.6.0.md)

**C4 tuner policy.** LG's legacy DVB backend repeatedly initialized, even with Live TV blocked by SAM. The owner requested a fix or a block. The reversible block is enabled on this set only. Guide and DVR functions may be unavailable. Run `node /media/developer/aurora/broadcast.js unblock` on the TV to undo this layer. Keep the independent HDMI service running. No definitive tuner crash or link to the launcher or the earlier Wi-Fi Direct panic was established.

**Earlier local build, 2026-12-12.** The original baseline was `aurora-2.4` at `4b18d4b`. The C4's installed 2.5.5 files matched this branch. Home, Quick Settings and the rest of the launcher have been optimized. See [C4 verification](docs/verification/2.5.6.md) for measurements, test commands and limits. Two IPKs were built and checked on the C4. No deployment, commit, push or PR.

**The owner wants checks only on the physical TV. Never use the emulator.** This supersedes the desktop testing preference for this work. Leave the foreground alone. The C4 can run `tools/check-launcher.js` in a hidden frame while Aurora is already in the background. Never launch Aurora, send keys, switch inputs or restart the TV without the owner's agreement. A full reboot measurement and visible motion check remain outstanding.

**Earlier on 2026-12-12, Aurora 2.5.5, Watched 26 as the TV tab.** Deployed to the C4 at about 16:41 UTC on 2026-12-12 with `.\deploy.ps1` (Aurora was on screen and reopened with the new version; HDMI 3 was in front and left alone). The TV tab opens Watched 26 (`cx.watched.webos`, not Aurora's) by default, behind a short curtain while it opens. Browser and Live TV stay as choices (Launcher settings > TV & streaming > TV tab). Watched 26 has no tile in Apps, like the PC player and LG Input Hook. Done in code and deployed; not checked on the TV screen. Not committed or pushed (the owner has not asked). Next: the owner's checks on the TV (ask before any TV action, RULES.md 3). Not done: a hidden preload for the first open (an open option only). Evidence: `docs/verification/2.5.5.md`, "Watched 26 as the TV tab" and its "Not verified" list.
- The TV submenu, its player and the standalone Watched app were removed earlier on 2026-12-12 (deployed about 16:07 UTC). Evidence: `docs/verification/2.5.5.md`, "TV submenu removed".

- Before the removal, in the same round: the 2.5.5 deploy at about 23:45 UTC on 2026-12-11 (HDMI 3 stayed in front), then a second deploy that installed the PC player with Next and a third that carried the button-check codes.
- Earlier on 2026-12-12 (deployed before the removal): Sidebar design replaces the main settings menu too; Quick Settings is back to 2.5.4 at the owner's request (its 2.5.5 changes were reverted; see TASKS.md); after a restart
  Aurora is steady at 58 s instead of 101 s (the privacy pass's per-service systemd reloads restarted WebAppMgr four times; six
  leftover boot activities removed); deploys go ahead with Aurora on screen and reopen it (RULES.md 4 updated). The owner asked
  to assume the TV is on whenever we work on Aurora. A second SSH dropout (08:00–08:12 UTC) had the router answering the TV
  throughout; the TV now also pings the computers that came over SSH. Evidence: `docs/verification/2.5.5.md`.
- Owner decisions: a film from the PC submenu keeps returning to Aurora's PC submenu when it ends (closed); Next episode is wanted for the Torrents episodes; all four Launcher settings designs were built (the owner chooses); `ngfts.lge.com` stays unblocked.
- Remote buttons picture redrawn after the owner's photo. Remote button check done with the owner on 2026-12-12 (quiet mode, about 07:35 UTC): LIST sends 362, ••• (AD/SAP) 994, Apps 1038, VIVO go 1083; the picture and `tv/remote.js` use these codes (Apps and AD/SAP can be remapped). Not yet judged on the TV screen.
- Launcher settings: Split view (default), Tiles, Sidebar, Classic. Checked in Chromium against the C4 backend. The C4's `settingsDesign` was left at `split`.
- Next episode (PC player bar, `native/pc-next.patch`): GitHub Build 48901834623 and Check 48901837824 passed (152 of 152 steps); the package (sha256 `be243011…`) is installed on the C4 (second deploy of the round, HDMI 3 stayed in front). Not yet tried with a real Torrents episode.
- Node tests on the C4 (Node v20.12.2): 87 of 87 before the button check fixes, and 64 of 64 after the TV submenu removal (`docs/verification/2.5.5.md`). See Git below.
- SSH not reachable: reproduced on 2026-12-12 (about 07:44 to 07:49 UTC; TV on, Wi-Fi associated, its own SSH answering, the PC got nothing). Mitigation deployed: aurorad pings the router and announces the TV every 15 s (`LAN:` lines in `logs/aurorad.log`). Evidence: `docs/verification/2.5.5.md`, "SSH not reachable".
- Channel ▲ ▼ arrows on the remote picture (owner, 2026-12-12): the TV fonts lacked the characters; now drawn as icons and deployed.

**Previous (2026-12-11, Aurora 2.5.4).** Deployed to the C4 in several runs between about 21:40 and 22:25 UTC, with `.\deploy.ps1`. The PC player package was left out of those runs (the same build was already installed). Evidence: `docs/verification/2.5.4.md`, including its "Not verified" list.
- Checked on the C4: the PC player black screen after exiting media (an empty foreground opens Aurora's PC submenu after 1.2 s); the screensaver 15 s after a paused PC film; the Pixel Cleaning last-completed hint ("last completed Dec 11, 11:13 PM"); the Power entry (Restart and Turn off; Turn off itself not run).
- Checked in Chromium against the C4 backend, and seen on the C4 screen: hold-to-move settings categories, Show all presets and Hide, the Remote buttons picture (Yellow → Nothing → the TV's own). The picture preset names were checked with the launcher state set by hand; no Dolby Vision picture was on screen.
- SSH not reachable: not reproduced (the TV answered SSH from 21:43 to 22:25 UTC). Logs persist in `/media/developer/aurora/logs/aurorad.log`; `tools/wake-tv.ps1` runs from `deploy.ps1` when port 22 is closed.
- Node 86 of 86 on the C4 (Node v20.12.2); every `.js` file passed `node --check` there.
- Not committed. The owner did not ask for an upload.
- The first deploy of the round filed the old kept report `report-1796927042787.md` as GitHub issue https://github.com/Kurrokin/aurora-tv-os/issues/2 (existing `deploy.ps1` behaviour from 2.5.3).

**Previous (2026-12-10, Aurora 2.5.3).** Deployed to the C4 at about 18:25 UTC. Evidence: `docs/verification/2.5.3.md`.
- The PC player check on GitHub (`Check PC player`, run 48612291607) FAILED on a `plx_base` test TMPDIR leftover. Fix or confirm it before trusting the PC package (it carries `native/pc-return.patch`).
- The TV was off for part of the round; it answered SSH only after Wake-on-LAN. The screensaver and turn-off paths are not verified on the TV.
- Reports: the TV keeps them in `/media/developer/aurora/reports/`; `deploy.ps1` files them with the GitHub CLI.
- Next: Next episode in the PC submenu player bar (not started); the owner's checks in TASKS.md.

**Where the last session stopped (2026-12-09, about 16:19 UTC).** Aurora 2.5.2 is deployed to the C4 and is what runs.
Nothing is half-edited. Everything since commit `72feb0b` (2.4.1 fourth batch to 2.5.2) is committed and pushed to GitHub branch `aurora-2.4` (2026-12-09; see `git log`).
- Every deployed file matches the local build by SHA-256. Hashes: `main.js` 230b34918650 (also in the overlay
  `com.aurora.cc`), `watched-player.js` caeef98956df, `features.js` c87e6fe1cf98, `aurorad.js` 0dc8bf190e58, `idle.js` 5e690627952d.
  The 2.5.1 hashes below are replaced for these files.
- The TV was left on HDMI 3, where the owner had put it.
- The owner's open item is SSH reachability (TASKS.md, 2.5.2 block; evidence section 4). It is not reproduced yet.
- RULES.md still applies (ask first before any change on the TV).
- Evidence: `docs/verification/2.5.2.md` (sections 1 to 4, and "Not verified"). The owner's checks are under "Next work" below.

**State of the LG C4 (`10.0.0.6`).**
- Earlier installed baseline, Aurora 2.5.5 (deployed 2026-12-12, about 16:41 UTC, with Watched 26 as the TV tab and hidden from Apps; Aurora was on screen and reopened). Deployed hashes (first 12, SHA-256 of the local build, matched on the C4): `app/main.js` 89d043fe769c (launcher and `com.aurora.cc`), `app/features.js` 68dfe94dbb65, `app/style.css` fcd784fa0eea, `tv/aurorad.js` 6c9550aef831. They replace `app/main.js` 99b5ca9d4983 (16:22), `app/features.js` 29fa11fa0dc5 and `tv/aurorad.js` c4ea8a77886e. `GET /settings` gives `tvTab: "watched"`; settings.json has no `tvTab` saved; aurorad runs with no errors in `logs/aurorad.log`. The three helper apps are all installed; lginput2 still has libinputhookpp loaded; `release.json` and `appinfo.json` read 2.5.5. 64 of 64 Node tests passed on the C4's Node v20.12.2 (the Watched 26 round changed no test). Earlier 2.5.5 hashes not listed here (`app/themes.css` 33bb9878d9ed, `tv/install.sh` c1436e621108, `app/pc-catalog.js` cae6d7b4f6ab, `tv/remote.js` 5653c2817b84) are unchanged by this round.

- TV tab: **Watched 26 by default**, Browser or Live TV by choice (setting `tvTab`: `watched`, `browser`, `livetv`; Launcher settings > TV & streaming > TV tab). Watched 26 (`cx.watched.webos`, not Aurora's) opens behind the curtain described in `docs/verification/2.5.5.md`, "Watched 26 as the TV tab". Browser opens https://watched.cx/tvui in LG's web browser through `openSiteTrip()`, covered by the memory guard below. Live TV is blocked on the C4 (`blockLiveTv: true`), so the TV tab then shows "Live TV is blocked on this TV". `settingsResponse()` always sends `tvTab` (`watched` when none is saved): the launcher keeps a stored copy of its settings (localStorage `aurora.settings`) with the defaults filled in, and copies from before this change hold `browser`, which would keep the C4 on the browser. The settings `tvLaunchMode`, `tvAppId` and `streamingTheme` are dropped at start (`RETIRED_SETTINGS`). `com.aurora.watched` is no longer on the TV. The TV tab has not been pressed on the TV.

- Memory guard (`tv/aurorad.js`, every 2 s, reads `/proc/meminfo`): every watched.cx trip (the TV header) goes through `openSiteTrip()` (fresh
  browser, heavy background apps closed, browser closed 3 s after the viewer leaves it). Short memory closes heavy background
  apps; about to run out with the browser in front closes the browser and opens Aurora with the note. Watched 26 (`cx.watched.webos`) is in `HEAVY_BACKGROUND` last: the guard closes it last, and `openSiteTrip` closes it for a browser trip. Checked on the C4 except
  the last resort (not triggered on purpose). The crash that caused it: kernel out-of-memory at 07:41 TV clock on 2026-12-09.
- Network: aurorad logs every connection change as `network: wifi connected 10.0.0.6 ch 60, wired disconnected, internet yes`.
  The C4 is on Wi-Fi channel 60 (a DFS channel). Power saving off, port 22 listening, SSH keeper every 15 s.
- Screensaver: `pausedIdleSeconds` (default 15, 0 = off) starts the screensaver 15 s after the app in front pauses its media.
  Checked on the C4 in the PC player and YouTube (the TV submenu's player was removed on 2026-12-12).
- New log lines in `/tmp/aurorad.log`: `network: ...`, `watched.cx in the browser: ... | MemAvailable ...`, `closed <app> (<why>)`,
  `paused 15s in <app> -> screensaver`, `memory low: ... MB swap free`.
- Cold start on a real restart: Aurora in front at 41.9 s (boot-done 51.6 s; was 62.3 s before 2.5.0). webOS shows its first
  app (HDMI 3) at 13 s, so under 10 s is not reachable on a cold start with the files available. `bootActivity` works.
- Idle screensaver: the C4's setting is `fwSpeed: off` (a black screen) after `idleSeconds: 60`. Aurora now keeps the
  screen in place under it; a key ends it.
- PC player: reaches Plex on the home network through `tv/plex-route.js` (route last set to `10.0.0.5` via `10.0.0.138`,
  per the 2.5.0 addendum). The player is closed after a stopped film. Its build is the final one (`plxnative` SHA-256
  `8b3b38c2…`); it is back in `dist/`, so the next `.\deploy.ps1` reinstalls it when the PC player is not in front.
- Diagnostics in `/tmp/aurorad.log` (cleared on restart): `front: a -> b` for every app change, `launcher start`, `error`
  and `rejection` from `POST /launcher-event` (with MemAvailable), and `memory low` under 120 MB. Read it first if a black
  screen or a Home reload comes back. The memory at the audit: 45 MB free and 414 MB of swap in use (19:24 UTC).
- Driving the C4 (`/tmp` is cleared at every restart):
  - Copy `tools/cdp.js` to `/tmp` on the TV after every restart and run it there (`node cdp.js eval …`, `keys …`). WebAppMgr
    DevTools is on port 9998. A page that is not in front is suspended, so only synchronous evaluation works then.
  - BACK, and other remote keys, go in as press and release lines appended to `/tmp/lginput-hook-lginput2.log`
    (for BACK: `state=1/0 uinput_code=412`). aurorad reads these from the remote.
  - RIGHT, ENTER, PAUSE and DOWN went into the window in front with
    `luna-send -n 1 luna://com.webos.service.networkinput/sendSpecialKey '{"key":"RIGHT"}' </dev/null` (an unknown name
    answers `invalid key`).
  - Screen capture: `luna-send -n 1 luna://com.webos.service.capture/executeOneShot '{"path":"/tmp/cap.png","method":"DISPLAY","width":1920,"height":1080,"format":"PNG"}'`
    (smaller sizes come back black).
  - Deploys no longer refuse with Aurora in front (2.5.5): `install.sh` replaces its pages and reopens it. With an input or another app in front, Aurora is reloaded in the background and that app is left alone.
  - Deploy command last used: `.\deploy.ps1 -PlexServerAddress 10.0.0.5 -PlexGatewayAddress 10.0.0.138`. A plain
    `.\deploy.ps1` leaves `plex-lan-route` as it is.
  - PC title test (2.5.4): `POST /launch {id:com.aurora.pcplayer, returnToPc:true, params}` with Aurora in front, where `params`
    come from `GET /plex/native?key=1`. BACK through the hook-log lines works (see above). Keep tests short: the owner is often
    using the TV.

**Git.** Branch `aurora-2.4`. The TV submenu removal (2026-12-12) is not committed or pushed (the owner has not asked); `git status` shows it. Earlier 2.5.5 work is committed and pushed to GitHub (commit `65e09de` and the button-check
commit after it; see `git log`). The PC player Next patch went up first in `189d11c`, `0ead2ae` and `3305754` so GitHub could build
it. Nothing is merged to `main`, and there is no PR. Commit, push or open a PR only when the owner asks (RULES.md 14).
Deployed 2.5.0 hashes (first 12, for the record): `watched-player.js` 4ed34754d58b, `tv-submenu.js` 70a3b7f926f5,
`streaming.css` 909082aef42e, `main.js` 1dc9b79f3e5e, `watched.js` bbdfecc9970b, `aurorad.js` 1afa6ba8970f, `watched-hls.js`
3e4ef31ccefc. The 2.5.1 hashes above replace them.

**Next (the owner's plan, not started): a new TV submenu.** The owner will describe it. Ask before any change on the TV (RULES.md 3). The TV's `/media/developer/aurora/watched-library.json` (watchlist and resume positions) is kept for it.

**Next work, in order.**
1. Next episode on the C4 with a real Torrents episode (TASKS.md, 🟡): the PC player with `native/pc-next.patch` is installed.
   Open a show Aurora grouped from file names in the PC submenu (Torrents), play an episode, press Next in the player bar.
2. Owner checks on the C4 (the owner watches; the TV is on HDMI 3 unless a check needs it; keep tests short, RULES.md 3):
   - The remote picture on the TV screen (2.5.5, checked in Chromium only).
   - The four Launcher settings designs on the TV screen; the owner picks one (the C4 is on `split`).
   - A pause with the remote held in the hand (pointer motion), and in other apps (Netflix, Apple TV).
   - The TV tab on the TV (Browser on the C4). Live TV is blocked there; do not try it unless the owner lifts the block.
   - A real press on a remapped button (Yellow → Nothing → the TV's own).
   - The Dolby Vision preset name on screen (the owner's "Dolby vision" is Cinema Home at backlight 33).
   - Turn off the TV (not run yet; it closes open apps first).
3. SSH reachability: reproduced three times on 2026-12-12 (in the third, 15:35 UTC, the TV itself lost its router for 28 s). The owner restarts the TV each time Claude reports it unreachable; those restarts are not the TV's own; the router answered the TV throughout the second one while the PC got nothing. Mitigations deployed (router ping, ARP announce, ping to the SSH computers every 15 s). If it happens again, read `logs/aurorad.log` (`LAN:`, `network:`, `SSH on`); the next step is the router (client isolation, ARP or bridge settings) or a wired connection for the TV. Ask the owner before any change on the TV (RULES.md 3).
4. Quick Settings: back to 2.5.4 at the owner's request (the 2.5.5 attempts felt slower and choppier to the owner). Start again only with the owner; the measurements are in docs/verification/2.5.5.md.
5. The memory guard's last resort (browser closed with the note) is unverified. Test only with the owner's agreement, since it needs the TV near its memory limit.
6. Older checks still open from 2.5.1 and 2.5.2: Quick Settings over a playing title (the look was not judged on the screen); the TV submenu's player checks (its no-source note) no longer apply, the submenu was removed on 2026-12-12; crashes and slow Home (read the log if they come back); wake from standby with Aurora in front.
7. With the owner: Green key, Small subtitles and PC-only language choices in the PC player; a Dolby Vision Profile 8 title; picture-preset editing (external picture-mode refresh and HDMI connection refresh).
8. Privacy (Round 4): `ngfts.lge.com` stays unblocked (owner, 2026-12-12); `homeprv.lge.com` and `rdl.lge.com` no longer resolve. Open: the owner's "Switch off everything that tracks me" choice, (the TV tab is Browser by default and Live TV by choice since 2026-12-12; the C4 stays on Browser).
9. Kitsune when its segments stop answering 502 (both anime audio languages). Title A S1E11 still has no server. Tanuki and Prism are behind Cloudflare Turnstile and stay out of Aurora; the viewer completes that check on watched.cx.
10. Commit and push only when the owner asks.

**Emulator (for checks that must not touch the TV).**
- Start the VM: `"C:\Program Files\Oracle\VirtualBox\VBoxManage.exe" startvm aurora-ose-2.28 --type headless`.
- SSH: `ssh -p 6622 root@127.0.0.1` (no password). Run `luna-send` there with stdin from `/dev/null`, or it prints nothing.
- After a VM start the backend is not running: `sh /var/lib/webosbrew/init.d/aurora --boot` over SSH starts it.
- WebAppMgr DevTools is on port 9998 once a developer app runs. `tools/cdp.js` drives a page (eval, keys, screenshots); run it
  inside the emulator. `tools/measure-inputs.js` times the Input button. Copy files out with `ssh … 'cat file' > file`
  (the image has no sftp-server, so scp fails).
- The emulator's VirtualBox image does not play HLS (MP4 only). Use local MP4 fixtures with a mocked catalog for playback checks.
- Install there with the real `tv/install.sh`, leaving the ARM `com.aurora.pcplayer` IPK out of `dist/`, and with another app
  (for example `bareapp`) in front. Node tests run there on Node v20.12.2.
- Desktop Chromium loop: tunnel the backend (`ssh -L 7777:127.0.0.1:7777 -N root@<host>`), serve `app/` on
  `http://127.0.0.1:8765` (`.claude/launch.json`: `aurora-app`) with that host's `app-local.js` copied into `app/` for the
  test only (gitignored; remove it before `build.sh`, which packages `app/`).

## Where things stand (latest first)

**Earlier deployment, since reversed.** Installed com.aurora.scarlet 0.1.0 alongside matching 2.6.7 compatibility packages. Verified the webOS registry, native ARMv7 binary, static AArch64 worker, web companion and service against the build. The C4 stayed on HDMI 3 throughout deployment. See the [build guide](scarlet/README.md) and [C4 check record](docs/verification/scarlet-0.1.md).

The earlier deployment was reversed. The local shared build keeps the full Aurora screens. The optional preview uses native Home and delegates unfinished screens to Aurora. Read the check record before continuing. Visual comparison, foreground timings and actual remote behaviour still need an authorized screen session.

* **2026-12-17 · 2.6.7 installed.** The repeated Wi-Fi Direct channel events stopped after a runtime pause. No newer fault archive surfaced over the next four hours. The memory guard and reporting were updated. All 158 tests passed. The last overlay timing change has no post-install FPS measurement. See [evidence](docs/verification/2.6.7.md).

* **2026-12-17 · 2.6.6 installed.** Both overlay closes skip capture. The input picker now parks on dismissal. Catalog motion and small background caches are shared. Glasshouse retains privacy and service controls. The C4 passed 149 tests. [HDMI 3 results](docs/verification/2.6.6.md) include fallback-glass limitations. The read-only critic is in `.codex/agents/critic.toml`.

* **2.6.2.** The new player ships alongside the launcher and overlay. No playback or phone sign-in checks requested. Long-term sign-in depends on the site.

* **2.6.1.** Launcher settings → TV & streaming now contains both TV tab and Anime tab. Each independently chooses Integrated or the corresponding standalone app. Watched 26 has been removed from the choices. Its saved selection falls back to integrated ReWatched.

* **2026-12-14 · 2.6.0.** Choose **Launcher settings → TV & streaming → TV tab** for ReWatched or **Launcher settings → TV & streaming → Anime tab** for ReAnime. Each tab defaults to **Integrated** unless a choice was already saved. Select the corresponding **app** to use its separate library. TV also offers Browser and Live TV. The C4 blocks LG Live TV. Both tabs can be hidden under Home → Header tabs. The owner requested deployment only. Do not run tests on the TV or an emulator.

* **2026-12-13 · 2.5.9 installed.** On HDMI 3 the first fully open positions were sampled after 221 and 129 ms. Verified the DVB block, restoration of the original file and reapplication, including one mount after daemon restart. The final build passed 71 Node tests and eight WebAppMgr cases on the TV. No reboot. [Details](docs/verification/2.5.9.md).

* **2026-12-13 · 2.5.8 installed.** HDMI 3 stayed selected. Both packages, local version scripts and backend verified. 67 Node tests and eight WebAppMgr checks passed. The owner's presses on 2.5.7 showed a median 830 ms from launch to window visibility. Ordinary dismissals now hide the overlay, with a close fallback. See [checks](docs/verification/2.5.8.md).

* **2026-12-13 · 2.5.7 installed.** HDMI 3 remained in front. All 67 tests, eight background cases and isolated Settings routing passed. Installed files matched. Nine paired runs showed median cached Home setup of 42 ms and overlay setup of 52 ms. Visible animation remains unverified. Both windows now report script errors locally. The last saved system crash was a December 12 kernel panic in the Wi-Fi Direct path. No changes to the driver or network settings.

* **2026-12-13 · 2.5.6 deployed.** Both packages installed, backend running, remote hook loaded and source files verified. HDMI 3 stayed on screen. All 67 tests passed again. The release branch is `main` and the tag is `v2.5.6`. Full restart timing and visible animation smoothness remain unverified.

* **2026-12-13 · Packaged 2.5.6 locally.** Both IPKs match the December 12 checksums. The C4 timed out over SSH on retry. No live installation, power cycle or on-screen check was performed. See [verification](docs/verification/2.5.6.md).

* **2026-12-12 · 2.5.6 built locally.** Cold Home now reads cached apps and starts refreshing them immediately. Quick Settings prepares shortcuts at idle on Home, starts picture and status reads on open and defers expensive drawing through the slide. The launcher reuses tiles and shares reads. The settings editor and media tools load separately. All 67 Node tests and the background WebAppMgr checks passed on the physical C4. Paired medians were 150 → 74 ms for cached Home setup and 32 → 14 ms for opening the prepared drawer in Home. See [verification](docs/verification/2.5.6.md) for the scope of those timings. Installed release remains 2.5.5.

* **2026-12-12 (TV submenu removed, TV tab choice): Aurora 2.5.5, deployed to the C4 at about 16:07 UTC and 16:15 UTC on 2026-12-12; not committed.** The owner asked
  to delete the TV submenu and the Watched app and leave only the browser for now ("we gonna make a new one"). The TV tab opens
  watched.cx in LG's browser (default) or Live TV when chosen (the C4 stays on Browser; Live TV is blocked there); the Watched player, the standalone app and the relay are gone from code and the TV. The TV tab choice (`tvTab`) was checked in desktop Chromium with the requests intercepted; not pressed on the TV. Checks:
  `node --check` on every `app/*.js` and `tv/*.js`; 64 of 64 Node tests on the C4; desktop Chromium against the C4 backend; the
  deployed files match by SHA-256. Evidence: `docs/verification/2.5.5.md`, "TV submenu removed". Aurora's `com.aurora.watched` was
  already gone from the TV when checked (source not known). Next: the owner's plan for a new TV submenu (not started).

* **2026-12-12: Aurora 2.5.5, deployed to the C4 (about 23:45 UTC on 2026-12-11); committed and pushed.**
  Round of the owner's 2026-12-12 list (TASKS.md, "New from the owner — 2026-12-12" and "Aurora 2.5.5 — 2026-12-12"). The PC
  submenu return after a film is closed (keep as now). The remote picture follows the owner's photo, and the button check with the owner set its codes (LIST 362,
  AD/SAP 994, Apps 1038, VIVO go 1083; picture checked in Chromium only). Four Launcher settings designs (Split view default, Tiles,
  Sidebar, Classic); the owner chooses. Next episode for Torrents episodes passed GitHub's checks and is installed on the C4 (not yet tried with a real episode). The
  `ngfts.lge.com` decision is made (unblocked). 87 of 87 Node tests on the C4. Evidence: `docs/verification/2.5.5.md`.

* **2026-12-11: Aurora 2.5.4, deployed to the C4 (about 21:40 to 22:25 UTC), not committed.** Round of the owner's
  2026-12-11 list (TASKS.md, "New from the owner — 2026-12-11"). Checked on the C4: the PC player black screen after exiting media
  (fixed in `tv/aurorad.js`: an empty foreground opens Aurora's PC submenu after 1.2 s), the screensaver 15 s after a paused PC
  film, the Pixel Cleaning last-completed hint, and the Power entry. Checked in Chromium against the C4 backend: hold-to-move
  categories, picture preset names, Show all presets and Hide, and the Remote buttons picture with remap (`POST /remote {code,
  action}`). SSH: not reproduced; logs persist in `logs/aurorad.log`. Node 86/86 on the C4. Not done: the launcher submenu
  redesign (left out by the owner). Evidence: `docs/verification/2.5.4.md`.

* **2026-12-09: Aurora 2.5.2, deployed to the C4 (last deploy about 16:19 UTC), not committed.** The owner's report
  "my TV crashed today" was a kernel out-of-memory panic (`vm.panic_on_oom=1`) at 07:41 TV clock: the LG browser on watched.cx
  held about 950 MB, and the TV tab had been set to Browser mode two minutes before. Fixed in `tv/aurorad.js`: `openSiteTrip()`
  for every watched.cx trip, and a memory guard every 2 s that closes heavy background apps, or the browser when the TV is about
  to run out (with a note). Checked on the C4 except the last resort. Screensaver 15 s after media is paused, in every app
  (`pausedIdleSeconds`, `tv/idle.js`), checked on the C4. "Watch on watched.cx" row in the TV submenu's Playback settings, checked
  on the C4. New owner task: SSH not answering while the TV is on Wi-Fi (open, not reproduced; evidence section 4). Node 81/81
  on the C4. Evidence: `docs/verification/2.5.2.md`. The owner's items are in TASKS.md, "New from the owner — 2026-12-09".

* **2026-12-08: Aurora 2.5.1, deployed to the C4 (last deploy about 19:57 UTC), not committed.** Round of the owner's
  five items (TASKS.md, "New from the owner — 2026-12-08, next session"). Crash audit: the "black screen" was the idle
  screensaver closing every screen under it; it now keeps the screen (`app/main.js`). Quick Settings opens over the TV
  submenu and over a playing title, and BACK closes only the drawer. The player's no-source state keeps "Play on watched.cx"
  with a note; Home from the browser returns to the same submenu. PC player Stop returns Aurora to the PC submenu and closes
  the player (`tv/aurorad.js`). Captions read through the backend first (Phoenix's links redirect to a decoy video). Screen-size
  wallpaper copy, icon retry at cold start, memory and launcher diagnostics in `/tmp/aurorad.log`. Measured cold start 41.9 s.
  Node 80/80 on the C4. Evidence: `docs/verification/2.5.1.md`. Owner checks are under "Next work" above.

* **2026-12-08: Aurora 2.5.0, deployed to the C4 (about 15:20 and 15:35 UTC), not committed.** Owner's new message
  (TASKS.md, "Aurora 2.5.0" section): the TV submenu's Refresh reads every catalog again; hold OK on a title for the Watchlist;
  streams and new episodes: the root cause is Kitsune's 502s and Phoenix not listing unaired-on-TMDB episodes, and the site's
  Tanuki and Prism sit behind Cloudflare Turnstile, which Aurora does not bypass; a title no server can play shows "Play on
  watched.cx"; the backend tries Watched's box hosts in parallel and leaves a failing provider out for 10 minutes; the PC player's
  BACK goes to the player while a film is open (`pcFilmOpen`), so the "Stop watching?" card can show; cold-start activity
  (`bootActivity`) for start-up, measured cold start 62.3 s in front, target under 10 s not reachable on a cold start. Node 78/78
  on the C4. Owner checks listed under "Next work". Evidence: `docs/verification/2.5.0.md`.
  The PC submenu and the Liquid Glass HDMI shortcuts were approved by the owner and are closed in TASKS.md.

* **2026-12-08: fourth batch in 2.4.1, deployed to the C4, not committed.** The PC submenu follows the theme: the
  saved PC theme sets only the layout (Home Theater's library rail); colours and material follow the launcher theme. Aurora
  layout gets a neutral dark rail; Glass layout gets the dock's glass with `.viewGlass` lined up by `placeGlass()`. A panel
  inset bug in the Glass layout (scroll lists squeezed to 280px) is fixed in `app/themes.css`. Deployed at about 14:03 UTC
  with `.\deploy.ps1`; the installed copies match the local build by SHA-256. Checked in desktop Chromium against the C4's
  backend only; no on-screen C4 capture of the PC submenu yet. Also rechecked in desktop Chromium: caption rendering over
  Phoenix, the glass HDMI shortcuts and every Launcher settings page. Evidence: `docs/verification/2.4.1.md`, "Fourth batch".

* **2026-12-08 (latest): third batch in 2.4.1.** Liquid Glass tint gained Classic (the earlier look) and None now matches Quick
  Settings; Quick Settings and the input picker over other apps blur a capture of the screen (`/glass-shot.jpg`); a Liquid Glass
  option for the Home HDMI shortcuts (Home & header); TV settings no longer paint LG's full-height containers as one big
  glass box. The C4 was checked with captures; see `docs/verification/2.4.1.md`, "Third batch". Documentation was updated
  and pushed to GitHub `aurora-2.4` (not merged to `main`).

* **2026-12-08: Aurora 2.4.1 deployed to the C4 and checked on the C4 only** (the owner's rule for this round: no emulator).
  Fixes the TV submenu's streams (regional Watched box hosts, segment probe that skips Kitsune while its segments answer 502,
  Phoenix's 429 stream limit no longer stops playback, player leaves a failing server after three opens), newly released
  episodes (paged long seasons, AniList-aired anime episodes, "New episode" in Continue watching), the blue tint (Liquid Glass
  follows the Glass layout; all surfaces neutral grey), Glass TV settings on the C4's real panels (rules derived from its own
  stylesheet), captions (timed by `app/captions.js`; the C4 never loaded a blob `<track>`) and start on Aurora after a cold
  start (aurorad looks again). Evidence: `docs/verification/2.4.1.md`. The C4's HDMI 3 is this PC: the owner watched the
  session there. Heavy testing put Phoenix at its stream limit (429) for a while; avoid many play resolutions in a row.

* **2026-12-07: Aurora 2.4.0 deployed to the C4 (web packages and backend).** The TV submenu is rebuilt on the same layout
  and API (`app/tv-submenu.js`; the player moved unchanged to `app/watched-player.js`). Every Liquid Glass surface uses the
  dock's glass material. Home and Quick Settings can show a second clock and the temperature. Quick Settings and panels open
  and close faster, and the overlay drawer slides in over HDMI. Glass TV settings restyles Aurora's settings and the TV's own
  Settings app (bind mounts, off by default). Aurora comes to the front at a start or wake instead of the last input. The
  launcher starts with less work. The native PC player's checks are aligned with its Small default; its verified build is
  queued for install on the C4. A real TV restart (by the owner, about 20:19 UTC) confirmed the boot hook check. Evidence:
  `docs/verification/2.4.0.md`.

* **2026-12-07: Aurora 2.3.0 deployed to the C4 (web packages and backend).** Covers the TV submenu overhaul (Watched TV layout,
  Watchlist, Continue watching, Refresh, `watched-library.json`), TV submenu playback defaults, the faster input picker and
  PC player resume (launch parameters). Verified only in the webOS OSE 2.28.0 emulator; 64/64 Node tests passed there.
  The native PC player with the Stop question and Green key is in build (run 47860775765) and is not installed yet.
  Evidence: `docs/verification/2.3.0.md`.

* **2026-12-07: Home stopped opening Aurora, now fixed.** lginputhook's own boot script deletes itself when its first
  `start` call fails during a TV start. The hook then stays unloaded and Home goes nowhere, because LG Home is blocked.
  The hook was restored over SSH and its boot script recreated. HDMI 3 stayed in front, and Home presses reached Aurora afterwards.
  `init.d/aurora` now runs `ensure_inputhook` after each TV start, and `install.sh` runs it via `--inputhook`; see
  docs/ARCHITECTURE.md. 61/61 tests passed on the C4. It is deployed, but the boot path still needs one real restart to confirm it.
  **If Home ever does nothing again:** `sh /var/lib/webosbrew/init.d/aurora --inputhook` over SSH.

* **The user requested an immediate documented checkpoint, GitHub upload and TV deployment before more feature work.**
  Open tasks are listed at the top of TASKS.md. Do not mark the batch complete or describe the diagnostic native build as
  containing the latest local language-setting fix. Source checkpoint `0f5f8cc` is on GitHub. All three 2.2.0 web packages and
  the 2.2.0 backend are deployed; installed JS hashes match the local candidate, including the staged Home copy. HDMI 3 and
  the original 15-second idle setting were preserved. The TV lock is released. Final C4 preflight passed 56/56 tests; OSE also
  passed 56/56 before the final two small backend guards. Deployment proof is `docs/verification/2.2.0/deployed-checkpoint.json`.
  Private updater credentials remain explicitly deferred.

* **2.2.0 web/backend checkpoint is deployed; the full batch is still in progress.** It adds advertised HLS quality
  choices, picture preset editing, Liquid Glass materials, deferred header/catalog loading, a separate current-wallpaper copy,
  refresh fixes, SSH banner recovery, and idle-media confirmation. 56 Node test entries passed on the C4.
  webOS OSE played Title A E2 at 1080p, 720p, 480p and 360p, with English and Japanese at every resolution,
  followed by pointer/skip/Green/Back regressions. Partial evidence is in `docs/verification/2.2.0/`.
* **Native PC player build work.** Complete pinned PlxNative source is transformed by `native/prepare-pc-player.py` into
  `com.aurora.pcplayer`, with separate DB8 IDs, session identity and runtime directory, a direct Settings launch intent,
  Small subtitle defaults, upstream Dolby Vision Auto and the connecting caption removed. The diagnostic IPK at
  `ef3b39d` is installed on the C4. Final native build at `e496bd6` also routes language/subtitle choices through guarded
  local profile persistence rather than Plex account PUTs. Both patch hashes must match the final artifact metadata.
  Normal Plex PIN authorization linked the separate player using the existing Aurora account; no legacy sessions were copied.
  Crash reporting and product analytics were both declined and library onboarding is complete.
  Every native test restored HDMI 3 and released the native TV lock. The launcher/backend are now at 2.2.0;
  the native PC player remains the earlier diagnostic build until its full verification workflow passes.
* **Private GitHub updater credential setup is deferred at the user's request (“skip for now”).** The candidate has authenticated
  release download, checksum and archive validation, a settings UI and release workflow. No TV-only Contents-read credential
  is configured. Direct self-update cannot be verified without it; GitHub publishing and SSH deployment remain authorized.

* **2.1.1 was verified in the installed LG C4 player and webOS emulator.** Both Title A episodes and Title B S2E6
  and S2E7 played with Japanese and English. The C4 exposed the active `jpn` and `eng` tracks, and native TV screenshots
  captured the decoded video. The TV passed pointer seeking, both skip buttons during playback, Green and Back.
  All three packages are deployed, and 49 Node tests passed on the C4 and in the emulator. The original idle setting and HDMI 3
  were restored. [Evidence and screenshots](docs/verification/2.1.1.md)
* **Why the earlier checks missed the failures.** The anime request omitted `audio=dual` and `server=all`, and a Japanese-only
  API source could win over the bilingual anime provider. Direct HLS failed on the physical C4. The local HLS relay now supplies
  native media routes, and the player prefers a bilingual source. The seek code also cancelled on LG's premature pointer-capture
  release and accepted stale native seek acknowledgements. Both are handled in 2.1.1. The installer refreshes the staged Home copy.

* **Aurora 2.1b restores the reported anime streams.** The installed webOS emulator played Title A S1E1 and S1E2
  and Title B S2E6 and S2E7. Watched supplied Japanese AAC audio in all four checked streams. The English dub exists
  on Crunchyroll. English audio in the Watched streams remains unverified. The TV tab switched between both languages in
  a generated bilingual HLS fixture. The emulator also verified pointer seeks, both skip buttons during playback,
  the Green button, Back, the catalog tabs and automatic provider recovery. [Verification evidence](docs/verification/2.1b.md)
* **2.1b deployed to the LG C4.** The three packages reported `2.1.0` and all 46 Node tests passed. The TV's backend fetched
  media data for all four reported episodes. The regression checks confirmed the new caption host and the existing MP4 seek relay.
  HDMI 3 stayed on screen. The release uses the Git tag `v2.1b`.

* **Redeployed Aurora 2.0.4 to the LG C4.** All three packages installed, the installed streaming files matched the local build,
  and the TV tab stayed in **Watched in Aurora** mode. The backend loaded Home and fetched media bytes for TV, Movies and Anime.
  The installer left HDMI 3 in front. Title A episode 2 still returned zero sources, and the Kitsune hostname still failed DNS resolution.

* **Reapplied the Watched API to the TV tab on December 5.** Reinstalled all three Aurora 2.0.4 packages on the LG C4
  and saved **Watched in Aurora** as the TV tab mode. Home, TV, Movies and Anime loaded from the deployed backend.
  The TV fetched playable media bytes for a TV episode, a movie and an anime episode. HDMI 3 stayed in front.
  Title A episode 2 still has no source. Watched's Kitsune hostname returned NXDOMAIN, Phoenix returned HTTP 404,
  and the alternative Watched access routes also failed to provide a stream.

* **Aurora 2.0.4 adds playback through Kitsune.** Watched's Phoenix endpoint
  returned no source for Title A episode 2, and Aurora previously skipped the Kitsune route Watched supplied.
  Aurora now resolves that signed route and preserves the returned HLS streams and subtitles. All three 2.0.4 packages
  were rebuilt and redeployed to the LG C4. The deployed backend returned two HLS sources and 13 subtitle tracks for episode 2,
  and the TV downloaded a stream segment and a WebVTT subtitle. A Vega movie still resolved through the MP4 seek relay.
  All 43 Node test entries passed on the C4, and HDMI 3 stayed in front during deployment.
  The installed webOS emulator app played episode 2 and completed six seeks, including forward and backward ten-second
  skips during playback. Playback controls were tested in the emulator. The LG C4 checks exercised the deployed backend.

* **Aurora 2.0.3 fixes seeking with actual Watched streams.** With the previous build and a real TV episode, the
  emulator received an unknown-duration value from the native player and never completed the seek. The local media
  relay supplies the exact file length and byte ranges. With the same episode and the new build, the player reported
  a 55-minute duration and completed jumps to 120 and 45 seconds. A real Anime episode passed both timeline jumps
  and both ten-second buttons during playback, with jumps from 50.78 to 60.78 seconds and from 62.79 to 52.79 seconds.
* **2.0.3 deployment.** All 41 Node test entries passed on the LG C4. All three packages report 2.0.3, and the
  deployed TV, Movie and Anime sources returned byte-identical HTTP 206 responses against their original providers at
  50 MiB. The TV stayed on HDMI 3. Playback controls were exercised in the installed webOS emulator app.
* **Aurora 2.0.2 was deployed.** All three packages reported 2.0.2, the backend returned HTTP 200, and the installed
  player, stylesheet and wallpaper scheduler matched the release files. HDMI 3 stayed in front. The Git checkpoint
  remains `v2.0.0`.
* **Through 2.0.2, Aurora fixed 4 bugs and made 2 performance improvements after checkpoint 2.0.** The 2.0.1 pass fixed the
  saved daily wallpaper date, mixed-width tile reordering and the Green-hidden bar reopening after playback recovery.
  It reduced DOM work in Quick Settings and the player. The 2.0.2 pass fixed the remaining pointer drag failure.
* **TV seeking.** In webOS OSE 2.28.0, the 2.0.1 launcher stayed at
  10 seconds after a forward drag and emitted no seek completion event. The fix captures the pointer, previews
  during the drag and commits on release. The installed 2.0.2 emulator build passed **12 seeks** through pointer clicks
  and drags, the ten-second buttons, and D-pad navigation. During playback, the forward button moved from **16.74 s
  to 26.74 s**, and the backward button moved from **31.75 s to 21.75 s**.
* **Emulator test method.** The installed app ran in the guest's Web App Manager after selecting the `wayland-egl`
  compositor integration in the QEMU snapshot. A local catalog supplied a 106-second H.264 MP4. The native media element
  emitted trusted `seeked` events and the media server served byte ranges. The emulated display did not independently
  verify picture output. All 39 Node test entries also passed. [Qt Wayland compositor integration](https://doc.qt.io/qt-6/qtwaylandcompositor-index.html)
* **Other checkpoint controls.** The installed webOS emulator app hid and restored the playback bar with Green.
  The installed Quick Settings overlay saved Wi-Fi at full width and Picture mode at half width.
  Simulated Luna and input-hook events verified that the Screensaver
  shortcut closes the running saver. Clock-controlled tests covered 7 AM TV time and late regional feeds. The deployed
  TV recorded the December 4 daily wallpaper and retained its separate selected wallpaper. A live 7 AM rollover and
  the physical remote buttons remain unobserved.

* **2.0.1 verification.** All 39 Node test entries passed on the LG C4 and in webOS OSE 2.28.0 running in QEMU.
  Desktop Chromium covered the launcher and playback controls during that release. The TV reported all three packages at 2.0.1 and served the
  December 4 wallpaper after that upgrade. HDMI 3 stayed in front during deployment. The live 7 AM rollover and
  physical remote input remain unobserved. [webOS OSE release](https://github.com/webosose/build-webos/releases/tag/v2.28.0)

* **Checkpoint 2.0 was deployed.** All three Aurora packages reported version 2.0.0. The backend returned HTTP 200
  and HDMI 3 stayed in front. The TV passed 38 Node test entries.
* **TV playback and Quick Settings.** Chromium verified pointer click and drag seeking, the two ten-second buttons
  and the Green toggle. Hold a large shortcut to set its width. Quick Settings and the Movies remote key toggle
  Fireworks. The remote-key sequence passed with mocked Luna and input events.
* **Daily wallpaper.** The 7 AM schedule uses the TV clock. If the preferred feed is late, Aurora checks for the
  same date in other regions. Simulated-clock tests covered the 7 AM boundary, late feeds and manual picks.

* **Aurora 1.18.5 is deployed.** The supplied API showed that Watched's initial playback response can be a placeholder.
  Aurora now resolves it through Watched's advertised servers. A title from each of Home, TV, Movies and Anime
  returned video bytes from the deployed backend, and Chromium decoded video frames from all four samples.
  All 37 Node test entries passed on the TV. Prime Video stayed in front during installation.
* **Pixel Cleaning.** Quick Settings now offers a large tile with activation and completion times and a small shortcut.
  Both ask for confirmation before starting LG's native cycle. The deployed tile can read the last completion from the
  TV's counters. Earlier activation times are unavailable. Chromium exercised confirmation and cancellation with a
  mocked setter. The physical cycle was not started during verification.
  [LG Pixel Cleaning guide](https://www.lg.com/us/support/help-library/how-to-fix-lines-or-spots-on-your-lg-oled-tv-with-pixel-cleaning-CT10000018-20155393779174)

* **Aurora 1.18.4 was deployed.** Verified all three packages and a single running backend. Netflix stayed in front.
  All 35 Node test entries passed on the TV. The live Watched catalogs returned 20 TV titles, 18 movies and 110 anime entries.
* **Sleep and PC.** **Cancel sleep timer** is in the Sleep picker and the Sleep tile's hold menu. A short Back from
  a PlxNative title launched by the themed PC catalog requests Stop and returns to that catalog. Its **Settings**
  item opens a shortcut and directions to the native gear. PlxNative 0.10.1 only exposes direct launch links for titles.
  [PlxNative launch links](https://github.com/plxnative/plx-native/blob/v0.10.1/docs/launch-links.md)
* **Home and streaming.** Home requests webOS keep-alive and preserves the current Home page on a warm return.
  Streaming scripts load when the TV tab is first opened. TV, Movies and Anime use the Watched site's catalogs.
  The player tries a lower available quality after a sustained stall and resumes at the saved position. Chromium verified
  category navigation, retained PC focus and stalling recovery. The physical remote return and playback smoothness remain
  unmeasured on the television.
* **Additional audit fixes.** A backend that was terminating could hold port 7777 and block its replacement.
  The installer now verifies the old process and clears it if it is stuck. Verified the fix during the final redeploy.
  Late catalog replies also used to redraw the wrong tab after a quick switch. Requests are now scoped to the selected tab.
  Wallpaper decoding and covered catalog rendering wait while the player is active.

* **Aurora 1.18.3 was deployed.** Verified all three Aurora packages, daemon and recovery copy on the TV.
  SAM reports Live TV blocked, and Aurora omits it from its app list and TV tab choices. HDMI 3 remained in front.
* **Black-screen safeguards.** Home no longer preloads a renderer over apps or HDMI. Automatic fireworks skip all HDMI
  app variants and require explicit playback state in other apps. Aurora closes an unresponsive fireworks window
  and accepts real remote activity as a dismissal signal. Screen off blanks the panel once and uses the TV's picture-on
  action on a Home press when the panel is off.
* **SSH recovery.** Aurora checks the Homebrew SSH listener during picture-off, screensaver and active states, and can
  restore a missing listener with its existing host key when Homebrew SSH is enabled. SSH access was verified after
  deployment. Controlled checks covered listener recovery, picture-off behavior, overlay timeouts and foreground races.
  All 34 Node test entries passed on the TV. The intermittent black screen and SSH loss were not reproduced in a live
  viewing session.

* **Aurora 1.18.2 was deployed.** Verified the launcher, Quick Settings overlay, Watched app, daemon and recovery copy
  on the TV. The final installation left HDMI 3 in front. The 32 Node test entries passed on the TV.
* **PC and Home.** PC opens PlxNative by default. webOS reports the PlxNative launch splash and spinner are disabled.
  The installed PlxNative binary matches the official 0.10.1 release. To browse in the
  saved **Home Theater** style, select **Launcher settings → PC → PC appearance → Home Theater (previous)**.
  Selected titles still open in PlxNative. Home requests reuse the running launcher, overlapping requests share one
  launch, cached visuals paint before the UHD wallpaper loads, and the dock distinguishes a press from a hold.
  Cold startup starts the backend before the privacy work and recovers missing backend files from a separate copy.
* **Sleep and Quick Settings.** The TV firmware advertises the shutdown method and accepts both configured reason
  names. The picker has separate timer-cancel and immediate power-off actions. On the TV, all six systemd units
  for AirPlay, Chromecast provisioning, Miracast, SSDP discovery and voice are masked and stopped. Optional webOS
  services remains on. Individual privacy masks still apply.
* **Wallpaper.** At 07:11 TV time Bing's configured US feed still reported December 3 as its latest image.
  Aurora checks again every five minutes when the next daily image is pending.
* **Verification scope.** Mock Luna checks, boot file restoration and Chromium remote and pointer tests passed.
  The emulator launcher source was downloaded at
  commit `3faa1b358cb8315ba9f337bea9a4d5a8a17eccdb`.
  The Windows PC lacks the VirtualBox runtime and a webOS OSE image. Visual checks used Chromium. Physical shutdown,
  cold-start timing and the first native Plex playback after deployment remain untested on the TV.
  [webOS OSE emulator guide](https://www.webosose.org/docs/tools/sdk/emulator/virtualbox-emulator/emulator-user-guide/)

* **Aurora 1.18.1 was deployed.** The PC header launches the full PlxNative 0.10.1 application through webOS. It retains the
  upstream catalog, account screens, settings, native layout and hardware player. PC has no embedded Aurora catalog or player.
  All three Aurora packages and the daemon were verified on the TV. The installed PlxNative binary matched the official
  release package. YouTube remained in front through deployment. [PlxNative release](https://github.com/plxnative/plx-native/releases/tag/v0.10.1)
* **The reliability changes are deployed.** App, input and power transitions reset the idle countdown.
  Foreground checks bracket the media probes, and tokened fireworks reports keep old windows from clearing a newer saver.
  Home recovers its visible state on relaunch. The wallpaper scheduler selects the primary Bing image at 06:00 TV time
  and retries if the new image is late. Aurora refreshes the configured PC route after the TV's network interface changes.
* **Startup work** fixes the independent Home boot command, restricts automatic Home launches to a safe foreground,
  coalesces overlapping app and input requests, and moves wallpaper copies and image responses away from synchronous file reads.
  The TV has no measured startup timing for this revision.
* **Verification** passed all 29 Node test entries on the TV, all three Aurora IPK builds and the Chromium launcher checks.
  The PC header sends one launch for the official native ID. The mock Luna run confirmed a shared startup app-list read
  and rejected a late automatic overlay after switching to HDMI. Physical Plex playback, HDMI switching and cold-boot timing
  remain untested in this deployment to keep the foreground session in place.

* **Aurora 1.3 is deployed** as webOS package version `1.18.0`. Both streaming entry points share an animation-frame wheel and focus
  controller. Direction keys follow poster rows and grids. A 16-shelf browser check covered accumulated wheel events, held
  keys, focus restoration, hidden scrollbars and reduced motion. Both entry points passed live playback checks in desktop Chrome.
  The TV reported all three updated packages, and HDMI 3 stayed in front.
* **Default is deployed and selected.** The TV-local preset captured the existing Aurora palette, Glass Home layout, PC
  Cinema appearance, shortcut layout, and UHD wallpaper. The launcher and standalone app use its saved base style.
  Hold OK on Default under Overall theme to copy Aurora or Liquid Glass into it. The wallpaper copy matched the original file,
  the packages stayed at `1.17.0`, and HDMI 3 stayed in front during deployment.
* **Follow-up TV audit.** Live Plus, recognition consent, remote diagnostics consent, and LG debug and fault log uploads
  were off. The five recommended diagnostic and advertising service masks remained in effect. AirPlay, Cast provisioning,
  Miracast, local discovery, and voice listeners were active. A 50-second public-socket sample found connections belonging to
  Chromecast, Netflix, WebAppMgr, `iconnectivity`, `sdx`, and ConnMan. The sample recorded socket metadata only.
* **Aurora 1.2 is deployed** as webOS package version `1.17.0`. The streaming catalog, featured carousel and player share Aurora,
  Liquid Glass and Midnight Cinema appearances across the launcher and standalone app. OS Settings stores the theme choice.
  Desktop checks covered live catalog art, wheel and D-pad navigation, theme persistence and reloading, playback and seeking.
  The TV reported all three packages at `1.17.0`. Both streaming surfaces had the verified stylesheet and HDMI 3 stayed in front.
* **Aurora 1.1** uses webOS package version `1.16.0`. The wallpaper library imports verified 4K Bing photos across regional
  feeds, tracks favorites and removals, and rotates by category and interval. A live import found 50 images from eight
  regions. Desktop navigation checks covered refresh, filters, long-press actions, rotation, Live TV and the appearance reset.
* **True 1.0 is deployed.** The three packages use webOS version `1.15.0` so TVs can upgrade from `1.14.1`.
  Earlier named releases are beta builds. The TV stayed on HDMI 3. The backend detected HDMI 1 off, HDMI 2 connected
  and idle with no video signal, HDMI 3 on, and HDMI 4 unplugged.
  The desktop release checks covered category ordering, overall themes, picker settings and Home HDMI independence, the Apps
  hide and delete actions, Recents, PC libraries and grouped episodes. The Watched player was checked against a live on-demand stream.
* **Post-release TV audit.** Live Plus, the ACR consent flags, remote diagnostics consent, and LG debug and fault report uploads
  were off. The 206-host blocklist was active. The five LG daemons covered by the recommended service block were runtime-masked.
  The ACR executable was briefly present during the status inventory. The 50-second socket sample found public connections
  from Netflix, Prime Video, Chromecast's `com.webos.chromecast.cell` service, WebAppMgr, `iconnectivity`, `sdx`, and ConnMan.
  The sampled socket metadata
  does not establish what those services transmitted. AirPlay, Cast provisioning, Miracast, local device discovery and voice
  listeners were active. The audit did not change settings or stop services.
* **v1.14.1 is deployed.** The Home dock displays `youtube.leanback.v4` as YouTube. The Magic Remote's Input button
  opens the same HDMI-only picker as Quick Settings. The picker skips disconnected ports and ports without a video
  signal. HDMI shortcuts on Home keep their existing rules. The release checks ran on the TV's Node and the
  picker was exercised in desktop Chrome against the TV backend. Deployment left HDMI 3 in front.
* **v1.14.0 is deployed.** The installed launcher uses `com.aurora.launcher`. SAM rejects the original stock Home ID and
  saves the block in its persistent list. The Home button binding still calls Aurora. The cold boot path and active
  standby listener both opened Aurora automatically on the TV. The cold Home window appeared at about 121 seconds.
  LG's read-only files and the previous Aurora Home mount are backed up. After testing the TV was returned to HDMI 3.
* **Quick Settings.** Hidden large shortcuts are removed from layout. Press OK on Wallpaper to enter adjustment, then
  use Left and Right to cycle. Press OK again to open the gallery. Large-tile visibility and both OK actions were
  checked on the TV. The arrow cycling passed in the desktop browser.

* **v1.13.0 is deployed.** Quick Settings opens Launcher Settings in the overlay. Both restart entry points share the
  same confirmation. The TV reported Dolby Vision while PlxNative played the Aurora-selected Profile 8 MKV at Original
  quality. A separate TV-tab option opens the native PlxNative client.
* **Verified startup on HDMI 3.** The Quick Settings confirmation restarted the TV. The fresh boot log recorded HDMI 3
  becoming visible with zero visible Home events. Aurora's service returned and the app manager identified Aurora
  v1.13.0 as Home. The previous LG startup values are backed up in `lg-startup-before-aurora.json` on the TV.
* **v1.12.0** updates the in-launcher Watched catalog and player, PC playback defaults and track controls, Torrent
  grouping, Home Back, picture-mode refresh, the microphone binding and idle playback detection. Desktop checks
  exercised live Watched streaming, remote-style controls, Plex text subtitles without a reload and a simulated
  SDR-to-Dolby picture-mode change. v1.13.0 includes these changes and applied the microphone button binding.

* **v1.10.1 consolidates Aurora under Home.** The active identity is `com.webos.app.home`, titled Aurora. After verifying
  backups, the removable `com.aurora.launcher` package was uninstalled. `home-standalone` tells the backend, installer and
  remote fallback to use `home-app` directly. Deployments copy `app/` there and skip installing the duplicate package.
* **Launcher backups** are in `/media/developer/aurora/backups/launchers-20261128` and the PC's
  `work/launchers-backup-20261128`. Both archives were verified with SHA-256. The original LG Home is a Flutter app
  in read-only firmware. Its original files cannot be physically removed from that filesystem. Aurora replaces the active
  Home entry and the LG Home process is stopped. `home.js release` can restore the firmware Home.
* **v1.11** uses a local wallpaper preview before UHD decoding and packages Watched as a standalone webOS app
  with a Luna service. The TV played, paused and sought within *Metropolis*. The wallpaper was present in the first
  capture on a warm HDMI 3 → Home switch. The first launch after a Home restart still produced black frames.

* **v1.10.0 is deployed.** The TV tab can browse and stream Watched inside Aurora. Desktop Chrome played
  *Metropolis* using the live API and verified pause, both seek directions and Back. The optional personal Watched session
  is read by aurorad. Deployment installed the backend and all three packages while HDMI 3 stayed on screen.
  The TV's Node lacks global fetch, so Watched uses built-in HTTPS. The installed backend loaded ten Watched collections.

* **v1.9.1 is deployed.** The red button was reaching Aurora, but the old handler only changed selected audio output. The TV reports
  a Samsung optical Universal Control profile with a Power key. The red button and small round Soundbar shortcut now use that
  native command. HDMI 3 stayed on screen. A software-triggered command was accepted without waking the soundbar. The owner then
  aimed the Magic Remote at the soundbar and pressed red. The soundbar woke and the deployed Power handler logged acceptance.
* **v1.9.0** added an uninstall confirmation for removable apps in Apps. Aurora settings can select an installed
  TV app or Watched in the browser, and can select Aurora player or PlxNative. Aurora playback has Original quality, English audio
  preference, track and subtitle controls, sizing and seeking. Browser tests used mocked playback and app uninstall.
* **The v1.9.0 installer** updated the red binding through `deploy.ps1 -SoundbarButton` and preserved the others. That binding also
  invokes the native Power command in v1.9.1.
* **v1.8.5 is deployed.** The round Game Optimizer shortcut beside Sync PC sets LG's `gameMode` on the current supported input and
  switches the picture preset. Dashboard and the shortcut show the same state. No functional test was run for this deployment.
* **v1.8.4** enables the screensaver in Aurora and other apps after idle, pause or stop. HDMI remains excluded.
  In an app, the screensaver draws in the Aurora overlay and closes back to the same running app. The deployment left HDMI 3 in
  front and included no functional tests.
* **v1.8.3** introduced idle YouTube support. On HDMI 3, webOS had kept an unfocused HDMI
  receiver allocated behind Aurora Home. The guard now accepts that background receiver while preserving playback checks.
  The Fireworks panel has a zero-firework option. The Glass header and dock are smaller, the moving Classic clock is gone, and
  Quick Settings has the date and temperature alongside its time. Do Not Disturb is an optional Quick Settings button.
  The owner requested installation without tests for this release. The installer left HDMI 3 in front.
* **Dashboard** was verified in both states on v1.8.2. With Game Optimizer on, the blue tile opened LG's native Game Dashboard.
  The gray tile opened the Game Optimizer settings panel when off. The HDMI 3 setting was restored afterward.
* **PC playback** uses PlxNative. The TV has a persistent host route to `10.0.0.4` via `10.0.0.138`, saved by the installer.
  A launcher-selected episode played the original 1080p file on that connection with English audio. Original quality and English
  were already set on the active PlxNative profile.
* **Watched** opens the signed-in LG Web Browser session from the TV tab or app shortcut. The catalog and Continue Watching loaded.
  Playback and seeking remain unverified.
* **v1.7.0 introduced** the previous six engineering changes. Automatic fireworks are limited to idle Aurora with
  successful media and pipeline checks. The overlay loads two scripts and skips launcher background startup. Quick settings adds a
  picture-mode tile and LG Advanced Settings shortcut. Remapping is opt-in. The critic's fixes and scores are in docs/REVIEW.md.
* **TV observations** confirmed Home, Apps, Wallpapers, PC posters, the transparent overlay over HDMI 3, picture cycling and LG's
  Advanced Settings panel. The TV header opened Watched's TV interface in LG Web Browser. Plex video started with readyState 4.
  Plex playback advanced past 27 seconds without fireworks. The firmware reports playState:"playing", which the guard now handles.
  Cold launch into PC also passed after launch parameters were deferred until all feature scripts load. HDMI 3 was restored.
  The later check with a temporary 15-second timeout was interrupted by foreground-app changes and remote input.
  The user's original idleSeconds:0 (Never) was restored. A full uninterrupted idle-timeout check and Watched playback remain unverified.
* **User decisions** for this round approved screen-changing tests and declined the historical debloat plan. Keep installed apps.
  A personal TMDB key is absent. Search/Cinema live data depend on configuring it. Direct Plex LAN access depends on the home network.
* **Verification** includes all JavaScript syntax checks on the TV's Node v20.12.2 and 55 passing test assertions. Desktop checks
  covered remote/pointer launch, picture controls, overlay startup, delayed library replies, episode retry and Privacy focus.
* **v1.6.0 (rounds 9-10)** is deployed and pushed. New since round 7: BACK takeover (short = BACK sent on release, hold = Recently
  opened; webOS's long-BACK action can no longer fire), LG's clock screensaver off, fireworks without trails, the control center as an
  overlay app `com.aurora.cc` over any app (Settings button), many launcher settings (weather place, profiles on/off, screensaver time,
  quick-settings buttons and app shortcuts, PC library order and names, restart the TV), 4K-only wallpapers, Plex shown as "PC",
  24-hour clock, Sync PC and Game Optimizer buttons, blue held = Game Optimizer. Details: TASKS.md rounds 8-10.
* **Historical checklists** below retain earlier observations. They are superseded by this release summary.
* **Plex is slow** because the TV (Wi-Fi) cannot reach the server PC 10.0.0.4 on the LAN (router client isolation likely). Network fix,
  not code.
* The user watches HDMI 3 while asking for changes: deploys leave the screen alone; never launch or inject anything on the TV without
  asking (RULES.md).

## The setup

| Thing | Value |
|---|---|
| TV | LG OLED C4, webOS 24, **rooted** (Homebrew Channel, root status: rooted) |
| TV IP | `10.0.0.6` (LAN) |
| CPU / userland | aarch64 kernel, **32-bit ARM userland** (`process.arch === 'arm'`, input_event = 16 bytes) |
| Node on TV | `/usr/bin/node` v20.12.2 |
| Root SSH | port 22, **key login only from the dev PC**: `~/.ssh/aurora_tv_ed25519` (password `alpine` is still the default) |
| Dev PC | Windows 11, PowerShell 5.1. **`cmd.exe` returns no output on this PC** and console password prompts do not take keyboard input, so the scripts avoid both |
| Remote | LG Magic Remote (MR2x series) |

## Round 7 (2026-11-27, v1.5.0): read this first

Deployed (backend 1.5.0 + app 1.5.0) while the user watched HDMI 3; nothing on screen changed. Details and status per item in
TASKS.md "Round 7". The essentials:

* **Buttons now**: Channel ▲/▼ brightness ±5 · Alexa brightness 0/restore · Disney+ (1042) screen off · LG Channels (1043) Eco ↔ Cinema ·
  Movies (1083) fireworks on/off · Home (773) Aurora's Home tab · Channel List (787) and Guide (362) ignored (one of them is "left of 0") ·
  **BACK (412) taken over** (round 8): short = one BACK sent on release through networkinput/sendSpecialKey, hold 450 ms = Recently
  opened. If BACK ever stops working: check `tvctl.sh back` and `/tmp/aurorad.log` (`could not send BACK`), or remove "412" from
  `tv/keybinds.json` and deploy. LG's clock screensaver is switched off by aurorad (`lgScreensaver` in config.json).
  Key names come from LG's `/etc/webos-profile/common/profile_keymap.json` on the TV; read it before guessing a code.
* **Launch parameters carry `_t`** (aurorad `launch()`): the launcher handles a launch once and ignores old ones. webOS replays the
  previous parameters on a relaunch without any; that caused the fireworks after HDMI → Home.
* **Deploying no longer pulls the user off what they watch**: `install.sh` closes the Aurora pages in the background and reopens Aurora
  only if it was in front; aurorad's boot launch skips when an input/app is in front.
* **Plex goes through Plex's relay** because the TV (Wi-Fi) cannot reach the server PC 10.0.0.4 (ARP fails from the TV, works from the
  wired dev PC). Network fix for the user: router client isolation off, or Ethernet. Aurora picks the LAN up by itself.
* **Testing the launcher on the PC against the real TV backend**: `ssh -L 7777:127.0.0.1:7777 root@10.0.0.6 -N`, serve `app/` on
  `http://127.0.0.1:<port>` (use 127.0.0.1, not localhost: aurorad refuses image requests from other sites), open it at 1920x1080.
  Careful: launching apps, closing recents or starting fireworks there acts on the TV. After faking fireworks, `POST /screensaver
  {"showing":false}` or the next remote press opens Aurora on the TV.
* New test: `node test/plex.test.js` (file-name parsing, posters). There is no Node on the dev PC: copy `tv/` and `test/` to the TV
  and run them there (`node --check` every file too).

## What is deployed and verified on the TV

All of this was checked on the real TV on 2026-11-26.

* **Aurora launcher** (`com.aurora.launcher`): installed in `/media/developer/apps/...`, opens at boot and on the Home button.
* **aurorad** backend (`/media/developer/aurora/aurorad.js`) runs as root under a supervisor loop started by
  `/var/lib/webosbrew/init.d/aurora`. HTTP API on `127.0.0.1:7777`.
* **Bing wallpaper**: downloaded and served; app icons are served via `/icon?p=`.
* **ACR / ad host blocking**: 20 hosts, bind-mounted over `/etc/hosts` at boot.
* **lginputhook v1.5.1** (`org.webosbrew.inputhook`): installed from GitHub Releases, sha256 verified against its manifest, autostarts
  via `/var/lib/webosbrew/init.d/inputhook`. Bindings in `/home/root/.config/lginputhook/keybinds.json` (copy in `tv/keybinds.json`).
* **Buttons verified working**: Channel ▲/▼ (brightness ±5), Alexa (brightness 0 / restore), Home (Aurora).
* **Buttons bound but not yet pressed by the user**: LIST 787 (screen off), LG Channels 1043 (Eco), Movies 1083 (screensaver).

Button IDs were read from the hook log (`/tmp/lginput-hook-lginput2.log`, lines like `uinput_code=1043`).

## Ready to deploy (in this repo, NOT yet on the TV)

The app is at version 1.2.0: UI rewrite, HDMI shortcuts, two themes and the features from the reference video. It was tested only in desktop headless Chromium (1920x1080), with the real
`aurorad.js` running against a fake `luna-send`. **Nothing from round 2 has been checked on the TV.**

| Request | State |
|---|---|
| Screensaver opened on screen switches and ignored the remote (**high priority**) | Backend + UI done. Any key, click or wheel closes the fireworks and relaunches `returnTo` (not for Aurora or LG Home). |
| No toast when changing brightness from the remote | Done (`brightnessToasts: false`). |
| Eco button pressed again → back to the previous picture mode | Done (`toggleEco`, remembered in `state.json`). |
| Weather location → London | Done (`tv/config.json` and the launcher's built-in default). |
| Everything smaller + clock moves every 2 minutes | Done. The clock cycles through 6 spots. |
| HDMI shortcuts above the app bar | Done (PS5, PC, streamer icons; own drawings, replaceable with `tv/logos/*.png`). |
| Layouts and features from the reference video, in English | Done as two themes (Classic, Glass) plus features. Own icons and styling; none of the creator's assets or name. See the differences below. |
| Control-center wallpaper button (OK = next, hold = gallery) | Done. |
| Debloat unimportant apps, with backups | **Script written, never run on the TV.** Needs the user to approve the list (see below). |
| Sleep timer tile (idea list) | Done. |
| Control center from a remote button (idea list) | Command done; no button bound yet. |
| Header with movie/TV search that plays from watched.cx | **Declined.** watched.cx streams current movies, shows and live TV for free with no account, i.e. unlicensed content; we won't build scraping/playback for it. Legit alternative offered: search that hands off to Jellyfin (the user has it) or to the official app. Waiting on the user. |

### Round 6 (2026-11-27, v1.4.0): deployed and partly checked on the TV

Details per item in TASKS.md. New files: `tv/home.js` (Aurora as Home), `tv/plex.js` + `app/plex.js` (Plex). The TV is on **webOS 11.2**
("Rockhopper release 11.2.0"), not webOS 9 as assumed earlier: LG's Home is Flutter, and sam needs `forceBlockSystemApp:false`.

* **Aurora is the Home app.** `GET /home` shows `{taken, launcherId}`. aurorad launches Aurora as `com.webos.app.home` while taken.
  Undo: set `"homeTakeover": false` in `tv/config.json` and deploy, or `node /media/developer/aurora/home.js release` over ssh.
* **Removals use LG's own block list** (`applicationManager/blockSystemApp`, the call LG itself uses per country; the TV's
  `blockedSystemAppList/ISR.json` already had 5 LG apps). Kept in `removed-apps.json` and re-applied if LG rewrites its list.
  sam refuses apps with a fixed launch point ("exist in listLaunchPoint").
* **Settings cache:** the launcher keeps settings in localStorage, so new defaults don't reach a TV that has run Aurora before; the
  backend's `settings.json` wins. Glass + no greeting were written there with `POST /settings`.
* **Plex token** lives in `/media/developer/aurora/plex.json` (0600, never committed). Media URLs with the server token go only to the
  local launcher.
* **Do not test UI changes on the TV while the user is watching it** (2026-11-27: an injected long BACK pulled them off HDMI 3).

**Test round 6 (with the user):** Home button / BACK out of an app / power-on → Aurora; smoothness while moving and opening the control
center; fireworks speed; Disney+ button (confirm ID 1042 in the hook log) and Movies start/stop the fireworks, brightness buttons close
them; hold BACK in YouTube → recent apps; Plex: open a film (direct play or HLS), seek, BACK, resume position shows in Continue.

### Root was removed and put back (2026-11-27): what it wiped, and how it was restored

The user un-rooted and re-rooted the TV. That **wiped `/media/developer`**: the `aurora` folder (backend, wallpapers, dock,
settings), the Aurora app, **lginputhook** and its boot script, and other dev apps (e.g. "Watched Stream"). It did **not** wipe
`/home/root` (keybinds.json and the SSH key survived) or `/var/lib/webosbrew/init.d/aurora` (an old copy, pointing at missing files).

Restored the same day and checked on the TV: `.\deploy.ps1` (backend 1.3.1, privacy modules, boot script, bindings), the Aurora app,
lginputhook v1.5.1 (sha256 checked against its release manifest, launched once so it re-creates `init.d/inputhook`; its log shows the
bindings loaded). **To recover from another wipe:** `.\deploy.ps1`, then reinstall lginputhook the same way (see the round-1 notes)
and launch it once.

First real run of the privacy module on the TV (webOS 24): status read correctly; ACR client names `acrOnAllowed`; Live Plus, all
consent flags except the locked ones and `additional3Allowed`, Limit ad tracking and LG's ad/upload settings were already off
(except `livePromotion`); `uploadd`, `rdxd`, `contentminer`, `nudge`, `remotelogger` run and are **not** held down (user's choice).

Gotchas found:
* `install.sh` used `luna-send -n 12` for the app install; the TV sends ~26 status messages and closing the subscription early
  **abandons the install** (no app, empty log). Now it listens until `"installed"`.
* A long script fed to `sh -s` that starts with `exec </dev/null` stops being read part-way (the shell's own input is gone). Wrap the
  script in `{ ... } </dev/null` instead.

### Round 4: privacy features ported from Glasshouse (2026-11-27)

The user asked for the privacy control, debloating and ad & telemetry blocker of
https://github.com/rorygallagher2024/glasshouse (MIT) to be brought in. Done as a port, not a copy: `tv/privacy.js`, `tv/services.js`,
`app/privacy-ui.js`, `tv/privacyctl.sh`, plus changes to `aurorad.js`, `init.d/aurora`, `install.sh`, `debloat.sh`. Read
[docs/PRIVACY.md](docs/PRIVACY.md) first, and keep [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) with the code.

* **Tested:** `test/privacy.test.js` (27 tests, in-memory filesystem + fake settings service). There is no Node on the dev PC: the tests were
  run in the browser pane through a CommonJS shim; on the TV run `node test/privacy.test.js` (copy `test/` and `tv/` there). The Privacy
  screen was driven with remote-style key presses against a mock backend.
* **Not tested:** anything on the real TV. The TV was unreachable (off/standby) when this was written, so **rounds 2 to 4 are all still
  undeployed**. `install.sh` syntax-checks the new modules with the TV's node and aborts before changing anything if they fail.
* **Why this blocker is smaller than Glasshouse's:** it never blocks `nextlgsdp.com` / `tv.wiselg.com` (the TV's clock comes from them)
  and drops three platform names v1 blocked. See "What is deliberately not blocked" in docs/PRIVACY.md.
* **Nothing destructive happens on deploy:** the blocker is the only part on by default (it replaces the v1 table, same mount). The
  agreement/ACR/ad-tracking changes, the service masks and the debloat only run when the user chooses them.
* **Watch for on first run:** (1) the new table must keep the Homebrew Channel's `snu.lge.com` line; (2) the TV's clock and the Content
  Store after a reboot; (3) `privacy.js status` output; (4) the consent write result (`privacyctl.sh acr off` is a small first try).
* Gotchas: PowerShell variable names are case-insensitive (`$P` and `$p` are the same variable): bit the mock backend. Rebuilding a
  screen's rows while another is on top drops the focus the layer restores (the Privacy screen repaints in place for that reason).

### Check on the TV after deploying

1. Idle 15 s in an app (not playing video) → fireworks. Press OK or an arrow → back in that app.
2. Control center picture modes: the IDs in `PICTURE_MODES` (`app/main.js`) are assumptions. A toast appears if the reported mode
   doesn't match. HDR / Dolby Vision content uses different mode IDs.
3. Inputs button: tries `com.webos.app.inputcommon`, then `com.webos.app.homeconnect` (neither ID verified).
   `homeconnect` is also on the debloat candidate list.
4. Settings / Network (`com.palm.app.settings`) and LG Home (`com.webos.app.home`) buttons.
5. Scrolling smoothness with the three blurred surfaces (tabs, dock, control center).
6. Real app icons in the 16:9 tiles (tests used letter placeholders).
7. Sleep timer: set 15 min and check that the TV powers off. The power-off calls are unverified; if both fail, only the screen
   turns off (see `/tmp/aurorad.log`).
8. **Hold BACK** shows recent apps, and a short BACK still goes back. This depends on webOS sending a key-up for BACK (unverified).
   If a short press opens recent apps, report it.
9. The app still talks to the backend (aurorad now refuses website origins; the packaged app should send none or `file://`).
10. Volume panel (`com.webos.audio`), Wi-Fi list (`wifi/findnetworks`) and recent apps: calls are unverified on webOS.
11. Glass theme and greeting: smoothness (blur), and emoji avatars (the TV font may lack them; letters always work).
12. With a TMDB key: posters load, search typing works with the remote, **Trailer** opens the video in YouTube
    (`contentTarget` deep link is unverified), provider names match your installed apps.
13. A sleep timer longer than 4 hours (the limit is now 24 h; the timer is lost if the TV or backend restarts).

### Differences from the reference video

* No "Continue watching" or personal shelves: Aurora has no access to what you watch inside other apps.
* The video's TV settings screen isn't copied. **Aurora settings** covers the launcher; **TV settings** opens LG's.
* Bluetooth opens TV settings (no device list). The Wi-Fi list is view only. No voice search or cast button.
* Notifications cover weather, forecast wind and newly installed apps, not app updates.
* **Open <app>** starts the official app, not necessarily on the chosen title.
* If you ever share this project publicly, check TMDB's current terms (they also cover use of their logo) and JustWatch attribution.

### Debloat (only after the user approves)

```sh
# on the TV as root, after deploying
/media/developer/aurora/debloat.sh plan         # changes nothing; check every line
/media/developer/aurora/debloat.sh apply --yes  # backs up + uninstalls "user" apps, hides "builtin" ones
/media/developer/aurora/debloat.sh restore      # un-hides built-ins
```

* Edit `tv/debloat.conf` to keep something (deploying overwrites the TV's copy).
* Backups hold app files only, not logins or app data. Uninstalled apps must be reinstalled from the store; a backup is not a one-step restore.
* Unverified on webOS: whether bind-mounted built-ins also disappear from the app list, and the store-app `remove` call.
* If something breaks after a reboot: `touch /media/developer/aurora/debloat.off` and reboot.
* `homeconnect` is hidden by the list, and the Inputs button may use it as its fallback.

The reference video isn't in this repo. The Glass theme was built from frames of it and has not been compared on the real TV.

## How to work on it

```powershell
# deploy everything (uses the SSH key; no password needed after tools/add-key.ps1)
.\deploy.ps1
# run any shell script on the TV as root, script goes over stdin (avoids quoting problems in PowerShell)
.\tools\tvrun.ps1 -Script .\some-check.sh
```

Build the IPK with `./build.sh` in Git Bash (needs `tar` + `ar`). `install.sh` runs `node --check` on `aurorad.js` and `media.js`
before replacing anything.

For search and Cinema Mode, the user creates `tv/tmdb.key` (see `tv/TMDB_KEY.txt`) before deploying.

## Gotchas learned the hard way

* `luna-send` inside a script fed over stdin **eats the rest of stdin**. Start TV scripts with `exec </dev/null`.
* PowerShell 5.1 strips the inner double quotes when it passes arguments to `ssh`. Send scripts over stdin with `tools/tvrun.ps1`.
* Reading `/dev/input/event*` with `fs.createReadStream` ties up one libuv worker thread per device (the TV has 32), which starved
  file I/O and DNS. `UV_THREADPOOL_SIZE=48` plus synchronous file reads for HTTP fixed it.
* `pkill -f aurorad.js` also matches the supervisor loop's command line. `install.sh` stops the loop by its PID file first.
* `listApps` icon paths are relative to `folderPath`; prefer `extraLargeIcon` (192 px).
* Bing's `HPImageArchive` JSON has no CORS header, so the launcher can't fetch it directly. The backend fetches it.
* `getForegroundAppInfo` on an HDMI input returns `com.webos.app.hdmiN`; the media service doesn't report HDMI as "playing", so
  the idle watcher skips HDMI / live TV explicitly.
