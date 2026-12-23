<!-- Layouter report, 2026-12-22. Its part on redesigning the old themes was withdrawn by the owner: ignore it. Use mode 18 for the background, mode 17 is taken (outline). -->
# Tempest, and the first Blue Crimson

Since 2026-12-23 the first designs of Home (B1), Quick Settings (B6), the input picker (B7) and Recently opened (B8) are the layout **Tempest** (`scarlet/src/tempest.rs`). The theme (A) and the pages B2 to B5 are still Blue Crimson. The new designs are in `design-blue-crimson.md`. What follows is the specification of 2026-12-22 as it was built; setting names in it are older than the present ones (`layouts`, `themes`).

Status 2026-12-22: Blue Crimson parts B1 to B10 are built (setting `crimson`; `scarlet/src/crimson.rs`, `scarlet/src/crimson_pages.rs`), drawn by Scarlet only. Not seen on the TV yet. The old-themes part stays withdrawn.

This is designed from the pictures and code. Contrast figures are calculated; none of it has been seen on the OLED.

**Build order by value**
1. C, "All themes" (small, seen daily)
2. A, theme
3. Home
4. Quick Settings
5. TV
6. Anime
7. Input picker
8. Recents
9. Settings
10. PC
11. The rest of C

**Settings keys (each part on its own)**

| Part | Key = value |
|---|---|
| Theme | `overallTheme=crimson` |
| Home | `theme=crimson` |
| PC | `pcTheme=crimson` |
| TV, Anime | catalog `layout="Blue Crimson"`; catalog `theme="Blue Crimson"` |
| Settings | `settingsDesign=columns` |
| Quick Settings, picker, Recents (new keys) | `quickLayout`, `inputPickerLayout`, `recentsLayout` = `crimson` |

Idea: one row, "Use Blue Crimson everywhere", that sets them all.

# A. Theme

**Background: shader mode 17, one opaque pass, replaces mode 11.** `options.z` is the wallpaper amount: .66 on Home, 0 on every other page and on full-screen veils. Draw it through `image_tinted`.

```glsl
if(mode==17.){
 float b=max(0.,1.-length((screen-vec2(.08,0.))/vec2(1.05,1.15)));
 float k=max(0.,1.-length((screen-vec2(.96,1.05))/vec2(.95,1.05)));
 b=b*b*(3.-2.*b);k=k*k*(3.-2.*k);
 vec3 c=mix(vec3(.027,.039,.094),vec3(.071,.188,.431),.92*b);
 c=mix(c,vec3(.416,.071,.188),.9*k);
 if(options.z>0.){
  vec3 w=texture2D(picture,tex).rgb;
  w=mix(vec3(dot(w,vec3(.2126,.7152,.0722))),w,.55);
  w*=mix(vec3(.55,.72,1.25),vec3(1.25,.62,.78),smoothstep(.15,.85,(screen.x+screen.y)*.5));
  c=mix(c,min(w*.8,1.),options.z);
 }
 highp vec2 f=floor(shape.xy)+960.;
 highp float n=fract(52.9829*fract(dot(f,vec2(.06711,.005837))));
 gl_FragColor=vec4(c+(n-.5)/255.,1.);return;
}
```

- The last lines are dither, because dark gradients band on OLED. Add them to mode 15 too.
- Bake the glass picture from this pass (z .66), then blur as now.
- White text: about 12:1 on the field, 4.7:1 on the brightest graded wallpaper. Secondary text goes only on glass or the field, never on the wallpaper.
- Over HDMI there is no field, only panels.

**Glass** (border / lit top / dark bottom = .20 / .26 / .18)

| Surface | Base RGB | Shade |
|---|---|---|
| Bar, HDMI chips | 22,24,58 | .52 |
| Quick Settings | 16,18,46 | .66 |
| Sheets, panels | 16,18,46 | .70 |
| Over another app, with a picture | 16,18,46 | .62 |
| Over another app, no picture | 17,18,44 | current `solid` formula |

Glass transparency multiplies the shade, never below .25. Liquid Glass tint is ignored.

**Colours (RGBA)**

