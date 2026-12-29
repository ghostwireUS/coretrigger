//! Finding thin bright lines, wherever they are and whatever touches them.
//!
//! A plain border on a glossy screen in daylight has reflections lying across it, and lit things
//! around it. Followed as one bright shape, it takes on the outline of whatever it touches. But it
//! is thin, and those are wide: a pixel brighter than what is a few pixels to *both* sides of it is
//! on a thin line, and long straight rows of such pixels that meet at their ends are the frame.

use super::homography::P2;
use super::lens::Lens;
use super::lines::Line;

/// Least a line stands out from both sides, in luma.
const MIN_RISE: i32 = 20;
/// More than this counts no further, so that one lamp cannot outvote a long faint line.
const MAX_VOTE: i32 = 90;
/// Rows and columns looked at: every second one.
const SKIP: usize = 2;
/// Steepest a side may lean, across per along: about 31 degrees.
const LEAN: f64 = 0.6;
const LEANS: usize = 49;
/// Width of a cell of offsets, and the offsets covered, in pixels.
const CELL: f64 = 3.0;
const LOW: f64 = -400.0;
const CELLS: usize = 480;
/// Lines kept each way. A cluttered desk has many longer than the frame's own.
const KEEP: usize = 14;
/// How near a line its pixels lie.
const TOLERANCE: f64 = 2.5;
/// Length of the pieces a line is lit or dark in, and how many there are, from [`LOW`].
const PIECE: f64 = 4.0;
const PIECES: usize = 360;
/// Least share of a side that is lit.
const COVER: f64 = 0.55;

/// A pixel on a thin line: how far along it lies (down for upright lines, right for level ones),
/// how far across, and how much it stands out.
#[derive(Clone, Copy)]
struct Dot {
    along: f64,
    across: f64,
    rise: i32,
}

/// `across = lean * along + at`, and which pieces of it are lit.
struct Streak {
    lean: f64,
    at: f64,
    lit: [bool; PIECES],
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn piece(along: f64) -> usize {
    (((along - LOW) / PIECE).max(0.0) as usize).min(PIECES - 1)
}

impl Streak {
    /// The share of the stretch from `a` to `b` that is lit.
    fn cover(&self, a: f64, b: f64) -> f64 {
        let (a, b) = (piece(a), piece(b));
        if b <= a {
            return 0.0;
        }
        let lit = self.lit[a..=b].iter().filter(|l| **l).count();
        #[allow(clippy::cast_precision_loss)]
        let share = lit as f64 / (b - a + 1) as f64;
        share
    }

    /// The share lit just outside the stretch from `a` to `b`, where the frame has turned a corner.
    fn beyond(&self, a: f64, b: f64) -> f64 {
        self.cover(a - 20.0, a - 6.0) + self.cover(b + 6.0, b + 20.0)
    }

