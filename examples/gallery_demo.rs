//! The calibration gallery in its real windows, shooting itself: no gun, no camera.
//! `cargo run --release --example gallery_demo -- [display] [seconds]`

#[cfg(target_os = "macos")]
fn main() -> anyhow::Result<()> {
    use coretrigger::overlay::{self, Scene};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    let mut args = std::env::args().skip(1);
    coretrigger::screens::prefer(args.next().as_deref());
    let seconds: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(8);
    println!("showing on {}", coretrigger::screens::resolve()?);
    let targets: Vec<[f64; 2]> = [15.0, 50.0, 85.0]
        .into_iter()
        .flat_map(|y| [15.0, 50.0, 85.0].map(|x| [x, y]))
        .collect();
    let scene = Arc::new(Mutex::new(Scene {
        border_frac: 0.03,
        measured: vec![None; targets.len()],
        current: Some(0),
        targets: targets.clone(),
        gems: true,
        sounds: true,
        quality: overlay::Quality::Good,
        ..Default::default()
    }));
    let stop = Arc::new(AtomicBool::new(false));
    let shooter = {
        let (scene, stop) = (scene.clone(), stop.clone());
        std::thread::spawn(move || {
            let end = Instant::now() + Duration::from_secs(seconds);
            let mut next = 0;
            while Instant::now() < end {
                std::thread::sleep(Duration::from_millis(900));
                let Ok(mut s) = scene.lock() else { break };
                s.shots += 1;
                // Every third shot misses.
                if s.shots % 3 == 0 || next >= targets.len() {
                    s.flash_until = Some(Instant::now() + Duration::from_millis(700));
                    continue;
                }
                s.measured[next] = Some(targets[next]);
                next += 1;
                s.current = (next < targets.len()).then_some(next);
                s.done = next >= targets.len();
            }
            stop.store(true, Ordering::Relaxed);
        })
    };
    // The gun: circles the middle, then points away for a moment.
    {
        let (scene, stop) = (scene.clone(), stop.clone());
        std::thread::spawn(move || {
            let t0 = Instant::now();
            while !stop.load(Ordering::Relaxed) {
                let turn = t0.elapsed().as_secs_f64() / 4.0;
                let a = turn * std::f64::consts::TAU;
                if let Ok(mut s) = scene.lock() {
                    s.aim = (turn.fract() < 0.75)
                        .then(|| [50.0 + 25.0 * a.cos(), 50.0 + 25.0 * a.sin()]);
                }
                std::thread::sleep(Duration::from_millis(16));
            }
        });
    }
    let cover = overlay::backdrop()?;
    overlay::run(scene, stop, 16.0 / 9.0)?;
    drop(cover);
    let _ = shooter.join();
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
