# Rules for working on Aurora

Read this before doing anything in this project, together with [HANDOFF.md](HANDOFF.md) and [TASKS.md](TASKS.md).

## Scope (the owner, 2026-12-23)

Only Scarlet is built from now on. Aurora is finished: do not change its build, deploy or records beyond what a Scarlet change needs. There is one branch, main (the owner, 2026-12-24: "push only to main. And delete crimson branch").

## Chat

1. **Stop generating text in chat session windows until told.** (The owner's rule, added 2026-11-27.)
2. Do only what the owner asked in their latest message. When they say not to start work (for example "do not resume work"), only
   record it (TASKS.md) and do not implement it.

## The TV

3. The owner is usually watching the TV (often HDMI 3) while asking for changes. Never launch an app, open Aurora, inject a key, start
   the fireworks or switch inputs on the TV without asking first. Read-only checks over SSH are fine.
4. Deploying (`.\deploy.ps1`) must never change what is on screen when an input or another app is in front: `install.sh` reloads
   Aurora in the background then, and aurorad's boot launch skips then too. Keep it that way. With Aurora itself on screen, deploy
   anyway (the owner, 2026-12-12): Aurora's pages are replaced and Aurora reopens with the new version.
5. Test launcher changes in the PC browser against the TV's backend (SSH tunnel to `127.0.0.1:7777`, page served on `127.0.0.1`),
   not on the TV. If such a test faked the fireworks, send `POST /screensaver {"showing":false}` afterwards.
6. Remote shortcuts show no pop-ups (toasts) on the TV.
7. BACK is taken over by Aurora (see docs/ARCHITECTURE.md). Any change near it must keep BACK working in every app, also when aurorad is
   restarting (`tvctl.sh back` sends it then).
8. Nothing is deleted on the TV without asking (apps, settings, files outside `/media/developer/aurora`). Changes to TV settings are
   reversible and remembered (for example `state.json` → `lgScreensaverWas`).
   One exception, asked for by the owner (2026-12-24): the first time Scarlet comes to a TV it deletes every other YouTube app and
   Aurora's launcher there (`scarletd/src/first.rs`, TASKS.md 37).
   After a test the TV stays on (the owner, 2026-12-22): never power it off. When the screen should be dark, use the screen-off
   feature (`tvctl.sh screen-off`), and only when nobody is using the TV.

## Code and checks

9. Run `node --check` on every changed `.js` file and `test/*.test.js` on the PC and on the TV's Node before deploying.
10. Build with `sh build.sh` in Git Bash (it builds both packages: the launcher and the `com.aurora.cc` overlay), then `.\deploy.ps1`.
11. Keep secrets out of Git: `plex.json`, `tmdb.key`, SSH keys, `dist/`.
12. Third-party code keeps its credit (THIRD_PARTY_NOTICES.md).

## Records and GitHub

13. After each round, update TASKS.md (status per item, a "Now" block with what is being worked on), HANDOFF.md (the exact stop
    point and where to continue) and the documentation (README.md, docs/ARCHITECTURE.md) so they match what is on the TV. Use the
    `doco` agent (Haiku, low effort, `.claude/agents/doco.md`) for this records pass. It edits records only and never uses git.
14. Push to and pull from GitHub with the `git-pusher` agent (Haiku, low effort, `.claude/agents/git-pusher.md`). Always on the
    branch **main** of Kurrokin/scarlet, the only one (the owner, 2026-12-24). Never force-push, rebase or merge branches without asking.
    Work locally; push when a session stops (the owner: at 95 % of the 5-hour limit, after the doco pass).

## Reviews (the owner, 2026-12-21)

15. Every change is reviewed by `coder-2.0` (code: efficiency and smoothness) and every visual change by `layouter-2.0`
    (streaming-app layout, fluidity and smoothness). Both run on Opus 5.6 at extra-high effort (`.claude/agents/`) and replace the
    earlier `coder` and `layouter`. Nothing below 9.5 passes; apply their fixes or better ideas and review again. They also audit
    all code and layout in the launcher and the PC, TV and Anime submenus, themes included. Everything must run at 60 FPS or close
    to it.
    Before them the `debugger` agent (the owner, 2026-12-23; Sonnet 5.6, high effort) goes over the code and everything it depends
    on for bugs, inconsistencies and waste. It only reports; the main session decides what is real and gives that to `coder-2.0`.
16. The TV is reachable: work in the background, one test run at a time (three at once left it short of memory, 2026-12-23), and
    never interrupt the picture. Ask the owner before taking full control of the
    TV for the final on-screen checks.

## Architecture (the owner, 2026-12-21)

17. For Scarlet, build everything that can be Rust in Rust. Run it 64-bit (AArch64, static musl) unless it needs the C4's 32-bit
    SDL, GLES or luna libraries. Draw UI, animation, scrolling and glass with OpenGL ES on the GPU. Keep webOS for system
    controls and app management. Use Chromium only where a hosted provider page must run. See
    [docs/scarlet-architecture.md](docs/scarlet-architecture.md). Aurora (the web launcher) stays as it is.
18. Aurora and Scarlet are separate programs (the owner, 2026-12-23): neither opens the other or has a switch for it. Which one is
    Home is chosen with `tools/home-launcher.ps1` on the PC, and a deploy leaves that choice alone.
