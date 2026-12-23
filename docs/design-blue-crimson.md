# Blue Crimson

Two things carry this name (2026-12-23): a **theme** (colours, its own light, crimson focus) and a **layout** for each part of Scarlet. Every part has both as its own setting (Launcher settings › Themes, Launcher settings › Layouts), in any combination.

| Part | Layout value | Drawn in |
|---|---|---|
| Home, Quick Settings, input picker, Recently opened | `layouts.<part> = crimson` | `scarlet/src/crimson.rs` (second design, below) |
| The same four, first design | `layouts.<part> = tempest` | `scarlet/src/tempest.rs`, `docs/design-tempest.md` B1, B6, B7, B8 |
| TV, Anime, PC, settings pages | `layouts.<part> = crimson` | `scarlet/src/crimson_pages.rs`, `docs/design-tempest.md` B2 to B5 |

The theme is `overallTheme = crimson`, or `themes.<part> = crimson` for one part (`docs/design-tempest.md` A; shader mode 18).

## The second design: one centred dock

Home stands on it. Recently opened and the inputs are the same dock with a title. Quick Settings is a card in the top right corner, where its own panels open. All sizes are pixels at 1920 x 1080.

**Shared.** Plate radius 40, padding 20, shadow 18 / 48 / 0.30. Tiles 240 x 135, radius 20, one every 260. Focus: scale 1.06, white ring 4, light 36. Plate width `min(260 n + 20, 1728)`, centred on 960. More than six tiles scroll: the one under focus never stands half outside, `scroll = clamp(min(scroll, left - 142), max(…, left - 1306), 0, 260 n - 1708)`, clipped to 104 and 1816.

**Home.** Tabs in a pill at the top centre (y 44, height 60), Quick Settings as a round button at the right (1764, 44). Clock at (96, 44) in 56, the weather beside it (icon 28, temperature 28), the date and the alternate clock under it in 22. HDMI pills 240 x 72 at y 728, app name at y 811, dock plate at y 851, height 175.

**Quick Settings.** Card at (1412, 28), 480 wide, as high as its content. Time 48, weather, date 20, alternate clock 18; power and profile as circles 60. Tiles 72 high in two columns without holes: a half tile that would stand alone takes the whole row. Brightness 60 high. Round buttons 60, six in a row. The last line names what is under focus.

**Recently opened.** Plate at y 742, height 284. Title 28, Close all 148 x 48, tiles at +88, names at +235. Keys: ◀ ▶ apps, ▲ to the × and then to Close all, ▼ back to the tile. When one closes the others glide together. The page behind is not darkened.

**Inputs.** Plate at y 783, height 243, 540 to 1060 wide. Icon, name, and port with its state on a solid tile; a check marks the input that is on. ▲ goes to Manage inputs.
