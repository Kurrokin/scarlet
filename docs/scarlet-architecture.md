# Scarlet architecture: Rust, 64-bit and the GPU

Status 2026-12-24 (Scarlet 0.6.0 final, service 3.1.0): the service is `scarletd` (Rust, 64-bit), installed; aurorad (Node) is the fallback. Migration steps 2 and 3 are done. Status 2026-12-23: the Magic Remote (`scarlet/src/magic.rs`), Blue Crimson drawing (`crimson.rs`, `crimson_pages.rs`), the first layout Tempest (`tempest.rs`), tints (`tints.rs`), native TV settings (`tv_settings.rs`), kept places (`places.rs`), the system panels (`system.rs`) and the settings with their layouts and themes (`settings.rs` with `scarlet/assets/settings.json`) are in Rust. Scarlet's own web player (`scarlet/player/`) is its only web page, used for hosted episodes. The settings bridge (`tv/scarlet.js`), Bluetooth, the GREEN hold and the TV backend (`tv/`, Node) stay in Node for now.

The owner's direction (2026-12-21): Scarlet exists to leave Chromium. Build everything that can be Rust in Rust, run what can be
64-bit as 64-bit, and draw what can run on the GPU with OpenGL ES, so every screen holds 60 FPS. Keep webOS itself for system
controls and application management.

## What runs on the TV, read on 2026-12-24 (Scarlet 0.6.0, service 3.1.0)

