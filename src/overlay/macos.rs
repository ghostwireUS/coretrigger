//! The overlay on macOS: a borderless AppKit window holding the largest rectangle of the
//! display profile's aspect ratio that fits in the main screen's visible frame (below the
//! menu bar, beside the Dock), centred — so on an ultrawide the tracked border is the same
//! 16:9 rectangle the detector models and the game sits in, not the whole screen. It sits
//! above other apps' windows (screen-saver level) and is present on every Space including
//! full-screen ones, ignores the mouse and never becomes key, so the game underneath keeps
//! focus and input. Pixels outside the opaque rectangles are transparent, as on the other
//! backends. [`aim_map`] reports where the window sits, for mapping aim to gun positions.
//!
//! AppKit windows belong to the main thread, so this backend must be opened and pumped there;
//! [`Backend::pump`] runs the AppKit event loop by hand for up to its timeout. Callers that
//! also do other work (`run`) do it on other threads.

#![allow(unsafe_code)]

use std::ptr;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use objc2::rc::Retained;
use objc2::{define_class, msg_send, AllocAnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBitmapImageRep, NSColor,
    NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSEventModifierFlags, NSEventType, NSImage,
    NSImageScaling, NSImageView, NSResponder, NSScreen, NSScreenSaverWindowLevel, NSWindow,
    NSCursor, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSPoint, NSRect, NSSize};

use super::draw::{self, Rect};
use super::{gem, Backend, Event, Quality, Scene, GEM_INSET, GEM_RADIUS};
use crate::runtime::AimMap;

/// Which pixels of an image are see-through.
#[derive(Clone, Copy)]
pub(crate) enum Clear<'a> {
    /// None: the whole image is opaque.
    Nothing,
    /// Pure black pixels.
    Black,
    /// Whatever each pixel's top byte says: its alpha, the colours already multiplied by it.
    Alpha,
    /// Everything outside these rectangles, like the shaped windows of the other backends.
    Outside(&'a [Rect]),
}

