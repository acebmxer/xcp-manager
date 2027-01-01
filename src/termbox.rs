//! The terminal's line-drawing and block characters (U+2500 to U+259F), drawn by the app itself as
//! filled rectangles on whole pixels, so the lines of neighbouring cells meet at any size and none
//! depends on the font having the character.

use eframe::egui::epaint::Mesh;
use eframe::egui::{pos2, Color32, Rect, Shape, Stroke};

/// What an arm of a line is: none, light, heavy or double.
type Arm = u8;
const N: Arm = 0;
const L: Arm = 1;
const H: Arm = 2;
const D: Arm = 3;

/// The arms (left, right, up, down) of the box-drawing characters U+2500..=U+257F that are made of
/// straight arms (the dashed ones as the solid line they break up, see `dashes`). The arcs and the
/// diagonals are apart.
fn arms(code: u32) -> Option<[Arm; 4]> {
    let a = |l, r, u, d| Some([l, r, u, d]);
    match code {
        0x2500 | 0x2504 | 0x2508 | 0x254C => a(L, L, N, N),
        0x2501 | 0x2505 | 0x2509 | 0x254D => a(H, H, N, N),
        0x2502 | 0x2506 | 0x250A | 0x254E => a(N, N, L, L),
        0x2503 | 0x2507 | 0x250B | 0x254F => a(N, N, H, H),
        0x250C => a(N, L, N, L),
        0x250D => a(N, H, N, L),
        0x250E => a(N, L, N, H),
        0x250F => a(N, H, N, H),
        0x2510 => a(L, N, N, L),
        0x2511 => a(H, N, N, L),
        0x2512 => a(L, N, N, H),
        0x2513 => a(H, N, N, H),
        0x2514 => a(N, L, L, N),
        0x2515 => a(N, H, L, N),
        0x2516 => a(N, L, H, N),
        0x2517 => a(N, H, H, N),
        0x2518 => a(L, N, L, N),
        0x2519 => a(H, N, L, N),
        0x251A => a(L, N, H, N),
        0x251B => a(H, N, H, N),
        0x251C => a(N, L, L, L),
        0x251D => a(N, H, L, L),
        0x251E => a(N, L, H, L),
        0x251F => a(N, L, L, H),
        0x2520 => a(N, L, H, H),
        0x2521 => a(N, H, H, L),
        0x2522 => a(N, H, L, H),
        0x2523 => a(N, H, H, H),
        0x2524 => a(L, N, L, L),
        0x2525 => a(H, N, L, L),
        0x2526 => a(L, N, H, L),
        0x2527 => a(L, N, L, H),
        0x2528 => a(L, N, H, H),
        0x2529 => a(H, N, H, L),
        0x252A => a(H, N, L, H),
        0x252B => a(H, N, H, H),
        0x252C => a(L, L, N, L),
        0x252D => a(H, L, N, L),
        0x252E => a(L, H, N, L),
        0x252F => a(H, H, N, L),
        0x2530 => a(L, L, N, H),
        0x2531 => a(H, L, N, H),
        0x2532 => a(L, H, N, H),
        0x2533 => a(H, H, N, H),
        0x2534 => a(L, L, L, N),
        0x2535 => a(H, L, L, N),
        0x2536 => a(L, H, L, N),
        0x2537 => a(H, H, L, N),
        0x2538 => a(L, L, H, N),
        0x2539 => a(H, L, H, N),
        0x253A => a(L, H, H, N),
        0x253B => a(H, H, H, N),
        0x253C => a(L, L, L, L),
        0x253D => a(H, L, L, L),
        0x253E => a(L, H, L, L),
        0x253F => a(H, H, L, L),
        0x2540 => a(L, L, H, L),
        0x2541 => a(L, L, L, H),
        0x2542 => a(L, L, H, H),
        0x2543 => a(H, L, H, L),
        0x2544 => a(L, H, H, L),
        0x2545 => a(H, L, L, H),
        0x2546 => a(L, H, L, H),
        0x2547 => a(H, H, H, L),
        0x2548 => a(H, H, L, H),
        0x2549 => a(H, L, H, H),
        0x254A => a(L, H, H, H),
        0x254B => a(H, H, H, H),
        0x2550 => a(D, D, N, N),
        0x2551 => a(N, N, D, D),
        0x2552 => a(N, D, N, L),
        0x2553 => a(N, L, N, D),
        0x2554 => a(N, D, N, D),
        0x2555 => a(D, N, N, L),
        0x2556 => a(L, N, N, D),
        0x2557 => a(D, N, N, D),
        0x2558 => a(N, D, L, N),
        0x2559 => a(N, L, D, N),
        0x255A => a(N, D, D, N),
        0x255B => a(D, N, L, N),
        0x255C => a(L, N, D, N),
        0x255D => a(D, N, D, N),
        0x255E => a(N, D, L, L),
        0x255F => a(N, L, D, D),
        0x2560 => a(N, D, D, D),
        0x2561 => a(D, N, L, L),
        0x2562 => a(L, N, D, D),
        0x2563 => a(D, N, D, D),
        0x2564 => a(D, D, N, L),
        0x2565 => a(L, L, N, D),
        0x2566 => a(D, D, N, D),
        0x2567 => a(D, D, L, N),
        0x2568 => a(L, L, D, N),
        0x2569 => a(D, D, D, N),
        0x256A => a(D, D, L, L),
        0x256B => a(L, L, D, D),
        0x256C => a(D, D, D, D),
        0x2574 => a(L, N, N, N),
        0x2575 => a(N, N, L, N),
        0x2576 => a(N, L, N, N),
        0x2577 => a(N, N, N, L),
        0x2578 => a(H, N, N, N),
        0x2579 => a(N, N, H, N),
        0x257A => a(N, H, N, N),
        0x257B => a(N, N, N, H),
        0x257C => a(L, H, N, N),
        0x257D => a(N, N, L, H),
        0x257E => a(H, L, N, N),
        0x257F => a(N, N, H, L),
        _ => None,
    }
}

