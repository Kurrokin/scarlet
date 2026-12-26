# Scarlet 0.11.0 for webOS

## Scarlet 0.11.0, service 3.6.0 (2026-12-26)

- **HDMI tabs in Quick Settings.** One tab for each connected input, above the tiles. Launcher settings: how thick they are (slim to a full icon), dynamic tabs that grow and shrink, coloured logos, the status dot, and whether OK opens the input's menu or switches to it.
- **The menu of an HDMI input.** A press on a tab puts that input's picture, sound, network, gaming, tone, motion, calibration and TV settings in place of the tiles. The TV settings button opens the same menu. Three layouts: Original, Hybrid and Scarlet. The layouts follow [webos-quick-menu](https://github.com/Luciano-Gert/webos-quick-menu) (MIT).
- **What is on the screen**, at the bottom of Quick Settings: resolution, frames a second, SDR, HDR or Dolby Vision, VRR, low latency, game mode and the sound format.
- **Back arrow** at the top left of what Quick Settings opens: on, off, or only in the menus of the inputs. BACK does the same.
- **Size of Quick Settings** in five steps, and a large tile.
- **Logos in colour** for PlayStation, Xbox, Switch, Switch 2, Windows, Apple TV, PC, streamer, and a screen with keyboard and mouse; small white ones on the buttons. The device is recognised by itself, and every input can have another logo.
- **Input picker** in three sizes, with logos, the status dot, inputs that are off, and an order of its own.
- **Black**, a new theme, and **square corners** for every part.
- **Wi-Fi:** networks are joined and forgotten in Scarlet's own panel, hidden ones too. A fixed address and other name servers are under Network; an address that cuts the TV off is taken back by itself.
- **Launcher settings** in a new order; each setting says what it does and what it works with, and is grey where it has no effect now.
- **Both styles of the TV settings show and save the same values.** A change goes only to the input and picture mode it was made for; if the picture changed meanwhile, nothing is written.
- **Fixed:** the brightness in Quick Settings could belong to the input that was open before.

## Scarlet 0.10.0, service 3.5.2 (2026-12-26)

- **Record a bug.** Hold the wheel button (OK) for 4.5 seconds, or press "Record a bug" in Quick Settings. The TV keeps a picture of the screen, what the page in front knew of itself, the last buttons and the end of the log. At most 30 are kept, on the TV only. `tools/get-bugs.ps1` brings them to the PC.
- **Left and right in a video** with the playback bar hidden show the bar and move the video 10 seconds; the time bar stays lit until the bar goes.
- **Restart Scarlet**: in Quick Settings, a row under Power, and the ••• button held 2 seconds.
- **Coloured buttons control the video** while one is open, whatever they are mapped to. Your own shortcuts work everywhere else; a switch turns this off.
- **Remote buttons** explain presses and held presses (1, 1.5 or 2 seconds), that a button can have two shortcuts, and where that is not possible. "VIVO go" is now "Movies", and "Apps" (1038) is "Prime Video".
- **Light only under the pointer** (Launcher settings > System > Remote & pointer, and Quick Settings).
- **Settings** say what each one does and what it works with; one that cannot be used now is grey.
- **Switching off** AirPlay, Chromecast or an LG service no longer ends a web app, such as YouTube, that waits in the background.
- **PC player** (its own build): a profile picker or sign-in is not covered and closed; Next knows the following episodes after a resume; language choices are kept when plex.tv does not answer.
- The fallback service has the Anime rows by genre or studio and the coloured buttons in its players.

## Service 3.4.1 (2026-12-25 evening; Scarlet app 0.9.1)

- **YouTube no longer closes by itself** in the middle of a video. A background check had restarted the TV's web engine after each standby; it now reloads only when a service mask is new.

## Scarlet 0.9.1, service 3.4.0 (2026-12-25)

- **HDMI buttons on Home** are lit only while the pointer is over them; arrows or OK bring the light back.
- **OK on Home** is no longer lost when the remote trembles: a click while the pointer rests acts on what is lit.
- **First installation** starts with the owner's launcher settings and dock (no weather place, profile, input names or private apps). An update keeps what is there.

## Scarlet 0.9.0, service 3.4.0 (2026-12-25)

- **Inputs on Home** sit in line with the header. The series' poster is the large picture of a PC title page, with its numbers under the title.
- **The glass under the settings** has its own texture, also over a title page; it is refreshed at most once in six hours and is never black.
- **Sleep timer** sits under the pointer, and the wheel works in pickers and questions.
- **TV player:** after a failed skip the video goes back to where it was.

## Scarlet 0.8.0, service 3.3.0 (2026-12-25)

- **HDMI buttons on Home** are small, dynamic or always open (Launcher settings > HDMI > Dynamic HDMI buttons). Stillwater and Icon inputs stay closed unless highlighted.
- **Glass over HDMI and apps** is one switch in the Glass tab. It is the same glass as on Home, also behind Launcher and TV settings, darker over bright pictures.
- **Home glass launcher settings page** (Glass tab): everywhere, everywhere except HDMI, HDMI and Home, or Home only.
- **Pointer navigation** in Launcher and TV settings: Pressed (default; a press opens an option) or Free (System).
- **TV and Anime:** the pointer moves the page more gently between titles. A held season button, or a press on the season above the episodes, opens the list of seasons; Anime lists its related titles.
- **YouTube thumbnails** are for its home page only, or by a switch for all of YouTube with fuller rows (channels, Subscriptions, search).
- **Coloured buttons** on the remote: Red shows and hides the pointer and the playback bar; Green shows and hides the subtitles (held: subtitle size); Yellow shows and hides the list of subtitles (very long press: soundtrack); Blue shows the playback settings (held: highest quality). They also work in Netflix, Prime Video, Apple TV and Disney+ (not yet tried while something plays).
- **Update Scarlet** in Launcher settings > System fetches the newest release from GitHub.
- **Messages** is a page of its own.
- **HDR inputs** come out dark in the TV's screenshot, and get their light back.

## Scarlet 0.7.0, service 3.2.0 (2026-12-24)

- HDMI dot or whole button; Anime rows by genre or studio; hidden anime; header arrow off; coloured buttons with long presses; PC title pages; YouTube in ten sizes; YouTube installed on a first install; settings pages of PC, TV and Anime with their own layouts; the TV player's wheel as in Anime, also on the streaming site's page; Server 1 and Server 2 names swapped.

## Scarlet 0.6.0, service 3.1.0 (2026-12-24, final)

