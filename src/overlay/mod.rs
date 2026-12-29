//! The on-screen overlay: the border the gun tracks, and the calibration UI.
//!
//! The gun tracks a bright border around the screen edge, so the driver draws one itself,
//! and it has to stay on screen while a game runs. That means a window that is always on
//! top, shaped so that only the border (and, while calibrating, the UI) exists at all, and
//! that never takes keyboard or mouse input, so everything reaches the game underneath.
//! Each window system does that its own way; the backends live in `x11`, `wayland` and
//! `macos` behind [`Backend`], and the scene is rendered on the CPU by [`draw`]. Nothing here
//! needs the main thread, except on macOS, where AppKit requires the overlay to be opened and
//! run on it.

pub mod artwork;
pub mod draw;
pub mod gallery;
pub mod gem;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub mod scene;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod x11;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(not(target_os = "macos"))]
use anyhow::bail;
use anyhow::Result;

/// Radius of a gem target, as a fraction of the window height: clear of the border's tabs even
/// for the targets nearest it.
#[cfg(any(target_os = "macos", test))]
pub(crate) const GEM_RADIUS: f64 = 0.055;

/// How far in from the window's edge gems and shards may be drawn, in border thicknesses. The
/// border and its tabs take the first two.
#[cfg(any(target_os = "macos", test))]
pub(crate) const GEM_INSET: f64 = 3.0;

pub use draw::Rect;
#[cfg(target_os = "macos")]
pub use macos::{aim_map, backdrop};
pub use scene::{Quality, Scene, SolveInfo};

/// What a backend's event pump reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Nothing happened within the timeout.
    Idle,
    /// The window was exposed or resized; draw again.
    Redraw,
    /// The window is gone (compositor closed it, connection lost).
    Closed,
}

/// One window on one window system.
pub trait Backend {
    /// Current window size in pixels.
    fn size(&self) -> (u32, u32);
    /// Show `px` (row-major `0x00RRGGBB`, `w * h` long, matching [`Backend::size`]).
    /// `opaque` lists the rectangles that should exist on screen; everything outside them
    /// is transparent and passes input through. `None` means the whole window is opaque.
    fn present(&mut self, px: &[u32], opaque: Option<&[Rect]>) -> Result<()>;
    /// Move the gems and shards on by one frame and play the sounds, for a scene that has them.
    fn animate(&mut self, _scene: &Scene, _now: Instant) -> Result<()> {
        Ok(())
    }
    /// Handle window-system events for up to `timeout`.
    fn pump(&mut self, timeout: Duration) -> Result<Event>;
}

/// Open a window on whatever window system the environment names: Wayland first (a
/// Wayland session usually offers X11 through XWayland too, but the layer shell is the
/// only way to stay above a fullscreen game there), then X11. Both cover the whole
/// output; `_aspect` is macOS-only for now.
#[cfg(target_os = "linux")]
pub fn open(title: &str, _aspect: f64) -> Result<Box<dyn Backend>> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match wayland::open(title) {
            Ok(b) => return Ok(b),
            Err(e) if std::env::var_os("DISPLAY").is_some() => {
                tracing::warn!("wayland overlay unavailable ({e:#}); trying X11");
            }
            Err(e) => return Err(e),
        }
    }
    if std::env::var_os("DISPLAY").is_some() {
        return x11::open(title);
    }
    bail!("no display: neither WAYLAND_DISPLAY nor DISPLAY is set")
}

