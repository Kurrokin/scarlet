# Scarlet 0.1 · C4 checks · 2026-12-17

The C4 initially ran Aurora 2.6.7. After the offscreen checks, Scarlet 0.1.0 and matching Aurora companion packages were installed over SSH. The native launcher did not open during the installation. HDMI 3 remained selected. No emulator or PC browser was used.

## Results

| Check | Result |
| --- | --- |
| C4 libraries | The kernel reports aarch64. The installed SDL2, GLES2 and libcurl libraries have ELF class 1, meaning 32-bit. The C4 loader resolved the ARMv7 shell's dependencies. |
| Worker | The static ELF64 AArch64 executable decoded the test icon to 48 × 48 RGBA. The Rust client completed its handshake with the worker. |
| Fallback | Ran the same headless checks again with the worker file absent. Both paths matched the built-in 40 × 40 icon decoder byte for byte. WebP decoding, invalid input rejection, font rasterization and the read-only settings request passed. |
| GPU | The C4 created a private 192 × 108 EGL pixel buffer. Both shaders linked, the two-pass wallpaper blur and text atlas drew, and the expected red centre pixel was read back from the buffer. No window surface or swap was used. |
| Views | The diagnostic drew Home, Apps, TV and Anime rows, Quick Settings, Inputs, recent apps, episode selection and both settings menus using test data. It checked scroll movement on both axes, focus restoration and Back. No GL errors occurred. |
| JavaScript | Syntax checks passed for all changed JavaScript files. The C4 ran 162 tests serially with 162 passes and no skips. New checks cover foreground shortcut delivery, listener cleanup, catalog routing and Home fallback. |
| Packaging | Rust formatting and ARM compilation passed. The IPK includes executable ARMv7 and AArch64 files, the native manifest and license notices. The deployment archive contains the IPK, matching Aurora packages and local service. |

## Deployment

webOS reported Scarlet 0.1 as a native app. Both installed binaries, the launcher entry script and the service matched the build by SHA-256. The saved settings enabled Scarlet for Home and enabled startup. The service reported com.aurora.scarlet as the primary Home target. The activity manager listed exactly one launcher boot activity, with com.aurora.scarlet as its target.

The earlier preferences and service files were backed up on the TV. Aurora remains installed as the compatibility provider and fallback. No screen test or power cycle was performed.

## Still open

A small offscreen render cannot measure foreground FPS, visual parity, first-frame latency or long-term stability. App lifecycle, pointer alignment, HDMI overlay timing, actual remote navigation, in-menu settings changes, stream authentication and playback were left untouched. The callback into Aurora for selected playback and full catalogs needs foreground verification.

Native coverage includes the launcher shell, dock, app grid, input picker, wallpaper selection, common Quick Settings actions, settings navigation, catalog rows, seasons and episodes. Advanced controls, full libraries, the themed PC view, playback, screensaver and overlays over HDMI still use existing components. The native drawer blurs the wallpaper. Protected video and other apps' pixels are never read by Scarlet.

## Private release artifacts

- `scarlet/dist/Scarlet-0.1-webOS.tar.gz` · SHA-256 `ae08da62501ea94bfc9140215e67d2aab870b0022e680a4bbcd372ffd482e3a3`
- `scarlet/dist/com.aurora.scarlet_0.1.0_arm.ipk` · SHA-256 `b74813085ffec0c28d776fe7038d6a798d0524fb9e88c9d8ccb697fad8502cb1`

These hashes identify this local build. The [build guide](../../scarlet/README.md) describes how to generate a new one.