- **Large title** on TV and Anime turns by itself every 3 s ("Next large title after", 1 to 5 s); "Large title" can show Featured or Last watched.
- **Plex app opens only to play.** A series shows its episodes in Scarlet. The PC player's settings are reached from PC tab settings; the PC tab no longer opens the player app.
- **A paused film** stays when Home is pressed and is reached again from Recently opened or by "Home goes back to where you were".
- **Eco mode** dims the menus to 15 % and back; it follows the picture mode of the app on screen.
- **Anime player settings** are a small corner panel, and the picture stays in view.
- **Plyn** is the PC player, as before; the "PC" tab's player entry is gone.

## Scarlet 0.5.0 and service 3.0.0 (2026-12-24)

- **Service in Rust.** The service is now `scarletd`, a 64-bit Rust program of 3.9 MB, using 2 to 8 MB of memory instead of about 47 MB. Panels appear 3 to 10 ms after a request, against 45 to 67 ms before. The Node service stays as the fallback while Aurora is Home or if `scarletd` fails three times in a row.
- **Input dots on Home** appear as soon as Home does, not when the service answers (0.4.4).
- **Stillwater** (inputs and apps on one glass plate at the bottom of Home) and **Icon inputs** (inputs as icons; the one in focus opens) are new choices in Launcher settings > Layouts > Home. Home stays as it was until one is chosen.

## Scarlet 0.4.3 (2026-12-24)

- **Security.** The picture service serves only real pictures. The service's own files are private (mode 600), and LG's open permissions under `/media/developer` are taken back for them.
- **Settings.** A damaged `settings.json` falls back to the last good copy.
- **PC.** Search with "the" and shows with one name work; BACK from a search returns to the first library; focus stays where it was when the libraries arrive.
- **Speed.** Moving between Home and the TV, Anime or PC takes 14 to 32 % less per frame.
- **Looks.** Softer drawer, clearer input pills, no duplicate names on loading cards, and other small fixes.

## Scarlet 0.4.2 (2026-12-24)

- **Smoother round edges** everywhere, most in Quick Settings: soft edge up to 1.8 px on curves, 1 px on straight sides; one border colour and thickness.
- **Square corners** are really square for the input picker, Manage inputs and Quick Settings (Layouts > Quick Settings > Square corners).
- **Dynamic Default** for new installations: clock and button in one, Anime's header on glass.
- **Home's dock:** a card cut off at its end no longer runs over the dock's border.

## Scarlet 0.4.1 (2026-12-24)

- **Clock in Quick Settings.** Launcher settings > Clock & weather > "Clock in Quick Settings": switches for time, date and temperature, and the alternate clock. With all off the panel shows its name. "Date with the large clock" switches the date on Home.
- **The Quick Settings clock** follows its switch at once, also over an app or input.
- **PC settings** no longer have "All layouts" and "All themes"; Layout, Theme and Header mode are on the first page with their names.
- **Labels:** "Clock and button in one"; "Weather on Home".

## Scarlet 0.4.0 (2026-12-23)

- **Dynamic header.** One header for Home, PC, TV and Anime (Launcher settings > Home > Dynamic header; on by default, off restores the old header). Home stays in place; words swap with an animation; arrow up goes back to the launcher; the settings group unfolds from the settings button.
- **Header mode.** Glass header or Blend (no glass), set for each of Home, PC, TV and Anime in its own Look settings. Anime starts on Blend.
- **Clock** can merge with the Quick Settings button, on the left or right.
- **PC.** Its own settings; search in all libraries; refresh asks the PC again; libraries in the header.
- **PC player** is Plyn 0.11.0. Scarlet is in front again 0.2 s after a film closes.
- **HDMI 3** to Home no longer flashes.
- **Wallpapers** de-duplicated and named in English. Captions are translated with MyMemory (see PRIVACY.md).
- **Hidden apps** icon beside the Quick Settings icon in Apps.

## Scarlet 0.3.7 (2026-12-23)

- **Bluetooth switch.** Bluetooth page, across from the title: off means no search, the TV cannot be found, new connections are refused, and a headphone or gamepad that connects by itself is disconnected again. The Magic Remote is never affected. Power is never switched.
- **Wallpaper icon** next to the power button in Quick Settings: press OK, then ◀ ▶ or the wheel to change the wallpaper; OK without a change opens the gallery.
- **TV page tabs** stand at the left edge.

## Scarlet 0.3.6 (2026-12-23)

- **Settings open at once.** The ••• page appears in 6 to 17 ms after the press. Quick switches are drawn at once and sent in turn.
- **AirPlay, Chromecast, Miracast and Devices** are tiles in Quick Settings with an on/off switch each. They are off by default. Miracast no longer offers LG's Screen Share app.
- **The ••• button** opens Scarlet's TV settings. If a setting cannot be reached there, Scarlet asks before opening LG's (a switch for the question is in Launcher settings).
- **Before a TV firmware update,** run `node /media/developer/aurora/first-app.js off` on the TV.

## Scarlet 0.3.4 (2026-12-23)

- **Faster first picture.** One measured restart: Scarlet visible 10.3 s after power-on (0.3.2: 10.5 s).
- **While the TV is starting.** Until the TV service answers, TV, Anime and their lists say "The TV is still starting…" with a spinner, not "No titles available". They load by themselves when it answers. A change that cannot be made yet says "The TV is still starting. Try again in a moment" instead of looking saved. News and Community load when the service answers.

## Scarlet 0.3.3 (2026-12-23)

- **Fixes from a full review of the changes since 0.3.0.** Hosted titles and their positions are kept in Continue watching; a Wi-Fi repair that failed to switch on is retried (30 s, doubling to 10 min); Home, BACK and sleep-timer power-off behave as the buttons say. Bugs fixed in Scarlet and in the web player are listed in [TASKS.md](TASKS.md). Not yet seen on the screen.
- **Before a TV firmware update, run `node /media/developer/aurora/first-app.js off` on the TV.** Otherwise LG's start file copy stays and nothing refreshes it if the update removes root.

## Scarlet 0.3.2 (2026-12-23)

- **First app at power-on.** Scarlet is the first app the TV opens after a cold start (10.5 s after power-on in the measured start). The service sets the start input; it is undone when Aurora is Home or "Start on Aurora at power-on" is off.

## Scarlet 0.3.1 (2026-12-23)

- **Faster start.** Home is shown at once from Scarlet's own copy and stays until the service answers. Settings are refused with a message until then, and an app chosen in that time opens afterwards.
- **Sharper highlighted text.** The text of a highlighted HDMI button on Home is drawn at its final size.
- **Blue Crimson list pages.** TV shows eight across with the title under focus; Anime shows seven across with covers that open.
- **Quick Settings** can add a button by a long press on a tab or in Quick Settings (the hold menu lists what can be added).
- **Wi-Fi panel** has Aurora's switch.
- **PC page** says why it is empty and links Plex by a code.

## Scarlet 0.3.0 (2026-12-23)

