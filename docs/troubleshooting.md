# Troubleshooting

## "CoreTrigger" cannot be opened, or Apple could not verify it

Expected the first time. Go to **System Settings > Privacy & Security**, scroll down, and click **Open
Anyway**. The message is only there after you have tried to open the app. See [Installing](install.md#3-open-it-the-first-time).

## No picture from the gun

1. **System Settings > Privacy & Security > Camera**: CoreTrigger should be on. If it is on already, switch
   it off and on again. This often helps after an update.
2. Unplug the gun, wait a few seconds, and plug it in again, straight into the Mac if you can.
3. Quit other apps that might be using the gun's camera.

## Waiting for the gun

Unplug it and plug it into another port. Try another cable or hub: the gun has a camera inside and needs
a proper data connection. If it stopped answering while in use, replugging it is the cure.

## It never sees the border

Open **Aim** and look at the picture.

| In the picture | Do this |
|---|---|
| The screen does not fit | Step back, or use the **Patterned** border |
| The border is faint or broken | Turn up the screen's brightness, or make the border thicker |
| A window or lamp shines on the border | Move it, turn the screen a little, or draw the curtain |
| It is all black | Point at the screen; check nothing covers the lens |
| No border on the screen itself | Press **⌃⌥B**; check the right screen is chosen on **Display** |

## The aim is off

- **By about the same everywhere:** calibrate again from where you play.
- **Up is down, or left is right:** on **Aim**, change **Camera is fitted**, then calibrate.
- **Fine in the middle, wrong at the edges:** step back until the whole border stays in view when you aim
  at the corners.
- **Right on the desktop, wrong in the game:** the game or emulator may have a calibration of its own.
  Look in its options. Also check the picture is not stretched.
- **It jumps:** look for reflections across the border on **Aim**.

## Calibration stops or saves nothing

It only saves if all nine targets were reached and the shots agree. Rest your elbows, shoot slowly, and
keep the whole border in the camera's view. Press Escape to give up; nothing is changed.

## The trigger or buttons do nothing in a game

- Click on the game once so that it is in front.
- On **Buttons**, press the button and see that its row lights up.
- The emulator must be set to a light gun, not a controller: [Games and emulators](macos-emulators.md).
- PlayStation games take either a **GunCon** or a **Justifier**. Try the other: **Games**, then **…** on the row.

## The game is slow

Probably not the gun. If you play on a TV, check that it runs at 60 Hz: **System Settings > Displays**.

## The pointer will not leave the screen I play on

That is on purpose while the gun is aimed. Point the gun away, or press **⌃⌥⌘Q**.

## Start again from nothing

Quit CoreTrigger. In Finder, choose **Go > Go to Folder…**, enter `~/.config/coretrigger`, and move
`config.toml` to the Bin. Open CoreTrigger again. This also forgets your calibration.

## Report a problem

[Open an issue](https://github.com/ghostwireUS/coretrigger/issues/new/choose) with your Mac and macOS version,
your gun's colour, what you did and what happened. The log helps: `~/Library/Logs/CoreTrigger.log`. It
contains your gun's id number and may contain the names of folders, so read it first. Issues are public.
