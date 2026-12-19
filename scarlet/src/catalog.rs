//! Catalog header, artwork and rails use Aurora's logical 1920 px canvas.
use super::*;
pub(super) fn header(g: &mut Gpu, row: &Row, focused: bool, hits: &mut Vec<(Rect, Focus)>) {
    let split = row.items.len() - 3;
    let width = |g: &mut Gpu, t: &Tile| {
        if t.glyph.is_empty() {
            52. + g.measure(&t.title, 20)
        } else {
            46.
        }
    };
    let nav = row.items[..split]
        .iter()
        .map(|t| width(g, t) + 4.)
        .sum::<f32>()
        + 10.;
    let tools = 160.;
    let x = (1920. - nav - tools - 14.) / 2.;
    g.glass([x, 34., nav, 60.], 30.);
    g.glass([x + nav + 14., 34., tools, 60.], 30.);
    let mut left = x + 7.;
    for (j, t) in row.items.iter().enumerate() {
        if j == split {
            left = x + nav + 21.
        }
        let w = width(g, t);
        let q = [left, 41., w, 46.];
        let on = focused && j == row.at;
        let c = if on {
            INK
        } else if t.checked {
            WHITE
        } else {
            [1., 1., 1., 0.82]
        };
        if on || t.checked {
            g.rect(q, 23., [1., 1., 1., if on { 0.94 } else { 0.18 }])
        }
        if t.glyph.is_empty() {
            g.text(&t.title, q, 20, c, true)
        } else {
            g.icon(t.glyph, [left + 8., 49., 30., 30.], c)
        }
        hits.push((q, Focus::Body(0, j)));
        left += w + 4.;
    }
}
pub(super) fn featured(g: &mut Gpu, images: &mut Images<'_>, row: &Row) {
    let Some(t) = row.selected() else { return };
    let Detail(data) = &t.action else { return };
    let banner = strv(&data["banner"]);
    if !banner.is_empty() {
        if !g.image(banner, [0., 0., 1920., 650.], 0., true) {
            images.want(banner, 1280, 720)
        }
        g.shade_banner()
    }
    let panel = [88., 140., 768., 327.];
    g.glass(panel, 34.);
    g.icon("media-trend", [118., 171., 27., 27.], WHITE);
    g.text(&row.title, [159., 167., 650., 33.], 22, SUB, false);
    let size = if g.measure(&t.title, 56) > 700. {
        39
    } else {
        56
    };
    g.text(&t.title, [117., 211., 708., 74.], size, WHITE, false);
    g.text(&t.note, [118., 288., 708., 34.], 22, WHITE, false);
    let mut words = strv(&data["description"]).split_whitespace().peekable();
    for i in 0..3 {
        let mut line = String::new();
        let mut length = 0.;
        while let Some(w) = words.peek() {
            let n = g.measure(w, 22) + 6.;
            if !line.is_empty() && length + n > 690. {
                break;
            }
            length += n;
            if !line.is_empty() {
                line.push(' ')
            }
            line.push_str(w);
            words.next();
        }
        if i == 2 && words.peek().is_some() {
            line.push('…')
        }
        g.text(
            &line,
            [118., 334. + 32. * i as f32, 706., 32.],
            22,
            SUB,
            false,
        );
        if words.peek().is_none() {
            break;
        }
    }
}

pub(super) fn preview(g: &mut Gpu, images: &mut Images<'_>, row: &Row) {
    let Some(t) = row.selected() else { return };
    if !t.icon.is_empty() && !g.image(&t.icon, [182., 149., 454., 673.], 30., true) {
        images.want(&t.icon, 460, 680)
    }
    g.text(&t.title, [64., 841., 690., 70.], 40, WHITE, true);
    g.text(&t.note, [64., 916., 690., 44.], 22, SUB, true)
}