Scarlet is the native launcher for the TV. It is separate from Aurora: neither has a switch into the other. You choose which one is Home on the PC with `tools/home-launcher.ps1 -To scarlet` or `-To aurora`. Aurora opens if Scarlet does not start.

- **Themes and layouts for each part.** Home, Quick Settings, the input picker, Recently opened, TV, Anime, PC and the settings each have their own layout and theme (**Launcher settings → Themes** and **Layouts**). The themes are Same as overall, Scarlet, Liquid Glass, Midnight and Blue Crimson. The first new layout is Tempest.
- **Settings in groups.** Launcher settings has 13 groups in a new order, and TV settings has 12. Each page shows at most nine rows. Hold OK on a group or a setting to move it.
- **Clock and weather.** Scarlet shows an alternate clock instead of a second clock. The weather can sit beside the clock: off, temperature, icon and temperature.
- **Home goes back to where you were** (off by default). When it is on, Home from another app or input returns you to the page you left. Press Home again to go to Home.
- **PC, TV and Anime keep their place** (on by default). The page, row, scroll position and title stay as you left them.
- **Recently opened** does not list PC, TV or Anime. Each one has its own switch in Launcher settings if you want it listed.
- **HDMI inputs.** HDMI 1 to 4 can be named, given an icon, and shown on Home or in the input picker. HDMI 4 is ready and hidden by default.
- **Quick Settings, the input picker and Recently opened** stay on top of the page, submenu or settings page under them, and close back to it.
- **Magic Remote.** The pointer works on Home. A clear move of the pointer counts as activity for the screensaver.
- **Anime settings wheel** loads when it is ready, and tries again while it is empty. Entering TV or Anime opens one page, not two.
- **Hosted episodes** play in Scarlet's own web player. Scarlet keeps the library and your positions.
- Settings from Aurora are carried over the first time you start Scarlet.

## Aurora 2.6.10 · Playback controls

In Anime, hold Green or open the gear and choose **Edit**. Press OK on a row to hide it or show it again. Left moves it up and Right moves it down. The pointer arrows do the same. Changes save immediately on this TV. **Restore default order and visibility** clears the custom layout. Settings, Edit and Done remain available. Changing the visible rows leaves your playback preferences intact.

The local wheel reads the settings the active player provides. The available choices vary by episode, soundtrack and server. If the player cannot share its menu, retry after playback starts. The basic speed and caption shortcuts remain available.

TV and Anime put directional focus on Play/Pause when the bar returns. The first arrow reveals the bar. Press Up for the timeline. **Settings → Playback → Auto next season** is on by default and independent of Auto next episode. It can follow a verified TV season or an explicitly linked Anime sequel with a playable episode. Use Cancel to stay on the current episode. These controls apply to the integrated players. A separate hosted TV page still controls its own playback.

Home enlarges the YouTube logo by 18% within the existing tile.

