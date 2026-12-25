//! Blue Crimson: the layouts of TV, Anime, PC and the settings pages (docs/design-blue-crimson.md).
use super::*;

/// Where a catalog page is.
pub(super) struct Shelves<'a> {
    pub at: usize,
    pub theme: catalog::Theme<'a>,
    pub data: &'a Data,
    pub dt: f32,
    /// Name and summary of a list: the pages behind the tabs (Movies, Library, Discover, …), a service or a search.
    pub list: Option<(&'a str, &'a str)>,
    /// Under an open panel nothing here looks focused.
    pub quiet: bool,
    /// How far down it is, how fast it moves and where to.
    pub scroll: (&'a mut f32, &'a mut f32, &'a mut f32),
}
/// A strip along the bottom of a card with how far it was watched, and its episode in the corner.
fn marks(g: &mut Gpu, t: &Tile, [x, y, w, h]: Rect) {
    if t.progress > 0. {
        let c = g.accent();
        g.rect([x + 16., y + h - 20., w - 32., 6.], 3., [0., 0., 0., 0.55]);
        g.rect([x + 16., y + h - 20., ((w - 32.) * t.progress).max(6.), 6.], 3., c)
    }
    if !t.about.is_empty() {
        let wide = g.measure(&t.about, 18) + 22.;
        let q = [x + 12., y + h - if t.progress > 0. { 62. } else { 43. }, wide, 31.];
        g.rect(q, 9., [0.043, 0.055, 0.133, 0.86]);
        g.text(&t.about, q, 18, WHITE, true)
    }
}
fn hit(hits: &mut Vec<(Rect, Focus)>, [x, y, w, h]: Rect, top: f32, f: Focus) {
    let (l, r, t, b) = (x.max(0.), (x + w).min(1920.), y.max(top), (y + h).min(1080.));
    if r > l && b > t {
        hits.push(([l, t, r - l, b - t], f))
    }
}
/// The name of a list, where the first page of Anime has its own, and what it is filtered by.
pub(super) fn heading(g: &mut Gpu, header: &Row, theme: catalog::Theme<'_>, (title, summary): (&str, &str)) {
    let left = theme.left && theme.bar.is_none();
    let (start, end) = theme.bar.map_or_else(|| catalog::beside_tabs(g, header, left), |d| d.bar.beside());
    // Right beside the tabs the one that is on says the name already: only the filters stand there.
    if left && header.items.iter().any(|t| t.checked && t.glyph.is_empty() && t.title == title) {
        g.text(summary, [start, 48., (end - start).max(0.), 52.], 22, SUB, false);
        return;
    }
    // On the line of the header above it.
    let y = theme.bar.map_or(74., |d| d.bar.middle()) - 30.;
    let room = (end - start).clamp(0., 500.);
    g.text(title, [start, y, room, 64.], 44, WHITE, false);
    let x = start + g.measure(title, 44).min(room) + 28.;
    g.text(summary, [x, y + 14., (end - x).max(0.), 52.], 21, SUB, false)
}
/// The buttons that end a list; without titles they say so.
fn tools(g: &mut Gpu, r: &Row, i: usize, on: bool, y: f32, hits: &mut Vec<(Rect, Focus)>) {
    let mut x = 96.;
    for (j, t) in r.items.iter().enumerate() {
        let q = [x, y, g.measure(&t.title, 22) + 60., 60.];
        let on = on && j == r.at && !g.unlit;
        if on {
            g.focus(q, 17.)
        } else {
            g.leaf(q, 17.)
        }
        g.text(&t.title, q, 22, if on { INK } else { WHITE }, true);
        hit(hits, q, 0., Focus::Body(i, j));
        x += q[2] + 16.
    }
}
/// A list without titles: what happened, and what can be done.
fn nothing(g: &mut Gpu, r: &Row, on: bool, hits: &mut Vec<(Rect, Focus)>) {
    g.title(&r.title, [96., 190., 1200., 44.], 34, WHITE, false);
    tools(g, r, 1, on, 262., hits)
}
/// TV: the title under focus fills the page, with one shelf at a time under it.
pub(super) fn tv(
    g: &mut Gpu,
    images: &mut Images<'_>,
    hero: &mut catalog::Hero,
    rows: &mut [Row],
    s: Shelves<'_>,
    hits: &mut Vec<(Rect, Focus)>,
) -> bool {
    let Shelves { at, theme, data, dt, list, quiet, scroll: (pos, speed, goal) } = s;
    if let Some(list) = list {
        heading(g, &rows[0], theme, list);
        if rows[1].key == "tools" {
            nothing(g, &rows[1], at == 1 && !quiet, hits);
            return false;
        }
    }
    // At the buttons that end a list its last titles stay.
    let shelf = if rows[at].key == "tools" { at - 1 } else { at };
    let own = usize::from(rows[1].key == "hero");
    let mut moving = false;
    // A row without titles of its own (the services) leaves the featured title on the page.
    let row = &rows[shelf.max(1)];
    let tile = if row.key == "hero" { row.items.first() } else { row.selected() };
    let tile = tile.filter(|t| matches!(t.action, Detail(_))).or(rows[1].items.first());
    if let Some((t, item)) = tile.and_then(|t| if let Detail(item) = &t.action { Some((t, item)) } else { None }) {
        moving |= hero.draw(g, images, strv(&item["banner"]), [1280, 720], [560., 0., 1360., 765.], catalog::Look::Left, dt);
        if own == 1 && at <= 1 {
            hero.ahead(g, images, rows.get(1))
        }
        let last = rows[1].title == crate::model::LAST_WATCHED;
        let kicker = match row.key {
            "hero" | "services" => if last && own == 1 { crate::model::LAST_WATCHED } else { "Trending now" },
            _ => &crate::shell::shelves::short(&row.title),
        };
        let c = g.look.skin.map_or(theme.accent, |s| s.kicker);
        if list.is_none() {
            g.bold(|g| g.label(kicker, [98., 150., 700., 33.], 19, c, 2.6))
        }
        let alpha = g.alpha;
        for (t, strength) in hero.words(t) {
            let Detail(item) = &t.action else { continue };
            g.alpha = alpha * strength;
            catalog::headline(g, &t.title, [96., 192., 720., 84.], [72, 54, 40], 720., [188., 234.]);
            catalog::meta(g, item, &t.note, [96., 298., 720., 34.], 22, WHITE);
            catalog::paragraph(g, strv(&item["description"]), [96., 344., 716., 32.], 22, SUB, if own == 1 && at <= 1 { 3 } else { 5 })
        }
        g.alpha = alpha;
    }
    if own == 1 {
        // The buttons act on the featured title: while a shelf shows another one they are not there.
        let r = &mut rows[1];
        r.prepare_zoom();
        moving |= ease(&mut r.zoom[0], if at <= 1 { 100. } else { 0. }, dt);
        let shown = r.zoom[0] / 100.;
        if let Some(Detail(item)) = r.items.first().map(|t| &t.action).filter(|_| shown > 0.) {
            g.alpha = shown;
            let on = (catalog::saved(data, item), false);
            catalog::actions(g, r, at == 1 && !quiet, on, theme, [96., 470.], hits);
            g.alpha = 1.
        }
    }
    let first = 1 + own;
    *goal = rows[first..shelf.max(first)].iter().map(|r| rail(r.key, "Blue Crimson")[4]).sum();
    moving |= glide(pos, speed, *goal, dt);
    let mut y = 590. - *pos;
    for (i, r) in rows.iter_mut().enumerate().skip(first) {
        let [w, h, pitch, inset, next] = rail(r.key, "Blue Crimson");
        let top = y.round();
        y += next;
        if top > 1080. {
            break;
        }
        // The shelf right under the title is the one that counts: those that left fade, those to come wait.
        g.alpha = if top < 590. { (1. + (top - 590.) / 140.).max(0.) } else { 1. - 0.3 * ((top - 590.) / 200.).min(1.) };
        if g.alpha <= 0. {
            continue;
        }
        if r.key == "tools" {
            if i == at {
                g.alpha = 1.
            }
            tools(g, r, i, i == at && !quiet, top, hits);
            continue;
        }
        let total = r.items.len() as f32 * pitch - (pitch - w - inset);
        // Whole cards: the first one lies under the title of its shelf.
        r.target = aim(r, i == at, ((r.at as f32 * pitch - 710.) / pitch).round() * pitch, r.at as f32 * pitch + inset, w, 1824.).clamp(0., (total - 1728.).max(0.));
        moving |= glide(&mut r.scroll, &mut r.speed, r.target, dt);
        r.prepare_zoom();
        let services = r.key == "services";
        let cards = if services || r.key == "list" {
            top
        } else {
            g.title(&r.title, [96., top, 1400., 40.], 30, WHITE, false);
            top + 54.
        };
        let skip = ((r.scroll - 96. - inset - w) / pitch).floor().max(0.) as usize;
        for (j, t) in r.items.iter().enumerate().skip(skip) {
            let x = (96. + inset + j as f32 * pitch - r.scroll).round();
            if x - inset > 1920. {
                break;
            }
            let on = i == at && j == r.at && !g.unlit;
            if services {
                let q = [x, cards, w, h];
                let on = on && !quiet;
                if on {
                    g.focus(q, 17.)
                } else {
                    g.leaf(q, 17.)
                }
                if t.icon.is_empty() || !g.image(&t.icon, [x + 25., cards + 20., 154., 58.], 0., false) {
                    if !t.icon.is_empty() {
                        images.want(&t.icon, 192, 80)
                    }
                    g.text(&t.title, q, 21, if on { INK } else { WHITE }, true)
                }
                hit(hits, q, 0., Focus::Body(i, j));
                continue;
            }
            moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
            let q = home::grow_by([x, cards, w, h], 1. + r.zoom[j] * 0.0006);
            if r.key == "ranked" {
                numeral(g, j + 1, [x - inset, cards])
            }
            images.named = r.key != "ranked";
            images.card(g, q, t, on && !quiet, true, if r.key == "wide" { 18. } else { 16. });
            images.named = false;
            marks(g, t, q);
            if r.key != "ranked" {
                // The larger posters of a list reach a little lower under focus.
                let under = cards + h + if r.key == "list" { 14. } else { 12. };
                g.title(&t.title, [x + 2., under, w - 4., 28.], 22, WHITE, false);
                // A poster is too narrow for the kind of title as well: its shelf says that already.
                let note = if r.key == "wide" { &t.note } else { t.note.split_once("  ·  ").map_or(t.note.as_str(), |(_, rest)| rest) };
                g.text(note, [x + 2., under + 30., w - 4., 24.], 18, SUB, false)
            }
            hit(hits, q, 0., Focus::Body(i, j))
        }
    }
    g.alpha = 1.;
    moving
}
/// The outlined number behind a Top 10 poster.
fn numeral(g: &mut Gpu, n: usize, [x, y]: [f32; 2]) {
    let number = n.to_string();
    let (size, dy) = if n == 10 { (130, 118.) } else { (210, 80.) };
    let (line, fill) = match g.look.skin {
        Some(skin) => ([0.55, 0.60, 0.80, 1.], skin.ink),
        None => ([0.694, 0.706, 0.745, 1.], [0.035, 0.039, 0.063, 1.]),
    };
    g.bold(|g| {
        for (ox, oy) in [(-3., 0.), (3., 0.), (0., -3.), (0., 3.)] {
            g.text(&number, [x + ox, y + dy + oy, 280., 200.], size, line, false)
        }
        g.text(&number, [x, y + dy, 280., 200.], size, fill, false)
    })
}
/// Anime: shelves of covers; the one under focus opens like a book, with what it is about beside its picture.
pub(super) fn anime(g: &mut Gpu, images: &mut Images<'_>, rows: &mut [Row], s: Shelves<'_>, hits: &mut Vec<(Rect, Focus)>) -> bool {
    let Shelves { at, dt, scroll: (pos, speed, goal), theme, list, quiet, .. } = s;
    // The rows of a list have no names of their own.
    let shelf = if list.is_some() { 380. } else { 450. };
    // Seven covers of a list end where the page does.
    let pitch = if list.is_some() { 249.333 } else { 252. };
    if let Some(list) = list {
        heading(g, &rows[0], theme, list);
        if rows[1].key == "tools" {
            nothing(g, &rows[1], at == 1 && !quiet, hits);
            return false;
        }
    }
    // The last two shelves share the screen, in a list with the buttons under them.
    let last = if rows[rows.len() - 1].key == "tools" { 4 } else { 3 };
    let to = at.saturating_sub(1).min(rows.len().saturating_sub(last)) as f32 * shelf;
    // Under the pointer the page stays while the shelf shows whole.
    let top = at.saturating_sub(1) as f32 * shelf - *goal;
    if !gentle() || top < 0. || 132. + top + shelf > 1080. {
        *goal = to
    }
    let mut moving = glide(pos, speed, *goal, dt);
    // The plain header of the dark themes starts at the left itself.
    if !theme.plain && list.is_none() {
        g.text("Anime", [96., 44., 500., 64.], 44, WHITE, false)
    }
    if let Some(t) = rows[at.max(1)].selected().filter(|t| !g.cached(&t.icon)) {
        // The cover under focus is asked for before those around it.
        images.want(&t.icon, 278, 418)
    }
    if list.is_some() {
        // Nothing passes behind the name of the list and the tabs.
        g.clip(Some([0., 116., 1920., 964.]))
    }
    for (i, r) in rows.iter_mut().enumerate().skip(1) {
        let top = (132. + (i - 1) as f32 * shelf - *pos).round();
        if top > 1080. {
            break;
        }
        // The shelf that leaves is gone before it reaches the page's name.
        g.alpha = (1. + (top - 132.) / 90.).clamp(0., 1.);
        if g.alpha <= 0. {
            continue;
        }
        if r.key == "tools" {
            tools(g, r, i, i == at && !quiet, top, hits);
            continue;
        }
        r.target = match list {
            None => aim(r, i == at, r.at.saturating_sub(1) as f32 * 252., r.at as f32 * 252., 660., 1728.).max(0.),
            // A row of a list is as wide as the page; it moves only as far as the open cover needs.
            Some(_) if i == at => (96. + r.at as f32 * pitch + 660. - 1824.).max(0.),
            Some(_) => 0.,
        };
        moving |= glide(&mut r.scroll, &mut r.speed, r.target, dt);
        r.prepare_zoom();
        if list.is_none() {
            g.title(&r.title, [96., top, 1200., 44.], 34, WHITE, false)
        }
        let y = if list.is_some() { top } else { top + 56. };
        let mut x = 96. - r.scroll;
        for (j, t) in r.items.iter_mut().enumerate() {
            let on = i == at && j == r.at && !g.unlit;
            moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
            let z = r.zoom[j] / 100.;
            let q = [x.round(), y, 232. + 428. * z, 348.];
            x += pitch + 428. * z;
            if q[0] > 1930. {
                break;
            }
            if q[0] + q[2] < -10. {
                continue;
            }
            if on && !quiet {
                g.halo(q, 20., 12., 28., 0.5);
                if g.midnight {
                    g.ring(q, 20.)
                } else {
                    g.rect(grow(q, 4.), 24., WHITE)
                }
            }
            if z > 0. {
                if g.look.skin.is_some() {
                    g.rect(q, 20., [0.055, 0.067, 0.165, 1.])
                }
                let edge = std::mem::replace(&mut g.edge, [0.; 3]);
                if g.midnight {
                    g.rect(q, 20., [0.114, 0.118, 0.157, 1.])
                } else {
                    g.glass(q, 20.)
                }
                g.edge = edge;
                leaf(g, t, [q[0] + 258., y], q[0] + q[2], (z - 0.6) / 0.4)
            }
            let cover = [q[0], y, 232., 348.];
            images.card(g, cover, t, false, true, 20.);
            marks(g, t, cover);
            hit(hits, q, 0., Focus::Body(i, j))
        }
    }
    g.clip(None);
    g.alpha = 1.;
    moving
}
/// The text of an open card. It appears once there is room for it.
fn leaf(g: &mut Gpu, t: &mut Tile, [x, y]: [f32; 2], end: f32, shown: f32) {
    let Detail(item) = &t.action else { return };
    if shown <= 0. || end < x {
        return;
    }
    // Under a title page that comes or goes the page has another font.
    let face = g.face();
    let text = t.leaf.take_if(|l| l.face == face).unwrap_or_else(|| {
        let mut title = g.bold(|g| preferences::wrap(g, &t.title, 28, 376.));
        if title.len() > 2 {
            let rest = title.split_off(1).join(" ");
            title.push(rest)
        }
        let number = item["number"].as_u64().map(|n| format!("Episode {n}")).unwrap_or_default();
        let audio = t.note.split("  ·  ").find(|p| p.starts_with("Sub")).unwrap_or("");
        let between = if number.is_empty() || audio.is_empty() { "" } else { "  ·  " };
        Box::new(crate::model::Leaf {
            face,
            title,
            about: catalog::cut(g, strv(&item["description"]), 392., 19, 5),
            episode: format!("{number}{between}{audio}"),
        })
    });
    let alpha = g.alpha;
    g.alpha = alpha * shown.min(1.);
    let down = if text.title.len() > 1 { 0. } else { -34. };
    // Without a description everything stands together in the middle.
    let bare = text.about.is_empty();
    let y = if bare { y + (348. - (102. + down + 76.)) / 2. - 24. } else { y };
    for (i, line) in text.title.iter().enumerate() {
        g.title(line, [x, y + 24. + 34. * i as f32, 376., 34.], 28, WHITE, false)
    }
    let low = if bare { y + 24. + 102. + down + 20. } else { y + 276. };
    // Rating, year and kind on one line; the genres have their own.
    catalog::facts(g, item, &t.note, [x, y + 98. + down, 376., 28.], 19, WHITE, false);
    for (i, line) in text.about.iter().enumerate() {
        g.text(line, [x, y + 134. + down + 27. * i as f32, 392., 27.], 19, SUB, false)
    }
    g.text(strv(&item["genres"]), [x, low, 376., 26.], 18, SUB, false);
    let c = g.look.skin.map_or(g.accent(), |s| s.kicker);
    g.bold(|g| g.text(&text.episode, [x, low + 28., 376., 28.], 19, c, false));
    g.alpha = alpha;
    t.leaf = Some(text)
}
/// The name of the library and all of them in a row, where the launcher's own header is above.
fn libraries(g: &mut Gpu, library: &mut Row, (at, dt): (usize, f32), hits: &mut Vec<(Rect, Focus)>) -> bool {
    let mut moving = false;
    let name = library.items.iter().find(|t| t.checked).map_or("PC", |t| t.title.as_str());
    g.text(name, [96., 44., 800., 64.], 44, WHITE, false);
    let widths: Vec<f32> = library.items.iter().map(|t| g.measure(&t.title, 20) + 48.).collect();
    let before = widths[..library.at.min(widths.len())].iter().map(|w| w + 10.).sum::<f32>();
    let total = widths.iter().map(|w| w + 10.).sum::<f32>() - 10.;
    let wide = widths.get(library.at).copied().unwrap_or(0.);
    library.target = library.target.max(before + wide - 1264.).min(before).clamp(0., (total - 1264.).max(0.));
    moving |= ease(&mut library.scroll, library.target, dt);
    let mut x = 560. - library.scroll;
    g.clip(Some([536., 116., 1384., 80.]));
    for (j, t) in library.items.iter().enumerate() {
        let on = at == 1 && library.at == j && !g.unlit;
        let q = [x, 132., widths[j], 48.];
        x += q[2] + 10.;
        if on {
            g.focus(q, 16.)
        } else if t.checked {
            g.picked(q, 16., [1., 1., 1., 0.26])
        } else {
            g.leaf(q, 16.)
        }
        g.text(&t.title, q, 20, if on { INK } else { WHITE }, true);
        hit(hits, q, 0., Focus::Body(1, j))
    }
    g.clip(None);
    moving
}
/// PC: the title under focus large on the left, the library beside it.
pub(super) fn pc(
    g: &mut Gpu,
    images: &mut Images<'_>,
    rows: &mut [Row],
    hits: &mut Vec<(Rect, Focus)>,
    state: &mut pc::State,
    (at, dt): (usize, f32),
    room: Option<(f32, f32, f32)>,
) -> bool {
    let mut moving = false;
    let first = pc::first(rows);
    if let Some((start, end, middle)) = room {
        // The dynamic header names the library; what was searched for stands beside it.
        if !state.query.is_empty() {
            g.text(&format!("“{}”", state.query), [start, middle - 32., (end - start).max(0.), 64.], 36, WHITE, false)
        }
    } else {
        moving |= libraries(g, &mut rows[1], (at, dt), hits)
    }
    // Without the row of libraries the titles start under the header.
    let top = if first == 1 { 132. } else { 204. };
    let empty = rows.len() == first;
    // The stage keeps the last title while focus is on the tabs or the libraries.
    let title = |t: &&Tile| !matches!(t.action, MorePc);
    let next = if at >= first { rows[at].selected().filter(title) } else { None };
    let next = next.or(rows.get(first).and_then(|r| r.items.first()).filter(title).filter(|_| state.stage.is_none()));
    if let Some(t) = next {
        if state.stage.as_ref().is_none_or(|s| s.title != t.title || s.icon != t.icon || s.note != t.note) {
            state.stage = Some(t.clone())
        }
    }
    if let Some(t) = state.stage.clone().filter(|_| !empty) {
        let q = [96., 120., 420., 630.];
        g.shadow(q, 28., 18., 44., 0.35);
        g.leaf(q, 28.);
        // The small poster until the large one is there.
        g.image(&t.icon, q, 28., true);
        moving |= state.poster.draw(g, images, &large(&t.icon), [504, 756], q, catalog::Look::Plain(28.), dt);
        let lines = preferences::wrap(g, &t.title, 32, 420.);
        for (i, line) in lines.iter().take(2).enumerate() {
            let line = if i == 1 { lines[1..].join(" ") } else { line.clone() };
            g.text(&line, [96., 774. + 40. * i as f32, 420., 40.], 32, WHITE, false)
        }
        let y = if lines.len() > 1 { 860. } else { 820. };
        g.text(&t.note, [96., y, 420., 30.], 22, SUB, false);
        if t.progress > 0. {
            let c = g.accent();
            g.rect([96., y + 42., 420., 6.], 3., [0., 0., 0., 0.55]);
            g.rect([96., y + 42., (420. * t.progress).max(6.), 6.], 3., c)
        }
    }
    const W: f32 = 194.;
    const H: f32 = 291.;
    let space = 1080. - top;
    let waiting = !state.pending.is_empty();
    let pitch = H + 20.;
    let max = (rows.len().saturating_sub(first) as f32 * pitch - 20. + 60. - space).max(0.);
    if at >= first {
        let y = (at - first) as f32 * pitch;
        state.goal = state.goal.min(y).max(y + H + 60. - space)
    }
    state.goal = state.goal.clamp(0., max);
    moving |= ease(&mut state.scroll, state.goal, dt);
    g.clip(Some([524., top - 32., 1396., 1112. - top]));
    if empty {
        if waiting {
            for i in 0..12 {
                g.leaf([560. + (i % 6) as f32 * 214., top + (i / 6) as f32 * pitch, W, H], 18.)
            }
        } else {
            g.text("No titles found", [560., 480., 1264., 42.], 24, SUB, true)
        }
    }
    let skip = (state.scroll / pitch).floor().max(0.) as usize;
    for (i, r) in rows.iter_mut().enumerate().skip(first + skip) {
        let y = top + (i - first) as f32 * pitch - state.scroll;
        if y > 1080. {
            break;
        }
        r.prepare_zoom();
        // The card under focus last, over its neighbours.
        let here = if i == at { r.at } else { usize::MAX };
        let n = r.items.len();
        for j in (0..n).filter(|j| *j != here).chain((here < n).then_some(here)) {
            let t = &r.items[j];
            let on = j == here && !g.unlit;
            moving |= ease(&mut r.zoom[j], if on { 100. } else { 0. }, dt);
            let q = home::grow_by([560. + j as f32 * 214., y, W, H], 1. + r.zoom[j] * 0.0008);
            if matches!(t.action, MorePc) {
                if on {
                    g.focus(q, 18.)
                } else {
                    g.leaf(q, 18.)
                }
                let c = if on { INK } else { WHITE };
                g.icon("media-plus", [q[0] + q[2] * 0.5 - 24., q[1] + q[3] * 0.5 - 44., 48., 48.], c);
                g.text(if waiting { "Loading…" } else { "Load more" }, [q[0], q[1] + q[3] * 0.5 + 14., q[2], 30.], 20, c, true)
            } else {
                images.card(g, q, t, on, true, 18.);
                marks(g, t, q)
            }
            hit(hits, q, 184., Focus::Body(i, j))
        }
    }
    g.clip(None);
    moving
}
/// The same poster at the size of the stage: the backend resizes to what the address asks for.
fn large(url: &str) -> String {
    match url.split_once("&w=") {
        Some((start, _)) if url.starts_with("/plex/img?") => format!("{start}&w=504&h=756"),
        _ => url.to_owned(),
    }
}