| Part | Language and target | Where | Size or note |
|---|---|---|---|
| Launcher (`com.aurora.scarlet/scarlet`) and the resident panel (`aurora/panel/scarlet-panel`, the same 3.1 MB program) | Rust, 32-bit ARM, drawn by the GPU with OpenGL ES | the screen | about 47 and 41 MB resident. 32-bit because the C4's SDL2, GLES, EGL, Wayland and luna libraries are 32-bit only. |
| Picture decoding and scaling (`scarlet-images`) | Rust, 64-bit AArch64, static | a worker program, two copies | 0.9 MB |
| PC player (Plyn 0.11.0, `com.aurora.pcplayer`) | Native, 32-bit, not ours to rewrite here | its own FFmpeg and libass | 32-bit because it needs the TV's video libraries |
| Service (`scarletd`: settings, apps, inputs, privacy, Plex, catalogs, relay, Home) | Rust, 64-bit AArch64, static musl; 3.9 MB; TLS in Rust (rustls and graviola) | while Scarlet is Home; `tv/init.d/aurora` starts it | 2 to 8 MB resident (about 17 MB for a moment when a new 4K wallpaper is copied). Installed 2026-12-24 (service 3.0.0). |
| Fallback service (`aurorad.js`) | JavaScript on Node, 32-bit (`/usr/bin/node`) | while Aurora is Home; stand-in when `scarletd` ends three times in a row within 60 s of its start (marker `/tmp/scarletd-failed`) | about 47 MB |
| Hosted provider pages and episodes | Chromium (LG's WebAppMgr), 32-bit | `com.aurora.scarlet.player`, `com.aurora.tvplayer` | a provider's page must run here. YouTube is LG's app. |
| Aurora's `com.aurora.launcher` and `com.aurora.cc` | Chromium and JavaScript (old launcher) | installed as the fallback, not running | |

Service 3.6.0 (not yet on the TV): the settings of the TV go through one store (`tvset.rs`) for both menus; the live signal is a long question that holds subscriptions only while it is open (`signal.rs`); Wi-Fi joins, forgets and sets addresses (`wifi.rs`). Routes: see `scarletd/README.md`.

Luna calls: `scarletd` calls webOS through `luna-send` (a process), not through `libluna-service2` linked into Rust, as the 2026-12-21 plan had. Left out on purpose: `/media`, `/tvplayer/last`, `/launcher-event`, `/plex/play`, `/plex/subtitle`, `/plex/progress` and Aurora's launcher pages.

The table below is the plan of 2026-12-21, kept as history.

| Layer | Today | Target | Expected benefit |
|---|---|---|---|
| Launcher UI, menus, catalogs, settings, Quick Settings | Rust + SDL2 + GLES2 (`scarlet`, ARMv7) | Same; remaining shared screens moved in | Very high (no Chromium compositing) |
| Animations, scrolling, glass, blur | GLES shaders (`ui.frag`, `blur.frag`), batched geometry | All motion on the GPU, no per-frame uploads | High |
| Image decoding, resizing, avatars | Rust AArch64 worker (`scarlet-images`, static musl) with ARMv7 fallback | Same, plus a disk cache of decoded tiles | High |
| Backend services (aurorad: settings, apps, inputs, privacy, Plex, catalogs, relay) | Node 20, 32-bit ARM (`/usr/bin/node`), about 37 MB resident | Rust AArch64 static musl daemon, module by module, same HTTP API on 127.0.0.1:7777 | High (memory, start time, no GC pauses) |
| Catalog processing (page parsing, indexes, search) | Node (`catalog-*.js`, `catalog-worker.js`) | Rust AArch64 | Moderate |
| Video playback | webOS media pipeline (Luna/UMS) under GLES controls | Same (hardware decoder) | n/a |
| System control (power, inputs, picture, apps, SAM, settings service) | Luna calls from Node | Luna calls from Rust (`libluna-service2` already linked) | Keeps webOS integration |
| Hosted provider pages (watched.cx, flixcloud) | Chromium (Aurora TV Player, catalog iframes) | Chromium only where a provider page must run | Unavoidable for hosted players |

## What decides 32-bit or 64-bit on the C4

The kernel is AArch64 (`uname -m`), but LG's userland is 32-bit ARM: SDL2, GLES2, EGL, Wayland, libcurl and luna-service2 in the
sysroot are ARMv7 only. So:

- **The graphics process stays ARMv7** (`scarlet`, linked against the C4's own SDL/GLES). A 64-bit GPU process would need its own
  64-bit graphics stack, which the TV does not have.
- **Everything without a C4 library dependency runs AArch64**, statically linked with musl: the image worker today, and the
  backend daemon, catalog processing and caches next. They talk to the shell over pipes or the local HTTP API.
- **Luna from 64-bit**: luna-service2 is 32-bit only, so a 64-bit daemon reaches Luna through `luna-send` (as aurorad does now) or a
  tiny ARMv7 Luna bridge process; measure both before choosing.

## Measurements behind the order (C4, 2026-12-21, HDMI 3 in front, read-only)

- 1,971 MB RAM, 178 MB free, 470 of 600 MB swap in use, 517 MB available; load average about 13.
- Aurora's web launcher renderer 79 MB resident, the overlay renderer 28 MB, the Node backend 37 MB (32-bit Node).
- `GET /privacy` took 3.3–5.4 s with sequential Luna calls (now parallel).
- Catalog parsing in Node, real anime pages, on the C4 (2026-12-21): home 395 KB 22 ms the first time and 7 ms after, search 324 KB
  4 ms and 3 ms, schedule 400 KB 2 ms and 0.5 ms, all on a worker thread that ends after 30 s. The wait a viewer sees is the network,
  so porting the parsers alone gains nothing visible.
- A Rust daemon that runs beside aurorad costs memory until Node is gone. The gain (about 40 MB resident, no GC pauses, faster start)
  arrives only when `scarletd` can replace aurorad, so it is built and tested module by module off the TV and installed when complete.

## Migration order

0. **Round of 2026-12-23: Scarlet 0.3.0 and Aurora 2.8.0 (the deploy result is in [HANDOFF.md](../HANDOFF.md)).** Aurora and Scarlet are separate programs; Home is chosen on the PC (`tools/home-launcher.ps1`). Catalogs and title pages are native; hosted episodes play in `scarlet/player/`. The settings and their layouts and themes per part are in `settings.rs`; the Fast panels setting, the native previews and the `crimson` setting are retired. Tempest is the first new layout. The round's facts are in [docs/verification/round-2026-12-23.md](verification/round-2026-12-23.md).

1. **Deployed 2026-12-21 as Scarlet 0.2.0 (critic gate 9.5 not passed; Home switch not yet tried on screen):** native privacy (Glasshouse) screens, profile editing, dialogs and name typing in the Rust
   shell (`dialog.rs`, `typing.rs`: weather place, preset names, report, restart, turn off, appearance reset); Scarlet as a selectable Home
   with a switch back to Aurora (Launcher settings → System → Home launcher). Remaining web hand-offs in native screens: PC player settings, Open PC player, Update launcher, Wi-Fi, the
   drawer's restartTv and the Plex view.
2. **Done 2026-12-24 (service 3.0.0): Rust backend daemon (`scarletd`, AArch64 static musl)**, installed and running on the TV with 62 of 62 unit tests on the TV and its answers compared with aurorad's (`scarletd/build.sh --compare`). Earlier note: it had read-only GET endpoints and no unit tests. Built with aurorad's HTTP API, compared with aurorad's
   answers on the C4 (read-only) before it is installed: settings, apps, inputs, status and privacy reads first, then the writes, then
   BACK, the input hook and the overlay (RULES.md 7). It replaces Node in one step, with aurorad kept as the fallback.
3. **Done 2026-12-24 (owner's note): catalog processing in Rust** (page parsing, the 1,400-title index, search, schedule).
4. **Native playback paths** for hosted TV and Anime where a direct stream exists; the provider page stays only as a fallback.
5. **Native HDMI overlay**: done on the C4 on 2026-12-22 for Quick Settings, the input picker and Recently opened, as a native panel process (`scarlet-panel`, see [native panels](scarlet-panel.md)). Screen glass levels 10, 50 and 100 % and Midnight over HDMI 3 are still open.
6. Retire the web launcher and overlay from the Scarlet kit when every screen is native and measured at 60 FPS.

Every step is reviewed by `coder-2.0` and `layouter-2.0` (9.5 or better), measured on the C4 (frame times, memory, start time) and keeps the
shared path as a fallback until its replacement passes.
