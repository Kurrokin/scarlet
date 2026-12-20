# Scarlet 0.1 · C4 checks · 2026-12-20

## Subsequent background-only round

The C4 ran 202 isolated JavaScript tests successfully. These include launch failure, shortcut replacement, failed snapshots, recovery from a frozen panel, retirement of a stale panel, Back during startup, Back over PC and TV movies, foreground activity, caption relay bounds and redirect rejection. Media and overlay fixtures substitute their own requests. No on-screen app was launched.

The ARMv7 diagnostics exercised a private 192 × 108 EGL buffer in two runs, with the AArch64 helper available and with it absent. The checks sample transparent pixels outside the drawer, verify the drawer itself has opaque content, and apply all glass strengths to an artificial image. They also exercise nested menus, failed input selection, queued work on exit, subtitles between clock reports, response cancellation, Watched navigation, search filters, source switching and Up Next. The regression fixtures check a paused source failure, a long caption across 80 short cues and wrapping text without spaces. The Watched shade now shares the scrolling artwork bounds. The rendering fixture never exports a decoder window. Screen glass tests do not sample HDMI.

The package checksums farther down belong to an earlier build. The current native kit adds a separate optional panel. Neither kit is installed on the C4. Native compositor placement, live playback, embedded tracks, exact visual comparison and sustained frame times for this revision remain open.

Both local kits passed `verify-kits.sh` after the final panel changes in `e2912bf`. These hashes identify the generated archives, including their timestamps.

| Archive in scarlet/dist | SHA-256 |
| --- | --- |
| Scarlet-0.1-native-preview-webOS.tar.gz | `fdd917d426f38a1165ccc5ba3e3b9e36818731279f7c5816290463f4d9074fcd` |
| Scarlet-0.1-shared-webOS.tar.gz | `ee0a15b4b447db5c7e8dd5744c78fde32eb4b62db4e2f815ac44240ef2b8cc50` |

## Foreground timing and restoration

The approved temporary preview used Default and the installed wallpaper, with Watched for TV and Cinema for Anime. The C4 was on Aurora playing Anime when testing started. The switch interrupted that playback. The test returned to HDMI 3. Further work was restricted to background checks. No playback was restarted.

The frame meter ran three consecutive phases with five seconds of warmup and 30 seconds of continuous drawing per phase. Home moved the dock and toggled Quick Settings. TV and Anime used repeated directional keys with real artwork. An external activity heartbeat prevented the two-second testing screensaver from replacing the measured view. Each sample measures time between SDL swaps.

| Native foreground view | Intervals | Mean FPS | Median | 99th percentile | Over 25 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Home and Quick Settings | 1,796 | 59.88 | 16.7 ms | 18.9 ms | 5 |
| TV | 1,797 | 59.88 | 16.7 ms | 19.9 ms | 4 |
| Anime | 1,796 | 59.85 | 16.7 ms | 18.6 ms | 3 |

Shell resident memory sampled roughly once a second reached 167,548 KiB and finished at 141,368 KiB. These figures exclude the separate image worker. The two earlier 49.92 FPS runs below had a 20 ms median. The cadence changed between sessions, so the difference cannot be attributed to code alone. HDMI overlay, video playback, cold launch, panel refresh and long-term stability still need separate measurements. This run preceded the player, font weight correction, RGBA configuration and expanded title page.

Home matched the reference closely in dock geometry, wallpaper crop, header placement and input positions. Text and glass edges differed. Anime text was visibly too thin because the Outfit variable font defaulted to weight 100. The new static 400 instance needs a panel comparison.

The original service and every backed-up launcher file compared equal after restoration. The settings object matched the backup including both 15-second delays. Scarlet was removed. Its temporary staging directory, private captures and preview-only cache files were removed from the TV. HDMI 3 stayed selected through cleanup.

## Background checks

The isolated C4 JavaScript run passed 188 tests including season zero, title cache recovery, rating edits and progress recovery after a failed acknowledgement. Native checks used a private EGL surface and isolated jobs. They exercised a forced worker exit during a 4 MiB transfer, fallback and a subsequent decode, saved search, delayed schedule loading, season changes, pointer suppression, related titles, stale responses and cancellation. The new alpha test confirms that a translucent fill leaves the launcher opaque and that the video clear produces transparent pixels. No diagnostic creates an exported media window or starts a real stream.