    fn at(&self, along: f64) -> f64 {
        self.lean * along + self.at
    }
}

/// Where an upright line and a level one cross, as (x, y).
fn cross(upright: &Streak, level: &Streak) -> P2 {
    let x = (upright.lean * level.at + upright.at) / (1.0 - upright.lean * level.lean);
    [x, level.at(x)]
}

/// Frames that thin lines in the picture make, best first, as the top, right, bottom and left
/// sides facing outward. `reach` is how many pixels to each side it must be darker.
#[must_use]
pub fn frames(luma: &[u8], w: usize, h: usize, lens: &Lens, reach: usize, min: f64) -> Vec<[Line; 4]> {
    let uprights = streaks(dots(luma, w, h, lens, reach, true));
    if uprights.len() < 2 {
        return Vec::new();
    }
    let levels = streaks(dots(luma, w, h, lens, reach, false));
    let mut found: Vec<(f64, [Line; 4])> = Vec::new();
    #[allow(clippy::cast_precision_loss)]
    let (mid_x, mid_y) = (w as f64 / 2.0, h as f64 / 2.0);
    for (i, a) in uprights.iter().enumerate() {
        for b in &uprights[i + 1..] {
            let (left, right) = if a.at(mid_y) < b.at(mid_y) { (a, b) } else { (b, a) };
            for (j, c) in levels.iter().enumerate() {
                for d in &levels[j + 1..] {
                    let (top, bottom) = if c.at(mid_x) < d.at(mid_x) { (c, d) } else { (d, c) };
                    if let Some(f) = frame(top, right, bottom, left, min) {
                        found.push(f);
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().map(|f| f.1).take(4).collect()
}

/// How well four lines make a frame, and the frame.
fn frame(top: &Streak, right: &Streak, bottom: &Streak, left: &Streak, min: f64) -> Option<(f64, [Line; 4])> {
    let [tl, tr] = [cross(left, top), cross(right, top)];
    let [br, bl] = [cross(right, bottom), cross(left, bottom)];
    let mut score = 0.0;
    for (s, a, b) in [
        (top, tl[0], tr[0]),
        (right, tr[1], br[1]),
        (bottom, bl[0], br[0]),
        (left, tl[1], bl[1]),
    ] {
        if b - a < min {
            return None;
        }
        let cover = s.cover(a + 4.0, b - 4.0);
        if cover < COVER {
            return None;
        }
        score += cover - 0.5 * s.beyond(a, b);
    }
    let centre = [
        (tl[0] + tr[0] + br[0] + bl[0]) / 4.0,
        (tl[1] + tr[1] + br[1] + bl[1]) / 4.0,
    ];
    let side = |a, b| Some(Line::through(a, b)?.oriented_away_from(centre));
    Some((score, [side(tl, tr)?, side(tr, br)?, side(br, bl)?, side(bl, tl)?]))
}

/// The pixels brighter than those `reach` away on both sides, across (`upright`) or up and down.
#[allow(clippy::cast_precision_loss)]
fn dots(luma: &[u8], w: usize, h: usize, lens: &Lens, reach: usize, upright: bool) -> Vec<Dot> {
    // Across is one pixel on for an upright line, one row on for a level one.
    let (long, wide, step, next) = if upright { (h, w, 1, w) } else { (w, h, w, 1) };
    let reach_i = i32::try_from(reach).unwrap_or(0);
    let mut out = Vec::new();
    for i in (0..long).step_by(SKIP) {
        let row = i * next;
        let l = |k: usize| i32::from(luma[row + k * step]);
        let mut k = reach;
        while k + reach < wide {
            let v = l(k);
            let rise = v - l(k - reach).max(l(k + reach));
            if rise < MIN_RISE || v < l(k - 1) || v <= l(k + 1) {
                k += 1;
                continue;
            }
            // The middle of the brightness, as the line is a few pixels wide.
            let floor = v - rise;
            let (mut sum, mut moment) = (0, 0);
            for (from_k, m) in (1 - reach_i..).zip(k + 1 - reach..k + reach) {
                let over = (l(m) - floor).max(0);
                sum += over;
                moment += over * from_k;
            }
            let mid = k as f64 + f64::from(moment) / f64::from(sum.max(1));
            let p = if upright { [mid, i as f64] } else { [i as f64, mid] };
            let p = lens.undistort(p);
            let (along, across) = if upright { (p[1], p[0]) } else { (p[0], p[1]) };
            out.push(Dot { along, across, rise: rise.min(MAX_VOTE) });
            // One dot a line.
            k += reach;
        }
    }
    out
}

/// The strongest straight lines through `dots`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
fn streaks(mut dots: Vec<Dot>) -> Vec<Streak> {
    let lean = |i: usize| LEAN * (2.0 * i as f64 / (LEANS - 1) as f64 - 1.0);
    let cell = |d: &Dot, i: usize| (((d.across - lean(i) * d.along - LOW) / CELL).max(0.0) as usize).min(CELLS - 1);
    let mut votes = vec![0i32; LEANS * CELLS];
    let vote = |votes: &mut [i32], d: &Dot, sign: i32| {
        for (i, row) in votes.chunks_exact_mut(CELLS).enumerate() {
            row[cell(d, i)] += sign * d.rise;
        }
    };
    for d in &dots {
        vote(&mut votes, d, 1);
    }
    let mut out = Vec::new();
    for _ in 0..KEEP {
        // The two cells either side of a boundary share a line.
        let pair = |row: &[i32]| row.iter().zip(&row[1..]).fold(0, |m, (a, b)| m.max(a + b));
        let (row, n) = votes
            .chunks_exact(CELLS)
            .map(pair)
            .enumerate()
            .max_by_key(|v| v.1)
            .unwrap_or_default();
        // A stretch of 30 pixels that barely shows.
        if n < 15 * MIN_RISE {
            break;
        }
        let row_votes = &votes[row * CELLS..(row + 1) * CELLS];
        let first = row_votes.windows(2).position(|v| v[0] + v[1] == n).unwrap_or(0);
        let mut s = Streak {
            lean: lean(row),
            at: LOW + CELL * (first as f64 + 1.0),
            lit: [false; PIECES],
        };
        for near in [2.0 * TOLERANCE, TOLERANCE, TOLERANCE] {
            let (mut n, mut mx, mut my) = (0.0, 0.0, 0.0);
            for d in dots.iter().filter(|d| (d.across - s.at(d.along)).abs() < near) {
                n += f64::from(d.rise);
                mx += f64::from(d.rise) * d.along;
                my += f64::from(d.rise) * d.across;
            }
            if n == 0.0 {
                break;
            }
            (mx, my) = (mx / n, my / n);
            let (mut sxx, mut sxy) = (0.0, 0.0);
            for d in dots.iter().filter(|d| (d.across - s.at(d.along)).abs() < near) {
                sxx += f64::from(d.rise) * (d.along - mx).powi(2);
                sxy += f64::from(d.rise) * (d.along - mx) * (d.across - my);
            }
            if sxx > 0.0 {
                s.lean = sxy / sxx;
                s.at = my - s.lean * mx;
            }
        }
        // Its pixels are spoken for; what else is there?
        let before = dots.len();
        dots.retain(|d| {
            let on = (d.across - s.at(d.along)).abs() < TOLERANCE;
            if on {
                s.lit[piece(d.along)] = true;
                vote(&mut votes, d, -1);
            }
            !on
        });
        if dots.len() == before {
            break;
        }
        out.push(s);
    }
    out
}
