//! Render the calibration scene and its shatter to PPM images, and the sounds to WAV, to look at
//! and listen to without a gun: `cargo run --release --example gem_preview -- DIR`.
#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use coretrigger::overlay::{draw, gallery, gem, Scene};

fn main() -> std::io::Result<()> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    let (w, h) = (1470u32, 827u32);
    let t0 = std::time::Instant::now();
    let mut hall = Vec::new();
    gallery::render(&mut hall, w, h, 0.03 * f64::from(h));
    println!("hall {:?}", t0.elapsed());
    let targets = vec![[15.0, 15.0], [50.0, 50.0], [85.0, 50.0], [50.0, 85.0], [30.0, 40.0]];
    let scene = Scene {
        border_frac: 0.03,
        targets: targets.clone(),
        gems: true,
        ..Default::default()
    };
    let mut buf = vec![0; (w * h) as usize];
    draw::render_on(&mut buf, w, h, &scene, &hall);
    let r = f64::from(h) * 0.055;
    // Three gems and two bursts, as the window server would lay them over the hall.
    for (i, at) in targets.iter().enumerate() {
        let mut px = Vec::new();
        let reach = if i < 3 { gem::GEM_REACH } else { gem::SHATTER_REACH };
        let n = (2.0 * r * reach) as usize;
        let t1 = std::time::Instant::now();
        match i {
            0..=2 => gem::draw_gem(&mut px, n, i, i as f64 * 0.5 + 0.5, 1.0),
            3 => gem::draw_shatter(&mut px, n, 1, 0.0, 0.10),
            _ => gem::draw_shatter(&mut px, n, 3, 0.0, 0.32),
        }
        println!("sprite {n}px {:?}", t1.elapsed());
        for (k, &p) in px.iter().enumerate() {
            let x = (at[0] / 100.0 * f64::from(w)) as usize + k % n;
            let y = (at[1] / 100.0 * f64::from(h)) as usize + k / n;
            let (Some(x), Some(y)) = (x.checked_sub(n / 2), y.checked_sub(n / 2)) else {
                continue;
            };
            let m = 74;
            if x < m || y < m || x >= w as usize - m || y >= h as usize - m {
                continue;
            }
            let under = &mut buf[y * w as usize + x];
            let keep = 255 - (p >> 24);
            let ch = |s: u32| (((p >> s) & 255) + ((*under >> s) & 255) * keep / 255).min(255) << s;
            *under = ch(16) | ch(8) | ch(0);
        }
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in &buf {
        out.extend([(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
    }
    std::fs::write(dir.join("scene.ppm"), out)?;
    #[cfg(target_os = "macos")]
    {
        let [shot, shatter] = coretrigger::sound::effects();
        std::fs::write(dir.join("shot.wav"), shot)?;
        std::fs::write(dir.join("shatter.wav"), shatter)?;
    }
    Ok(())
}
