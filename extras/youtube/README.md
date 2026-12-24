# YouTube for a TV that gets Scarlet for the first time

`youtube.leanback.v4_0.5.3_all.ipk` is the unchanged installer of [youtube-webos 0.5.3](https://github.com/webosbrew/youtube-webos/releases/tag/v0.5.3) ("YouTube AdFree") by the webOS Homebrew Project and its contributors. Licence: [GPL-3.0-only](LICENSE). The source of this version: [webosbrew/youtube-webos, tag v0.5.3](https://github.com/webosbrew/youtube-webos/tree/v0.5.3). YouTube is a trademark of Google LLC; neither project belongs to Google.

SHA-256: `9c4f1dd0b04fd712adb6a9a1c5838da49b1003cd96de8354c10467b52d73259d`

`build.sh` puts it in `dist/first/`; a deploy and an update both keep it on the TV, in `kits/`. It is installed when Scarlet itself comes to a TV for the first time, wherever Scarlet came from (`scarletd/src/first.rs`), once Scarlet runs:

- Any other YouTube app is removed first, LG's own and homebrew ones. Exactly this version stays as it is. YouTube Kids, Music and TV are other apps and stay. A YouTube that is part of the TV cannot be removed.
- Aurora's launcher is removed too. A TV with Aurora but without Scarlet counts as a TV without Scarlet.
- A TV that already has Scarlet is left as it is.