/// How many dashes a dashed line character has (U+2504..=U+250B: three or four, U+254C..=U+254F: two).
fn dashes(code: u32) -> Option<i32> {
    match code {
        0x2504..=0x2507 => Some(3),
        0x2508..=0x250B => Some(4),
        0x254C..=0x254F => Some(2),
        _ => None,
    }
}

/// Whether the app draws `ch` itself.
pub fn drawn(ch: char) -> bool {
    ('\u{2500}'..='\u{259f}').contains(&ch)
}

/// A filled rectangle with hard edges: a mesh of two triangles. (egui's own rectangle has a soft edge
/// half a pixel either side, and a line one pixel thick becomes a sheared strip whose edges fall on the
/// middle of the pixel rows next to it: some of its dashes then showed a pixel thicker than the others.)
fn solid(rect: Rect, colour: Color32) -> Shape {
    let mut m = Mesh::default();
    m.add_colored_rect(rect, colour);
    Shape::mesh(m)
}

/// The rectangle and the colour a `solid` is.
fn solid_rect(shape: &Shape) -> Option<(Rect, Color32)> {
    let Shape::Mesh(m) = shape else { return None };
    let first = m.vertices.first()?;
    let mut r = Rect::from_min_max(first.pos, first.pos);
    for v in &m.vertices {
        r.extend_with(v.pos);
    }
    Some((r, first.color))
}