| Use | Value |
|---|---|
| Text / secondary / disabled | 1,1,1,1 / .80,.84,1,.74 / 1,1,1,.38 |
| Ink on focus | .043,.055,.133,1 |
| Accent: bars, progress, current mark | 1,.302,.416,1 |
| Accent as text (kickers) | 1,.478,.565,1 |
| Resting row or button | .72,.80,1,.11, lit line .14 |
| Selected, not focused | .357,.549,1,.30 |
| Focus surface | .965,.972,1,.96 |
| Focus ring on pictures | white, 4 px |
| Focus glow | 1,.18,.33,.42, offset 0, blur 36 |
| Switch on / off | .247,.486,1,1 / 1,1,1,.22, white knob |
| Progress track | 0,0,0,.55 |
| Badge | .043,.055,.133,.86, white text |
| Star / good / bad | 1,.82,.40 / .24,.84,.55 / 1,.35,.37 |
| Catalog button or chip | .09,.11,.26,.86 |
| Rank numeral outline / fill | .55,.60,.80 / ink |

Coloured glow: mode 10 must output `color.rgb` instead of 0,0,0. Existing calls already pass black.

**Accent when a Blue Crimson layout runs in another theme:** Aurora, Liquid Glass and Classic use white; Midnight .584,.906,.922. Glow becomes the normal black shadow 12/28/.5.

# B. Layouts

**Shared rules**
- Margins 96 left and right, 54 top and bottom.
- Page identity top left, tabs top right.
- Current tab: white text with an accent bar 24x3, 8 px above the pill's lower edge.
- Use the existing `ease()` for focus, widths and scrolling, so a change of direction continues from the current frame. Entrance 220 ms, exit 140 ms.
- Request pictures at their focused size once, so nothing uploads during a move.

**Header** (Home, PC): tabs in a glass pill, y 48, h 56, right edge 1752. Each tab is text + 44 wide, h 44, r 22, 20 px. Quick button is a circle at [1768,48,56,56] with the profile face (38), or `sliders` (28) when profiles are off.

## B1. Home: the horizon

| Piece | Geometry |
|---|---|
| Clock | [92,44,400,100], 92 px; behind it a shadow (offset 0, blur 60, .30) |
| Date line | [100,146,900,32], 24 px, white .92: date · weather icon and temperature · second clock; empty parts skipped |
| HDMI chips | y 694, h 64, r 20, from x 96, gap 14, width 92+text (180 to 300); icon 36; name 20 px; "HDMI 1 · On" 16 px with an 8 px dot |
| Horizon | glass [0,826,1920,254], r 0; line y 826 white .22, line y 827 white .10 |
| App tiles | bottom edge always y 976; rest 224x126 r 20; focused 336x189 r 24; gap 20 |
| App name | under the focused tile, [x,988,420,30], 22 px, alpha follows focus, ellipsis |

- In the Blue Crimson theme the horizon is a 2 px line: mode 12 (`options.w=2`) twice, blue with flipped uv and crimson as it is.
- Tiles grow upward through the horizon. With z = 0..1: `x(j)=96+Σ(i<j)(244+112·z_i)−scroll`.
- Scroll: L=j·244, R=L+336; keep the target between R+64−1728 and L−64, then between 0 and total−1728. Tiles run off the screen edge, with no clip. Up to 6 apps need no scrolling.
- Keys as today: apps, up to inputs, up to tabs. With no inputs the row is absent and nothing moves.
- No apps: one 224x126 "Add apps" tile.
- Moving an app: raised 14 px, 5 px ring .5,.7,1.
- Entrance: tiles rise 24 px and fade.

## B2. PC: poster stage

| Piece | Geometry |
|---|---|
| Library name | [96,44,800,64], 44 px |
| Library chips | y 120, h 48, r 16, from x 560, gap 10; the row scrolls to keep focus between 560 and 1824 |
| Stage poster | [96,140,380,570] r 28, shadow 18/44/.35 |
| Stage text | title y 734, 32 px, 2 lines of 40; year or episode y 820, 22 px; progress [96,862,380,6] |
| Grid | 6 columns from x 560, posters 194x291 r 18, gap 20, first row y 204, clip y 184 to 1080 |

- The stage shows the focused title: change after 120 ms of rest, 180 ms cross-fade (`Hero`, `Look::Plain`). With focus on tabs or chips it keeps the last title.
- No names under posters: about 17 titles are in view, today 14 to 16.
- Focus: scale 1.08, ring, glow. Keep the focused row at least 60 px above the bottom.
- Load more: a poster-sized cell with `add` 48 and 20 px text.
- Loading: 12 resting plates. Empty: 24 px text centred in the grid, stage hidden.

## B3. TV: one shelf at a time

| Piece | Geometry |
|---|---|
| Art | [560,0,1360,765], `Look::Left`, no card behind the text |
| Kicker | y 150, 19 px |
| Logo or title | [96,184,720,100], sizes 72/54/40 |
| Facts | y 300, 22 px |
| Description | y 344, 3 lines of 32, 22 px, width 700 |
| Play, My list, Details | y 470, h 60, r 18 |
| Active shelf title | y 590, 30 px semibold |
| Cards | y 644 |
| Header | existing pill, h 60, y 44, right edge 1824 |

