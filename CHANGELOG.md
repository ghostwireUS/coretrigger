# Changes

## 0.2.0-beta.1

The first public beta of CoreTrigger, for Apple silicon Macs. Since
[sindenrs-macos](https://github.com/TheTomBritton/sindenrs-macos), which it builds on
([in detail](docs/what-we-changed.md)):

- A settings window: Home, Games, Display, Aim, Buttons and Recoil
- A thin plain border, and tracking for it that copes with reflections and a small screen
- About 4 ms less delay than our first thin-border tracking: 1.6-3.0 ms a picture, was 5.4-6.9 ms
- Calibration as a shooting gallery, which leaves out stray shots and does not save a bad result
- Choose which display to play on
- A setup for each game, and Play, which plugs the right light gun into DuckStation or Flycast
- Aim sent slightly ahead while the gun moves, to make up for the camera's delay
- Support for the SindenCamA camera, and a setting for which way up the camera is
- A DMG to install from, and settings that work the first time it is opened

Tested with PlayStation, Dreamcast and PlayStation 2 games.

Known limits: not signed through Apple, so macOS asks you to allow it. Tried on one Mac with one gun.
Recoil has not been felt by us.
