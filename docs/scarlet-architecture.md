# Scarlet architecture: Rust, 64-bit and the GPU

The owner's direction (2026-12-21): Scarlet exists to leave Chromium. Build everything that can be Rust in Rust, run what can be
64-bit as 64-bit, and draw what can run on the GPU with OpenGL ES, so every screen holds 60 FPS. Keep webOS itself for system
controls and application management.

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

## Migration order

1. **In review (needs 9.5 and C4 frame times):** native privacy (Glasshouse) screens and native profile editing in the Rust shell; Scarlet as a
   selectable Home with a switch back to Aurora. Remaining web hand-offs in native screens: the `advanced(...)` rows (Restore default
   appearance, Weather location, Search and Cinema Mode, PC player settings, Open PC player, Update launcher, Send a report, Restart the
   TV), Wi-Fi, picture preset Rename and Add (`scarlet/src/drawer.rs:492`, `scarlet/src/picture.rs:116`), drawer restartTv and the Plex view.
2. **Rust backend daemon (`scarletd`, AArch64 static musl)** beside aurorad, taking endpoints over one module at a time behind the
   same paths: first the read-heavy ones the native shell polls (`/settings`, `/apps`, `/inputs`, `/status`, `/privacy`), then
   writes. aurorad keeps BACK, the input hook and the overlay until each replacement is verified (RULES.md 7).
3. **Catalog processing in Rust** (page parsing, the 1,400-title index, search, schedule).
4. **Native playback paths** for hosted TV and Anime where a direct stream exists; the provider page stays only as a fallback.
5. **Native HDMI overlay** (the optional panel) once its transparency and compositor behaviour are verified on the C4.
6. Retire the web launcher and overlay from the Scarlet kit when every screen is native and measured at 60 FPS.

Every step is reviewed by `coder` and `layouter` (9.5 or better), measured on the C4 (frame times, memory, start time) and keeps the
shared path as a fallback until its replacement passes.
