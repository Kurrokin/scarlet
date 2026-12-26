//! Catalog header, artwork and rails use Aurora's logical 1920 px canvas.
use super::*;
use crate::gl::Color;
/// How a catalog looks: Aurora's own glass with pills, or Midnight and Liquid Glass with a plain text header.
#[derive(Clone, Copy)]
pub(super) struct Theme<'a> {
    pub layout: &'a str,
    /// The launcher's glass theme.
    pub aurora: bool,
    /// Tabs as text on the left with a line under the current one (every layout but Watched, outside the glass theme).
    pub plain: bool,
    /// The header lies on hero art.
    pub over_art: bool,
    /// Without the chips of the layout (title pages).
    pub tabs_only: bool,
    /// TV (the owner, 2026-12-23): the tabs stand at the left edge, search and the rest stay at the right one.
    pub left: bool,
    pub accent: Color,
    /// The dynamic header takes the place of the catalog's own.
    pub bar: Option<bar::Dress<'a>>,
    /// The side bar of Apple TV's layout is there.
    pub side: bool,
}
impl Theme<'_> {
    /// A resting button or chip.
    fn leaf(&self, g: &Gpu) -> Color {
        if g.navy() {
            [0.72, 0.80, 1., 0.16]
        } else if self.aurora {
            [1., 1., 1., 0.13]
        } else if g.midnight {
            [0.188, 0.192, 0.239, 0.8]
        } else {
            [0.102, 0.161, 0.251, 0.88]
        }
    }
}
const DARK: Color = [0.047, 0.051, 0.075, 1.];
pub(super) fn header(
    g: &mut Gpu,
    row: &Row,
    focused: bool,
    theme: Theme<'_>,
    hits: &mut Vec<(Rect, Focus)>,
) {
    let end = row
        .items
        .iter()
        .position(|t| matches!(t.action, Channel(_)))
        .unwrap_or(row.items.len());
    let split = end - 3;
    if let Some(bar) = theme.bar {
        bar.paint(g, row, focused, theme.accent, hits)
    } else if theme.plain {
        if theme.over_art {
            g.top_shade()
        }
        const D: f32 = 57.6;
        let mut left = 69.;
        for (j, t) in row.items[..end].iter().enumerate() {
            if j == split {
                left = 1831.7 - 3. * D - 2. * 16.3
            }
            let round = !t.glyph.is_empty();
            let w = if round { D } else { 35.4 + g.measure(&t.title, 22) };
            let q = [left, 34.6, w, D];
            let on = focused && j == row.at && !g.unlit;
            if on {
                g.rect(q, D / 2., [1., 1., 1., 0.94])
            } else if round {
                g.rect(q, D / 2., [1., 1., 1., 0.14]);
                g.rect(grow(q, -1.), D / 2. - 1., [0.078, 0.082, 0.106, 0.8])
            }
            if round {
                g.icon(t.glyph, grow(q, -13.8), if on { INK } else { WHITE })
            } else {
                let c = if on {
                    INK
                } else if t.checked {
                    WHITE
                } else {
                    [0.867, 0.875, 0.91, 1.]
                };
                g.text(&t.title, q, 22, c, true);
                if t.checked && !on {
                    g.rect([left + w * 0.31, 34.6 + D - 5.8, w * 0.38, 3.5], 1.7, theme.accent)
                }
            }
            hits.push((q, Focus::Body(0, j)));
            left += w + if j < split { 4.8 } else { 16.3 };
        }
    } else {
        let width = |g: &mut Gpu, t: &Tile| {
            if t.glyph.is_empty() {
                52. + g.measure(&t.title, 20)
            } else {
                46.
            }
        };
        let nav = tabs_wide(g, row, split);
        let tools = 160.;
        // Blue Crimson keeps the tabs at the right edge, 10 px lower.
        let (x, dy) = if theme.layout == "Blue Crimson" { (1810. - nav - tools, 10.) } else { ((1920. - nav - tools - 14.) / 2., 0.) };
        let (x, right) = if theme.left { (96., 1824. - tools) } else { (x, x + nav + 14.) };
        g.glass([x, 34. + dy, nav, 60.], 30.);
        g.glass([right, 34. + dy, tools, 60.], 30.);
        let mut left = x + 7.;
        for (j, t) in row.items[..end].iter().enumerate() {
            if j == split {
                left = right + 7.
            }
            let w = width(g, t);
            let q = [left, 41. + dy, w, 46.];
            let on = focused && j == row.at && !g.unlit;
            let c = if on {
                INK
            } else if t.checked {
                WHITE
            } else {
                [1., 1., 1., 0.82]
            };
            if t.checked && !on && theme.layout == "Blue Crimson" {
                let c = g.accent();
                g.rect([left + w * 0.5 - 12., 83. + dy, 24., 3.], 1.5, c)
            } else if on || t.checked {
                g.rect(q, 23., [1., 1., 1., if on { 0.94 } else { 0.18 }])
            }
            if t.glyph.is_empty() {
                g.text(&t.title, q, 20, c, true)
            } else {
                g.icon(t.glyph, [left + 8., 49. + dy, 30., 30.], c)
            }
            hits.push((q, Focus::Body(0, j)));
            left += w + 4.;
        }
    }
    if theme.tabs_only {
        return;
    }
    // Gallery's chips share the line of its heading; Prime Video's start above the hero's edge.
    let (mut x, y) = if theme.layout == "Gallery" {
        (455., 119.)
    } else {
        (88.32, 108.)
    };
    for (j, t) in row.items.iter().enumerate().skip(end) {
        let w = (g.measure(&t.title, 21) + 54.).min(330.);
        let q = [x, y, w, 52.];
        let on = focused && row.at == j && !g.unlit;
        let (fill, ink) = if on {
            (WHITE, INK)
        } else if t.checked && g.black() {
            // White would look like the focus there.
            ([0.227, 0.216, 0.204, 1.], WHITE)
        } else if t.checked && theme.aurora {
            ([1., 1., 1., 0.3], WHITE)
        } else if t.checked {
            (theme.accent, INK)
        } else {
            (theme.leaf(g), WHITE)
        };
        if on && !theme.aurora {
            g.rect(grow(q, 6.), 32., WHITE);
            g.rect(grow(q, 3.), 29., DARK)
        }
        g.rect(q, 26., fill);
        g.text(&t.title, [x + 22., y, w - 44., 52.], 21, ink, true);
        hits.push((q, Focus::Body(0, j)));
        x += w + 14.
    }
}
pub(super) fn side(g: &mut Gpu, row: &Row, focused: bool, hits: &mut Vec<(Rect, Focus)>) {
    g.glass([0., 0., 326., 1080.], 0.);
    for (j, t) in row.items.iter().enumerate() {
        let y = if j + 3 >= row.items.len() {
            800. + (j + 3 - row.items.len()) as f32 * 76.
        } else {
            57. + j as f32 * 76.
        };
        let rect = [30., y, 266., 66.];
        let on = focused && row.at == j && !g.unlit;
        if on || t.checked {
            g.rect(rect, 16., if on { WHITE } else { SOFT })
        }
        let ink = if on { INK } else { WHITE };
        let x = if t.glyph.is_empty() {
            53.
        } else {
            g.icon(t.glyph, [48., y + 18., 30., 30.], ink);
            90.
        };
        g.text(
            if t.glyph == "media-refresh" {
                "Refresh"
            } else {
                &t.title
            },
            [x, y, 285. - x, 66.],
            23,
            ink,
            false,
        );
        hits.push((rect, Focus::Body(0, j)))
    }
}
/// The art behind a hero. It changes only when focus rests on a title for a moment and the new picture is ready, and then
/// crosses over, so moving quickly along a shelf never blanks the screen or loads pictures nobody sees. The full-width
/// decode has its own key: the same address is also a small card picture (curl never sends a fragment).
/// Whole with rounded corners, melting into the page below, below and to the left, or with a title page's shades.
pub(super) enum Look {
    Plain(f32),
    Bottom,
    Left,
    Page,
    /// A poster, higher than its place: the upper part of it, melting into the page on the left and below.
    Poster,
}
#[derive(Default)]
pub(in crate::shell) struct Hero {
    shown: String,
    old: String,
    asked: String,
    rest: f32,
    fade: f32,
    /// It was drawn before: the page is open.
    begun: bool,
    /// The featured title changed by itself: since when, and the one before.
    pub(in crate::shell) turn: Option<(Instant, Tile)>,
}
/// How long that takes, in seconds.
const TURN: f32 = 0.3;
impl Hero {
    /// The address of the picture shown until `url` is there; empty when there was none.
    pub(super) fn before(&self, url: &str) -> &str {
        [&self.shown, &self.old]
            .into_iter()
            .filter_map(|k| k.strip_suffix("#hero"))
            .find(|k| *k != url)
            .unwrap_or("")
    }
    /// How far a change by itself has come, 0 to 1.
    fn turning(&self) -> Option<f32> {
        self.turn.as_ref().map(|t| t.0.elapsed().as_secs_f32() / TURN).filter(|t| *t < 1.)
    }
    /// The titles whose words are drawn now, and how strong: the one before goes first, then the new one comes.
    pub(super) fn words<'a>(&'a self, now: &'a Tile) -> impl Iterator<Item = (&'a Tile, f32)> {
        let both = match (self.turning(), &self.turn) {
            (Some(t), Some((_, old))) => {
                let c = ((t - 0.25) / 0.75).clamp(0., 1.);
                [(old, (1. - t / 0.35).max(0.)), (now, c * (2. - c))]
            }
            _ => [(now, 0.), (now, 1.)],
        };
        both.into_iter().filter(|w| w.1 > 0.)
    }
    /// The picture of the title that is next, once this one stands: text and picture then change together.
    pub(super) fn ahead(&self, g: &Gpu, images: &mut Images<'_>, row: Option<&Row>) {
        if self.asked != self.shown || self.fade < 100. {
            return;
        }
        let Some(pips) = row.map(|r| r.items.get(3..).unwrap_or_default()) else { return };
        let pips: Vec<&Tile> = pips.iter().filter(|t| matches!(t.action, Featured(4..))).collect();
        let Some(now) = pips.iter().position(|t| t.checked) else { return };
        let next = pips[(now + 1) % pips.len()];
        if pips.len() < 2 {
            return;
        }
        let picture = if next.about.is_empty() { String::new() } else { format!("{}#hero", next.about) };
        for (key, w, h) in [(picture.as_str(), 1280, 720), (next.note.as_str(), 520, 140)] {
            if !key.is_empty() && !g.cached(key) && !images.failed.contains_key(key) {
                images.want(key, w, h)
            }
        }
    }
    pub(super) fn draw(
        &mut self,
        g: &mut Gpu,
        images: &mut Images<'_>,
        url: &str,
        size: [u32; 2],
        q: Rect,
        look: Look,
        dt: f32,
    ) -> bool {
        let first = !std::mem::replace(&mut self.begun, true);
        if self.asked.strip_suffix("#hero").unwrap_or("") != url {
            self.asked = if url.is_empty() {
                String::new()
            } else {
                format!("{url}#hero")
            };
            self.rest = 0.
        }
        self.rest += dt;
        let mut moving = false;
        if self.asked != self.shown {
            if self.asked.is_empty()
                || g.cached(&self.asked)
                || images.failed.contains_key(&self.asked)
            {
                self.old = std::mem::replace(&mut self.shown, self.asked.clone());
                // The very first one of a page that opens is there at once, like its cards, when its picture is.
                self.fade = if first && g.settled(&self.shown) { 100. } else { 0. }
            } else if self.rest >= 0.12 || self.shown.is_empty() {
                images.want(&self.asked, size[0], size[1])
            } else {
                moving = true
            }
        } else if !g.cached(&self.shown) {
            images.want(&self.shown, size[0], size[1])
        }
        match self.turning() {
            Some(t) => {
                moving = true;
                if self.asked == self.shown {
                    self.fade = 100. * t * t * (3. - 2. * t)
                }
            }
            None => moving |= ease(&mut self.fade, 100., dt),
        }
        let alpha = g.alpha;
        let picture = |g: &mut Gpu, key: &str| match look {
            Look::Plain(radius) => g.image(key, q, radius, true),
            Look::Left => g.hero(key, q, 1.),
            Look::Bottom => g.hero(key, q, 0.),
            Look::Page => g.hero(key, q, 2.),
            Look::Poster => g.hero(key, q, 3.),
        };
        if self.fade < 100. && !self.old.is_empty() {
            // With no picture to take its place it fades out. Else it goes at the end: the edges of the new one are see-through.
            let t = self.fade / 100.;
            g.alpha = alpha * if g.cached(&self.shown) { 1. - t.powi(4) } else { 1. - t };
            picture(g, &self.old);
            g.alpha = alpha
        }
        if !self.shown.is_empty() {
            g.alpha = alpha * self.fade / 100.;
            picture(g, &self.shown);
            g.alpha = alpha
        }
        moving
    }
}
/// How wide the tabs are, for what stands beside them.
fn tabs_wide(g: &mut Gpu, row: &Row, n: usize) -> f32 {
    10. + row.items[..n].iter().map(|t| if t.glyph.is_empty() { 56. + g.measure(&t.title, 20) } else { 50. }).sum::<f32>()
}
/// The room Blue Crimson's tabs leave for the name of the page: right of them on TV, left of them on Anime.
pub(super) fn beside_tabs(g: &mut Gpu, row: &Row, left: bool) -> (f32, f32) {
    let nav = tabs_wide(g, row, row.items.len() - 3);
    if left { (96. + nav + 32., 1640.) } else { (96., 1626. - nav) }
}
/// Play, My list and Details with their names, then the marks: every hero but Watched's.
pub(super) fn actions(
    g: &mut Gpu,
    row: &Row,
    focused: bool,
    (saved, anime): (bool, bool),
    theme: Theme<'_>,
    [x, y]: [f32; 2],
    hits: &mut Vec<(Rect, Focus)>,
) {
    let mut left = x;
    let mut right = x + 708. - (row.items.len() - 3) as f32 * 26. - 24.;
    for (j, t) in row.items.iter().enumerate() {
        let on = focused && row.at == j && !g.unlit;
        if j > 2 {
            let w = if t.checked { 50. } else { 26. };
            let q = [right, y + 12., w, 38.];
            if on {
                g.rect(q, 19., [1., 1., 1., 0.24])
            }
            g.rect(
                [q[0] + 5., q[1] + 15., w - 10., 8.],
                4.,
                if t.checked || on {
                    WHITE
                } else {
                    [1., 1., 1., 0.48]
                },
            );
            hits.push((q, Focus::Body(1, j)));
            right += w;
            continue;
        }
        let (glyph, label) = match j {
            0 if anime => ("media-play", "Watch now"),
            0 => ("media-play", "Play"),
            1 if saved => ("media-check", "In my list"),
            1 => ("media-plus", "My list"),
            _ => ("media-info", "Details"),
        };
        let w = g.bold(|g| g.measure(label, 22)) + 82.;
        let q = [left, y, w, 62.];
        // Corners and fills of Aurora's .btn: Play is brighter at rest, or in the theme's accent.
        let first = j == 0;
        let bright = matches!(theme.layout, "Netflix" | "Apple TV");
        let radius = match theme.layout {
            "Netflix" if first || !theme.aurora => 7.,
            "Apple TV" => 31.,
            _ if theme.aurora && !first => 18.,
            _ => 16.,
        };
        let (fill, ink) = if theme.aurora {
            match (on, first) {
                (true, _) => (WHITE, INK),
                (_, true) => ([1., 1., 1., 0.26], WHITE),
                _ => (theme.leaf(g), WHITE),
            }
        } else if first {
            (if bright { WHITE } else { theme.accent }, INK)
        } else {
            (theme.leaf(g), WHITE)
        };
        if on && !theme.aurora {
            g.rect(grow(q, 6.), radius + 6., WHITE);
            g.rect(grow(q, 3.), radius + 3., DARK)
        }
        g.rect(q, radius, fill);
        g.icon(glyph, [left + 24., y + 19., 24., 24.], ink);
        g.title(label, [left + 56., y, w - 66., 62.], 22, ink, false);
        hits.push((q, Focus::Body(1, j)));
        left += w + 12.;
    }
}
pub(super) fn saved(data: &Data, item: &Value) -> bool {
    let key = if item["catalog"] == "anime" {
        "list-anime"
    } else {
        "list-tv"
    };
    list(&get(data, key)["items"])
        .iter()
        .any(|v| v["key"] == item["initialId"] || v["anime_id"] == item["initialId"])
}
/// The line under a hero's title (Aurora .meta): the rating in gold, year, format, genres and a small tag.
pub(super) fn meta(g: &mut Gpu, item: &Value, note: &str, q: Rect, size: u16, color: Color) {
    facts(g, item, note, q, size, color, true)
}
/// The same line, for a place that shows the genres somewhere else without them and the tag.
pub(super) fn facts(g: &mut Gpu, item: &Value, note: &str, [x, y, w, h]: Rect, size: u16, color: Color, whole: bool) {
    let score = item["score"].as_f64().filter(|n| *n > 0.).map(|n| format!("★ {:.1}", n / 10.)).unwrap_or_default();
    let year = year(&item["year"]).map(|n| n.to_string()).unwrap_or_default();
    let genres = if whole { strv(&item["genres"]) } else { "" };
    // The episode, for the title watched last.
    let parts = [(strv(&item["watchedAt"]), WHITE), (score.as_str(), [1., 0.835, 0.443, 1.]), (year.as_str(), color), (strv(&item["format"]), color), (genres, color)];
    if parts.iter().all(|p| p.0.is_empty()) {
        return g.text(note, [x, y, w, h], size, color, false);
    }
    let end = x + w;
    let mut left = x;
    for (i, (text, color)) in parts.iter().filter(|p| !p.0.is_empty()).enumerate() {
        // What does not fit goes together with its dot; a short word that fits stays ("TV").
        let start = if i > 0 { left + 35.4 } else { left };
        let whole = g.measure(text, size) + 1.;
        let n = whole.min(end - start);
        if n < whole && n < 40. {
            return;
        }
        if i > 0 {
            g.rect([left + 15.4, y + h / 2. - 2.3, 4.6, 4.6], 2.3, [0.82, 0.82, 0.843, 1.]);
        }
        left = start;
        g.text(text, [left, y, n, h], size, *color, false);
        left += n
    }
    let tag = if whole { strv(&item["tag"]) } else { "" };
    let n = g.measure(tag, 17) + 18.;
    if !tag.is_empty() && left + 15. + n < end {
        let q = [left + 15., y + h / 2. - 14., n, 28.];
        g.rect(q, 6.5, [1., 1., 1., 0.18]);
        g.text(tag, q, 17, WHITE, true)
    }
}
/// The largest of a hero's title sizes that fits the width.
fn fit(g: &mut Gpu, title: &str, sizes: [u16; 3], width: f32) -> u16 {
    g.bold(|g| {
        sizes
            .into_iter()
            .find(|s| g.measure(title, *s) <= width)
            .unwrap_or(sizes[2])
    })
}
/// A hero's title on one line, in the largest of its sizes that fits. A title too long for the smallest one takes two lines,
/// in that size and with the tops given.
pub(super) fn headline(
    g: &mut Gpu,
    title: &str,
    q: Rect,
    sizes: [u16; 3],
    width: f32,
    tops: [f32; 2],
) {
    let size = fit(g, title, sizes, width);
    if size > sizes[2] || g.bold(|g| g.measure(title, size)) <= width {
        return g.title(title, q, size, WHITE, false);
    }
    let lines = g.bold(|g| preferences::wrap(g, title, size, width));
    let rest = lines[1..].join(" ");
    for (line, top) in [&lines[0], &rest].into_iter().zip(tops) {
        g.title(line, [q[0], top, q[2], size as f32 + 6.], size, WHITE, false)
    }
}
/// A few lines of text, cut with an ellipsis.
pub(super) fn paragraph(
    g: &mut Gpu,
    text: &str,
    [x, y, w, pitch]: Rect,
    size: u16,
    color: Color,
    lines: usize,
) {
    for (i, line) in cut(g, text, w, size, lines).iter().enumerate() {
        g.text(line, [x, y + pitch * i as f32, w, pitch], size, color, false)
    }
}
/// The lines of a paragraph.
pub(super) fn cut(g: &mut Gpu, text: &str, w: f32, size: u16, lines: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(lines);
    let space = g.measure(" ", size);
    let mut words = text.split_whitespace().peekable();
    for i in 0..lines {
        let mut line = String::new();
        let mut length = 0.;
        while let Some(word) = words.peek() {
            let n = g.measure(word, size);
            if !line.is_empty() && length + space + n > w - 16. {
                break;
            }
            if !line.is_empty() {
                line.push(' ');
                length += space
            }
            length += n;
            line.push_str(word);
            words.next();
        }
        if line.is_empty() {
            break;
        }
        if i + 1 == lines && words.peek().is_some() {
            line.push('…')
        }
        out.push(line)
    }
    out
}
#[allow(clippy::too_many_arguments)]
pub(super) fn featured(
    g: &mut Gpu,
    images: &mut Images<'_>,
    hero: &mut Hero,
    rows: &[Row],
    at: usize,
    theme: Theme<'_>,
    data: &Data,
    dt: f32,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let layout = theme.layout;
    let (dx, dy) = (
        // Without the card its text starts where the shelves do.
        if theme.side { 296. } else { 0. } - if g.midnight { 30. } else { 0. },
        if layout == "Prime Video" { 38. } else { 0. },
    );
    // The page's own title, until focus is on a shelf: then the title under focus.
    let row = &rows[at.max(1)];
    let tile = if row.key == "hero" {
        row.items.first()
    } else {
        row.selected()
    };
    let Some(t) = tile else { return false };
    let Detail(item) = &t.action else {
        return false;
    };
    let area = [0., 0., 1920., 650.];
    let moving = hero.draw(
        g,
        images,
        strv(&item["banner"]),
        [1280, 720],
        area,
        if g.midnight { Look::Left } else { Look::Bottom },
        dt,
    );
    if !g.midnight {
        g.glass([88. + dx, 140. + dy, 768., 395.], 34.)
    }
    g.icon("media-trend", [118. + dx, 171. + dy, 27., 27.], theme.accent);
    if at <= 1 {
        hero.ahead(g, images, rows.get(1));
    }
    let short = crate::shell::shelves::short(&row.title);
    let kicker = if row.key == "hero" && row.title != crate::model::LAST_WATCHED { "Trending now" } else { &short };
    g.bold(|g| {
        g.label(
            kicker,
            [157. + dx, 168. + dy, 650., 33.],
            19,
            theme.accent,
            2.6,
        )
    });
    let big = match layout {
        "Netflix" => 70,
        "Prime Video" => 58,
        "Apple TV" => 61,
        _ => 76,
    };
    let alpha = g.alpha;
    for (t, strength) in hero.words(t) {
        let Detail(item) = &t.action else { continue };
        g.alpha = alpha * strength;
        let name = if layout == "Netflix" { t.title.to_uppercase() } else { t.title.clone() };
        headline(g, &name, [117. + dx, 211. + dy, 708., 74.], [big, 54, 39], 700., [203. + dy, 245. + dy]);
        meta(g, item, &t.note, [118. + dx, 290. + dy, 700., 34.], 22, [0.933, 0.929, 0.957, 1.]);
        paragraph(g, strv(&item["description"]), [118. + dx, 334. + dy, 706., 32.], 22, SUB, 3)
    }
    g.alpha = alpha;
    if let Some(row) = rows.get(1).filter(|r| r.key == "hero") {
        actions(
            g,
            row,
            at == 1,
            (saved(data, item), item["catalog"] == "anime"),
            theme,
            [118. + dx, 454. + dy],
            hits,
        )
    }
    moving
}

