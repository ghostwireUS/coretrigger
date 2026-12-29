# Where the project stands

The one page to read first. Update it whenever something lands or is confirmed on the real gun.
Plans live in [roadmap.md](roadmap.md), emulator setup in [macos-emulators.md](macos-emulators.md),
and the technical logs in [macos-notes.md](macos-notes.md) and [notes.md](notes.md).

Last updated: 2026-12-29

## Goal

Plug in a Sinden Lightgun, open an app, play: native Mac games, emulators and anything else aimed
with the mouse. No Terminal, no text files. Installed from a DMG.

## Where the code came from

1. `sindenrs` by Chaz Schlarp: the original Linux driver, in Rust. MIT licence.
2. `sindenrs-macos`, started by TheBrinkOfTomorrow and continued by Tom Britton: the port to Apple silicon Macs (camera, border, pointer, menu
   bar item).
3. This copy, branch `mac-prototype`, starting from Tom's `933d687`. Called Sindenrs until
   2026-12-29, now CoreTrigger. What it changes is in [what-we-changed.md](what-we-changed.md).

## How it works

The gun is a camera, a controller, and a USB mouse and keyboard in one. About 60 times a second the
driver finds the border it drew on the screen in the camera picture, works out the point aimed at,
and sends it to the gun, which moves the Mac's pointer there. The trigger is a click; the other
buttons are clicks or keys. Games just see a mouse.

The settings window is a separate small app inside `CoreTrigger.app`. It asks the running driver for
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
| 2026-12-29 | Tracking that copes with reflections, and is three times as quick |
| 2026-12-29 | Tested so far with PlayStation, Dreamcast and PlayStation 2 games |
| 2026-12-29 | Renamed CoreTrigger; a DMG; first settings made for a new user; camera direction by its board, or chosen on the Aim page |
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
4. App signed and notarised by Apple

## Tracking rework, 2026-12-28

A calibration on the MacBook stopped at 6 of 9 targets. From the usual seat the screen fills a
third of the camera's view, so the 1% border is about 1.5 pixels wide; its left side came out as pure
black and the tracker needed all four.

| Change | Result |
|--------|--------|
| A plain border is found from three sides and where they stop | Lost in 4 of the 127 pictures from the two failed runs, was 49. Hiding a visible side moves the aim about 0.1%, 2.3% at worst |
| Border 2.5% thick while calibrating; games keep their own | Two runs since: 9 of 9 targets both times, border found in 93% and 89% of pictures (was 34%) |
| `display.aim_lead`: aim sent one picture ahead while moving; "Predict fast moves" on the Aim page | Unit tested; **not yet** judged in a game |
| Settings window asks less often, and once a second in the background | 21% of a core, now 1-6% |
| Hand gesture effects turned off in the app's Info.plist | macOS reports gestures off, but its detection code still runs and the delay did not change |

What is left:

- Misses are 0.9-1.2% of the screen and do not repeat from run to run, so they are the hand.
- Picture age is still 28 ms and processing 3-4 ms; `state` now reports both. The camera's
  timestamp may include exposure and readout, so measure the real delay: flash the border and time
  how long until the camera sees it.
- Every 60 fps mode of the camera allows macOS's effects. Reading it through CoreMediaIO instead of
  AVFoundation may avoid them; that is the next thing to try for both delay and processor use
  (the driver still takes 35-55% of a core, much of it theirs).
- Camera contrast is 50 and crushes faint lines to black. Try 20-32 and longer exposures with
  someone holding the gun at the screen.
- DuckStation's frame timing and run-ahead settings have not been tried.

## Tracking on the MacBook in daylight, 2026-12-29

The full story is in [macbook-tracking.md](macbook-tracking.md).

A calibration failed at 6 of 9 again, for a new reason: a window reflected in the glossy screen, and
a white monitor beside it. The frame was followed as one bright shape, so it grew whatever touched it.

| Change | Result on the pictures saved that day (three runs, 167 pictures) |
|--------|--------|
| The frame is looked for as thin bright lines first (`src/vision/ridge.rs`) | Lost in 1, was 25; that one is not aimed at the screen |
| Edges go by what most samples agree on, and skip anything much fainter than the frame | Corners were up to 17 pixels off with reflections; now on the frame in every overlay looked at |
| Thin-line frames may be 64 pixels a side, was 120 | A laptop from further back is found |
| `state` reports `write_ms`, the time spent sending the aim to the gun | 0.03 ms, so not worth chasing |

Older plain-border runs lose nothing they had and keep the same corners. Average miss against the
targets did not change (about 1%): that is the hand.

With the gun, same day: 9 of 9 targets in 27 shots with none lost, border in 91% of pictures, mean miss
0.79% (that morning: 1.26%, then a failure). In 5 minutes of Time Crisis the border was found in 99.9%
of pictures while aiming; the far left edge, where the window reflects, was hardly visited.

### Processing time

Tracking took 6 ms a picture live and 1.4 ms on saved ones. Timed inside the running driver, all of it was
the search for the frame, in processor time: macOS puts an app that is not in front on the efficiency
cores or on slow performance ones. During calibration, in front, the same work took 2 ms. A
real-time thread policy did not change it; the cursor and serial calls are 0.1 ms together.

So there is less work: `plain::Tracker` measures the frame from where it was, and searches the whole
picture only when that fails or a side moves unlike the others, and every 30th picture.

- Live, on the desktop with the gun aimed: 1.6-3.0 ms a picture, was 5.4-6.9.
- On saved pictures moved by up to 10 pixels (1,676 tries): never lost, at most 0.4 pixels from a full search.
- **Not yet** measured in a game. Picture age is unchanged at 28 ms and is now nearly all of the delay we can see.
