//! Tracking a plain border: a thin white frame with nothing on it that says which side is which.
//!
//! The coded border ([`super::code`]) can be placed from one or two visible sides; a plain one
//! needs all four, or three and the places where they stop. In exchange it can be a thin line. Only
//! its outer edge is measured, where the picture ends and the dark bezel begins, so nothing a game
//! draws inside the frame can move it.
//!
//! The frame is looked for as thin lines ([`super::ridge`]), and failing that as one bright shape.

use super::acquire::{
    boundary_points, convex_hull, decimate_threshold, label, rdp, sane_quad, side_of,
    AcquireParams, Blob, Quad,
};
use super::code::Side;
use super::homography::P2;
use super::lens::Lens;
use super::lines::Line;
use super::ridge::frames;

/// Places sampled along each side.
const SAMPLES: usize = 48;
/// How much brighter than the bezel the frame must be, in luma.
const MIN_CONTRAST: f64 = 20.0;
/// Shortest side of a frame made of thin lines, in pixels: a laptop from across a room. Those are
/// hard to mistake, so this can be less than `min_size`, which is for shapes of any kind.
const MIN_FRAME: f64 = 64.0;
/// Shortest usable stretch of a side, in pixels.
const MIN_SIDE: f64 = 40.0;

struct View<'a> {
    luma: &'a [u8],
    w: usize,
    h: usize,
    lens: Lens,
}

impl View<'_> {
    /// Brightness at an undistorted point, or `None` off the frame.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    fn at(&self, p: P2) -> Option<f64> {
        self.sample(self.lens.distort(p))
    }

    /// Brightness along a short stretch through `p` towards `dir`, by distance from `p`. Bending the
    /// stretch as the lens does takes three points, not one for every place looked at.
    fn along(&self, p: P2, dir: P2, half: f64) -> impl Fn(f64) -> Option<f64> + '_ {
        let bent = |d: f64| self.lens.distort([p[0] + dir[0] * d, p[1] + dir[1] * d]);
        let (back, mid, on) = (bent(-half), bent(0.0), bent(half));
        move |d| {
            let t = d / half;
            let c = |k: usize| mid[k] + t * (on[k] - back[k]) / 2.0 + t * t * ((on[k] + back[k]) / 2.0 - mid[k]);
            self.sample([c(0), c(1)])
        }
    }

    /// Brightness at a point of the picture as it came.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    fn sample(&self, [x, y]: P2) -> Option<f64> {
        if !(x >= 0.0 && y >= 0.0 && x < (self.w - 1) as f64 && y < (self.h - 1) as f64) {
            return None;
        }
        let (x0, y0) = (x as usize, y as usize);
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let i = y0 * self.w + x0;
        let l = |k: usize| f64::from(self.luma[k]);
        Some(
            (l(i) * (1.0 - fx) + l(i + 1) * fx) * (1.0 - fy)
                + (l(i + self.w) * (1.0 - fx) + l(i + self.w + 1) * fx) * fy,
        )
    }

    #[allow(clippy::cast_precision_loss)]
    fn near_frame_edge(&self, p: P2) -> bool {
        const MARGIN: f64 = 4.0;
        let [x, y] = self.lens.distort(p);
        x < MARGIN || y < MARGIN || x > self.w as f64 - 1.0 - MARGIN || y > self.h as f64 - 1.0 - MARGIN
    }
}

/// Follows the frame from picture to picture.
///
/// Searching a whole picture takes several milliseconds on the slow cores macOS gives an app that is
/// not in front, as this one never is during a game. Between two pictures the frame moves a few
/// pixels, so it is measured from where it should be by now, and searched for only when it is not there.
#[derive(Debug, Default)]
pub struct Tracker {
    last: Option<[P2; 4]>,
    before: Option<[P2; 4]>,
    /// Pictures since the last whole search.
    followed: u32,
}

/// Search the whole picture this often anyway, in case something else is being followed.
const SEARCH_EVERY: u32 = 30;
/// Furthest a corner may stray from the way the others went, in pixels. The frame moves as one, so a
/// side that went its own way has caught on a reflection.
const STRAY: f64 = 1.2;

