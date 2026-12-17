# Check of every request in the 2.6.3 / 2.6.4 session (2026-12-17)

Each request from the owner in this session, what was done and how it was checked. ✅ done and checked on the TV,
📝 done as asked without a TV check, ⬜ recorded as a task only.

## The first request (2026-12-16)

| Request | Status | What and where |
| --- | --- | --- |
| Update the local files from 2.6.2 on GitHub | ✅ | `main` fast-forwarded to `edad409` before any work |
| Launcher settings: the words "on" / "off" under the switches | ✅ | Hidden; the switch alone shows the state (`app/settings-ui.css`). Checked on the TV in the 2.6.4 round |
| TV submenu: episode layout exactly like watched.cx/browse/tv/100001, plus extra | ✅ | Title page like the site (hero, facts panel, episode cards with stills, rating, 10 stars, Mark as watched, cast, More like this); extra: season menu, rate an episode (hold OK), seen marks, resume chip, DM Sans font |
| Scrolling down super smooth with an elegant animation | ✅ | The page moves as one GPU layer with an easing glide; measured 46–53 fps on the C4 (see answer 3) |
| TV episodes jump to the next one on their own (S5 E4, minutes 4 and 7) | ✅ | Root cause found on the C4 and fixed with the stream relay; jumps to 20:00 keep playing in both players ([evidence](verification/2.6.3.md)) |
| TV submenu: the same exit route as Anime (BACK until the launcher) | ✅ | BACK → "Leave this episode?" → Back to episodes → Aurora's episode list → BACK → launcher |
| Anime: the next episode sometimes did not start | ✅ | Lookup retried once; Up next → OK → next episode checked on the TV |
| Anime: a better next-episode prompt | ✅ | New Up next card (thumbnail, title, Play now / Cancel, countdown bar) |
| Deploy, then push to GitHub `main` | ✅ | 2.6.3 = `ae5a743`; 2.6.4 pushed after this round |
| Agents codec and layoutc (Opus 5.5, extra high) | 📝 | `.claude/agents/codec.md`, `layoutc.md`; used for every round (not in Git: `.claude` is ignored globally) |
| Questions 1–6 | ✅ | [owner-answers-2026-12-16.md](owner-answers-2026-12-16.md): Glasshouse background work, RAM, fps, Quick Settings / input picker fps, how to make it faster, Rust |

## Later requests

| Request | Status | What and where |
| --- | --- | --- |
| Use season 5 episode 4 | ✅ | Used for the recordings (the owner's own demo was on S6 E4) |
| Font: an option between the fonts in Settings | ✅ | TV menu → Settings → Appearance → Font: DM Sans, Outfit, Launcher font |
| Update documentation and handoff before GitHub | ✅ | Release notes, architecture, handoff, tasks, README, verification |
| Check the work done while the TV was unavailable, on the TV | ✅ | Title page, players, BACK route, anime Up next, measurements |
| Anime tasks: episode layout with thumbnails; a layout like the new TV one | ⬜ | Recorded in TASKS.md (December 16) as asked, not built |
| TV submenu Settings: use the Watched API, or turn it off | ✅ | TV menu → Settings → Connection → Watched API (on by default); off reads the website pages |
| No text in the session chat | 📝 | Answers and reports went to files |

## 2.6.4 requests (2026-12-17)

| Request | Status | What and where |
| --- | --- | --- |
| Anime player: HD 1, HD 2 → Server 1, Server 2 | ✅ | Control bar, player settings and messages (`serverName` in `app/catalog/anime.js`) |
| Both players: remove the −10 / +10 / +30 buttons | ✅ | Gone from the control bar; left / right on the timeline and the remote's rewind / forward keys still jump |
| Quick Settings Wi-Fi: a switch across from "Wi-Fi" that turns Wi-Fi on and off, reconnecting when on | ✅ | Wi-Fi panel title row; on, the TV rejoins its saved network (2 s on the C4); Aurora asks it to join if it has not after 15 s |

## Open points carried forward

- Measured glide on the title page is 46–53 fps, not a locked 60 (the C4's GPU with a full-screen picture).
- Quick Settings and the input picker wait 230–650 ms before they appear (answer 5 lists the fix: keep the overlay laid out).
- Not captured on screen: the "Leave this episode?" question inside Aurora TV Player (it worked; the capture showed Quick Settings).

## 2.6.5 requests (2026-12-17)

| Request | Status | What and where |
| --- | --- | --- |
| Anime: the wheel scrolls up and down | ✅ | Pages scroll also with the pointer over a shelf; the title page track moves (also in the TV menu) |
| Both menus: smooth, fast animation between titles (up, down, left, right) | ✅ | Glides of about 0.2 s; anime Home 56 fps, TV Home 45 fps while moving |
| Wi-Fi switch: leave as it is | ✅ | Unchanged |
| Finish open tasks (anime layouts) | ✅ | Anime title page (default) and Thumbnails layout |
| Codec: RAM, more efficient without losing anything | ✅ | aurorad 52 → 37 MB RSS; safe items shipped, "measure first" items in TASKS.md |
| Layoutc: the Launcher settings menu | ✅ | Sidebar focus, Power pane, wheel, switch, type scale, scrolling, fade |
| Codec and Layoutc: 60 fps for the picker and Quick Settings | ✅ | Quick Settings 51–58 fps, picker 56 fps in their first second over HDMI |
| Player: time far left, previous / play / next in the middle | ✅ | TV and Anime |
| Green on the timeline: controls vanish and come straight back | ✅ | A pointer twitch no longer brings them back |
| Glass transparency 10 % (30 / 50 / 100 % / Off) for the theme | ✅ | Launcher settings → Appearance → Glass transparency, default 10 % |
| Faster, more efficient, smoother on the TV's web engine | ✅ | See the measurements in [verification/2.6.5.md](verification/2.6.5.md) |
| Deploy and upload to GitHub when all is done | ✅ | Deployed; pushed as 2.6.5 (`9ecb104`) |
| Themes: the blurred screen picture as glass (10 / 30 / 50 / 100 %), the picker's look as 30 % | ✅ | Appearance → Screen glass, default 30 %; Quick Settings and the picker over HDMI; checked at every level on the TV |