The offscreen player fixtures also covered invalid relay exclusion, source selection by quality and language, cancelling a draft with Back, applying a new selection at 93 seconds while paused, ignoring initial zero timestamps, idle countdown display, Green suppression and the Quick Settings and Inputs shortcuts. No live server switch was attempted.

The development package is not a verified Home replacement. Live video, physical remote handling and the overlay over other applications remain unverified. The records below describe earlier builds.


## Package checks at 4be07b6

The release shell, diagnostics and separate frame meter linked for ARMv7. Clippy passed for the shell and the AArch64 image worker. The final diagnostic passed on the C4 with and without the separate image worker. The updated meter was built only.

The kit check rejected a stale README and passed after rebuilding both archives. It still passed after compiling the separate meter. These SHA-256 values identify the local artifacts for this session. Rebuilding may change archive timestamps.

| Archive in scarlet/dist | SHA-256 |
| --- | --- |
| Scarlet-0.1-native-preview-webOS.tar.gz | BC1B4450AEC84DAF1EFAF1E957194721EAF8510C1B88608262C0485EB2BFA145 |
| Scarlet-0.1-shared-webOS.tar.gz | 167EA13B72A7A81022A4528F1D9DFF849D503AD5903E53F27861B2968B348127 |

The older unqualified Scarlet-0.1-webOS.tar.gz is outside this verification. Use the named profiles above.

## Catalog work after d658bfd

The C4 ran isolated native checks on a private EGL surface, without launching a window or sending keys to the foreground. Gallery retained focus, all six episode column choices navigated, and the keyboard, TV title lookup, Anime query, preferences and My list changes passed with fixture data. A subsequent pass exercised seven TV layouts, Gallery category switching, a mock provider and mapped Anime results. Those checks establish behavior with fixtures. They do not establish visual equivalence or sustained frame rate.

The JavaScript suite passed 184 checks on the C4 including revision conflicts, failed storage, newer playback protection and shared list acknowledgements. Changes since that run include the deferred return guard, cold-start settings import, migration tests, native article reader, progress checks, full-screen episode views and Resume. The C4 subsequently stopped answering SSH. Repeat the final suite and diagnostics when it is reachable. No new foreground or playback result is claimed.

Restoration was verified separately. Original Aurora launcher files and aurorad.js matched backups. Only the two native grid flags, the two mirrored catalog preference objects and the Scarlet Home flag were removed. Both idle settings remained at the current 15 seconds. The test package was absent and HDMI 3 remained in front through removal.

## Midnight development measurements

The physical C4 ran a separate timing executable. Both builds used the same harness, source, wallpaper and glass settings. After five seconds of warmup it forced continuous rendering for 30 seconds, issuing directional input every 250 ms and toggling Quick Settings every 2.5 seconds. Times are intervals after SDL buffer swaps in the native foreground app. These measurements do not establish panel refresh, HDMI overlay performance, dropped display frames, video playback performance or 60 FPS.

| Build | Intervals | Average FPS | Median | 99th percentile | Over 25 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| a709116 plus meter | 1498 | 49.92 | 20.0 ms | 21.7 ms | 4 |
| Combined wallpaper pass and low-resolution saturation | 1498 | 49.92 | 20.0 ms | 21.9 ms | 6 |

One run per build showed no average improvement. The second run had two more long intervals. The measured candidate predates the subsequent layout, outline, queue and buffer changes.

The C4 displayed shared and native Midnight Home. Input placement and the dock matched closely. The native panel borders were missing, so a one-pixel edge was added afterward. TV used Watched and Anime used Cinema. Both loaded real artwork. The Cinema episode row still had portrait cards during the check. The subsequent wide-card change needs another visual comparison. No playback was started. The last check returned to HDMI 3. The restoration status is tracked in [handoff](../../HANDOFF.md).

The JavaScript suite passed 182 tests before the final Live TV change. The native diagnostic passed with the AArch64 worker and with ARMv7 fallback before the review fixes. The review identified Gallery clipping, empty loading state, Live TV routing, focus restoration and delayed stills. Those issues were addressed in source. The reviewer stopped at its usage limit. The remaining layouts and final hardware checks are open.

