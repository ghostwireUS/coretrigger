//! The calibration's backdrop: a dim hall in perspective, traced once per window size.
//!
//! It must never look like the border to the gun's camera, so it stays dark ([`CEILING`]) and
//! fades to black well before the border's tabs.

// Pixel and colour values come from clamped screen-sized floats.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

/// The brightest any channel gets, of 1.
pub const CEILING: f64 = 0.34;

type Rgb = [f64; 3];

const HALF_WIDTH: f64 = 1.9;
const DEPTH: f64 = 7.0;

fn mix(a: Rgb, b: Rgb, k: f64) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}
fn plus(a: Rgb, b: Rgb, k: f64) -> Rgb {
    [0, 1, 2].map(|i| a[i] + b[i] * k)
}
fn smooth(lo: f64, hi: f64, v: f64) -> f64 {
    let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// A soft line of half-width `w` at distance `d`.
fn line(d: f64, w: f64) -> f64 {
    1.0 - smooth(w * 0.5, w * 1.5, d.abs())
}
/// Distance to the nearest multiple of `step`.
fn to_grid(v: f64, step: f64) -> f64 {
    (v / step - (v / step).round()).abs() * step
}

/// The colour seen along the ray through (`x`, `y`): window coordinates with the middle at the
/// origin, y up, one unit being half the window's height.
fn trace(x: f64, y: f64) -> Rgb {
    const TEAL: Rgb = [0.05, 0.55, 0.62];
    const VIOLET: Rgb = [0.38, 0.16, 0.62];
    let dir = [x, y, 1.25];
    let hit = |limit: f64, d: f64| limit / d.abs().max(1e-9);
    let (tx, ty, tz) = (hit(HALF_WIDTH, dir[0]), hit(1.0, dir[1]), DEPTH / dir[2]);
    let t = tx.min(ty).min(tz);
    let p = dir.map(|d| d * t);
    let z = p[2];
    let (mut c, glow);
    if tz <= tx && tz <= ty {
        // End wall: a big diamond outline in a pool of light.
        let r = p[0].abs() * 0.8 + (p[1] * 1.0).abs();
        c = mix([0.13, 0.11, 0.24], [0.03, 0.03, 0.08], p[0].hypot(p[1]) / 1.5);
        glow = 0.9 * line(r - 0.62, 0.03) + 0.45 * line(r - 0.44, 0.015);
        c = plus(c, VIOLET, glow);
        c = plus(c, TEAL, 0.35 * (-(r - 0.62).abs() * 7.0).exp());
        return c;
    } else if ty <= tx {
        if y < 0.0 {
            // Floor: polished tiles, catching the end wall's light and the side strips.
            let tile = ((p[0] / 0.76).round() + (z / 0.76).round()).rem_euclid(2.0);
            c = mix([0.035, 0.04, 0.08], [0.075, 0.08, 0.14], tile);
            let seam = to_grid(p[0] - 0.38, 0.76).min(to_grid(z - 0.38, 0.76));
            c = mix(c, [0.01, 0.01, 0.03], line(seam, 0.012));
            c = plus(c, VIOLET, 0.42 * (-p[0] * p[0] * 3.0).exp() * smooth(1.5, DEPTH, z));
            c = plus(c, TEAL, 0.28 * (-(HALF_WIDTH - p[0].abs()) * 3.5).exp());
        } else {
            // Ceiling: beams, with a row of lamps down the middle.
            c = mix([0.03, 0.03, 0.06], [0.055, 0.055, 0.10], line(to_grid(z, 1.2), 0.12));
            let lamp = line(to_grid(z - 0.6, 1.2), 0.07) * line(p[0], 0.45);
            c = plus(c, [0.42, 0.40, 0.55], 0.75 * lamp);
        }
    } else {
        // Side walls: panels between pillars, a light strip along the top and the bottom.
        let pillar = line(to_grid(z, 1.4), 0.13);
        c = mix([0.055, 0.05, 0.12], [0.10, 0.09, 0.19], pillar);
        let panel = line(to_grid(z - 0.7, 1.4) - 0.42, 0.012) * line(p[1], 0.42);
        c = plus(c, VIOLET, 0.35 * panel);
        for strip in [-0.86, 0.86] {
            let d = p[1] - strip;
            c = plus(c, TEAL, 0.75 * line(d, 0.018) + 0.30 * (-d.abs() * 7.0).exp());
        }
    }
    // Haze towards the far end.
    mix(c, [0.10, 0.07, 0.20], 0.55 * smooth(2.0, DEPTH, z))
}

/// Fill `out` with the hall for a `w`x`h` window whose border is `border` pixels thick.
pub fn render(out: &mut Vec<u32>, w: u32, h: u32, border: f64) {
    out.clear();
    out.reserve(w as usize * h as usize);
    let (fw, fh) = (f64::from(w), f64::from(h));
    let (dark, clear) = (3.0 * border, 3.0 * border + fh * 0.10);
    for yi in 0..h {
        for xi in 0..w {
            let (px, py) = (f64::from(xi) + 0.5, f64::from(yi) + 0.5);
            let edge = px.min(py).min(fw - px).min(fh - py);
            if edge <= dark {
                out.push(0);
                continue;
            }
            let c = trace((px - fw / 2.0) / (fh / 2.0), (fh / 2.0 - py) / (fh / 2.0));
            let k = smooth(dark, clear, edge);
            // A pixel's worth of noise hides banding in such dark gradients.
            let n = f64::from((xi.wrapping_mul(73) ^ yi.wrapping_mul(151)) % 17) / 17.0 - 0.5;
            let [r, g, b] = c.map(|v| (v.min(CEILING) * k * 255.0 + n).clamp(0.0, 255.0) as u32);
            out.push(r << 16 | g << 8 | b);
        }
    }
}
