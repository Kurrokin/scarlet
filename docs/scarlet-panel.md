# Native panels over HDMI and other apps

Status 2026-12-23: the panels work on the TV over HDMI 3 and other apps (tested on screen 2026-12-22; TASKS.md item 20). The setting `nativePanels` is retired (2026-12-23): the panels are on while Scarlet is Home (`nativePanelOn` in `tv/aurorad.js`). While Aurora is Home the panels over HDMI are Aurora's; while Scarlet is Home they are Scarlet's. Open: screen glass delays the panel by about 0.25 s (task E1); screen glass 10, 50, 100 % and Midnight over HDMI not yet checked.

Quick Settings, the input picker and Recently opened run as a native panel on the C4, not as the web overlay `com.aurora.cc`. The panel is the `scarlet` binary under the name `scarlet-panel`, installed in `/media/developer/aurora/panel`. `tv/install.sh` copies it from `dist/panel` (built by `build.sh`). It is not a webOS app: webOS ends every overlay app when another app comes forward, so `tv/aurorad.js` `startPanel` runs it as its own child process, and it ends with aurorad. The panel process already runs the newest build from the last deploy.

The former setting `nativePanels` (Fast panels over HDMI and apps, in Launcher settings > Appearance) is retired; `startPanel` in `tv/aurorad.js` no longer checks it. The web overlay stays as the fallback and still draws the fireworks.

## How it runs

1. The panel process starts once and waits with no window. It sleeps on a condition variable (36 wakeups in 10 s, no processor ticks, about 75 MB PSS). It drops root to the app user with the groups it needs (input, audio, video, compositor).
2. `tv/scarlet-panel.js` keeps the waiting poll `GET /scarlet/panel?resident=1`. A button press opens a session. The known data (the shortcut and its current values) travels with the button; the rest is read about 0.3 s later.
3. `scarlet/src/surface.rs` sets the overlay window type through SDL 2.0.14's own Wayland objects. Other SDL versions are refused, and the web overlay is used. Hiding attaches no buffer, several times over 0.9 s: the driver can deliver the last picture later than that, which would bring the window back (docs/ARCHITECTURE.md, 0.12.0).
4. The entrance waits for steady frames (at most 0.1 s). Recently opened darkens the picture by 55 % instead of hiding it.
5. A panel that stops answering is closed after a farewell limit of 4.5 s (`gone()` when the process dies). Two failed openings in a row switch to the web overlay until aurorad restarts.

Screen glass, when on, captures the screen before the panel opens. That capture takes about 245 ms, so the panel appears later (see the measurements).

## Scarlet 0.11.0, service 3.6.0 (2026-12-26, not yet on the TV)

- Quick Settings and the menu of an input ask the service's `/signal` question while they are open, and cancel it when they close. The question is a lane of its own in `service.rs`; the panel's own long question is unchanged. The 4.5 s farewell is as before.
- The input menu is a menu kind of Quick Settings, not a panel of its own. Its tabs and logos come from `/inputs`.

## Scarlet 0.8.0 (2026-12-25)

- The panel lives as long as it is needed: it ends with the thread that started it, and `scarletd/src/base.rs` `child()` starts it from the thread that waits for it (the earlier thread was the button's request, which ended at once). A test covers this.
- The picture for the glass is taken once the panel stands, not from an older one.
- "Glass over HDMI and apps" is one switch in the Glass tab; Quick Settings, the input picker and Recently opened use the same glass as Home.

## Measured on the C4 (2026-12-22, on screen, Aurora Home and HDMI 3 in front, 4K 120 Hz picture)

- Screen glass off: the panel starts to show 83 to 140 ms after the button, is fully shown at 243 to 300 ms, closes at 16 to 17 ms a frame, and focus moves at 58 to 60 fps.
- Recently opened loses 1 to 5 frames (2 on average) as it comes in. A test showed this is not caused by its darkening.
- Screen glass 30 %: 344 to 403 ms to appear.
- The previous web overlay for comparison: 104 to 1783 ms to appear, 1.3 to 46 fps in the first second, freezes of 200 to 766 ms.

Tested on screen: a frozen process (SIGSTOP) with Home; a killed process; a binary that cannot start; five quick presses; the setting switched off and on; the screensaver (idle and the Movies button); screen off with a panel open.

Not tried on the TV: full standby with a panel open, a memory shortage, another SDL version.

## Looks

Round buttons are true circles everywhere (a radius clamp in `scarlet/src/gl.rs`). The picker and Manage inputs are as tall as their rows. The glass follows the Liquid Glass tint. The drawer no longer shows through its own panels.

## Open

- Screen glass delays the panels by about 0.25 s. Idea: bring up the empty window during the capture.
- Recently opened loses 1 to 5 frames over HDMI 3. Idea: a 0.26 s slide as in Aurora.
- The Picture mode panel is not yet as tall as its rows; Quick Settings could start on Picture mode instead of Soundbar.
- Screen glass levels 10, 50 and 100 % and Midnight are not yet checked over HDMI 3.

## Verification

Dispatcher tests: `node --test test/scarlet-panel.test.js` in an isolated copy. The diagnostics build draws the renderer and navigation in a private EGL buffer with simulated shortcuts. No diagnostic launches an app, takes a screen capture or injects a remote key. On-screen checks are the ones listed above. Record panel openings in `/tmp/scarlet-panel.txt` on the TV.
