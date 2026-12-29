//! Moving the macOS system cursor from the gun's aim (`[global] cursor = "driver"`).
//!
//! On Windows and Linux the gun presents an *absolute* HID mouse: the driver streams it a
//! position (command 40) and the OS moves the system cursor to match, for free. On 2026-10-15
//! that looked broken on macOS (the cursor pegged in a corner), so this module moves the cursor
//! itself: it posts Core Graphics mouse events at the point the tracker already computed, plus
//! the mouse buttons the gun maps by default — the trigger as a left click, front-left as a
//! right click, front-right as a middle click — each driven by its bit in the serial button
//! stream. A 2026-10-16 bench run then saw the gun's HID pointer move the macOS cursor after all
//! once positions actually reached the gun, so `cursor = "gun"` skips this module entirely.
//!
//! Positions are still streamed to the gun in this mode (firmware 1.9 reports buttons only while
//! position traffic flows), and the HID mouse buttons are masked
//! ([`crate::config::Buttons::mask_synthesised`]) so they do not fire a second, mispositioned
//! click. Everything else (recoil, keys mapped through the gun's HID keyboard) is unchanged.
//!
//! Posting events that reach another app (the browser running the game) needs the app to be
//! granted Accessibility in System Settings > Privacy & Security. Without it the cursor still
//! *moves* (the warp below does not need the grant) but clicks may be dropped, so we check once
//! and say so.

#![cfg(target_os = "macos")]
#![allow(unsafe_code)]

use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_foundation_sys::base::CFTypeRef;
use core_foundation_sys::dictionary::CFDictionaryRef;
use core_foundation_sys::string::CFStringRef;
use core_graphics::display::CGDisplay;
use core_graphics::event::{CGEvent, CGEventTapLocation, CGEventType, CGMouseButton};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::{CGPoint, CGRect};
use tracing::{debug, info, warn};

// AX trust lives in the ApplicationServices umbrella framework. The *WithOptions form, given
// { kAXTrustedCheckOptionPrompt: true }, reports whether this process may post events into other
// apps and, when it may not, shows the system prompt and adds the app to the Accessibility list
// so the user can grant it. It returns a Core Foundation `Boolean` (an unsigned char).
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(options: CFDictionaryRef) -> u8;
    static kAXTrustedCheckOptionPrompt: CFStringRef;
    // The permission actually consulted when a process posts events (TCC "PostEvent"). It is
    // granted together with Accessibility on older macOS, but newer releases surface it
    // separately, so check and request it in its own right.
    fn CGPreflightPostEventAccess() -> u8;
    fn CGRequestPostEventAccess() -> u8;
}

// Cursor hiding. CGDisplayHideCursor only takes effect while the calling app is frontmost, but
// this is a background (LSUIElement) agent and the game is frontmost — so we first ask the window
// server to let this connection control the cursor in the background (a long-stable private
// CoreGraphics property), then hide the cursor while actively aiming so the OS arrow does not sit
// over the game.
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayHideCursor(display: u32) -> i32;
    fn CGDisplayShowCursor(display: u32) -> i32;
    fn _CGSDefaultConnection() -> i32;
    fn CGSSetConnectionProperty(cid: i32, target: i32, key: CFStringRef, value: CFTypeRef) -> i32;
}

/// Ask the window server to let this background process control the cursor, so hiding it works
/// while the game (not us) is the active app. Best-effort: on failure the cursor just stays shown.
fn enable_background_cursor_control() {
    let key = CFString::new("SetsCursorInBackground");
    // SAFETY: private but long-stable CoreGraphics calls; the result is advisory and ignored.
    unsafe {
        let cid = _CGSDefaultConnection();
        CGSSetConnectionProperty(
            cid,
            cid,
            key.as_concrete_TypeRef(),
            CFBoolean::true_value().as_CFTypeRef(),
        );
    }
}

/// Whether this process may post events into other apps. When it may not, this also shows the
/// system Accessibility prompt and lists CoreTrigger there, so one launch is enough to let the user
/// grant it — the app otherwise never appears in that list and there is nothing to switch on.
fn accessibility_trusted() -> bool {
    // SAFETY: a static CFStringRef from the framework; we wrap it without taking ownership.
    let key = unsafe { CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt) };
    let options =
        CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::true_value().as_CFType())]);
    // SAFETY: a framework call with a valid CF dictionary we own for the duration of the call.
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) != 0 }
}