/// Open the overlay window, letterboxed to `aspect` (the display profile's, so the border
/// matches what the detector models) within the screen's visible frame. Must be called on
/// the main thread.
#[cfg(target_os = "macos")]
pub fn open(title: &str, aspect: f64) -> Result<Box<dyn Backend>> {
    macos::open(title, aspect)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn open(_title: &str, _aspect: f64) -> Result<Box<dyn Backend>> {
    bail!("the overlay is not implemented on this platform yet")
}

/// Show `scene` until `stop` is set or the window goes away, and set `stop` when the
/// window goes away, so a calibration whose overlay vanished ends instead of measuring
/// blind. Redraws only when the scene changes (or the window asks), so a static border
/// costs nothing while a game runs. `aspect` letterboxes the window (macOS).
pub fn run(scene: Arc<Mutex<Scene>>, stop: Arc<AtomicBool>, aspect: f64) -> Result<()> {
    let r = run_inner(&scene, &stop, aspect);
    stop.store(true, Ordering::Relaxed);
    r
}

/// Like [`run`], but losing the window does not stop anything else: the guns keep
/// tracking whether or not the border is on screen.
pub fn run_until(scene: Arc<Mutex<Scene>>, stop: &AtomicBool, aspect: f64) -> Result<()> {
    run_inner(&scene, stop, aspect)
}

fn run_inner(scene: &Mutex<Scene>, stop: &AtomicBool, aspect: f64) -> Result<()> {
    let mut win = open("coretrigger", aspect)?;
    let mut px: Vec<u32> = Vec::new();
    let mut last: Option<(Scene, (u32, u32))> = None;
    let mut drawn: Option<Instant> = None;
    let mut hall: Vec<u32> = Vec::new();
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        let mut cur = scene.lock().map(|s| s.clone()).unwrap_or_default();
        // A flash is a timed state; once it is over the scene is different again.
        if cur.flash_until.is_some_and(|u| u <= now) {
            cur.flash_until = None;
        }
        let size = win.size();
        let ev = win.pump(Duration::from_millis(16))?;
        if ev == Event::Closed {
            break;
        }
        if cur.gems {
            win.animate(&cur, now)?;
        }
        // The live readouts change with every camera frame, and each redraw repaints the whole
        // screen: with gems to animate, refresh those a few times a second only.
        if cur.gems && drawn.is_some_and(|t| now - t < Duration::from_millis(150)) {
            if let Some((s, _)) = &last {
                cur.solve = s.solve;
                cur.aim = s.aim;
                cur.quality = s.quality;
                cur.shots = s.shots;
            }
        }
        let changed = last.as_ref().is_none_or(|(s, sz)| *s != cur || *sz != size);
        if !(changed || ev == Event::Redraw) {
            continue;
        }
        let (w, h) = size;
        if w == 0 || h == 0 {
            continue;
        }
        px.clear();
        px.resize(w as usize * h as usize, 0);
        if !cur.hidden {
            if cur.gems && hall.len() != px.len() {
                let border = f64::from(w.min(h)) * cur.border_frac;
                gallery::render(&mut hall, w, h, border);
            }
            draw::render_on(&mut px, w, h, &cur, if cur.gems { &hall } else { &[] });
        }
        // Only the border exists while just tracking; the calibration UI needs its black
        // backdrop, so then the whole window is opaque. Hidden, nothing exists.
        let rects;
        let opaque = if cur.hidden {
            rects = Vec::new();
            Some(rects.as_slice())
        } else if cur.targets.is_empty() && cur.aim.is_none() {
            rects = draw::border_rects(w, h, cur.border_frac, cur.plain);
            Some(rects.as_slice())
        } else {
            None
        };
        win.present(&px, opaque)?;
        last = Some((cur, size));
        drawn = Some(now);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::draw::{border_rects, draw_border, px, Canvas, Glyph, BLACK, WHITE};

    /// Bright gems and shards inside the border must not cost the tracker the border: every side
    /// still found, corners in place, for a whole gem and a fresh burst at each target.
    #[test]
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_possible_wrap
    )]
    fn gems_do_not_disturb_the_border() {
        use super::gem;
        use crate::vision::acquire::{acquire, AcquireParams};
        let (w, h, m) = (1280usize, 720usize, 60usize);
        let mut base = vec![0u32; w * h];
        let mut c = Canvas {
            px: &mut base,
            w: w as i64,
            h: h as i64,
        };
        let mut hall = Vec::new();
        super::gallery::render(&mut hall, w as u32, h as u32, 0.03 * h as f64);
        c.px.copy_from_slice(&hall);
        let t = draw_border(&mut c, w as u32, h as u32, 0.03, false) as f64;
        let inset = (t * super::GEM_INSET) as usize;
        for (i, at) in [15.0, 50.0, 85.0]
            .into_iter()
            .flat_map(|y| [15.0, 50.0, 85.0].map(|x| [x, y]))
            .enumerate()
        {
            for burst in [None, Some(0.02), Some(0.12), Some(0.4)] {
                let reach = if burst.is_some() {
                    gem::SHATTER_REACH
                } else {
                    gem::GEM_REACH
                };
                let n = (2.0 * reach * super::GEM_RADIUS * h as f64) as usize;
                let mut sprite = Vec::new();
                match burst {
                    Some(s) => gem::draw_shatter(&mut sprite, n, i, 0.5, s),
                    None => gem::draw_gem(&mut sprite, n, i, 0.5, 1.0),
                }
                let mut buf = base.clone();
                for (k, &p) in sprite.iter().enumerate() {
                    let x = at[0] / 100.0 * w as f64 - n as f64 / 2.0 + (k % n) as f64;
                    let y = at[1] / 100.0 * h as f64 - n as f64 / 2.0 + (k / n) as f64;
                    let ok = |v: f64, len: usize| v >= inset as f64 && v < (len - inset) as f64;
                    if p != BLACK && ok(x, w) && ok(y, h) {
                        // Premultiplied "over", as the window server does it.
                        let under = &mut buf[y as usize * w + x as usize];
                        let keep = 255 - (p >> 24);
                        let ch = |s: u32| {
                            (((p >> s) & 255) + ((*under >> s) & 255) * keep / 255).min(255) << s
                        };
                        *under = ch(16) | ch(8) | ch(0);
                    }
                }
                let (fw, fh) = (w + 2 * m, h + 2 * m);
                let mut luma = vec![5u8; fw * fh];
                for (k, &p) in buf.iter().enumerate() {
                    let [b, g, r, _] = p.to_le_bytes().map(u32::from);
                    // A camera lifts dark tones: assume it does so generously.
                    let l = f64::from(r * 77 + g * 150 + b * 29) / 256.0 / 255.0;
                    luma[(k / w + m) * fw + k % w + m] = (5.0 + 225.0 * l.powf(0.7)) as u8;
                }
                let q = acquire(&luma, fw, fh, &AcquireParams::default()).expect("found");
                assert!(q.from_lines && q.sides == 0b1111, "target {i} {burst:?}: {q:?}");
                assert!(q.tabs >= 20, "target {i} {burst:?}: {} tabs", q.tabs);
                let want = [[60.0, 60.0], [1339.0, 60.0], [1339.0, 779.0], [60.0, 779.0]];
                for (got, want) in q.corners.iter().zip(want) {
                    assert!(
                        (got[0] - want[0]).abs() < 3.0 && (got[1] - want[1]).abs() < 3.0,
                        "target {i} {burst:?}: {got:?} vs {want:?}"
                    );
                }
            }
        }
    }

    /// While calibrating, only the target to shoot is on screen, and nothing marks the live aim.
    #[test]
    fn calibration_shows_one_target_and_no_aim() {
        use super::{draw::render, Scene};
        let (w, h) = (640u32, 360u32);
        let shot = |targets: Vec<[f64; 2]>, aim| {
            let mut buf = vec![0u32; (w * h) as usize];
            let scene = Scene {
                border_frac: 0.03,
                plain: false,
                measured: vec![None; targets.len()],
                targets,
                current: Some(0),
                aim,
                ..Default::default()
            };
            render(&mut buf, w, h, &scene);
            buf
        };
        let one = shot(vec![[15.0, 15.0]], None);
        assert!(one == shot(vec![[15.0, 15.0], [85.0, 50.0]], None));
        assert!(one == shot(vec![[15.0, 15.0]], Some([50.0, 50.0])));
        assert!(one != shot(vec![[50.0, 15.0]], None), "the target is drawn");
    }

    /// The border the overlay draws must be one the detector decodes: render it, take it
    /// as a camera frame, and check every side and most tabs come back.
    #[test]
    fn drawn_border_decodes() {
        use crate::vision::acquire::{acquire, AcquireParams};
        let (w, h) = (1280u32, 720u32);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut c = Canvas {
            px: &mut buf,
            w: i64::from(w),
            h: i64::from(h),
        };
        c.fill(BLACK);
        draw_border(&mut c, w, h, 0.03, false);
        // Seen from a little further back: the border inside a black margin.
        let (m, fw, fh) = (60usize, 1280 + 120, 720 + 120);
        let mut luma = vec![5u8; fw * fh];
        for y in 0..h as usize {
            for x in 0..w as usize {
                if buf[y * w as usize + x] == WHITE {
                    luma[(y + m) * fw + x + m] = 230;
                }
            }
        }
        let q = acquire(&luma, fw, fh, &AcquireParams::default()).expect("found");
        assert!(q.from_lines && q.sides == 0b1111, "{q:?}");
        assert!(q.tabs >= 24, "only {} tabs decoded", q.tabs);
        let want = [[60.0, 60.0], [1339.0, 60.0], [1339.0, 779.0], [60.0, 779.0]];
        for (got, want) in q.corners.iter().zip(want) {
            assert!(
                (got[0] - want[0]).abs() < 3.0 && (got[1] - want[1]).abs() < 3.0,
                "{got:?} vs {want:?}"
            );
        }
    }

    /// The shape rectangles must cover exactly the pixels the border paints, or the game
    /// would show through a gap in the border (or be hidden behind an invisible strip).
    #[test]
    #[allow(
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation
    )]
    fn border_rects_match_drawn_border() {
        let (w, h) = (1280u32, 960u32);
        let mut buf = vec![0u32; (w * h) as usize];
        let mut c = Canvas {
            px: &mut buf,
            w: i64::from(w),
            h: i64::from(h),
        };
        draw_border(&mut c, w, h, 0.03, false);
        let mut covered = vec![false; (w * h) as usize];
        for r in border_rects(w, h, 0.03, false) {
            for y in r.y..r.y + r.h as i32 {
                for x in r.x..r.x + r.w as i32 {
                    covered[(y as u32 * w + x as u32) as usize] = true;
                }
            }
        }
        for (i, (&p, &cov)) in buf.iter().zip(&covered).enumerate() {
            assert_eq!(
                p == WHITE,
                cov,
                "pixel {} ({}, {})",
                i,
                i as u32 % w,
                i as u32 / w
            );
        }
    }

    #[test]
    fn canvas_primitives_stay_in_bounds() {
        let mut buf = vec![0u32; 20 * 10];
        let mut c = Canvas {
            px: &mut buf,
            w: 20,
            h: 10,
        };
        c.rect(-5, -5, 100, 100, WHITE);
        assert!(buf.iter().all(|&v| v == WHITE));
        let mut c = Canvas {
            px: &mut buf,
            w: 20,
            h: 10,
        };
        c.fill(BLACK);
        c.disc(0, 0, 50, 0x00FF_0000);
        c.ring(19, 9, 30, 3, 0x00FF_0000);
        c.cross(10, 5, 40, 3, 0x00FF_0000);
        c.line(-20, -20, 40, 40, 3, 0x00FF_0000);
        c.number(
            1234,
            10,
            2,
            Glyph {
                w: 4,
                h: 6,
                thickness: 1,
                colour: WHITE,
            },
        );
        // Entirely off-screen in each direction must be a no-op, not a panic.
        c.rect(100, 0, 10, 10, WHITE);
        c.rect(-100, 0, 10, 10, WHITE);
        c.rect(0, 100, 10, 10, WHITE);
        c.rect(0, -100, 10, 10, WHITE);
    }

    #[test]
    fn border_thickness_is_never_zero() {
        let mut buf = vec![0u32; 64 * 64];
        let mut c = Canvas {
            px: &mut buf,
            w: 64,
            h: 64,
        };
        c.frame(0, 0, 64, 64, px(0.0_f64.max(2.0)), WHITE);
        assert_eq!(buf[0], WHITE);
        assert_eq!(buf[64 * 32 + 32], 0);
    }
}