/// Settings in three columns: the categories, the settings of one, and what the one under focus is and can be.
pub(super) fn settings(g: &mut Gpu, data: &Data, m: &mut Menu, hits: &mut Vec<(Rect, Focus)>, progress: f32, dt: f32) -> bool {
    let group = crate::settings::group(m.kind);
    let dy = 24. * (1. - progress);
    let shown = entered(m.turned);
    let mut moving = shown < 1.;
    let r = m.page_mut();
    if r.zoom.len() != r.items.len() {
        r.zoom = r.items.iter().map(|t| if t.checked { 100. } else { 0. }).collect()
    }
    for (knob, t) in r.zoom.iter_mut().zip(&r.items) {
        moving |= ease(knob, if t.checked { 100. } else { 0. }, dt)
    }
    g.text(crate::settings::name(data, m.kind), [96., 61. + dy, 360., 40.], 28, [1., 1., 1., 0.72], false);
    for (i, row) in m.groups.iter().enumerate() {
        let y = 150. + 60. * i as f32 + dy;
        let q = [84., y, 344., 54.];
        let here = m.group == i;
        let on = m.side && m.hover.map_or(here, |h| h == i) && !g.unlit;
        if on && m.reordering {
            g.rect(grow(q, 4.), 20., [0.5, 0.7, 1., 1.])
        }
        if on {
            g.focus(q, 16.)
        } else if here {
            let c = g.accent();
            g.rect([84., y + 11., 4., 32.], 2., c)
        }
        let c = if on {
            INK
        } else if here {
            WHITE
        } else {
            [1., 1., 1., 0.70]
        };
        g.icon(preferences::symbol(group, row.key), [100., y + 14., 26., 26.], c);
        g.text(&row.title, [142., y, 276., 54.], 24, c, false);
        hits.push((q, Focus::Category(i)))
    }
    g.text(preferences::hint(m, false), [96., 1010. + dy, 360., 28.], 18, SUB, false);
    let alpha = g.alpha;
    g.alpha = alpha * shown;
    g.lift = 10. * (1. - shown);
    // Twelve rows fit exactly; the list moves by whole ones, so none is ever cut.
    const FIT: usize = 12;
    let (n, at) = (m.current().items.len(), m.current().at);
    let first = (m.scroll / 72.).round() as usize;
    let first = first.min(at).max((at + 1).saturating_sub(FIT)).min(n.saturating_sub(FIT));
    m.scroll = first as f32 * 72.;
    preferences::heading(g, m, [470., 48. + dy, 700., 56.]);
    let row = m.current();
    // While focus is on the categories the third column says it.
    if m.sub.is_empty() && !m.side {
        g.text(strv(&crate::settings::spec()[group][m.groups[m.group].key][2]), [470., 110. + dy, 700., 28.], 20, SUB, false)
    }
    for (i, t) in row.items.iter().enumerate().skip(first).take(FIT) {
        let y = 160. + 72. * (i - first) as f32 + dy;
        let on = !m.side && at == i && !g.unlit;
        let q = [446., y, 748., 72.];
        if on && m.reordering {
            g.rect(grow(q, 4.), 20., [0.5, 0.7, 1., 1.])
        }
        if on {
            g.focus(q, 16.)
        } else if i > first && (m.side || g.unlit || at + 1 != i) {
            g.rect([470., y, 700., 1.], 0., [1., 1., 1., 0.10])
        }
        let mut c = if on { INK } else { WHITE };
        if t.dim {
            c[3] = 0.45
        }
        if preferences::switched(t) {
            g.text(&t.title, [470., y, 600., 72.], 24, c, false);
            let k = row.zoom.get(i).copied().unwrap_or(0.) / 100.;
            preferences::dimmed(g, t.dim, |g| preferences::switch(g, [1102., y + 16., 68., 40.], t.checked, on, k))
        } else {
            let size = if t.note == "›" { 30 } else { 20 };
            let w = g.measure(&t.note, size).min(330.);
            g.text(&t.note, [1170. - w, y, w + 1., 72.], size, [c[0], c[1], c[2], 0.76 * c[3]], false);
            g.text(&t.title, [470., y, 676. - w, 72.], 24, c, false)
        }
        hits.push((q, Focus::Option(m.group, i)))
    }
    for (more, y, arrow) in [(first > 0, 140., "▲"), (first + FIT < n, 1026., "▼")] {
        if more {
            g.text(arrow, [454., y + dy, 732., 20.], 14, SUB, true)
        }
    }
    g.lift = 0.;
    g.alpha = alpha * m.pane;
    if g.alpha > 0. {
        detail(g, data, m.current(), (group, m.groups[m.group].key), m.side, dy, hits)
    }
    g.alpha = alpha;
    moving
}
/// The third column: the setting under focus, or the category while focus is on those.
fn detail(g: &mut Gpu, data: &Data, row: &Row, (group, category): (&str, &str), side: bool, dy: f32, hits: &mut Vec<(Rect, Focus)>) {
    let Some(t) = row.selected() else { return };
    let q = [1220., 160. + dy, 604., 864.];
    g.panel(q, 32., g.liquid);
    let (x, y) = (1260., q[1] + 40.);
    let plate = [x, y, 104., 104.];
    g.rect(plate, 28., [1., 1., 1., 0.10]);
    let spec = crate::settings::spec();
    let icon = match t.glyph {
        _ if side => preferences::symbol(group, category),
        "" => "sliders",
        s => s,
    };
    g.icon(icon, grow(plate, -20.), WHITE);
    let mut top = y + 132.;
    let name = if side { &row.title } else { &t.title };
    for line in preferences::wrap(g, name, 32, 524.).iter().take(2) {
        g.text(line, [x, top, 540., 42.], 32, WHITE, false);
        top += 42.
    }
    top += 8.;
    let words = preferences::words(t);
    let about = if side { strv(&spec[group][category][2]) } else { words.does };
    for line in preferences::wrap(g, about, 22, 524.).iter().take(5) {
        g.text(line, [x, top, 540., 32.], 22, SUB, false);
        top += 32.
    }
    if !side {
        let with = if words.with.is_empty() { String::new() } else { format!("Works with: {}", words.with) };
        for (text, color) in [(words.why, preferences::REST), (with.as_str(), [1., 1., 1., 0.58])] {
            top += if text.is_empty() { 0. } else { 10. };
            for line in preferences::wrap(g, text, 20, 524.).iter().take(3) {
                g.text(line, [x, top, 540., 28.], 20, color, false);
                top += 28.
            }
        }
    }
    top += 24.;
    let foot = [x, q[1] + q[3] - 62., 524., 30.];
    // A press on the card is a press on what it shows (the owner, 2026-12-25).
    hits.push((q, Focus::Detail(usize::MAX)));
    if side {
        return g.text("OK or ▶ opens these settings", foot, 18, SUB, false);
    }
    let choices: Vec<(String, bool)> = match &t.action {
        Choice(key) => crate::settings::choices(key, get(data, "settings"))
            .iter()
            .map(|(_, label)| (label.to_string(), *label == t.note))
            .collect(),
        TvOpen(id) => tv_settings::labels(data, id),
        CatalogChange(p, key) if !preferences::switched(t) => crate::shell::catalog_settings::labels(data, *p, key),
        _ => vec![],
    };
    // A long list shows the part around the choice in use.
    let now = choices.iter().position(|c| c.1).unwrap_or(0);
    let mut room = ((foot[1] - 14. - top) / 48.).floor().max(1.) as usize;
    let more = choices.len().saturating_sub(room);
    if more > 0 {
        room -= 1
    }
    let from = now.saturating_sub(room / 2).min(choices.len().saturating_sub(room));
    for (i, (label, on)) in choices.iter().enumerate().skip(from).take(room) {
        hits.push(([x - 20., top, 564., 48.], Focus::Detail(i)));
        g.rect([x, top, 524., 1.], 0., [1., 1., 1., 0.10]);
        g.text(label, [x, top, 460., 48.], 20, [1., 1., 1., if *on { 1. } else { 0.70 }], false);
        if *on {
            let c = g.accent();
            g.icon("media-check", [x + 496., top + 11., 26., 26.], c)
        }
        top += 48.
    }
    if more > 0 {
        g.text(&format!("+ {} more", more + 1), [x, top, 460., 48.], 18, SUB, false)
    }
    let hint = match (&t.action, preferences::switched(t), t.checked) {
        (Say(_) | HideAnime(..), ..) => return,
        (_, true, true) => "On · OK switches it off",
        (_, true, false) => "Off · OK switches it on",
        (Choice(_) | TvOpen(_) | CatalogChange(..), ..) => "OK changes it",
        (Command(_) | StartSaver(_) | Refresh(_) | TvRead | PcSync, ..) => "OK does it now",
        (Shelf(..), false, _) => "OK chooses it",
        (Update, ..) => if get(data, "update")["available"] == true { "OK installs it" } else { "OK looks for it" },
        _ => "OK opens it",
    };
    g.text(hint, foot, 18, SUB, false)
}
