# Architecture

## Scarlet 0.12.0 and service 3.7.0 (2026-12-26)

**The window of a closed panel (`scarlet/src/surface.rs`, `scarlet/src/lib.rs`).** The graphics driver hands the last picture to the compositor from a thread of its own, after `SDL_GL_SwapWindow` has returned. When the empty buffer of `hide` overtakes it, that picture maps the window again: clear, over everything, and with the focus, so Home gets no button. Measured on the C4: hidden at once, the window was still there in 22 of 25 times; 50 ms later in 0 of 15; with the repeats in 0 of 40. So `hide` begins a row of repeats (`AGAIN`, 12 to 900 ms, sent by `rest` from the main loop) and `back` ends it before the window is drawn again. The measurement is in the diagnostics program: `SCARLET_HIDE=<times>`, `SCARLET_HIDE_REST=<ms>`, `SCARLET_HIDE_ONCE=1` for the old way.

**The service's look (`scarletd/src/panel.rs` `left_behind`).** 1.6 s after each closing the TV is asked once (`getForegroundAppInfo` with `extraInfo`) whether the panel's window is still among those on the screen. If it says so twice and no other panel was opened, the process is ended and a new one prepared.

**Glass without a picture.** `com.webos.service.capture` refuses `VIDEO` over copy-protected video (errorCode 12, REFUSED_PERMISSION_DENIED; seen over Prime Video) and without a signal (errorCode 11). The reason is in the log. The service tells a failure at once, and the panel (`scarlet/src/panel.rs` `blind`, `no_picture`, `sees_again`) puts Home's wallpaper under the glass until there is a picture again. The live frame rate lets go of the HDMI input while a picture is taken (`signal.rs` `hold`).

**Known before a panel opens.** The service listens to `eim/getAllInputStatus` and `videooutput/getStatus` all the time, and `panel_data` carries the inputs and the line about the picture. The panel still asks both anew after its entrance.

**Editing the menu of an input (`scarlet/src/hdmi.rs`).** Three lists: `TILES`, `GAME` and `SIDES`. Their order is in `settingsRows` under the name of their settings page (`hdmi-edit-tiles`, `hdmi-edit-game`, `hdmi-edit-pages`), what was taken out in `hdmiMenuHidden`, what was added in `quickPins` (up to six). The page "This menu" always stays.

## Scarlet 0.11.0 and service 3.6.0 (2026-12-26)

Not yet on the TV; the state and the order of the remaining work are in [HANDOFF.md](../HANDOFF.md).

**Service: TV settings (`scarletd/src/tvset.rs`).** One store for both styles of TV settings: the pages of TV settings (`tvPages`) and the menu of an input (`hdmiPages`) name the same items from `tables.json`, so one change shows in both and one Undo takes back both. A row that depends on the picture mode is a game-mode twin (`stand_in`, `as`). Every change carries the place it was chosen for (input, picture mode, range) and is written with that place's `dimension`; a write is refused when the input in front has moved on (`MOVED`) or the place no longer matches. Reset and copy work per place; reset keeps the values for Undo, copy writes only to the other HDMI inputs and never to Home. A new picture value sets the "picture changed" flag for its place and raises the number that every open view follows. `tables.json` is made by `node scarletd/tables.cjs`.

Known limits: a web player page that is already open takes new values only when it opens again. A picture change is checked right before the write; the write itself names no input, as LG's own pages do not.

**Service: live signal (`scarletd/src/signal.rs`).** `GET /signal?since=N` is a long question: it answers when something changed, or after 7 s. The open question is a lease. When it ends, or nobody has asked for 2.5 s, every subscription ends with it. The TV going off or the screensaver starting ends it at once. After a change of input or picture mode the reading waits for 1.5 s of quiet, at most 6 s, before it is shown as settled. LG's Game Optimizer makes the same three calls over a running HDMI picture (its `main.js`). Reading the live frame rate (`bind`) is on; `signalBind: false` in `config.json` turns it off. It has a safety stop: when the picture goes or is muted within 2.5 s of it with the same app in front, listening ends, and after two such cases this version of the service never tries again. For tests on a TV somebody watches, the file `picture-locked` in the service’s folder refuses every change of the categories picture, aiPicture, aspectRatio and other (`luna.rs`).

**Service: Wi-Fi (`scarletd/src/wifi.rs`).** `connect` joins a network with its password (8 characters or more; the password goes to LG and is not logged). `forget` removes a saved network by its profile. `address` reads the address; `set_address` sets a fixed one, and if the router does not answer within 20 s, the TV takes DHCP back by itself. `set_dns` names the servers from a fixed list. The four `/wifi/…` writes and `GET /wifi/address` are only for Scarlet itself (`trusted` in `scarletd/src/routes.rs`), and so are reset and copy of TV settings (`/tv-settings`).

**Service: bug capture (`scarletd/src/capture.rs` `secret`).** Scarlet tells the service with `POST /bugs {"secret":true}` while a Wi-Fi password is typed, and with `false` when the keyboard goes. While it is on, no bug is recorded, and the button log is left out for 30 minutes after it. The password is neither logged nor kept (`docs/PRIVACY.md` section 6).

**Service: devices and logos (`scarletd/src/apps.rs`).** Each HDMI input has a device kind, from the names the TV gives it: PlayStation 5, Switch, Switch 2, Xbox, Apple TV, PC, streamer, or a plain input. The last named kind is kept in `state.json` as `portKinds` and used while the TV says only "HDMI 3", and dropped when the port is unplugged for good. Logo and symbol are chosen per port in `inputs.json` (`auto` by default, so older files need no change). `/inputs` answers with the resolved `big` and `small`.

**Service: the panel's farewell (`scarletd/src/panel.rs`).** A panel that has not left the screen 4.5 s after it was asked to (`FAREWELL`) is ended, and the reason is logged.

**Launcher: the menu of an input (`scarlet/src/hdmi.rs`, `hdmi_view.rs`).** A press on a tab opens the input's menu in the Quick Settings panel: tiles, then the quick view, then a page, then a list of values. Three layouts, Original, Hybrid and Scarlet, are drawn by `hdmi_view.rs`; they share the same rows and settings. The Original layout follows webos-quick-menu (MIT). The TV settings button opens the menu of the input on the screen, or the pages when `tvButton` says so.

**Launcher: tabs (`scarlet/src/drawer.rs`, `marks.rs` `TabStyle`).** The tabs are buttons of the drawer, pushed after the tiles. `hdmiTabSize` and `hdmiTabDynamic` set their height and width; `TabStyle` sets the look: the name or no name, the logo alone, or the logo over the whole tab, as glass or in plain colour. The dot is green when the input is on.

**Launcher: Black (`scarlet/src/tints.rs` `Skin`, `gl.rs` `track`, `on_disc`).** Black takes the code paths of Midnight with a skin of its own (`Skin` in `tints.rs`).

**Launcher: the signal line (`scarlet/src/signal.rs`).** The words for the line at the bottom of Quick Settings and of the input menu come from `signal::tags`. The line asks `/signal` only while one of those two is open. In `service.rs` the question has a lane of its own (`signal`, one at a time), with its own cancel, like the detail lane; it never shares the lanes of events or commands.

**Launcher: lanes of slow requests (`scarlet/src/service.rs`).** Each kind of slow request has a lane of its own, so none waits behind another: `/connections`, `/wifi`, `/privacy`, `/tv-settings`, `/update`, `/apps/uninstall`, `/recent`, `/bluetooth` in the service, and `libraries`, `shelves`, `signal` (one at a time), `pc` (8 at once), `anime` (3) and `close` (4) in the launcher. The PC and Anime lanes are apart from the rest, so a PC that does not answer does not hold up TV or Anime.

**Launcher: leaving a panel (`scarlet/src/panel.rs` `panel_leaving`, `scarlet/src/lib.rs`).** `panel_leaving()` is true while a panel's session is over and its last changes are still on their way. Its window is then hidden at once, so the remote reaches what lies under it; the last answers need no window. In the service, a panel that has not left the screen 4.5 s after it was asked to is ended (see "the panel's farewell").

**Launcher: the standing clock (`scarlet/src/drawer.rs` `reveal`, `top`, `shift`).** The clock, the screen-off button and the profile button (`wallTop`, `screenOff`, `profile`; `stands()`) stand still while the rest of Quick Settings scrolls. `top()` is where the scrolling part begins: below the clock's tabs when the content is taller than the panel, and not in a deck. `shift()` gives each button its offset, and the standing ones none. `reveal()` moves the scroll so that the focused row is seen, and the clock and the lines at the bottom stay where they are.

**Launcher: logos (`scarlet/src/marks.rs`, `assets/marks.png`, `assets/marks/`, `icons.cjs`).** Large coloured marks come from `assets/marks.png` in three sizes (124, 62 and 30 px, no mipmaps), drawn with `Gpu::mark` on one tile colour per logo; Windows and Apple TV use colours per corner. The small white symbols are in the icon sheet. `icons.cjs` writes both sheets. Credits are in `THIRD_PARTY_NOTICES.md`.

**Checks (`scarlet/src/hdmi_check.rs`, `hdmi_shots.rs`).** `hdmi_check.rs` checks the tabs, the input menu, the size slider, the order of the picker and the keyboard for passwords. Its misses are counted in `navigation_check.rs`, and `verdict()` prints the count. `hdmi_shots.rs` makes the pictures, with `SCARLET_HDMI` set to `tabs`, `tablooks`, `motion`, `last`, `pages`, `menu`, `looks`, `looks2`, `panels`, `picker`, `black` or `square`. `chaos.rs` is the random test: `SCARLET_CHAOS=<seconds>` (run from `offscreen.rs`) sends thousands of random keys, clicks, held presses and service answers while inputs, settings and the picture keep changing; `SCARLET_SEED` (default 20261226) makes a run repeatable. Every few steps BACK alone must lead out of whatever is open. Diagnostics only.

**Settings keys added** (`scarlet/assets/settings.json`, `scarletd/src/settings.rs`): `hdmiTabs`, `hdmiTabSize`, `hdmiTabDynamic`, `hdmiTabDot`, `hdmiTabPress`, `hdmiTabColour`, `hdmiTabLookSlim`, `hdmiTabLookMedium`, `hdmiTabLookLarge`, `hdmiTabLookFull`, `hdmiTabLookDynamic`, `hdmiShrink`, `hdmiSymbols`, `hdmiMenuLayout`, `hdmiMenuLook`, `hdmiMenuLight`, `hdmiMenuEdge`, `hdmiTvInfo`, `quickArrow`, `quickInfo`, `quickPins`, `quickSide`, `quickSize`, `quickSizeTile`, `quickSlider`, `quickSliderStyle`, `brightStep`, `tvButton`, `appleTile`, `pcLogo`, `pickerLogos`, `pickerDot`, `pickerOff`, `squares`. In `config.json`: `signalBind`.

## Scarlet 0.10.0 and service 3.5.2 (2026-12-26)

**Streaming apps (`scarletd/src/buttons.rs` `stream`).** The coloured buttons walk to the subtitle and sound lists with arrow keys. `way` decides whether to close the list a button opened or to begin with UP and BACK (three times in Prime Video, once in Apple TV, not in Netflix).

**Bug capture (`scarletd/src/capture.rs`).** The service reads the wheel codes 272 and 28 from the remote hook's log and times the hold: 4.5 s records a bug. A bug is a folder `/media/developer/aurora/bugs/bug-<ms>/` with `screen.jpg` (the whole screen), `state.json`, `service.log` (the end of the log) and `buttons.log` (the last buttons). Files are mode 600, at most 30 are kept, and digits are left out of the text kept. Scarlet, or its panel, describes itself through its key question "bug" and posts to `POST /bugs` (`scarlet/src/bug.rs`), so the page in front says what it knows. `GET /bugs` lists them. `/cmd/bug` and `/cmd/bug-later` come from the button hook; Quick Settings has "Record a bug". `tools/get-bugs.ps1` copies them to the PC, into `bugs/`, which is not in Git.

**Restart.** `scarletd/src/home.rs` restarts Scarlet from Quick Settings, a row under Power, and the ••• button held 2 s. The app or input in front stays there. `/cmd/restart-launcher` is the button's command.

**Holds.** `scarletd/src/remote.rs` has HOLDS: long 1 s, very long 1.5 s, longest 2 s, one held press per button. `player()` and `taken()` tell it whether a video is open, so the coloured buttons (setting `mediaColours`) belong to the video while one is open; `coloursShow` shows them on the remote's page and `pointerLeaves` (setting) turns the pointer's light off when the pointer leaves an item.

**Web apps.** `scarletd/src/core.rs` `web_waits`: switching an LG service, AirPlay or Chromecast off no longer reloads systemd while a web app waits in the background. Switching on one whose mask systemd has read still reloads (open).

**Settings.** `scarlet/assets/settings.json` rows have a fourth field, "works with", which names the layout, page or feature a setting needs. A setting that has no effect now is grey and says why (`scarlet/src/settings.rs`).

**Players.** Left and right with the playback bar hidden show the bar, move 10 s and keep the time bar lit until the bar goes. Done in the TV and Anime web players, in Scarlet's TV player (`scarlet/player/`), and in the fallback service (`tv/player-keys.js`). The PC player does it in `native/pc-player.patch`, built by GitHub.

**Fallback service.** `tv/player-keys.js` carries the coloured buttons; the Anime rows by genre or studio are in `tv/catalog-anime.js`.

**PC player.** `native/pc-player.patch` fixes three things: the curtain no longer covers a profile picker or sign-in and quits (`deeplink.rs` `curtain()`); a resume launch keeps Next (`note_aurora()`); language preferences are not replaced by empty ones when plex.tv does not answer (`load_pc()`). Not yet built or seen live.

**Service.** `scarletd` 3.5.2; 82 tests on the TV.

**Rule: never call `systemctl daemon-reload` without need.** A reload makes `lsm-ready.path` start `lsm-ready.service`, which restarts `webapp-mgr.service`, and every web app ends. `enforce` in `scarletd/src/services.rs` reloads only for a new mask (or one systemd has not read yet); `core::web_free()` delays a reload until Scarlet or an input is in front; `tv/services.js` does not reload when the mask exists. Still open: switching an LG service or AirPlay/Chromecast on or off reloads.

## Scarlet 0.8.0 and service 3.3.0 (2026-12-25)

- **Self-update.** `scarletd/src/update.rs` asks GitHub for the newest release and shows it in Launcher settings > System > Update Scarlet. The release is built by `.github/workflows/release.yml` when `app/appinfo.json` and `tv/release.json` get a new version. Not yet run from a real release.
- **Installs of Scarlet's apps (root cause: Home stayed on 0.6.1 while the panels were 0.7.0).** A deploy skipped the app while it was on the screen and never tried again. `scarletd/src/apps.rs` `catch_up()` now installs it once something else is in front.
- **HDMI panels (root cause: the remote stopped answering over HDMI).** On Linux, `PR_SET_PDEATHSIG` ends a child when the thread that started it ends, not the process. The panel was started from the thread of the button's request, so every freshly started panel was killed after about 0.12 s. `scarletd/src/base.rs` `child()` now starts the panel from the thread that waits for it. A test covers this.

## Scarlet 0.6.0 and service 3.1.0 (2026-12-24, final)

**Large title.** TV and Anime turn the large title every 3 s ("Next large title after", 1 to 5 s, in their tab settings > look). It stands still on My list and Details, under the screensaver, and while focus is on a shelf (then it shows that title). Words and picture cross over in 0.3 s; the next picture and logo are fetched ahead; 6 titles take turns in Watched (12 did not fit the picture cache). "Large title" is Featured or Last watched.

**Plex.** The Plex app opens only to play. A series shows its episodes in Scarlet ("Watched", "n min left"). The PC player's own settings are reached only from PC tab settings > PC player settings; BACK leads to Scarlet's PC page. The PC tab no longer opens the player app. A paused film stays when Home is pressed and is reached again by the same film, by PC in Recently opened, or by "Home goes back to where you were"; when it ends, the PC page comes.

**Eco mode.** The menus turn to 15 % and back to their own values; the level follows the picture mode of the app or input on screen; a brightness chosen meanwhile stays.

**Anime player.** The settings behind the gear are a corner panel 442 px wide (was 768) and at most 661 px high; the picture stays in view.