pub(super) fn preview(
    g: &mut Gpu,
    images: &mut Images<'_>,
    hero: &mut Hero,
    row: &Row,
    dt: f32,
) -> bool {
    let Some(t) = row.selected() else {
        return false;
    };
    let q = [182., 149., 454., 673.];
    let moving = hero.draw(g, images, &t.icon, [460, 680], q, Look::Plain(30.), dt);
    g.title(&t.title, [64., 841., 690., 70.], 40, WHITE, true);
    g.text(&t.note, [64., 911., 690., 38.], 22, SUB, true);
    if let Detail(item) = &t.action {
        let lines = preferences::wrap(g, strv(&item["description"]), 21, 600.);
        for (i, line) in lines.iter().take(2).enumerate() {
            let cut = if i == 1 && lines.len() > 2 { "…" } else { "" };
            g.text(
                &format!("{line}{cut}"),
                [84., 957. + 32. * i as f32, 650., 32.],
                21,
                SUB,
                true,
            )
        }
    }
    moving
}

#[allow(clippy::too_many_arguments)]
pub(super) fn watched(
    g: &mut Gpu,
    images: &mut Images<'_>,
    hero: &mut Hero,
    row: &Row,
    focused: bool,
    y: f32,
    data: &Data,
    dt: f32,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let title = &row.items[0];
    let Detail(item) = &title.action else {
        return false;
    };
    let moving = hero.draw(
        g,
        images,
        strv(&item["banner"]),
        [1280, 720],
        [440., y, 1480., 662.],
        Look::Left,
        dt,
    );
    hero.ahead(g, images, Some(row));
    let dx = if g.midnight {
        0.
    } else {
        g.glass([100., y + 116., 768., 470.], 34.);
        38.
    };
    let x = 100. + dx;
    let alpha = g.alpha;
    for (t, strength) in hero.words(title) {
        let Detail(item) = &t.action else { continue };
        g.alpha = alpha * strength;
        let logo = strv(&item["logo"]);
        if logo.is_empty() || images.failed.contains_key(logo) {
            headline(g, &t.title, [x, y + 178., 700., 110.], [76, 54, 42], 690., [y + 184., y + 234.])
        } else if !g.logo(logo, [x, y + 146., 518., 140.]) {
            images.want(logo, 520, 140)
        }
        meta(g, item, &t.note, [x, y + 300., 692., 44.], 22, [0.933, 0.929, 0.957, 1.]);
        paragraph(g, strv(&item["description"]), [x, y + 362., 700., 32.], 22, WHITE, 3)
    }
    g.alpha = alpha;
    let saved = saved(data, item);
    // My list and Details share a glass capsule (Aurora .duo).
    let duo = [x + 195., y + 491., 137., 65.];
    g.rect(duo, 32.5, [1., 1., 1., 0.2]);
    g.rect(grow(duo, -1.), 31.5, [0.1, 0.105, 0.14, 0.72]);
    g.rect([x + 263., y + 511., 1., 24.], 0., [1., 1., 1., 0.33]);
    let mut left = 1810. - row.items.len().saturating_sub(4) as f32 * 32. - 91.;
    for (j, t) in row.items.iter().enumerate() {
        let on = focused && row.at == j && !g.unlit;
        let q = match j {
            0 => [x, y + 491., 175., 65.],
            1 => [x + 195., y + 491., 68., 65.],
            2 => [x + 264., y + 491., 68., 65.],
            _ => {
                let w = if j == 3 {
                    47.
                } else if t.checked {
                    58.
                } else {
                    32.
                };
                let q = [left, y + 534., w, 44.];
                left += w;
                q
            }
        };
        let duo = matches!(j, 1 | 2);
        if on && !duo {
            g.rect(grow(q, 5.), 36., WHITE);
            g.rect(grow(q, 2.), 34., INK);
        }
        if j < 4 {
            let glyph = match j {
                0 => "media-play",
                1 if saved => "media-check",
                1 => "media-plus",
                2 => "media-info",
                _ if get(data, "featured-paused") == true => "media-play",
                _ => "media-pause",
            };
            let ink = if j == 0 || (duo && on) { INK } else { WHITE };
            if !duo {
                let fill = if j == 0 { WHITE } else { [0.15, 0.16, 0.2, 0.92] };
                g.rect(q, q[3] * 0.5, fill)
            } else if on {
                g.rect([q[0] + 6.5, q[1] + 5., 55., 55.], 27.5, WHITE)
            }
            g.icon(
                glyph,
                [
                    q[0] + if j == 0 { 33. } else { (q[2] - 24.) * 0.5 },
                    q[1] + (q[3] - 24.) * 0.5,
                    24.,
                    24.,
                ],
                ink,
            );
            if j == 0 {
                g.title("Play", [x + 66., q[1], 90., 65.], 26, INK, false);
            }
        } else {
            g.rect(
                [q[0] + 7., q[1] + 18., q[2] - 14., 8.],
                4.,
                if t.checked { WHITE } else { [1., 1., 1., 0.48] },
            );
        }
        if q[1] > 104. {
            hits.push((q, Focus::Body(1, j)))
        }
    }
    moving
}
/// The text of a title page above its episodes (title_page.rs).
pub(in crate::shell) struct Words {
    pub(in crate::shell) banner: String,
    /// The large picture is the title's poster (PC, "Title page").
    pub(in crate::shell) poster: bool,
    /// The key of the title's own colours.
    pub(super) wash: String,
    pub(super) logo: String,
    /// The rating, the date and the genre under the title, each with its icon.
    pub(super) line: [(&'static str, String); 4],
    /// Name, lines and height of each fact, and the height of all.
    pub(super) facts: Vec<(&'static str, Vec<String>, f32)>,
    pub(super) height: f32,
    pub(super) about: Vec<String>,
    pub(super) season: String,
}
/// The details of the title: Anime keeps them in another place.
fn details(data: &Data) -> &Value {
    let result = &get(data, "detail")["result"];
    &result[if get(data, "selection")["catalog"] == "anime" { "anime" } else { "title" }]
}
impl Words {
    pub(super) fn new(g: &mut Gpu, data: &Data, episodes: usize) -> Self {
        let d = get(data, "selection");
        let meta = details(data);
        let anime = d["catalog"] == "anime";
        let artwork = |kind: &str| {
            list(&meta["artworks"])
                .iter()
                .find(|w| {
                    w["image_type"] == kind
                        && strv(&w["url"]).starts_with("https://")
                        && (kind != "clearart" || w["source"] == "tmdb")
                })
                .map(|w| &w["url"])
                .unwrap_or(&Value::Null)
        };
        let banner = [
            artwork("background"),
            artwork("fanart"),
            &meta["banner_image"],
            &meta["banner"],
            &d["banner"],
            &d["cover"],
        ]
        .into_iter()
        .map(strv)
        .find(|s| !s.is_empty())
        .unwrap_or("")
        // The size the shelves use: an original can be a 4K file.
        .replace("/t/p/original/", "/t/p/w1280/");
        // PC's art is often a frame of an episode: its title page stands before the poster.
        let poster = if d["catalog"] == "pc" && crate::shell::pc::episode_view(data) == "Title page" { strv(&d["poster"]) } else { "" };
        let banner = if poster.is_empty() { banner } else { poster.to_owned() };
        let logo = if meta["logo"].is_string() { &meta["logo"] } else { artwork("clearart") };
        let score = meta["average_score"]
            .as_f64()
            .filter(|n| *n > 0.)
            .map(|n| format!("{:.1}", n / 10.));
        let names = |k: &str, n: usize| {
            list(&meta[k])
                .iter()
                .take(n)
                .map(strv)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let year = year(&meta["season_year"])
            .or_else(|| year(&meta["start_date"]["year"]))
            .or_else(|| year(&d["year"]))
            .map(|n| n.to_string())
            .unwrap_or_default();
        let from = &meta["start_date"];
        let first = if let (Some(y), Some(m)) = (from["year"].as_u64(), from["month"].as_u64()) {
            short_date(&format!("{y:04}-{m:02}-{:02}", from["day"].as_u64().unwrap_or(1)))
        } else {
            short_date(strv(&meta["released"]))
        };
        let first = if first.is_empty() { year.clone() } else { first };
        let mut line = [
            ("media-star", score.clone().unwrap_or_default()),
            ("", if anime { year } else { first.clone() }),
            ("", names("genres", 1)),
            ("", if anime && meta["dubbed"] == true { "Dub".into() } else { String::new() }),
        ];
        let kind = match strv(&d["format"]) {
            "TV" => "Series",
            kind => kind,
        };
        let runtime = meta["runtime"]
            .as_u64()
            .or_else(|| meta["duration"].as_u64())
            .map(|n| format!("{n} min"))
            .unwrap_or_default();
        let audio = [("subbed", "Japanese"), ("dubbed", "English dub")]
            .into_iter()
            .filter(|(k, _)| meta[*k] == true)
            .map(|(_, name)| name)
            .collect::<Vec<_>>()
            .join(" · ");
        let rating = score.map(|n| format!("{n} / 10")).unwrap_or_default();
        // Aurora's own facts, in its order.
        let pc = d["catalog"] == "pc";
        let facts = if pc {
            // The year stands under the title already.
            let all = list(get(data, "pc-episodes"));
            let count = |n: usize| if all.is_empty() { "…".to_owned() } else { n.to_string() };
            let seen = all.iter().filter(|e| e["watched"] == true).count();
            if !poster.is_empty() {
                // A card would lie over the face on the poster: under the title there is room for the numbers.
                let some = |n: usize, one: &str, more: &str| match n { 0 => String::new(), 1 => format!("1 {one}"), n => format!("{n} {more}") };
                line = [("", first.clone()), ("", some(crate::shell::pc::seasons(data).0.len(), "season", "seasons")), ("", some(all.len(), "episode", "episodes")),
                    ("", if seen == 0 { String::new() } else if seen == all.len() { "Watched".into() } else { format!("{seen} watched") })];
                vec![]
            } else { vec![
                ("Seasons", count(crate::shell::pc::seasons(data).0.len())),
                ("Episodes", count(all.len())),
                ("Watched", if all.is_empty() { "…".into() } else { format!("{seen} of {}", all.len()) }),
            ] }
        } else if anime {
            vec![
                ("Type", kind.to_owned()),
                ("Status", strv(&meta["status"]).to_owned()),
                ("First aired", first),
                ("Episodes", if episodes == 0 { String::new() } else { episodes.to_string() }),
                ("Genres", names("genres", 4)),
                (
                    "Studio",
                    list(&meta["studios"])
                        .iter()
                        .filter(|s| s["is_main"] == true)
                        .map(|s| strv(&s["name"]))
                        .filter(|s| !s.is_empty())
                        .take(2)
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                ("Audio", audio),
            ]
        } else {
            vec![
                ("Type", kind.to_owned()),
                (if d["format"] == "Movie" { "Released" } else { "First aired" }, first),
                ("Genres", names("genres", 3)),
                ("Rating", rating),
                ("Runtime", runtime),
                ("Cast", names("cast", 3)),
            ]
        };
        // Up to three lines where one is too short; the panel ends level with the buttons.
        let facts: Vec<_> = facts
            .into_iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(label, text)| {
                let mut lines = preferences::wrap(g, &text, 19, 274.);
                if lines.len() > 3 {
                    let rest = lines.split_off(2).join(" ");
                    lines.push(rest)
                }
                let height = 34. + 24. * lines.len() as f32;
                (label, lines, height)
            })
            .collect();
        let about = if strv(&meta["description"]).is_empty() { &d["description"] } else { &meta["description"] };
        Self {
            wash: format!("{banner}#wash"),
            poster: !poster.is_empty(),
            banner,
            logo: strv(logo).into(),
            line,
            height: facts.iter().map(|f| f.2).sum(),
            facts,
            about: cut(g, strv(about), 1000., 25, 4),
            season: match if pc { Some(crate::shell::pc::seasons(data)).filter(|s| s.0.len() > 1).map(|s| s.1) } else { meta["season"].as_u64() } {
                Some(0) => "Specials".into(),
                Some(n) => format!("Season {n}"),
                None => String::new(),
            },
        }
    }
}