/// The shapes that make `ch` in the cell `rect` (on whole pixels already), `fg` over `bg`; `ppp` is
/// the pixels per point. None where `ch` isn't one the app draws. The lines are worked out in
/// whole pixels, so every stroke has the same thickness wherever it is, and neighbours meet.
pub fn shapes(ch: char, rect: Rect, ppp: f32, fg: Color32, bg: Color32) -> Option<Vec<Shape>> {
    if !drawn(ch) {
        return None;
    }
    let code = ch as u32;
    let snap = |v: f32| (v * ppp).round() / ppp;
    // the cell in pixels; a light line's thickness, a heavy one's; where the lines cross
    let (wp, hp) = ((rect.width() * ppp).round() as i32, (rect.height() * ppp).round() as i32);
    let t = ((hp as f32 / 14.0).round() as i32).max(1);
    let heavy = (2 * t).max(t + 1);
    let a = t / 2;
    let (cxp, cyp) = (wp / 2, hp / 2);
    if code >= 0x2580 {
        return Some(block(code, rect, &snap, fg, bg));
    }
    match code {
        0x256D..=0x2570 => {
            // (the centres of the straight lines the curve meets)
            let centre = (rect.min.x + (cxp - a) as f32 / ppp + t as f32 / 2.0 / ppp, rect.min.y + (cyp - a) as f32 / ppp + t as f32 / 2.0 / ppp);
            return Some(vec![arc(code, rect, centre, t as f32 / ppp, fg)]);
        }
        0x2571..=0x2573 => return Some(diagonals(code, rect, t as f32 / ppp, fg)),
        _ => {}
    }
    let arms = arms(code)?;
    let thick = |x: Arm| if x == H { heavy } else { t };
    // how far an arm reaches across its line, either side of the centre, in pixels
    let ext = |x: Arm| -> (i32, i32) {
        match x {
            N => (0, 0),
            D => (a + t, 2 * t - a),
            x => (thick(x) / 2, thick(x) - thick(x) / 2),
        }
    };
    let px_rect = |x0: i32, y0: i32, x1: i32, y1: i32| {
        let p = |x: i32, y: i32| pos2(rect.min.x + x as f32 / ppp, rect.min.y + y as f32 / ppp);
        solid(Rect::from_min_max(p(x0.min(x1), y0.min(y1)), p(x0.max(x1), y0.max(y1))), fg)
    };
    /// Where the inner end of an arm is.
    enum End {
        /// Goes on through the centre (a double stroke with an arm opposite).
        Through,
        /// Stops at the near stroke of a double arm across it.
        Near,
        /// Reaches past the centre by the given extents of what is across it.
        Past((i32, i32)),
    }
    let mut out = vec![];
    for (i, &arm) in arms.iter().enumerate() {
        if arm == N {
            continue;
        }
        let horizontal = i < 2;
        let forward = i & 1 == 1;
        let opposite = arms[i ^ 1];
        // the arms across this one: the one on its low side (above a horizontal, left of a vertical) and the high one
        let (across_lo, across_hi) = if horizontal { (arms[2], arms[3]) } else { (arms[0], arms[1]) };
        let reach = (ext(across_lo).0.max(ext(across_hi).0), ext(across_lo).1.max(ext(across_hi).1));
        let c = if horizontal { cxp } else { cyp };
        let end = |e: End| match e {
            End::Through => {
                if forward {
                    c - a - t
                } else {
                    c - a + 2 * t
                }
            }
            End::Near => {
                if forward {
                    c - a + t
                } else {
                    c - a
                }
            }
            End::Past((lo, hi)) => {
                if forward {
                    c - lo
                } else {
                    c + hi
                }
            }
        };
        // a stroke `th` thick that starts `o` across from the centre, from `inner` out to the cell's edge
        let mut stroke = |inner: i32, o: i32, th: i32| {
            let (x0, y0, x1, y1) = match i {
                0 => (0, cyp + o, inner, cyp + o + th),
                1 => (inner, cyp + o, wp, cyp + o + th),
                2 => (cxp + o, 0, cxp + o + th, inner),
                _ => (cxp + o, inner, cxp + o + th, hp),
            };
            out.push(px_rect(x0, y0, x1, y1));
        };
        if arm == D {
            // two strokes, with a gap a stroke wide between them
            for (o, side) in [(-a - t, across_lo), (-a + t, across_hi)] {
                let e = if side == D {
                    End::Near
                } else if side != N {
                    End::Past(ext(side))
                } else if opposite != N {
                    End::Through
                } else {
                    End::Past(reach)
                };
                stroke(end(e), o, t);
            }
        } else {
            let against_double = opposite == N && across_lo == D && across_hi == D;
            stroke(end(if against_double { End::Near } else { End::Past(reach) }), -(thick(arm) / 2), thick(arm));
        }
    }
    if let Some(n) = dashes(code) {
        // a dashed line is the solid one cut into `n` equal periods (whole pixels), each a dash and a gap;
        // the gap is split over the period's two ends (so two cells side by side have the same gap at their
        // edge as inside) and is at least a pixel, as is the dash, wherever the cell has two pixels a period
        let horizontal = arms[0] != N;
        let len = if horizontal { wp } else { hp };
        let mut across = (0, 0);
        for s in &out {
            if let Some((r, _)) = solid_rect(s) {
                let (b0, b1) = if horizontal { (r.min.y - rect.min.y, r.max.y - rect.min.y) } else { (r.min.x - rect.min.x, r.max.x - rect.min.x) };
                across = ((b0 * ppp).round() as i32, (b1 * ppp).round() as i32);
            }
        }
        let mut dashes = vec![];
        for k in 0..n {
            let (from, to) = (k * len / n, (k + 1) * len / n);
            let period = to - from;
            if period < 2 {
                // (no room for a gap: the line stays whole)
                dashes = vec![(0, len)];
                break;
            }
            let gap = ((period as f32 / 3.0).round() as i32).max(1);
            let (before, after) = (gap / 2, gap - gap / 2);
            dashes.push((from + before, to - after));
        }
        return Some(dashes.into_iter().map(|(s, e)| if horizontal { px_rect(s, across.0, e, across.1) } else { px_rect(across.0, s, across.1, e) }).collect());
    }
    Some(out)
}

