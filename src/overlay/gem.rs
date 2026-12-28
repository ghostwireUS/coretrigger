//! The calibration targets: a spinning cut diamond, and the shards it bursts into when hit.
//! A tiny software 3D renderer (flat-shaded triangles into the same `0x00RRGGBB` buffers as the
//! rest of the overlay), with alpha in the top byte and colours premultiplied by it.

// Pixel and colour values come from clamped screen-sized floats.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap
)]

use std::f64::consts::TAU;

type V3 = [f64; 3];
type Tri = [V3; 3];

/// How long the shards fly, in seconds.
pub const SHATTER_SECS: f64 = 0.9;
/// Half the side of the square a shatter is drawn in, in gem radii.
pub const SHATTER_REACH: f64 = 3.6;
/// The same for the whole gem.
pub const GEM_REACH: f64 = 1.9;

/// One colour per target, cycling.
const TINTS: [[f64; 3]; 5] = [
    [0.35, 0.80, 1.00],
    [1.00, 0.35, 0.55],
    [0.45, 1.00, 0.60],
    [1.00, 0.75, 0.25],
    [0.75, 0.50, 1.00],
];

/// Draw this "target" for a shot that did not count: a red gem.
pub const MISSED: usize = usize::MAX;

fn tint_of(target: usize) -> [f64; 3] {
    if target == MISSED {
        [1.0, 0.06, 0.04]
    } else {
        TINTS[target % TINTS.len()]
    }
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-9))
}
fn centre(t: &Tri) -> V3 {
    mul(add(add(t[0], t[1]), t[2]), 1.0 / 3.0)
}
/// Rotate `p` about the unit axis `k` (Rodrigues).
fn rotate(p: V3, k: V3, angle: f64) -> V3 {
    let (s, c) = angle.sin_cos();
    add(
        add(mul(p, c), mul(cross(k, p), s)),
        mul(k, dot(k, p) * (1.0 - c)),
    )
}

/// A brilliant cut: table, crown and pavilion, eight-fold, radius 1, centred on the origin.
fn facets() -> Vec<Tri> {
    let ring = |r: f64, y: f64, phase: f64, i: usize| {
        let a = TAU * (i as f64 + phase) / 8.0;
        [r * a.cos(), y, r * a.sin()]
    };
    let table = |i| ring(0.58, 0.70, 0.5, i);
    let girdle = |i| ring(1.0, 0.38, 0.0, i);
    let (top, tip) = ([0.0, 0.70, 0.0], [0.0, -0.72, 0.0]);
    let mut out = Vec::with_capacity(32);
    for i in 0..8 {
        out.push([top, table(i), table(i + 1)]);
        out.push([table(i), girdle(i), girdle(i + 1)]);
        out.push([table(i), girdle(i + 1), table(i + 1)]);
        out.push([girdle(i), tip, girdle(i + 1)]);
    }
    out
}

/// Spin about the vertical, then lean the top towards the viewer.
fn pose(p: V3, spin: f64) -> V3 {
    rotate(rotate(p, [0.0, 1.0, 0.0], spin), [1.0, 0.0, 0.0], 0.42)
}

/// A premultiplied pixel: `rgb` (0..1) at opacity `alpha`.
fn pixel(rgb: [f64; 3], alpha: f64) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    let ch = |v: f64| (v.clamp(0.0, 1.0) * a * 255.0) as u32;
    ((a * 255.0) as u32) << 24 | ch(rgb[0]) << 16 | ch(rgb[1]) << 8 | ch(rgb[2])
}

fn shade(normal: V3, tint: [f64; 3], fade: f64) -> u32 {
    let key = dot(normal, unit([-0.5, 0.8, 0.7])).max(0.0);
    let fill = dot(normal, unit([0.8, -0.2, 0.5])).max(0.0);
    let glint = key.powi(14);
    // Cut stones flash light and dark from facet to facet, with a little rainbow in it: bands of
    // an imagined room reflected in each facet, slightly apart for red, green and blue.
    let band = |shift: f64| {
        let v = (normal[0] * 5.0 + normal[1] * 3.0 + shift).sin();
        0.5 + 0.5 * v
    };
    let mut rgb = [0.0; 3];
    for (i, v) in rgb.iter_mut().enumerate() {
        let fire = band(i as f64 * 0.55);
        *v = tint[i] * (0.14 + 0.50 * key + 0.22 * fill + 0.42 * fire * fire)
            + 0.16 * fire.powi(4)
            + 0.9 * glint;
    }
    pixel(rgb, fade)
}

/// A square drawing surface `n` pixels wide, its middle the gem's centre.
struct Sprite<'a> {
    px: &'a mut [u32],
    n: usize,
    /// Pixels per gem radius.
    scale: f64,
}