impl Tracker {
    pub fn next(&mut self, luma: &[u8], w: usize, h: usize, p: &AcquireParams) -> Option<Quad> {
        let near = if self.followed < SEARCH_EVERY {
            self.follow(luma, w, h, p)
        } else {
            None
        };
        self.followed = if near.is_some() { self.followed + 1 } else { 0 };
        let found = near.or_else(|| acquire(luma, w, h, p));
        self.before = self.last;
        self.last = found.filter(|q| q.sides == 0b1111).map(|q| q.corners);
        found
    }

    fn follow(&self, luma: &[u8], w: usize, h: usize, p: &AcquireParams) -> Option<Quad> {
        let last = self.last?;
        let view = View { luma, w, h, lens: Lens::centred(p.lens_k1, w, h) };
        // It keeps going the way it was; or it has just stopped or turned.
        let onward = self.before.map(|b| {
            let mut q = last;
            for (c, b) in q.iter_mut().zip(b) {
                *c = [2.0 * c[0] - b[0], 2.0 * c[1] - b[1]];
            }
            q
        });
        onward.into_iter().chain([last]).find_map(|from| {
            let centre = [from.iter().map(|c| c[0]).sum::<f64>() / 4.0, from.iter().map(|c| c[1]).sum::<f64>() / 4.0];
            let side = |i: usize| Some(Line::through(from[i], from[(i + 1) % 4])?.oriented_away_from(centre));
            let (_, q) = settle(&view, [side(0)?, side(1)?, side(2)?, side(3)?], None, (w / 2, h / 2))?;
            let moved = |k: usize| q.corners.iter().zip(&from).map(|(a, b)| a[k] - b[k]).sum::<f64>() / 4.0;
            let (dx, dy) = (moved(0), moved(1));
            let together = q.corners.iter().zip(&from).all(|(a, b)| (a[0] - b[0] - dx).hypot(a[1] - b[1] - dy) < STRAY);
            (q.sides == 0b1111 && together).then_some(q)
        })
    }
}

/// Find the frame. Thin lines can fall below the usual threshold when the gun moves, and lamps
/// or papers can touch the frame at it, so several are tried.
pub fn acquire(luma: &[u8], w: usize, h: usize, p: &AcquireParams) -> Option<Quad> {
    let view = View {
        luma,
        w,
        h,
        lens: Lens::centred(p.lens_k1, w, h),
    };
    // Thin lines first: nothing that touches or surrounds the frame can hide those. A line is a few
    // pixels wide; from close by, more.
    for reach in [6, 13] {
        for lines in frames(luma, w, h, &view.lens, reach, MIN_FRAME) {
            if let Some((_, q)) = settle(&view, lines, None, (w / 2, h / 2)) {
                return Some(q);
            }
        }
    }
    // What is left is a frame with a side too faint to see, or a bright game right up to it.
    let min = p.min_size as usize;
    for threshold in [p.threshold, 85, 125, 32] {
        let mask = decimate_threshold(luma, w, h, threshold);
        let (labels, blobs) = label(&mask);
        let best = blobs
            .iter()
            .take(8)
            .filter(|b| b.width() >= min && b.height() >= min)
            .filter_map(|b| {
                let pts = boundary_points(&labels, mask.w, mask.h, b);
                from_blob(&view, &pts, b, (mask.w, mask.h))
            })
            .max_by_key(|(hollow, q)| (*hollow, q.blob.area));
        if let Some((_, q)) = best {
            return Some(q);
        }
    }
    None
}

/// The frame as one blob's outline, and how many of its sides are visibly hollow inside.
fn from_blob(view: &View, pts: &[P2], blob: &Blob, mask: (usize, usize)) -> Option<(u8, Quad)> {
    let full: Vec<P2> = pts
        .iter()
        .map(|p| view.lens.undistort([p[0] * 2.0 + 0.5, p[1] * 2.0 + 0.5]))
        .collect();
    let hull = convex_hull(&full);
    if hull.len() < 4 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let n = hull.len() as f64;
    let centre = hull
        .iter()
        .fold([0.0, 0.0], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n]);
    let lines = rough_sides(view, &hull, centre)?;
    settle(view, lines, Some(*blob), mask)
}

