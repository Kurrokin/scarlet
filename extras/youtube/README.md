# YouTube for a TV that gets Scarlet for the first time

`youtube.leanback.v4_0.5.3_all.ipk` is the unchanged installer of [youtube-webos 0.5.3](https://github.com/webosbrew/youtube-webos/releases/tag/v0.5.3) ("YouTube AdFree") by the webOS Homebrew Project and its contributors. Licence: [GPL-3.0-only](LICENSE). The source of this version: [webosbrew/youtube-webos, tag v0.5.3](https://github.com/webosbrew/youtube-webos/tree/v0.5.3). YouTube is a trademark of Google LLC; neither project belongs to Google.

SHA-256: `9c4f1dd0b04fd712adb6a9a1c5838da49b1003cd96de8354c10467b52d73259d`

`build.sh` puts it in `dist/first/`, and `deploy.ps1` takes it to the TV. `tv/install.sh` installs it only from this repository, only on a TV where Scarlet was not installed before, and only when no YouTube with this ID is there. LG's own YouTube has the same ID: it is never removed; the installer says so, and the next deploy tries again. Updates of Scarlet leave YouTube alone.
