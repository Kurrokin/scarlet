# Scarlet 0.1 for the LG C4

This is a development preview. Keep Aurora as the Home target. See HANDOFF.md for the current C4 state.

Choose **Launcher settings → Appearance → Overall theme → Midnight** for the dark background and opaque panels. The original TV and Anime palettes remain available independently. Open the matching shared launcher once so it can copy display and playback preferences into the native bridge. Per-catalog choices remain in local storage. Search, library management, playback and some settings still open the shared components.

For timing builds only, run `node build.cjs --frame-meter`. The separate scarlet-meter executable drives the dock and Quick Settings after a five-second warmup. It measures 30 seconds of continuous SDL swaps. This executable is excluded from both kits. Use it only during an approved testing window.

## Choosing the interface

- The **shared build** uses Aurora's original webOS launcher, overlay and TV player with their existing IDs. It keeps the same artwork, style sheets, full menus and settings. TV and Anime share a frame scheduler. Apps and Wallpapers retarget the existing scroll animation when arrows repeat.
- The **native preview** adds com.aurora.scarlet. Rust and OpenGL ES draw Home, Apps, the themed PC library, Wallpapers, Inputs, Recently opened, Quick Settings, Launcher settings and TV settings. Hold OK for 550 ms on a shortcut to edit it. Choose profiles, clock zones, header tabs, drawer shortcuts, wallpaper rotation, picture presets, volume, sleep time and screensaver speed from the native menus. The eight profile pictures come from the TV’s own emoji font. The Home switch is available in Launcher settings when the native application is present. The TV settings navigation switch is under Appearance.
- The PC tab honors the PC appearance switch. The native player opens directly in player mode. The previous layout uses the six themed grids, library ordering and names, paginated posters and episode queues. Moving away from a selection cancels its pending action.
- The Anime settings wheel opens a launcher panel that handles Done, Back and another hold. Both Pixel Cleaning shortcuts offer Now, Later at power-off and Cancel with Cancel focused.
- Home and the drawer use the same weather symbols as Aurora. TV and Anime use green to put the pointer to sleep. Tap during playback to toggle controls, or hold for 650 ms for the player settings. A hidden timeline cannot reopen on pointer movement alone.
- The complete integrated TV and Anime catalogs, playback, text entry and some advanced settings still use Aurora components. External app mode opens the chosen app directly. Developers can force both preview switches with `SCARLET_EXPERIMENTAL_MENUS=1`.
- The graphics process draws fireworks when Scarlet is in front. Other apps and HDMI keep the existing webOS overlay for Quick Settings, Inputs and fireworks. Each screensaver launch requires confirmation from the active window. No screen image is captured by the native process.

## Build and packaging

Use Rust with the ARMv7 GNU EABI and AArch64 musl standard libraries, Node, Git Bash or Linux, GNU tar and ar. Set `WEBOS_SDK` to the extracted `arm-webos-linux-gnueabi_sdk-buildroot` from the [webOS toolchain](https://github.com/webosbrew/native-toolchain/releases/tag/webos-d7ed7ee.6). This build uses the GCC 12.2.0 sysroot and the linker from Rust.

```sh
rustup target add armv7-unknown-linux-gnueabi aarch64-unknown-linux-musl
sh scarlet/bundle.sh
node scarlet/build.cjs
sh scarlet/bundle.sh --native-preview
```

The first bundle command needs only Node, Git, tar, ar and a shell. It produces Scarlet-0.1-shared-webOS.tar.gz. The other two commands build the native IPK and Scarlet-0.1-native-preview-webOS.tar.gz. Both archives are in scarlet/dist. Neither command contacts the TV. Keep the IPK with its matching service and launcher.

Both builds check the 2.6.8 reference in aurora-ui.json. Run node scarlet/verify-ui.cjs to check the shared files and literal tags separately. The 80-glyph icon sheet is generated from Aurora’s launcher and catalog SVG declarations by node scarlet/icons.cjs with @resvg/resvg-wasm 2.6.2 available to Node. Ordinary builds check the generated sheet without requiring that dependency.

## Native catalog preview

In **Launcher settings → TV & streaming**, choose **Integrated** for the tab you want to preview. Then enable **Native TV preview** or **Native Anime preview**. Both switches default to off. The app, browser and Live TV choices keep their existing routes.

**Native catalog filters.** In the native preview, choose Filters on Movies, Shows or Discover. TV supports genre, year and sort order. Anime supports genre, format, season, year, audio and status. Select Show results to apply changes or Reset to clear them. Back leaves changes unapplied. Discover keeps the selection across pages. Schedule groups duplicate listings by title ID, release time and episode.

TV offers Movies and Shows. Anime offers Discover and Schedule. Use the arrows to move across the seven-column grid, OK to open a title and Back to return to the catalog home. Discover has Previous and Next page controls. Select the current tab again to open the full Aurora view with its filters. From the native catalog home, select Home again to open the complete integrated catalog. Search, Library, Settings and playback continue to use the shared interface.

## Hardware diagnostics

`node scarlet/build.cjs --diagnostics` builds a separate `scarlet-check` executable. Run that diagnostic on the TV in a temporary directory alongside `scarlet-images`, then without the worker. It checks the read-only settings endpoint, image pipeline and routing. Setting `SCARLET_PBUFFER=1` also compiles the GLES shaders and draws into a private 192 × 108 EGL buffer. No window is created. The diagnostic is excluded from the native IPK.

The ARMv7 shell uses the C4's installed SDL2, GLES2 and libcurl. Its AArch64 image worker is statically linked. A failed launch, handshake, pipe or invalid reply switches image processing to the in-process decoder. The C4 passed both modes and the offscreen draw on December 18, 2026. Foreground timing, native window lifecycle, remote behaviour and uninterrupted video require separate on-screen verification.
