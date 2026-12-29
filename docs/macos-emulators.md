# Sinden Lightgun with emulators on macOS

How to play light-gun games on macOS with coretrigger. Each section is an emulator that has been
set up and checked with the gun: ARMSX2 (PS2) and Flycast (Dreamcast). More will follow
(Mednafen, RPCS3).

## How it fits together

`CoreTrigger.app` (`coretrigger run`) draws the white border around the screen, tracks it through the
gun's camera, and tells the gun where it is aiming. The gun reports that as an **absolute USB
mouse**, and its controls as mouse buttons and keys. So an emulator only needs a light gun
that follows the mouse pointer. With the default button map the gun sends:

| Sinden control | Arrives as |
|----------------|------------|
| trigger | left mouse button |
| pump | right mouse button |
| front left | right mouse button |
| front right | middle mouse button |
| rear left | key `1` |
| rear right | key `5` |
| d-pad | arrow keys |

A click lands where the gun is aiming, not where the pointer was.

## Starting and stopping coretrigger

- **Start:** open `CoreTrigger.app` (Applications, Spotlight or Launchpad). It has no Dock icon;
  the border and a crosshair in the menu bar show it is running. The first start asks for
  camera access.
- **⌃⌥B** shows or hides the border, from anywhere, including a full-screen game. With the
  border hidden the menu bar is visible, and so is the crosshair item.
- **⌃⌥C** shows or hides a **reticle** (a dark red ring) where each gun is aiming, and **⌃⌥P**
  the **camera view**: per gun, the camera feed and what the detector made of it, in the
  bottom-left corner. Both are off at start and also in the crosshair menu. They are drawn
  dim on purpose, so the camera does not mistake them for the border.
- **⌃⌥⌘Q** quits, from anywhere. So does *Quit CoreTrigger* in the crosshair menu, or
  `tools/macos/stop.sh`.
- Log: `~/Library/Logs/CoreTrigger.log`. Install or update the app with `tools/macos/install.sh`,
  or copy `target/macos/CoreTrigger.app` (from `tools/macos/bundle.sh`) into Applications.

Calibrate once from where you play (Settings > Aim), and again if you change screens.

## ARMSX2 (PS2): GunCon 2

Checked with **Virtua Cop Elite Edition**, full screen, 4:3 picture centred on a 16:9 display:
shooting is accurate and the border stays on top of the full-screen game.

ARMSX2 is the Apple-silicon fork of PCSX2, so the same settings apply to PCSX2 2.x.

1. Start coretrigger first, so the gun's controls work while you bind them.
2. **Settings → Controllers**, then **USB Port 1**, and set the device to **GunCon 2**.
3. Bind (click a binding, then press the control on the gun while aiming at the ARMSX2 window,
   or press the same mouse button or key yourself):

   | GunCon 2 | Binding | Sinden control |
   |----------|---------|----------------|
   | Trigger | Pointer-0 Left Button | trigger |
   | Shoot Offscreen | Pointer-0 Right Button | pump (or front left) |
   | Calibration Shot | Keyboard 5 | rear right |
   | A | Pointer-0 Right Button | pump (or front left) |
   | B | Pointer-0 Middle Button | front right |
   | Start | Keyboard 1 | rear left |
   | D-Pad Up / Down / Left / Right | Keyboard Up / Down / Left / Right | d-pad |

   Leave **Relative Aiming**, **C** and **Select** unbound: the GunCon 2 follows the mouse
   pointer by itself.
4. Save it as an input profile (**New Profile**, e.g. `Sinden-P1`) and **Apply Profile** to use
   it, or pick it per game. It is stored in
   `~/Library/Application Support/ARMSX2/inputprofiles/Sinden-P1.ini`:

   ```ini
   [USB1]
   Type = guncon2
   guncon2_Trigger = Pointer-0/LeftButton
   guncon2_Up = Keyboard/Up
   guncon2_Left = Keyboard/Left
   guncon2_Right = Keyboard/Right
   guncon2_Down = Keyboard/Down
   guncon2_A = Pointer-0/RightButton
   guncon2_B = Pointer-0/MiddleButton
   guncon2_ShootOffscreen = Pointer-0/RightButton
   guncon2_Start = Keyboard/1
   guncon2_Recalibrate = Keyboard/5
   ```
5. Play full screen (View → Fullscreen, ⌃⌘F). Keep the 4:3 aspect ratio: the GunCon 2 maps
   the pointer into the game picture, so the full-screen border works for 4:3 games too.

While binding, keep the gun aimed at the ARMSX2 window: a press elsewhere clicks there and
takes the focus away from the binding prompt.

## Flycast (Dreamcast): light gun

Checked with **Confidential Mission** on Flycast 2.7: aiming and shooting work, and the pump
reloads.

1. Start coretrigger first, so the gun's controls work while you set things up.
2. **Settings → Controls → Dreamcast Devices → Port A: Light Gun** (not *Sega Controller*).
   The VMU slots next to it can stay. This is the step that matters: with a controller in
   Port A the game shows a pad and Flycast grabs the mouse to steer it (the title bar says
   *mouse capture*).
