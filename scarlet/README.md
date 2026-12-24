# Scarlet for the LG C4

Version 0.6.0 (final; service 3.1.0, Rust). See [README.md](../README.md) for what changed.

Scarlet is a native Home launcher for a rooted webOS TV: Rust and OpenGL ES, no browser. It draws Home, Apps, Wallpapers, PC, TV, Anime, title pages, the settings, Quick Settings, the input picker and Recently opened. Its version is in `appinfo.json`.

It is separate from Aurora, the web launcher in this repository. Neither opens the other. Which one is Home is chosen on the PC:

```powershell
.\tools\home-launcher.ps1              # says which one it is
.\tools\home-launcher.ps1 -To scarlet  # or -To aurora
```

Both use the same service on the TV (`tv/aurorad.js`).

## What is where

| Part | Files |
|---|---|
| Pages, keys, requests | `src/shell.rs`, `controls.rs`, `magic.rs` (Magic Remote), `places.rs` (PC, TV and Anime keep their place) |
| Drawing | `src/render.rs`, `gl.rs`, `ui.frag`; Home `home.rs`; Quick Settings `drawer.rs`, `quick.rs` |
| Looks | `crimson.rs` and `crimson_pages.rs` (Blue Crimson), `tempest.rs` (Tempest), `tints.rs`. Every part has a layout and a theme of its own |
| Settings | `src/settings.rs`: which pages and rows there are. `assets/settings.json`: their names, lines and icons. `preferences.rs` draws them |
| Quick Settings' buttons | `assets/drawer.json` |
| Panels over HDMI and apps | `src/panel.rs`, `surface.rs`, started by the service while Scarlet is Home ([details](../docs/scarlet-panel.md)) |
| Playback | `src/player.rs`, `ums.rs` for direct streams ([details](../docs/scarlet-playback.md)). Episodes that only play in a page of their own use the web player in `player/` (`com.aurora.scarlet.player`) |
| Pictures | `src/bin` and `pipeline.rs`: `scarlet-images`, a 64-bit helper process. Without it the shell decodes them itself |

The shell is 32-bit because the TV's SDL2, GLES and luna libraries are.

## Build

Needed: Rust with the ARMv7 GNU EABI and AArch64 musl standard libraries, Node, Git Bash or Linux, GNU tar and ar. `WEBOS_SDK` is the extracted `arm-webos-linux-gnueabi_sdk-buildroot` of the [webOS toolchain](https://github.com/webosbrew/native-toolchain/releases/tag/webos-d7ed7ee.6) (GCC 12.2.0 sysroot; the linker is Rust's).

```sh
rustup target add armv7-unknown-linux-gnueabi aarch64-unknown-linux-musl
node scarlet/build.cjs      # both programs at the same time, then the packages in scarlet/dist
sh build.sh                 # takes them along in dist/ for the deploy
```

`sh scarlet/bundle.sh` and `sh scarlet/bundle.sh --native-preview` make kits to carry elsewhere; `sh scarlet/verify-kits.sh` compares them with the checkout. No build contacts the TV.

The icon sheet (`assets/icons.png`, `src/icons.rs`) is made by `node scarlet/icons.cjs`, which needs `@resvg/resvg-wasm` 2.6.2. Ordinary builds only check it.

## Checks on the TV

`node scarlet/build.cjs --diagnostics` builds `scarlet-check`, which is in no package. Run it on the TV in a temporary folder beside `scarlet-images`, one run at a time:

- `SCARLET_PBUFFER=1 ./scarlet-check` runs every check offscreen. No window is made and nothing on the TV is changed.
- With `SCARLET_SHOTS=<folder>` it draws pictures at full size instead. `SCARLET_CRIMSON=bc`, `scarlet`, `liquid`, `midnight` or `tempest` draws one look, `SCARLET_PAGES=own-l`, `own-t` or `other` the settings.

`node scarlet/build.cjs --frame-meter` builds `scarlet-meter`, which measures frame times on the screen: Home with Quick Settings, TV, Anime, Settings, a title page and PC, 30 seconds each after 5 seconds of warm-up. It writes `/tmp/scarlet-meter.txt`. It takes the screen, so only use it when the owner agreed.
