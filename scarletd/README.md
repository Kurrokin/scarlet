# scarletd: Scarlet's service in Rust

`scarletd` is Scarlet's whole service on the LG C4: settings, apps, inputs, privacy, Plex, catalogs, pictures and icons, the stream relay and Scarlet's own update. It is static 64-bit AArch64 (musl), about 3.9 MB, and uses 2 to 8 MB of memory. The Node service `tv/aurorad.js` is kept as the fallback.

## Build, test, compare

Run from the project folder, with the Rust toolchain and Node on the PC:

- `sh scarletd/build.sh`: builds the binary. It installs nothing; `deploy.ps1` brings it to the TV.
- `sh scarletd/build.sh --test [tv]`: runs the unit tests on the TV, from a temporary file and folder (64 of 64 in 3.1.0).
- `sh scarletd/build.sh --compare [tv]`: builds, and compares its answers with those of the service that runs on the TV. It only reads.
- `node scarletd/tables.cjs`: makes `tables.json`; `--check` verifies it (the build runs the check).

The TV address for `--test` and `--compare` is an argument (`[tv]`); give it on the command line.

## Who starts it

- `tv/init.d/aurora` starts `scarletd` while Scarlet is Home.
- While Aurora is Home, `tv/aurorad.js` (Node) runs the service.
- If `scarletd` ends three times in a row within 60 s of its start, `aurorad.js` takes over as a stand-in. The marker is `/tmp/scarletd-failed`, kept until the TV starts again.
- Exit code 75 means a handover to Aurora.

## The way back by hand

Touch `/tmp/scarletd-failed` and end `scarletd` on the TV; the Node service then answers.

## Routes added in service 3.6.0

- `GET /signal?since=N`: a long question, answered at a change or after 7 s. It is a lease: ended by hang-up, by 2.5 s without a new question, or by `stop`. Only from Scarlet's own programs (`signal.rs`).
- `GET /tv-info`: model, software and panel hours, read once (`small::about`).
- `POST /wifi/connect`, `/wifi/forget` (`{profile}`), `/wifi/address` (a fixed address, with the way back after 20 s), `/wifi/dns` (`{name}`): only from Scarlet itself. `GET /wifi/address` reads the address.
- `GET /tv-settings?view=hdmi&port=N&page=…&ids=…`: the menu of an input, the same items as the pages in another order. `POST /tv-settings` takes `at` (the place the value was read for; a write is refused when it has moved on), `{reset:true, at}` and `{copy:true, at}`; `{undo:true}` takes back what was changed.
- `POST /bugs {"secret":true|false}`: Scarlet says a Wi-Fi password is being typed; no bug is recorded meanwhile (`capture.rs`).

## Left out on purpose

Scarlet does not use these, so `scarletd` does not serve them: `/media`, `/tvplayer/last`, `/launcher-event`, `/plex/play`, `/plex/subtitle`, `/plex/progress`, and Aurora's launcher pages.

## Rule for work

A change to the service goes into `scarletd/`. Files in `tv/*.js` are for Aurora and the fallback only.