3. **Physical Devices:** keep **Default Mouse** and **Keyboard** on **A** (the gun's aim and
   clicks, and its keys). Move any gamepad (e.g. a DualSense) to **B** or **None** while you
   play with the gun.
4. **Default Mouse → Map**, pressing each control on the gun while aiming at the window:

   | Dreamcast gun | Sinden control | Saved in `mappings/SDL_Default Mouse.cfg` |
   |---------------|----------------|-------------------------------------------|
   | A (shoot) | trigger | `2:btn_a` |
   | Reload | pump | `1:reload` |
   | B | front right | `3:btn_b` |

   Flycast numbers mouse buttons its own way (2 = left, 1 = right, 3 = middle), so the file
   looks swapped but is right.
5. **Keyboard → Map:** Start → rear left (key `1`); the d-pad is the arrow keys by default.
6. **Click Done, then restart the game**: the Dreamcast only detects a light gun at boot.
7. Leave Flycast's crosshair off (colour 0) and use CoreTrigger' **⌃⌥C** reticle if you want one.

Play on the Games page plugs the light gun into Port A by itself, if Flycast is closed.

### Dreamcast light gun games

| Game | Notes |
|------|-------|
| Confidential Mission | Checked in Flycast by the upstream author, who does not say which version |
| The House of the Dead 2 | US version played in Flycast |
| Virtua Cop 2 | On its own in Japan; in North America on Sega Smash Pack Volume 1, where sources disagree on whether the gun works |
| Death Crimson 2, Death Crimson OX | Not tried |

On a real console the US versions of the first two refuse Sega's own gun;
the US House of the Dead 2 takes Flycast's.

In `~/Library/Application Support/Flycast/emu.cfg` the result is `device1 = 7` (light gun) in
`[input]`.

## DuckStation (PS1): GunCon and Justifier

Played with **Area 51** (Justifier) and **Time Crisis** (GunCon): both work well.

macOS blocks the first start, because DuckStation is not signed through Apple: System Settings >
Privacy & Security > Open Anyway.

Why DuckStation: official builds for Apple silicon (macOS 13.3 or later), and its GunCon follows
the mouse pointer, as in ARMSX2. ares has no PS1 light gun. OpenEmu's PS1 core knows the GunCon but
offers no way to set up its buttons.

Needed, and not included with the emulator:
- a PS1 BIOS image, copied from your own console, in
  `~/Library/Application Support/DuckStation/bios`
- a game that supports the GunCon (Point Blank and Time Crisis do), copied from your own disc.
  Games made for Konami's Justifier need that controller type instead: **Area 51** is one, and
  does not know the GunCon. DuckStation's game list (`gamedb.yaml`) says which a game takes.

1. Start coretrigger first.
2. **Settings → Controllers → Port 1**, type **GunCon**, then bind:

   | GunCon | Binding | Sinden control |
   |--------|---------|----------------|
   | Pointer/Aiming | Pointer-0 | aim |
   | Trigger | Pointer-0 Left Button | trigger |
   | Shoot Offscreen | Pointer-0 Right Button | pump |
   | A | Keyboard 1 | rear left |
   | B | Keyboard 5 | rear right |

   The GunCon has no Start button: games use A and B.

   For a **Justifier** game, type **Justifier** instead, with Start and Back in place of A and B:

   | Justifier | Binding | Sinden control |
   |-----------|---------|----------------|
   | Pointer/Aiming | Pointer-0 | aim |
   | Trigger | Pointer-0 Left Button | trigger |
   | Shoot Offscreen | Pointer-0 Right Button | pump |
   | Start | Keyboard 1 | rear left |
   | Back | Keyboard 5 | rear right |
3. Play full screen, keeping the picture's own 4:3 shape. The border stays around the whole
   display.
4. Calibrate in the game too, if it asks: PS1 gun games often start with that.

### Which gun a PS1 game takes

Play on the Games page sets this by itself, from the game's name; the "…" menu there overrides it.
It writes `[Pad1]` in DuckStation's `settings.ini` while DuckStation is closed, keeps bindings
changed by hand, and leaves the original beside it as `settings.ini.before-coretrigger`. A game
opened from DuckStation itself gets whichever gun was set last.

| Gun | Games |
|-----|-------|
| Justifier only | Area 51, Crypt Killer, Die Hard Trilogy, Lethal Enforcers 1 & 2, Project Horned Owl, Revolution X |
| Either (Play uses the GunCon) | Die Hard Trilogy 2, Elemental Gearbolt, Judge Dredd, Maximum Force |
| GunCon only | Ghoul Panic, Gunfighter, Moorhuhn 2 and X, Point Blank 1-3, Rescue Shot, Resident Evil: Survivor, Time Crisis, Time Crisis: Project Titan |

Checked against DuckStation's database on 2026-12-28, but for
Revolution X: the database says GunCon, but the game came out in 1996, before the GunCon.

**Time Crisis**: hold A or B to step out of cover, let go to hide and reload. Its
setup on the Games page has both front buttons on key `1` (A), so either thumb can hold it.

To check: aim at the centre and all four corners, a shot off the screen (reload), the two buttons, and
whether the Mac arrow stays hidden.
