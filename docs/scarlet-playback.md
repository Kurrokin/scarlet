# Native TV video preview

Open the native TV catalog, choose Settings and enable Native video (preview). Leave autoplay on. Disable the switch to keep every title in the shared player. No installation step enables native video automatically.

## Choosing a player

Scarlet asks the existing TV service for the selected title, season and episode. Only progressive video served by the local relay can reach the native adapter. It needs a ready history snapshot and a matching title. Anime, hosted pages, external subtitle tracks, unsupported streams and unresolved history use the shared player. Closing the loading screen invalidates the pending request. A late response cannot open another player.

The ARMv7 shell owns the SDL window and draws the controls with GLES. The media worker in [ums.rs](../scarlet/src/ums.rs) talks to the TV's media services. The separate AArch64 worker processes images. The shared launcher retains authentication and the provider UI.

## Controls

- Press OK to pause or resume. Left and Right seek. Down moves focus to the transport buttons.
- Press Green to hide the controls and suppress pointer motion. Hold Green for 650 ms to toggle the wheel. Use the wheel to change the seek interval, toggle automatic advance or switch to the full player.
- In the wheel, use Left, Right or OK on Quality, Soundtrack and Video server. Options come from the local relay. Apply & return commits a source change. Back discards that selection. A source change requests the current timestamp and preserves a paused state. The Playback bar preference controls the server and soundtrack labels.
- Back cancels opening, closes the wheel or cancels a visible countdown. During ordinary playback it offers Stay and Back to episodes. Stay preserves a user pause.
- Quick Settings and Inputs open over the player. A second press closes the same drawer.

History uses seconds on the service and milliseconds in the player. The player attempts a checkpoint every 15 seconds and on exit. If a write is pending, the latest position waits for the reply and uses the acknowledged revision. A saved position in the final 20 seconds starts a replay from the beginning.

## Verification boundary

The C4 diagnostics use an offscreen framebuffer and simulated player events. They do not export a video window, request a real decoder or prove audio and video synchronization. See the [test list](../TASKS.md) before enabling by default. Keep the shared player installed.

The webOS interface work used the [PlxNative v0.10.1 source](https://github.com/plxnative/plx-native/tree/v0.10.1) as a reference for URI messages and video plane handling. Scarlet uses its own Rust adapter. The platform libraries stay on the TV.