**Native video preview** is available under TV → Settings in the native catalog. It is off by default. Compatible progressive streams use webOS media playback with GLES controls. Native video accepts external UTF-8 WebVTT and SRT subtitles. Hosted pages, unsupported sources and startup failures use the shared player. Anime keeps its hosted player. See [the implementation notes](https://github.com/Kurrokin/scarlet/blob/main/docs/scarlet-playback.md) for the test boundary.

**Development preview.** Aurora remains the configured Home target. The temporary preview was removed and the original launcher and service were verified on the C4. See [handoff](HANDOFF.md) before using the TV.

**Midnight** is available in Launcher settings under Appearance → Overall theme. Native catalog browsing now reads each submenu’s saved layout, episode view, title language and audio preference. The [test checklist](TASKS.md) tracks remaining native and visual differences.

Scarlet's direction is set in [docs/scarlet-architecture.md](docs/scarlet-architecture.md): Rust where possible, 64-bit where the C4 allows it, and OpenGL ES on the GPU. Aurora remains the web launcher. Launcher settings → System → Home launcher switches Home between Aurora and Scarlet; if Scarlet does not respond within 15 seconds of opening as Home, Aurora returns to Home.

The [build guide](scarlet/README.md) covers the shared build and optional native preview. The shared build uses Aurora's launcher, themes, overlay, player and full menus. The preview uses Rust and OpenGL ES for Home, Apps, the themed PC library, Wallpapers, Quick Settings, Inputs, recent apps, settings, profile switching and the foreground screensaver. The optional TV and Anime previews add remote search, My list, streaming services, playback preferences and episode pages. Hosted playback, some advanced actions and the HDMI overlay still use shared Aurora components. See [C4 results and gaps](docs/verification/scarlet-0.1.md).

**Native catalog preview**

In **Launcher settings → TV & streaming**, choose **Integrated** for the tab you want to preview. Then enable **Native TV preview** or **Native Anime preview**. Both switches default to off. The app, browser and Live TV choices keep their existing routes.

**Native catalog filters.** In the native preview, choose Filters on Movies, Shows or Discover. TV supports genre, year and sort order. Anime supports genre, format, season, year, audio and status. Select Show results to apply changes or Reset to clear them. Back leaves changes unapplied. Discover keeps the selection across pages. Schedule groups duplicate listings by title ID, release time and episode.

TV offers Movies and Shows. Anime offers Discover and Schedule. Use the arrows to move across the seven-column grid, OK to open a title and Back to return to the catalog home. Discover has Previous and Next page controls. Select the current tab again to open the full Aurora view with its filters. From the native catalog home, select Home again to open the complete integrated catalog. Search, Library and catalog preferences have native views. TV Library includes My schedule. Hold OK on an episode to rate it.

On the local Scarlet builds, **red** shows and hides the Magic Remote pointer and the playback bar in TV and Anime. **Green** shows and hides the subtitles. When hidden with green, the bar stays down through pointer drift and timeline hover. Use green, a navigation key or a click to interact again. Hold green for the player settings. Home and Quick Settings show a weather symbol beside a known temperature when that display is enabled.

## Aurora compatibility components

**Aurora 2.6.8** fixes the Anime player settings panel and keeps hidden controls asleep during pointer movement in TV and Anime. Both Pixel Cleaning shortcuts offer Now, Later at the next power-off and Cancel. These changes are also in the local Scarlet packages.

**Aurora 2.6.7** combines Quick Settings reads, reduces work for Screen glass and checks memory pressure more frequently. On the opted-in C4, turning off Miracast also pauses idle Wi-Fi Direct discovery. Ordinary Wi-Fi stays connected. Turning Miracast back on restores discovery. See the [release notes](docs/release-notes.md) and [C4 checks](docs/verification/2.6.7.md).

Choose **Launcher settings → Appearance → Screen glass** for a blurred snapshot behind Quick Settings and the picker over HDMI and apps. The available levels are 10%, 30%, 50% and 100%. The original picker look is 30%. Choose Off to skip the snapshot.

Choose **Launcher settings → TV & streaming → TV tab** for ReWatched or **Launcher settings → TV & streaming → Anime tab** for ReAnime. Each tab defaults to **Integrated** unless a choice was already saved. Select the corresponding **app** to use its separate library. TV also offers Browser and Live TV. The C4 blocks LG Live TV. Both tabs can be hidden under Home → Header tabs.

This C4 also blocks repeated starts of LG's legacy DVB tuner service. This optional block can prevent guide updates and TV recordings. Run `node /media/developer/aurora/broadcast.js unblock` on the TV to remove it. The Live TV app has a separate setting.

**Scarlet, 2026-12-22** (Aurora 2.7.2) adds a Magic Remote control, Blue Crimson
screens (setting `crimson`), tints in both launchers, native TV settings, a Bluetooth list in Quick Settings, menu brightness
(100 or 30 %, on the remote's Guide button), and a YouTube logo and thumbnail size option. Details: [HANDOFF.md](HANDOFF.md) and
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

**Aurora 2.4.1** also lets the Input button open the picker over whatever Aurora shows (no more jump to Home), brings
back the dark HDMI shortcuts on Home with faster status dots, and adds **Liquid Glass tint** colours (Launcher settings >
Appearance, now with a Classic option). The input picker over HDMI or other apps blurs the screen behind it.
Home HDMI shortcuts can be Liquid Glass (Home & header), and TV settings glass (removed 2026-12-22) no longer shows one big box.
It fixes the TV submenu's streams (Watched's new regional provider hosts, a provider whose segments fail is
skipped, a server at its stream limit no longer stops playback) and shows newly released episodes (long seasons in pages of 40,
anime episodes that aired before TMDB lists them, and "New episode" in Continue watching). Liquid Glass now follows the Glass
Home layout too, every surface colour is neutral grey instead of navy, captions are timed by Aurora itself, and Glass TV
settings (removed 2026-12-22) painted the C4's own settings panels as glass. Details: [docs/verification/2.4.1.md](docs/verification/2.4.1.md).

**Aurora 2.4.0** rebuilds the TV submenu on the same layout and Watched API: rows and pages glide, artwork loads as you reach
it, and pages you have seen open at once. Every Liquid Glass surface, including the input picker and the TV submenu, now
uses the same glass as Quick Settings and the dock instead of a blue tint. Home and Quick Settings can show a second clock and
the temperature (Launcher settings > Home & header and > Quick Settings). Quick Settings and panels open and close faster
and smoother. **Glass TV settings** (a Quick Settings button, removed 2026-12-22) gave Aurora's settings and the TV's own Settings app the
Liquid Glass look. After a restart or when the TV turns on, Aurora comes to the front instead of the last HDMI input
(Launcher settings > System > Start on Aurora at power-on). Details: [docs/verification/2.4.0.md](docs/verification/2.4.0.md).

The **2.2.0 checkpoint** adds advertised anime quality choices, editable picture presets, Liquid Glass input/PC surfaces,
deferred PC/TV loading, a separate current-wallpaper file, picture/input refresh changes, and SSH/idle recovery changes.
Native PC player integration uses the complete pinned upstream client with a separate app identity and native Settings link.
Its final settings-isolation build and remaining hardware checks are tracked explicitly in [TASKS.md](TASKS.md).
The private GitHub updater is implemented; its TV credential setup is deferred at the owner's request.

Aurora **2.5.5** (2026-12-12) redesigns every Launcher settings page in four designs to choose from in Appearance > **Settings pages**: **Split view** (the default), **Tiles**, **Sidebar** and **Classic** (the look before). The Remote buttons picture follows the owner's own remote, and the PC player shows **Next episode** for the Torrents episodes Aurora groups from file names. Details: [docs/verification/2.5.5.md](docs/verification/2.5.5.md).

Aurora **2.5.5** also removes the TV submenu and the Watched app (2026-12-12, the owner's request), then puts Watched 26 (`cx.watched.webos`, an installed web app that is not Aurora's) in the TV tab as its default, with Browser (watched.cx) and Live TV (blocked on the C4) as choices. Details: [docs/verification/2.5.5.md](docs/verification/2.5.5.md).

Aurora **2.5.4** (2026-12-11) stops the PC player's black screen after a film ends (Aurora opens its PC submenu), keeps the screensaver's paused wait when the pointer moves, and adds **After a title is paused** to the screensaver settings. Launcher settings get one **Power** entry (Restart and Turn off), hold-to-move categories, **Show all presets** for picture modes, and a picture of the remote for Remote buttons, where each button can be remapped. SSH diagnostics persist in `logs/aurorad.log`. Details: [docs/verification/2.5.4.md](docs/verification/2.5.4.md).

Aurora **2.5.2** (2026-12-09) stops the TV running out of memory from the watched.cx browser (a memory guard and trips that close
the browser first), screens after 15 seconds of a paused title, and adds **Watch on watched.cx** to the TV submenu's playback settings.
Aurora **2.5.1** keeps the screen in place under the screensaver and fixes Quick Settings and PC Stop (2.5.1 notes in ARCHITECTURE.md).
Aurora **2.1.1** requests bilingual anime streams and prefers sources with both Japanese and English. The TV tab
relays HLS playlists, segments and keys for the LG native player and can reopen the selected audio rendition at the current
position. Pointer seeking survives native range controls releasing capture, and skip requests recover from stale native seek acknowledgements.
Version **2.0.3** fixed seeking on Watched MP4 streams. Version **2.0.2** fixed pointer dragging on the timeline.
Version **2.0.1** refined checkpoint **2.0**. Daily wallpapers recover from an older saved date, Quick Settings reorders mixed-width
tiles correctly, and playback recovery preserves the bar visibility set with Green. Quick Settings and the player reuse unchanged UI.
Checkpoint **2.0.0** added pointer seeking and the Green-button playback bar toggle, adjustable Quick Settings tile widths, and daily wallpapers at 7 AM.
Version 1.18.5 resolved playback through Watched's server API and added small and large Pixel Cleaning shortcuts.
Version 1.18.4 added streaming categories, webOS keep-alive for Home and Back from themed PC playback.
The Aurora 1.1 checkpoint introduced the wallpaper library and appearance reset. Releases before True 1.0 retain their original
beta version numbers.

Records: [HANDOFF.md](HANDOFF.md) (where things stand), [TASKS.md](TASKS.md) (done and open work), [RULES.md](RULES.md) (how to work
on this project), [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/PRIVACY.md](docs/PRIVACY.md).

```
app/        launcher web app, packaged twice by build.sh: com.aurora.launcher (the launcher, also LG Home)
            and com.aurora.cc (the same files as a transparent overlay: only the control center, over any app)
tv/         runs on the TV as root
  aurorad.js       backend: app list/launch, 4K Bing wallpaper, idle screensaver, screen-off lock, button actions, BACK takeover
  home.js          Aurora in LG Home's place
  plex.js          the PC (Plex) library: sign-in by code, libraries, posters (cached on the TV), playback
  catalog-tv.js    TV menu reader (watched.cx pages); catalog-tv-api.js reads watched.cx's app API (Settings → Watched API)
  stream-relay.js  serves progressive video streams in full ranges, so the TV's player keeps playing after a jump
  tvplayer-guard.js / tvplayer-page.js  Aurora TV Player helper: false-end guard, relay, BACK → "Leave this episode?"
  media.js         movie / show info from TMDB (search, Cinema Mode)
  tvctl.sh         button actions, called by lginputhook
  config.json      idle time, screensaver type, weather city, brightness step...
  privacy.js       ad & telemetry blocker, privacy switches, LG ad settings (from Glasshouse, MIT)
  services.js      switch off LG telemetry / promotion background services (from Glasshouse, MIT)
  connectivity.js Quick Settings service controls and runtime masks
  ssh.js          recover the configured Homebrew SSH listener
  privacyctl.sh    command line for the above, over ssh
  hosts-block.txt  static fallback table, used only if node fails at boot
  debloat.sh/.conf optional manual app debloat (see HANDOFF.md before using)
  init.d/aurora    Homebrew Channel boot script: supervise and recover aurorad, then reapply privacy settings
  install.sh       installer run on the TV by deploy.ps1
build.sh    rebuilds the IPK (Git Bash)
deploy.ps1  copies everything to the TV and installs it
```

## 1. Install (one time)

The TV uses the installed `com.aurora.launcher` app. webOS's app manager keeps the original LG Home blocked across restarts.
Home shows a local preview of the selected wallpaper while the UHD image loads from the TV.
Aurora opens at startup and on wake. The Home button also opens Aurora.

The original LG Home and previous Aurora package were backed up on the TV under
`/media/developer/aurora/backups/launchers-20261128`, with verified copies on the PC under
`work/launchers-backup-20261128`. LG Home's files live in read-only firmware.

1. On the TV, open **Homebrew Channel → Settings** and turn on **SSH Server**. Root status must show as rooted.
2. On the PC, run `.\deploy.ps1` from this folder and enter the TV's root SSH password when asked.
   It installs the launcher, backend, boot script and hosts block. The new Aurora loads on the next Home press.

**First install of Scarlet.** The first time Scarlet comes to a TV, it also installs the YouTube app of `extras/youtube` (youtube-webos 0.5.3). It removes the old YouTube apps unless one is exactly that version. Installing Scarlet over Aurora removes Aurora, and counts as a first install. The removal on a first install has not yet been run on a TV.

## 2. Remote buttons (lginputhook)
Install **lginputhook** (https://github.com/Simon34545/lginputhook, from its Releases page) and launch it once.
For each button, choose **Add keybind**, enter the ID, pick **Execute**, paste the command, then **Save changes**.

| Button | ID | What it does |
|---|---|---|
| Channel ▲ / ▼ | 402 / 403 | brightness +5 / −5 (`bright-up` / `bright-down`) |
| Alexa | 1086 | brightness 0, pressed again back (`bright-zero`) |
| Disney+ | 1042 | screen off (`screen-off`) |
| LG Channels | 1043 | Eco, pressed again Cinema (`eco`) |
| Movies | 1083 | fireworks on / off (`screensaver`) |
| Prime Video | 1038 | the TV's own (can be remapped in Launcher settings > Remote buttons) |
| ••• (AD/SAP, right of 0) | 994 | TV settings, in Scarlet's own look. Held 2 s: restart Scarlet (0.10.0) |
| Home | 773 | Aurora's Home tab (`launcher`; Aurora is also LG Home) |
| Settings (gear) | 139 | Aurora's control center over whatever is on screen (`control-center`) |
| Input | 241 | Aurora's HDMI picker over whatever is on screen (`inputs`) |
| BACK | 412 | taken over: a short press is sent on as BACK, holding it 0.45 s opens Recently opened (`back`) |
| Guide (LIST) | 362 | menu brightness 30 %, again 100 % (2.7.1; it is left of 0 and prints LIST on the owner's remote) |
| Channel List | 787 | switched off (`ignore`) |
| Blue | 401 | While a video is open (0.10.0): a press shows the playback settings, held for a second it takes the highest quality. Elsewhere it is your own shortcut, if you set one. |
| Green | 399 | While a video is open (0.10.0): a press shows and hides the subtitles, held for a second it goes between the two smallest sizes. Elsewhere it is your own shortcut, if you set one. |
| Yellow | 400 | While a video is open (0.10.0): a press shows and hides the list of subtitles, held for a second and a half it changes the soundtrack between English and the original. Elsewhere it is your own shortcut, if you set one. |
| Red | 398 | The pointer, and while something plays the playback bar with it: a press shows them, the next hides them. |

Long press is 1 s and very long press 1.5 s; the ••• button held 2 s restarts Scarlet. A long press never disturbs a short press, and a button has one held press (1, 1.5 or 2 s). Holding OK (the wheel) for 4.5 s records a bug (0.10.0); `tools/get-bugs.ps1` brings the recorded bugs to the PC.

`deploy.ps1` preserves the TV's current remote bindings. To apply Aurora's button layout, run `.\deploy.ps1 -RemoteButtons`.
Use `.\deploy.ps1 -SoundbarButton` to update just the red button.
Use `.\deploy.ps1 -DisableMicrophoneButton` to disable the Magic Remote microphone button and preserve the other bindings.
Use `.\deploy.ps1 -InputButton` to assign just the Input button. The previous bindings are saved in
`/media/developer/aurora/keybinds-before-input-picker.json`.
A short Back press on the bare Home screen opens Recently opened.
The first existing layout is backed up to `/media/developer/aurora/keybinds-before-aurora.json`. Blue-hold Game Optimizer is enabled
when Aurora bindings are installed. IDs come from LG's own key map on the TV, `/etc/webos-profile/common/profile_keymap.json`, or from
lginputhook's log (`/tmp/lginput-hook-lginput2.log`, `uinput_code=N`). To give BACK back to webOS, remove "412" from `tv/keybinds.json`.

lginputhook's own boot script deletes itself when its first call fails while the TV is still starting. Without the hook, Home does
nothing, because LG Home is blocked. Aurora's boot script therefore checks the hook after every TV start: it starts the hook when it is
missing and restores lginputhook's boot script. `deploy.ps1` runs the same check and reports "The remote button hook is loaded."
To run it by hand: `sh /var/lib/webosbrew/init.d/aurora --inputhook` over SSH. It does not change what is on screen.

* Pressing Alexa a second time restores your previous brightness. Remote shortcuts show no pop-ups.
* Brightness changes the picture setting **OLED Pixel Brightness** (`backlight`) in steps of 5. Change the step in `config.json`.
* Screen-off stays off even when YouTube or another app tries to wake the screen. Press any button to turn the screen back on.
* **Remote buttons picture (2.5.4; drawn after the owner's remote in 2.5.5).** Launcher settings > Remote buttons shows a picture of the remote. Hover a button to read what it does now and Aurora's preset; OK changes it to the TV's own, nothing, or one of Aurora's actions (`POST /remote {code, action}`). BACK can only be Aurora's or the TV's.

## 3. Screensaver
`aurorad` starts the screensaver after **15 seconds** without activity in Aurora or other apps when media is idle, paused or stopped.
App switches, input changes and TV wake restart the countdown. Change the delay in **Aurora settings → Screensaver → Screensaver
starts after** or in the Fireworks panel. Automatic fireworks skip HDMI and other live inputs. In other apps, the TV
requires explicit idle playback state and confirms the foreground before the saver appears. Remote activity dismisses
the overlay. The saver keeps the screen you are on: the PC submenu and a title stay in place under it (2.5.1). **Screen off** blanks the panel once, and Home restores the picture if the TV still reports Screen Off.
**Paused media (2.5.2).** When the app in front has paused its media and nothing plays, the saver starts **15 seconds** after the last key
press, in every app (the PC player, YouTube). `pausedIdleSeconds` in `settings.json` or `tv/config.json` sets
it; 0 turns it off.
**After a title is paused (2.5.4).** Aurora settings > Screensaver has **After a title is paused**: 15 s, 30 s, 1, 2, 5 or 10 min, or the same as **Screensaver starts after**. Pointer motion from a held Magic Remote no longer restarts that wait; button presses do. BACK while the saver lies over an app only ends the saver; the saver closes whatever is in front.
Choose **0 fireworks · black screen** in the Fireworks panel for a static black screen. The default shows one firework at a time.
Tap **Fireworks** in Quick Settings or press the Movies button (1083) to toggle it. Hold the Quick Settings shortcut to choose its speed.
LG's own clock screensaver is switched off by aurorad
(`"lgScreensaver": true` in `tv/config.json` gives it back).

## 4. Privacy, ACR and ad blocking
**Aurora settings → Privacy → Privacy & ads** (or `privacyctl.sh` over ssh). Full details: [docs/PRIVACY.md](docs/PRIVACY.md).
* **Ad & telemetry blocker** (on by default): LG's ad, ACR (Alphonso), usage-report and remote-diagnostics servers are blocked in
  `/etc/hosts`, including the copies in app sandboxes. HDMI, eARC, SIMPLINK/CEC and the LG Content Store are not touched.
* **Screen recognition (ACR)**, **agreements**, **Limit ad tracking**, LG's **on-screen ads** and **diagnostics uploads** can each be
  switched off, one at a time or all at once with **Switch off everything that tracks me**.
* **Background services** that report to LG or push ads can be held down (nothing is deleted, nothing is held down until you choose).
* The same switches exist in the TV's own menus, which is the other way to do it:
  * **Settings → General → System → Additional Settings → Live Plus: Off** (this is the HDMI ACR)
  * **Settings → Support → Privacy & Terms → User Agreements**: decline *Viewing Information* and *Interest-Based Recommendations*
  * **Settings → General → System → Additional Settings → Home Settings**: turn off *Home Promotion* and *Content Recommendation*
* Firmware updates: the Homebrew Channel can block them (its own setting). Aurora keeps that block's lines when it rewrites `/etc/hosts`.
* Credit: the host lists, consent logic and service catalog are ported from [Glasshouse](https://github.com/rorygallagher2024/glasshouse)
  (MIT). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Using the launcher
### Themes
Open **Aurora settings → Appearance → Overall theme** to choose **Aurora** or **Liquid Glass**. Aurora keeps the existing appearance
and offers Classic and Glass Home layouts. Liquid Glass applies across Aurora Home, Quick Settings, settings categories,
pickers, dialogs, Recents, and the PC interface.
Hold OK on **Aurora** or **Liquid Glass** in **Overall theme** to restore that theme’s default appearance. The reset covers
Home layout and the input picker’s theme and size. Hold OK on one of those setting rows to reset it individually.
On the TV with the saved **Default** preset, choose **Default** to recall its Home and PC appearance, shortcut layout, and
wallpaper. Hold OK on **Default** to copy the Aurora or Liquid Glass style into the preset.
**Appearance → Glass transparency** (2.6.5): Off, 10 % (the default), 30 %, 50 % or 100 %, how much of the glass surfaces' tint is taken away so the frosted wallpaper shows through.
**Appearance → Screen glass** (2.6.5): Off, 10 %, 30 % (the default), 50 % or 100 %: over HDMI and other apps, Quick Settings and the input picker show a blurred picture of the screen behind them (Off opens Quick Settings fastest).

### Basics
* **OK** opens an app. **BACK** goes back. **Hold BACK** shows Recently opened over the current app or HDMI input.
* **Hold OK** (or hold the pointer click) opens a menu. In the dock: Open, Move, Remove, Add apps…
* In **Apps**, hold OK to hide a tile or select **Delete app** for an uninstallable app. The **Hidden apps** tile restores
  hidden entries. Deleting an app requires confirmation.
  The PC player (`com.aurora.pcplayer`), LG Input Hook (`org.webosbrew.inputhook`) and Watched 26 (`cx.watched.webos`) have no tile in Apps, the Quick Settings app picker
  or the app list, and never appear under Hidden apps (2.5.5). They stay installed; the PC player opens only to play a film (from the Plex app or a paused film), and its
  name and icon still show in Recently opened.
* The first three HDMI shortcuts stay above the Home app bar. Their indicators are green for on or connected and idle,
  red for off or inactive, and absent when unplugged. Hold OK on a shortcut to change its icon.
* The remote's **Input** button and **Quick Settings → Inputs** open the HDMI picker. It shows available ports, including a
  connected PC whose display is blank when the TV still marks its port active. **Manage inputs** changes picker visibility.
  Select its style and Liquid Glass size in **Aurora settings → Inputs**.
* **Close all** in Recently opened closes running user apps, exits the active input to Aurora Home, and clears input history.

### Control center
Opened by the remote's Settings button (over any app, as an overlay) or the time pill. The header shows the time, date and current
temperature for the configured weather location. Tiles include Wi-Fi (the networks, and a switch across from the title that turns Wi-Fi off and on; on, the TV rejoins its saved network),
Bluetooth (opens TV settings), sleep time picker, brightness. Round buttons by default: Picture mode, Sound, Inputs, TV settings,
Fireworks, Wallpaper (OK picks a random wallpaper), Eco, Launcher settings, Game Optimizer, Sync PC. Choose the buttons and add app shortcuts in
**Aurora settings → Quick Settings → Quick settings buttons**, including the optional **Do Not Disturb** shortcut. Hold OK on a button to Move or Remove it.
Screen off and profiles are in the header. Press Screen off to turn off the panel. Hold it to open the restart confirmation.
**Launcher settings** opens in the overlay when Quick Settings is over another app or input.
**Power (2.5.4).** Launcher settings > Power has **Restart the TV** and **Turn off the TV** in one entry. Hold OK on a category in Launcher settings to pick it up; ◀ ▶ ▲ ▼ or the pointer move it, OK saves, and BACK puts it back.
**Settings pages (2.5.5).** Launcher settings > Appearance > **Settings pages** chooses how every settings page looks: **Split view** (the default: the category's icon and summary on the left, its settings in named groups on the right with a line on what each does), **Tiles** (a tile per setting), **Sidebar** (every category down the left; moving onto one shows it, ◀ goes back to it) or **Classic** (the single list from before 2.5.5). On / Off settings are switches in the new designs. The main Launcher settings list stays the same.
Quick Settings opens over a playing title (2.5.1). BACK or the Settings button closes only the drawer.

**Sleep** schedules a full TV shutdown. Open the picker and choose **Cancel sleep timer**, or hold OK on the Sleep
tile and choose the same action from its menu. The picker also offers **Turn TV off now**. With a remote, press Right
past the minutes column to reach the picker actions.

**Pixel Cleaning** is available as a round shortcut and a large Quick Settings tile. Both ask for confirmation
before starting LG's built-in cycle. The large tile shows the most recent recorded activation and completion.
[LG Pixel Cleaning guide](https://www.lg.com/us/support/help-library/how-to-fix-lines-or-spots-on-your-lg-oled-tv-with-pixel-cleaning-CT10000018-20155393779174)

AirPlay, Chromecast, Miracast, Device discovery and Voice listener have small shortcuts and default to off where Aurora
recognizes their dedicated services. **Optional webOS services** defaults to on. It controls the optional services listed
under **Privacy & ads → Background services** and respects each service's existing privacy setting. Core TV services keep
running. A shortcut shows **Unavailable on this TV** when the firmware exposes no recognized service.

**Aurora settings → Quick Settings → Large quick settings shortcuts** controls the large tiles. Hold OK or the pointer button on a
large tile and select **Use full width** or **Use half width**. On the large **Wallpaper** tile,
press OK once to enable adjustment. Left and Right change the wallpaper, and OK again opens the gallery.
Back leaves adjustment mode. This shortcut also opens the gallery when the Wallpapers tab is hidden.

The round **Soundbar power** button beside **Sync PC** sends the configured LG Universal Control Power command while leaving
the TV's audio output selected. Aim the Magic Remote at the soundbar if there is no connected IR blaster. The shortcut is also
available in **Aurora settings → Quick Settings → Quick settings buttons**.

The larger **Picture mode** tile supports ◀ ▶ to cycle through the available modes. **Show all presets** (2.5.4) lists the presets of every kind of picture, marked with the kind each one needs; those that do not match the picture are not selectable. Hide in a preset's hold menu takes it off the list and off ◀ ▶; Show brings it back. OK opens the mode list, including **Advanced picture
settings**, which opens LG's settings for the current input and picture.
The round **Game Optimizer** button beside **Sync PC** controls LG Game Optimizer for the current supported input. Its indicator
and the **Dashboard** tile both follow LG's switch. Turning Game Optimizer off restores the previous picture preset when available.
**Dashboard** is gray when LG Game Optimizer is off for the current input and blue when it is on. OK opens the native
Game Dashboard when it is available. When Game Optimizer is off, OK opens its settings panel.

### Wallpapers
Aurora switches to the same day's Bing image at **07:00 TV time**. It tries the configured market first and checks other regions if
that edition is late. If the TV was asleep or no region has published the image, Aurora applies it when available. Manual selections
after that switch stay active until the next daily image or the next configured rotation.

**Refresh** looks for up to 50 new 4K wallpapers from Bing’s regional editions. Aurora uses the recent regional feeds and
fills a small library from the monthly [Bing Wallpaper Archive](https://github.com/npanuhin/Bing-Wallpaper-Archive) indexes.
It downloads image files from Bing when selected and verifies a minimum resolution of 3840 × 2160.

Use **All**, **Nature**, **Animals**, **City**, **Others**, or the **★** favorites filter. Hold OK on a wallpaper to mark it
as a favorite or remove it from the library. Removed images stay out after a refresh. At the 150-item limit Aurora clears
the oldest eligible entries and their cached images, preserving favorites and the wallpaper on screen. Each picture also gets a 1920x1080 copy for Home (2.5.1); the gallery keeps 4K.

**Rotation** saves its interval, category, and sequential or random order. Intervals range from one minute to one day.
The timer runs on the TV independently of the launcher screen.

### Aurora settings
Related settings are grouped in categories. Hold OK on a category to pick it up; move it with ◀ ▶ ▲ ▼ or the pointer, press OK to save, or BACK to put it back (2.5.4; the Reorder categories entry was removed). **Home & header → Header tabs** shows or hides PC, TV, Apps and Wallpapers. **Restart the TV** remains last.

### PC (Plex) tab
Select **PC** in the header or in Quick Settings to open PlxNative. The native app provides Plex sign-in, libraries,
profiles, search, watchlist and hardware-decoded playback. **Launcher settings → PC → PC appearance** can restore the
saved Aurora PC theme for browsing libraries. The saved PC theme sets only the layout; its colours and glass follow the
launcher's theme (Aurora layout: neutral dark; Glass layout: the dock's glass). Back from a title selected there returns to
the PC catalog. The
catalog's **Settings** item guides you to PlxNative's gear. The native release exposes direct launch links for titles.
[PlxNative launch links](https://github.com/plxnative/plx-native/blob/v0.10.1/docs/launch-links.md)

On a fresh TV, install PlxNative from Homebrew Channel before using PC. For PlxNative 0.10.1, the optional
`tools/plxnative-no-splash.py` repack changes only the webOS launch flags in the manifest. Use the exact release IPK as
input and write the output as `dist/com.beb.plxnative_0.10.1_arm.ipk` before deployment. The native app ID and version
stay the same so the install can retain its sign-in. [PlxNative 0.10.1 release](https://github.com/plxnative/plx-native/releases/tag/v0.10.1)

If the TV needs to reach its Plex server through the LAN router, deploy with both `-PlexServerAddress` and `-PlexGatewayAddress`.
Aurora refreshes this saved route as the TV reconnects. Use PlxNative for playback settings and library management.

**Resume (2.3.0, not yet checked on the TV).** Opening the PC player again should resume a film where you stopped. Aurora sends
the resume setting with each launch that names no title, so the TV does not replay an older launch.
**Back during a film (2.5.0, checked on the C4 in 2.5.1).** With the themed PC catalog, Back while a film is open goes to the player,
which asks **Stop watching?** while it plays; a paused film leaves. Before 2.5.0 aurorad ended the film at once. On the player's
own screens Back returns to the PC catalog.
**Next episode for Torrents episodes (2.5.5).** The Torrents library has no Plex show data, so Plex keeps every file as a film. An
episode opened from a show Aurora grouped from file names carries the episodes after it, and the PC player's bar shows **Next**:
it plays the following file at once, with the screen black in between and without going back to Aurora. When a film ends, Stop
or BACK still bring Aurora's PC submenu back (the owner's choice, 2026-12-12).

**Stop question and Green (installed, not yet checked with the owner).** In the Aurora build of the PC player (installed on the
C4, `plxnative` SHA-256 `8b3b38c2…`), Back during playback asks **Stop watching?** with **Keep watching** (selected) and **Stop**.
**Stop** and a paused film leave at once. After Stop (or Back on a paused film) Aurora opens its PC submenu, the one the film came
from, and closes the player (2.5.1). **Green** closes an open player menu; otherwise it shows or hides the playback bar, and it
never leaves the film.

**Empty screen after a film (2.5.4).** When the player quits and nothing is in front, Aurora opens its PC submenu after 1.2 s (Home after other titles). When an input is in front, Aurora waits up to 5 s for the player to quit, then opens the PC submenu.

### TV and Anime

Both menus run inside Aurora without installing either app. Titles open on a title page after watched.cx (TV) and the same kind of page for anime, with each episode's picture (anime pictures from Kitsu and AniList; Settings → Episode layout also offers Thumbnails, Classic, List and Grid). Arrow moves glide between titles and the wheel scrolls the page. In the players the time sits at the left and previous / play / next in the middle; a short press of Green hides or shows the controls. TV menu → Settings → Connection → Watched API reads watched.cx's app API (on by default) or its pages. Aurora Liquid Glass uses the launcher’s font, glass tint and wallpaper when available. Use Back to leave a title or return to the launcher. The More shortcuts moved into Settings → Browse. Press Green briefly for controls or hold for 650 ms to toggle player settings. Hold OK on a title and choose **Remove from Continue watching/Recently watched** to clear both lists and its resume point. My list stays intact.

Integrated ReWatched keeps direct video in its existing controls. Hosted movie and episode playback now uses Aurora TV Player, a hidden component bundled with Aurora. It opens the provider’s own player at watched.cx without launching LG Browser. Website shortcuts and Live TV still use the browser.

The player has its own webOS storage. Phone approval from a different browser or app may not carry over. Sign in once in the new player when prompted. Watched controls session expiry and can require another confirmation. Aurora does not copy credentials or change that expiry.


### Other features
* **“hello” greeting** at start. Any key skips it; it can be turned off.
* **Notification banners:** weather, strong wind in the forecast (not an official warning) and newly installed apps.
  Do Not Disturb silences them.
* **Profiles:** each has its own name, picture, app dock and theme. They are not locked and are not a parental control.
* **Cinema Mode:** switches to the Cinema picture mode and Do Not Disturb, asks four questions and suggests titles.
  Turning it off puts both settings back. “With the kids” and “Family” apply a kid-friendly filter based on TMDB's data.
  That data is not guaranteed.
* `tvctl.sh control-center` can be bound to a remote button.
* The time pill and Quick Settings clock use 24-hour time.
* Weather uses Open-Meteo for the city chosen in Aurora settings (London by default).

### Search and Cinema Mode setup
Both need your own free TMDB key: see `tv/TMDB_KEY.txt`. The key stays on your PC and TV. Set `tmdbRegion` in `config.json`
(default `US`). Nothing is streamed by Aurora: **Open Netflix** (and so on) opens the official app, not necessarily on that title.

This product uses the TMDB API but is not endorsed or certified by TMDB. Where-to-watch data comes from JustWatch.

## Troubleshooting
* Backend log: `ssh root@10.0.0.6 tail -f /media/developer/aurora/logs/aurorad.log` (2.5.4: kept across restarts; the older `/tmp/aurorad.log` is cleared at each restart). For a black screen or a jump to Home, look for `front: a -> b` (each app
  change), `launcher error` or `rejection`, and `memory low` (2.5.1). For 2.5.2 also look for `network:` (Wi-Fi and internet
  changes), `watched.cx in the browser: ... | MemAvailable ...`, `closed <app> (<why>)`, `paused 15s in <app> -> screensaver`, and
  `memory low: ... MB swap free`.
* TV turned off or restarted by itself: the kernel's last fault log is in `/var/spool/klog-formatter/previous_fault_kernel_logs.tar.gz`.
  The 2.5.2 crash was out of memory (`vm.panic_on_oom=1`) while the LG browser was on watched.cx.
* SSH not answering while the TV is on Wi-Fi: open item (2.5.2 and 2.5.4; `docs/verification/2.5.4.md` section 1, not reproduced yet). Read `/media/developer/aurora/logs/aurorad.log` for `power:`, `network:` and `SSH on` lines. `tools/wake-tv.ps1` wakes a TV in standby; `deploy.ps1` runs it when port 22 is closed.
* Test a button action: `ssh root@10.0.0.6 /media/developer/aurora/tvctl.sh eco`
* After changing `app/`, run `sh build.sh` in Git Bash (it builds both packages), then `.\deploy.ps1`. Deploying never changes what is
  on screen when an input or another app is in front: Aurora is reloaded in the background. With Aurora itself on screen, its pages
  are replaced and Aurora reopens with the new version (2.5.5).
* Slow start: a real restart of the LG C4 showed Aurora at 41.9 s (2.5.1; it was 62.3 s before 2.5.0). webOS shows its first app at
  13 s, so under 10 s is not reachable with the files available. The measured boot log is in `docs/verification/2.5.1.md`
  (section 7) and `docs/verification/2.5.0.md`.
* BACK stopped working: `ssh root@10.0.0.6 /media/developer/aurora/tvctl.sh back` should print nothing; check `/tmp/aurorad.log` for
  `could not send BACK`. Removing "412" from `tv/keybinds.json` and deploying hands BACK back to webOS.