/// The block elements: the fractions of the cell that are filled.
fn block(code: u32, rect: Rect, snap: &impl Fn(f32) -> f32, fg: Color32, bg: Color32) -> Vec<Shape> {
    let (w, h) = (rect.width(), rect.height());
    let part = |x0: f32, y0: f32, x1: f32, y1: f32, c: Color32| solid(Rect::from_min_max(pos2(snap(rect.min.x + w * x0), snap(rect.min.y + h * y0)), pos2(snap(rect.min.x + w * x1), snap(rect.min.y + h * y1))), c);
    let n = code - 0x2580;
    let quads = |ul: bool, ur: bool, ll: bool, lr: bool| {
        let mut v = vec![];
        for (on, x0, y0) in [(ul, 0.0, 0.0), (ur, 0.5, 0.0), (ll, 0.0, 0.5), (lr, 0.5, 0.5)] {
            if on {
                v.push(part(x0, y0, x0 + 0.5, y0 + 0.5, fg));
            }
        }
        v
    };
    match n {
        0x00 => vec![part(0.0, 0.0, 1.0, 0.5, fg)],
        0x01..=0x07 => vec![part(0.0, 1.0 - n as f32 / 8.0, 1.0, 1.0, fg)],
        0x08 => vec![part(0.0, 0.0, 1.0, 1.0, fg)],
        0x09..=0x0F => vec![part(0.0, 0.0, (0x10 - n) as f32 / 8.0, 1.0, fg)],
        0x10 => vec![part(0.5, 0.0, 1.0, 1.0, fg)],
        0x11..=0x13 => vec![part(0.0, 0.0, 1.0, 1.0, bg.lerp_to_gamma(fg, (n - 0x10) as f32 * 0.25))],
        0x14 => vec![part(0.0, 0.0, 1.0, 1.0 / 8.0, fg)],
        0x15 => vec![part(7.0 / 8.0, 0.0, 1.0, 1.0, fg)],
        0x16 => quads(false, false, true, false),
        0x17 => quads(false, false, false, true),
        0x18 => quads(true, false, false, false),
        0x19 => quads(true, false, true, true),
        0x1A => quads(true, false, false, true),
        0x1B => quads(true, true, true, false),
        0x1C => quads(true, true, false, true),
        0x1D => quads(false, true, false, false),
        0x1E => quads(false, true, true, false),
        _ => quads(false, true, true, true),
    }
}

