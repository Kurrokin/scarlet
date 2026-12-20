# Native panel preview

Scarlet can build a separate ARMv7 SDL application for Quick Settings, Inputs and Recently opened. Its app ID is `com.aurora.scarlet.panel`. The native preview kit places it in `optional/`, outside the installer’s package directory. The regular webOS overlay remains installed. Neither a normal bundle build nor the diagnostics launch this application.

## Runtime

The preview requires both the optional package and `scarletOverlay` set to boolean true in the service config. Leave it disabled until an approved foreground test. The installed C4 configuration has not been changed. The service handles shortcuts in Scarlet itself through the Home listener. Over an external input or application, a new panel gets its own session, separate from Home and the shared overlay.

1. The service optionally acquires the existing 480 × 270 screen glass snapshot. Midnight and Off skip capture. A repeated press cancels opening.
2. A single native process requests the pending panel, then acknowledges its first SDL swap by polling with its session and version. It never registers for Home events. Changing shortcuts replaces the panel, keeping a single window. Back cancels an unconfirmed launch or dismisses the current child menu before closing the window. The panel reports its session on exit and allows up to two seconds for queued writes.
3. The GPU clears to transparent black. A two-pass blur uses the existing 160 × 90 render targets. Missing snapshots use a dark panel. Only the panel pixels should cover the underlying picture.
4. The service falls back to the shared overlay on a failed start while the original input remains selected. A different foreground application invalidates the pending session. If a presented panel stops polling for 12 seconds, the service requests closure of the optional panel alone. A normal long poll returns within seven seconds. Fireworks still use the existing overlay outside Scarlet.

## Verification

Run `node --test test/scarlet-panel.test.js` in an isolated copy for the dispatcher. The diagnostics build exercises the renderer and navigation using a private EGL buffer, simulated shortcuts and synthetic images. No diagnostic launches an app, takes a screen capture or injects a remote key.

The compositor and input focus need an approved on-screen test. Check that HDMI playback, audio, foreground identity and Back survive repeated opening, closing, input changes, interruptions and failed requests. Test screen glass Off, 10%, 30%, 50%, 100% and Midnight. Compare capture latency, open animation and fast reversal with the existing web overlay. Disable the preview if the compositor treats it as a foreground card. The [webOS Homebrew app metadata reference](https://www.webosbrew.org/pages/appinfojson) describes overlay behavior for web applications. It does not establish native window behavior on this firmware.
