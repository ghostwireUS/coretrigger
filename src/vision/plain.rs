//! Tracking a plain border: a thin white frame with nothing on it that says which side is which.
//!
//! The coded border ([`super::code`]) can be placed from one or two visible sides; a plain one
//! needs all four. In exchange it can be a thin line. Only its outer edge is measured, where the
//! picture ends and the dark bezel begins, so nothing a game draws inside the frame can move it.

use super::acquire::{
    boundary_points, convex_hull, decimate_threshold, label, rdp, sane_quad, side_of,
    AcquireParams, Blob, Quad,
};
use super::code::Side;
use super::homography::P2;
use super::lens::Lens;
use super::lines::Line;

/// Places sampled along each side.
const SAMPLES: usize = 48;
/// How much brighter than the bezel the frame must be, in luma.
const MIN_CONTRAST: f64 = 20.0;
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
        let [x, y] = self.lens.distort(p);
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

/// Find the frame. Thin lines can fall below the usual threshold when the gun moves, and lamps
/// or papers can touch the frame at it, so several are tried.
pub fn acquire(luma: &[u8], w: usize, h: usize, p: &AcquireParams) -> Option<Quad> {
    let view = View {
        luma,
        w,
        h,
        lens: Lens::centred(p.lens_k1, w, h),
    };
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
    let mut lines = rough_sides(view, &hull, centre)?;
    let mut hollow = 0;
    for reach in [6.0, 3.0] {
        let q = corners(&lines)?;
        hollow = 0;
        let mut next = lines;
        for side in Side::ALL {
            let i = side as usize;
            // Corners run clockwise from the top left, so side `i` joins corners `i` and `i + 1`.
            let (line, open) = measure(view, &lines[i], q[i], q[(i + 1) % 4], reach)?;
            next[i] = line;
            hollow += u8::from(open);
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
            blob: *blob,
            clipped: false,
            from_lines: true,
            tabs: 0,
            sides: 0b1111,
        },
    ))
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
        let at = |out: f64| view.at([base[0] + line.a * out, base[1] + line.b * out]);
        let (Some(outside), Some(_)) = (at(reach), at(-reach - 6.0)) else {
            continue;
        };
        seen += 1;
        // The first bright ridge coming in, not the brightest thing further inside.
        let (mut peak, mut peak_at) = (outside, reach);
        let mut d = reach;
        while d > -reach {
            d -= STEP;
            let v = at(d).unwrap_or(0.0);
            if v > peak {
                (peak, peak_at) = (v, d);
            } else if peak - outside > MIN_CONTRAST && v < peak - 0.3 * (peak - outside) {
                break;
            }
        }
        if peak - outside < MIN_CONTRAST {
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
    for limit in [2.0, 1.0] {
        if pts.len() < need {
            return None;
        }
        let fit = Line::fit(&pts)?;
        pts.retain(|p| fit.signed_dist(*p).abs() < limit);
    }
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
    fn a_frame_running_out_of_view_is_not_guessed() {
        let q = Q.map(|c| [c[0] + 300.0, c[1]]);
        let luma = shoot(q, framed(17.0), |_| 17.0);
        assert!(acquire(&luma, W, H, &AcquireParams { threshold: 48, ..Default::default() }).is_none());
    }
}
