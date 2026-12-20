//! Catalog header, artwork and rails use Aurora's logical 1920 px canvas.
use super::*;
pub(super) fn header(g: &mut Gpu, row: &Row, focused: bool, hits: &mut Vec<(Rect, Focus)>) {
    let end = row
        .items
        .iter()
        .position(|t| matches!(t.action, Channel(_)))
        .unwrap_or(row.items.len());
    let split = end - 3;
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
    for (j, t) in row.items[..end].iter().enumerate() {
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
    let mut x = 455.;
    for (j, t) in row.items.iter().enumerate().skip(end) {
        let w = g.measure(&t.title, 21) + 54.;
        let q = [x, 108., w, 52.];
        let on = focused && row.at == j;
        g.rect(
            q,
            26.,
            if on {
                WHITE
            } else if t.checked {
                [0.19, 0.32, 0.39, 1.]
            } else {
                [0.10, 0.11, 0.14, 0.93]
            },
        );
        g.text(&t.title, q, 21, if on { INK } else { WHITE }, true);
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
        let on = focused && row.at == j;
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
pub(super) fn featured(g: &mut Gpu, images: &mut Images<'_>, row: &Row, dx: f32, dy: f32) {
    let Some(t) = row.selected() else { return };
    let Detail(data) = &t.action else { return };
    let banner = strv(&data["banner"]);
    if !banner.is_empty() {
        if !g.image(banner, [0., 0., 1920., 650.], 0., true) {
            images.want(banner, 1280, 720)
        }
        g.shade_banner([0., 0., 1920., 650.], false)
    }
    let panel = [88. + dx, 140. + dy, 768., 327.];
    g.glass(panel, 34.);
    g.icon("media-trend", [118. + dx, 171. + dy, 27., 27.], WHITE);
    g.text(
        &row.title,
        [159. + dx, 167. + dy, 650., 33.],
        22,
        SUB,
        false,
    );
    let size = if g.measure(&t.title, 56) > 700. {
        39
    } else {
        56
    };
    g.text(
        &t.title,
        [117. + dx, 211. + dy, 708., 74.],
        size,
        WHITE,
        false,
    );
    g.text(&t.note, [118. + dx, 288. + dy, 708., 34.], 22, WHITE, false);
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
            [118. + dx, 334. + dy + 32. * i as f32, 706., 32.],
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

pub(super) fn watched(
    g: &mut Gpu,
    images: &mut Images<'_>,
    row: &Row,
    focused: bool,
    y: f32,
    data: &Data,
    hits: &mut Vec<(Rect, Focus)>,
) {
    let title = &row.items[0];
    let Detail(item) = &title.action else { return };
    let art = strv(&item["banner"]);
    if !art.is_empty() && !g.image(art, [440., y, 1480., 662.], 0., true) {
        images.want(art, 1280, 720)
    }
    g.shade_banner([0., y, 1920., 662.], true);
    let logo = strv(&item["logo"]);
    if logo.is_empty() || !g.image(logo, [100., y + 146., 518., 140.], 0., false) {
        if !logo.is_empty() {
            images.want(logo, 520, 140);
        }
        let size = if g.measure(&title.title, 68) > 760. {
            46
        } else {
            68
        };
        g.text(
            &title.title,
            [100., y + 178., 770., 110.],
            size,
            WHITE,
            false,
        );
    }
    g.text(&title.note, [100., y + 300., 760., 44.], 23, SUB, false);
    let mut words = strv(&item["description"]).split_whitespace().peekable();
    for line in 0..3 {
        let mut text = String::new();
        let mut width = 0.;
        while let Some(word) = words.peek() {
            let n = g.measure(word, 22) + 6.;
            if !text.is_empty() && width + n > 706. {
                break;
            }
            if !text.is_empty() {
                text.push(' ')
            }
            text.push_str(word);
            width += n;
            words.next();
        }
        if text.is_empty() {
            break;
        }
        if line == 2 && words.peek().is_some() {
            text.push('…')
        }
        g.text(
            &text,
            [100., y + 362. + line as f32 * 32., 712., 32.],
            22,
            WHITE,
            false,
        );
    }
    let saved = list(&get(data, "list-tv")["items"])
        .iter()
        .any(|v| v["key"] == item["initialId"]);
    let mut left = 1810. - (row.items.len() - 4) as f32 * 32. - 91.;
    for (j, t) in row.items.iter().enumerate() {
        let on = focused && row.at == j;
        let q = match j {
            0 => [100., y + 491., 175., 65.],
            1 => [295., y + 491., 65., 65.],
            2 => [365., y + 491., 65., 65.],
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
        if on {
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
            let ink = if j == 0 { INK } else { WHITE };
            g.rect(
                q,
                q[3] * 0.5,
                if j == 0 {
                    WHITE
                } else {
                    [0.15, 0.16, 0.2, 0.92]
                },
            );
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
                g.text("Play", [166., q[1], 90., 65.], 26, INK, false);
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
}
