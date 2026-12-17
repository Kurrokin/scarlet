# Answers to the owner's questions (2026-12-16)

Measured on the C4 on 2026-12-16 after installing 2.6.3. The numbers and how they were taken are in
[verification/2.6.3.md](verification/2.6.3.md#measurements-2026-12-16-c4); `tools/measure-aurora.js` repeats them.

## 1. Does the Glasshouse part run anything in the background besides the anti-spying work?

No. The Glasshouse app itself is not installed on the TV. What Aurora took from it (`tv/privacy.js`, `tv/services.js`,
`tv/home.js`) runs inside aurorad, and all of its recurring work is privacy work:

| Job | How often | What it does |
| --- | --- | --- |
| Ad & telemetry blocker, app sandboxes | every 30 s, and when an app sandbox changes | keeps the blocked-host list the same in every app's own `/etc/hosts` |
| LG ad and consent settings, removed LG apps | 90 s after start, then every 30 min | puts back what LG updates or resets |
| LG telemetry and promotion services | every 5 min | keeps the switched-off services stopped |
| At boot (`privacy.js boot`) | once, then it exits | writes the blocker before the apps start |

`tv/home.js` (Aurora in LG Home's place) only acts at start and when the TV wakes. Everything else aurorad does in the
background is Aurora's own: the BACK key hook (reads one log file every 0.1 s), Magic Remote detection (10 s), the
memory guard, the power state (5 s), the screensaver and idle checks, SSH and LAN presence (15 s, only while the screen
is on), the Live TV block (30 s) and the Plex route (30 s, only with Plex set up).

## 2. How much RAM does Aurora use?

About **110 MB of its own memory** (PSS, which counts shared memory fairly):

- aurorad (Node): 52 MB RSS / 40 MB PSS
- Launcher page with the TV menu open: 64 MB RSS / 41 MB PSS (JavaScript heap 9.5 MB)
- Overlay page (Quick Settings, input picker): 37 MB RSS / 16 MB PSS
- Plus a share of LG's web app manager, which every web app uses anyway: 154 MB RSS / 44 MB PSS

The TV has 2 GB; 347 MB was free at the time, with the TV menu and a watched.cx player open earlier in the session.

## 3. Aurora's average frame rate

- Home, moving along the dock: **58.8 fps** (95% of frames within 16.8 ms; 3 slow frames in 252).
- TV menu title page, the glide between sections: **46–53 fps** (Play → episodes 45.7, episodes → Cast 49.4, back to the
  top 52.9).

## 4. Frame rate when Quick Settings and the input picker open

- **Quick Settings:** 25–33 fps in its first second (3 tries), and the first frame comes 230–550 ms after the key.
- **Input picker:** 8 fps in its first 1.3 s; it waits about 650 ms before it appears.

Both open over HDMI, which is when the TV's video pipeline is busiest. The waits are the overlay app being brought to the
front and its first layout, not the animation itself.

## 5. Can Aurora be made more efficient, faster and smoother?

Yes. In order of what it would gain:

1. **Keep the overlay ready.** The Quick Settings and input picker delays are the overlay being woken and laid out. Keeping
   its page warm with both panels already laid out (hidden, not removed) and drawing the first frame before loading
   anything else would remove most of the 230–650 ms wait.
2. **Fewer live blurs.** Liquid Glass `backdrop-filter` blurs are the most expensive thing the C4's GPU does in Aurora. A
   pre-blurred copy of the wallpaper behind still panels (like the TV menu's title page now does) costs almost nothing.
3. **Animate only transform and opacity.** Nearly everything already does; the settings rows still animate their shadow.
4. **Quieter background.** Some 5–15 s checks could follow events instead (the power check already has a subscription
   and polls only as a backup for firmware that skips changes).

## 6. Would rewriting Aurora in Rust make it faster and smoother, cold start included?

Not much, and not where it matters. Aurora's screens are drawn by LG's web engine (Chromium 132); the frame rate and the
open delays come from layout, blurs and the GPU, which Rust cannot change unless Aurora stops being a web app.

- **aurorad in Rust:** about 40 MB less memory and a faster daemon start (well under a second instead of 1–2 s), but the
  daemon is not on the path of any frame; no visible speed-up.
- **The screens in Rust** (a native app drawing with the GPU directly): could be smoother and start faster, but it means
  writing a UI toolkit for webOS from nothing, losing the web engine for the TV and Anime menus and the players, and LG's
  system would still own the app start and the video pipeline. Months of work for a gain the steps in answer 5 mostly get.
- **Cold start** today is mostly the TV starting LG's web app manager and loading the launcher page; Aurora's own
  JavaScript is a small part. Making the launcher's first screen smaller and loading the rest after the first frame helps
  more than a new language.