/// An `NSImage` of `px` (row-major `0x00RRGGBB`, `w * h` long), `size` points big, with the
/// pixels `clear` names fully transparent.
pub(crate) fn ns_image(
    px: &[u32],
    w: usize,
    h: usize,
    size: NSSize,
    clear: Clear<'_>,
) -> Option<Retained<NSImage>> {
    // AppKit rejects a zero-sized bitmap (a preview before its first frame).
    if w == 0 || h == 0 || px.len() < w * h {
        return None;
    }
    let (wi, hi) = (isize::try_from(w).ok()?, isize::try_from(h).ok()?);
    // SAFETY: with null planes the rep allocates its own `w * h * 4` byte buffer, which is
    // filled below through `bitmapData` before anything reads it.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            ptr::null_mut(),
            wi,
            hi,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            wi * 4,
            32,
        )
    }?;
    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    // SAFETY: the rep owns exactly `w * h * 4` bytes at `data`.
    let out = unsafe { std::slice::from_raw_parts_mut(data, w * h * 4) };
    for (o, &p) in out.chunks_exact_mut(4).zip(px) {
        let [b, g, r, _] = p.to_le_bytes();
        let a = match clear {
            Clear::Black if p == draw::BLACK => 0,
            Clear::Alpha => p.to_le_bytes()[3],
            _ => 0xff,
        };
        o.copy_from_slice(&[r, g, b, a]);
    }
    if let Clear::Outside(rects) = clear {
        for (o, k) in out.chunks_exact_mut(4).zip(inside(w, h, rects)) {
            if !k {
                o.copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
    let ns = NSImage::initWithSize(NSImage::alloc(), size);
    ns.addRepresentation(&rep);
    Some(ns)
}

/// For each pixel of a `w`x`h` image, whether it lies inside one of `rects`.
fn inside(w: usize, h: usize, rects: &[Rect]) -> Vec<bool> {
    let mut keep = vec![false; w * h];
    for r in rects {
        let x0 = usize::try_from(r.x.max(0)).unwrap_or(0).min(w);
        let y0 = usize::try_from(r.y.max(0)).unwrap_or(0).min(h);
        let x1 = (x0 + r.w as usize).min(w);
        let y1 = (y0 + r.h as usize).min(h);
        if w == 0 || x0 >= x1 {
            continue;
        }
        for row in keep.chunks_exact_mut(w).take(y1).skip(y0) {
            row[x0..x1].fill(true);
        }
    }
    keep
}

/// Stop `-[NSApplication run]` from inside a callback: `stop:` takes effect after the next
/// event, so post one.
pub(crate) fn stop_app(app: &NSApplication) {
    app.stop(None);
    if let Some(ev) = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    ) {
        app.postEvent_atStart(&ev, true);
    }
}

struct MacOverlay {
    app: Retained<NSApplication>,
    window: Retained<NSWindow>,
    view: Retained<NSImageView>,
    size: NSSize,
    stage: Option<Stage>,
}

/// A burst in flight.
struct Burst {
    target: usize,
    spin: f64,
    since: Instant,
    /// Of a full burst.
    scale: f64,
}

/// The gem and its shards: small image views over the static picture, so animating them does
/// not repaint the whole screen. They sit in a clipping view that ends short of the border.
struct Stage {
    clip: Retained<NSView>,
    gem: Retained<NSImageView>,
    shards: Retained<NSImageView>,
    inset: f64,
    started: Instant,
    /// The target on show and when it appeared.
    current: Option<(usize, Instant)>,
    burst: Option<Burst>,
    hits: usize,
    chips: u32,
    shots: u32,
    app: Retained<NSApplication>,
    /// When the app last took the focus back, and how often it has.
    refocused: Option<Instant>,
    lost_focus: u32,
    sounds: Option<crate::sound::Player>,
    /// The gun sight, drawn where the gun points: not the mouse pointer.
    sight: Retained<NSImageView>,
    /// Where and when the gun last aimed at the screen, in window percent.
    aimed: Option<([f64; 2], Instant)>,
    /// The pointer's look while the gun aims: the gun drags it along, so it is made invisible.
    no_pointer: Option<Retained<NSCursor>>,
    px: Vec<u32>,
}

impl Stage {
    /// Turns per second, as radians.
    const SPIN: f64 = 1.6;
    /// The gun sight's size in points.
    const SIGHT: f64 = 52.0;

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn new(content: &NSView, size: NSSize, scene: &Scene) -> Self {
        let mtm = content.mtm();
        let inset = (size.width.min(size.height) * scene.border_frac * GEM_INSET).round();
        let clip = NSView::new(mtm);
        clip.setFrame(NSRect::new(
            NSPoint::new(inset, inset),
            NSSize::new(size.width - 2.0 * inset, size.height - 2.0 * inset),
        ));
        clip.setClipsToBounds(true);
        content.addSubview(&clip);
        let view = || {
            let v = NSImageView::new(mtm);
            v.setImageScaling(NSImageScaling::ScaleAxesIndependently);
            v.setHidden(true);
            clip.addSubview(&v);
            v
        };
        let (gem, shards) = (view(), view());
        let mut px = Vec::new();
        let n = (Self::SIGHT * 2.0).round() as usize;
        gem::draw_sight(&mut px, n);
        let side = NSSize::new(Self::SIGHT, Self::SIGHT);
        let sight = view();
        sight.setImage(ns_image(&px, n, n, side, Clear::Alpha).as_deref());
        sight.setFrameSize(side);
        let no_pointer = ns_image(&[0; 256], 16, 16, NSSize::new(16.0, 16.0), Clear::Alpha)
            .map(|i| {
                NSCursor::initWithImage_hotSpot(NSCursor::alloc(), &i, NSPoint::new(8.0, 8.0))
            });
        Self {
            clip,
            gem,
            shards,
            inset,
            started: Instant::now(),
            current: None,
            burst: None,
            hits: 0,
            chips: 0,
            shots: scene.shots,
            app: NSApplication::sharedApplication(mtm),
            refocused: None,
            lost_focus: 0,
            sounds: scene.sounds.then(crate::sound::Player::new),
            sight,
            aimed: None,
            no_pointer,
            px,
        }
    }

    /// Show `self.px` (`n` pixels square) in `view`, `side` points wide, centred on `at`
    /// (window percent, top-left origin).
    fn show(&self, view: &NSImageView, n: usize, side: f64, at: [f64; 2], size: NSSize) {
        let image = ns_image(&self.px, n, n, NSSize::new(side, side), Clear::Alpha);
        view.setImage(image.as_deref());
        view.setFrame(NSRect::new(
            NSPoint::new(
                at[0] / 100.0 * size.width - side / 2.0 - self.inset,
                (1.0 - at[1] / 100.0) * size.height - side / 2.0 - self.inset,
            ),
            NSSize::new(side, side),
        ));
        view.setHidden(false);
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn step(&mut self, scene: &Scene, now: Instant, size: NSSize) {
        // Only the active app may change the pointer's look, and focus can go elsewhere at any
        // time (to whatever was in front before the camera prompt, for one): the arrow then
        // showed beside the sight. Take it back while the gun is on the screen, and only then, so
        // that putting the gun down leaves the Mac usable.
        let due = self
            .refocused
            .is_none_or(|t| now - t > Duration::from_millis(250));
        if !self.app.isActive() && due && (self.refocused.is_none() || scene.quality == Quality::Good)
        {
            if self.refocused.is_some() {
                self.lost_focus += 1;
                tracing::debug!("another app took the focus ({} times); taking it back", self.lost_focus);
            }
            self.refocused = Some(now);
            #[allow(deprecated)]
            self.app.activateIgnoringOtherApps(true);
        }
        if let Some(at) = scene.aim {
            self.aimed = Some((at, now));
        }
        // Ride out a few missed camera frames before deciding the gun points elsewhere.
        match self
            .aimed
            .filter(|(_, t)| now - *t < Duration::from_millis(300))
        {
            Some((at, _)) => {
                self.sight.setFrameOrigin(NSPoint::new(
                    at[0] / 100.0 * size.width - Self::SIGHT / 2.0 - self.inset,
                    (1.0 - at[1] / 100.0) * size.height - Self::SIGHT / 2.0 - self.inset,
                ));
                self.sight.setHidden(false);
                if let Some(c) = &self.no_pointer {
                    c.set();
                }
            }
            None => {
                self.sight.setHidden(true);
                NSCursor::arrowCursor().set();
            }
        }
        let spin = (now - self.started).as_secs_f64() * Self::SPIN;
        if scene.shots != self.shots {
            self.shots = scene.shots;
            if let Some(s) = &mut self.sounds {
                s.shot();
            }
        }
        let hits = scene.measured.iter().flatten().count();
        if hits > self.hits {
            self.hits = hits;
            if let Some((target, _)) = self.current {
                self.burst = Some(Burst {
                    target,
                    spin,
                    since: now,
                    scale: 1.0,
                });
                if let Some(s) = &mut self.sounds {
                    s.shatter();
                }
            }
        } else if scene.chips > self.chips {
            if let Some((target, _)) = self.current {
                self.burst = Some(Burst {
                    target,
                    spin,
                    since: now,
                    scale: 0.55,
                });
                if let Some(s) = &mut self.sounds {
                    s.shatter();
                }
            }
        }
        self.chips = scene.chips;
        let shown = scene.current.filter(|_| !scene.done);
        if self.current.map(|c| c.0) != shown {
            self.current = shown.map(|t| (t, now));
        }
        let radius = size.height * GEM_RADIUS;
        match self
            .current
            .and_then(|(t, since)| Some((t, since, *scene.targets.get(t)?)))
        {
            Some((target, since, at)) => {
                // Pops up over a fifth of a second. Drawn at twice the size, for Retina.
                let grow = ((now - since).as_secs_f64() / 0.2).clamp(0.05, 1.0)
                    * (1.0 - 0.16 * f64::from(scene.chips.min(4)));
                let side = (2.0 * radius * gem::GEM_REACH).round();
                let n = (side * 2.0) as usize;
                // A shot that did not count turns it red and shakes it.
                let missed = scene.flash_until.is_some();
                let look = if missed { gem::MISSED } else { target };
                let shake = if missed {
                    0.5 * ((now - self.started).as_secs_f64() * 70.0).sin()
                } else {
                    0.0
                };
                let at = [at[0] + shake, at[1]];
                gem::draw_gem(&mut self.px, n, look, spin, grow);
                self.show(&self.gem, n, side, at, size);
            }
            None => self.gem.setHidden(true),
        }
        let burst = self.burst.as_ref().and_then(|b| {
            let t = (now - b.since).as_secs_f64();
            let at = *scene.targets.get(b.target)?;
            (t < gem::SHATTER_SECS).then_some((b.target, b.spin, t, at, b.scale))
        });
        if let Some((target, spin, t, at, scale)) = burst {
            let side = (2.0 * radius * gem::SHATTER_REACH * scale).round();
            let n = side as usize;
            gem::draw_shatter(&mut self.px, n, target, spin, t);
            self.show(&self.shards, n, side, at, size);
        } else {
            self.burst = None;
            self.shards.setHidden(true);
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.clip.removeFromSuperview();
        NSCursor::arrowCursor().set();
    }
}

/// Where the border goes on `screen`: letterboxed to `aspect` clear of the menu bar and Dock, or
/// with an aspect of 0 everything a full-screen game covers, which is all but the notch's strip.
fn area(screen: &NSScreen, aspect: f64) -> NSRect {
    if aspect > 0.0 {
        return fitted(screen.visibleFrame(), aspect);
    }
    let mut all = screen.frame();
    all.size.height -= screen.safeAreaInsets().top;
    all
}

/// The largest `aspect` (width over height) rectangle that fits in `within`, centred, on
/// whole points. A degenerate aspect returns `within` itself.
fn fitted(within: NSRect, aspect: f64) -> NSRect {
    let (w, h) = (within.size.width, within.size.height);
    if !(aspect.is_finite() && aspect > 0.0 && w > 0.0 && h > 0.0) {
        return within;
    }
    let (fw, fh) = if w / h > aspect {
        (h * aspect, h)
    } else {
        (w, w / aspect)
    };
    NSRect::new(
        NSPoint::new(
            (within.origin.x + (w - fw) / 2.0).round(),
            (within.origin.y + (h - fh) / 2.0).round(),
        ),
        NSSize::new(fw.round(), fh.round()),
    )
}

/// The map from percent of `rect` to percent of `frame`, both in top-left-origin
/// coordinates (AppKit rects count from the bottom left; the gun's pointer, like the
/// cursor, counts from the top).
fn map_between(frame: NSRect, rect: NSRect) -> AimMap {
    AimMap {
        scale: [
            rect.size.width / frame.size.width,
            rect.size.height / frame.size.height,
        ],
        offset: [
            (rect.origin.x - frame.origin.x) / frame.size.width * 100.0,
            ((frame.origin.y + frame.size.height) - (rect.origin.y + rect.size.height))
                / frame.size.height
                * 100.0,
        ],
    }
}

/// Where the overlay window for `aspect` sits on the main screen, as the map from border
/// percent to the screen percent the gun's absolute pointer spans: apply it to an aim
/// before sending the position, and the cursor lands where the gun points even though the
/// border covers only part of the screen. Must be called on the main thread.
pub fn aim_map(aspect: f64) -> Result<AimMap> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| anyhow!("the overlay placement must be read on the main thread"))?;
    let screen = crate::screens::selected(mtm)?;
    Ok(map_between(
        screen.frame(),
        area(&screen, aspect),
    ))
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGShieldingWindowLevel() -> i32;
}

/// Open the overlay window, letterboxed to `aspect` within the main screen's visible
/// frame. Must be called on the main thread.
pub fn open(_title: &str, aspect: f64) -> Result<Box<dyn Backend>> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| anyhow!("the macOS overlay must run on the main thread"))?;
    let app = NSApplication::sharedApplication(mtm);
    // No Dock icon and no menu bar of our own, so the game stays the active app.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();

    let screen = crate::screens::selected(mtm)?;
    let frame = area(&screen, aspect);
    // SAFETY: NSWindow's designated initializer with valid arguments.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            frame,
            NSWindowStyleMask::Borderless,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    // SAFETY: the backend keeps the window alive and orders it out on drop.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(true);
    // Some full-screen games (SDL ones such as Flycast) put their window at the shielding level,
    // over the screen saver's: go one above that, or they hide the border.
    // SAFETY: takes nothing and returns a constant.
    let shield = unsafe { CGShieldingWindowLevel() };
    window.setLevel(isize::try_from(shield).unwrap_or(NSScreenSaverWindowLevel) + 1);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    let view = NSImageView::new(mtm);
    view.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), frame.size));
    view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
    window.setContentView(Some(&view));
    window.orderFrontRegardless();
    Ok(Box::new(MacOverlay {
        app,
        window,
        view,
        size: frame.size,
        stage: None,
    }))
}