/// Measure a frame properly from roughly where its sides are, and how many are hollow inside.
fn settle(view: &View, mut lines: [Line; 4], blob: Option<Blob>, mask: (usize, usize)) -> Option<(u8, Quad)> {
    let q = corners(&lines)?;
    let centre = [q.iter().map(|c| c[0]).sum::<f64>() / 4.0, q.iter().map(|c| c[1]).sum::<f64>() / 4.0];
    let mut hollow = 0;
    let mut sides = 0b1111;
    for reach in [6.0, 3.0] {
        let q = corners(&lines)?;
        hollow = 0;
        let mut lost = None;
        let mut next = lines;
        for side in Side::ALL {
            let i = side as usize;
            // Corners run clockwise from the top left, so side `i` joins corners `i` and `i + 1`.
            let (a, b) = (q[i], q[(i + 1) % 4]);
            if let Some((line, open)) = measure(view, &lines[i], a, b, reach) {
                next[i] = line;
                hollow += u8::from(open);
            } else if lost.replace(i).is_some() {
                return None;
            }
        }
        sides = 0b1111;
        if let Some(i) = lost {
            let (before, after) = ((i + 3) % 4, (i + 1) % 4);
            let from = line_end(view, &next[before], q[before], q[i])?;
            let to = line_end(view, &next[after], q[(after + 1) % 4], q[after])?;
            next[i] = Line::through(from, to)?.oriented_away_from(centre);
            sides &= !(1 << i);
            let shape = corners(&next)?;
            if !like_a_screen(&shape, i) || !like_a_screen(&shape, i + 1) {
                return None;
            }
        }
        lines = next;
    }
    // A lit window, a lamp shade or another monitor is a bright rectangle too, but a filled one.
    // Two sides will do: a bright game can run right up to the others.
    if hollow < 2 {
        return None;
    }
    let corners = sane_quad(corners(&lines)?, mask.0, mask.1, false).ok()?;
    Some((
        hollow,
        Quad {
            corners,
            blob: blob.unwrap_or_else(|| around(&corners, mask)),
            clipped: false,
            from_lines: true,
            tabs: 0,
            sides,
        },
    ))
}

/// The box round a frame, in the half-size picture.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn around(q: &[P2; 4], mask: (usize, usize)) -> Blob {
    let span = |k: usize, most: usize| {
        let (lo, hi) = q.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| (lo.min(c[k]), hi.max(c[k])));
        let half = |v: f64| ((v / 2.0).max(0.0) as usize).min(most - 1);
        (half(lo), half(hi))
    };
    let ((x0, x1), (y0, y1)) = (span(0, mask.0), span(1, mask.1));
    Blob { label: 0, area: 0, x0, y0, x1, y1 }
}

/// The longest straight stretch of the outline facing each way, as lines facing outward.
fn rough_sides(view: &View, hull: &[P2], centre: P2) -> Option<[Line; 4]> {
    let far = |p: &P2| (p[0] - centre[0]).hypot(p[1] - centre[1]);
    let start = (0..hull.len()).max_by(|&a, &b| far(&hull[a]).total_cmp(&far(&hull[b])))?;
    let closed: Vec<P2> = (0..=hull.len()).map(|k| hull[(start + k) % hull.len()]).collect();
    let mut poly = Vec::new();
    rdp(&closed, 2.5, &mut poly);
    let mut best: [Option<(f64, Line)>; 4] = [None; 4];
    for e in poly.windows(2) {
        let len = (e[1][0] - e[0][0]).hypot(e[1][1] - e[0][1]);
        // Along the camera frame's own edge the outline is only where the view ends.
        if len < MIN_SIDE || (view.near_frame_edge(e[0]) && view.near_frame_edge(e[1])) {
            continue;
        }
        let Some(line) = Line::through(e[0], e[1]) else {
            continue;
        };
        let line = line.oriented_away_from(centre);
        let slot = &mut best[side_of(&line) as usize];
        if slot.is_none_or(|(l, _)| len > l) {
            *slot = Some((len, line));
        }
    }
    let [Some(a), Some(b), Some(c), Some(d)] = best else {
        return None;
    };
    Some([a.1, b.1, c.1, d.1])
}