| Shelf | Card | Pitch | To next shelf |
|---|---|---|---|
| Wide | 384x216 r 18 | 408 | 378 |
| Poster | 176x264 r 16 | 196 | 426 |
| Top 10 | 176x264, inset 104 | 300 | 352 |
| Services | 204x98 r 17 | 219 | 132, no title |

- Captions 12 px under the card: 22 px, then 18 px.
- The active shelf always lands at y 590 (`glide`). Rows above fade: alpha = 1+(y−590)/140, clamped. Rows below are .70.
- The next shelf's title always shows, so the page never looks finished too early.
- Text and art follow the focused title, as `featured()` does now.
- Focus: scale 1.06, ring, glow.
- Movies, Library, search: today's grid in these colours.

## B4. Anime: opening cards

| Piece | Geometry |
|---|---|
| "Anime" | [96,44,500,64], 44 px |
| Shelf title | y 132, 34 px |
| Cards | y 188, covers 232x348 r 20, gap 20 |
| Focused card | opens to 660x348: cover on the left, text leaf of 428 on the right |
| Next shelf | 450 lower: title y 582, cards 638 to 986, fully visible |

- Leaf text starts 26 px after the cover, width 376: title 28 px semibold up to 2 lines of 34 from y 212; facts 19 px y 286; description 19 px, 6 lines of 27 from y 318; episode badge and Sub/Dub y 494. Its alpha is (z−.6)/.4.
- The leaf needs no extra picture, so nothing pops. AniList banners are too wide to crop here.
- `x(j)=96+Σ(i<j)(252+428·z_i)−scroll`; scroll target max(0,(j−1)·252). Focus rests in the second slot.
- No scale; the ring goes round the whole open card.
- Always use `cover`, also for Latest episodes, with the EP badge and a progress bar inset 16.
- Leave out the hero row, as Gallery does. Focus starts on the first shelf, which lands at y 132.

## B5. Launcher settings: columns

| Piece | Geometry |
|---|---|
| "Settings" | [96,60], 44 px |
| Categories (13) | x 96, y 150, pitch 60, icon 26, 24 px; no card |
| Current category | accent bar 4x32 at x 84, white text; others .62 |
| Focused category | white [84,y,344,54] r 16 |
| Category name | [470,60], 44 px; summary y 112, 20 px |
| Setting rows | x 470, w 700, y 160, h 72, 24 px, value 20 px right; 1 px lines white .10 instead of plates |
| Detail pane | glass [1220,160,604,864] r 32 |

- The list shows exactly 12 rows and scrolls by whole rows, so none is cut.
- Pane: icon 64 on a 104 plate; name 32 px; description 22 px, 5 lines of 32; then the choices, rows of 56 with a check on the current one. Switch settings show the switch; links show "OK opens".
- OK on a setting puts focus into the pane: draw today's `Options` panel inside the pane rectangle, without the slide. BACK returns to the row.
- Left and Right move between categories and rows, as in Sidebar.

## B6. Quick Settings: bottom deck

Glass [96, 1026−H, 1728, H], r 36. Y is its top.

| Piece | Geometry |
|---|---|
| Time | [124,Y+24,280,60], 56 px |
| Date, weather, second clock | Y+88 (20 px), Y+116, Y+140 (18 px) |
| Profile, screen off | 58 px circles, x 124 and 194, at the bottom of the content |
| Tiles | 4 columns: x 436+188·c, y Y+28+100·r, 176x88 r 22; wide 364 |
| Brightness | [1212,Y+28,584,64] r 22 |
| Round buttons | 8 a row: x 1212+75.1·c, y Y+108+74·r, 58 px |
| Hint line | [436,Y+H−44,748,28], 18 px |

- H = 28 + max(tileRows·100−12, 64+circleRows·74) + 52. The owner's nine buttons give 292, so 73% of the picture stays visible over HDMI.
- More than 3 rows of circles: scroll inside.
- Keep the cached layer, but give its texture and viewport this rectangle. `neighbor()` already works by position.
- Motion: up 36 px with a fade.
- Wi-Fi, sleep and similar panels open on the right as now, while the deck fades out.

## B7. Input picker: cards

