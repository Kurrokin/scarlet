## Scarlet 0.12.0, service 3.7.0 (2026-12-26)

- **Fixed: the remote did nothing on Home.** A closed Quick Settings or input picker could stay over everything, unseen, and take every button. Its window now stays away, and the service looks after each closing whether it is really gone.
- **Glass that stays.** Where the TV gives no picture of the screen (it refuses one of copy-protected video), Home's wallpaper lies under the glass of Quick Settings and Launcher settings.
- **HDMI tabs and the picture info** are there from the first moment Quick Settings opens.
- **The menu of an HDMI input can be edited.** Hold OK on a button or a page to move it or take it out. The same under Launcher settings > Quick Settings > HDMI menu, with a list of its own for games and up to six more buttons.
- **Picture info in plain white words**, without boxes and colours. Launcher settings > Quick Settings > Picture info brings either back.
- A new version of the Home app that waits goes in by itself more reliably.

## Scarlet 0.11.0, service 3.6.0 (2026-12-26)

- **HDMI tabs in Quick Settings.** One slim tab for every connected input, above the tiles and as wide as two of them; with none connected they are gone. Launcher settings: how thick they are (slim to a full icon), dynamic ones that grow and shrink, coloured logos, the status dot, and whether OK opens the input's menu or switches to it.
- **The look of the tabs, for every size on its own:** with the input name, without it, logo only, or the logo over the whole tab, as glass or in plain colour.
- **The menu of an HDMI input.** A press on a tab turns the tiles into the settings of that input: picture, sound, network, gaming, tone and colour, motion, calibration, the TV. The TV settings button opens the same menu. Three layouts: Original, Hybrid and Scarlet. Hold OK on a setting to keep it on the first page. After [webos-quick-menu](https://github.com/Luciano-Gert/webos-quick-menu) (MIT).
- **What is on the screen**, at the bottom of Quick Settings: resolution, frames a second as they come, SDR, HDR or Dolby Vision, VRR, low latency, game mode and the sound format.
- **Back arrow** at the top left of what Quick Settings opens: on, off, or only in the menus of the inputs.
- **Size of Quick Settings** in five steps, on a slider in Launcher settings and in Quick Settings itself. A press takes the slider, the arrows or the pointer move it, another press or BACK leaves it. Three styles, and a large tile.
- **Logos** in colour for PlayStation, Xbox, Switch, Switch 2, Windows (blue, or in four colours), Apple TV (on black, white or glass), PC, streamer, and a screen with keyboard and mouse; small white ones for the buttons. The device is told by itself; every input can have another logo. The earlier drawings can still be chosen.
- **Input picker:** three sizes drawn anew, in which no name is cut; logos, the status dot, inputs that are off, and an order of its own.
- **Black**, a new theme, and **square corners** for every part.
- **Wi-Fi:** networks are joined and forgotten in Scarlet's own panel, hidden ones too. A fixed address and other name servers under Network; an address that cuts the TV off is taken back by itself.
- **Launcher settings** in a new order, with what each one does and works with, and grey where it has no effect now.
- **Both styles of the TV settings show and save the same values.** A change goes only to the input and picture mode it was made for: if the picture changed meanwhile, nothing is written.
- **Fixed:** the brightness in Quick Settings could belong to the input that was open before.
- **Wi-Fi password:** it shows as dots while it is typed, unless you press Show. It is kept out of the log, and no bug can be recorded meanwhile.
- **The largest size** scrolls while the clock stands still.
- **Fixed:** the end of an episode after a slow jump; TV and Anime no longer wait for a PC that is off; the lit app keeps its size; the remote works at once after Quick Settings closes over HDMI.

## Service 3.5.2 (2026-12-26)

- **Netflix:** green, yellow and blue reach the row with soundtracks and subtitles on the first press.

## Service 3.5.1 (2026-12-26)

- **Green, yellow and blue in Netflix, Prime Video and Apple TV** open the app's own list of subtitles or sound while a title is open; in Prime Video and Apple TV the same button closes it again. They did nothing there before.
- **YouTube's extended settings** (blue button): the last lines no longer hang out below the panel.

## Scarlet 0.10.0, service 3.5.0 (2026-12-26)

- **Record a bug.** Hold the wheel button (OK) for 4.5 seconds in any app or input, or press "Record a bug" in Quick Settings. The TV keeps a picture of the whole screen, what Scarlet or the page in front knew of itself, the last buttons and the end of the log. It stays on the TV, at most 30, and is never sent anywhere; `tools/get-bugs.ps1` brings it to the PC.
- **Left and right in a video**, with the playback bar off the screen, show the bar and move the video 10 seconds; the time bar stays lit until the bar goes. In the players of TV, Anime and (with its next build) PC.
- **Restart Scarlet**: a button in Quick Settings, a row under Power, and the ••• button (right of 0) held for 2 seconds. The app or input in front stays there.
- **Coloured buttons control the video** while one is open, whatever they are mapped to; your own shortcuts work everywhere else. A switch turns this off. The remote's page shows "Nothing" or their own function for them, as you choose.
- **Remote buttons**: the page explains presses and held presses (1, 1.5 or 2 seconds), that a button can have two shortcuts, and where that is not possible. "VIVO go" is called "Movies", and the button "Apps" "Prime Video".
- **Light only under the pointer** (Launcher settings > System > Remote & pointer, and Quick Settings): what the pointer has left is no longer lit; an arrow or OK lights it again.
- **Settings** say what each one does and what it works with. One that has no effect now is grey and says why.
- **Switching off** AirPlay, Chromecast or an LG service no longer closes a web app, such as YouTube, that waits in the background.
- **PC player** (its own build): a profile picker or sign-in is no longer covered and closed; Next still knows the following episodes after a film was resumed; language choices are no longer replaced by empty ones when plex.tv does not answer.
- The fallback service has the Anime rows by genre or studio and the coloured buttons in the players.

## Scarlet 0.9.3 (2026-12-25 night)

- **OK on Home** is no longer lost when the hand moves the remote while pressing.

## Service 3.4.2, Scarlet 0.9.2 (2026-12-25 night)

- The saved Default theme has another internal name (`mylook`, file `mylook-theme.json`). Nothing changes on the screen.

## Service 3.4.1 (2026-12-25 evening; Scarlet app 0.9.1)

- **YouTube no longer closes by itself** in the middle of a video. Cause: after each standby LG restarts its uploader, and Scarlet's periodic check then reloaded systemd, which restarted the web engine. The reload now happens only for a new service mask, and waits until Scarlet or an input is in front.
- **GitHub's build** no longer fails by chance on a fresh machine: the folder both programs are built in is made first.

## Scarlet 0.9.1, service 3.4.0 (2026-12-25)

- **HDMI buttons on Home** are lit only while the pointer is over them; arrows or OK bring the light back, and OK opens nothing that is not lit.
- **OK on Home** is no longer lost when the remote trembles: a click while the pointer rests acts on what is lit. Home, Quick Settings and Input put the pointer to rest.
- **Second launch** says "The TV is still opening the last one".
- **First installation** starts with the owner's launcher settings and dock (no weather place, profile, input names or private apps). An update keeps what is there.

## Scarlet 0.9.0, service 3.4.0 (2026-12-25)

- **Inputs on Home** sit in line with the header, at its height and in one place whatever the clock says.
- **PC title page:** the series' poster is the large picture at the right, with the numbers under the title; the episode list keeps the series' poster, not the episode's photo.
- **Recently opened:** the PS5 (HDMI 1) has its blue tile in all three looks.
- **Glass under the settings** has its own texture, also over a title page. The picture under it is taken at most once in six hours, never black.
- **Sleep timer** is under the pointer; the wheel works in pickers and questions; **Dim menus** for the player's wheel.
- **TV player:** after a skip that failed, the video goes back to where it was. **Anime pages** show numbers like .5.
- **Wallpaper** changes on time after standby. An install goes on where LG's Home cannot be blocked.
- **Coloured buttons:** the PC player with them is installed on the TV.
- Debugger's findings are fixed (among them a second world clock's name, a picture taken ahead that was filed under the wrong input, and a held press that slid onto the settings' last column).

## Scarlet 0.8.0, service 3.3.0 (2026-12-25)

- **HDMI buttons on Home** are small, dynamic or always open (Launcher settings > HDMI > Dynamic HDMI buttons). Stillwater and Icon inputs stay closed unless highlighted. HDR inputs come out dark in the TV's screenshot and get their light back.
- **Glass over HDMI and apps** is one switch in the Glass tab, the same glass as on Home, also behind Launcher and TV settings, darker over bright pictures. The last picture of each input stands in from the first frame.
- **Home glass launcher settings page** (Glass tab): everywhere, everywhere except HDMI, HDMI and Home, or Home only.
- **Pointer navigation** in Launcher and TV settings: Pressed (default) or Free (System). A press opens an option; the pointer only highlights it.
- **TV and Anime:** gentler pages under the pointer. A held season button, or a press on the season above the episodes, opens the list of seasons; Anime lists the titles before and after.
- **YouTube thumbnails** on its home page only, or a switch for all of YouTube with fuller rows (channels, Subscriptions, search, under a video).
- **Coloured buttons:** Red shows and hides the pointer and the playback bar; Green shows and hides the subtitles (held: size); Yellow shows and hides the list (very long press: soundtrack); Blue shows the playback settings (held: highest quality). In Netflix, Prime Video, Apple TV and Disney+ they send the keys that show the bar, subtitles and sound while something plays.
- **Update Scarlet** in Launcher settings > System (`scarletd/src/update.rs`). Releases are built by `.github/workflows/release.yml` when `app/appinfo.json` and `tv/release.json` get a new version.
- **Messages** is a page of its own.
- **Fixes.** A new Scarlet app that a deploy skipped while it was on screen is installed once something else is in front (`scarletd/src/apps.rs` `catch_up()`). The remote's HDMI panels no longer stop answering.

## Scarlet 0.7.0, service 3.2.0 (2026-12-24)

- HDMI dot or whole button; Anime rows by genre or studio; hidden anime; header arrow off; coloured buttons with long presses; PC title pages; YouTube in ten sizes; YouTube installed on a first install; settings pages of PC, TV and Anime with their own layouts; the TV player's wheel as in Anime, also on the streaming site's page; Server 1 and Server 2 names swapped.

## Scarlet 0.3.7 (2026-12-23)

- **Bluetooth switch.** Bluetooth page, across from the title: off means no search, the TV cannot be found, new connections are refused, and a headphone or gamepad that connects by itself is disconnected again. The Magic Remote is never affected. Power is never switched.
- **Wallpaper icon** next to the power button in Quick Settings: press OK, then ◀ ▶ or the wheel to change the wallpaper; OK without a change opens the gallery.
- **TV page tabs** stand at the left edge.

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

## Scarlet 0.3.6 (2026-12-23)

- **TV settings open at once.** The ••• page appears in 6 to 17 ms after the press, not 570 ms.
- **Quick switches.** Switches pressed one after another all show at once and are sent in turn.
- **AirPlay and Chromecast** wait for their name to appear and ask again every 3 s.
- **Miracast** no longer offers LG's Screen Share app; its page says who is connected or that it waits.
- **YouTube small thumbnails** line up with their real position.

## Scarlet 0.3.5

- AirPlay, Chromecast, Miracast and Devices as tiles with a switch and a page; off by default, and off closes them on the network.
- The ••• button right of 0 opens TV settings in Scarlet's own look. LG's own settings open after a question, which can be switched off.
- Eco presses right after a start alternate. YouTube's first thumbnail is no longer cut off with Small.

## Scarlet 0.3.4 (2026-12-23)

- **Faster first picture.** One measured restart: Scarlet visible 10.3 s after power-on (0.3.2: 10.5 s).
- **While the TV is starting.** Until the TV service answers, TV, Anime and their lists say "The TV is still starting…" with a spinner, not "No titles available". They load by themselves when it answers. A change that cannot be made yet says "The TV is still starting. Try again in a moment" instead of looking saved. News and Community load when the service answers.

## Scarlet 0.3.3 (2026-12-23)

- **Fixes from a full review.** Hosted titles stay in Continue watching with the right episode position. Home, BACK, Close all and wake no longer take the "Home goes back to where you were" path; only the Home button does. A Wi-Fi repair that failed to switch on is retried (30 s, doubling to 10 min). A Bluetooth TV that does not answer is no longer shown as disconnected. Sleep timer ends with a confirmed power-off.
- **Settings fixes.** "Change every" and "Wallpaper category" no longer close the whole settings. Restore default look also resets the wallpaper and the part themes and layouts. TV settings > Power keeps its own row order. Privacy shows current values. Number keys work on settings sub pages.
- **Before a TV firmware update,** run `node /media/developer/aurora/first-app.js off` on the TV.

## Scarlet 0.3.2 (2026-12-23)

- **First app at power-on.** Scarlet is the first app webOS opens after the TV starts, so it is on screen sooner: 10.5 s after power-on in the measured start, against 36 to 41 s with 0.3.1 as Home and 0.3.0. The service sets the TV's start input to Scarlet. It is undone when Aurora is Home or when "Start on Aurora at power-on" is off.
- **Opens before the service is up.** Scarlet opens TV apps and HDMI inputs itself until the service answers. Aurora's own pages still wait for the service.
- **No app-lock check at launch.** webOS no longer checks the app lock or for an update before it starts Scarlet.

## Scarlet 0.3.1

**Starts much faster.** From power-on to Home 36.4 and 39.3 s in two starts, was 41.1 s in one. From launch to visible in 0.25 to 0.43 s; it took 1.5 to 1.9 s. After power-on Home shows your wallpaper, apps and inputs from the last time at once, while the TV service is still starting. An app you choose in that moment opens as soon as the service is there.

**Blue Crimson in all of TV and Anime.** Movies, Shows, Library, Discover, Schedule, Search and the streaming services have the layout now, not only the first page.

**Sharper text** on highlighted buttons, such as the HDMI buttons on Home.

**On par with Aurora.** Compared option by option ([the list](parity-2026-12-23.md)). New in Scarlet:
- **Quick Settings:** hold OK on any tile or button to add tiles, buttons and apps.
- **Wi-Fi:** a real switch across from the title.
- **TV and Anime:** hold OK on a title for My list and to remove it from Continue watching. Website links under Connection.
- **Settings:** hold OK on a setting to put it back to its default; on Overall theme also to copy a style to Default. Panels show switches instead of the words On and Off.
- **Notification banners** for the weather, strong wind and new apps (System → Notification banners).
- **PC:** the page says why there are no titles, and links Plex with a code.

## Scarlet 0.3.0 and Aurora 2.8.0

Scarlet is the native launcher. Aurora and Scarlet are separate now: neither has a switch into the other. Choose which one is Home on the PC with `tools/home-launcher.ps1`.

**Scarlet**
- **Each part has its own theme and layout.** Home, Quick Settings, the input picker, Recently opened, TV, Anime, PC and the settings can each be set in **Launcher settings → Themes** and **Layouts**. The themes are Same as overall, Scarlet, Liquid Glass, Midnight and Blue Crimson. The first new layout is Tempest.
- **Launcher settings have 13 groups** in a new order, and TV settings have 12. Each page shows at most nine rows. Hold OK on a group or a setting to move it.
- **Alternate clock** replaces the second clock. The weather can sit beside the clock.
- **Recently opened** no longer lists PC, TV and Anime. Each one has its own switch.
- **PC, TV and Anime keep their place** when you leave them (on by default).
- **Home can return you to where you were** (off by default). Home from another app or input goes back to the page you left; press Home again to go to Home.
- **Quick Settings, the input picker and Recently opened** stay over the page you are on.
- **HDMI inputs:** HDMI 1 to 4 can be named, given an icon, and shown on Home or in the picker. HDMI 4 is hidden by default.
- **Magic Remote:** the pointer works on Home.
- **Anime:** the settings wheel loads when it is ready. Entering TV or Anime opens one page instead of two.
- **Hosted episodes** play in Scarlet's own web player.
- **Settings from Aurora** are carried over the first time you start Scarlet.
- **Removed:** the Fast panels switch (while Scarlet is Home its panels over HDMI are always the fast ones; while Aurora is Home they are Aurora's own), the native TV and Anime preview switches, and the single Blue Crimson switch (each part now has its own choice).

**Aurora 2.8.0**
- **Wi-Fi dropouts:** when the TV can be reached through the router but not by the computers on the network (SSH dropouts), the TV rejoins Wi-Fi. It waits 2 minutes after a rejoin, and 30 minutes after three tries. It never does this while something is playing.
- **Plex route:** the TV drops its fixed route to the Plex computer while that computer answers directly.
- **Magic Remote:** a clear pointer movement counts as activity for the screensaver.
- **YouTube:** the screensaver countdown starts from zero when a preview ends.
- **Reports** no longer carry the Wi-Fi name, the Plex server name, the IPv6 address or the Plex host name.
- **Install:** the installer goes on past a package that cannot be installed, and says so at the end.
- **Safety:** web pages cannot delete an app, switch Wi-Fi or start Pixel Cleaning. Only Scarlet itself, on the TV, can ask for these.

## Aurora 2.6.10 · Playback controls

In Anime, hold Green or open the gear and choose **Edit**. Press OK on a row to hide it or show it again. Left moves it up and Right moves it down. The pointer arrows do the same. Changes save immediately on this TV. **Restore default order and visibility** clears the custom layout. Settings, Edit and Done remain available. Changing the visible rows leaves your playback preferences intact.

The local wheel reads the settings the active player provides. The available choices vary by episode, soundtrack and server. Blue switches between Off and one subtitle track. If the player cannot share its menu, retry after playback starts. The basic speed and caption shortcuts remain available.

TV and Anime put directional focus on Play/Pause when the bar returns. The first arrow reveals the bar. Press Up for the timeline. **Settings → Playback → Auto next season** is on by default and independent of Auto next episode. It can follow a verified TV season or an explicitly linked Anime sequel with a playable episode. Use Cancel to stay on the current episode. These controls apply to the integrated players. A separate hosted TV page still controls its own playback.

Home enlarges the YouTube logo by 18% within the existing tile.

# Aurora 2.6.7

Quick Settings reads available tile data together while the overlay opens. Screen glass uses one quarter as many canvas pixels for the same nominal blur radius. The memory guard responds faster under pressure and rechecks the foreground app during cleanup.

On the opted-in C4, Aurora pauses idle Wi-Fi Direct discovery while Miracast is off. Enabling Miracast restores discovery. This addresses a recurring activity seen in the last kernel fault. Ordinary Wi-Fi remains available.

See the [C4 crash investigation and frame measurements](verification/2.6.7.md).

# Aurora 2.6.6

**Quick Settings and inputs.** Closing either menu over HDMI skips the screen capture. Dismissing the picker now keeps its window ready for the next press. Two presses during a capture cancel each other. In Launcher settings → Appearance → Screen glass, choose Off, 10%, 30%, 50% or 100%. The original picker look is 30%.

**TV and Anime.** Holding an arrow updates the current scroll motion. Moving through grids and shelves usually checks only nearby cards. Anime loads episode stills as they approach the screen. A failed TV season change restores the previous episode controls.

**Memory and privacy.** The launcher releases the previous wallpaper after its fade and caches small background tiles. Glasshouse skips unchanged hosts copies and retains both blocking and service controls. Multi-choice settings that read Off still open their list of choices.

See the [C4 measurements and limitations](verification/2.6.6.md).

# Aurora 2.6.5

**Anime: a title page like the TV menu's.** Anime titles open on the same kind of page as TV titles: the series' backdrop and logo, facts (type, status, first aired, episodes, genres, studio, audio), your rating and Mark as watched, episode cards with each episode's picture, and related titles. Episode pictures come from Kitsu and AniList and appear as they load (One Piece: 53 of the first 60). Hold OK on an episode to rate it. TV menu → Anime → Settings → Episode layout: **Title page** (now the default), **Thumbnails** (the classic page with episode pictures), Classic, List or Grid.

**Moving between titles glides.** In both menus the arrow keys move the page or shelf to the next title with a short eased glide (about a fifth of a second) instead of a jump; a held arrow keeps one continuous motion. The poster in focus lifts slightly.

**Wheel.** The Magic Remote wheel scrolls the anime menu (and the TV menu) up and down also with the pointer over a shelf; shelves move sideways with a sideways wheel.

**Aurora TV Player after an aurorad restart.** A stream playing through the relay moves to the restarted relay instead of losing it.

**Player bar (TV and Anime).** The time sits at the far left, previous / play / next in the middle of the screen, and sound, server and settings at the right.

**Green on the player.** A short press that hides the player's controls keeps them hidden: the small twitch of the Magic Remote's pointer when the button is pressed no longer brings them straight back. They return when the pointer really moves, or with any key.

**Glass transparency (Launcher settings → Appearance).** Off, 10% (the default), 30%, 50% or 100%: how much of the glass surfaces' tint is taken away, so more of the frosted wallpaper shows through the dock, tabs, Quick Settings, panels and settings. Off is the look before 2.6.5. Over HDMI (where nothing frosted lies behind) at least 60% of the tint stays, for contrast.

**Screen glass (Launcher settings → Appearance).** Off, 10 %, 30 % (the default), 50 % or 100 %. Over other apps and HDMI, Quick Settings and the input picker (and the panels opened from them) show a blurred picture of the screen behind them, as the picker alone did before; 30 % is the picker's look until now. The picture takes about 0.25 s to take, so with Screen glass on Quick Settings appears that much later; Off is the fastest.

**Faster and smoother on the TV.** Quick Settings shows its last values on its first frame and the input picker appears at once over HDMI (it waited 650 ms before). First-second frame rates over HDMI depend on what the input shows: 51–58 fps for Quick Settings and 56 fps for the picker with a light picture (were 25–33 and 8), 24–36 and 38–40 with the PC busy on HDMI 3; in the launcher Quick Settings slides and fades in 0.24 s. aurorad uses less memory (37 MB instead of 52 MB) with two glibc memory pools, and the catalogs save their title index at most every 3 s, drop blurs that had nothing to blur and scroll their pages and shelves as GPU layers. Measurements: [verification/2.6.5.md](verification/2.6.5.md).

**Launcher settings (Sidebar).** ▲ ▼ stay in their column, ▶ enters the first setting of a category, Power has its own pane, the wheel moves the focus, switches slide, the type is larger, the focused row's shadow is no longer cut and the pane fades on a category change.

# Aurora 2.6.4

**Wi-Fi switch in Quick Settings.** Quick Settings → Wi-Fi now has a switch across from the title that turns Wi-Fi on and off. On, the TV rejoins its saved network by itself (about 2 s on the C4); if it has not after 15 s, Aurora asks it to join the network it was on. Focus opens on the network list (Up reaches the switch), so one stray OK cannot cut the TV's only connection. The tile says **Wi-Fi off** while it is off.

**Anime player: Server 1, Server 2.** The provider's HD-1 / HD-2 are shown as Server 1 / Server 2 in the control bar, player settings and messages.

**No −10 / +10 / +30 buttons.** Both players' control bars lost the jump buttons. Left and right on the timeline and the remote's rewind / forward keys still jump.

# Aurora 2.6.3

**TV episodes no longer jump to the next one on their own.** The cause, found on the C4: when you jump forward, the video server answers with only a few megabytes, and the TV took that for the end of the episode; watched.cx then opened the next one. Aurora now streams these videos through a small relay on the TV that keeps asking the server for the rest, so jumps keep playing; a guard in Aurora TV Player catches anything that still looks like a false end. See [the checks](verification/2.6.3.md).

**Watched API (TV menu → Settings → Connection).** On (default): the TV menu reads watched.cx's app API, which is faster, and plays direct streams in Aurora's own player when the API gives one. Off: the menu reads the website's pages and plays in Aurora TV Player as before. Either way the other one is the fallback.

**Same way out as Anime.** BACK in a TV episode asks **Leave this episode?** (Stay / Back to episodes). Back to episodes returns to the title's episode list in Aurora with that episode selected; BACK again goes to the TV menu's Home, then to the launcher. Continue watching now keeps the position from Aurora TV Player.

**New title page.** TV titles open on a page after watched.cx: logo, facts, Play/Resume, My list, your rating and Mark as watched, the facts panel, the season's episodes as picture cards, Cast and More like this. The page glides with the remote in one smooth movement. Seasons drop down from the Season button. Hold OK on an episode to rate it. TV menu → Settings → Appearance → Episode layout keeps Classic, List and Grid; **Font** chooses DM Sans (as on watched.cx), Outfit or the launcher's font.

**Anime: next episode.** OK on the Up next card plays the next episode (it used to pause the current one, so the next never started). A pause at the very end also moves on, and a failed lookup is retried once. The Up next card is new: picture, episode, Play now / Cancel and a filling bar; the TV player has the same card. Both players ask **Leave this episode?** with the same card.

**Launcher settings.** Switches no longer print "On" / "Off" under the knob.
# Aurora 2.6.2

Integrated ReWatched keeps direct video in its existing controls. Hosted movie and episode playback now uses Aurora TV Player, a hidden component bundled with Aurora. It opens the provider’s own player at watched.cx without launching LG Browser. Website shortcuts and Live TV still use the browser.

The player has its own webOS storage. Phone approval from a different browser or app may not carry over. Sign in once in the new player when prompted. Watched controls session expiry and can require another confirmation. Aurora does not copy credentials or change that expiry.

# Aurora 2.6.1

Launcher settings → TV & streaming now contains both TV tab and Anime tab. Each independently chooses Integrated or the corresponding standalone app. Watched 26 has been removed from the choices. Its saved selection falls back to integrated ReWatched.

# Aurora 2.6.0

Choose **Launcher settings → TV & streaming → TV tab** for ReWatched or **Launcher settings → Anime → Anime tab** for ReAnime. Each tab defaults to **Integrated** unless a choice was already saved. Select the corresponding **app** to use its separate library. TV also keeps Watched 26, Browser and Live TV. The C4 blocks LG Live TV. Both tabs can be hidden under Home → Header tabs.

Both menus run inside Aurora without installing either app. Aurora Liquid Glass uses the launcher’s font, glass tint and wallpaper when available. Use Back to leave a title or return to the launcher. The More shortcuts moved into Settings → Browse. Press Green briefly for controls or hold for 650 ms to toggle player settings. Hold OK on a title and choose **Remove from Continue watching/Recently watched** to clear both lists and its resume point. My list stays intact.

The YouTube icon is bundled. Catalog reads run in a worker, and shelf navigation avoids measuring the whole page on each horizontal move.

Watched requires a top-level window for its hosted player. Aurora opens that page in the TV browser when direct video is unavailable. The website controls hosted playback. Green works in Aurora’s direct player and ReAnime’s episode controls. ReAnime’s provider-specific gear still requires the pointer.

The C4 installer reported success for Aurora 2.6.0, ReAnime 1.0.9 and ReWatched 1.0.3. HDMI 3 stayed selected. All 122 Aurora tests and 25 tests per standalone app passed locally. No device or emulator testing of this release was performed.

# Aurora 2.5.9

- Quick Settings over HDMI and other apps opens directly into position and hides without waiting for a slide. Home skips delayed animations.
- Added an optional, reversible block for repeated starts of LG's legacy DVB tuner service. Enabled on this C4 only. This may disable channel listings or recordings. [Verification and undo](verification/2.5.9.md).

## Earlier releases

# Aurora 2.5.8

- Quick Settings can reuse its page after dismissal over HDMI and other apps. The C4 can prepare the page in the background while HDMI is active and memory is available.
- Picture and network reads wait until the drawer finishes opening so TV service calls do not compete with the slide.

# Aurora 2.5.7

- Quick Settings opens over HDMI and other apps without waiting for a screenshot. The panel uses the chosen tint there. Home retains its wallpaper blur.
- The drawer slides in over 140 ms and out over 100 ms. Pressing Settings again from Picture closes the panel and the drawer together.
- Home and Quick Settings recover from damaged cached profiles. A failed background update can no longer block the next drawer update.
- Home does less work when indexing apps, focusing the first tile and saving icon previews.

# Aurora 2.5.6

- System settings and the version popup show the version from the installed package.
- Home requests apps immediately and can show saved dock icons while the TV services start. The launcher loads 23% fewer bytes of HTML, CSS and JavaScript up front.
- Quick Settings starts reading picture and network state when it opens. The drawer defers expensive drawing until the slide finishes. A second press can reverse the slide without losing focus.
- Apps, wallpapers and the dock reuse existing tiles. The settings editor loads on demand. PC library requests share results for up to 30 seconds, and solo fireworks stop rendering during quiet gaps.
- Watched 26 remains the default TV tab. Browser and Live TV remain available in Launcher settings.

Deployed to the C4 on December 13 with HDMI 3 left in front. The [physical C4 checks](https://github.com/Kurrokin/aurora-tv-os/blob/v2.5.6/docs/verification/2.5.6.md) include 67 passing tests and measurements in a background WebAppMgr frame. Full restart time and visible animation smoothness still require a live check.

# Aurora 2.5.5

- **TV submenu removed; the TV tab opens the browser, or Live TV by choice** (2026-12-12, the owner's request). The TV tab opens watched.cx in
  LG's web browser. The TV submenu, the Watched player, the standalone Watched app, the Watched relay and the TV tab's app and
  PlxNative modes are gone from the code and the TV, and the TV tab's Streaming theme setting with them. Settings that no longer exist
  are dropped at start. Later the same day the TV tab got a choice in Launcher settings > TV & streaming > **TV tab**: Browser (the default) or Live TV. The C4 stays on Browser, and Live TV is blocked there. A new TV submenu is planned. Evidence: docs/verification/2.5.5.md, "TV submenu removed".
- **Launcher settings pages, four designs**: every settings page (Appearance, Home & header, Quick Settings and the rest) comes in
  **Split view** (the default: the category on the left, its settings in named groups on the right, each with a line that says
  what it does), **Tiles**, **Sidebar** (every category down the left) or **Classic** (the look before 2.5.5). Choose in
  Launcher settings > Appearance > **Settings pages**. On / Off settings are drawn as switches. The main Launcher settings list
  is unchanged.
- **Remote buttons picture**: redrawn after the owner's own remote: power, 1–9, LIST / 0 (Quick Access) / AD/SAP, the volume and
  channel rockers with mute and the microphone, Home and Input, the wheel, BACK and Settings, the four colour keys, and NETFLIX,
  Apps, Disney+, VIVO go, LG Channels and alexa. **Apps** and **••• (AD/SAP)** can now be remapped too. Every button's code
  was checked with the owner's remote: LIST sends 362, ••• 994, Apps 1038 and VIVO go 1083.
- **PC player: Next episode** in the player bar for the episodes Aurora groups from file names in the Torrents library (Plex keeps
  those files as films with no next episode). Next plays the following file straight away; the PC player stays open in between.
- **PC player checks**: the "failed" check of 2.5.3 was an upstream self-test that prints a failure on purpose; the run passed.
- **SSH not reachable** (reproduced 2026-12-12: the TV stayed on Wi-Fi but the PC could not reach it for five minutes): every 15 s the
  TV now pings its router and announces its address, and logs `LAN: router … answers / does not answer`.
- **Remote picture**: the channel ▲ ▼ arrows are drawn (the TV's fonts lacked the characters used before).
- **Sidebar design** now replaces the main Launcher settings menu too (hold OK on a category to move it).
- **Quick Settings** is as in 2.5.4: the faster and smoother attempts of this release were taken back at the owner's request.
- **Theme name**: the saved theme "Default" is now called **Default**.
- **After a restart**: Aurora is steady at about 58 s instead of 101 s; it was closed and reopened four times while the TV started.
- **Deploy** goes ahead with Aurora on screen and reopens it.

Evidence: docs/verification/2.5.5.md.

# Aurora 2.5.4

- **PC player**: when a film ends and nothing is in front, Aurora opens its PC submenu instead of staying black. An input in front
  makes Aurora wait for the player to quit first.
- **Screensaver after a pause**: moving the pointer no longer restarts the wait. New setting **After a title is paused** (15 s to 10 min,
  or the same as the screensaver delay). BACK while the screensaver is up only ends it.
- **Launcher settings**: one **Power** entry with Restart the TV and Turn off the TV. Hold OK on a category to move it (Reorder
  categories removed).
- **Picture mode**: the name follows the preset you chose. **Show all presets** lists every kind of picture; presets can be hidden.
- **Remote buttons**: a picture of the remote. Hover a button to see what it does; OK changes it (the TV's own, nothing, or an Aurora action).
- **Pixel Cleaning**: the quick-menu hint shows when it last completed.
- **Logs**: `logs/aurorad.log` on the TV keeps the power, network and SSH lines across restarts. `tools/wake-tv.ps1` wakes a TV in
  standby from `deploy.ps1`.

Evidence: docs/verification/2.5.4.md. Not verified there: the SSH failure itself, a pause with the remote held, other apps than the
PC player, Wake-on-LAN on the C4, a real press on a remapped button, and Dolby Vision on screen.

# Aurora 2.5.3

- **Turn off the TV** in Launcher settings, next to Restart: every open app (the browser, the PC player, streaming apps)
  is closed first, so nothing is left running.
- **Remote buttons** in Launcher settings: Aurora's button layout on or off, all at once or one button at a time, and each
  button says what Aurora makes it do. Off gives the button back to the TV.
- **Send a report to GitHub** (Launcher settings > System), and a report by itself after the TV restarted from a kernel
  fault. Reports are cleaned for the public repository (addresses, titles, keys removed).
- **Caps key** on the launcher keyboard (picture preset names).
- **Updater** reads releases without a token now that the repository is public.
- **PC player**: a film started from Aurora's PC submenu goes back there when it ends, and the screen stays black between
  Aurora and the film (no PC player Home in between).
- **Since 2.5.0**: Quick Settings over the TV submenu, the screensaver keeps the screen and starts 15 s after a pause,
  Watch on watched.cx, a memory guard against the out-of-memory restarts, captions through the backend, a 1920x1080
  wallpaper copy, a faster cold start (about 42 s).

Checks on the LG C4 are in docs/verification/ and TASKS.md.