fn corners(lines: &[Line; 4]) -> Option<[P2; 4]> {
    let [top, right, bottom, left] = lines;
    Some([
        top.intersect(left)?,
        top.intersect(right)?,
        bottom.intersect(right)?,
        bottom.intersect(left)?,
    ])
}

/// Whether side `i` and the one across from it could belong to a screen. From where a gun is
/// fired the two are never far from the same length or direction.
fn like_a_screen(q: &[P2; 4], i: usize) -> bool {
    let along = |k: usize| {
        let (a, b) = (q[k % 4], q[(k + 1) % 4]);
        [b[0] - a[0], b[1] - a[1]]
    };
    let (a, b) = (along(i), along(i + 2));
    let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
    // Going round the frame, sides across from each other run opposite ways.
    let cos = -(a[0] * b[0] + a[1] * b[1]) / (la * lb).max(1e-9);
    (0.75..=1.33).contains(&(la / lb.max(1e-9))) && cos > 0.966
}

/// Where a side that runs from `from` to `to` stops. When a side is too faint to see, which one is
/// when the screen is far off and seen from an angle, its neighbours still end where it is.
fn line_end(view: &View, line: &Line, from: P2, to: P2) -> Option<P2> {
    const STEP: f64 = 0.5;
    /// How much of the line to judge "lit" by, and how much of it is more than a speck.
    const RECENT: usize = 24;
    const RUN: usize = 4;
    /// This much dark after the last of it, and it has ended. A faint line has breaks in it, so
    /// all of it is looked at, to a little past where the corner should be; further on there may be
    /// other lights in line with it.
    const GAP: usize = 12;
    const PAST: f64 = 12.0;
    let len = (to[0] - from[0]).hypot(to[1] - from[1]);
    if len < MIN_SIDE {
        return None;
    }
    let dir = [(to[0] - from[0]) / len, (to[1] - from[1]) / len];
    // The line is drawn just inside its outer edge.
    let foot = |d: f64| {
        let p = [from[0] + dir[0] * d, from[1] + dir[1] * d];
        let off = line.signed_dist(p);
        [p[0] - line.a * off, p[1] - line.b * off]
    };
    let lit = |d: f64| {
        let p = foot(d);
        [0.0, 0.5, 1.0, 1.5]
            .into_iter()
            .filter_map(|n| view.at([p[0] - line.a * n, p[1] - line.b * n]))
            .fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))))
    };
    let dark = |d: f64| {
        let p = foot(d);
        view.at([p[0] + line.a * 5.0, p[1] + line.b * 5.0])
    };
    let mut recent = std::collections::VecDeque::with_capacity(RECENT);
    let mut end = None;
    let (mut run, mut gap) = (0, 0);
    let mut d = len * 0.5;
    while d < len + PAST {
        let (Some(v), Some(room)) = (lit(d), dark(d)) else {
            // Running out of the picture is not an end.
            break;
        };
        let usual = if recent.is_empty() {
            v - room
        } else {
            #[allow(clippy::cast_precision_loss)]
            let n = recent.len() as f64;
            recent.iter().sum::<f64>() / n
        };
        if v - room >= usual * 0.5 && v - room >= MIN_CONTRAST * 0.5 {
            run += 1;
            if run >= RUN {
                gap = 0;
                end = Some(d);
            }
            if recent.len() == RECENT {
                recent.pop_front();
            }
            recent.push_back(v - room);
        } else {
            run = 0;
            gap += 1;
        }
        d += STEP;
    }
    (gap >= GAP).then_some(())?;
    // Half a step on: the last lit sample and the first dark one straddle the edge.
    let end = end? + STEP * 0.5;
    (end > len * 0.8).then(|| foot(end))
}