/// A black cover over the whole selected display, under the overlay: during calibration it keeps
/// the Dock, the menu bar and bright windows from touching the border in the camera's view, and
/// swallows the shots so they do not click what is underneath. Removed on drop.
pub struct Backdrop(Retained<CoverWindow>);

define_class!(
    /// A borderless window that can still take key events: without one the app never holds the
    /// keyboard, and the gun's side buttons type into whatever does.
    #[unsafe(super(NSWindow, NSResponder, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "CoreTriggerCoverWindow"]
    struct CoverWindow;

    impl CoverWindow {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

/// Put the cover up. Call before [`open`], so the overlay lands above it. Main thread only.
pub fn backdrop() -> Result<Backdrop> {
    let mtm = MainThreadMarker::new()
        .ok_or_else(|| anyhow!("the backdrop must be opened on the main thread"))?;
    // Windows may only be ordered in once the app exists.
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let frame = crate::screens::selected(mtm)?.frame();
    // SAFETY: NSWindow's designated initializer with valid arguments.
    let window: Retained<CoverWindow> = unsafe {
        msg_send![
            CoverWindow::alloc(mtm),
            initWithContentRect: frame,
            styleMask: NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered,
            defer: false,
        ]
    };
    // SAFETY: `Backdrop` keeps the window alive and orders it out on drop.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setBackgroundColor(Some(&NSColor::blackColor()));
    window.setHasShadow(false);
    window.setIgnoresMouseEvents(false);
    // Below the overlay, not level with it: taking the focus raises this window within its
    // level, which put it in front of the gallery and its border.
    window.setLevel(NSScreenSaverWindowLevel - 1);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    // AppKit would put the arrow back on every mouse move.
    window.disableCursorRects();
    window.orderFrontRegardless();
    window.makeKeyWindow();
    Ok(Backdrop(window))
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        self.0.orderOut(None);
    }
}

impl Backend for MacOverlay {
    /// The window in points; the scene is drawn at that size and AppKit scales it to the
    /// display's backing pixels.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn size(&self) -> (u32, u32) {
        (
            self.size.width.round() as u32,
            self.size.height.round() as u32,
        )
    }

    fn present(&mut self, px: &[u32], opaque: Option<&[Rect]>) -> Result<()> {
        let (w, h) = self.size();
        // Only the opaque rectangles exist (as on the shaped X11 and Wayland windows); the rest
        // of the scene, such as the calibration status panel, is not shown. Without them the
        // whole window is opaque.
        let clear = opaque.map_or(Clear::Nothing, Clear::Outside);
        let img = ns_image(px, w as usize, h as usize, self.size, clear)
            .ok_or_else(|| anyhow!("could not build the overlay image"))?;
        self.view.setImage(Some(&img));
        Ok(())
    }

    fn animate(&mut self, scene: &Scene, now: Instant) -> Result<()> {
        let size = self.size;
        self.stage
            .get_or_insert_with(|| Stage::new(&self.view, size, scene))
            .step(scene, now, size);
        Ok(())
    }

    fn pump(&mut self, timeout: Duration) -> Result<Event> {
        let until = NSDate::dateWithTimeIntervalSinceNow(timeout.as_secs_f64());
        let now = NSDate::distantPast();
        // SAFETY: a framework constant.
        let mode = unsafe { NSDefaultRunLoopMode };
        let mut first = true;
        // Wait up to `timeout` for the first event, then drain whatever else is queued.
        while let Some(ev) = self.app.nextEventMatchingMask_untilDate_inMode_dequeue(
            NSEventMask::Any,
            Some(if first { &until } else { &now }),
            mode,
            true,
        ) {
            first = false;
            // The gallery has the keyboard: Escape leaves, anything else is the gun's buttons.
            if self.stage.is_some() && ev.r#type() == NSEventType::KeyDown {
                const ESCAPE: u16 = 53;
                if ev.keyCode() == ESCAPE {
                    return Ok(Event::Closed);
                }
                continue;
            }
            self.app.sendEvent(&ev);
        }
        self.app.updateWindows();
        Ok(Event::Idle)
    }
}