impl Sprite<'_> {
    fn project(&self, p: V3) -> [f64; 2] {
        let near = 4.5 / (4.5 - p[2]).max(0.5);
        let mid = self.n as f64 / 2.0;
        [
            mid + p[0] * near * self.scale,
            mid - p[1] * near * self.scale,
        ]
    }

    fn triangle(&mut self, t: &Tri, colour: u32) {
        if colour == 0 {
            return;
        }
        let [a, b, c] = t.map(|p| self.project(p));
        let edge =
            |p: [f64; 2], q: [f64; 2], x: f64, y: f64| (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
        let area = edge(a, b, c[0], c[1]);
        if area.abs() < 1e-6 {
            return;
        }
        let limit = self.n as f64;
        let span = |k: usize| {
            let lo = a[k].min(b[k]).min(c[k]).floor().clamp(0.0, limit) as usize;
            let hi = a[k].max(b[k]).max(c[k]).ceil().clamp(0.0, limit) as usize;
            lo..hi
        };
        for y in span(1) {
            for x in span(0) {
                let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
                let inside = [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|&(p, q)| edge(p, q, fx, fy) * area >= 0.0);
                if inside {
                    self.px[y * self.n + x] = colour;
                }
            }
        }
    }

    /// Coloured light behind everything drawn so far, gone by the gem's reach.
    fn glow(&mut self, tint: [f64; 3], strength: f64) {
        let mid = self.n as f64 / 2.0;
        for (i, p) in self.px.iter_mut().enumerate() {
            if *p != 0 {
                continue;
            }
            let (x, y) = ((i % self.n) as f64 + 0.5 - mid, (i / self.n) as f64 + 0.5 - mid);
            let d = x.hypot(y) / (self.scale * (GEM_REACH - 0.05));
            if d < 1.0 {
                *p = pixel(tint, strength * (1.0 - d).powi(2));
            }
        }
    }

    /// A four-pointed star of light, `size` radii long, at `at` (gem radii, y up).
    fn sparkle(&mut self, at: [f64; 2], size: f64) {
        let len = size * self.scale;
        if len < 1.0 {
            return;
        }
        let mid = self.n as f64 / 2.0;
        let (cx, cy) = (mid + at[0] * self.scale, mid - at[1] * self.scale);
        for (i, p) in self.px.iter_mut().enumerate() {
            let x = ((i % self.n) as f64 + 0.5 - cx).abs() / len;
            let y = ((i / self.n) as f64 + 0.5 - cy).abs() / len;
            if x < 1.0 && y < 1.0 && x.sqrt() + y.sqrt() < 1.0 {
                *p = 0xFFFF_FFFF;
            }
        }
    }

    fn ring(&mut self, radius: f64, thickness: f64, colour: u32) {
        let mid = self.n as f64 / 2.0;
        for (i, p) in self.px.iter_mut().enumerate() {
            let (x, y) = ((i % self.n) as f64 + 0.5 - mid, (i / self.n) as f64 + 0.5 - mid);
            if (x.hypot(y) - radius).abs() <= thickness / 2.0 {
                *p = colour;
            }
        }
    }
}

fn surface(px: &mut Vec<u32>, n: usize, reach: f64) -> Sprite<'_> {
    px.clear();
    px.resize(n * n, 0);
    Sprite {
        scale: n as f64 / 2.0 / reach,
        px,
        n,
    }
}

/// Draw the whole gem, `size` (0..=1) of its full size, into an `n`x`n` buffer covering
/// [`GEM_REACH`] radii each way. The white dot in the middle is the point to aim at.
pub fn draw_gem(px: &mut Vec<u32>, n: usize, target: usize, spin: f64, size: f64) {
    let tint = tint_of(target);
    let mut s = surface(px, n, GEM_REACH);
    s.scale *= size.clamp(0.0, 1.0);
    for t in facets() {
        let t = t.map(|p| pose(p, spin));
        let mut normal = unit(cross(
            add(t[1], mul(t[0], -1.0)),
            add(t[2], mul(t[0], -1.0)),
        ));
        if dot(normal, centre(&t)) < 0.0 {
            normal = mul(normal, -1.0);
        }
        // The gem is convex: the facets facing the eye never overlap.
        if dot(normal, add([0.0, 0.0, 4.5], mul(centre(&t), -1.0))) > 0.0 {
            s.triangle(&t, shade(normal, tint, 1.0));
        }
    }
    let r = s.scale;
    s.glow(tint, 0.34);
    // Two sparkles that come and go as it turns.
    for (at, phase) in [([-0.42, 0.52], 0.0), ([0.55, 0.12], 2.1)] {
        let power = (spin * 1.7 + phase).sin().max(0.0).powi(6);
        s.sparkle(at, 0.42 * power);
    }
    s.ring(r * 0.055, r * 0.11, 0xFFFF_FFFF);
    s.ring(r * 0.15, r * 0.06, 0xFF08_0810);
}

