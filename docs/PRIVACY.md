# Privacy, ad blocking and background services

Aurora's privacy features are ported from [Glasshouse](https://github.com/rorygallagher2024/glasshouse) (MIT, see
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md)). They run in `aurorad` (`tv/privacy.js`, `tv/services.js`) and are
controlled from **Aurora settings → Privacy & ads** or over ssh with `privacyctl.sh`.

> **Status:** written and unit-tested (27 tests against an in-memory filesystem and a fake TV) and the screen was driven in a
> browser against a mock backend. **None of it has run on the real TV yet.** See the checklist at the end.

## What LG's ACR does, in short

Automatic content recognition (ACR) is how an LG TV works out what is on screen. LG Ad Solutions (formerly Alphonso) sells
audiences built from it. Whether it runs depends on **Live Plus** and on several agreement flags in the TV's settings. LG says it
is off until the Viewing Information agreement is accepted. Glasshouse's own notes (`docs/ACR.md` there) go into detail, with sources.

## The four parts

### 1. Ad & telemetry blocker
Blocks LG's ad servers, the Alphonso (ACR) servers, LG's ad and usage-report servers and its remote-diagnostics upload servers
by pointing their names at `0.0.0.0` and `::` in `/etc/hosts`.

* **On by default.** Switch: `/media/developer/aurora/adblock.mode` (`ads` or `off`), or the first row of the Privacy screen.
* The table is bind-mounted over `/etc/hosts` at boot (`privacy.js boot` from `init.d/aurora`) and written **in place**, because
  app sandboxes bind-mount that file. LG copies `/etc/hosts` into each app's sandbox, so `privacy.js` also refreshes the copies
  in `/var/palm/jail/<app>/etc/hosts` (on change, and every 30 s).
* Lines other tools put in `/etc/hosts` are kept, including the Homebrew Channel's firmware-update block.
* LG builds names with a region or country prefix (`gb.info.lgsmartad.com`). Each is listed with the region prefixes and with the
  TV's country (read once from the settings service and remembered in `country`; until then a fallback list).
* Your own names: put them in `/media/developer/aurora/hosts-custom.txt` (a hosts file or one name per line). Lines that point a
  name at a real address (a redirect) are ignored, and so is anything under `nextlgsdp.com` / `tv.wiselg.com`.
* HDMI inputs, eARC, CEC/SIMPLINK and the LG Content Store do not use these names and are not affected.