/// The rounded corners (U+256D..=U+2570): a curve from the middle of one edge to the middle of another.
fn arc(code: u32, rect: Rect, (mx, my): (f32, f32), light: f32, fg: Color32) -> Shape {
    let (ex, ey) = match code {
        0x256D => (rect.max.x, rect.max.y),
        0x256E => (rect.min.x, rect.max.y),
        0x256F => (rect.min.x, rect.min.y),
        _ => (rect.max.x, rect.min.y),
    };
    let (a, c, b) = (pos2(ex, my), pos2(mx, my), pos2(mx, ey));
    let points = (0..=12)
        .map(|k| {
            let t = k as f32 / 12.0;
            let u = 1.0 - t;
            pos2(u * u * a.x + 2.0 * u * t * c.x + t * t * b.x, u * u * a.y + 2.0 * u * t * c.y + t * t * b.y)
        })
        .collect();
    Shape::line(points, Stroke::new(light, fg))
}

/// The diagonals (U+2571..=U+2573): `/`, `\` and both.
fn diagonals(code: u32, rect: Rect, light: f32, fg: Color32) -> Vec<Shape> {
    let s = Stroke::new(light, fg);
    let mut v = vec![];
    if code != 0x2572 {
        v.push(Shape::line_segment([rect.left_bottom(), rect.right_top()], s));
    }
    if code != 0x2571 {
        v.push(Shape::line_segment([rect.left_top(), rect.right_bottom()], s));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const FG: Color32 = Color32::WHITE;
    const BG: Color32 = Color32::BLACK;

    /// The cell as pixels (the rectangles only; arcs and diagonals aren't rectangles): `#` where filled.
    fn raster(ch: char, w: f32, h: f32) -> Vec<Vec<bool>> {
        raster_at(ch, w, h, 1.0)
    }

    /// The same, with `w` x `h` pixels of a screen that has `ppp` pixels to the point.
    fn raster_at(ch: char, w: f32, h: f32, ppp: f32) -> Vec<Vec<bool>> {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), eframe::egui::vec2(w / ppp, h / ppp));
        let mut g = vec![vec![false; w as usize]; h as usize];
        for s in shapes(ch, rect, ppp, FG, BG).unwrap() {
            if let Some((r, _)) = solid_rect(&s) {
                // (every edge is on a whole pixel)
                for v in [r.min.x, r.max.x, r.min.y, r.max.y] {
                    assert!(((v * ppp).round() - v * ppp).abs() < 1e-3, "{}: an edge off the pixels: {}", ch, v * ppp);
                }
                for y in ((r.min.y * ppp).round() as usize)..((r.max.y * ppp).round() as usize) {
                    for x in ((r.min.x * ppp).round() as usize)..((r.max.x * ppp).round() as usize) {
                        g[y][x] = true;
                    }
                }
            }
        }
        g
    }

    fn show(ch: char, w: f32, h: f32) -> String {
        raster(ch, w, h).iter().map(|r| r.iter().map(|&b| if b { '#' } else { '.' }).collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn every_character_in_the_ranges_is_drawn() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), eframe::egui::vec2(9.0, 18.0));
        for code in 0x2500..=0x259Fu32 {
            let ch = char::from_u32(code).unwrap();
            let s = shapes(ch, rect, 1.0, FG, BG);
            assert!(s.as_ref().map_or(false, |s| !s.is_empty()), "U+{:04X} has no shapes", code);
        }
        assert!(shapes('a', rect, 1.0, FG, BG).is_none());
        assert!(shapes('\u{25a0}', rect, 1.0, FG, BG).is_none());
    }

    #[test]
    fn a_dashed_line_is_broken_into_its_dashes_with_the_same_gap_at_the_cell_edges() {
        // (count the runs of filled pixels along the middle row / column)
        let runs = |row: Vec<bool>| row.windows(2).filter(|w| !w[0] && w[1]).count() + usize::from(row[0]);
        for (ch, n) in [('\u{2504}', 3), ('\u{2508}', 4), ('\u{254C}', 2), ('\u{2505}', 3), ('\u{2509}', 4), ('\u{254D}', 2)] {
            let g = raster(ch, 12.0, 24.0);
            let mid: Vec<bool> = g.iter().find(|r| r.iter().any(|&b| b)).unwrap().clone();
            assert_eq!(runs(mid.clone()), n, "{}: {}", ch, show(ch, 12.0, 24.0));
            assert!(!mid[0] || !mid[11], "{}: a dash at both edges of the cell", ch);
        }
        for (ch, n) in [('\u{2506}', 3), ('\u{250A}', 4), ('\u{254E}', 2), ('\u{2507}', 3), ('\u{250B}', 4), ('\u{254F}', 2)] {
            let g = raster(ch, 12.0, 24.0);
            let x = (0..12).find(|&x| g.iter().any(|r| r[x])).unwrap();
            let col: Vec<bool> = g.iter().map(|r| r[x]).collect();
            assert_eq!(runs(col.clone()), n, "{}: {}", ch, show(ch, 12.0, 24.0));
            assert!(!col[0] || !col[23], "{}: a dash at both edges of the cell", ch);
        }
        // (the solid line still is one piece)
        let solid: Vec<bool> = raster('\u{2500}', 12.0, 24.0).iter().find(|r| r.iter().any(|&b| b)).unwrap().clone();
        assert!(solid.iter().all(|&b| b));
    }

    #[test]
    fn dashes_and_gaps_are_whole_pixels_of_at_least_one_in_small_cells() {
        // the runs of filled (or empty) pixels along a line: (filled?, length)
        let runs = |line: &[bool]| {
            let mut v: Vec<(bool, usize)> = vec![];
            for &b in line {
                match v.last_mut() {
                    Some(l) if l.0 == b => l.1 += 1,
                    _ => v.push((b, 1)),
                }
            }
            v
        };
        // a cell 10 pixels wide (and 20 high), at the scales a screen has
        for ppp in [1.0f32, 1.25, 1.5] {
            for (code, n, horizontal) in [
                (0x2504u32, 3usize, true), (0x2505, 3, true), (0x2508, 4, true), (0x2509, 4, true), (0x254C, 2, true), (0x254D, 2, true),
                (0x2506, 3, false), (0x2507, 3, false), (0x250A, 4, false), (0x250B, 4, false), (0x254E, 2, false), (0x254F, 2, false),
            ] {
                let ch = char::from_u32(code).unwrap();
                let g = raster_at(ch, 10.0, 20.0, ppp);
                let line: Vec<bool> = if horizontal {
                    let y = (0..20).find(|&y| g[y].iter().any(|&b| b)).unwrap();
                    g[y].clone()
                } else {
                    let x = (0..10).find(|&x| g.iter().any(|r| r[x])).unwrap();
                    g.iter().map(|r| r[x]).collect()
                };
                let r = runs(&line);
                let dashes: Vec<&(bool, usize)> = r.iter().filter(|x| x.0).collect();
                assert_eq!(dashes.len(), n, "U+{:04X} at {}: {:?}", code, ppp, r);
                // every dash a pixel or more, every gap inside the cell a pixel or more
                assert!(r.iter().all(|x| x.1 >= 1));
                // at the cell's two ends together, a gap of a pixel or more (beside the next cell's)
                let edges = r.first().filter(|x| !x.0).map_or(0, |x| x.1) + r.last().filter(|x| !x.0).map_or(0, |x| x.1);
                assert!(edges >= 1, "U+{:04X} at {}: no gap at the edge: {:?}", code, ppp, r);
            }
        }
    }

    #[test]
    fn a_line_runs_edge_to_edge_so_the_next_cell_joins_it() {
        for (w, h) in [(9.0, 18.0), (10.0, 21.0), (7.0, 15.0), (13.0, 26.0)] {
            let g = raster('─', w, h);
            let rows: Vec<usize> = (0..h as usize).filter(|&y| g[y].iter().any(|&b| b)).collect();
            assert!(!rows.is_empty());
            for &y in &rows {
                assert!(g[y].iter().all(|&b| b), "a gap in the line at {}x{}", w, h);
            }
            let g = raster('│', w, h);
            let cols: Vec<usize> = (0..w as usize).filter(|&x| g.iter().any(|r| r[x])).collect();
            for &x in &cols {
                assert!(g.iter().all(|r| r[x]), "a gap in the line at {}x{}", w, h);
            }
        }
    }

    #[test]
    fn corners_and_crossings_are_filled_where_the_lines_meet() {
        for (w, h) in [(9.0, 18.0), (10.0, 21.0), (8.0, 16.0)] {
            let (cx, cy) = ((w / 2.0) as usize, (h / 2.0) as usize);
            // a crossing has its centre; its four ends reach the edges
            let g = raster('┼', w, h);
            assert!(g[cy][cx] || g[cy - 1][cx] || g[cy][cx - 1]);
            assert!(g[cy].iter().any(|&b| b) && (0..h as usize).any(|y| g[y][cx] || g[y][cx - 1]));
            // a corner: no pixel beyond its two arms
            let g = raster('┌', w, h);
            assert!(!g[0][0] && !g[h as usize - 1][0] && !g[0][w as usize - 1]);
            assert!(g[cy + 2][cx] || g[cy + 2][cx - 1]);
            // the corner of ┌ has no notch at its outer corner
            let mut outer = false;
            for y in 0..h as usize {
                for x in 0..w as usize {
                    if g[y][x] {
                        outer = true;
                        assert!(y >= cy - 2 && x >= cx - 2, "a pixel outside ┌ at {},{}", x, y);
                    }
                }
            }
            assert!(outer);
        }
    }

    #[test]
    fn blocks_are_the_fractions_they_name() {
        let count = |ch| raster(ch, 8.0, 16.0).iter().flatten().filter(|&&b| b).count();
        assert_eq!(count('█'), 8 * 16);
        assert_eq!(count('▀'), 8 * 8);
        assert_eq!(count('▄'), 8 * 8);
        assert_eq!(count('▌'), 4 * 16);
        assert_eq!(count('▐'), 4 * 16);
        assert_eq!(count('▁'), 8 * 2);
        assert_eq!(count('▘'), 4 * 8);
        assert_eq!(count('▙'), 3 * 4 * 8);
        // (the halves together are the whole)
        assert_eq!(count('▀') + count('▄'), count('█'));
        // shades are a mix of the two colours, over the whole cell
        let rect = Rect::from_min_size(pos2(0.0, 0.0), eframe::egui::vec2(8.0, 16.0));
        let s = shapes('▒', rect, 1.0, FG, BG).unwrap();
        let (r, fill) = solid_rect(&s[0]).unwrap();
        assert!(fill.r() > 100 && fill.r() < 200 && r == rect);
    }

    #[test]
    fn a_double_line_has_two_strokes_with_a_gap_as_wide_as_one() {
        for (h, ppp) in [(18.0f32, 1.0f32), (21.0, 1.0), (28.0, 1.0), (36.0, 1.0), (20.0, 1.25), (30.0, 1.5), (34.0, 2.0), (40.0, 2.0)] {
            let g = raster_at('═', 9.0, h, ppp);
            let rows: Vec<usize> = (0..h as usize).filter(|&y| g[y][0]).collect();
            let t = rows.len() / 2;
            assert!(t >= 1 && rows.len() == 2 * t, "{} at {}: {:?}", h, ppp, rows);
            assert_eq!(rows[t] - rows[t - 1] - 1, t, "{}: {:?}", h, rows);
        }
    }

    #[test]
    fn at_any_scale_every_edge_is_on_a_pixel_and_the_lines_meet() {
        for ppp in [1.0f32, 1.25, 1.5, 2.0, 2.5] {
            let (w, h) = ((9.0 * ppp).round(), (18.0 * ppp).round());
            for code in 0x2500..=0x256Cu32 {
                let ch = char::from_u32(code).unwrap();
                // (the arcs and diagonals have their own tests, the dashed lines theirs)
                if (0x256D..=0x2573).contains(&code) || dashes(code).is_some() {
                    continue;
                }
                let g = raster_at(ch, w, h, ppp);
                // every stroke that reaches a cell's edge does so at the same rows and columns as the
                // same kind of stroke in the cell beside it: the top edge of ─ equals that of ┼'s arms
                let left: Vec<bool> = (0..h as usize).map(|y| g[y][0]).collect();
                let right: Vec<bool> = (0..h as usize).map(|y| g[y][w as usize - 1]).collect();
                let arms_l = arms(code).unwrap()[0];
                let arms_r = arms(code).unwrap()[1];
                assert_eq!(left.iter().any(|&b| b), arms_l != N, "U+{:04X} left at {}", code, ppp);
                assert_eq!(right.iter().any(|&b| b), arms_r != N, "U+{:04X} right at {}", code, ppp);
                if arms_l == arms_r && arms_l != N {
                    assert_eq!(left, right, "U+{:04X} at {}", code, ppp);
                }
            }
        }
        // a cell's right edge meets the next cell's left edge for the same glyph
        let g = raster_at('┼', 19.0, 38.0, 2.0);
        let row: Vec<bool> = (0..38).map(|y| g[y][0]).collect();
        assert_eq!(row, (0..38).map(|y| g[y][18]).collect::<Vec<_>>());
    }

    /// The cells as text, to look at (run with --nocapture).
    #[test]
    fn the_characters_look_right() {
        for ch in ['╔', '╠', '╬', '╦', '╩', '╒', '╟', '╤', '╪', '┏', '┼', '╼'] {
            println!("U+{:04X} {}\n{}\n", ch as u32, ch, show(ch, 9.0, 18.0));
        }
    }

    #[test]
    fn every_dash_in_a_whole_row_of_cells_is_as_thick_and_has_hard_edges_on_the_pixels() {
        use eframe::egui::epaint::{TessellationOptions, Tessellator};
        let horizontal = [0x2504u32, 0x2505, 0x2508, 0x2509, 0x254C, 0x254D];
        let vertical = [0x2506u32, 0x2507, 0x250A, 0x250B, 0x254E, 0x254F];
        for ppp in [1.0f32, 1.25, 1.5] {
            let snapv = |v: f32| (v * ppp).round() / ppp;
            // (a cell of 10 x 20 pixels, the row starting on a whole pixel that is not a whole point)
            let (cw, ch) = (10.0 / ppp, 20.0 / ppp);
            let origin = pos2(snapv(145.3), snapv(147.7));
            for code in horizontal.iter().chain(vertical.iter()) {
                let across_x = vertical.contains(code);
                let c = char::from_u32(*code).unwrap();
                let mut tess = Tessellator::new(ppp, TessellationOptions::default(), [1, 1], vec![]);
                let mut thick = std::collections::BTreeSet::new();
                for n in 0..30 {
                    let pos = if across_x { pos2(origin.x + 7.0 * cw, origin.y + n as f32 * ch) } else { pos2(origin.x + n as f32 * cw, origin.y + 7.0 * ch) };
                    let rect = Rect::from_min_size(pos, eframe::egui::vec2(cw, ch));
                    for s in shapes(c, rect, ppp, FG, BG).unwrap() {
                        let mut mesh = Mesh::default();
                        tess.tessellate_shape(s, &mut mesh);
                        for v in &mesh.vertices {
                            assert_eq!(v.color.a(), 255, "{}: a soft edge", c);
                            for q in [v.pos.x, v.pos.y] {
                                assert!(((q * ppp).round() - q * ppp).abs() < 1e-2, "{}: a vertex off the pixels at {}, cell {}, scale {}", c, q * ppp, n, ppp);
                            }
                        }
                        let xs: Vec<f32> = mesh.vertices.iter().map(|v| v.pos.x * ppp).collect();
                        let ys: Vec<f32> = mesh.vertices.iter().map(|v| v.pos.y * ppp).collect();
                        let span = |v: &[f32]| (v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min)).round() as i32;
                        thick.insert(if across_x { span(&xs) } else { span(&ys) });
                    }
                }
                assert_eq!(thick.len(), 1, "{} at scale {}: dashes of different thickness: {:?}", c, ppp, thick);
            }
        }
    }
}