/// Draw the gun sight into an `n`x`n` buffer: a ring,
/// four ticks and a centre dot, dark-edged so it shows over gems and hall alike.
pub fn draw_sight(px: &mut Vec<u32>, n: usize) {
    const INK: [f64; 3] = [1.0, 0.25, 0.12];
    let s = surface(px, n, 1.0);
    let mid = n as f64 / 2.0;
    let soft = 1.0 / s.scale;
    for (i, p) in s.px.iter_mut().enumerate() {
        let x = ((i % n) as f64 + 0.5 - mid).abs() / s.scale;
        let y = ((i / n) as f64 + 0.5 - mid).abs() / s.scale;
        let r = x.hypot(y);
        // Signed distance to the nearest stroke.
        let ring = (r - 0.62).abs() - 0.045;
        let (along, across) = (x.max(y), x.min(y));
        let tick = (across - 0.045).max((along - 0.67).abs() - 0.27);
        let d = ring.min(tick).min(r - 0.085);
        let ink = (0.5 - d / soft).clamp(0.0, 1.0);
        let edge = (0.5 - (d - 0.045) / soft).clamp(0.0, 1.0);
        *p = pixel(INK.map(|c| c * ink), edge);
    }
}

/// A repeatable random number in -1..1.
fn noise(seed: u64) -> f64 {
    let mut z = seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

/// Draw the burst `t` seconds after the hit, for a gem that was at `spin`, into an `n`x`n`
/// buffer covering [`SHATTER_REACH`] radii each way.
pub fn draw_shatter(px: &mut Vec<u32>, n: usize, target: usize, spin: f64, t: f64) {
    let tint = tint_of(target);
    let mut s = surface(px, n, SHATTER_REACH);
    let life = (t / SHATTER_SECS).clamp(0.0, 1.0);
    let fade = (1.0 - life).powf(1.3);
    // Fast at first, then drag takes over.
    let travel = 1.0 - (-3.2 * t).exp();
    let mut shards: Vec<(f64, Tri, u32)> = Vec::with_capacity(128);
    for (i, f) in facets().iter().enumerate() {
        let half = |a: V3, b: V3| mul(add(a, b), 0.5);
        let (ab, bc, ca) = (half(f[0], f[1]), half(f[1], f[2]), half(f[2], f[0]));
        for (j, piece) in [[f[0], ab, ca], [ab, f[1], bc], [ca, bc, f[2]], [ab, bc, ca]]
            .iter()
            .enumerate()
        {
            let seed = (target * 1000 + i * 4 + j) as u64 * 8;
            let r = |k: u64| noise(seed + k);
            let piece = piece.map(|p| pose(p, spin));
            let c = centre(&piece);
            let velocity = add(mul(unit(c), 1.7 + 0.7 * r(0)), mul([r(1), r(2), r(3)], 0.6));
            let axis = unit([r(4), r(5), r(6) + 0.01]);
            let mut at = add(c, mul(velocity, travel));
            at[1] -= 1.5 * t * t;
            let angle = 9.0 * r(7) * t;
            let shard = piece.map(|p| add(at, rotate(add(p, mul(c, -1.0)), axis, angle)));
            let mut normal = unit(cross(
                add(shard[1], mul(shard[0], -1.0)),
                add(shard[2], mul(shard[0], -1.0)),
            ));
            if normal[2] < 0.0 {
                normal = mul(normal, -1.0);
            }
            shards.push((at[2], shard, shade(normal, tint, fade)));
        }
    }
    shards.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, shard, colour) in &shards {
        s.triangle(shard, *colour);
    }
    // A quick shock ring sells the hit.
    if t < 0.25 {
        let k = t / 0.25;
        let (radius, thickness) = (s.scale * (0.6 + 2.4 * k), s.scale * 0.12 * (1.0 - k) + 1.0);
        s.ring(radius, thickness, pixel([1.0; 3], 1.0 - k));
    }
    s.glow(tint, 0.5 * (1.0 - life).powi(4));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gem_is_centred_and_fits() {
        let mut px = Vec::new();
        for k in 0..12 {
            draw_gem(&mut px, 200, k, f64::from(k as u32) * 0.4, 1.0);
            assert_eq!(px[100 * 200 + 100], 0xFFFF_FFFF, "aim point in the middle");
            let edge = (0..200).any(|i| {
                px[i] != 0 || px[199 * 200 + i] != 0 || px[i * 200] != 0 || px[i * 200 + 199] != 0
            });
            assert!(!edge, "the gem runs off its sprite at step {k}");
        }
    }

    #[test]
    fn shards_spread_then_vanish() {
        let lit = |t| {
            let mut px = Vec::new();
            draw_shatter(&mut px, 200, 0, 0.3, t);
            px.iter().filter(|&&p| p != 0).count()
        };
        assert!(lit(0.05) > 500 && lit(0.3) > 200, "{} {}", lit(0.05), lit(0.3));
        assert_eq!(lit(SHATTER_SECS), 0);
    }
}