/// Height of the menu bar on a display without a notch, in points. The synthesised cursor never
/// goes above it (see [`Cursor::move_to`]); this is a constant rather than an AppKit query
/// because the cursor is driven from the tracker thread, and AppKit wants the main thread.
const MENU_BAR_POINTS: f64 = 25.0;

/// How far the cursor stays above the bottom edge while aiming on screen, in points. The bottom
/// pixel reveals the Dock over a fullscreen game, where a shot would launch whatever it hits.
const DOCK_EDGE_POINTS: f64 = 4.0;

/// Whether `p` is on the display covering `bounds` (far edges excluded, as they belong to the
/// neighbouring display).
fn on_display(p: CGPoint, bounds: CGRect) -> bool {
    p.x >= bounds.origin.x
        && p.x < bounds.origin.x + bounds.size.width
        && p.y >= bounds.origin.y
        && p.y < bounds.origin.y + bounds.size.height
}

/// Keeps the gun's own HID pointer on the selected display (`cursor = "gun"`).
///
/// macOS maps an absolute HID pointer onto whichever display the cursor is on at that moment,
/// not onto the main display or the whole desktop (measured 2026-12-27 with two displays: 25%
/// landed a quarter of the way across the external one until the cursor was moved to the
/// built-in one, then a quarter of the way across that). So before a fresh aim goes to the gun,
/// a cursor that is on another display is brought to the selected one, where the border is. Needs no
/// permission, and does nothing while the cursor is already there.
pub struct HidHome {
    source: CGEventSource,
}

impl HidHome {
    pub fn new() -> Result<Self> {
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|()| anyhow!("could not create a Core Graphics event source"))?;
        Ok(Self { source })
    }

    /// Bring the cursor to `x`/`y` percent of the selected display if it is on another one.
    pub fn ensure(&self, x_percent: f64, y_percent: f64) {
        let Ok(event) = CGEvent::new(self.source.clone()) else {
            return;
        };
        let bounds = crate::screens::bounds();
        if on_display(event.location(), bounds) {
            return;
        }
        let at = |percent: f64, origin: f64, size: f64| {
            origin + (percent / 100.0 * size).clamp(0.0, size - 1.0)
        };
        let point = CGPoint::new(
            at(x_percent, bounds.origin.x, bounds.size.width),
            at(y_percent, bounds.origin.y, bounds.size.height),
        );
        debug!(x = point.x, y = point.y, "cursor was on another display; brought it to the border's");
        let _ = CGDisplay::warp_mouse_cursor_position(point);
    }
}

/// How long after the last aim the pointer stays hidden over a game: long enough to point away
/// and reload, short enough that putting the gun down gives the trackpad its arrow back.
const POINTER_LINGER: Duration = Duration::from_secs(3);

/// How often to look again at whether a full-screen game is in front.
const GAME_CHECK: Duration = Duration::from_millis(500);

/// Hides the system pointer over a full-screen game while the gun is in use (`cursor = "gun"`).
///
/// Games draw their own crosshair and hide the arrow themselves, but the arrow comes back when
/// the player switches to another app and returns (seen with Flycast on 2026-12-27). On the
/// desktop and over windowed apps the arrow is the only sight there is, so it stays.
pub struct GamePointer {
    last_aim: Option<Instant>,
    checked: Option<Instant>,
    game: bool,
    hidden: bool,
}

impl GamePointer {
    pub fn new() -> Self {
        enable_background_cursor_control();
        Self {
            last_aim: None,
            checked: None,
            game: false,
            hidden: false,
        }
    }

    /// Call every frame, with whether the gun is aimed at the border.
    pub fn update(&mut self, aimed: bool) {
        let now = Instant::now();
        if aimed {
            self.last_aim = Some(now);
        }
        let in_use = self
            .last_aim
            .is_some_and(|t| now.duration_since(t) < POINTER_LINGER);
        if in_use
            && self
                .checked
                .is_none_or(|t| now.duration_since(t) >= GAME_CHECK)
        {
            self.checked = Some(now);
            self.game = full_screen_game(crate::screens::bounds());
        }
        self.set_hidden(in_use && self.game);
    }

