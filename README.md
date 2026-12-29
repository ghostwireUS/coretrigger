<p align="center"><img src="docs/images/icon.png" width="128" alt=""></p>
<h1 align="center">CoreTrigger</h1>
<p align="center"><b>Use your Sinden Lightgun on an Apple silicon Mac.</b><br>
Emulators, and Mac games you aim with the mouse. No Terminal, no text files.</p>

<p align="center">
<a href="https://github.com/ghostwireUS/coretrigger/releases/download/v0.2.0-beta.1/CoreTrigger-0.2.0-beta.1-apple-silicon.dmg"><img src="docs/images/download.svg" width="340" alt="Download for Mac"></a><br>
<b>The ready-to-use app. Nothing to build.</b><br>
Version 0.2.0 beta 1 · 2.6 MB · M1 or later · macOS 13 or later
</p>

<p align="center">
Open the download, drag <b>CoreTrigger</b> onto <b>Applications</b>, and open it.<br>
macOS blocks it the first time: <a href="docs/install.md#3-open-it-the-first-time">click <b>Open Anyway</b> in System Settings</a>.
</p>

<p align="center">
<a href="docs/install.md">Install guide</a> ·
<a href="docs/user-guide.md">User guide</a> ·
<a href="docs/troubleshooting.md">Troubleshooting</a> ·
<a href="docs/what-we-changed.md">What we changed</a> ·
<a href="https://github.com/ghostwireUS/coretrigger/releases">All versions</a>
</p>

> **This is a beta.** It has been tested with **PlayStation, Dreamcast and PlayStation 2** games, on the one
> Mac and gun it was made with. Please [report what happens on yours](https://github.com/ghostwireUS/coretrigger/issues), good or bad.

![The shooting gallery: a crystal shatters as the gun moves to the next one](docs/images/gallery.png)

<p align="center"><b>Calibrating is a shooting gallery.</b> Hit nine crystals and your aim is set.</p>

| Line up a shot | Choose your screen |
|---|---|
| ![Aiming at a crystal during calibration](docs/images/calibration.png) | ![The Display page of the settings](docs/images/display.png) |

## What it does

The Sinden Lightgun has a camera in its barrel. CoreTrigger draws a thin white border on your screen,
finds it in the camera's picture 60 times a second, and works out where you are aiming. The gun then
moves the Mac's pointer there, and the trigger is a mouse click. Games just see a mouse.

- **A settings window** for the screen, calibration, buttons and recoil
- **A border as thin as 0.5% of the screen**, which copes with reflections on a glossy MacBook
- **Calibration as a shooting gallery**: nine targets, three shots each, with a score before and after
- **A setup for each game**, with a Play button that opens the emulator with the right light gun plugged in
- **More than one display**: choose which one to play on
- **Private**: nothing leaves your Mac

## What you need

- A Mac with Apple silicon (M1 or later) and macOS 13 or later
- A Sinden Lightgun, plugged straight into the Mac or a good hub
- Something to play. **Games, consoles' BIOS files and emulators are not included.**

## Quick start

1. [Download the app](https://github.com/ghostwireUS/coretrigger/releases/download/v0.2.0-beta.1/CoreTrigger-0.2.0-beta.1-apple-silicon.dmg), open it, and drag
   **CoreTrigger** onto **Applications**.
2. Open it. macOS blocks it the first time; go to **System Settings > Privacy & Security** and click
   **Open Anyway**. ([Why?](docs/install.md#why-macos-blocks-it))
3. Plug in the gun, and click **Allow** when macOS asks for the camera.
4. In the window: **Display**, choose your screen. **Aim > Start Calibration**, and shoot the targets.
5. Open a game and play. **⌃⌥⌘Q** quits CoreTrigger.

The [install guide](docs/install.md) has every step in detail.

## What has been tried

| | State |
|---|---|
| MacBook Air (M2), Black gun, firmware 1.9, no recoil unit | What this is developed on |
| **PlayStation** (DuckStation) | Tested: Time Crisis and Area 51 work well |
| **Dreamcast** (Flycast) | Tested: The House of the Dead 2 works |
| **PlayStation 2** | Tested. [Set it up by hand](docs/macos-emulators.md); Play does not do it for you yet |
| Blue guns, firmware 1.9 and 2.1 | Used by the author of the Mac port; not with this version |
| Red and Player 2 guns | Not tried |
| Recoil | In the app, but never felt: our gun has none |
| Two guns at once | Both are tracked, but macOS merges them into one pointer |
| Intel Macs | Not supported |

In use, the average miss on a MacBook is about 1% of the screen, most of it the hand. How the
tracking works and what it measures is in [macbook-tracking.md](docs/macbook-tracking.md).

## Documentation

| | |
|---|---|
| [What we changed](docs/what-we-changed.md) | Every change from the projects this is built on, and why |
| [Install](docs/install.md) | Step by step, updating, and removing it |
| [User guide](docs/user-guide.md) | Every page of the settings, shortcuts, playing well |
| [Games and emulators](docs/macos-emulators.md) | DuckStation, Flycast and ARMSX2, and which gun each game takes |
| [Troubleshooting](docs/troubleshooting.md) | When the aim, the camera or a button does not do what it should |
| [Building](docs/building.md) | Compile it, make the DMG, help out |
| [Command line and Linux](docs/linux.md) | Commands, the settings file, firmware |
| [Status](docs/STATUS.md) · [Roadmap](docs/roadmap.md) · [Changes](CHANGELOG.md) | What is checked, what is next, what is new |

## What we changed, and thanks

CoreTrigger stands on two open-source projects:

- [sindenrs](https://github.com/schlarpc/sindenrs) by **Chaz Schlarp**: the original driver, written from
  scratch for Linux
- [sindenrs-macos](https://github.com/TheTomBritton/sindenrs-macos) started by
  [**TheBrinkOfTomorrow**](https://github.com/TheBrinkOfTomorrow/sindenrs-macos) and continued by
  **Tom Britton**: the port to Apple silicon Macs

What we added:

- **An installer**, and settings that work the first time you open it
- **A settings window** in place of a text file and Terminal commands
- **A thin plain border**, with tracking built to cope with reflections
- **About 4 ms less delay** than our first version: each picture is processed in about a third of the time
- **Calibration as a shooting gallery**
- **Setups for each game**, with Play for DuckStation and Flycast
- **A choice of display**, and support for the SindenCamA camera

**[Everything we changed, and why](docs/what-we-changed.md)**

## Licence

[MIT](LICENSE). The app also contains other open-source packages; their licences are inside it, in
`CoreTrigger.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`.

CoreTrigger is unofficial. It is not made, endorsed or supported by Sinden Technology or Apple. Sinden
Lightgun is a trademark of its owner, named here to say what this works with. Please do not ask them for
help with this app.

---

**Made by GhostWire.** Retro gaming guides, gear and free browser games at [ghostwire.us](https://ghostwire.us/).
The site earns a commission on some links.
