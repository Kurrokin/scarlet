# Scarlet 0.1 for the LG C4

The shared Anime player includes the Edit tab. Its visibility and order settings persist on this TV. The native TV preview supports season handoff and subtitle timing in 0.1 second steps. See the root task list for the remaining live checks.

**Native video preview** is available under TV → Settings in the native catalog. It is off by default. Compatible progressive streams use webOS media playback with GLES controls. Native video accepts external UTF-8 WebVTT and SRT subtitles. Hosted pages, unsupported sources and startup failures use the shared player. Anime keeps its hosted player. See [the implementation notes](https://github.com/Kurrokin/scarlet/blob/main/docs/scarlet-playback.md) for the test boundary.

This is a development preview. Keep Aurora as the Home target. See HANDOFF.md for the current C4 state.

Choose **Launcher settings → Appearance → Overall theme → Midnight** for the dark background and opaque panels. The original TV and Anime palettes remain available independently. Open the matching shared launcher once so it can copy display and playback preferences into the native bridge. Per-catalog choices remain in local storage. The remote keyboard, My list, saved progress and most catalog preferences run in the native preview. The shared player remains the default.

For timing builds only, run `node build.cjs --frame-meter`. The separate scarlet-meter executable drives Home with the Quick Settings drawer, TV, Anime, Settings, a title page and the PC library, in that order. Each page has a five-second warmup and then 30 seconds of continuous SDL swaps, with a key every 250 ms. It writes `/tmp/scarlet-meter.txt` on the TV (`/tmp/scarlet-meter.last` limits the pages run; panel openings go to `/tmp/scarlet-panel.txt`): layout, theme and font, the page openings in the first five seconds, and each late frame with its uptime, processor time, update time and new letters. The build draws each frame twice, so its processor times are higher than in normal use. Keep the C4 active throughout and discard interrupted runs. This executable is excluded from both kits. Use it only during an approved testing window.

## Choosing the interface

- The **shared build** uses Aurora's original webOS launcher, overlay and TV player with their existing IDs. It keeps the same artwork, style sheets, full menus and settings. TV and Anime share a frame scheduler. Apps and Wallpapers retarget the existing scroll animation when arrows repeat.
- The **native preview** adds com.aurora.scarlet. Rust and OpenGL ES draw Home, Apps, the themed PC library, Wallpapers, Inputs, Recently opened, Quick Settings, Launcher settings and TV settings. Hold OK for 550 ms on a shortcut to edit it. Choose profiles, clock zones, header tabs, drawer shortcuts, wallpaper rotation, picture presets, volume, sleep time and screensaver speed from the native menus. The eight profile pictures come from the TV’s own emoji font. The Home switch is available in Launcher settings when the native application is present. The TV settings navigation switch is under Appearance.
- The PC tab honors the PC appearance switch. The native player opens directly in player mode. The previous layout uses the six themed grids, library ordering and names, paginated posters and episode queues. Moving away from a selection cancels its pending action.
- The Anime settings wheel opens a launcher panel that handles Done, Back and another hold. Both Pixel Cleaning shortcuts offer Now, Later at power-off and Cancel with Cancel focused.
- Home and the drawer use the same weather symbols as Aurora. TV and Anime use green to put the pointer to sleep. Tap during playback to toggle controls, or hold for 650 ms for the player settings. A hidden timeline cannot reopen on pointer movement alone.
- The complete integrated catalogs remain accessible. Hosted playback, advanced options and system text entry still use Aurora components. External app mode opens the chosen app directly. Developers can force both preview switches with `SCARLET_EXPERIMENTAL_MENUS=1`.
- The graphics process draws fireworks when Scarlet is in front. Quick Settings, the input picker and Recently opened over HDMI and other apps run as a native panel process, `scarlet-panel`, installed in `/media/developer/aurora/panel` and on by default (Launcher settings → Appearance → Fast panels over HDMI and apps). The web overlay is the fallback and still draws the fireworks. See [native panels](https://github.com/Kurrokin/scarlet/blob/main/docs/scarlet-panel.md). Each screensaver launch requires confirmation from the active window.

## Build and packaging

Use Rust with the ARMv7 GNU EABI and AArch64 musl standard libraries, Node, Git Bash or Linux, GNU tar and ar. Set `WEBOS_SDK` to the extracted `arm-webos-linux-gnueabi_sdk-buildroot` from the [webOS toolchain](https://github.com/webosbrew/native-toolchain/releases/tag/webos-d7ed7ee.6). This build uses the GCC 12.2.0 sysroot and the linker from Rust.

```sh
rustup target add armv7-unknown-linux-gnueabi aarch64-unknown-linux-musl
sh scarlet/bundle.sh
node scarlet/build.cjs
sh scarlet/bundle.sh --native-preview
```

The first bundle command needs only Node, Git, tar, ar and a shell. It produces Scarlet-0.1-shared-webOS.tar.gz. The other two commands build the native IPK and Scarlet-0.1-native-preview-webOS.tar.gz. Both archives are in scarlet/dist. Neither command contacts the TV. Keep the IPK with its matching service and launcher. After building both kits, run `sh scarlet/verify-kits.sh` from the repository root to compare the packaged scripts, native binaries, manifest and font notices with the checkout.

Both builds check the 2.6.10 reference in aurora-ui.json. Run node scarlet/verify-ui.cjs to check the shared files and literal tags separately. The 80-glyph icon sheet is generated from Aurora’s launcher and catalog SVG declarations by node scarlet/icons.cjs with @resvg/resvg-wasm 2.6.2 available to Node. Ordinary builds check the generated sheet without requiring that dependency.

## Native catalog preview

In **Launcher settings → TV & streaming**, choose **Integrated** for the tab you want to preview. Then enable **Native TV preview** or **Native Anime preview**. Both switches default to off. The app, browser and Live TV choices keep their existing routes.

**Native catalog filters.** In the native preview, choose Filters on Movies, Shows or Discover. TV supports genre, year and sort order. Anime supports genre, format, season, year, audio and status. Select Show results to apply changes or Reset to clear them. Back leaves changes unapplied. Discover keeps the selection across pages. Schedule groups duplicate listings by title ID, release time and episode.

TV offers Movies and Shows. Anime offers Discover and Schedule. Use the arrows to move across the seven-column grid, OK to open a title and Back to return to the catalog home. Discover has Previous and Next page controls. Select the current tab again to open the full Aurora view with its filters. From the native catalog home, select Home again to open the complete integrated catalog. Select Search to type with the directional pad or pointer. TV searches up to 1,400 saved titles and the mirrored local shelves. Anime uses provider search. The shared TV search also has a persistent browser index. Use Library for My list, Recently watched and New releases. TV also offers My schedule. Use Full library for the complete shared view.

Gallery has category buttons above the grid. In Prime Video use the second row to switch channels. In Apple TV move left from the first card to navigate the sidebar. Watched and Title page place a six-column shelf under the title artwork. Choose Play or Resume for the first playable or saved episode. The episode route carries the selected title, season and episode to Aurora’s player.

Settings offers layouts, theme, title language, audio, subtitles, automatic playback, skipping, supported provider domains and browser fallback. TV also includes font, bar visibility, Anime and Live TV toggles, streaming services and the Watched API. Anime includes News and Community previews. Use All catalog settings for remaining shared actions. Opening a shared catalog once initializes the bridge. Library synchronization needs the matching launcher and service from the same kit.

## Hardware diagnostics

`node scarlet/build.cjs --diagnostics` builds a separate `scarlet-check` executable. Run that diagnostic on the TV in a temporary directory alongside `scarlet-images`, then without the worker. It checks the read-only settings endpoint, image pipeline and routing. Setting `SCARLET_PBUFFER=1` also compiles the GLES shaders and draws into a private 192 × 108 EGL buffer. No window is created. The diagnostic is excluded from the native IPK.

The ARMv7 shell uses the C4's installed SDL2, GLES2 and libcurl. Its AArch64 image worker is statically linked. A failed launch, handshake, pipe or invalid reply switches image processing to the in-process decoder. The C4 passed both modes and the offscreen draw on December 18, 2026. Foreground timing, native window lifecycle, remote behaviour and uninterrupted video require separate on-screen verification.
