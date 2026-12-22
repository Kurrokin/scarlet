<!-- Layouter report, 2026-12-22. Built in Scarlet (scarlet/src/tints.rs); the web part (sections 7 and 8) was built on 2026-12-22. -->
# New part C: Liquid Glass tints

Status 2026-12-22: built in Scarlet (`scarlet/assets/tints.json`, `scarlet/src/tints.rs`, `stain` in `ui.frag`) and in Aurora (`app/themes.css`, `test/tints.test.js`). Not seen on the TV yet.

The old part C is withdrawn. A and B stay as sent, and the Blue Crimson theme still ignores tints. "None" and "Classic" keep their code path and numbers.

All contrast figures are calculated from the formula, for all 24 combinations. Nothing has been seen on the TV yet.

## 1. Why it looks muddy today
The flat colour averages with the picture's own colour. Orange Medium over a night-blue wallpaper (26,46,128) gives **86,71,85**, a mauve grey. The new formula gives **67,29,12**, a clean dark orange. On a white wallpaper at 100 % transparency today's tints give white text only about 1.2 to 1.7:1.

## 2. The formula
Applied to the blurred picture, in this order:

1. **Shade:** mix towards neutral 22,22,22 by `s × keep`.
2. **Desaturate** by `d`, so the wallpaper's own colour no longer fights the tint.
3. **Multiply** by `K × m`. This sets the brightest the glass can get.
4. **Screen** with `A`, full at the top and .6 at the bottom. This keeps colour on a black wallpaper and gives a soft light from above.

Every step only darkens or caps each channel, so the white-wallpaper case below is the worst for any picture.

| Surface | s | m | A amount |
|---|---|---|---|
| Dock, tabs, clock, HDMI shortcuts | .30 | 1.00 (255) | 1 to .6 |
| Quick Settings | .34 | .80 (204) | 1 to .6 |
| Panels, dialogs, picker, settings cards, Recents | .38 | .80 (204) | 1 to .6 |
| Full-screen veil | .50 | .42 (107) | .55, no gradient |

| Strength | d |
|---|---|
| Light | .35 |
| Medium | .55 |
| Strong | .75 |

Glass transparency changes only the shade, so every step is safe, 100 % included.

## 3. Colours (0 to 255)
"Flat" is for surfaces over another app without a picture.

| Tint | Strength | A (screen) | K (multiply) | Flat |
|---|---|---|---|---|
| Blue | Light | 3,12,37 | 75,97,146 | 12,22,47 |
| | Medium | 5,21,64 | 53,90,180 | 11,28,70 |
| | Strong | 8,31,92 | 34,81,215 | 11,35,94 |
| Purple | Light | 15,7,36 | 104,89,143 | 25,17,46 |
| | Medium | 27,12,62 | 100,76,173 | 34,19,68 |
| | Strong | 38,18,89 | 96,63,204 | 42,22,91 |
| Pink | Light | 31,4,17 | 131,81,104 | 41,14,27 |
| | Medium | 54,7,30 | 150,64,100 | 60,14,36 |
| | Strong | 76,10,43 | 168,48,96 | 78,14,45 |
| Red | Light | 31,3,5 | 136,77,76 | 41,13,14 |
| | Medium | 54,5,9 | 160,57,54 | 61,11,14 |
| | Strong | 76,8,13 | 182,39,35 | 79,11,15 |
| Orange | Light | 30,10,1 | 128,90,65 | 39,20,9 |
| | Medium | 52,18,2 | 144,77,37 | 58,24,7 |
| | Strong | 74,26,3 | 158,65,12 | 75,29,4 |
| Gold | Light | 23,15,1 | 114,97,64 | 33,24,9 |
| | Medium | 41,27,2 | 118,89,35 | 47,32,6 |
| | Strong | 59,38,3 | 119,80,10 | 60,40,4 |
| Green | Light | 2,17,8 | 70,104,82 | 11,27,17 |
| | Medium | 4,30,14 | 45,100,64 | 9,36,19 |
| | Strong | 5,43,20 | 24,96,47 | 7,45,22 |
| Teal | Light | 1,16,20 | 64,103,108 | 9,26,29 |
| | Medium | 2,29,36 | 35,99,107 | 6,35,41 |
| | Strong | 3,41,51 | 10,94,105 | 4,44,53 |

**Light colour E and switched-on colour ON** (the same at every strength)

| Tint | E | ON | White on ON |
|---|---|---|---|
| Blue | 168,204,255 | 41,107,235 | 4.8 |
| Purple | 209,189,255 | 122,79,224 | 5.2 |
| Pink | 255,189,222 | 200,55,127 | 4.9 |
| Red | 255,189,184 | 201,48,44 | 5.3 |
| Orange | 255,209,158 | 184,90,16 | 4.7 |
| Gold | 255,230,158 | 148,106,10 | 4.9 |
| Green | 178,245,199 | 21,122,62 | 5.4 |
| Teal | 163,242,250 | 12,118,130 | 5.3 |

**Where E and ON go**

| Part | Value |
|---|---|
| Border, 1 px | E .34, over the tinted glass on all sides, corners included |
| Lit top line | bars E .30; Quick Settings and panels E .38 |
| Dark bottom line | black .16, panels and Quick Settings only |
| Resting row, tile, round button, slider | E .12, first pixel row E .16 |
| Current tab, selected row, "on" tile and icon disc | ON, with a 1 px line of E .55 |
| Switch | on: ON with that line, white knob; off: white .22 |
| Slider fill, progress | E |
| Secondary text | white .80 (now .72) |
| Focus | unchanged: white surface, dark text |