impl Drop for MacOverlay {
    fn drop(&mut self) {
        self.window.orderOut(None);
    }
}

#[cfg(test)]
mod tests {
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    use super::{fitted, inside, map_between};
    use crate::overlay::draw::{self, border_rects, BLACK, WHITE};
    use crate::overlay::Scene;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    /// An ultrawide visible frame is height-limited: a 16:9 window pillarboxed in its
    /// middle; a 5:4 screen is width-limited: letterboxed. A junk aspect changes nothing.
    #[test]
    fn fitted_letterboxes_to_the_aspect() {
        let f = fitted(rect(0.0, 40.0, 3440.0, 1400.0), 2.0);
        assert_eq!(
            (f.origin.x, f.origin.y, f.size.width, f.size.height),
            (320.0, 40.0, 2800.0, 1400.0)
        );
        let f = fitted(rect(0.0, 0.0, 1280.0, 1024.0), 16.0 / 9.0);
        assert_eq!(
            (f.origin.x, f.origin.y, f.size.width, f.size.height),
            (0.0, 152.0, 1280.0, 720.0)
        );
        let within = rect(3.0, 7.0, 100.0, 50.0);
        assert_eq!(fitted(within, 0.0), within);
        assert_eq!(fitted(within, f64::NAN), within);
    }

