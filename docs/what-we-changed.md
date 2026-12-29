# What CoreTrigger changes

CoreTrigger did not start from nothing. It continues two open-source projects, and most of what makes a
Sinden Lightgun work here at all was done by their authors. This page says what was theirs, what we
changed, and why.

## Where it came from

| | Project | By | What it brought |
|---|---|---|---|
| 1 | [sindenrs](https://github.com/schlarpc/sindenrs) | Chaz Schlarp | The driver itself, written from scratch for Linux: talking to the gun, reading its camera, the patterned border and the maths that turns it into an aim, calibration, button and recoil settings, firmware tools |
| 2 | [sindenrs-macos](https://github.com/TheTomBritton/sindenrs-macos) | Started by [TheBrinkOfTomorrow](https://github.com/TheBrinkOfTomorrow/sindenrs-macos), continued by Tom Britton | The port to Apple silicon Macs: finding the gun and its camera, the border above other apps, moving the pointer, the menu bar item and shortcuts, and keeping older firmware from freezing |
| 3 | **CoreTrigger** | ghostwireUS | What is on this page |

We started from commit `933d687` of Tom Britton's version. The full history of all three is in this
repository, with each author's name on their own work.

## At a glance

| | sindenrs-macos, where we started | CoreTrigger |
|---|---|---|
| **Installing** | Build it yourself | Download, drag to Applications |
| **Settings** | A text file and Terminal commands | A settings window; the text file still works |
| **Border** | Patterned, 3% of the screen | A plain thin line, 1%; patterned is still there |
| **Calibration** | Nine targets, one shot each | Nine targets in a shooting gallery, three shots each; strays are left out |
| **Where calibration is kept** | In the gun | On your Mac |
| **Several displays** | The main one only | Choose one, in the window or the menu bar |
| **Delay** | Not compared | About 4 ms less than our own first version |
| **Setups for each game** | No | Yes, with a Play button |
| **Permissions** | Camera, and Accessibility by default | Camera only |

## The changes, one by one

### Installing it

- **A DMG** with the finished app. No Terminal or compiler.
- **It works when first opened.** Without a settings file, the original started with choices suited to its
  authors' guns. CoreTrigger writes a first settings file that needs only the camera permission.
- **Your settings from sindenrs-macos are taken over** the first time. The old file is left alone.

### A settings window

- **Home, Games, Display, Aim, Buttons**, and **Recoil** for guns that have it, with the gun's live camera
  picture on the Aim page.
- **Press a button on the gun and its row lights up**, so you can see which is which.
- **Changes apply at once**, and your notes in the settings file are kept.

### A thinner border

- **A plain line, down to 0.5% of the screen**, in place of the wide patterned frame, so less of the game is
  covered.
- **It measures only the outer edge**, so a bright scene right up against the border cannot move the aim.
- **One side may fade out of sight**; its place is worked out from the other three.

The trade: the camera has to see the whole screen. The patterned border does not need that, so it stays,
for playing close to a big screen.

### Tracking that copes with a glossy laptop

This is for the thin border. The first version of it was ours too, and failed in daylight; this is what
we changed after that.

| | Our first version | Now |
|---|---|---|
| Border lost, in 167 pictures from one day's calibrations | 25 | 1, not aimed at the screen |
| Calibration on a MacBook with a window reflected in it | Stopped at 6 of 9 targets | 9 of 9 |

It looks for thin straight lines rather than one bright shape, and goes by what most of each side agrees
on. The whole story is in [macbook-tracking.md](macbook-tracking.md).

### About 4 ms less delay

Every picture from the gun's camera has to be turned into an aim before the pointer can move. That now
takes **about a third of the time**, which takes **about 4 ms** off the delay of every aim, 60 times a second.

| Measured live on a MacBook Air (M2) | Before | Now |
|---|---|---|
| Working out the aim from a picture | 5.4–6.9 ms | **1.6–3.0 ms** |
| Age of the picture when it reaches us (the camera and macOS) | 28 ms | 28 ms |
| **Together, about** | **34 ms** | **30 ms** |
| Processor use of the settings window while open | 21% of a core | 1–6% of a core |

- **Why it was slow:** macOS runs an app that is not in front at low speed, and during a game CoreTrigger
  is never in front. Searching every whole picture took too long there.
- **What we did:** it follows the border from where it just was, and searches the whole picture only when it
  has to, or twice a second to be safe.
- **It is as accurate as before:** in 1,676 tries it never lost the border, and was never more than 0.4 of a
  camera pixel from what a full search finds.

"Before" is our own first version of the thin border's tracking, not sindenrs-macos: we have not timed the
two side by side. The table leaves out the delay of the gun, the game and the screen, which we have not
measured.

### Calibration you want to do

![The shooting gallery](images/gallery.png)

- **3D crystals that shatter**, with sounds, in place of a grid of crosses.
- **Three shots at each of nine targets.** Shots that do not fit the rest are left out, and it does not save
  a result the shots disagree on.
- **It shows your average miss** before, and what to expect after.
- **Stopping early changes nothing.**

### Games and emulators

- **A setup for each game**: its own border, steadiness and buttons, on top of your usual ones.
- **Play** opens the game with its setup. For PlayStation it plugs a GunCon or a Justifier into
  DuckStation, whichever the game takes; for Dreamcast it plugs the light gun into Flycast. The emulator's
  own settings are backed up first.
- **Lists of light gun games** and the gun each takes, for [PlayStation and Dreamcast](macos-emulators.md).

### Aim and pointer

- **Predict fast moves** sends the aim slightly ahead while the gun moves, to make up for the camera's
  delay. It has passed our automatic tests, but we have not measured in a game whether it helps.
- **The pointer stays on the display you play on**, and the Mac's arrow is hidden over full-screen games.

### More guns

- **The SindenCamA camera** (USB `16d0:1095`), found in our Black gun, is recognised.
- **Which way up the camera is** goes by its model, and can be changed on the Aim page. Ours is the right way
  up; the originals expected upside down.
- **The order of the gun's button signals is corrected.** The pump is the second signal, not the last. On a Mac
  this had left the front-left button doing nothing when the driver moved the pointer.

### Behind the scenes

- Automatic checks on GitHub now run on a Mac: code checks, tests, and building the DMG.
- The app comes with the licences of everything inside it.
- New guides: [installing](install.md), [using it](user-guide.md), [troubleshooting](troubleshooting.md) and
  [building](building.md).

## What we did not change

- **How the driver talks to the gun**, apart from the button order above, and the firmware tools.
- **The patterned border and its tracking**, beyond ignoring more lamps and paper on the desk.
- **The camera's own delay**, about 28 ms. It is now the largest delay we can measure.

## What we left behind

- **Linux is not tested here.** The code is still in place, but the automatic checks no longer build it. On
  Linux, use [sindenrs](https://github.com/schlarpc/sindenrs).
- **The name.** It was Sindenrs until 29 December 2026.

## Licence

All of it is under the [MIT licence](../LICENSE), as the original is. Our changes are free for the authors
of both projects, and anyone else, to take back.