    fn set_hidden(&mut self, hide: bool) {
        if self.hidden == hide {
            return;
        }
        self.hidden = hide;
        debug!(hide, "pointer over a full-screen game");
        // SAFETY: system framework calls for the main display, balanced by `hidden`.
        unsafe {
            if hide {
                CGDisplayHideCursor(CGMainDisplayID());
            } else {
                CGDisplayShowCursor(CGMainDisplayID());
            }
        }
    }
}

impl Default for GamePointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GamePointer {
    fn drop(&mut self) {
        self.set_hidden(false);
    }
}

/// Whether `window` fills `display`. A full-screen window may start below a notch.
fn fills(window: CGRect, display: CGRect) -> bool {
    const NOTCH: f64 = 40.0;
    const SLACK: f64 = 1.0;
    let (w, d) = (window, display);
    w.origin.x <= d.origin.x + SLACK
        && w.origin.x + w.size.width >= d.origin.x + d.size.width - SLACK
        && w.origin.y <= d.origin.y + NOTCH
        && w.origin.y + w.size.height >= d.origin.y + d.size.height - SLACK
}

/// Whether the front window on the display covering `display` fills it. Our own border, invisible
/// windows, and the system's bars and menus (the levels between a normal window and the screen
/// saver) do not count.
fn full_screen_game(display: CGRect) -> bool {
    use core_graphics::window::{
        copy_window_info, kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer,
        kCGWindowListExcludeDesktopElements, kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
    };
    const SCREEN_SAVER_LEVEL: i64 = 1000;
    let Some(windows) = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    ) else {
        return false;
    };
    let me = i64::from(std::process::id());
    for item in &windows {
        // SAFETY: the window list is an array of dictionaries with string keys, and `windows`
        // keeps each one alive while it is read.
        let info: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule((*item).cast()) };
        // SAFETY: framework constants.
        let (owner, layer, alpha, bounds) = unsafe {
            (
                info.find(kCGWindowOwnerPID),
                info.find(kCGWindowLayer),
                info.find(kCGWindowAlpha),
                info.find(kCGWindowBounds),
            )
        };
        let int = |v: Option<&CFType>| v?.downcast::<CFNumber>()?.to_i64();
        let (owner, layer) = (int(owner.as_deref()), int(layer.as_deref()));
        let clear = alpha
            .and_then(|a| a.downcast::<CFNumber>()?.to_f64())
            .is_some_and(|a| a <= 0.0);
        if owner == Some(me) || clear || !layer.is_some_and(|l| l == 0 || l >= SCREEN_SAVER_LEVEL) {
            continue;
        }
        let Some(window) = bounds
            .and_then(|b| b.downcast::<CFDictionary>())
            .and_then(|b| CGRect::from_dict_representation(&b))
        else {
            continue;
        };
        // The pointer itself is listed as a tiny window at the very top.
        if window.size.width < 64.0 || !window.is_intersects(&display) {
            continue;
        }
        return fills(window, display);
    }
    false
}

/// Moves the macOS system cursor and drives its left button, in the screen's global
/// coordinate space (points, top-left origin — the space Core Graphics mouse events use and
/// the space [`crate::runtime::AimMap`] already produces percentages of).
pub struct Cursor {
    source: CGEventSource,
    /// The selected display's top-left corner in the global space, and its size, in points.
    origin: CGPoint,
    width: f64,
    height: f64,
    /// The last point the cursor was moved to, so a click lands where the gun points.
    last: CGPoint,
    /// Whether each synthesised button is currently held. A held button turns moves into drags,
    /// which is what a game expects while firing; Drop releases any still down at session end.
    left_down: bool,
    right_down: bool,
    middle_down: bool,
    /// Whether the system cursor is currently hidden (while actively aiming), so hide/show stay
    /// balanced — CGDisplayHideCursor/ShowCursor are reference counted.
    hidden: bool,
}

/// A mouse button the macOS driver synthesises from a serial button bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SynthButton {
    Left,
    Right,
    Middle,
}

