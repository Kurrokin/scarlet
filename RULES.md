# Rules for working on Aurora

Read this before doing anything in this project, together with [HANDOFF.md](HANDOFF.md) and [TASKS.md](TASKS.md).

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

## Code and checks

9. There is no Node on the dev PC: run `node --check` on every changed `.js` file and `test/*.test.js` on the TV's Node before deploying.
10. Build with `sh build.sh` in Git Bash (it builds both packages: the launcher and the `com.aurora.cc` overlay), then `.\deploy.ps1`.
11. Keep secrets out of Git: `plex.json`, `tmdb.key`, SSH keys, `dist/`.
12. Third-party code keeps its credit (THIRD_PARTY_NOTICES.md).

## Records and GitHub

13. After each round, update TASKS.md (status per item), HANDOFF.md ("Where things stand") and the documentation (README.md,
    docs/ARCHITECTURE.md) so they match what is on the TV. Use the `documenter` agent for this records pass. It edits records only:
    it never commits, pushes, merges or opens a PR unless the owner asks for a GitHub upload in chat.
14. Pull from and push to GitHub only when the owner asks. Use the `git-sync` agent (Haiku, low effort) for it. Never force-push,
    rebase or merge branches without asking. Run the pull before the documenter pass, so the records are not written over a dirty tree.