- Up to 4 cards 300x180, r 28, y 806, gap 20, then a 120x180 "Manage" card (`sliders` 36, 18 px). The group is centred.
- Card: icon 64 at +24,+22; name 26 px at +98, width 252, ellipsis; "HDMI 3 · On" 18 px with a dot at +136. The current input has a 4x36 accent bar at the left edge and has focus on opening.
- Each card is its own glass; no sheet and no title.
- Left and Right move; Up and Down do the same, for habit.
- Focus: focus surface, ink, scale 1.06, glow.
- Empty: [680,846,560,100] with "Looking for HDMI inputs…" or "No HDMI inputs are visible.", Manage beside it.
- Motion: up 32 px with a fade.

## B8. Recents: side list

- Glass [96,(1080−H)/2,600,H], r 36, H = 138+92·n, up to 8 rows, then whole-row scrolling.
- Title 28 px at +32,+26. "Close all" 124x42 at the top right.
- Rows [116, top+92+92·i, 560, 84] r 20: icon tile 128x72 r 14, name 22 px (width 300), close circle 48 on the right, visible only on the focused row.
- Up and Down choose, OK opens, Right goes to close, Left goes back, Up from the first row reaches "Close all". These are the existing lanes 0, 1, 2.
- Closing: the row fades and the others move up in 180 ms.
- Empty: H 220 with the current text and Back.
- Motion: from 36 px left with a fade.

# C. Old themes

## All themes (default Home untouched)
1. **Panel over Quick Settings.** The picker (465 wide) lies crookedly on the drawer (440), with the drawer showing below. Fade the drawer out as the panel enters, as already done over HDMI, and use 440 at x 1452.
2. **Cut settings rows.** Sidebar ends in half a row. Clip at y 958 (8 rows) and draw `media-down` 24 px, .6, at y 976 when more follow.
3. **Bright header on dark pages.** On Apps, PC and Wallpapers the pill glows blue. Use Bar base 18, shade .78 there.
4. **Apps page.** The focused name touches the ring: move it from +10 to +22. Make "Hidden apps" a full tile (258x145 r 24) with the `apps` icon.
5. **Recents.** Tiles without a picture disappear (.094 on .12). Use white .12. Show the close button at full strength only on the focused app, others .35.
6. **PC progress bar.** It sticks out of the rounded corner. Inset 16, 16 px above the edge, h 6, track black .55.

## Aurora (settings and panels only)
1. Settings pane: base 28, shade .58 (now 40/.40). Descriptions .80 (now .72).
2. Quick Settings notes 17 px (now 16).

## Liquid Glass (today almost identical to Aurora)
1. Border .32, lit line .40, bottom line .10.
2. Shade: bars .36, Quick Settings .40, settings pane .50.
3. HDMI chips in glass by default.
4. Shadow 22/56/.34.

## Midnight
1. Flat black page: add a one-pass glow with dither, from .047,.051,.075 to .085,.115,.185 at the top centre, radius .9 of the width. On Home, the wallpaper at .16 below it.
2. Plates .125,.133,.180; resting rows white .10 everywhere. The picker uses .12 and the drawer .07 today.
3. Focus on rows and buttons: white surface plus cyan glow (.584,.906,.922,.35, blur 28), no gap and ring. The ring touches the button below in Quick Settings. Keep the ring on pictures.
4. Switches: cyan on, ink knob, instead of green.
5. Current tab: cyan bar 24x3 instead of the grey pill.

## Classic layout
1. Settings: flat black becomes the blurred wallpaper under base 9, shade .84. Sidebar and list sit on plates .11,.11,.11,.70, r 24.
2. HDMI chips use the dock's glass, at y 752, so the app name has air.
3. Header and dock shadow 10/28/.30.

## PC themes
1. All: clip at y 1080, not 1050, which leaves an empty band under the last row.
2. Home Theater: resting sidebar items transparent; only the current one filled (.20).
3. Native Stage (10 columns): use 9; names are cut too early.

## Catalog palettes
1. Default: the hero card is wallpaper-coloured glass pasted over the art. Use base 14,18,28, shade .74.
2. Liquid Glass: "My list" and "Details" vanish into the card. Use white .14.
3. Spotlight: draw a plate, white .07, r 30, at [182,149,454,673] until the poster arrives.

# Full-screen layers
- Home 1 plus .24 of glass.
- TV 1 plus .5 of art.
- Settings 1 plus .25.
- PC and Anime 1 plus posters.
- Quick Settings, picker and Recents add at most .3.

**For review:** pictures of Home with 1, 6 and 20 apps, Anime mid-shelf, the Quick Settings deck over a bright HDMI picture, and the field on the C4 to check for banding.
