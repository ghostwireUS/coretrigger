# User guide

Not installed yet? Start with [Installing](install.md).

## Starting and stopping

Open **CoreTrigger** from Applications. The border appears, and the settings window opens. It has no Dock
icon of its own while you play: look for the **crosshair in the menu bar**. Open the app again, or choose
**Settings…** from the crosshair, to get the window back. Closing the window does not stop the gun.

| Shortcut | Does |
|---|---|
| **⌃⌥B** | Show or hide the border |
| **⌃⌥C** | Show or hide a ring where the gun is aiming |
| **⌃⌥P** | Show or hide what the gun's camera sees |
| **⌃⌥⌘Q** | Quit |

(⌃ is Control, ⌥ is Option, ⌘ is Command.) They work inside full-screen games too.

## Home

Shows whether the gun is connected and how much of the time it sees the border. While you aim at the
screen, that should be close to 100%. **Stop** takes the border away and frees the pointer; **Start** brings
them back.

If your gun has a recoil unit, switch on **My gun has recoil** to get a Recoil page.

## Display

![The Display page](images/display.png)

**Play on:** click a screen. The border, targets and pointer move there.

**Border:**

- **Thin line** covers the least of the game. The camera has to see the whole screen.
- **Patterned** is wider, but works when the camera sees only part of it. Use it close to a big screen.

**Thickness:** thinner hides less, thicker is easier for the gun to see. 1% is a good start. On a laptop
from across a room, try 1.5 or 2%.

## Aim

**What the gun sees** is the live camera picture. The green line should sit on the border, and the red
cross is where the gun points. The text beside it says whether you are too close or too far.

**Camera is fitted:** guns differ in which way up the camera is. **Automatic** goes by the camera's model. If
the picture is upside down, choose the other way, then calibrate.

**Calibration** teaches it the small angle between your gun's camera and its barrel.

![Calibration: aim at the dot in the crystal and shoot](images/calibration.png)

1. Sit or stand where you play.
2. Click **Start Calibration**.
3. Aim through the sights at the middle of the target and shoot. Three shots each, nine targets.
4. It shows your average miss before, and what to expect now.

![A crystal shatters when you hit it, and the next one appears](images/gallery.png)

About 1% of the screen is good. If the shots do not agree with each other, nothing is changed: try again,
holding steady. Calibrate again if you change screens or sit much nearer or further away.

**Steadiness** hides hand shake, but follows fast moves a little later. **Predict fast moves** sends the aim
slightly ahead while the gun moves, to make up for the camera's delay. If the aim overshoots, switch it
off.

## Buttons

![The Buttons page](images/buttons.png)

Press a button on the gun and its row lights up. Click its action to change it.

| Gun | At first |
|---|---|
| Trigger | Left click |
| Pump, front left | Right click |
| Front right | Middle click |
| Rear left | `1` (Start, in most emulators) |
| Rear right | `5` (Coin, in most emulators) |
| D-pad | Arrow keys |

You can also give buttons a second action for when the gun points **off the screen**, or have shooting off
the screen reload, as some arcade games do. The gun stays live while this window is open.

## Games

Each game can have its own setup, on top of your usual one.

1. Click **Add Game…** and choose a disc file (`.cue`, `.chd`, `.gdi`…) or a Mac app.
2. Click its row to make it the setup in use. What you now change on Display, Aim and Buttons is kept for
   that game only.
3. Click **Play** to open the game with its setup.

For **DuckStation** (PlayStation) and **Flycast** (Dreamcast), Play also plugs in the light gun the game
takes. Quit the emulator first, as it can only do that while it is closed. The emulator's own settings are
backed up once, beside the original. To change which PlayStation gun it uses, click **…** on the game's row.

Setting up by hand, other emulators, and which gun each game takes: [Games and
emulators](macos-emulators.md).

## Playing well

- **Let the camera see the whole screen**, with some room around it. Aiming at a corner moves the far side
  towards the edge of its view.
- **Turn the screen's brightness up.** The camera sees the border by its light.
- **Avoid lights behind you.** Reflections are handled, but one that is as bright as the border can still
  hide it.
- **Play full screen**, in the game's own shape. Black bars at the sides are fine.
- **Use 60 Hz or more on a TV.** A 4K TV on a cheap adapter may only run at 30 Hz, which makes games slow.
  Choose 1080p at 60 Hz in System Settings > Displays instead.

## Privacy

CoreTrigger does not connect to the internet. The camera's pictures are used and dropped, with one
exception: the pictures from **calibration shots** are kept in `~/.cache/coretrigger/aim`, to help find
problems. They show your screen and what is around it, so look through them before sending any to anyone.
You can delete them at any time.