**Hosted episodes.** `scarlet/player/host.js` opens `com.aurora.tvplayer` for titles that only play in their own window; the page guard was tested live ("Leave this episode?", Back to episodes).

**Service.** `scarletd` 3.1.0, 64 of 64 unit tests on the C4.

## Scarlet 0.5.0, service 3.0.0 and 0.4.4 (2026-12-24)

**The service is `scarletd/`** (Rust, static 64-bit AArch64, musl; 3.9 MB; TLS in Rust with rustls and graviola). It serves Scarlet's whole service: settings, apps, inputs, privacy, Plex, catalogs, pictures and icons, the stream relay and Scarlet's own update. Memory 2 to 8 MB resident. Its files are in `scarletd/src`; the tables it uses are made by `scarletd/tables.cjs` (`tables.json`).

**Who runs it.** `tv/init.d/aurora` starts `scarletd` while Scarlet is Home. `tv/aurorad.js` (Node) runs while Aurora is Home, and as a stand-in when `scarletd` ends three times in a row within 60 s of its start (marker `/tmp/scarletd-failed`, until the TV starts again). Exit 75 is the handover to Aurora. Way back by hand: `touch /tmp/scarletd-failed` and end `scarletd`.

**Left out on purpose:** `/media`, `/tvplayer/last`, `/launcher-event`, `/plex/play`, `/plex/subtitle`, `/plex/progress` and Aurora's launcher pages.

**Rule for work.** A change to the service goes into `scarletd/`; `tv/*.js` only for Aurora and the fallback. Tests: `sh scarletd/build.sh --test` (on the TV), `--compare` (answers of both). See [scarletd/README.md](../scarletd/README.md).

**Luna.** `scarletd` calls webOS through `luna-send`, a process, not `libluna-service2` linked into Rust.

**Input dots (0.4.4).** Scarlet asks webOS (`com.webos.service.eim/getAllInputStatus`) itself, in `scarlet/src/ports.rs`, shared with `scarletd` through `ports_state.rs`. The answer takes 7 to 10 ms (`scarlet --ports`).

**Layouts.** Stillwater (`scarlet/src/still.rs`): inputs and apps on one glass plate at the bottom of Home; the Input button goes to the inputs and back. Icon inputs: the row stays above the dock, inputs are icons, the one in focus opens. Both are choices in Launcher settings > Layouts > Home.

## Scarlet 0.4.3 and service 2.9.3 (2026-12-24)

**Security.** `/icon` on port 7777 served files by following links as root; now only real pictures are served. LG's developer mode makes everything under `/media/developer` readable and writable by every app at each boot (`chmod -R 777`). The service takes that back in its own folder at boot (`tv/private-files.js`, `init.d/aurora` before Node starts); its files are mode 600. This closes the `plex.json` finding of 0.4.2.

**Settings.** A damaged `settings.json` is replaced by `settings.json.bak` from the last good start; the damaged file is kept as `settings-damaged.json`.

**PC.** Search with "the"; two shows of one name; BACK out of a search leads to the first library; search and focus while the PC is off; focus kept when the libraries arrive; refresh does not repeat its error.

**Dynamic Default** from Blue Crimson keeps its layouts. "Undo all changes made here" also restores the picture mode between two inputs. The first TV settings of a new installation wait until Home is in front.

**Speed.** Moving between Home and TV, Anime or PC costs 14 to 32 % less per frame (hidden test on the C4: TV 6.2 to 4.2 ms, Anime 7.0 to 5.1, PC out 7.2 to 5.1). More pictures stay loaded (32 MB, 192 pictures).

**Looks** (layouter-2.0): the picker over Quick Settings no longer lies on the drawer; the drawer comes back softly; no name twice on a loading card; Midnight's own colour for empty cards; a dot instead of an empty progress bar; "Discover" and its filter together; larger second line on input pills, grey for an input that is off; loading dots in the page's colour; no title counts beside Anime's shelves.

## Scarlet 0.4.2 and service 2.9.2 (2026-12-24)

**Round edges** (`scarlet/src/ui.frag` `edge()`, `within()`). The soft edge is up to 1.8 px wide on curves and stays 1 px on straight sides; the glass border has one colour and one thickness all round. The same number of roots per pixel as before.

**Square corners** (`scarlet/src/gl.rs` `square`, `scarlet/src/render.rs` `squared()`). The input picker, "Manage inputs" and Quick Settings are square when chosen (`layouts.quick` "square"; Layouts > Quick Settings > Square corners). Every page that opens from Quick Settings follows the choice. Before this the picker had radius 16 and 9.

**Dynamic Default** (`tv/dynamic-default.json`) for new installations: clock and button in one; Anime's header on glass.

**Dock.** A card cut off at the end of Home's dock no longer runs over the dock's border.

## Scarlet 0.4.1 and service 2.9.1 (2026-12-24)

**Clock in Quick Settings.** Launcher settings > Clock & weather > "Clock in Quick Settings" holds the switches `ccTime`, `ccDate`, `ccTemp` and `ccClockZone` (the alternate clock). With all off, the panel shows its name. Home's large clock (Blue Crimson, Tempest) stays while Quick Settings is open if the time is off there. "Date with the large clock" is `clockDate`. The Quick Settings clock follows its switch at once, also over an app or input.

**PC tab settings.** "All layouts" and "All themes" are gone. Layout, Theme and Header mode stand on the first page with their names. Since 0.6.0 the PC tab no longer opens the player app, so nothing rests dimmed for that reason. Choice lists are titled for their part ("PC layout", "PC theme").

**Labels.** "Clock and button in one" and "Weather on Home"; dimmed rows in side panels have dimmed words.

## Scarlet 0.4.0 and service 2.9.0 (2026-12-23)

**Scope.** Only Scarlet is built; Aurora is finished (RULES.md, "Scope").

**Dynamic header** (`scarlet/src/bar.rs`). One header for Home, PC, TV and Anime, shown when the setting `dynamicHeader` is on (default); off gives the previous header. Home stays in its place; the words change with an animation; arrow up returns to the launcher; the search, refresh and settings group unfolds from the settings button; the clock fades.

**Header mode** (`headerModes` {home, pc, tv, anime}). "Glass header" or "Blend" (no glass). Each page has its own choice in its Look settings; Home's is in Launcher settings. Until chosen: Anime Blend (with a text header), the others Glass header.

**Clock and Quick Settings button.** The clock can be merged with the Quick Settings button; either can stand on the left or right.

**PC page.** Own settings (layout, theme, header mode, PC settings); search in all libraries; refresh asks the PC again; libraries in the header ("Torrents" is Home). The player's settings screen is gone.

**PC player** (`com.aurora.pcplayer`) is Plyn 0.11.0, formerly PlexNative: its source and one patch are in the repository and built on GitHub (commit 5d479ce). A running player is closed before a new film. Scarlet comes back to the front at once: 0.16 s and 0.23 s measured on the TV between the player closing and Scarlet in front (1.5 s of black before).

**HDMI 3 to Home** (`tv/steady-picture.js`). The picture slot of that moment gets Home's picture mode; the old value is remembered. This stops the flash.

**Dynamic Default** (`tv/dynamic-default.json`, `tv/first-look.js`). The owner's look is the default for new installations, including TV settings.

**Hidden apps** is an icon beside the Quick Settings icon in Apps. ReAnime and ReWatched appear in no list.

**Wallpapers** (`tv/wallpapers.js`). Duplicates are removed and prevented; names are cleaned and translated to English (101 to 82 entries; all 17 favourites kept). The translator, MyMemory, receives only a wallpaper's caption, see docs/PRIVACY.md.

**Plyn removed.** The separately installed Plyn app (`com.beb.plxnative`) was removed from the TV on the owner's request. Backup: `/media/developer/aurora/backups/plyn-0.11.0-2026-12-23.tar.gz`; image cache in `backups/plyn-leftovers`. `plexPlayer` is now "auto"; nothing reads it to pick a player.

**Known gaps.** Going into HDMI 3 passes "eco" for about 0.6 s. Cold start with 0.4.0 not measured. Header mode Blend over the owner's own photographs not looked at on the TV.

## Scarlet 0.3.7 (2026-12-23)

**Bluetooth switch (`btOpen`).** A setting on the Bluetooth page, across from the title. Off: `tv/bluetooth.js` `open()` and `guard()` stop the search, the TV is not discoverable (only "discoverable" is sent; power is never touched), new connections from the list are refused (409), and a headphone or gamepad that connects by itself is disconnected, with its sound going back. Connected devices stay. The Magic Remote is a paired BLE device on the same adapter: it never reaches the list, and LG remote names and nameless input devices are never disconnected. The switch counts only while Scarlet is Home. `tv/aurorad.js` `btOpen()` holds the state; `listen(..., onEnd)` reports when a connection ends. Quick Settings read the tile's state when they open. Fallback if the remote ever fails with the switch off: `btOpen` true in the service's `settings.json` over SSH, or POST `{"btOpen":true}` to `/settings`.

**Wallpaper icon.** In Quick Settings, next to the power button, in all three designs (`wallTop` in `scarlet/src/drawer.rs`, `quick.rs`, `crimson.rs`; `check_wall_icon`). OK holds it; ◀ ▶ or the wheel change the wallpaper; OK without a change opens the gallery; OK after a change keeps it; Back lets go. Over an input the wallpaper's name is said. The second city sits under the clock in the ordinary drawer; corner buttons 48 px there.

**TV page tabs.** Home to Services and Filters stand at the left edge (`scarlet/src/catalog.rs` `Theme.left`, `beside_tabs()`); in lists the name is not repeated beside them (`crimson_pages.rs` `heading()`).

## Scarlet 0.3.6 (2026-12-23)

**Read later.** The ••• page asked for all TV settings at once and was acknowledged after 570 ms. It now reads the settings 0.3 s after it stands (`read_later`): acknowledged in 6 to 17 ms.

**Switches in quick succession.** Each switch is drawn at once and waits its turn to be sent (`next_features`).

**AirPlay and Chromecast pages** ask again every 3 s until the name is there.

**Miracast's page** no longer offers LG's Screen Share app, which closes itself. It says who is connected, or that it waits.

**YouTube small thumbnails.** Rows are corrected by their real position, at most 40 times (`tv/youtube-page.js`).

**Cold start with 0.3.6, measured once:** launch 10.21 s, process 10.32 s, visible 10.89 s after power-on. The service answers at about 32 s; the AirPlay and Chromecast receivers ended within about 2 s after that.

## Scarlet 0.3.5 (2026-12-23)

**Receivers off by default.** `tv/connectivity.js` (`RECEIVERS`) lists AirPlay, Chromecast, Miracast and others. They are off by default. `/run/aurora-cast.block` blocks them; it is kept in RAM only and is gone after a restart. `endPrograms` ends the receivers' programs. The check runs again after 10 s when `systemctl` is too slow at the start.

**Quick Settings.** AirPlay, Chromecast, Miracast and Devices are tiles, each with a page: a switch, what to choose on the phone, and LG's page. `ccCastTilesManaged` keeps the tiles in step with the switches. Devices lists what answers over SSDP, with limits on the list. `GET /connections` reports the state to the panel.

**The ••• button.** Keybind 994 opens Scarlet's TV settings. `install.sh` makes a one-time change, `keybinds-before-dots.json`, so the binding loads before LG's. The `tv-settings` command runs the settings.

**The question before LG's settings.** If a setting cannot be reached in the new TV settings, Scarlet asks whether to open LG's old settings (`askLgSettings`). A switch for the question is in Launcher settings.

**Over another app.** The live picture is darkened to 0.90 behind the settings when they open over another app.

**Eco.** Presses are queued (`ecoQueue`), so presses right after a start run one after another.

**Known limit.** Until the service is up (about 32 to 49 s), the remote's Settings and ••• buttons still open LG's own panels, because the button hook starts with it.

## Scarlet 0.3.4 (2026-12-23)

**Starting state.** Until the service answers, TV, Anime and their lists show "The TV is still starting…" with a spinner, and are requested again when it answers (`scarlet/src/shell.rs`, `model.rs`, `render.rs`, `pc.rs`). A change that cannot be made yet says "The TV is still starting. Try again in a moment" (`typing.rs`, `system.rs`, `tv_settings.rs`). News and Community wait and are read again. Test picture mode: `SCARLET_EARLY=1` (`scarlet/src/shots.rs`). Cold start with 0.3.4, measured once: visible 10.26 s after power-on (0.3.2: 10.51 s). The starting texts are not seen on the screen yet.

## Scarlet 0.3.3 (2026-12-23)

**Fixes from the full debugger sweep** over the changes since 0.3.0 (service and web player, and Rust): hosted position and Continue watching, the Wi-Fi repair retry (`state.wifiRejoin`, `wifiState.answered`), `launchHome(pressed)` for button presses only, Home over an input after a suspend, the sleep timer's confirmed power-off, Bluetooth answers that do not count as disconnected, and the settings fixes listed in [TASKS.md](../TASKS.md). None has been seen on the screen.

**Firmware updates.** `node /media/developer/aurora/first-app.js off` must be run before a TV firmware update. If the update removes root, LG's start file copy `/var/luna/preferences/bootd.json` stays, and nothing refreshes it.

## Scarlet 0.3.2 (2026-12-23)

**First app at a cold start.** `tv/first-app.js` (run by the service; `node first-app.js status | off` on the TV). webOS starts the app named by the general setting `selectedInputApp` from the list `inputApps` in its start file, `bootd`'s configuration. `bootd` reads `/var/luna/preferences/bootd.json` in place of `/etc/palm/bootd.json` when the first exists. `first-app.js` writes a copy of LG's file with `inputApps.SCARLET = "com.aurora.scarlet"` and sets `selectedInputApp` to `SCARLET`. The earlier value is kept (`startInputWas`) and restored by `off()`. LG's and Homebrew's own files are not changed. A running service switches it on again unless Aurora is Home or "Start on Aurora" is off; those two undo it by themselves. After a TV firmware update the first start still uses the old copy; the service refreshes it about 2 minutes later (from the code; not tried).

`scarlet/appinfo.json` sets `lockable: false` and `checkUpdateOnLaunch: false`. With 0.3.1 webOS waited for its app-lock check between the launch request and the start of the process.

Before the service answers, Scarlet opens TV apps and HDMI inputs itself (`open_app` in `scarlet/src/ums.rs`, lane `@launch` in `service.rs`, `send()` in `shell.rs`). Aurora's own pages, menus and launches with parameters still wait for the service. `scarlet/src/first.rs` writes `/tmp/scarlet-first` when Scarlet is shown within 30 s of power-on; the service then leaves the screen alone at its boot step instead of opening Home over the viewer's choice.

