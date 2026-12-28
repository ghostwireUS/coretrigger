//! Which display the gun plays on (macOS).
//!
//! The border, the heads-up display and the cursor must all use the same display, so the choice
//! lives here: `global.screen` names it ([`prefer`]), [`selected`] turns the name into the
//! `NSScreen` that is attached right now (the primary display if the named one is not), and
//! [`bounds`] gives its place in the global top-left-origin space Core Graphics uses, for the
//! tracker threads, which may not touch AppKit.

use std::sync::Mutex;

use anyhow::{anyhow, Result};
use core_graphics::display::CGDisplay;
use core_graphics::geometry::{CGPoint, CGRect, CGSize};
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSNumber, NSRect, NSString};

static PREFERRED: Mutex<Option<String>> = Mutex::new(None);
/// `x, y, width, height` of the display last resolved by [`selected`].
static BOUNDS: Mutex<Option<[f64; 4]>> = Mutex::new(None);

/// Name the display to use from now on; `None` is the primary display.
pub fn prefer(name: Option<&str>) {
    if let Ok(mut p) = PREFERRED.lock() {
        *p = name.map(str::to_owned);
    }
}

/// How the config names the Mac's own display, whatever its model or the system language.
pub const BUILT_IN: &str = "built-in";
/// The first display that is not the Mac's own.
pub const EXTERNAL: &str = "external";

/// One attached display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    /// The system's name for it, numbered if another attached display shares it.
    pub name: String,
    /// The Mac's own screen, as opposed to a monitor plugged into it.
    pub built_in: bool,
}

impl Display {
    /// What the menu shows.
    pub fn label(&self) -> String {
        if self.built_in {
            "Mac's built-in display".to_owned()
        } else {
            format!("{} (external)", self.name)
        }
    }

    /// What the config stores.
    pub fn key(&self) -> &str {
        if self.built_in {
            BUILT_IN
        } else {
            &self.name
        }
    }
}

/// A second display of the same model gets a number, so each name picks exactly one.
fn unique_names(raw: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(raw.len());
    for (i, name) in raw.iter().enumerate() {
        let earlier = raw[..i].iter().filter(|n| *n == name).count();
        out.push(if earlier == 0 {
            name.clone()
        } else {
            format!("{name} ({})", earlier + 1)
        });
    }
    out
}

/// The display `preferred` asks for, if it is attached.
fn find(displays: &[Display], preferred: &str) -> Option<usize> {
    let p = preferred.trim();
    displays.iter().position(|d| {
        d.name == p
            || (d.built_in && p.eq_ignore_ascii_case(BUILT_IN))
            || (!d.built_in && p.eq_ignore_ascii_case(EXTERNAL))
    })
}

/// Whether the system says this screen is part of the Mac.
fn is_built_in(screen: &NSScreen) -> bool {
    screen
        .deviceDescription()
        .objectForKey(&NSString::from_str("NSScreenNumber"))
        .and_then(|n| n.downcast::<NSNumber>().ok())
        .is_some_and(|n| CGDisplay::new(n.unsignedIntValue()).is_builtin())
}

/// An AppKit frame (origin bottom-left of the primary display) in Core Graphics' global space
/// (origin top-left of the primary display).
fn to_global(frame: NSRect, primary_height: f64) -> [f64; 4] {
    [
        frame.origin.x,
        primary_height - (frame.origin.y + frame.size.height),
        frame.size.width,
        frame.size.height,
    ]
}

/// The attached displays, the primary one first, and which one is in use.
pub fn list(mtm: MainThreadMarker) -> (Vec<Display>, usize) {
    let screens = NSScreen::screens(mtm);
    let names = unique_names(
        screens
            .iter()
            .map(|s| s.localizedName().to_string())
            .collect(),
    );
    let displays: Vec<Display> = names
        .into_iter()
        .zip(screens.iter())
        .map(|(name, s)| Display {
            name,
            built_in: is_built_in(&s),
        })
        .collect();
    let preferred = PREFERRED.lock().ok().and_then(|p| p.clone());
    let i = preferred.and_then(|p| find(&displays, &p)).unwrap_or(0);
    (displays, i)
}

/// The display to use. Also records where it is, for [`bounds`].
pub fn selected(mtm: MainThreadMarker) -> Result<Retained<NSScreen>> {
    let (_, i) = list(mtm);
    let screens = NSScreen::screens(mtm);
    let primary = screens.firstObject().ok_or_else(|| anyhow!("no screen"))?;
    let screen = screens.iter().nth(i).unwrap_or_else(|| primary.clone());
    if let Ok(mut b) = BOUNDS.lock() {
        *b = Some(to_global(screen.frame(), primary.frame().size.height));
    }
    Ok(screen)
}

/// Resolve the display once, on the main thread, before trackers start; returns its name and
/// warns when the configured one is not attached.
pub fn resolve() -> Result<String> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| anyhow!("the display must be chosen on the main thread"))?;
    selected(mtm)?;
    let (displays, i) = list(mtm);
    let label = displays.get(i).map(Display::label).unwrap_or_default();
    if let Some(want) = PREFERRED.lock().ok().and_then(|p| p.clone()) {
        if find(&displays, &want).is_none() {
            tracing::warn!("display \"{want}\" is not attached; using {label}");
        }
    }
    Ok(label)
}

/// The selected display in the global top-left-origin space, from any thread.
pub fn bounds() -> CGRect {
    match BOUNDS.lock().ok().and_then(|b| *b) {
        Some([x, y, w, h]) => CGRect::new(&CGPoint::new(x, y), &CGSize::new(w, h)),
        None => CGDisplay::main().bounds(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_foundation::{NSPoint, NSSize};

    #[test]
    fn same_model_displays_stay_distinct() {
        let n = unique_names(vec!["Dell".into(), "LG".into(), "Dell".into()]);
        assert_eq!(n, ["Dell", "LG", "Dell (2)"]);
    }

    #[test]
    fn built_in_and_external_are_told_apart() {
        let d = |name: &str, built_in| Display {
            name: name.into(),
            built_in,
        };
        let both = [d("Built-in Retina Display", true), d("S2719DGF", false)];
        assert_eq!(find(&both, "built-in"), Some(0));
        assert_eq!(find(&both, "External"), Some(1));
        assert_eq!(find(&both, "S2719DGF"), Some(1));
        assert_eq!(find(&both, "unplugged"), None);
        // Lid closed: only the monitor is left.
        assert_eq!(find(&both[1..], "built-in"), None);
        for (i, x) in both.iter().enumerate() {
            assert_eq!(find(&both, x.key()), Some(i), "what is saved finds it again");
        }
    }

    #[test]
    fn global_bounds_flip_y() {
        // A 1440p display right of a 956-point one, their tops level: AppKit puts its bottom
        // edge below the primary's.
        let f = NSRect::new(NSPoint::new(1470.0, -484.0), NSSize::new(2560.0, 1440.0));
        assert_eq!(to_global(f, 956.0), [1470.0, 0.0, 2560.0, 1440.0]);
    }
}