/// The line through two of `pts` that passes nearest the most of them.
fn agreed(pts: &[P2]) -> Option<Line> {
    let mut best: Option<(f64, Line)> = None;
    let apart = (pts.len() / 3).max(1);
    for i in 0..pts.len() {
        for j in (i + apart..pts.len()).step_by(3) {
            let Some(line) = Line::through(pts[i], pts[j]) else {
                continue;
            };
            let score: f64 = pts.iter().map(|p| (1.0 - line.signed_dist(*p).abs()).max(0.0)).sum();
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, line));
            }
        }
    }
    best.map(|b| b.1)
}

/// Refit a side to where the brightness rises coming in from the bezel, to a fraction of a pixel.
/// Also says whether it gets dark again further in, as it does behind a line.
fn measure(view: &View, line: &Line, a: P2, b: P2, reach: f64) -> Option<(Line, bool)> {
    const STEP: f64 = 0.5;
    let (mut seen, mut open) = (0usize, 0usize);
    let mut pts: Vec<P2> = Vec::with_capacity(SAMPLES);
    for i in 0..SAMPLES {
        #[allow(clippy::cast_precision_loss)]
        let t = 0.04 + 0.92 * i as f64 / (SAMPLES - 1) as f64;
        let base = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let at = view.along(base, [line.a, line.b], reach + 6.0);
        let (Some(outside), Some(_)) = (at(reach), at(-reach - 6.0)) else {
            continue;
        };
        seen += 1;
        // The first bright ridge coming in, not the brightest thing further inside. But the frame is
        // white: something much fainter, just outside it, is its glow or a reflection on the bezel.
        let mut brightest = outside;
        let mut d = reach;
        while d > -reach {
            d -= STEP;
            brightest = brightest.max(at(d).unwrap_or(0.0));
        }
        let least = MIN_CONTRAST.max(0.6 * (brightest - outside));
        let (mut peak, mut peak_at) = (outside, reach);
        let mut d = reach;
        while d > -reach {
            d -= STEP;
            let v = at(d).unwrap_or(0.0);
            if v > peak {
                (peak, peak_at) = (v, d);
            } else if peak - outside > least && v < peak - 0.3 * (peak - outside) {
                break;
            }
        }
        if peak - outside < least {
            continue;
        }
        let half = f64::midpoint(outside, peak);
        let (mut d, mut prev) = (reach, outside);
        while d > peak_at {
            let v = at(d - STEP).unwrap_or(0.0);
            if v >= half {
                let out = d - STEP * (half - prev) / (v - prev).max(1e-9);
                pts.push([base[0] + line.a * out, base[1] + line.b * out]);
                break;
            }
            (d, prev) = (d - STEP, v);
        }
        let mut k = 1.0;
        while k <= 6.0 {
            if at(peak_at - k).is_some_and(|v| v < peak - 0.3 * (peak - outside)) {
                open += 1;
                break;
            }
            k += STEP;
        }
    }
    let need = (seen * 6).div_ceil(10).max(12);
    // Where a reflection crosses the side its edge is somewhere else; go by what most agree on.
    let agreed = agreed(&pts)?;
    pts.retain(|p| agreed.signed_dist(*p).abs() < 1.5);
    if pts.len() < need {
        return None;
    }
    let fit = Line::fit(&pts)?;
    pts.retain(|p| fit.signed_dist(*p).abs() < 1.0);
    if pts.len() < need {
        return None;
    }
    let mut fit = Line::fit(&pts)?;
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    if (last[0] - first[0]).hypot(last[1] - first[1]) < MIN_SIDE {
        return None;
    }
    // Keep facing outward.
    if fit.a * line.a + fit.b * line.b < 0.0 {
        fit = Line {
            a: -fit.a,
            b: -fit.b,
            c: -fit.c,
        };
    }
    Some((fit, open * 10 >= seen * 7))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vision::homography::{quad_to_quad, SCREEN_PERCENT};

    const W: usize = 640;
    const H: usize = 480;

    /// A camera frame of a screen with corners `q`: `paint` gives the brightness at a point in
    /// screen percent, `room` outside it. Averaged over each pixel, as a sensor does.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn shoot(q: [P2; 4], paint: impl Fn(P2) -> f64, room: impl Fn(P2) -> f64) -> Vec<u8> {
        let m = quad_to_quad(&q, &SCREEN_PERCENT);
        let mut out = Vec::with_capacity(W * H);
        for y in 0..H {
            for x in 0..W {
                let mut sum = 0.0;
                for k in 0..16 {
                    let p = [
                        x as f64 + (f64::from(k % 4) - 1.5) / 4.0,
                        y as f64 + (f64::from(k / 4) - 1.5) / 4.0,
                    ];
                    sum += match m.apply(p) {
                        Some(s) if (0.0..=100.0).contains(&s[0]) && (0.0..=100.0).contains(&s[1]) => paint(s),
                        _ => room(p),
                    };
                }
                out.push((sum / 16.0) as u8);
            }
        }
        out
    }

    /// A 1% line, a gap as wide, then `game`.
    fn framed(game: f64) -> impl Fn(P2) -> f64 {
        move |s: P2| {
            let edge = (s[0].min(100.0 - s[0]) * 1.6).min(s[1].min(100.0 - s[1]));
            match edge {
                e if e < 1.0 => 200.0,
                e if e < 2.0 => 17.0,
                _ => game,
            }
        }
    }

    const Q: [P2; 4] = [[180.0, 150.0], [455.0, 138.0], [462.0, 322.0], [174.0, 312.0]];

    fn worst(q: &Quad) -> f64 {
        q.corners
            .iter()
            .zip(&Q)
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_thin_frame_is_found_to_a_fraction_of_a_pixel_whatever_the_game_shows() {
        for game in [17.0, 90.0, 180.0] {
            let luma = shoot(Q, framed(game), |_| 17.0);
            let q = acquire(&luma, W, H, &AcquireParams { threshold: 48, ..Default::default() })
                .unwrap_or_else(|| panic!("game at {game} hid the frame"));
            assert!(worst(&q) < 0.8, "game {game}: {:?}", q.corners);
        }
    }

    #[test]
    fn filled_rectangles_are_not_the_frame() {
        let p = AcquireParams { threshold: 48, ..Default::default() };
        let luma = shoot(Q, |_| 200.0, |_| 17.0);
        assert!(acquire(&luma, W, H, &p).is_none(), "a lit monitor");
        // With one beside it, the frame is still the one that is picked.
        let luma = shoot(Q, framed(60.0), |r| {
            if r[0] < 140.0 && r[1] > 20.0 && r[1] < 460.0 { 220.0 } else { 17.0 }
        });
        assert!(worst(&acquire(&luma, W, H, &p).expect("the frame")) < 0.8);
    }

    #[test]
    fn daylight_on_the_glass_does_not_move_the_frame() {
        // A window reflected across the left side and the bezel around it, slats across the
        // right, and a white monitor standing next to the screen.
        let line = framed(17.0);
        let shine = |p: P2| {
            let slat = (p[1] / 7.0).rem_euclid(1.0) < 0.5;
            if (165.0..205.0).contains(&p[0]) && (125.0..260.0).contains(&p[1]) {
                if (p[0] / 9.0).rem_euclid(1.0) < 0.4 { 150.0 } else { 90.0 }
            } else if (440.0..470.0).contains(&p[0]) && (130.0..250.0).contains(&p[1]) && slat {
                140.0
            } else if p[0] > 485.0 && p[1] < 330.0 {
                230.0
            } else {
                17.0
            }
        };
        let m = quad_to_quad(&SCREEN_PERCENT, &Q);
        let luma = shoot(Q, |s| line(s).max(shine(m.apply(s).expect("on the screen"))), shine);
        let q = acquire(&luma, W, H, &AcquireParams { threshold: 48, ..Default::default() }).expect("the frame");
        assert_eq!(q.sides, 0b1111);
        assert!(worst(&q) < 1.2, "{:?}", q.corners);
    }

    #[test]
    fn a_frame_on_the_move_is_followed_to_the_same_place_a_search_finds() {
        let p = AcquireParams { threshold: 48, ..Default::default() };
        let mut t = Tracker::default();
        let mut followed = 0;
        // Still, a steady swing, a jerk and a stop.
        for (i, x) in [0.0, 0.3, 5.0, 14.0, 23.5, 33.0, 75.0, 76.0, 76.0, 76.2].into_iter().enumerate() {
            let q = Q.map(|c| [c[0] + x, c[1] - x * 0.4]);
            let luma = shoot(q, framed(90.0), |_| 17.0);
            let got = t.next(&luma, W, H, &p).unwrap_or_else(|| panic!("lost at step {i}"));
            let searched = acquire(&luma, W, H, &p).expect("a search finds it");
            for (a, b) in got.corners.iter().zip(&searched.corners) {
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.3, "step {i}: {a:?} for {b:?}");
            }
            followed += u32::from(t.followed > 0);
        }
        assert!(followed >= 6, "only {followed} were quick");
        // Gone, then back somewhere else.
        assert!(t.next(&vec![17; W * H], W, H, &p).is_none());
        let luma = shoot(Q, framed(90.0), |_| 17.0);
        assert!(worst(&t.next(&luma, W, H, &p).expect("back")) < 0.8);
    }

    #[test]
    fn a_screen_across_the_room_is_found() {
        let far = Q.map(|c| [300.0 + (c[0] - 300.0) * 0.55, 230.0 + (c[1] - 230.0) * 0.55]);
        let luma = shoot(far, framed(17.0), |_| 17.0);
        let q = acquire(&luma, W, H, &AcquireParams { threshold: 48, min_size: 60, ..Default::default() }).expect("the frame");
        for (a, b) in q.corners.iter().zip(&far) {
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 0.8, "{:?}", q.corners);
        }
    }

    #[test]
    fn a_side_too_faint_to_see_is_placed_by_its_neighbours() {
        let p = AcquireParams { threshold: 48, ..Default::default() };
        // Left, right and top in turn, as the camera saw a dim laptop screen from an angle.
        for (hidden, sides) in [(0, 0b0111), (1, 0b1101), (2, 0b1110)] {
            let line = framed(17.0);
            let luma = shoot(Q, |s| match hidden {
                0 if s[0] < 1.2 && (1.0..99.0).contains(&s[1]) => 17.0,
                1 if s[0] > 98.8 && (1.0..99.0).contains(&s[1]) => 17.0,
                2 if s[1] < 2.0 && (0.6..99.4).contains(&s[0]) => 17.0,
                _ => line(s),
            }, |_| 17.0);
            let q = acquire(&luma, W, H, &p).unwrap_or_else(|| panic!("lost without side {hidden}"));
            assert_eq!(q.sides, sides);
            assert!(worst(&q) < 2.0, "side {hidden}: {:?}", q.corners);
        }
    }

    #[test]
    fn half_a_side_does_not_make_a_smaller_screen() {
        // The bottom is hidden and the left stops half way down.
        let line = framed(17.0);
        let luma = shoot(Q, |s| {
            if s[1] > 98.0 || (s[0] < 2.0 && s[1] > 50.0) { 17.0 } else { line(s) }
        }, |_| 17.0);
        if let Some(q) = acquire(&luma, W, H, &AcquireParams { threshold: 48, ..Default::default() }) {
            assert!(worst(&q) < 2.0, "{:?}", q.corners);
        }
    }

    #[test]
    fn a_frame_running_out_of_view_is_not_guessed() {
        let q = Q.map(|c| [c[0] + 300.0, c[1]]);
        let luma = shoot(q, framed(17.0), |_| 17.0);
        assert!(acquire(&luma, W, H, &AcquireParams { threshold: 48, ..Default::default() }).is_none());
    }
}
