# Native TV video preview

Scarlet 0.8.0 (2026-12-25): the coloured-button rules of the release (Red bar, Green subtitles, Yellow list, Blue settings; held and very long presses) are written for the TV and Anime players and the streaming apps. The Controls list below was not re-checked for 0.8.0; see [release notes](release-notes.md).

Open the native TV catalog, choose Settings and enable Native video (preview). Leave autoplay on. Disable the switch to keep every title in the shared player. No installation step enables native video automatically.

## Choosing a player

Scarlet asks the existing TV service for the selected title, season and episode. Only progressive video served by the local relay can reach the native adapter. It needs a ready history snapshot and a matching title. Anime, hosted pages, unsupported track addresses, unsupported streams and unresolved history use the shared player. Closing the loading screen invalidates the pending request. A late response cannot open another player.

The ARMv7 shell owns the SDL window and draws the controls with GLES. The media worker in [ums.rs](../scarlet/src/ums.rs) talks to the TV's media services. The separate AArch64 worker processes images. The shared launcher retains authentication and the provider UI.

## Controls

- Press OK to pause or resume. The first arrow on a hidden bar reveals Play/Pause. Up moves to the timeline where Left and Right seek. Down returns to the transport buttons.
- Press Green to hide the controls and suppress pointer motion. Hold Green for 650 ms to toggle the wheel. Use the wheel to change the seek interval, toggle automatic advance or switch to the full player.
- In the wheel, use Left, Right or OK on Quality, Soundtrack and Video server. Options come from the local relay. Apply & return commits a source change. Back discards that selection. A source change requests the current timestamp and preserves a paused state. If the switch fails while paused, Scarlet returns to the title with a retry message. It will never automatically start the shared player with sound in that case. The Playback bar preference controls the server and soundtrack labels.
- Blue toggles a downloaded or preferred subtitle track. Yellow switches between English and Japanese sources when separate labeled streams are available. Embedded audio tracks still need the full player. The wheel can select other tracks and change subtitle size. Under Subtitle timing use Left and Right for 100 ms steps up to ten seconds in either direction. OK resets the offset. Unsupported or failed captions show as unavailable. Choose Full player for additional subtitle controls.
- Auto next season can be changed independently of Auto next episode. Numbered seasons are validated against the current title before advancing. Up Next shows episode art, Play now and Cancel during the last 15 seconds. OK from the timeline advances immediately. Back cancels opening, closes the wheel or cancels a visible countdown. During ordinary playback it offers Stay and Back to episodes. Stay preserves a user pause.
- Quick Settings and Inputs open over the player. A second press closes the same drawer.

History uses seconds on the service and milliseconds in the player. The player attempts a checkpoint every 15 seconds and on exit. If a write is pending, the latest position waits for the reply and uses the acknowledged revision. A saved position in the final 20 seconds starts a replay from the beginning.

## Subtitles and idle handling

The service gives each provider track a temporary local handle. The relay validates HTTPS destinations and resolves public addresses on every hop. The worker downloads only the selected local track. UTF-8 WebVTT and SubRip timestamps are parsed in milliseconds. The parser accepts files up to 2 MiB and 16,000 cues. Caption rendering shows up to three lines. A monotonic clock advances at most 1.5 seconds between player reports and wakes the renderer at cue boundaries. Resume history uses reported time only. It ignores style and positioning directives. Availability of non-Latin glyphs depends on the bundled fonts. The last successful track stays in memory for the current episode. A delayed download cannot change a later selection.

The player reports activity at most once every three seconds when playback advances. The service accepts it only with Scarlet in front and the screen saver inactive. Pausing stops the signal. Holding Back opens the native Recently opened menu when the service has an active, compatible Scarlet listener.

## Verification boundary

The C4 diagnostics use an offscreen framebuffer and simulated player events. They do not export a video window, request a real decoder or prove audio and video synchronization. See the [test list](../TASKS.md) before enabling by default. Keep the shared player installed.

The webOS interface work used the [PlxNative v0.10.1 source](https://github.com/plxnative/plx-native/tree/v0.10.1) as a reference for URI messages and video plane handling. Scarlet uses its own Rust adapter. The platform libraries stay on the TV.