## Earlier C4 session

SSH recovered after the earlier outage. The physical C4 ran the following checks.

| Area | Result |
| --- | --- |
| GPU | GLES2 linked both shaders, rendered 513 square fills across the indexed batch limit and returned the expected center pixel. The drawer cache comparison and offscreen navigation checks passed. No frame-rate improvement is inferred from the reduced vertex count. |
| Worker | All eight profile images, PNG, WebP and JPEG matched the local decoder. The initial forced worker-stop diagnostic uncovered an unwrap on a closed pipe. After handling missing handles as broken pipes, reruns passed with the AArch64 worker, after intentional worker exit and without the worker. This simulates loss between requests. A mid-transfer interruption remains untested. |
| Catalog | Network remote keys opened Movies, Shows, Discover and Schedule. Shows displayed Action after applying the genre filter. Discover showed the compact footer below the short final row, moved forward and returned. The schedule displayed its date. Isolated checks exercised rapid tab changes, stale responses and filter persistence across paging. |
| Schedule | The live feed returned 23 entries with 21 unique ID, time and episode combinations. The updated parser returned 21 unique releases in an isolated C4 run. The deployed Aurora parser was left unchanged. |
| JavaScript | The C4 passed 182 of 182 tests. Syntax checks passed for the changed parser and test. |
| Restoration | Removed the temporary Scarlet installation. Companion files, service and settings matched backups byte for byte. Eleven release hashes matched Aurora 2.6.8. The normal 60-second idle setting returned, and webOS reported HDMI 3. |

The last two fixes were verified in isolated C4 runs after the foreground preview. The [outstanding tests](../../TASKS.md) cover physical remote behavior, real playback, remaining controls, visual comparisons, frame times and endurance.

## Earlier session

Scarlet was removed. The C4 again has the original Aurora launcher, overlay and TV player at 2.6.8. The launcher service and startup activity target com.aurora.launcher. The restored settings file matched the pre-Scarlet backup byte for byte. The TV was returned to HDMI 3.

The development build passed 181 of 181 serial JavaScript checks on the C4. Both integrated players were exercised with synthetic green presses, cursor key codes, movement across the timeline, stale player notifications, deliberate clicks and long presses. Temperature checks covered cached observations, stale locations, day, night, rain, fog, cloud, snow and storms.

The C4 drew into an invisible 192 × 108 EGL buffer. Checks covered the 80 original icon cells and eight profile pictures, both Home layouts, dock and app edits, gallery filters and rotation, HDMI availability, recent apps, the Quick Settings cache and reversal, preset cycling, both settings menus in all four designs, profiles, zones, weather, shortcuts, volume, sleep, canceled power confirmation, five screensaver modes and catalog navigation on both axes. The drawer pixels matched between a full open frame and a cached redraw. Changes were sent to an isolated command queue. Image tests passed both with and without the AArch64 worker. The isolated checks require no installed preview.

The shared source check matched 23 complete files and 1,091 literal HTML tags against Aurora 2.6.8 after normalizing text line endings. It does not check dynamic text, screen pixels or interaction timing.

## Foreground comparison

Testing mode on the C4 temporarily set both idle timers to two seconds. The log confirmed screensaver activation for Aurora and Scarlet. A temporary preview used the existing Aurora launcher ID for compatibility. Home and startup stayed assigned to Aurora.

- An initial Home comparison with Aurora 2.6.7 at 1280 × 720 measured mean absolute differences of 2.91 per channel in the header, 5.30 around the inputs and 6.43 in the dock, on a scale of 0 to 255. These JPEGs include clock and compression changes. The measurements preceded changes to native shadows and focus zoom.
- The first network remote test revealed an SDL keyboard layout mismatch. The C4's webOS SDL library inserts inputSource before state and repeat. The diagnostic now checks an actual Right event and the webOS Back and Green scan codes.
- The 2.6.8 comparison used five PC libraries and 22 cards in the first library. Home Theater displayed the same six columns and selected library. Directional keys moved through the grid. Episode selection now starts on the first row. Back restored a byte-identical JPEG of the focused PC poster. A second Back returned to Home. The five other layouts ran on the C4 GPU with fixtures.
- Starting on native Home, network input opened TV and Anime in turn. Each shared catalog received Right, Down, Up, Left and Back. Both returned to Scarlet. The tests used no live episode, account changes or physical remote.
- Aurora's two Pixel Cleaning shortcuts showed Now, Later and Cancel. Cancel left the schedule off. The Scarlet return to its drawer after cancellation or scheduling was added afterwards and checked using simulated actions. Neither test started or scheduled a real cleaning.
- The preview was removed. The original settings, companion files and service matched the backups. Eleven release hashes matched Aurora 2.6.8, and webOS reported HDMI 3 in front.

