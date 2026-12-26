# Third-party notices

Aurora’s integrated menus adapt the owner-supplied [ReWatched 1.0.2](https://github.com/Kurrokin/rewatched/tree/v1.0.2) and [ReAnime 1.0.8](https://github.com/Kurrokin/reanime-webos/tree/v1.0.8) source trees. Outfit is distributed with its [license](app/catalog/Outfit-LICENSE.txt). DM Sans (the Latin subset of the variable font, from Google Fonts / [googlefonts/dm-fonts](https://github.com/googlefonts/dm-fonts), SIL Open Font License 1.1) is distributed with its [license](app/catalog/DMSans-LICENSE.txt). The YouTube artwork was supplied by the owner. YouTube is a trademark of Google LLC.

The Watched webOS tile uses the Watched logo from the owner-supplied Watched Android TV app.

## Scarlet

Scarlet embeds [DM Sans](https://github.com/google/fonts/tree/main/ofl/dmsans) under the [SIL Open Font License 1.1](scarlet/assets/OFL.txt). LG fonts are read from the TV at runtime. The native package includes license files and a dependency list generated from the locked Cargo graph, including image, fontdue, serde_json and libc. The shell uses the installed SDL2, OpenGL ES and libcurl libraries. The webOS SDK is a build dependency and is excluded from the package.

The marks of PlayStation, Xbox, Nintendo Switch, Apple and Apple TV on the HDMI inputs follow the drawings in [Simple Icons](https://github.com/simple-icons/simple-icons) (CC0 1.0); the four panes of Windows, the PC, the streamer and the other drawings in `scarlet/assets/marks` were made for Scarlet. “PlayStation” and its mark are trademarks of Sony Interactive Entertainment Inc., “Nintendo Switch” and “Nintendo Switch 2” of Nintendo, “Xbox” and “Windows” of the Microsoft group of companies, “Apple” and “Apple TV” of Apple Inc. They name the device on an input and nothing else; none of these companies made, checked or supports Scarlet.

## scarletd (the Rust service, 3.0.0)

`scarletd/` uses the crates below (versions from `scarletd/Cargo.lock`). Licences are as the crates state them in their own `Cargo.toml`. Direct dependencies: rustls, rustls-graviola, webpki-roots, regex-lite, sha2, image, libc, serde, serde_json.

| Crate | Version | Licence |
|---|---|---|
| rustls | 0.23.49 | Apache-2.0 OR ISC OR MIT |
| rustls-webpki | 0.103.17 | ISC |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 |
| rustls-graviola | 0.3.4 | Apache-2.0 OR ISC OR MIT-0 |
| graviola | 0.3.4 | Apache-2.0 OR ISC OR MIT-0 |
| webpki-roots (root certificate data) | 1.0.12 | CDLA-Permissive-2.0 |
| regex-lite | 0.1.9 | MIT OR Apache-2.0 |
| sha2 | 0.10.9 | MIT OR Apache-2.0 |
| image | 0.24.9 | MIT OR Apache-2.0 |
| jpeg-decoder | 0.3.2 | MIT OR Apache-2.0 |
| png | 0.17.16 | MIT OR Apache-2.0 |
| color_quant | 1.1.0 | MIT |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 |
| flate2 | 1.1.11 | MIT OR Apache-2.0 |
| miniz_oxide | 0.8.9 and 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| zlib-rs | 0.6.10 | Zlib |
| crc32fast | 1.5.6 | MIT OR Apache-2.0 |
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| simd-adler32 | 0.3.10 | MIT |
| ring | 0.17.14 | Apache-2.0 AND ISC |
| untrusted | 0.9.0 | ISC |
| zeroize | 1.9.2 | Apache-2.0 OR MIT |
| subtle | 2.6.1 | BSD-3-Clause |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 |
| libcrux-sha3, libcrux-ml-kem, libcrux-intrinsics, libcrux-platform, libcrux-secrets, libcrux-traits | 0.0.x (sha3 0.0.8, ml-kem 0.0.8, intrinsics 0.0.6, platform 0.0.3, secrets 0.0.5, traits 0.0.6) | Apache-2.0 |
| hax-lib, hax-lib-macros, hax-lib-macros-types | 0.3.6 | Apache-2.0 |

serde, serde_core, serde_derive, serde_json, libc and the other small crates are MIT OR Apache-2.0 or one of the licences above. The build writes the full list of what is in the TV's program, with each crate's licence, to `SERVICE-DEPENDENCIES.txt` (73 crates in 3.0.0); it is installed beside the service. core-models, pastey and uuid stand in the lock file for other platforms only and are not in the program.

## Plyn (formerly PlxNative)

Scarlet's PC player is Plyn 0.11.0, formerly PlxNative, by Gleb Linnik and contributors. Its source and one patch are in this repository and are built on GitHub; it runs as `com.aurora.pcplayer`. Plyn keeps its own GPL-3.0-or-later license, the Apache 2.0 exception for `plx_owp`, and the notices and licenses for its dependencies. The 0.10.1 package and source archive are available from the upstream release. [PlxNative release](https://github.com/plxnative/plx-native/releases/tag/v0.10.1)

## MyMemory (translation)

Scarlet translates wallpaper captions that exist only in other languages with the MyMemory service (https://mymemory.translated.net). Only a caption and its language pair are sent, nothing else (`tv/wallpapers.js`). Its terms apply to that service.

## webos-quick-menu

The menu of an HDMI input and of the TV settings in Quick Settings follows [webos-quick-menu](https://github.com/Luciano-Gert/webos-quick-menu), released under the MIT License. It was written anew in Rust for Scarlet; the arrangement of the layout “Original”, the choice of pages and settings, and the names of the TV’s keys behind them come from there.

```text
MIT License

Copyright (c) 2026 webos-quick-menu contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Glasshouse

Parts of the privacy features in this project are ported from **Glasshouse**
(https://github.com/rorygallagher2024/glasshouse), which is released under the MIT License.
The code was rewritten for Node 20 and for this project's own structure; the host names, the findings about LG's firmware
behind them, the consent-flag logic and the service catalog are Glasshouse's work.

| Here | Taken from Glasshouse | What |
|---|---|---|
| `tv/privacy.js` | `server/lib/privacy.js` | ad and telemetry host lists, regional name variants, hosts-file layering (`mountinfo`, slave mounts, other tools' lines), ACR and consent-flag logic, ad-tracking switch |
| `tv/privacy.js` | `server/lib/apphosts.js` | refreshing the hosts copies in app sandboxes (`/var/palm/jail`) |
| `tv/privacy.js` | `server/lib/lgsettings.js` | the table of LG's own ad and diagnostics-upload settings |
| `tv/services.js` | `server/lib/services.js` | the background-service catalog and the way services are held down (runtime masks, Upstart stop) |
| `tv/debloat.sh`, `tv/privacy.js` | `server/lib/apps.js` | the list of core apps that must never be removed or hidden |
| `tv/home.js` | `server/lib/home-takeover.js`, `server/lib/samrescan.js` | replacing LG's Home: the staged app under Home's id, the bind mount, sam's reread with block + release (and `forceBlockSystemApp` on webOS 11), stopping LG's Flutter Home |
| `docs/PRIVACY.md` | `docs/ACR.md` and the code comments | what LG's ACR is, the consent flags and which ones matter |

Not ported: Glasshouse's "Everything" blocker tier (it blocks the servers the TV takes its clock from and needs a clock-sync
wait), the Home Assistant, MQTT, Prometheus, dashboard and screensaver parts.

```
MIT License

Copyright (c) 2026 Rory Gallagher

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## TMDB and JustWatch

Movie and show data in the launcher's search comes from TMDB; where-to-watch data from JustWatch. See the credits line in
Aurora settings. Check their current terms before sharing this project publicly.

## lginputhook

Remote button remapping uses **lginputhook** (https://github.com/Simon34545/lginputhook), installed separately from its release
page. Nothing from it is copied into this project.

The native preview includes a static regular instance of the bundled Outfit font. To reproduce it, decompress app/catalog/outfit.woff2 with wawoff2 2.0.1 and use fontTools 4.59 to run `python -m fontTools.varLib.instancer Outfit-variable.ttf wght=400 --update-name-table -o scarlet/assets/Outfit.ttf`. The IPK includes the Outfit license.

A TV that gets Scarlet for the first time from this repository also gets [youtube-webos 0.5.3](https://github.com/webosbrew/youtube-webos/tree/v0.5.3) by the webOS Homebrew Project, GPL-3.0-only. Its unchanged package and its licence are in [extras/youtube](extras/youtube/README.md).
