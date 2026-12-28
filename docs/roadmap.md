# Roadmap: a friendly Mac app for the Sinden Lightgun

Where things stand today: [STATUS.md](STATUS.md).

Goal: plug in the gun, open the app, play. Works with native Mac games, emulators and anything
else that aims with the mouse. Installed from a DMG. No Terminal, no text files.

## 1. Aim you can trust (now)
- [x] Recognise the SindenCamA camera (16d0:1095)
- [x] Keep aim on the border's display when two are attached
- [x] Choose the display: menu bar > Play On, or Control-Option-D
- [x] Calibration covers the screen, hides the moving marker, ignores stray shots, and refuses
      to save when the shots disagree
- [ ] Confirm on the real gun: camera orientation fix, then a calibration on each display
- [ ] Detect which way up the camera is, instead of the `flip` setting
- [ ] Measure the lens for this camera (`lens_k1` was fitted on a different one)
- [ ] Follow a display being unplugged or rearranged while running

## 2. The settings app
A normal Mac window as well as the menu bar item (menu bar > Settings…, or open the app again).
- [x] Home: gun connected, tracking quality, Start/Stop
- [x] Display: pick a screen from a picture of the arrangement; border style and thickness
- [x] Aim: live camera view, distance check, calibration with a before/after score
- [x] Buttons: press a button on the gun, choose what it does
- [x] Recoil: on/off, strength (pulling the trigger is the test shot)
- [x] Confirm on the real gun that each button lights its own row
- [x] Recoil page only for guns that have it (Home > My gun has recoil)
- [ ] Confirm that recoil kicks: needs a gun with a recoil unit
- [x] Games: a setup per game over the usual one, and a Play button that opens the game with it
- [x] Games: Play plugs the right PS1 gun (GunCon or Justifier) into DuckStation
- [ ] First run: walks through the camera permission, display choice and calibration

Built as a SwiftUI app (`tools/macos/settings`) inside `Sindenrs.app`, on top of the Rust
engine, which keeps doing the camera, tracking and gun work. They talk over a private socket
(`src/ui.rs`). The config file stays underneath as the single source of truth.

## 3. Games and emulators
- [x] Flycast (Dreamcast): House of the Dead 2 played on the real gun
- [x] PS1 with the Justifier: Area 51 on DuckStation played on the real gun
- [ ] PS1 with the GunCon: Point Blank or Time Crisis
- [ ] PS2: ARMSX2 or PCSX2, GunCon 2 (upstream has it working)
- One-click setup per emulator: back up its settings, then write the right ones
- Native Mac games that aim with the mouse
- Two guns: macOS merges mice into one cursor, so this needs per-emulator work. Later.

## 4. Easy install
- App icon, version number, signed and notarised DMG (needs a paid Apple Developer account)
- Automatic updates; start at login as an option
- A stable signature also stops macOS asking for the camera again after each update

## 5. Before charging for it
- The engine is a fork of MIT-licensed work: selling is allowed, the licence notice must ship
- "Sinden" is a registered trademark: use our own name, and describe it as working with the gun
- Worth talking to Sinden Technology, and to the upstream authors, before launch