**What is deliberately not blocked.** Glasshouse has a second, stricter tier ("Everything") that also blocks LG's platform servers
(the Content Store, account and ThinQ cloud, LG Channels). One of those domains, `nextlgsdp.com` / `tv.wiselg.com`, is where the TV
gets its **clock** from, and Glasshouse waits for a valid clock before blocking it. This port has no such wait, so it blocks
nothing under those two domains at all (Glasshouse's `rdx2.nextlgsdp.com` report host is one of the names left out).
It also no longer blocks `ngfts.lge.com`, `homeprv.lge.com` and `rdl.lge.com`, which Aurora v1 blocked: Glasshouse lists them as
platform servers. Add them to `hosts-custom.txt` if you want them blocked anyway.

### 2. Privacy switches
| Switch | What it does |
|---|---|
| Screen recognition (ACR) | Live Plus off, and the consent flag(s) that this firmware's ACR client reads (`acrAllowed`, `acrOnAllowed`; found by name in `/usr/sbin/acr2`) |
| Agreements | Each consent flag the TV reports. Switching one off withdraws the agreement it rests on, and with it any other flag resting on the same agreement. Acceptance records (terms, network use, first use) are never written |
| Limit ad tracking | The TV's own `lmt` setting |
| LG ads and tips on screen | Screen-saver ads, sponsored tiles, Home recommendations, ads while watching, smart tips |
| Diagnostics & usage reports | LG's debug-log and fault-log upload settings. Some TVs switch them back on at each start, so an off is remembered in `privacy-holds.json` and put back |

Asking an LG service that runs on demand would start it, so `privacy.js` only asks `acr2` and the ad service while they are
already running.

**Switch off everything that tracks me** (`privacyctl.sh lockdown --yes`) does all of the above plus the recommended background
services in one go, after a confirmation. Voice recordings and the Content Store are left alone. It changes LG's agreement
records on your TV; each change is also reported step by step.

### 3. Background services
Switches off LG daemons that report to LG or push ads. Nothing is deleted: a service is held down with a runtime mask (a symlink to
`/dev/null` in `/run/systemd/transient`) or by stopping its Upstart job, and the choice is applied again at every boot.

| Service | Why |
|---|---|
| `uploadd` Telemetry & diagnostics uploader | uploads crash logs, traces, usage telemetry |
| `rdxd` Remote diagnostics daemon | logs traces and core dumps to flash |
| `crashreportd` Crash reporter | older webOS versions |
| `contentminer` ACR content miner | indexes on-screen content for ads |
| `nudge` Promotions & tips pop-ups | marketing notifications |
| `remotelogger` Remote logging daemon | ships logs to remote servers |
| `mycar`, `camera` | car telematics and USB-camera listener: RAM savers, **not** in "recommended" |

Only services that exist on your TV are shown. **Nothing is held down until you choose it.** Switching one back on removes the mask;
it starts again at the next boot or when something needs it. List and change them from the shell:

```sh
node /media/developer/aurora/services.js list
node /media/developer/aurora/services.js off uploadd      # or: on uploadd | recommended | apply
```

### 4. Debloating apps
`debloat.sh` (see HANDOFF.md) uninstalls chosen user apps (after backing them up) and hides chosen built-in apps. It now refuses to
touch a core list of apps taken from Glasshouse (Settings, Home, Live TV, inputs, the Homebrew Channel, the browser, AirPlay, ...)
and a few system shells. Hiding some of those leaves launches that "succeed" and open nothing.

### 5. Wallpaper captions sent to a translator

Scarlet 0.4.0 translates the captions of wallpapers that only other editions name, with MyMemory (`tv/wallpapers.js`). Only the caption text (up to 450 characters) and its language pair go out, nothing else: no device, network or account data. Nothing is sent for English captions.

### 6. Recorded bugs (Scarlet 0.10.0)

A bug recorded with the wheel button (held 4.5 s) or "Record a bug" in Quick Settings keeps a picture of the whole screen, the titles of what is on it, and the end of the log. It stays on the TV, in its own folder, at most 30 of them. Nothing sends it to GitHub or anywhere else. `tools/get-bugs.ps1` copies them to the PC when you run it; the folder `bugs/` on the PC is not in Git.

While a Wi-Fi password is typed on Scarlet's keyboard, no bug is recorded. The button log is left out for 30 minutes after that, so the presses that were typed cannot be read back. The password is neither logged nor kept by Scarlet or its service.

## Command line (ssh as root)
```sh
/media/developer/aurora/privacyctl.sh status                 # everything, as JSON
/media/developer/aurora/privacyctl.sh adblock ads|off
/media/developer/aurora/privacyctl.sh acr off
/media/developer/aurora/privacyctl.sh limit-ads on
/media/developer/aurora/privacyctl.sh lg-setting screenSaverAd off
/media/developer/aurora/privacyctl.sh service uploadd off
/media/developer/aurora/privacyctl.sh lockdown --yes
node /media/developer/aurora/privacy.js table                # print the hosts table that would be used
node /media/developer/aurora/privacy.js status               # same as privacyctl status, without aurorad
```

## Checklist for the first run on the TV
1. `.\deploy.ps1`. The installer runs `node --check` on both modules and aborts before changing anything if either is broken.
2. `node /media/developer/aurora/privacy.js status`: it should print the ACR / Live Plus state, the consent flags and your LG ad settings.
3. `grep -c "^0.0.0.0" /etc/hosts` is well over 100, `grep snu.lge.com /etc/hosts` still shows the Homebrew Channel's line, and the
   same table is in `/var/palm/jail/*/etc/hosts` for apps that have run.
4. The TV still gets the right time after a reboot, the Content Store opens, YouTube and Netflix play, HDMI inputs work.
5. Aurora settings → **Privacy & ads** opens and each row changes what it says. Try the sub-screens before the big button.
6. An upload setting you switched off is still off after a reboot.
7. Then, if you want it: **Switch off everything that tracks me**, reboot, and repeat step 4.
8. Unverified on this TV: the consent write (`eulaInfoNetwork` + `eulaStatus` through the settings service) and the runtime mask of
   each service. Glasshouse's code makes these calls on several LG models (a C4 on webOS 10.3.1 appears in its notes for the hosts
   table), but we have not seen them work on your firmware.

If anything breaks: `privacyctl.sh adblock off` (or write `off` to `adblock.mode` and reboot), `node services.js on <id>` per service,
and delete `hosts-custom.txt` if a custom name was the cause.