impl Cursor {
    /// Build a cursor driver bound to the main display. Logs once if the process is not
    /// trusted for Accessibility, since synthesised clicks need that grant to reach the game.
    pub fn new() -> Result<Self> {
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|()| anyhow!("could not create a Core Graphics event source"))?;
        let bounds = crate::screens::bounds();
        enable_background_cursor_control();
        let ax = accessibility_trusted();
        // SAFETY: parameterless framework calls. Preflight reports the post-event permission;
        // when missing, the request shows the system prompt for it (and registers the app in
        // the right Settings pane), which on recent macOS is distinct from the AX check above.
        let post = unsafe { CGPreflightPostEventAccess() != 0 }
            || unsafe { CGRequestPostEventAccess() != 0 };
        if ax && post {
            info!("event posting granted (accessibility + post-event); driving the macOS cursor from the gun");
        } else {
            warn!(
                accessibility = ax,
                post_event = post,
                "synthesised clicks may not reach the game until both grants are on — enable \
                 CoreTrigger under System Settings > Privacy & Security (macOS 27 lists it under \
                 'Device Control and Data Access'); the cursor itself moves without them"
            );
        }
        Ok(Self {
            source,
            origin: bounds.origin,
            width: bounds.size.width,
            height: bounds.size.height,
            last: CGPoint::new(
                bounds.origin.x + bounds.size.width / 2.0,
                bounds.origin.y + bounds.size.height / 2.0,
            ),
            left_down: false,
            right_down: false,
            middle_down: false,
            hidden: false,
        })
    }

    /// Place the cursor at `x`/`y` percent of the screen (0..100, the output of
    /// [`crate::runtime::AimMap::apply`]). Moves while the trigger is held are posted as drags.
    pub fn move_to(&mut self, x_percent: f64, y_percent: f64) -> Result<()> {
        // Aimed above or below the screen: off-screen, which is a side edge (below). Otherwise the
        // top strip is kept clear — a cursor pinned to y=0 reveals the menu bar over a fullscreen
        // game, and a trigger pull there opens a menu whose tracking loop then holds the pointer
        // until a real mouse click dismisses it — and the bottom pixel likewise (the Dock).
        let point = if !(0.0..=100.0).contains(&y_percent) {
            self.offscreen_point(x_percent < 50.0)
        } else {
            CGPoint::new(
                self.origin.x + (x_percent / 100.0 * self.width).clamp(0.0, self.width - 1.0),
                self.origin.y
                    + (y_percent / 100.0 * self.height)
                        .clamp(MENU_BAR_POINTS, self.height - DOCK_EDGE_POINTS),
            )
        };
        self.place(point)
    }

    /// Where an off-screen shot goes: the outermost column on the given side, halfway down. The
    /// games read a position on the screen's very edge as off-screen (that is how a reload shot
    /// works), and the side edges are the only ones with no menu bar or Dock to click into.
    fn offscreen_point(&self, left: bool) -> CGPoint {
        let x = if left { 0.0 } else { self.width - 1.0 };
        CGPoint::new(self.origin.x + x, self.origin.y + self.height / 2.0)
    }

    /// Put the cursor off-screen on the side it was last nearer to, so a trigger pull with the gun
    /// pointed away from the screen is an off-screen shot rather than one at the last aim. Called
    /// once the border has been out of view for a moment; the cursor is shown again (released)
    /// right after, so the trackpad is not pinned.
    pub fn park_offscreen(&mut self) -> Result<()> {
        let point = self.offscreen_point(self.last.x < self.origin.x + self.width / 2.0);
        self.place(point)
    }

    fn place(&mut self, point: CGPoint) -> Result<()> {
        self.last = point;
        // Warp first so the visible cursor tracks even without the Accessibility grant, then
        // post the move so a trusted app receives it as a real event.
        let _ = CGDisplay::warp_mouse_cursor_position(point);
        // A move while a button is held must be posted as that button's drag, or the game sees
        // the cursor jump without the button coming along.
        let (kind, button) = if self.left_down {
            (CGEventType::LeftMouseDragged, CGMouseButton::Left)
        } else if self.right_down {
            (CGEventType::RightMouseDragged, CGMouseButton::Right)
        } else if self.middle_down {
            (CGEventType::OtherMouseDragged, CGMouseButton::Center)
        } else {
            (CGEventType::MouseMoved, CGMouseButton::Left)
        };
        self.post(kind, point, button)?;
        // Actively aiming now: hide the OS arrow so it does not sit over the game.
        self.hide_cursor();
        Ok(())
    }

    /// Stop driving the cursor and show it again, so the user's trackpad has a visible pointer
    /// when the gun is not aimed at the screen. Called when the border leaves view.
    pub fn release(&mut self) {
        self.show_cursor();
    }

    fn hide_cursor(&mut self) {
        if self.hidden {
            return;
        }
        self.hidden = true;
        // SAFETY: a system framework call for the main display.
        unsafe {
            CGDisplayHideCursor(CGMainDisplayID());
        }
    }

    fn show_cursor(&mut self) {
        if !self.hidden {
            return;
        }
        self.hidden = false;
        // SAFETY: a system framework call for the main display.
        unsafe {
            CGDisplayShowCursor(CGMainDisplayID());
        }
    }

    /// Press or release one synthesised mouse button at the current point. A no-op if the button
    /// is already in that state, so repeated button reports are cheap.
    pub fn set_button(&mut self, button: SynthButton, down: bool) -> Result<()> {
        match button {
            SynthButton::Left if self.left_down == down => return Ok(()),
            SynthButton::Right if self.right_down == down => return Ok(()),
            SynthButton::Middle if self.middle_down == down => return Ok(()),
            SynthButton::Left => self.left_down = down,
            SynthButton::Right => self.right_down = down,
            SynthButton::Middle => self.middle_down = down,
        }
        let (kind, cg) = match (button, down) {
            (SynthButton::Left, true) => (CGEventType::LeftMouseDown, CGMouseButton::Left),
            (SynthButton::Left, false) => (CGEventType::LeftMouseUp, CGMouseButton::Left),
            (SynthButton::Right, true) => (CGEventType::RightMouseDown, CGMouseButton::Right),
            (SynthButton::Right, false) => (CGEventType::RightMouseUp, CGMouseButton::Right),
            (SynthButton::Middle, true) => (CGEventType::OtherMouseDown, CGMouseButton::Center),
            (SynthButton::Middle, false) => (CGEventType::OtherMouseUp, CGMouseButton::Center),
        };
        debug!(?button, down, x = self.last.x, y = self.last.y, "synthesised button");
        self.post(kind, self.last, cg)
    }

    fn post(&self, kind: CGEventType, point: CGPoint, button: CGMouseButton) -> Result<()> {
        let event = CGEvent::new_mouse_event(self.source.clone(), kind, point, button)
            .map_err(|()| anyhow!("could not build a Core Graphics mouse event"))?;
        // Session tap, not HID: the session level is where synthetic input is sanctioned to
        // enter, and newer macOS has been seen to drop granted events posted at the HID tap.
        event.post(CGEventTapLocation::Session);
        Ok(())
    }
}

