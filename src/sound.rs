//! The calibration's gunshot and breaking gem, synthesised (no recordings, so nothing to license)
//! and played through AppKit.

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use std::f64::consts::TAU;

const RATE: u32 = 44_100;

/// White noise in -1..1.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX) * 2.0 - 1.0
    }
}

/// Scale to `peak` and fade the last 10 ms, so it neither clips nor ends in a click.
fn finish(mut s: Vec<f64>, peak: f64) -> Vec<i16> {
    let max = s.iter().fold(1e-9_f64, |m, v| m.max(v.abs()));
    let tail = (RATE / 100) as usize;
    let n = s.len();
    for (i, v) in s.iter_mut().enumerate() {
        let out = ((n - 1 - i) as f64 / tail as f64).min(1.0);
        *v *= peak / max * out;
    }
    s.iter().map(|v| (v * 32767.0) as i16).collect()
}

/// A sharp crack, a noise blast that dulls as it decays, and a low thump.
fn gunshot() -> Vec<i16> {
    let mut noise = Noise(0x1234_5678);
    let (mut low, mut phase) = (0.0, 0.0);
    let s = (0..RATE * 55 / 100)
        .map(|i| {
            let t = f64::from(i) / f64::from(RATE);
            let n = noise.next();
            low += (n - low) * (0.03 + 0.85 * (-t * 22.0).exp());
            phase += TAU * (48.0 + 130.0 * (-t * 28.0).exp()) / f64::from(RATE);
            let crack = n * (-t * 420.0).exp();
            let blast = low * (-t * 13.0).exp();
            let thump = phase.sin() * (-t * 11.0).exp();
            (1.3 * crack + 1.8 * blast + 1.1 * thump).tanh()
        })
        .collect();
    finish(s, 0.85)
}

/// Glass: a hiss of fragments and a scatter of short, high, ringing partials.
fn shatter() -> Vec<i16> {
    let mut noise = Noise(0x0BAD_CAFE);
    let mut unit = Noise(0x51_4E44);
    let mut r = || unit.next().abs();
    let partials: Vec<[f64; 4]> = (0..30)
        .map(|i| {
            let start = if i < 8 { 0.0 } else { 0.22 * r() };
            [start, 2200.0 + 7000.0 * r(), 14.0 + 40.0 * r(), 0.3 + 0.7 * r()]
        })
        .collect();
    let mut last = 0.0;
    let s = (0..RATE * 70 / 100)
        .map(|i| {
            let t = f64::from(i) / f64::from(RATE);
            let n = noise.next();
            let hiss = (n - last) * (-t * 26.0).exp();
            last = n;
            let ring: f64 = partials
                .iter()
                .filter(|p| t >= p[0])
                .map(|p| (TAU * p[1] * t).sin() * (-(t - p[0]) * p[2]).exp() * p[3])
                .sum();
            0.8 * hiss + 0.25 * ring
        })
        .collect();
    finish(s, 0.55)
}

/// 16-bit mono WAV.
fn wav(samples: &[i16]) -> Vec<u8> {
    let bytes = u32::try_from(samples.len() * 2).unwrap_or(0);
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

/// The two effects as WAV files, gunshot first.
pub fn effects() -> [Vec<u8>; 2] {
    [wav(&gunshot()), wav(&shatter())]
}

#[cfg(target_os = "macos")]
pub use player::Player;

#[cfg(target_os = "macos")]
mod player {
    use objc2::rc::Retained;
    use objc2::AllocAnyThread;
    use objc2_app_kit::NSSound;
    use objc2_foundation::NSData;

    /// Several copies of one effect, so quick shots overlap instead of cutting each other off.
    struct Voices(Vec<Retained<NSSound>>, usize);

    impl Voices {
        fn new(wav: &[u8]) -> Self {
            let data = NSData::with_bytes(wav);
            Self(
                (0..5)
                    .filter_map(|_| NSSound::initWithData(NSSound::alloc(), &data))
                    .collect(),
                0,
            )
        }

        fn play(&mut self) {
            if self.0.is_empty() {
                return;
            }
            self.1 = (self.1 + 1) % self.0.len();
            let s = &self.0[self.1];
            s.stop();
            if !s.play() {
                tracing::debug!("a sound effect did not start");
            }
        }
    }

    pub struct Player {
        shot: Voices,
        shatter: Voices,
    }

    impl Player {
        pub fn new() -> Self {
            let [shot, shatter] = super::effects();
            Self {
                shot: Voices::new(&shot),
                shatter: Voices::new(&shatter),
            }
        }
        pub fn shot(&mut self) {
            self.shot.play();
        }
        pub fn shatter(&mut self) {
            self.shatter.play();
        }
    }

    impl Default for Player {
        fn default() -> Self {
            Self::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_start_at_once_and_end_silent() {
        for s in [gunshot(), shatter()] {
            let peak = |r: &[i16]| r.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
            assert!(peak(&s[..441]) > 8000, "heard within 10 ms: {}", peak(&s[..441]));
            assert!(peak(&s) < 32000, "does not clip");
            assert!(peak(&s[s.len() - 20..]) < 200, "no click at the end");
        }
        let w = wav(&[0, 1]);
        assert_eq!((w.len(), &w[..4], &w[8..12]), (48, &b"RIFF"[..], &b"WAVE"[..]));
    }
}
