# Where the project stands

The one page to read first. Update it whenever something lands or is confirmed on the real gun.
Plans live in [roadmap.md](roadmap.md), emulator setup in [macos-emulators.md](macos-emulators.md),
and the technical logs in [macos-notes.md](macos-notes.md) and [notes.md](notes.md).

Last updated: 2026-12-28

## Goal

Plug in a Sinden Lightgun, open an app, play: native Mac games, emulators and anything else aimed
with the mouse. No Terminal, no text files. Installed from a DMG, perhaps sold later.

## Where the code came from

1. `sindenrs` by Chaz Schlarp: the original Linux driver, in Rust. MIT licence.
2. `sindenrs-macos` by Tom Britton: the port to Apple silicon Macs (camera, border, pointer, menu
   bar item).
3. This copy, branch `mac-prototype`, starting from Tom's `933d687`. Local only, never pushed.

## How it works

The gun is a camera, a controller, and a USB mouse and keyboard in one. About 60 times a second the
driver finds the border it drew on the screen in the camera picture, works out the point aimed at,
and sends it to the gun, which moves the Mac's pointer there. The trigger is a click; the other
buttons are clicks or keys. Games just see a mouse.

The settings window is a separate small app inside `Sindenrs.app`. It asks the running driver for
everything over a private socket; only the driver writes the settings file.

## The setup it is tested on

- MacBook Air (M2), built-in display plus an S2719DGF 1440p monitor
- Black Sinden gun, firmware 1.9, SindenCamA camera mounted the right way up (`flip = "none"`),
  no recoil unit
- Pointer moved by the gun (`cursor = "gun"`), thin border at 1%

## What we have added

| Date | Change |
|---|---|
| 2026-12-27 | Recognise the SindenCamA camera |
| 2026-12-27 | Choose the display to play on; keep the aim on it |
| 2026-12-27 | Thin plain border with its own tracker, so bright scenes cannot be mistaken for it |
| 2026-12-27 | Calibration gallery: 3D diamonds, sounds, several shots per target, strays left out |
| 2026-12-27 | Hide the Mac arrow over full-screen games |
| 2026-12-27 | Settings window: Home, Display, Aim, Buttons, Recoil |
| 2026-12-28 | Correct the order of the gun's button signals (the pump is second) |
| 2026-12-28 | Recoil page only when "My gun has recoil" is on |
| 2026-12-28 | Games: display, border, steadiness and buttons kept per game, and Play (`[games]` in the settings file) |
| 2026-12-28 | Play sets DuckStation to the gun each PS1 game takes, and plugs the light gun into Flycast |

## What has been checked, and how

| What | State |
|---|---|
| Flycast (Dreamcast), House of the Dead 2, built-in display | Played with the gun; aim "feeling better" |
| Calibration | 27 of 27 shots, average miss 1.4% of the screen (before the window existed) |
| All ten buttons | Each pressed on the gun; signal, name and action all match |
| Switching displays from the window | Border and driver moved both ways; not played there |
| A full calibration started from the window | **Not yet**: stopped after 5 of 9 targets in testing |
| Thin border in a game on the external monitor | **Not yet** |
| DuckStation (PS1), Area 51, Justifier | Played with the gun: "worked surprisingly well". Corners, reload and the hidden arrow not reported on one by one |
| Games page: switching, a button changed for one game, undoing it | Done in the window; not played with |
| Play | With the emulator already open: switches and brings it forward. From closed: Time Crisis opened full screen on the built-in display with the GunCon set. **Not yet**: Flycast from closed, and Add Game… |
| DuckStation (PS1), Time Crisis, GunCon | Starts; **not yet** reported on with the gun |
| Full calibration from the app, on a 4K Hisense TV (30 Hz link) | Done 2026-12-28: 27 shots, 9 targets, average miss 0.95% before, 0.92% expected after; saved 1.22, -0.51 (was 1.38, -0.50 on the MacBook) |
| Play with the TV chosen | Time Crisis opened full screen on the TV; **not yet** reported on with the gun |
| Time Crisis speed on the TV | Slow motion at 4K 30 Hz (all the 2-lane USB-C AV adapter offers); 100%, 59.8 frames a second at 1080p 60 Hz |
| Calibration again on the TV at 1080p | Done 2026-12-28: average miss 1.19% before, 1.18% expected after; saved 1.07, -0.38 (was 1.22, -0.51). The change is smaller than the spread between shots |
| Recoil | **Cannot be checked** on this gun |
| Driver-moved pointer (`cursor = "driver"`) after the button fix | **Not yet**: automatic tests only |

## Known limits

- The thin border needs all four sides in the camera's view. Up close to a big screen, use the
  patterned one.
- macOS asks for the camera again after each rebuild, until the app has a permanent signature.
- Flycast sometimes stops at start with a memory error of its own; opening it again works.
- One key per action in Flycast: a second mapping for the same action replaces the first.

## Next

1. PS1: a GunCon game such as Point Blank (setup in [macos-emulators.md](macos-emulators.md))
2. A full calibration from the window, then the external monitor
3. First-time setup guide: camera permission, display, calibration
4. Signed app and DMG

## Next session: tracking delay and performance

Asked for on 2026-12-28; measured, nothing changed yet.

Measured on a 30-second recording from the owner's gun (1,800 pictures):

- A picture is 28 ms old when the driver gets it (95th percentile 36 ms); none were skipped.
- Processing is 3.5 ms live, but finding the border alone takes 0.74 ms. The rest is not explained
  yet; sending the position to the gun is one suspect.
- While playing, the driver used about 42% of one core and the settings window 21%. The window
  asks for the driver's state 10 times a second on every page.
- Not measured: the gun, the emulator and the TV.

Ideas, best first:

1. Predict the aim one picture ahead, from the speed `HoverSmoother` already keeps. Simulated on
   the recording against the aim 33 ms later, the error while moving fell from 2.34% to 1.93% of
   the screen; two pictures ahead gave 1.89%. Jitter when still rose from 0.12% to 0.16% per
   picture, so hold it back at low speed. Make it a setting that can be turned off to compare.
2. Make the settings window ask less often when it is hidden or the page does not need it.
3. Find out what else uses the driver's processor time.
4. Time the position writes, and shorten the 3.5 ms if they are the cause.
5. Try DuckStation's frame timing and run-ahead settings, and the TV's Game Mode.
6. Last, because it is hard and may not work: read the camera without macOS's camera system, which
   may add 10-15 ms.

1 and 2 can be built without the gun; the rest need it plugged in. Then compare the same
measurements before and after, and the feel in Time Crisis.
