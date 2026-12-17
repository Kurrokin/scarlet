# Scarlet 0.1 for the LG C4

Scarlet is the native Aurora 3.0 preview. Its application ID is `com.aurora.scarlet`. It runs alongside Aurora. The kit contains the native app, the matching local service, and the launcher, overlay and TV player packages based on 2.6.7. The installer preserves launcher preferences. On the owner's C4, **Use Scarlet for Home** and startup are enabled.

## Using the preview

On a C4 with the matching kit installed, open **Scarlet 0.1** in Apps. The top right sliders open Quick Settings. Choose **Launcher settings → Appearance → Use Launcher navigation in TV settings** to switch between the shared layout and LG's original settings. **General → All LG settings** keeps the full system menu available.

- Use the arrows, OK, Back or the pointer. On Home and Apps, Green pins or unpins the selected app. Blue opens Aurora.
- **TV & streaming** switches TV and Anime between the built-in menu and their standalone apps. **Search & library** opens the full catalog. Select a title to see the native episode list. Select an episode to hand playback to Aurora.
- **Use Scarlet for Home** is under System in Aurora and Home in Scarlet. Turn it off to restore Aurora for Home and startup. If webOS rejects a Scarlet launch, Aurora handles the shortcut. If Scarlet exits to an empty screen, Aurora takes over to avoid a restart loop.
- **All Launcher settings**, **All quick controls** and **Open Aurora** keep features accessible during the port. Full libraries, playback, advanced options, HDMI overlays and the screensaver still use the existing implementation. Layouts, animations and feature coverage have not been compared on screen.

## Build and packaging

Use Rust with the ARMv7 GNU EABI and AArch64 musl standard libraries, Node, Git Bash or Linux, GNU tar and ar. Set `WEBOS_SDK` to the extracted `arm-webos-linux-gnueabi_sdk-buildroot` from the [webOS toolchain](https://github.com/webosbrew/native-toolchain/releases/tag/webos-d7ed7ee.6). This build uses the GCC 12.2.0 sysroot and the linker from Rust.

```sh
rustup target add armv7-unknown-linux-gnueabi aarch64-unknown-linux-musl
node scarlet/build.cjs
sh scarlet/bundle.sh
```

The release archive under `scarlet/dist` is the complete kit. The single IPK requires the matching companion changes for title handoff, settings persistence and remote shortcuts. The kit uses Aurora's usual rooted C4 installation procedure with its own included deploy script. Deployment may restart the launcher and backend. Keep the production checkout separate. Reinstalling the previous Aurora kit restores its backend and menus. Scarlet remains a separate app.

## Hardware diagnostics

`node scarlet/build.cjs --diagnostics` builds a separate `scarlet-check` executable. Run that diagnostic on the TV in a temporary directory alongside `scarlet-images`, then without the worker. It checks the read-only settings endpoint, image pipeline and routing. Setting `SCARLET_PBUFFER=1` also compiles the GLES shaders and draws into a private 192 × 108 EGL buffer. No window is created. The diagnostic is excluded from the native IPK.

The ARMv7 shell uses the C4's installed SDL2, GLES2 and libcurl. Its AArch64 image worker is statically linked. A failed launch, handshake, pipe or invalid reply switches image processing to the in-process decoder. The C4 passed both modes and the offscreen draw on December 17, 2026. Foreground timing, native window lifecycle, remote behaviour and uninterrupted video require separate on-screen verification.