impl Drop for Cursor {
    fn drop(&mut self) {
        // Never leave the cursor invisible after the session ends.
        self.show_cursor();
        // Never leave the game thinking a button is held because the session ended mid-shot.
        if self.left_down {
            let _ = self.post(CGEventType::LeftMouseUp, self.last, CGMouseButton::Left);
        }
        if self.right_down {
            let _ = self.post(CGEventType::RightMouseUp, self.last, CGMouseButton::Right);
        }
        if self.middle_down {
            let _ = self.post(CGEventType::OtherMouseUp, self.last, CGMouseButton::Center);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_graphics::geometry::CGSize;

    #[test]
    fn a_point_belongs_to_one_of_two_adjacent_displays() {
        let builtin = CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(1470.0, 956.0));
        let external = CGRect::new(&CGPoint::new(1470.0, 0.0), &CGSize::new(2560.0, 1440.0));
        for (x, y, on_builtin, on_external) in [
            (367.5, 239.0, true, false),
            (2110.0, 360.0, false, true),
            (1469.9, 955.9, true, false),
            (1470.0, 0.0, false, true),
            (700.0, 1000.0, false, false),
        ] {
            let p = CGPoint::new(x, y);
            assert_eq!(on_display(p, builtin), on_builtin, "{x},{y}");
            assert_eq!(on_display(p, external), on_external, "{x},{y}");
        }
    }

    #[test]
    fn full_screen_windows_fill_the_display() {
        let rect = |x, y, w, h| CGRect::new(&CGPoint::new(x, y), &CGSize::new(w, h));
        let builtin = rect(0.0, 0.0, 1470.0, 956.0);
        let external = rect(1470.0, -484.0, 2560.0, 1440.0);
        // Flycast full screen: below the notch.
        assert!(fills(rect(0.0, 33.0, 1470.0, 923.0), builtin));
        assert!(fills(external, external));
        // A window zoomed to just above the Dock, and one on the other display.
        assert!(!fills(rect(0.0, 33.0, 1470.0, 849.0), builtin));
        assert!(!fills(builtin, external));
    }
}