## Earlier preview

The C4 initially ran Aurora 2.6.7. After the offscreen checks, Scarlet 0.1.0 and matching Aurora companion packages were installed over SSH. The native launcher did not open during the installation. HDMI 3 remained selected. No emulator or PC browser was used.

## Results

| Check | Result |
| --- | --- |
| C4 libraries | The kernel reports aarch64. The installed SDL2, GLES2 and libcurl libraries have ELF class 1, meaning 32-bit. The C4 loader resolved the ARMv7 shell's dependencies. |
| Worker | The static ELF64 AArch64 executable decoded the test icon to 48 × 48 RGBA. The Rust client completed its handshake with the worker. |
| Fallback | Ran the same headless checks again with the worker file absent. Both paths matched the built-in 40 × 40 icon decoder byte for byte. WebP decoding, invalid input rejection, font rasterization and the read-only settings request passed. |
| GPU | The C4 created a private 192 × 108 EGL pixel buffer. Both shaders linked, the two-pass wallpaper blur and text atlas drew, and the expected red centre pixel was read back from the buffer. No window surface or swap was used. |
| Views | The diagnostic drew Home, Apps, TV and Anime rows, Quick Settings, Inputs, recent apps, episode selection and both settings menus using test data. It checked scroll movement on both axes, focus restoration and Back. No GL errors occurred. |
| JavaScript | Syntax checks passed for all changed JavaScript files. The C4 ran 162 tests serially with 162 passes and no skips. New checks cover foreground shortcut delivery, listener cleanup, catalog routing and Home fallback. |
| Packaging | Rust formatting and ARM compilation passed. The IPK includes executable ARMv7 and AArch64 files, the native manifest and license notices. The deployment archive contains the IPK, matching Aurora packages and local service. |

## Earlier deployment, since reversed

webOS reported Scarlet 0.1 as a native app. Both installed binaries, the launcher entry script and the service matched the build by SHA-256. The saved settings enabled Scarlet for Home and enabled startup. The service reported com.aurora.scarlet as the primary Home target. The activity manager listed exactly one launcher boot activity, with com.aurora.scarlet as its target.

The earlier preferences and service files were backed up on the TV. Aurora remains installed as the compatibility provider and fallback. No screen test or power cycle was performed.

## Still open

The comparisons sampled Home and the PC library. They do not establish exact visual parity, end-to-end frame timing or long-term stability. Outstanding device checks include a physical Magic Remote, streaming authentication, real playback and the return from PC playback.

Native coverage includes the launcher shell, dock, app grid, input picker, wallpaper selection, common Quick Settings actions, settings navigation, catalog rows, seasons and episodes. Advanced controls, the full TV and Anime libraries, playback and overlays over HDMI still use existing components. The native screensaver only runs when Scarlet is in front. The compact GPU catalog is optional. The native drawer blurs the wallpaper. Protected video and other apps' pixels are never read by Scarlet.

## Original 0.1.0 private release artifacts

- `scarlet/dist/Scarlet-0.1-webOS.tar.gz` · SHA-256 `ae08da62501ea94bfc9140215e67d2aab870b0022e680a4bbcd372ffd482e3a3`
- `scarlet/dist/com.aurora.scarlet_0.1.0_arm.ipk` · SHA-256 `b74813085ffec0c28d776fe7038d6a798d0524fb9e88c9d8ccb697fad8502cb1`

These hashes identify the earlier published preview. Current local packages have different contents. The [build guide](../../scarlet/README.md) describes how to generate a new one.