Measured with one restart: launch request 9.49 s after power-on in the 0.3.1 run (LAUNCH_BEGIN 10.15 s, process 14.45 s, visible 14.83 s). In the 0.3.2 restart: LAUNCH_BEGIN 9.74 s, process 9.79 s, visible 10.51 s. The process now starts right after the launch, instead of 4.3 s later. In that start the service process began at 38.91 s and was listening about 42 s (Homebrew sets that time; 0.3.1 had 39.87 s and about 41 s). In that start the owner pressed OK on the remote at 19.71 s; HDMI 3 was launched at 19.93 s (empty caller id, which fits Scarlet's own direct launch) and was visible at 20.30 s, before the service answered. It stayed in front after the service was up.

## Scarlet 0.3.1 (2026-12-23)

**Start.** Home is kept in Scarlet's own folder (`home.json`, `*.pic`, `wind.txt`, mode 600) and shown by `scarlet/src/first.rs` until the service answers. An app chosen before that opens afterwards unless the viewer went elsewhere; settings are refused with a message until then. `scarlet/src/faces.rs` reads fonts a part at a time (the first 256 characters, then groups of 16 from a small TrueType file); `scarlet/src/gl.rs` `Shaders` keeps compiled shaders in `shaders.bin` beside the program. Measured: relaunch to visible 245 to 256 ms warm, 405 to 430 ms with empty caches (0.3.0: 1546 to 1945 ms). With Scarlet as Home only (0.3.1, restart at 12:18:37 local): visible 36.36 s after power-on, against 41.07 s with 0.3.0. Since 0.3.2 Scarlet is also the first app at a cold start (visible 10.51 s); see the 0.3.2 section above.

**Text.** Enlarged text is drawn at its final size (`gl.rs` `text()`), so the highlighted HDMI button on Home is sharp.

**List pages.** `scarlet/src/crimson_pages.rs`: Blue Crimson TV is eight across with the title under focus; Anime is seven across with covers that open.

**PC page.** `scarlet/src/pc.rs` says why the page is empty and links Plex by a code.

**Wi-Fi panel.** `scarlet/src/system.rs` has Aurora's switch; the panel is seen on the screen.

## Scarlet 0.3.0 and Aurora 2.8.0 (2026-12-23)

**Two programs, one Home.** Aurora and Scarlet are separate. Neither opens the other or has a switch for it. Home is chosen on the PC with `tools/home-launcher.ps1 -To scarlet|aurora` (POST `/scarlet/home`, `tv/aurorad.js`). While Aurora is Home the HDMI panels are Aurora's; while Scarlet is Home they are Scarlet's. Aurora opens when Scarlet does not start. The web overlay answers when the native panel fails twice. A deploy leaves the Home choice alone.

**Scarlet's own parts.** Catalogs and title pages are native. Hosted episodes play in Scarlet's own web player, `scarlet/player/` (package com.aurora.scarlet.player). `scarlet/assets/settings.json` and `drawer.json` are Scarlet's own; `scarlet/icons.cjs` only makes the icon sheet. Removed from the kit: `aurora-ui.json`, `verify-ui.cjs`, the settings `scarletTvGrid`, `scarletAnimeGrid`, `nativePanels`, `crimson`, the TMDB row and "Check for updates" (a row is still in `app/settings-ui.js`, to confirm).

**Settings, places and layouts.** `scarlet/src/settings.rs` reads `scarlet/assets/settings.json`: 13 Launcher categories, 12 TV categories, at most nine rows a page, pages inside pages, hold OK to move a category or setting (`settingsRows`). Each part has `layouts.<part>` and `themes.<part>` for home, quick, picker, recents, tv, anime, pc and settings; Blue Crimson is one theme in the list. `tv/scarlet.js` is the settings bridge. It holds `migrate` (Aurora's settings carried over once at the first start) and the retired keys: the old `crimson` setting is moved into the per-part keys and deleted. `recentMenus` (names `menu:plex|tv|anime`) decides which menus Recently opened lists. `scarlet/src/places.rs` keeps the page, row, scroll and title of PC, TV and Anime while the viewer is elsewhere (`keepPlaces`, default on). `homeReturns` (default off) sends Home back to the submenu left, and a second Home goes to Home. `clockWeather` sets the weather beside the clock in `scarlet/src/clock.rs`.

**Designs.** `scarlet/src/crimson.rs` and `scarlet/src/crimson_pages.rs` draw Blue Crimson (`docs/design-blue-crimson.md`). `scarlet/src/tempest.rs` is the first layout, Tempest (`docs/design-tempest.md`). `scarlet/src/system.rs` holds the panels for Wi-Fi, Pixel Cleaning, updates and deleting an app. Quick Settings, the picker and Recently opened never leave the page underneath (`scarlet/src/navigation_check.rs` covers 7 pages x 3 layouts and every way to close them).

**Service (`tv/`).**
- `tv/ssh.js` `lanPresence`: when the Wi-Fi link stays up but nothing passes to the router's wired side, the TV checks the computers that used SSH with ARP. If none answers and the router does, the TV rejoins Wi-Fi (`wpa_cli` reattach, then Wi-Fi off and on). It rests 2 minutes, and 30 minutes after three tries, and while something plays it makes at most one short try of 0.3 s and never switches Wi-Fi off and on. Other failures were the TV in Suspend.
- `tv/plex-route.js`: the static route to the Plex computer goes while that computer answers directly. Sent over the router, its answers (SSH too) would otherwise go the long way.
- `tv/aurorad.js`: `pointerMoved` (a move of 24 units or more counts as activity; the Magic Remote sends absolute coordinates, EV_ABS); `noteMedia` (media events from the `com.webos.media` subscription; a preview's end starts the countdown from zero); `catalogInFront` (Scarlet's player gets the service's answers while Scarlet is in front); `fromScarlet` and `authorizedApp` (requests from Scarlet itself, from this TV and without any browser header, while Scarlet or its panel is seen, may delete an app, switch Wi-Fi and start Pixel Cleaning; web pages may not).
- Power state is asked every 30 s instead of 5 s once its subscription answers.
- `checkSshOutside` and its log line are removed (`test/service-log.test.js` checks that they are gone).
- The Aurora TV catalogue refreshes at most every 10 minutes. Reports carry no Wi-Fi name, Plex server name, IPv6 address or plex.direct host (`tv/report.js`). The boot script (`tv/init.d/aurora`) restores four more modules.

**Install and release.** `tv/install.sh` goes on past a package that cannot be installed, and says so at the end. A self-update opens nothing over an input. The release archive carries Scarlet's kit, panel and player (`native/package-release.cjs`).

**Panels.** The `nativePanels` setting is retired: the native panels run whenever the panel process is started (`startPanel` in `tv/aurorad.js`). Two failed openings in a row still switch to the web overlay, until aurorad restarts.

**Rules, confirmed 2026-12-23 (`RULES.md` 17).** Native Rust everywhere except hosted episodes. Image decoding is 64-bit. The shell stays 32-bit, because webOS's SDL, GLES and luna libraries are 32-bit only. The service is still Node; moving it to `scarletd` (64-bit Rust) stays a long-term item.

## Integrated TV and Anime playback in 2.6.10

The catalog owns remote navigation. Opening the wheel never gives focus to the episode frame. `tv/anime-wheel.js` uses the same local webOS connection as the TV player guard. It requires a foreground launcher and matches the exact episode frame. The adapter enumerates player settings and calls the existing selection handler. Each selection checks the displayed group and choice again to guard against a changed menu. A normal subtitle selection replaces a multi-track selection. Blue remembers the last single track for the current player. If the bridge is unavailable before an action, the basic player shortcut is used. An uncertain result after submission is never retried as a second toggle.

`aurora.anime.wheelLayout` stores only order and hidden setting keys in local storage. The Edit tab freezes its row list while provider data arrives. Hidden choices and absent server settings survive a change of source. The gear, Back, Edit and Done are independent of the saved rows.

The episode clock is processed before terminal status. An end event during the settings sheet is held until dismissal. Cancel, explicit pause, a hidden document and superseded frames suppress advancement. With Auto skip enabled, the Anime service requests opening and ending intervals from AniSkip using the MAL identifier and episode number. The fallback requires a runtime within four seconds and bounded intervals. An ending that reaches the last frame reserves time for a cancelable prompt. No fixed opening duration is assumed.

Auto next season defaults on. The TV player checks the returned title key and numbered season to reject providers that substitute a different season. Anime requires an explicit SEQUEL of type TV, TV_SHORT or ONA. The integrated player keeps the full episode list for the destination season and skips unavailable items.

## Native catalog and rendering updates

The shared launcher mirrors a fixed set of presentation and playback options from each catalog to the settings bridge. Only the built-in service domains can be selected. Native preference edits are applied to local storage before opening the shared frame, preserving unrelated data and the episode layout migration flag. The settings response carries no catalog credentials or watch history. The grid uses stable title IDs to retain focus after asynchronous updates. Episode layouts share their column counts with directional navigation. The renderer limits work to visible rows and clips pointer regions. A separate request queue handles Anime stills in 48-episode batches. Each response carries the selection generation and page number.

Midnight skips wallpaper rendering and uses opaque panels. Other themes apply wallpaper dimming in the wallpaper pass and saturation in the final 160 × 90 blur pass. The static AArch64 worker reuses compressed image storage up to 512 KiB. Larger allocations are released after each decode. The ARMv7 process retains the compatible SDL, GLES and webOS bindings and local image fallback.

The loopback catalog-list endpoint stores a compact My list per catalog and an edit queue in scarlet-list-tv.json and scarlet-list-anime.json. The service rejects stale revisions. The launcher merges pending edits into the current local list and acknowledges them after storage succeeds. Recent progress and release shelves stay in memory, with a copy in `/tmp` so an aurorad restart keeps them. A pending history removal stores the title ID and position until acknowledged so it cannot erase a newer playback position. Stream URLs and account data are excluded. Explicit catalog exit waits up to 2.8 seconds for synchronization and checks visibility, navigation version and the foreground layer before returning to Scarlet.

The native search keyboard accepts letters, digits and spaces. TV keeps up to 1,400 visited cards for the session. Anime sends queries through the existing provider reader. A fully open Watched or Title page skips drawing the wallpaper and underlying shelves. Only the visible portion of the episode grid requests images.

## Scarlet 0.1 preview

The shared build uses the full Aurora interface. The optional native preview draws Home, Apps, the themed PC library, Wallpapers, the input picker, recent apps and both settings menus. Native Quick Settings caches the foreground drawer in a 440 × 1024 RGBA texture. Sliding and fading reuse those pixels until a selection, clock, artwork or data change requires a redraw. It draws directly if the framebuffer is unavailable. The C4 installation remains separate from these builds.

The webOS SDL keyboard event includes inputSource in word three. State and repeat follow in word four, then scan code and symbol. The PC browser uses the same section, page, episode and playback endpoints as Aurora. Its requests carry a generation so delayed replies cannot start playback after navigation or suspension. Directional focus changes update scroll targets while rendering clips the visible rows.

TV and Anime launch the selected app or use the complete integrated catalog. A foreground catalog opened by Scarlet can return to it on explicit exit. Both Pixel Cleaning shortcuts use the authenticated launcher dialog. Cancel and Back return to the native drawer. Credentials stay in the launcher. The HDMI overlay keeps its own navigation.

### Native TV playback

The opt-in [video preview](scarlet-playback.md) keeps media service calls off the render thread. Each stream request carries a sequence number. Closing the player cancels resolution and invalidates the reply. The renderer clears to transparent black for the video plane and draws the HUD or active system drawer above it. A transition waits for media teardown and pending history writes before starting another episode or returning to the shared player.

Native TV search merges a bounded index of 1,400 titles with local shelves. My schedule reads saved and recently watched series. The native catalog and shared launcher exchange progress and ratings through the revisioned list endpoint.

See the [native panel preview](scarlet-panel.md) for the separate window and foreground guards.

### GPU batching

Each rectangle contributes four 64-byte vertices. A shared table of unsigned 16-bit indices describes both triangles. Batches flush on texture changes or at 512 rectangles. Vertex data per rectangle drops from 384 to 256 bytes before indices. This is a geometry count, not an FPS measurement. Square fills and unrounded pictures skip the rounded-edge shader calculation.

### Native catalog sections

The settings `scarletTvGrid` and `scarletAnimeGrid` were removed on 2026-12-23, with the runtime override `SCARLET_EXPERIMENTAL_MENUS`. The native catalog sections are always used; the tab mode no longer chooses between them.

Native filters keep a separate draft until Show results. Applying a filter resets page history, paging carries the applied values and switching sections starts clean. The schedule parser removes repeated series ID, time and episode combinations. The final grid row uses the controls’ height when calculating scroll limits.

The catalog worker serves Movies and Shows through the TV endpoint and search and schedule through the Anime endpoint. A dedicated grid worker keeps a slow section read out of the PC and episode queue. While it reads, each new tab selection replaces the pending one. Back clears that pending destination. Each section request carries a local sequence number. Only a reply matching the active request can replace the grid. Leaving the section drops its state. Discover records actual page offsets so Previous also handles partial batches.

Worker completion posts an SDL event. A quiet screen can wait up to 250 ms for the next housekeeping tick while network requests run. A texture upload yields to drawing, then the loop checks the reply queue again immediately in case it already consumed several SDL events together.

The renderer clips cards and pointer targets to the visible area, animates focus to 104% and draws the footer as buttons. Poster downloads share the bounded artwork queue. The previous and next controls use the catalog response count. A second press on the current section opens the shared view for full filters, library actions and playback.

Scarlet is a separately packaged Rust launcher. The main thread owns an SDL2 window and OpenGL ES 2 context. It submits textured quads and text from a glyph atlas, clips rows to the viewport and animates toward scroll targets using elapsed time. Two small framebuffer textures hold the separated horizontal and vertical blur passes. Wallpaper changes refresh the blur. Screen glass on the native drawer samples that wallpaper. The HDMI overlay still uses Aurora's capture path.

The Rust service keeps blocking requests off the display thread. Bounded queues isolate catalogs, image requests, settings, quick controls, shortcuts and app launches. The texture cache evicts least recently used images above 20 MiB or 96 entries. The wallpaper, text atlas, framebuffer textures and CPU decode buffers are separate. The launcher requests vertical synchronization and sleeps between changes. Worker replies wake SDL.

The ARMv7 process loads the C4 graphics stack. A static AArch64 image worker on private pipes emits SCI2, accepts three little-endian 32-bit words for source length, target width and target height followed by encoded bytes, then returns width, height and RGBA pixels. A zero source length selects a profile image from the eight allowed Unicode characters. The second word contains the code point and the third must be zero. The worker extracts PNGs from the system emoji font on first use and caches the small decoded images. The shell validates profile responses against a 64 × 64 limit. Zero response dimensions mean an unsupported image. The shell bounds the source, validates dimensions and falls back to its own decoder if the worker fails. No 64-bit graphics driver is bundled.

The existing loopback service still owns webOS controls and app management. A pending GET /scarlet/keys?home=1 accepts only Home. The native preview polls GET /scarlet/keys?saver=ready for additional shortcuts only when Scarlet is foreground and the overlay is hidden. It expires after nine seconds. Without a listener, input and Quick Settings use Aurora's existing routes. Launcher settings → System → Home launcher selects Aurora or Scarlet for the Home button, startup, wake and empty-screen recovery (`GET /scarlet/home` in `tv/aurorad.js`). Switching to Scarlet first installs its kit from `/media/developer/aurora/kits` when the copy differs from the installed one (SHA-256 in `kits/installed.json`). If Scarlet does not ask aurorad for its keys 15 s after it opens as Home, Aurora opens and Home goes back to Aurora right after a switch or on the second miss in a row (`watchScarletStart`); an input webOS shows because Scarlet died does not block that, one the viewer opened does. A refused launch keeps Aurora as Home and the answer is ok:false. If Scarlet exits to an empty screen, the companion opens to avoid a restart loop. The cold-start activity follows the selected Home app. Scarlet retries service reads when it starts before the daemon.

In foreground Scarlet, the service offers the screensaver to a capable listener and issues a launch token. The native process acknowledges it before drawing a private black background with additive sparks. Idle periods sleep between bursts. Lost stop events are detected when the next poll presents its token. Older builds, HDMI and other applications keep the overlay path.

In TV and Anime, the shared pointer handler runs before timeline and focus listeners. A manual hide belongs to a single playback session. Hover and cursor notification events cannot reopen the controls. A click releases the pointer, and navigation keys resume the controls. Player settings still open on a held green key.

Launcher settings and TV settings use a shared category renderer in each shell. The web companion supports all four settings designs and independent category orders. The native preview implements split view, tiles, sidebar and classic navigation. The build extracts labels, help, clock zones, control names and glyphs from the companion scripts. Rapid edits coalesce by setting name while a write is pending. The `tvSettingsLayout` switch was retired on 2026-12-22. Native catalogs forward a title ID and optional season and episode through the existing launcher. Catalog code validates those fields before opening the integrated UI. Advanced web views remain available. See [coverage and checks](verification/scarlet-0.1.md).

## 2.6.7

**Quick Settings.** The overlay requests `/drawer` as it opens. The response includes settings, cached connection controls, known connected Wi-Fi status, optional panel history and a ready picture result for that launch only. Missing data uses the independent routes. Tile painters wait for the drawer. Home keeps its previous timing. The overlay decodes the capture asynchronously and uses a 160 × 90 canvas with a 2 px blur and scaled overscan. Home still uses 320 × 180.

**Crash protection.** The C4 owner opted in through `wifi-direct-guard.json` in Aurora's device data directory with `{"enabled":true}`. The file is outside the install payload. In `tv/connectivity.js`, the guard requires the matching MediaTek module, an applied Miracast-off policy, an idle p2p0 and no active peer group. It records the control socket identity in the runtime directory before pausing discovery. On Miracast enable it restores the change it owns before starting services. A different socket invalidates ownership. The [supplicant control interface](https://android.googlesource.com/platform/external/wpa_supplicant_8/%2B/8183656c/wpa_supplicant/ctrl_iface.c#7163) uses a runtime flag for this operation. On this C4 the interface configuration read stayed at zero after a successful pause. The guard uses its ownership record for restoration.

The memory guard reads available RAM and free swap together every two seconds, or every 500 ms when the browser is in front or available memory drops below 300 MiB. It stops cleanup after pressure subsides and checks foreground changes between closes. A missing reading cannot trigger the browser fallback. The fault reporter retains the panic line and adds a fixed description for recognized stacks without copying raw stack data into the report.

## 2.6.6

**Overlay lifecycle.** HDMI can remain the reported foreground while com.aurora.cc is visible. In `tv/aurorad.js`, overlay lifecycle events and the current launch's glass request identify an open surface. Background and stop events invalidate its stamp and opening picture. A repeated press during capture cancels the pending launch. A different button takes over the same capture. Quick Settings starts picture reads alongside the capture and permits one matching GET within 1.4 s. Picture writes invalidate that result. The overlay receives Screen glass with the launch, releases its blob on hide and uses a non-cacheable image response. Ordinary picker dismissal and drawer dismissal share the same hide and close fallback in `app/main.js`.

**Catalog motion.** `app/catalog/motion.js` loads before each catalog script. A critically damped scroll runs per axis, retains velocity during repeat, resets on reversal and respects reduced motion. Grid track counts live in a WeakMap tied to the current grid. Shelf navigation checks adjacent rows before the general spatial search. Transformed title-page rails use shorter transitions on held arrows. The background cache holds up to eight detached 64 × 36 canvases. Anime uses an intersection observer for newly fetched stills and disconnects it on redraw.

**Glasshouse.** `tv/privacy.js` compares the hosts policy once per pass and skips unchanged app copies for at most five minutes. Changes to file identity, size, timestamps, contents of the source policy or blocking mode invalidate the comparison. Missing or empty source files leave app copies untouched. `tv/services.js` retains only catalogued process names and rechecks the executable before signalling a PID. The service list, privacy controls and third-party credits remain in place.

## 2.6.5

**Catalog glides (`app/catalog/tv.js`, `anime.js`: `glide()`, `aim()`, `focusScroll()`).** Arrow moves scroll `main` and `.rail` with a requestAnimationFrame ease-out (140–240 ms); a held arrow retargets the running glide, and the focus math measures from where a glide is heading. A page drawn anew (`render`) sets `instantGlide`, so it appears in place. `main` and `.rail` are GPU scroll layers (`will-change: scroll-position`) with `overflow-anchor: none`. The wheel moves the page also over shelves; a sideways wheel moves a shelf.

**Anime title page (`titleDetails`, `wdEpisode`, `loadStills` in `app/catalog/anime.js`; `.wd*` styles copied from `tv.css`).** The same track model as the TV title page (`.wdTrack`, `wdMove`, `wdFocus`). Backdrop and logo come from the series' `artworks` (TVDB background, TMDB clearart). Episode stills: `tv/catalog-anime.js` kind `stills` asks Kitsu (`/api/edge/episodes` with an episode-number list, 20 a request) and fills gaps from AniList `streamingEpisodes`; the page patches cards as they arrive and caches them per series (12 series). Episode layouts: Title page (default, one-time migration `pageVersion: 2`), Thumbnails, Classic, List, Grid; 60 episodes a page on the title page, 24 elsewhere.

**Player bar and green.** The bar is a three-column grid (`.barSide`, `.transport`, `.barSide.end`). After a green press hides the controls, a pointer move within 60 px and 1.5 s (`quietPointer`) does not bring them back.

**Glass transparency (`glassClear` setting, `html[data-glass-clear]`, `--glass-keep` in `app/themes.css`).** Every glass tint (`--glass-tint`, `--liquid-plain`, `--liquid-scrim`, the plain glass gradients) multiplies its alpha by `--glass-keep` (Off 1, 10 % 0.9, 30 % 0.7, 50 % 0.5, 100 % 0); in the overlay app at least 0.6.

**Screen glass (`screenGlass` setting, `html[data-screen-glass]`).** Off / 10 / 30 (default) / 50 / 100. When on, aurorad captures the screen (`captureGlass`, about 0.25 s) before it opens the overlay for Quick Settings (`control-center`, opening only) and the picker (`inputs`); the overlay page bakes the picture (`inputGlass`) for both and `html.overlay[data-screen-glass] body.bakedGlass` sets `--glass-keep` (1.4 / 0.9 / 0.55 / 0). `/glass-shot.jpg` waits for a capture still running. Off: no capture and the plain glass.

**Quick Settings and the picker.** The picker is `instant` in the overlay; its captured glass is baked in idle time on a `willReadFrequently` canvas. Quick Settings paints its saved values (`ccText`) before its first open in a fresh page; in the launcher the drawer slides 40 px and fades (0.24 s open, 0.16 s close). aurorad answers `/status` from the running connectionmanager subscription (`lastConn`) and reads the Wi-Fi radio only when not connected; it logs the glass capture time; it runs with `MALLOC_ARENA_MAX=2` (`tv/init.d/aurora`). Measurements: [verification/2.6.5.md](verification/2.6.5.md).

## 2.6.3

**Stream relay (`tv/stream-relay.js`, the root cause of the TV episode skip).** The provider's CDN answers an open range (`bytes=N-`) with a small piece (2.35 MB of 1.55 GB measured); desktop browsers ask again, the C4's media pipeline takes it for the end of the file and the video reports `ended` at its duration. aurorad serves `http://127.0.0.1:7777/relay/<token>/<address in base64url>/video.mp4` (the TV's media stack did not open a relay address with a query string) and asks upstream piece after piece until the requested range is complete (a piece that breaks off is asked again from where it stopped, up to 3 redirects are followed and checked again, the idle limit runs only while data flows so a paused player keeps its stream). If the relay fails, the page and Aurora's own player fall back once to the direct address; after an aurorad restart the guard hands the open page the new relay address. Only https addresses on named public hosts (each resolved address checked against private ranges), port 443, GET with a byte range, and the random token of this aurorad start. It is answered before aurorad's `fromWebsite` check, because the media requests come from the https player page. Users: Aurora's own player (`/catalog/tv` play results get `relay` for progressive sources; `streamOf()` in `app/catalog/tv.js`; the catalog page's CSP allows media from `http://127.0.0.1:7777`) and Aurora TV Player (the page script, below, hands every progressive `<video>` address to the relay and keeps the site's own address in `src`/`currentSrc`).

**Watched API mode (`tv/catalog-tv-api.js`, `tv/catalog-tv.js` `read`, TV menu Settings → Connection → Watched API, `cfg.api`, default on).** The owner supplied an OpenAPI description of watched.cx's app API (recovered from the Watched Fire TV app 1.0.17). Only public calls, no account or device session: `/api/tvapp/v1/home`, `/search` (type movies|shows, genre as a lower-case name, year, sort rating|newest, provider as a TMDB number), `/title/{type}/{id}`, `/title/tv/{id}/season/{n}?page=`, `/play` and `/server` (servers with the `api` resolver; `box` servers are left to the website). Answers are mapped to the page reader's shapes; any failure or refusal falls back to the page reader. API detail data has no cast photos, roles, TMDB score or air dates: cast shows as cards with initials, and My schedule keeps reading the pages. Each request has one time budget (play 20 s on one host, detail 25 s). `/server` is rate limited ("Too many streams", 429). Aurora's own player re-resolves a fresh address through the API on a false end.

**Aurora TV Player guard (`tv/tvplayer-guard.js`, `tv/tvplayer-page.js`, `tv/aurorad.js`).** When `com.aurora.tvplayer` comes in front, aurorad looks up the player's watched.cx page on WebAppMgr's DevTools port (it connects to 127.0.0.1:9998) for up to 40 s, attaches, adds the binding `auroraTvPlayer`, and installs `tv/tvplayer-page.js` for the current document and every later one (`Page.addScriptToEvaluateOnNewDocument`). Binding calls count only from the page's main-frame default context (tracked from `Runtime.executionContextCreated`), never from the site's ad or embed frames; the page script itself returns early in frames. A failed attach closes its connection; a connection that drops while the player is still in front is attached again. This replaces 2.6.2's rule of no script in the hosted page: the page gets no key and no launcher API, only the binding.

The page script:
- **False ends.** A `pause` or `ended` at the end of a video longer than 2 minutes, when the last real position (or the position the viewer asked for) is more than 30 s before the end, is stopped in the capture phase before the site sees it, and the same source is loaded again (`load()`) and set to the wanted position. "Real" play is a move no longer than the wall-clock time since the last update allows. `timeupdate` at the false end and during the reload is stopped too (the site would save it as progress). A false end during a reload is answered after it; after five rescues in a minute the end goes through. Messages: `rescue` (logged as `TV player: false end stopped, ...` and kept in `logs/aurorad.log`), `route`, `progress` (every 10 s), `leave`.
- **BACK.** aurorad's short BACK in the TV player calls `window.__auroraTv.back()`: on a player page it opens **Leave this episode?** (shadow DOM, above the site's fullscreen element), BACK again stays; elsewhere on the site it leaves. Leave → aurorad relaunches the launcher with `{returnToCatalog:true}` and then closes the player. If the guard is not attached, BACK returns straight to Aurora. If aurorad does not answer a leave, the page goes back to the player's first page after 1.5 s, which closes it as in 2.6.2. Known change: BACK no longer reaches the site's own menus (server, captions); they close with their own buttons or the pointer.

**Return to the TV catalog (`app/main.js` `returnToCatalog`, `app/catalog.js` `lastPlayback`, `app/catalog/tv.js` `applyLastPlayback`).** The launcher keeps its TV catalog layer (it no longer goes Home after the player). `GET /tvplayer/last` gives the hosted player's last episode and position (from route, progress and leave; 12 h). On foreground the catalog puts it into Continue watching (a missing position keeps the saved one) and shows that episode, switching season when needed. The empty-screen fallback after the player also opens `returnToCatalog`.

**Title page "Watched" (`app/catalog/tv.js` `watchedDetails`, `tv.css` `.wd*`).** The default episode layout (migrated once with `pageVersion: 2`; Classic, List and Grid stay). Sizes are watched.cx's at 1920 px. The page moves as one composited layer (`.wdTrack`, `translate3d`, 0.5 s `cubic-bezier(.2,.8,.25,1)`, 0.16 s linear while an arrow is held); rails move the same way. `wdFocus` moves only when the focus leaves a band under the header, from layout offsets. No live backdrop blur inside the moving layer: the facts panel's frost is the backdrop blurred once by a plain filter; the colour wash is the backdrop painted into a 64x36 canvas. A scrim under the header fades in once the page has moved. Season changes keep the page, dim the grid and fade the new one in. Ratings (title and per episode, hold OK on an episode) and Mark as watched are stored in the catalog's local storage (`aurora.tv.ratings`, `aurora.tv.watchedTitles`). `tv/catalog-tv.js` passes episode stills (IMDb images asked at 544 px), overviews, cast with roles and photos, and the first air date. Font setting: DM Sans (bundled Latin subset, OFL), Outfit or the launcher's font, for the whole TV menu.

**Players (`app/catalog/anime.js`, `app/catalog/tv.js`).** Up next appears 15 s before the end; OK on the timeline or with the controls hidden plays the next episode; Up from the timeline focuses Play now. The end advances unless the viewer paused on purpose (`userPaused`), also when the anime provider reports Paused instead of Ended; `advance()` runs once per episode. The anime embed lookup is retried once. Aurora's own TV player has the false-end guard (`falseEnd`, at most five reloads). Both catalogs' **Leave this episode?** uses the same card as Aurora TV Player's.

**Launcher settings switches (`app/settings-ui.css`).** The design rules' `.rValue` font sizes beat the switch's `font-size: 0`, so "On"/"Off" was printed under the knob; a later rule hides the text.

**Measurements** (the script was removed on 2026-12-26; it is in Git's history). Memory of Aurora's processes and requestAnimationFrame pacing for Home moves, Quick Settings and the input picker, on the TV.

## 2.6.2

Integrated ReWatched keeps direct video in its existing controls. Hosted movie and episode playback now uses Aurora TV Player, a hidden component bundled with Aurora. It opens the provider’s own player at watched.cx without launching LG Browser. Website shortcuts and Live TV still use the browser.

The launcher hands a validated movie or episode path to com.aurora.tvplayer. This component has no launcher key. It opens a top-level page with a fixed HTTPS origin. Back navigation to its local entry point closes the player. A new title replaces a suspended player window without clearing persistent webOS storage. The update archive includes the hidden player IPK.

The player has its own webOS storage. Phone approval from a different browser or app may not carry over. Sign in once in the new player when prompted. Watched controls session expiry and can require another confirmation. Aurora does not copy credentials or change that expiry.

## 2.6.1

Launcher settings → TV & streaming now contains both TV tab and Anime tab. Each independently chooses Integrated or the corresponding standalone app. Watched 26 has been removed from the choices. Its saved selection falls back to integrated ReWatched.

## 2.6.0

The TV and Anime buttons load catalog.js on demand. The active layer has one local document containing only bundled catalog code and styles. Its lifecycle owns focus, Back, activity, glass properties and cleanup. The launcher transfers focus when Quick Settings opens. Data uses independent aurora.tv and aurora.anime storage prefixes. The Quick Settings package omits both catalogs.

POST /catalog/tv and /catalog/anime delegate to a lazy worker with two fixed readers. Each validates routes and hosts. The worker accepts up to eight outstanding requests, has a timeout and exits after 30 idle seconds. Horizontal shelf movement uses adjacent controls before falling back to geometry. The launcher skips wallpaper polling while catalogs are open. The shared YouTube icon comes from the owner’s local artwork.

Watched requires a top-level window for its hosted player. Aurora opens that page in the TV browser when direct video is unavailable. The website controls hosted playback. Green works in Aurora’s direct player and ReAnime’s episode controls. ReAnime’s provider-specific gear still requires the pointer.

## 2.5.9

Over HDMI and other apps, Quick Settings uses native window show and hide with no CSS slide. Resume sometimes stalled even when webOS delivered the command promptly. An open defers service reads for 100 ms. Home checks the launch timestamp when the drawer can move. If a command has waited a full slide duration (150 ms to open, 100 ms to close), it goes straight to the final position. BACK and pointer actions do not inherit a previous launch timestamp.

LG's Luna service can independently start the legacy DVB tuner. The SAM Live TV app policy does not prevent this. On this C4 only, the owner enabled an additional block. After SAM confirms the app block, `tv/broadcast.js` checks the local `block-legacy-dvb` flag and the DVB profile. It bind-mounts an empty non-executable file from RAM over `/usr/sbin/legacy-broadcast-dvb`. It checks the mount point, device and inode before removing its own mount. Disabling the Live TV policy releases the mount on daemon startup. The optional flag survives package installs and daemon restarts. The mount lasts until release or reboot, so early boot activity before Aurora runs remains possible. [Checks and CLI](verification/2.5.9.md).

## 2.5.8

The C4 keeps the overlay page after a normal Quick Settings dismissal. BACK, another press of Settings or a pointer click outside the drawer can call `PalmSystem.hide()` after the exit. A missing or rejected hide falls back to closing. A timer closes an unresponsive window if it stays visible. A new launch cancels the timer. Input selection, app launches and the screensaver retain their existing close paths.

The backend can request a hidden page once HDMI has been active for 1.8 seconds. It checks available memory (300 MB), free swap (128 MB), foreground input, power, screensaver state and the list of running apps. Any intervening overlay request cancels preparation. An unexpected foreground event during preparation disables it for the session. The memory guard can release a background overlay. Eviction does not start a reload loop.

The page prepares controls while hidden. A real relaunch activates the window. Picture, network and secondary service queries wait until the slide ends, and reused drawers refresh settings. [Physical TV checks](verification/2.5.8.md).

## 2.5.7

The Settings command calls webOS immediately in Home and over an app. Only the dedicated input picker still calls `captureGlass`. Quick Settings uses the selected tint over HDMI and the precomputed wallpaper blur on Home. Switching from Inputs invalidates both pending image loads and pending glass encodes.

The drawer updates focus and its hint before measuring the closed layout. It starts the 140 ms entrance as soon as the window is visible. Closing takes 100 ms. Reduced motion skips both. Events older than the current slide are ignored. Suspension settles a slide even when webOS pauses timers. Closing an overlay discards queued paints before `window.close()`. Remaining updates run independently so a failure in one cannot block the others. A second Settings press removes panels above the drawer, preserving the previous screen and focus. BACK routing is unchanged.

Home indexes apps in one pass, avoids measuring the dock for the first tile, and saves a batch of icon previews in one storage write. Cached profiles, app metadata and inputs are checked before rendering. Both windows report errors to the local `/launcher-event` endpoint. Only Home reports normal starts. See [C4 checks](verification/2.5.7.md).

## 2.5.6

The C4 received 2.5.6 on December 13. Installed scripts and styles matched the source. The combined GET endpoints passed live response checks. [Results and test boundaries](verification/2.5.6.md) describe the background checks.

The installer exposes each package’s manifest version through `window.auroraVersion` in its local bootstrap script. System settings and its popup use that value. Older installs can fall back to `GET /update` and its `current` value.

### Startup and data

`app/features.js` applies cached settings once and calls `startHome` in `app/main.js`. Home starts three independent reads and draws the stored dock without waiting for them. The overlay reads settings separately and skips the Home wallpaper stylesheet.

| Read | Purpose |
| --- | --- |
| `GET /apps?home=1` | App list and dock, sharing one enumeration when the default dock must be calculated |
| `GET /settings?home=1` | Settings, recent apps, media availability, weather configuration and current wallpaper |
| `GET /inputs` | HDMI sources and status, independent of the other two reads |

`tv/aurorad.js` preserves the ordinary endpoints. The new launcher accepts responses from the earlier daemon and reads the missing data separately. Settings writes are ordered. Revision checks protect pending dock, input, picture and wallpaper changes. An unchanged app list, input set or wallpaper gallery can keep its existing nodes and focus. At idle the launcher caches up to twelve dock previews under 32 KiB each. The real icon replaces its preview on success.

### Quick Settings

On Home, the first idle callback after a frame prepares the shortcuts. An earlier press prepares them immediately. The overlay prepares only what it needs on open. Configuration received before the window is revealed can set the initial shortcut order and focus. Picture and status reads start immediately. The transform takes 170 ms to open and 130 ms to close. A transition event releases queued writes, with a timeout fallback for missed events. A new press cancels a pending close. Reduced motion bypasses the slide.

Arrow navigation uses control offsets that ignore the moving panel and the focus scale. Layout changes invalidate them. Glass placement batches geometry reads and encodes the blurred image asynchronously. Old results are discarded and replaced object URLs are released. HDMI capture still precedes overlay launch. No overlay preload, keep-alive or direct page channel was added.

### Other launcher work

`settings-ui.js` and `settings-ui.css` hold the editor, remote layout and wallpaper rotation. Script and style loading share pending promises. A change of view, layer or drawer cancels a pending screen action. Media controls load on first use or during idle time when configured. PC library discovery shares a request with the first open and retains only a linked, nonempty result for 30 seconds. Gallery, PC, media and privacy lists batch DOM changes. The screensaver sleeps between solo bursts and cancels its scheduled wake on stop.

`tv/services.js` takes one process snapshot per check or signal phase and rechecks each executable before signalling. The existing batched systemd reload and boot launch policy remain in place.

## 2.5.5 changes

**TV submenu and Watched app removed (2026-12-12, the owner's request).** The TV tab opens Watched 26 by default; the `tvTab` setting can also choose watched.cx in LG's browser through
`openSiteTrip()` or LG's Live TV (see "Watched 26 as the TV tab"). The files, routes and settings of the TV submenu, the Watched player, the standalone Watched app
and the Watched backend are removed (see the Components section, `app/` and `tv/aurorad.js`). Evidence: docs/verification/2.5.5.md,
"TV submenu removed". The memory guard in the 2.5.2 changes still applies to every watched.cx trip, which is now the TV header only.

**Watched 26 as the TV tab (2026-12-12, the owner's request: "implement the new watched 26 app into tv submenu. make the transition smooth and fast.").** Watched 26 is `cx.watched.webos` (version 1.0.34 on the C4, vendor "Watched webOS port"), a web app that is not Aurora's and not in this repository. `tvTab` gains `watched`, the default, next to `browser` and `livetv`. `openTv()` calls `openWatched26()`; if the app list is loaded and has no Watched 26, the TV tab opens the browser as before. The transition: Aurora fades in a curtain (`#tvCurtain` in `app/style.css`, opacity only, 0.14 s) that is Watched 26's own start screen (#090a0e with a 61 px spinner), and the launch is sent 60 ms into the fade. The curtain stays while Aurora is hidden; when Aurora is back it fades out in 0.2 s and is then display:none. While it is up, keys wait and BACK lifts it. A refused launch lifts it at once with "Could not open Watched 26"; if Aurora is still in front 8 s after an accepted launch, the curtain lifts by itself (`liftTvCurtain`). In `tv/aurorad.js`, `launch()` sends Watched 26 with `noSplash: true, spinner: false`; only if webOS refuses those flags (not a timeout) does it send the launch again without them. The flags are there because the C4's `/var/log/messages` showed LG's splash (`com.webos.app.splash`) from 0.6 s to 0.9 s after the app's window showed on a cold open (15:53:08 UTC), about 1.5 s in all, while a warm reopen (15:56:58 and 15:57:42 UTC) showed the app 24 ms after the launch. Watched 26 stays in memory after BACK at its top level (it calls webOS.platformBack), so only the first open after a TV start is cold. An earlier Aurora (before 1.18.3) also sent `noSplash`, and `/usr/sbin/sam` on the C4 contains the string. `HEAVY_BACKGROUND` lists Watched 26 last, so the memory guard closes it last and `openSiteTrip` closes it for a browser trip. `settingsResponse()` always sends `tvTab` (`watched` when none is saved): the launcher keeps a stored copy of its settings (localStorage `aurora.settings`) with the defaults filled in, and copies from before this change hold `tvTab: "browser"`. No hidden preload: that is an open option for the first open only. Evidence: docs/verification/2.5.5.md, "Watched 26 as the TV tab".

**Settings pages in four designs (`app/features.js`, `app/themes.css`).** `settingsDesign` (`split` by default, `tiles`, `sidebar`,
`classic`), chosen in Launcher settings > Appearance > Settings pages, decides how a category page is drawn; the main Launcher
settings list (`settingsIndex`) is the same in all of them. The rows still come from `pages[id](draw)` (`[label, value, run, hold,
class]`); `META` adds each setting's group, a line that says what it does and an icon, `SUMMARY` a line per category.
`fillRows()` draws them: Split view groups them under their names beside a card with the category's icon, name and summary;
Tiles puts one tile per setting in a four-column grid; Sidebar (`sidebarPage()`) lists every category in the saved order with
Power last, shows a category's settings 160 ms after the focus lands on it, and sends ◀ from the settings back to the category.
Classic is the 2.5.4 list. A value of On or Off is drawn as a switch (`.isSwitch`, `.switchOn`) in the new designs. Every pane is a
`.settingsCard`, so it takes the Liquid Glass material and `placeGlass()` lines it up with the wallpaper. Changing the design
reopens the Appearance page in the new one (`reopenCategory`).

**Remote picture after the owner's remote (`app/features.js` `REMOTE_KEYS`, `REMOTE_PRINT`, `app/themes.css`, `tv/remote.js`).** The
drawing (260 x 880) follows the owner's photo of 2026-12-12. `tv/remote.js` uses the codes the owner's remote sent in the button check of 2026-12-12: Prime Video 1038 (LG's `IR_KEY_AMAZON` slot) and
AD/SAP 994 (`IR_KEY_SCREEN_REMOTE`, opens TV settings since 2.8.3) are new, LIST is 362 and Movies 1083. The number keys, volume, mute, the wheel and
NETFLIX are drawn as the TV's own.

**Next episode in the PC player for Aurora's grouped episodes (`native/pc-next.patch`, `app/pc-catalog.js`, `tv/aurorad.js`).** The
Torrents library has no metadata agent, so Plex keeps every file as a film and the PC player's queue has no next episode. When an
episode is opened from a show Aurora grouped from file names, `pc-catalog.js` adds `parameters.aurora.next` (the keys of the episodes
after it, in season and episode order, at most 200). The patch keeps them in `plx_os::tv::launch` (`aurora_next_set`,
`aurora_has_next`, `aurora_next_after`); the player bar's `Controls::now` shows Next for such a title, and Next
(`perform_hud_command`) offers a new launch payload for the following key, the way a new link from Aurora would. The link leaves the
film and plays the next one behind the black curtain of `pc-return.patch`; `aurora_left_player(now)` takes that leave for the switch
(the frame clock, within 8 s of the press), so the app does not quit to Aurora in between. aurorad's watch after a passed BACK waits
12.5 s (instead of 0.9 s) without a film before it brings Aurora back for a film Aurora started, so a Next switch is not taken for
Stop. `prepare-pc-player.py` applies the patch after `pc-return.patch`; `pc-player.yml` records its hash as `nextPatch`, which
`package-release.cjs` checks.

**PC player checks.** The `build-bench: FAILED ... left 1 entry in its TMPDIR` lines in the upstream checks are printed by upstream's
own self-test of its bench tool (`ci/test_build_bench.py`), on purpose; they appear in the passing 2.4.0 run too. The 2.5.3 run
(48612291607) concluded success.

Evidence: [docs/verification/2.5.5.md](verification/2.5.5.md).

**LAN presence (`tv/ssh.js` `lanPresence`, `defaultRoute`, `tv/aurorad.js`).** The "SSH not reachable" outage was reproduced on
2026-12-12: the TV stayed associated and its own SSH answered, yet the PC on the router's wired side reached nothing for five
minutes. Every 15 s while the TV is on, aurorad now pings the default router (read from `/proc/net/route`) and sends an
unsolicited ARP for its own address (`arping -U`), and logs a change in the router's answer as `LAN: router <address> answers`
/ `does not answer` (kept in `logs/aurorad.log`). Broadcast ARP from the TV gets no reply on this network, so the check uses ping.

**Sidebar as the main menu (`app/features.js` `sidebarPage(id, focus, root)`, `openRoot`, `reopenCategory`).** With Sidebar chosen,
Launcher settings opens as the sidebar itself (root): focus on the first category, hold OK picks a category up (▲ ▼, OK saves
`settingsOrder`, BACK cancels), BACK closes the settings (`closeSettings`). Changing Settings pages closes the whole settings
screen without its onClose (`switching`) and opens it again in the new design on the same setting.

**Quick Settings: as in 2.5.4.** The 2.5.5 attempts (direct page channel, keepAlive, preloaded overlay, parallel glass picture,
glide or fade, steady-frame wait, timing logs) were taken back at the owner's request; see docs/verification/2.5.5.md for
the measurements.

**Cold start (`tv/services.js` `holdDownAll`, `tv/aurorad.js` `armBootLaunch`, `uptimeS`).** The privacy pass holds every service down
in one mask-reload-stop round: on the C4 each `systemctl daemon-reload` during the start was followed by systemd restarting
WebAppMgr (which ends every web app), so one round per service closed Aurora four times. Before arming the boot activity, aurorad
cancels every activity named `com.aurora.launcher.boot` (`activitymanager/list` needs `details`, `subscribers`, `current` and
`internal`), since each `luna-send` is another creator and a timed-out cancel used to leave one behind. "launcher start" and
"Aurora opened on boot" lines carry the TV's uptime.

**Installer with Aurora on screen (`tv/install.sh` `REOPEN_AURORA`).** Aurora in front no longer stops a deploy: its pages are
replaced and `/cmd/launcher` reopens it at the end. Inputs and other apps in front are left alone as before.

**Remote button check.** LIST sends 362, the ••• key 994, Prime Video 1038 and Movies 1083 on the owner's remote (quiet mode: every
key bound to `ignore` for the check; lginputhook logs a key before it applies a binding). The channel rocker's arrows are icons:
the TV's fonts lack the ⌃ ⌄ characters.

## 2.5.4 changes

**Power entry and hold-to-move (`app/features.js`, `app/themes.css`).** Launcher settings > Power holds Restart the TV and Turn off
the TV in one entry. Hold OK on a settings category picks it up: ◀ ▶ ▲ ▼ or the pointer move it, OK saves, BACK puts it back.
"Reorder categories" is removed.

**Remote buttons picture (`app/features.js`, `app/themes.css`, `tv/remote.js`).** A picture of the remote. Hovering a button shows what
it does now and Aurora's preset. `POST /remote {code, action}` sets a button to the TV's own binding, nothing, or one of Aurora's
actions. BACK takes only Aurora's BACK or the TV's; the Blue hold takes Game Optimizer or nothing. A "before Aurora" copy that holds
Aurora's own bindings is never taken for the TV's.

**Picture mode names and all presets (`app/main.js`, `tv/aurorad.js`, `app/features.js`).** `currentPicturePreset` names the picture by
the preset chosen last while the TV is still in its mode (`presetId` in `GET /picture`), else the one with this mode and backlight, else
this mode's preset without a backlight, else the nearest backlight. `GET /picture` also returns `allModes` (read from the TV's mode list).
"Show all presets" (`pictureShowAll`) lists presets of every kind of picture; Hide and Show in a preset's hold menu set `pictureHidden`.

**Screensaver after a pause (`tv/aurorad.js`, `tv/idle.js`, `app/features.js`).** Pointer motion restarts only the general idle time; the
paused wait counts button presses (`lastPress`). New setting "After a title is paused" (`pausedIdleSeconds`; 0 = the general time). BACK
while the screensaver lies over an app only ends the saver. The overlay closes whatever is in front (Home, the Movies button, any key
aurorad sees, another app coming in front).

**Empty foreground after a PC film (`tv/aurorad.js`).** Nothing in front for 1.2 s while the TV is on: Aurora opens its PC submenu after
a PC film, Home otherwise. The power state is read again first. An input in front after the player left: the player is asked again
every 0.5 s for 5 s; once it has quit, the PC submenu opens unless a key was pressed meanwhile. New log lines:
`nothing in front after com.aurora.pcplayer -> Aurora's PC submenu` and `PC player: BACK passed to the film (open)`.

**Persistent log and wake (`tv/aurorad.js`, `tv/ssh.js`, `tools/wake-tv.ps1`, `deploy.ps1`).** `/media/developer/aurora/logs/aurorad.log`
(two files of 256 KB at most) keeps the lines that matter across restarts: `network:`, `power:` (every power state change), the SSH keeper,
`SSH on <address>: answers / does not answer` (a banner check on the TV's own address once a minute, logged on a change), `front:`,
screensaver and PC player lines. `tools/wake-tv.ps1` sends Wake-on-LAN to the TV's Wi-Fi and wired addresses and waits for SSH;
`deploy.ps1` runs it when port 22 is closed.

Evidence: [docs/verification/2.5.4.md](verification/2.5.4.md).

## 2.5.2 changes

**Memory guard and watched.cx trips (`tv/aurorad.js` `openSiteTrip`, memory guard).** The cause of the 2.5.2 crash was the kernel's
out-of-memory panic (`vm.panic_on_oom=1`) with the LG browser on watched.cx at about 950 MB. Every watched.cx page Aurora opens (the TV
tab in Browser mode, "Play on watched.cx", "Watch on watched.cx") goes through `openSiteTrip()`: a browser left in the background is
closed first, the heavy background apps (PC player, Netflix, Amazon, Disney+, Apple TV, YouTube, AirPlay, and Watched 26 last, `HEAVY_BACKGROUND`) are closed for room, and the
memory is logged. The browser is closed 3 s after the viewer leaves it. The guard reads `/proc/meminfo` every 2 s. Short: heavy apps
not in front are closed. About to run out with the browser in front: the browser is closed and Aurora opens with the note "The web
browser was closed: the TV was about to run out of memory." No other app in front is closed. The last resort is not verified on the C4.

**Paused media screensaver (`tv/idle.js` `mediaPaused()`, `mediaActive()`; `tv/aurorad.js` `pausedScreensaver()`).** The general idle check
asks the TV's media pipelines too, and a paused player keeps its decoders, so playback looked active and the saver never started. Now,
when the media report says the app in front has paused media and nothing plays anywhere, the saver starts `pausedIdleSeconds` (default
15; 0 = off) after the last key press. The media report is read at most every 4 s while waiting; playback restarts the wait. HDMI inputs
stay excluded. Launcher Screensaver settings say "...and 15 seconds after a title is paused".

**Watch on watched.cx (`app/watched-player.js`).** The Playback settings menu ends with "Watch on watched.cx" ("Opens the TV's browser").
It pauses the player and opens the title's page through `openSiteTrip()`. Home comes back to the same player.

**Network and log lines (`tv/aurorad.js`).** Each change of the connection is logged as `network: ...` (Wi-Fi address and channel, wired,
internet). New lines: `watched.cx in the browser: <url> | MemAvailable <n> MB, swap free <n> MB`, `closed <app> (<why>)`,
`paused 15s in <app> -> screensaver`, and `memory low: ... MB swap free`.

Evidence and measurements: [docs/verification/2.5.2.md](verification/2.5.2.md).

## 2.5.1 changes

**Screensaver keeps the screen (`app/main.js` `showFireworks`).** The idle screensaver (`#fw`) covers the screen in place. It no
longer closes the TV submenu, the PC submenu, a playing title's overlay or settings first. A key ends it on the same screen. On the
C4 the setting is `fwSpeed: off` (black screen), which looked like a crash before.

**Quick Settings over any screen (`app/main.js` `ccBase`, `ccOnTop`, `syncCcStack`; `app/themes.css` `body.ccOver #layers`).** The
drawer opens over the screen in front. `body.ccOver` puts `#layers` under `#cc` (z-index 14). BACK or the Settings button closes only
the drawer, and focus returns to the screen. A panel opened from the drawer sits above it.

**Icons at cold start (`app/main.js` `iconWithRetry`).** A failed `/icon` is asked again after 3, 6, 12, 24 and 48 s. `refresh()` shows
no "Could not read installed apps" toast in the first 90 s.

**Screen-size wallpaper (`tv/wallpaper.py`, `tv/wallpapers.js`, `tv/aurorad.js`).** Each picture gets `<id>.screen.jpg` (1920x1080)
with its preview, and it is removed with the picture. The launcher's Home asks for `/wallpaper.jpg?size=screen&id=<id>` at 1.2 s; the
gallery keeps the 4K file, which `?full=1` also gives.

**Subtitles through the backend first (`app/watched-player.js`, `/watched/subtitle`).** Phoenix's subtitle links redirect a page's
request to a decoy video. The player reads a subtitle through aurorad first; aurorad keeps the resolved stream for 30 minutes so no
new Phoenix session opens. The page's own read is only a fallback, and it refuses redirects, non-text answers and files without cues.

**Home after a watched.cx trip (`app/main.js` `backFromSite`).** Home within 30 minutes of "Play on watched.cx" returns to the same TV
submenu and player, which asks Aurora's servers again. The no-source note says watched.cx may first ask to confirm a human, which
Aurora does not answer. The wait shows a seconds count from 4 s.

**PC Stop (`tv/aurorad.js` `watchPcStop`, `leavePcPlayer`).** After Stop (or BACK on a paused film) Aurora opens its PC submenu, the
one the film came from (`{ view: 'plex', resumePc: true }`), and closes the PC player 2.5 s later (it used 135 MB).

**Launcher reports and logs (`tv/aurorad.js`).** `POST /launcher-event` takes the launcher's start, ready, error and rejection
reports, with the memory available. `/tmp/aurorad.log` also gets `front: a -> b` for every change of the app in front and `memory low`
under 120 MB (at most every 10 minutes). `cmd media-active` is no longer logged.

Evidence and measurements: [docs/verification/2.5.1.md](verification/2.5.1.md).

## 2.5.0 changes

**Playback resolver (`tv/watched.js`, `tv/watched-hls.js`).** Watched's TV API offers only Kitsune (box) and Phoenix (API) for
anime; Kitsune's segments answer 502 and Phoenix lists only TMDB episodes, so some titles cannot play through the API. The
resolver:

- Box hosts: `brightside.rest` first (as the site does), the published host as fallback. Raf (margiela) regional boxes via
  `clubpenguin.quest/<eu|east|west>/g`. Mounts `tanuki` (`n`) and `prism` (`p`). `boxHost()` accepts `clubpenguin.quest`.
  `tv/watched-hls.js` applies the same host rule.
- Box servers are asked in parallel; API servers are asked one at a time in Watched's order (each Phoenix `/server` answer opens
  one of the household's few stream sessions).
- A box source whose segments fail is excluded and the box asked again (up to 3 times). A busy box (5xx or timeout) is asked once
  more. A refused ticket (401/403) does not fail the play.
- A provider whose segments fail is recorded as down for 10 minutes and left out, so plays do not wait on it.
- No server playable: HTTP 200 with `unavailable: true`, `limited` (Phoenix at its limit) and `site` (the episode in Watched's own
  player). Every play answer carries `site`. The player shows "Play on watched.cx" (`A.openSite`, https://watched.cx only).
- Aired-but-not-on-TMDB anime episodes are looked up only for animated shows (client `anime: true`, else genre/meta). Browsing
  does not call `/play` for other shows (the old listing did, for AniList data).
- `refresh` action: forgets every catalog, title, season copy, AniList count, missing-host and down-provider entry.

**TV submenu (`app/tv-submenu.js`, `app/watched-player.js`, `app/main.js`, `watched/standalone.js`).** Refresh reads everything again:
aurorad and the session forget their copies, every open page is read again (the one on screen first), then Home, Movies, Shows and
Anime in turn; the library is synced and new episodes are looked for. Hold OK (or the pointer; 550 ms, also in the standalone app)
on a title card adds or removes it from the Watchlist; saved titles wear a bookmark badge. Tests: `test/watched.test.js` (15).

**PC BACK (`tv/aurorad.js`, `pcFilmOpen`).** `returnFromPcTitle` used to turn a short BACK into STOP while the themed PC catalog was
up, which ended the film before the player's "Stop watching?" card. Now, while a film is open (media state playing, paused or
loading, or a player pipeline with decoders), BACK goes to the player. On the player's own screens BACK returns to Aurora's PC
catalog as before.

**Cold-start activity (`tv/aurorad.js`, `state.json` `bootActivity`).** A cold start reaches Aurora at about 62 s on the C4: webOS
shows its first app (HDMI 3) at 13 s and the activity manager comes up at 37.5 s. aurorad keeps a persisted activity-manager activity
(id 239 on the C4) that launches Aurora while boot-done is still false, so the activity manager starts it at about 38 s. It is
re-armed after every start and on every standby, is not created during a boot, and is removed when "Start on Aurora at power-on" is
off. Activities are cancelled by id; each `luna-send` is another creator. Measured on a real C4 restart in 2.5.1: Aurora in front at 41.9 s
(was 62.3 s); see docs/verification/2.5.1.md, section 7.

## 2.4.0 changes

**TV submenu rebuilt (`app/tv-submenu.js`).** New code on the same layout and API replaces 2.3.0's `app/watched.js`. A shell
holds the rail, the backdrop and a page stack (`browsePage` for Home, Movies, Shows and Anime; `titlePage`; `searchPage`;
`watchlistPage`). `slider()` moves a row's track sideways and a page's column down with a composited `translate3d`
transition (`.tvTrack`, `.tvColumn` in `streaming.css`), never `scrollTop`/`scrollLeft`. Cards keep their artwork in
`data-src` until `wake()` loads the rows near the focus. `catalog` keeps one copy per page, title and season for the
session (requests in flight are shared); a page seen before opens from its copy, and an older copy is read again behind
it. The launcher calls `Aurora.tvPrefetch()` after start, so the first opening is instant. The library
(`Aurora.tvLibrary`, stored format unchanged) and BACK (content → rail → Home → close; title page → previous page) work as in
2.3.0. **Player:** moved unchanged to `app/watched-player.js` (`Aurora.watchedPlay`); `build.sh` packages both files into
the launcher and the standalone Watched app.

**Liquid Glass, one material (`themes.css`, `streaming.css`).** Every Liquid Glass surface (Quick Settings, panels, dialogs,
settings cards, menus, notes, the input picker, the TV submenu theme) uses the dock's material: in the launcher the blurred
wallpaper (`--glass-img`) under a neutral tint, which `placeGlass()` lines up for each surface as it opens
(`GLASS_SURFACES`, the menu); over another app or HDMI a neutral graphite gradient. No live blur over video. The themed PC catalog follows the same
material (see "Plex and the PC header").
Since 2.4.1 the material applies with the Glass Home layout (`body[data-theme="glass"]`) as well as the Liquid Glass theme, so
an Aurora or Default palette with the Glass layout gets it too, and the TV submenu's "Match overall theme" follows the same rule
(`A.hooks.streamingTheme`; the standalone app receives `theme` with its appearance). Every surface colour in `style.css`,
`themes.css` and `streaming.css` is a neutral grey (no navy or blue cast); only state accents (an on switch, the Play button
of the Aurora streaming theme) keep a colour.

**Liquid Glass tint (`themes.css`, `features.js`).** Settings `glassTint` (none, blue, purple, pink,
red, orange, gold, green, teal) and `glassTintStrength` (light .12, medium .22, strong .34 alpha) set `body[data-glass-tint]`
and `body[data-glass-strength]`, which define `--glass-color`; every glass background starts with a
`linear-gradient(var(--glass-color), …)` layer (transparent for none), including the TV submenu's glass variables. aurorad
validates both. (The Glass TV settings remount with `tintRule()` was removed on 2026-12-22.) Panels over a full screen other than
settings (the TV submenu, a player) use the plain material, since the wallpaper is not behind them. `classic` restores the
glass as it was before the tints; `none` gives the dock the Quick Settings tint.

Full-height containers of the TV's own settings app (base rule `height: 100%`) are left as LG paints them; painting them as
glass made one large box (`derived()` in the removed `tv/tv-settings-glass.js`).

**Overlay glass (`main.js` `overlayGlass`, `tv/aurorad.js` `captureGlass`).** Quick Settings and the input picker opened over HDMI or
another app have no wallpaper behind them. aurorad captures the screen at 480×270 JPEG just before the overlay opens
(`/tmp/aurora-glass-shot.jpg`, served only for 8 s to the local pages as `/glass-shot.jpg`); the overlay blurs it into the
glass with `bakeGlass`. A black capture (a protected app) keeps the graphite glass.

**Home HDMI shortcuts style (`hdmiStyle`).** Dark (default) or Liquid Glass: `body[data-hdmi-style="glass"]` gives the
shortcuts the dock's material, and `placeGlass()` lines each one up with the wallpaper.

**Input button and HDMI dots (`main.js`).** The `inputs` launch parameter adds the picker on top of the current layers (a
second press removes only the picker); the overlay app keeps its own behaviour. `loadInputs()` runs at start, on every
`visibilitychange` to visible and every 2 s on Home.

**Second clock and temperature (`main.js`, `features.js`).** `clockZone`, `clockTemp` (Home time pill: `#tZone`, `#tTemp`) and
`ccClockZone`, `ccTemp` (Quick Settings clock: `#ccZone`, `#ccTemp`). `CLOCK_ZONES` lists 21 cities; `zoneTime` uses Intl and
falls back to a table with the EU, US, Israel, Sydney and Auckland summer-time rules. aurorad validates the zone names.

**Native TV settings, Bluetooth and menu brightness (2026-12-22).** Native TV settings
(`tv/tv-settings.js`, `scarlet/src/tv_settings.rs`) replace LG's settings screens in our own style; the visible and audible
settings are not verified yet. Bluetooth (`tv/bluetooth.js`, GET/POST `/bluetooth`) lists paired devices from the Quick Settings
shortcut; a press on a name connects or disconnects it, and sound moves to Bluetooth and back. Menu brightness is setting
`uiLight` (100 or 30 %). The remote's Guide button (362, `tvctl.sh ui-light`, `stepUiLight` in `tv/aurorad.js`) switches it; a launcher
in front does it itself. GREEN held did this in 2.7.0 and does nothing now (owner, 2026-12-23).

**Home button with Scarlet as Home (2026-12-23).** `launchHome` answers Scarlet's open question with `home`, or `scarletHomeDue` answers its next
one, so Home shows Home. A Scarlet that just started says `start=1` and keeps its greeting.

**The pointer in Scarlet (2026-12-23).** Never `SDL_ShowCursor(0)`: on webOS it takes the pointer's picture away for good, and each later
shake shows it for 60 ms only. The TV hides the pointer by itself on an arrow key. `hide_pointer()` in `scarlet/src/lib.rs` uses
`SDL_webOSCursorVisibility` for the screensaver and for GREEN in the player.

**A broken stream (Scarlet, 2026-12-23).** `recover()` in `scarlet/src/player.rs` asks for a new stream and goes on from the same place, with the same server, soundtrack and subtitles. It waits 5 s because aurorad and its relay need three to four after a restart, tries once a minute and never starts a paused film. The Caps key (`scarlet/src/search.rs`, `typing.rs`) exists only where a name is typed.

**Magic Remote and Blue Crimson (Scarlet, built 2026-12-22).** The Magic Remote keys are handled in Scarlet (`scarlet/src/magic.rs`).
The settings `layouts.<part>` and `themes.<part>` set each part's layout and theme on its own (the setting `crimson` is retired, 2026-12-23); Scarlet draws them (`scarlet/src/crimson.rs`, `crimson_pages.rs`). Liquid Glass tints for both launchers use
`scarlet/assets/tints.json` and `scarlet/src/tints.rs`.

**Motion.** Quick Settings on Home slides in over 150 ms and out over 100 ms unless delayed or motion is reduced.
The overlay uses native window visibility. Closed panels, dialogs, settings screens, recents,
shelves and the TV submenu fade and slide out (`leave()`, `.leaving`); a reopened element cancels its removal.

**Glass TV settings (removed 2026-12-22; the 2.4.x design, kept for history).** It was setting `glassTvSettings`, switched from a Quick
Settings button (`glassSettings`) or Launcher settings > Appearance. The launcher sets `body[data-settings-glass="on"]`, which
gives Aurora's settings screens, panels and dialogs the Liquid Glass material in any theme. aurorad applies or removes the
style on the TV's settings web apps when the setting changes and 20 s after a start: for each stylesheet the start page links,
it writes a copy with the glass rules appended to `/media/developer/aurora/tv-settings-glass/` and bind-mounts it over the
original; switching off unmounts. The app is closed only when it is not in front. The C4's `com.palm.app.settings` takes its
colours from `:root` semantic tokens, which the rules override; Enact Sandstone builds use `--sand-*` variables and component
names. The C4's panels are build-hashed classes painted with `color(from var(--semantic-color-background-overlay-default) …)`,
so `derived()` finds every rule in the TV's own stylesheet whose background uses the overlay or full-screen token and appends
those selectors with the glass gradient (`--aurora-glass`, `--aurora-glass-full`, `--aurora-glass-depth`); high-contrast
variants keep their colours. When a copy from an older Aurora is mounted, `apply()` unmounts it and mounts the current one.
The C4's Quick Settings app is Flutter and is not restyled.

**Power-on (`tv/aurorad.js`, `tv/home.js`).** `home.opensOnPower` decides at a start or wake: Aurora replaces an input, Live TV,
LG Home, an empty screen or the app left in front at power-off (`foregroundBeforeOff`); an app the power-on opened stays.
`startOnLauncher: false` (Launcher settings > System) restores the old rule. After opening, `powerGuard` relaunches Aurora (twice
at most, within 6 s) if an input takes the screen without a key press. The first try runs 200 ms after the power state
turns Active, with eight retries.

**Startup.** The PC catalog loads only for the previous PC appearance (decided after `DOMContentLoaded`). The TV header is enabled
once its scripts load (`loadAsset`, in an idle callback 1.6 s after start). `privacy-ui.js` loads on first use. `init.d/aurora`
runs the boot-time privacy pass with `nice -n 10`.

## 2.3.0 changes

**TV submenu (2.3.0's `app/watched.js`, replaced in 2.4.0 by `app/tv-submenu.js`; `app/streaming.css`, `watched/standalone.js`).** One shell holds the left rail, the spotlight
and a view stack. Rail items open Home, Search, Movies, Shows, Anime, Watchlist, Refresh and Back. Views push onto the stack, so
BACK pops one level: content → rail → Home → close. A title page remembers the page it came from and restores its focus.
Home rows are titled. Up and Down move between rows; Left at a row's start opens the rail. The spotlight follows the focused
poster (kicker, backdrop, title logo or name, facts, overview; cast and director on title pages). Search uses an on-screen a–z/0–9
keyboard, plus typed keys, and runs results as you type; an empty query shows "Popular right now". The standalone app
(`watched/standalone.js`) shows the same views.

**Library sync (`tv/watched-library.js`, aurorad `GET/POST /watched-library`).** The watchlist and resume positions are stored in
`/media/developer/aurora/watched-library.json`. Each app also keeps a local copy; when they differ, the newer copy wins.
Refresh reloads the current page past the backend's five-minute catalog cache, then re-syncs the library, and keeps focus on
Refresh.

**Backend actions (`tv/watched.js`).** Rails return `key` and `kind`, and title logos. New: a `title` action (genre, extent,
rating, credits, seasons with counts, similar titles), episode overview, still and runtime, and `refresh: true` on catalog
requests to bypass the cache for that request.

**Playback defaults (`app/watched.js`, TV submenu player only).** Fixed HLS renditions are ranked by height; Auto and unlabelled
sources are fallbacks, and the stall fallback still steps down. English audio is chosen when the stream has it. Subtitles start on:
English non-forced tracks first (up to three tried quietly), otherwise the first track, at 50% size. Player menu choices win for
that playback. The PC player keeps its own Small subtitle default.

**Input picker (`app/features.js`, `app/main.js`, `tv/aurorad.js`).** The picker's first read runs at once instead of after the
1.5 s poll. The overlay shows the last known list. The Input button (`tvctl.sh inputs`) makes aurorad start the EIM read early,
and that result is reused for 0.8 s.

**PC player launch parameters (`tv/aurorad.js` `launch()`, `app/main.js` `tryLaunch`).** Every PC player launch that names no
title sends `{aurora: {resume: true}, _t}`. The retail TV replays an app's previous launch parameters when it is relaunched with
none, which restarted films from an older `deeplink: Play rk=…` position. A title launch carries only the plex link.

**Native PC player controls (`native/pc-controls.patch`).** Applied by `native/prepare-pc-player.py` after `pc-audio.patch`.
On the ARM TV build, BACK during playback shows "Stop watching?" (Keep watching is focused; Stop, paused or loading leave at once).
GREEN (scancode 487 on the C4; its SDL2 maps the colour keys to 486–489) closes an open section, otherwise toggles the transport.
Build: `.github/workflows/pc-player.yml` installs sdl2 and sdl2_ttf with Homebrew (150 min timeout) and records a `controlsPatch`
hash; `native/package-release.cjs` checks it. The IPK is not yet installed on the TV.

**Emulator tooling.** webOS OSE 2.28.0 runs in VirtualBox 7.2.22 as VM `aurora-ose-2.28` (headless start with `VBoxManage startvm`).
SSH goes to host port 6622; WebAppMgr DevTools to host port 9998 once a developer app runs. `tools/cdp.js` drives a page
(eval, keys, screenshots) and runs inside the emulator. The real `tv/install.sh`
installs Aurora there. This image does not play HLS, so playback checks used local MP4 fixtures behind a mocked catalog.
Evidence: `docs/verification/2.3.0.md`.

## 2.2 checkpoint changes

PC playback/settings target `com.aurora.pcplayer`. `native/prepare-pc-player.py` transforms the complete pinned upstream source,
preserving the native screens and engines while assigning separate DB8 kinds, client/session identity and runtime roots.
`native/pc-audio.patch` adds a typed local profile bundle for language/subtitle defaults and uses the existing guarded persistence
door and preference command worker. Saves do not PUT Plex account preferences. Playback reads a present local bundle before
account defaults, including an explicit empty language. Build provenance records hashes of both integration inputs; release
packaging rejects an artifact built from different inputs. The final native build remains a separately tracked verification task.

The launcher renders cached Home content before preparing PC/TV catalogs. Those headers remain disabled during preparation.
The selected full-size wallpaper is atomically replaced at `startup-wallpaper/current.jpg`, with a fingerprint to reuse unchanged
content. The gallery retains its own originals and the existing 7 AM daily selection policy.

Picture presets have stable IDs, editable names, mode and optional backlight. Both the tile and list use the same preset selector.
Mode is applied before its saved backlight; an unavailable mode aborts the request. Open picture/input panels refresh their data,
and input polling stops when hidden or covered by another layer.

SSH recovery checks an actual SSH banner and only restarts a uniquely identified Homebrew listener parent after repeated failures.
Idle browsing needs two valid empty media snapshots; active or unknown playback blocks the saver and refreshes idle timing.

The private updater checks a fixed repository, authenticated API assets, version, checksum and archive paths, then starts the shared
installer from a detached worker. API credentials are stripped on asset-CDN redirects. The TV-only credential is currently absent
by user choice, so authenticated self-update is deferred. Normal GitHub upload and SSH deployment do not depend on that credential.

```
 Magic Remote ──► lginput2 (LG) ──► lginputhook (injected .so) ──► exec tvctl.sh <cmd> ──► HTTP 127.0.0.1:7777/cmd/<cmd>
                                   (keybinds.json)                                              │
                                                                                                ▼
 Aurora launcher (web app) ◄──── HTTP API ────► aurorad.js (Node, root) ──► luna-send ──► webOS services
   app/index.html, main.js                         │  /apps /icon /dock /launch             settingsservice (picture)
   - clock, weather (Open-Meteo)                   │  /wallpaper(s) /picture /status         tvpower (screen off, state)
   - dock, views, control center                   │  /cmd/*                                 applicationManager (apps)
   - fireworks screensaver (fireworks.js)          │                                         media (is video playing?)
                                                   ├─ idle watcher ─► opens fireworks in Aurora or its overlay
                                                   ├─ one-shot picture off using tvpower
                                                   └─ Bing wallpaper cache (/media/developer/aurora/wallpaper)

 Boot: Homebrew Channel runs /var/lib/webosbrew/init.d/*
   aurora     → start aurorad under a supervisor, reapply privacy settings in the background,
                then make sure the remote button hook is loaded (see below)
   inputhook  → (created by lginputhook) inject the hook into lginput2 / micomservice
```

**Remote button hook check.** lginputhook's `init.d/inputhook` deletes itself when its first `start` call returns an error,
which can happen while the bus is still starting. Without the hook, Home has no route to Aurora, because LG Home is blocked.
On `--boot`, `init.d/aurora` runs `ensure_inputhook` in the background. While `lginput2` lacks `libinputhookpp` in its
memory maps, it calls `org.webosbrew.inputhook.service/start` every 5 s, for up to 2 minutes. The service injects when it loads,
and its `/tmp/inputhook` marker prevents a second injection. The check then waits for the Homebrew startup run to clear
`webosbrew_failsafe`, so lginputhook's own script has finished. If that script is gone, it calls `autostart` to recreate it.
Results go to `/tmp/aurorad.log` as `[aurora boot]` lines. `install.sh` runs the same check through `init.d/aurora --inputhook`
with four tries. Exit codes: 0 loaded, 1 not loaded, 2 lginputhook not installed. Tests: `test/boot-inputhook.test.js`.

## Components

The deployed installation has `/media/developer/aurora/home-independent`. SAM blocks the original
`com.webos.app.home` and persists that block in its system app list. Aurora runs under `com.aurora.launcher`.
The Home button binding uses the same ID even while aurorad is starting. The previous bind-mounted Home files
are retained in `home-app/` for rollback, and LG's files remain in read-only firmware.

Aurora blocks `com.webos.app.livetv` through SAM while another foreground is confirmed. The
`live-tv-blocked-by-aurora` marker tracks an Aurora-owned block for release when `blockLiveTv` is disabled.
Aurora also filters the blocked app out of its launcher and rejects direct launch requests.

The supervisor restores missing or empty backend modules from the copy in `/var/lib/webosbrew/aurora-backend` and
retries when the Node process exits. The Home fallback can restart the supervisor. Explicit Home requests share an
in-flight launch. Aurora requests SAM's `keepAlive` flag for the launcher. A running Home page handles the relaunch
in place and keeps its existing view when it is already on an unobstructed Home screen.

LG's startup setting stays on Recent Input. The boot hook opens Aurora once when the TV becomes active and Home can be shown
without interrupting the current app or input. aurorad uses the same foreground check after standby. The installation invokes the hook with `--deploy`
so it can update the running system in the background. The original LG startup values are saved in
`/media/developer/aurora/lg-startup-before-aurora.json`. The `home.js` recovery commands are `unblock-stock` and
`restore-startup`.

The backend publishes the cached UHD JPEG locally. Identical cached assets are reused on daemon startup. `tv/wallpaper.py` derives a 384×216 preview for the startup stylesheet
and a 1920×1080 PNG for the webOS splash. The page gives the preview time to paint before loading the UHD JPEG into the
active wallpaper layer. The same image supplies the glass texture.

### `tv/wallpapers.js` — gallery and rotation
The gallery reads regional Bing daily feeds. It uses a bounded monthly archive lookup to fill a smaller collection and requests
original Bing image URLs. JPEG dimensions are checked before an import and again on download. The scene identifier deduplicates
translated copies of a photo and retains distinct regional releases. Existing daily selections and cached files migrate by date ID.

`wallpaper/library.json` stores entries, favorites, removals, the last applied daily slot and the next rotation deadline.
At 07:00 TV time a small request checks the configured Bing market independently of gallery imports. If that feed is late, Aurora
tries editions from the UK, Germany and Japan for the same date. Power wake and periodic checks catch up after sleep, clock changes
or delayed feeds. The scheduler applies each day's image once and restarts any active rotation
interval. The active picture and its cached file are in
`meta.json`. The daemon serializes library edits, selection and rotation. It saves the catalog before evicting old files, preserving
favorites and the current wallpaper. Current image URLs contain the library ID. A visible launcher polls local metadata to update
the background after a timer fires.

### `tv/aurorad.js` — backend daemon (runs as root)
No npm dependencies. Talks to webOS with `luna-send` subprocesses.

| Endpoint | Purpose |
|---|---|
| `GET /apps` | visible installed apps `{id,title,icon,color,system,removable}`; icon is `/icon?p=<abs path>` |
| `POST /apps/uninstall` | requires the installed launcher's local capability, verifies removability and asks webOS to uninstall the selected app |
| `GET /cmd/soundbar` | sends the native Universal Control Power command for a configured optical soundbar |
| `GET /icon?p=` | serves an app icon (only under `/usr/palm`, `/media/cryptofs`, `/media/developer`, …) |
| `GET/POST /dock` | dock order (`/media/developer/aurora/dock.json`) |
| `POST /launch {id, params}` | launch an app |
| `GET /wallpaper`, `GET /wallpaper.jpg?id=...` | current wallpaper metadata and the cached JPEG by ID; `&size=screen` gives the 1920x1080 copy (`<id>.screen.jpg`, the launcher's Home), `&full=1` the 4K file |
| `POST /launcher-event` | the launcher's start, ready, error and rejection reports, with the memory available (logged to `/tmp/aurorad.log`, 2.5.1) |
| `GET /wallpapers` | categorized library, favorites, rotation settings and refresh status |
| `POST /wallpapers` | refresh the catalog, favorite or remove a specific image, or save rotation preferences |
| `POST /wallpaper` | select an ID, cycle by direction, or pick a random wallpaper |
| `GET/POST /picture` | `{backlight, pictureMode}`; GET also returns `presetId` and `allModes` (2.5.4) |
| `POST /remote {code, action}` | one remote button's binding: the TV's own, nothing, or an Aurora action (2.5.4; see the 2.5.4 changes) |
| `GET /status` | network status and sleep timer for the control center |
| `GET /sleep`, `POST /sleep {minutes}` | shutdown timer (max 1440 minutes, `0` cancels) |
| `POST /sleep {powerOff: true}` | immediate TV shutdown |
| `GET /pixel-cleaning` | last recorded activation and completion |
| `POST /pixel-cleaning {start: true, localKey}` | start LG Pixel Cleaning after confirmation |
| `GET /connection-features`, `POST /connection-features {id, enabled}` | available Quick Settings features and their saved preferences |
| `GET /inputs`, `POST /inputs {id, kind?, hidden?}` | EIM HDMI status, shortcut icons and picker visibility (`inputs.json`) |
| `GET/POST /settings` | validated launcher preferences including explicit overall/picker themes, category order, and hidden app tiles (`settings.json`) |
| `GET /recent`, `POST /recent/close-all` | read the history or close running user apps, leave an active HDMI, and clear the history |
| `GET /volume`, `POST /volume {volume}` | TV volume |
| `GET /wifi` | nearby network names (view only) |
| `GET /wifi/state`, `POST /wifi/power {on, localKey}` | Wi-Fi radio on or off (2.6.4, Quick Settings → Wi-Fi switch). On: the TV rejoins its saved network; after 15 s Aurora asks it to join the one it was on (`state.json` `wifiJoined`). `switching` while a switch runs |
| `GET /media/{status,search,trending,discover,providers,title}` | TMDB proxy (`tv/media.js`); the key is read from `tmdb.key` and never sent to the app |
| `GET /privacy` | blocker mode and counts, ACR / Live Plus state, consent flags, Limit ad tracking, LG ad and upload settings, background services |
| `POST /privacy {action,...}` | `adblock {mode}`, `acr {on}`, `consent {key,on}`, `limitAdTracking {on}`, `resetAdId`, `lgSetting {id,on}`, `service {id,on}`, `lockdown` |
| `GET /config` | weather location (the launcher's choice in `settings.json` wins over `config.json`), idle seconds |
| `GET /cmd/<name>` | `bright-up`, `bright-down`, `bright-zero`, `screen-off`, `eco` (Eco ↔ Cinema), `game` (Game Optimizer on/off), `screensaver`, `screensaver-start`, `launcher` (Home tab), `recents`, `wallpaper-next`, `control-center` (overlay app over other apps), `back` (alive check for tvctl.sh), `activity` (the launcher reports key presses) |
| `GET /plex/img?src=&w=&h=` | a poster, fetched once (server transcoder or TMDB) and kept in `plex-cache/` |
| `POST /plex/refresh` | the Plex server scans all libraries ("Sync PC") |
| `POST /recent/close {id}` | the × in Recently opened: stops the app and takes it off the list |
| `POST /reboot` | restart the TV (tvpower reboot, else `/usr/sbin/reboot`) |

`/settings` keys: theme, intro, notifications, dnd, profiles, activeProfile, profilesOff, fwSpeed, ccOrder, ccShown, ccApps, weather,
idleSeconds, plexLibs, pausedIdleSeconds, pictureShowAll, pictureHidden (2.5.4). Picture modes are handled by base name (`eco`, `cinema`, `standard`, `game`...) and turned into the name for the
picture on screen (`hdrEco`, `dolbyHdrCinema`...); `GET /picture` returns `{backlight, pictureMode (base), raw, range, modes}`.
The frontend serializes mode writes. Advanced picture settings opens `com.palm.app.settings` with `{target:"AddOptions"}`,
verified against the C4's installed settings router.

Every launch of Aurora (`com.aurora.launcher`, `com.webos.app.home`, `com.aurora.cc`) carries `_t` (the time): the launcher acts on a
launch once and ignores old ones, because webOS hands an app its previous launch parameters again on a relaunch without any.

Idle detection considers launcher activity, direct input events, lginputhook activity, foreground changes and power changes.
The launcher also reports active embedded media. The daemon polls the actual foreground when subscription updates are quiet.
Automatic start requires active power, successful media and pipeline checks, and an unchanged foreground and activity revision
throughout the checks. HDMI variants, Live TV, other live inputs and `idleIgnoreApps` are excluded. Apps outside Home
need explicit foreground playback state. A paused stream can keep its allocated resources. An overlay that fails to
report its session token within five seconds is closed, and automatic retry waits for activity or a foreground change.
The daemon also handles physical key presses so a stalled renderer can release the foreground.

Screen off calls the TV's picture-only method once. Home restores the picture when the power service reports Screen Off.
`tv/ssh.js` checks for a listening port while the TV is active, in Screen Off, or showing its saver. If Homebrew SSH is
enabled and port 22 is missing, Aurora starts the installed Dropbear with the existing host key. The check leaves an
existing listener alone.

Requests whose `Origin` is an ordinary website are refused (the daemon runs as root). This is not full authentication: pages with
a `null` origin and simple requests that send no origin headers still get through.

State files in `/media/developer/aurora/`: `config.json`, `dock.json`, `inputs.json`, `settings.json`, `tmdb.key`, `state.json` (recent apps, last non-Game picture mode, `lgScreensaverWas`), `wallpaper/` (`<date>.uhd.jpg`, `uhd.json`), `plex.json` (token, 0600), `plex-posters.json`, `plex-cache/`, `home-app/`.
The installer provisions a TV-local capability for app uninstall and embedded Plex playback. The backend copy is stored in
`app-local-key`. The installed launcher and its staged Home copy load the matching generated `app-local.js`.

### `tv/privacy.js`, `tv/services.js` — privacy (ported from Glasshouse, MIT)
Factory modules (`require('./privacy')({ luna, log, services, ...})`) with every outside dependency injectable (`fs`, `run`, `luna`,
paths), which is how `test/privacy.test.js` runs them against an in-memory filesystem and a fake settings service. Both also work as
commands: `node privacy.js boot|table|block|status|adblock|lockdown`, `node services.js list|apply|recommended|on|off`.
`aurorad` starts them inside a `try`, so a failure there never stops the launcher backend. Details and the not-ported parts:
[PRIVACY.md](PRIVACY.md). State files in `/media/developer/aurora/`: `adblock.mode`, `hosts-custom.txt`, `country`, `privacy-holds.json`,
`services-disabled.json`; the table itself is `/tmp/aurora-hosts`, bind-mounted over `/etc/hosts`.
The launcher side is `app/privacy-ui.js` (the "Privacy & ads" screen under Aurora settings).

### `tv/home.js` — Aurora in LG Home's place
Stages a copy of the installed Aurora app as `com.webos.app.home` in `/media/developer/aurora/home-app`, bind-mounts it over
`/usr/palm/applications/com.webos.app.home`, makes sam reread it (block + release), then stops LG's Flutter Home. aurorad calls
`take()` early in startup when `homeTakeover` is on and `release()` when it is off. The mount lives in memory.

### Plex and the PC header

The PC header, Quick Settings PC shortcut and `{view: "plex"}` action open `com.beb.plxnative` by default. The
optional previous PC appearance loads `pc-catalog.js` and its stylesheet on demand. It uses Aurora's saved theme
and linked Plex account to browse libraries. The saved PC theme sets only the layout (columns, Home Theater's library rail);
colours and material follow the launcher theme. In the Glass layout the rail is the dock's glass, lined up with the wallpaper
by `placeGlass()` through the `.viewGlass` class (offsets are measured inside the view, so it stays aligned while the view
slides in); library buttons are clear leaves and the selected one a brighter leaf. `pc-appearance.css` no longer has its own
palette. `/plex/native` hands a server-scoped title to the native app for playback.
The 0.10.1 repack changes only the webOS splash and spinner settings in the native manifest.

The themed catalog asks the daemon to scope Back to the title it launches in PlxNative. The first short Back from
that native foreground sends Stop and returns to the existing PC view. The handoff ends when another app takes
the foreground. The native release's published launch links take a Plex title and action, so the Settings item
provides access to the native app with directions to its gear.

The `tv/plex.js` service still provides Sync PC and compatibility endpoints.
The backend handles PIN sign-in through `plex.tv/api/v2/pins` and server discovery through `clients.plex.tv/api/v2/resources`.
It prefers the home network, then internet access and Plex Relay. Concurrent requests share discovery. A failed connection probes
saved alternatives for the same server, and an authentication rejection refreshes the server token. `tv/plex-route.js` refreshes any
explicit PC host route after an interface change, and since 2026-12-23 takes the static route away while the Plex computer answers directly. The library backend includes sections (sorted Torrents, TV torrent, Movies Torrent, TV Shows,
Movies), items, On Deck, episodes, play info (direct URL when container/codecs suit the TV and not on the relay, else HLS; 720p / 2 Mbit/s
over the relay), timeline/scrobble, library scan. Posters: episodes use the show poster; files from libraries without an agent
(`tv.plex.agents.none`) are parsed by name and matched to the user's own libraries, then to `discover.provider.plex.tv` search (cached in
`plex-posters.json`). The compatibility playback endpoints return authorized Plex URLs for older launchers.
`GET /plex/native?key=<ratingKey>` provides a scoped title link for clients that already know which item to open.

### Global keys (aurorad watches `/tmp/lginput-hook-lginput2.log`: inotify + every 100 ms)
Every press is activity for the idle screensaver. **BACK (412) is taken over**: lginputhook keeps it (`tvctl.sh back`); on release before
450 ms aurorad sends one BACK with `luna://com.webos.service.networkinput/sendSpecialKey {"key":"BACK"}` (network-input-service's own
input device: webOS reads it, the hook never sees it); held 450 ms it opens Recently opened and the app gets no BACK. webOS therefore
never sees a held BACK, so its built-in long-BACK action (in `surface-manager`, no setting) cannot fire. If aurorad does not answer within
1 s, `tvctl.sh` sends the BACK itself. Blue (401) held 600 ms toggles Game Optimizer (no binding: the short press passes). Hook-mapped
buttons reach Aurora only as `/cmd/*` calls, so `/cmd/*` closes the fireworks first (the screensaver commands, `launcher`,
`recents` and `back` handle dismissal themselves). The input watcher counts the bound screensaver key as activity and lets its
command toggle the overlay. `/screensaver` records which Aurora window opened or closed the fireworks.
Aurora ignores keydown 1536/1537 (the Magic
Remote pointer appearing / hiding), which used to close the fireworks after ~5 s.

The input scan (`inputNodes` / `scanInputs` in `tv/aurorad.js`) lists devices from `/sys/class/input` (0.8 ms, no processes). The earlier version opened 19 empty `/dev/input` nodes every 10 s (273 ms and 77 processes per scan on the C4). Deployed on the C4 on 2026-12-22; the late frame every 10 s is gone.

**Native panels over HDMI and other apps (2026-12-22).** Quick Settings, the input picker and Recently opened run as the `scarlet` binary under the name `scarlet-panel` (`/media/developer/aurora/panel`, started by `startPanel` in `tv/aurorad.js` as its own child, not a webOS app). It waits with no window and opens on a button press; the web overlay `com.aurora.cc` is the fallback and still draws the fireworks. The setting `nativePanels` is retired (2026-12-23): they are on while Scarlet is Home, and while Aurora is Home its own overlay opens. Details and measurements: [native panels](scarlet-panel.md).

**YouTube and the screensaver.** A preview is never interrupted. The screensaver starts only after the preview ends: `loadedConfirmation` in `tv/idle.js` and `pausedScreensaver` in `tv/aurorad.js`. A preview stuck at "loaded" for 8 s counts as not playing after a full idle time.

The red button and the round Soundbar shortcut use the same `/cmd/soundbar` handler. It checks LG's Universal Control device list
and sends `IR_KEY_POWER` through its configured optical audio profile. The service acknowledges the command and the soundbar
handles the toggle. The TV leaves its current sound output selected.

### Control center overlay (`com.aurora.cc`)
`build.sh` packages `app/` a second time with `defaultWindowType: "overlay"` and `transparent: true` (like LG's own overlays).
`main.js` detects it (`OVERLAY`, from `PalmSystem.identifier`, or `?overlay` in a browser). It draws the drawer, its pop-ups, recents
and the fireworks canvas. The page is see-through, closing the drawer ends the app, launching something ends it, and other full-screen
views are handed to the launcher
(`launch {view}` / `{open}`). aurorad's `control-center` command opens it over any app other than Aurora and falls back to the
launcher's own control center if the overlay does not open. aurorad tracks the overlay as the visible window and keeps the underlying
app for Back, Recents and returning to the previous view.

The overlay starts at generated `overlay.html`, which loads `fireworks.js`, `main.js` and `features.js`. It skips launcher startup work
and paints the drawer immediately. Recently opened launches this same transparent app over HDMI and other apps with the current
app and recent IDs in its launch parameters. It resolves app and HDMI labels after drawing, so it can open before those calls
complete. BACK closes the overlay and a successful selection switches directly to the chosen app. Within the launcher, Quick
Settings scrolls the drawer itself when remote focus moves beyond its visible rows.

The sleep timer first calls LG's `com.webos.service.tvpower/power2/shutDown` with `offTimer`. The immediate action
uses `remoteKey`. Aurora can also call the older retail or webOS OSE shutdown methods. The timer lives in memory and
is reset when aurorad restarts. [webOS OSE shutdown API](https://www.webosose.org/docs/reference/ls2-api/com-webos-service-power2/#shutdown)

`tv/pixel-cleaning.js` calls LG's `setPixelRefresherMode` with the same `start_now` option as the C4 Settings screen.
Aurora records accepted manual starts and relevant power events. Completion timestamps can also come from the TV's
completed-cycle counters. The large tile shows an unknown activation time when the TV has no historical start timestamp.
The launcher and Quick Settings overlay receive the local capability during installation.

`tv/connectivity.js` stores shortcut choices in `connectivity.json` and applies them to recognized systemd service and socket
units. Masks in `/run/systemd/system.control` take precedence over firmware units and clear on reboot. The registry records
which masks Aurora owns and which services were active. When a systemd command fails, Aurora reads the resulting unit states
before reporting the change. The Optional webOS services
toggle only manages units in the existing background service catalog. Individual privacy masks remain in effect when the
optional services are allowed again.

### `tv/tvctl.sh`
Called by lginputhook. Hits `/cmd/<name>`; if aurorad is down, falls back to calling luna directly for the simple commands.

### `app/` — launcher web app (`com.aurora.launcher`)
Helper apps (`HELPER_APPS` in `app/main.js`: `com.aurora.pcplayer`, `org.webosbrew.inputhook`, `cx.watched.webos` (Watched 26, 2.5.5)) are kept in `S.apps` and `S.known` (the app cache) but left out of `S.all`, so they have no tile in Apps, the Quick Settings app picker or the app list, and never appear in Hidden apps. Recent apps and messages still show their names and icons. `tv/aurorad.js` `NOT_RECENT` drops `org.webosbrew.inputhook` from the saved recent list at start (2.5.5). Nothing is uninstalled.

Plain HTML/CSS/JS at 1920×1080 with Home, Apps and Wallpapers views, a control center and spatial focus navigation (every focusable element has
class `f`; the dock moves by index, with spatial navigation elsewhere). Liquid Glass uses
translucent gradients on surfaces and limits extra blur to compact panels, menus and dialogs. If aurorad isn't reachable it falls back to calling luna through `PalmServiceBridge`
(works on non-rooted TVs, minus the root-only features). The backend passes `{fireworks:true, fwSpeed:"off"}` for the zero-firework
mode. The canvas stays black without scheduling animation frames. Dismissing the screensaver closes its overlay and leaves the
original app running underneath. `{controlCenter:true}` opens Quick Settings.
Its date comes from the TV clock, and its temperature comes from the same Open-Meteo location used by Aurora's weather notifications.
Settings categories and their order are saved independently of the selected overall theme. The three Home HDMI slots are
independent of picker visibility. Apps hidden by the launcher remain available to the Home dock and installed-app selectors.
Default stores a TV-local appearance snapshot in `mylook-theme.json` and an independent UHD wallpaper in `wallpaper/mylook.uhd.jpg`.
Choosing Default restores the snapshot through `POST /settings`. Holding OK on Default selects a new base style through the same
endpoint. The snapshot's Home layout, shortcut preferences and wallpaper are retained when changing the base style.

Choose **Launcher settings → TV & streaming → TV tab** for ReWatched or **Launcher settings → TV & streaming → Anime tab** for ReAnime. Each tab defaults to **Integrated** unless a choice was already saved. Select the corresponding **app** to use its separate library. TV also offers Browser and Live TV. The C4 blocks LG Live TV. Both tabs can be hidden under Home → Header tabs.
PlxNative, Live TV, Browser), the TV submenu and its player, the captions and streaming files (`app/streaming.css`,
`app/streaming-motion.js`, `app/captions.js`), the standalone Watched app (`com.aurora.watched`, `com.aurora.watched.service`), the
Watched backend (`tv/watched.js`, `tv/watched-hls.js`, `tv/watched-media.js`) and the `/watched/*`, `/watched-media/*` and
`/watched-library` routes. The TV's `watched-library.json` is kept from the removed TV submenu.

The Quick Settings overlay handles Launcher Settings directly. Header tabs, input visibility, large shortcut visibility and
per-tile widths use the shared settings data. Tile reordering follows the actual grid rows. The round shortcuts retain their
elements when their visibility and app icons are unchanged. The Wallpaper tile has an adjustment mode with Left and Right assigned to cycling.
The second OK opens the gallery even with the Wallpapers header tab hidden. The small Wallpaper control selects a
random entry. A long press on an overall theme option shows a confirmation before resetting the appearance preferences.

The Game Optimizer shortcut and Dashboard read LG's `other/gameMode` for the current `gameInput` through `/picture`. `/cmd/game`
toggles the native setting for that input, keeps the other entries in LG's settings map, and switches the picture preset.
Aurora remembers the prior picture preset per input. `/cmd/dashboard` checks the setting again and sends the native Settings key
to open LG's Game Dashboard. When Game Optimizer is off or the key cannot be sent, it opens LG's Game Optimizer panel.

On a TV with a configured `plex-lan-route` file, Aurora's startup hook adds a route for the configured Plex IPv4 host through the
configured LAN gateway when that gateway is the active default. Direct connectivity lets either player reach the source stream.

| File | Contents |
|---|---|
| `main.js` | home, apps, wallpapers, HDMI row, control center, focus, keys, the layer stack; exports `window.Aurora` |
| `features.js` | themes, greeting, notifications, panels, sleep picker, profiles, recent apps, settings |
| `privacy-ui.js` | the Privacy & ads screen (loaded on first use) |
| `media.js` | search, content shelf, Cinema Mode |
| `style.css`, `themes.css` | base styles; pop-up screens and the Glass theme |

Pop-up screens are "layers" (`Aurora.pushLayer`): focus stays inside the top one and BACK closes it. A focusable element may carry
`el.run` (OK) and `el.hold` (hold OK). The TV's browser is older than desktop Chrome, so check newer CSS before using it.

### `tv/keybinds.json` — lginputhook bindings
Format: `{"<uinput_code>": {"action": "exec", "command": "..."} | {"action":"launch","id":"..."} | {"action":"replace","keycode":N} | {"action":"ignore"}}`.
lginputhook watches the file and reloads it on change.
The Magic Remote's Input button (241) calls `tvctl.sh inputs` to show the HDMI picker in Aurora or in the transparent
`com.aurora.cc` overlay. Both this action and the Quick Settings shortcut use the same picker. EIM provides cable detection,
video signal, CEC power and port activation. The picker retains an active, connected port with blank video, which can occur
when a Windows PC blanks its display. The fixed Home shortcuts use the same status for their indicators.

## Deploy flow
`deploy.ps1` → tar `tv/` + `dist/` → `ssh root@tv sh install.sh` (stdin) → `install.sh`:
syntax-check every module → copy files → optionally install keybinds (`-RemoteButtons` or targeted switches such as `-InputButton`) → install every IPK in `dist/` via `appInstallService/dev/install` →
restart the supervisor → health-check `/config` → wait for the Home copy to be restaged → refresh background Aurora pages.
With an input, the PC player or no confirmed foreground in front, the installer stops before it changes anything. With Aurora itself on screen, it replaces Aurora's pages and reopens Aurora at the end (`REOPEN_AURORA`, 2.5.5).
It skips the optional native IPK when the installed version already carries the launch flags.
The installer watches each install subscription until its terminal status, then closes the subscriber and fails the deploy on errors.
Release syntax checks and `test/*.test.js` run on the TV's Node. Since 2026-12-23 the installer goes on past a package that cannot be installed and says so at the end.