    /// The map must send the window's corners to its screen position in top-left-origin
    /// percent: AppKit's bottom-left y has to flip.
    #[test]
    fn map_between_flips_y_and_scales() {
        // A 2800x1400 window at (320, 40) on a 3440x1440 screen: 40 points of menu bar
        // left above it (bottom-left y 0..40 is below, 1440-40-1400 = 0 above). Make the
        // gap asymmetric to catch a flip: window at bottom-left y 15, so 25 points above.
        let m = map_between(
            rect(0.0, 0.0, 3440.0, 1440.0),
            rect(320.0, 15.0, 2800.0, 1400.0),
        );
        let close =
            |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
        // Top-left of the border (0%, 0%) sits 320 points in and 25 points down.
        assert!(close(
            m.apply([0.0, 0.0]),
            [320.0 / 3440.0 * 100.0, 25.0 / 1440.0 * 100.0]
        ));
        // Bottom-right (100%, 100%) sits at 3120 points across, 1425 points down.
        assert!(close(
            m.apply([100.0, 100.0]),
            [3120.0 / 3440.0 * 100.0, 1425.0 / 1440.0 * 100.0]
        ));
    }

    /// A border-only scene still paints the calibration status panel; only the border's
    /// rectangles may show, as on the shaped Linux windows.
    #[test]
    fn only_the_border_shows() {
        let (w, h) = (640u32, 360u32);
        let mut px = vec![BLACK; (w * h) as usize];
        draw::render(&mut px, w, h, &Scene::border_only(0.03));
        let keep = inside(w as usize, h as usize, &border_rects(w, h, 0.03, false));
        let hidden = px
            .iter()
            .zip(&keep)
            .filter(|(&p, &k)| !k && p != BLACK)
            .count();
        assert!(
            hidden > 0,
            "the scene draws a status panel besides the border"
        );
        for (&p, &k) in px.iter().zip(&keep) {
            if k {
                assert_eq!(p, WHITE, "a kept pixel that is not border");
            }
        }
    }

    #[test]
    fn rects_are_clipped_to_the_image() {
        let r = [draw::Rect {
            x: -5,
            y: 2,
            w: 20,
            h: 50,
        }];
        let keep = inside(10, 4, &r);
        assert_eq!(keep.iter().filter(|&&k| k).count(), 10 * 2);
        assert!(inside(0, 0, &r).is_empty());
    }
}