The line around ON matters: on a very bright wallpaper ON is close to the glass itself. The blue "on" disc and the green switch disappear from tinted glass.

## 4. How each reads
Bars, transparency 10 %. Bright is a snow picture (204,214,235), dark is nearly black (8,8,13).

| Tint, Medium | Bright | Dark | Character |
|---|---|---|---|
| Blue | 37,73,153 | 7,25,71 | clear cobalt / navy |
| Purple | 83,58,149 | 31,15,69 | violet / deep plum |
| Pink | 128,47,88 | 60,10,35 | raspberry / wine |
| Red | 132,40,43 | 60,8,12 | ruby / dark garnet |
| Orange | 123,63,26 | 57,21,4 | burnt orange / ember |
| Gold | 103,78,25 | 46,31,4 | bronze / dark amber |
| Green | 32,86,54 | 6,34,17 | emerald / pine |
| Teal | 24,85,97 | 4,33,41 | petrol / deep sea |

- **Light** is mostly neutral with a colour cast. **Strong** is stained glass.
- Gold and orange cannot be bright yellow or bright orange under white text. Their brightness comes from E: the edge, the lit line and the sliders.
- On dark wallpapers all eight keep a visible colour.

## 5. Contrast, white wallpaper, no shade at all

| White text on | Lowest of the 24 | Where |
|---|---|---|
| Bars | 4.80 | orange and gold Strong |
| Resting rows in Quick Settings and panels | 4.73 | gold Strong |
| Over white HDMI, flat glass, resting row | 4.58 | gold Strong |
| Veil | 11.6 | orange Strong |

- Secondary text (.80) is 3.6 to 4.6:1 in that worst case, so it is not covered by the 4.5 rule.
- E on the bars is at least 3.1:1.

## 6. Scarlet
```glsl
uniform vec3 tintMul;   // K*m
uniform vec3 tintAdd;   // A*amount
uniform vec4 tintLine;  // E; w = d, or -1 for None, Classic and Midnight
vec3 stain(vec3 v,float y){
 if(tintLine.w<0.)return v;
 v=mix(v,vec3(dot(v,vec3(.3,.59,.11))),tintLine.w)*tintMul;
 return 1.-(1.-v)*(1.-tintAdd*mix(1.,.6,y));
}
```
- `inside=stain(frosted*(1.-options.w)+color.rgb,tex.y)`, in the main path **and** in the early return for flat pieces, or the middle of a large panel stays untinted.
- `tex.y` must now carry the position in the surface: pass uv `[border,0,0,1]` from `glass()`, and move the lit-line alpha to a uniform. The veil passes a height of 0.
- With a tint: `side=0`, and border and lit line mix towards `tintLine.rgb` instead of white.
- `material()` returns only the shade for the eight colours: base 22, amount `s × keep`.
- Set the uniforms in `surface()`, with a flush when they change. That is about 3 extra batches on Home.
- Screen glass: amount `s ×` 1.4 / .9 / .55 / .2 for 10 / 30 / 50 / 100 %, as `--glass-keep` does on the web.
- No picture over HDMI: the Flat colour with alpha `.72+.22·keep`. Today's lower limit of .60 is too thin for white text.
- `quick.rs`, `preferences.rs`, `overlays.rs` and `home.rs` take row, ON and slider colours from one place instead of `SOFT`, `soft()` and the fixed blue.

## 7. Web
For the eight colours only. `--ta`, `--tk`, `--te`, `--ton`, `--tf` are the triples above; `--tm` is the grey for m; `--td` and `--ts` are d and s.

```css
background-origin: border-box;
background-color: transparent;
border-color: rgba(var(--te), .34);
background-image:
  linear-gradient(180deg, rgb(var(--ta)), rgba(var(--ta), .6)),
  linear-gradient(rgb(var(--tm)), rgb(var(--tm))),
  linear-gradient(rgb(var(--tk)), rgb(var(--tk))),
  linear-gradient(rgba(128,128,128,var(--td)), rgba(128,128,128,var(--td))),
  linear-gradient(rgba(22,22,22,calc(var(--ts)*var(--glass-keep))), rgba(22,22,22,calc(var(--ts)*var(--glass-keep)))),
  var(--glass-img);
background-blend-mode: screen, multiply, multiply, saturation, normal, normal;
background-size: 100% 100%, 100% 100%, 100% 100%, 100% 100%, 100% 100%, 1920px 1080px;
```
- **`glassAt()` in `app/main.js` writes three background positions.** With six layers the browser repeats them, and the third layer would slide away with the picture. Write five `0 0` and then the picture's position.
- Veil: first layer `rgba(var(--ta), .55)` at both ends.
- Remove the `--glass-color` values at `themes.css:495-502`, so the old flat layer does not lie on top.
- Without a baked picture, use `rgba(var(--tf), alpha)` and no blend modes: they do not work correctly over transparency.
- CSS `saturation` uses the same .3/.59/.11 weights as the shader, so both launchers should match to within rounding.
- `tv/tv-settings-glass.js` had its own copy of the old colours for LG's settings; the file was removed on 2026-12-22. Idea, not calculated: use the ON colours there at .30/.45/.60.

## 8. Order of work
1. One shared table for both launchers.
2. The formula in the shader and in CSS.
3. E and ON on rows, tabs, switches and sliders.
4. The flat colour over HDMI.

**For review:** the same Home and Quick Settings in Aurora and Scarlet for blue, orange and teal at Medium, on a white and on a black wallpaper, plus gold Strong at 100 % transparency. Check first that the TV's browser draws `background-blend-mode: saturation`.
