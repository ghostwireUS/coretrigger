# Installing CoreTrigger

About five minutes. You need an Apple silicon Mac (Apple menu > About This Mac says **M1** or later) with
macOS 13 or later, and your Sinden Lightgun.

## 1. Download it

**[Download CoreTrigger for Mac](https://github.com/ghostwireUS/coretrigger/releases/download/v0.2.0-beta.1/CoreTrigger-0.2.0-beta.1-apple-silicon.dmg)** (2.6 MB). It is the finished app; there is nothing to build.

Every version is on the
[Releases page](https://github.com/ghostwireUS/coretrigger/releases), under **Assets**. Only download it from
this project.

<details><summary>Check the download (optional)</summary>

The `.sha256` file beside it holds its fingerprint. With both in Downloads:

```bash
cd ~/Downloads && shasum -a 256 -c CoreTrigger-*.dmg.sha256
```

It should say `OK`.
</details>

## 2. Put it in Applications

Open the `.dmg` and drag **CoreTrigger** onto the **Applications** folder. Then eject the disk image.

## 3. Open it the first time

1. Open **CoreTrigger** from Applications. macOS says it could not verify it. Click **Done** (not Move
   to Bin).
2. Open **System Settings > Privacy & Security** and scroll down to **Security**.
3. Next to the message about CoreTrigger, click **Open Anyway**, and confirm with your password or
   Touch ID.

You do this once for each version you install.

### Why macOS blocks it

Apple only waves an app through if its maker pays for a developer account and has Apple scan each
version. This beta has not been through that. The source is all here if you would rather
[build it yourself](building.md).

## 4. Allow the camera

Plug in the gun. When macOS asks whether CoreTrigger may use the camera, click **Allow**. It uses the
camera in the gun, not the one in your Mac.

If you clicked Don't Allow: **System Settings > Privacy & Security > Camera**, switch CoreTrigger on, and
open it again.

It needs no other permission: not Accessibility, Input Monitoring or Screen Recording.

## 5. Set it up

A thin white border appears around the screen, and the settings window opens.

1. **Home** should say **Ready to play**.
2. **Display**: click the screen you will play on.
3. **Aim**: sit where you will play and point at the screen. The picture should be the right way up, with a
   green line on the border. If it is upside down, change **Camera is fitted**.
4. Click **Start Calibration** and shoot the middle of each target, three times. Escape stops.
5. **Buttons**: press each button on the gun; its row lights up. Change what it does if you like.

You can close the window now. CoreTrigger stays in the menu bar as a crosshair. Next: the
[user guide](user-guide.md) and [setting up your emulator](macos-emulators.md).

## Updating

Quit CoreTrigger (**⌃⌥⌘Q**), then do steps 1 to 4 again and choose **Replace**. macOS asks for the camera
again. Your settings and calibration are kept.

## Removing it

Quit it and drag CoreTrigger from Applications to the Bin. To remove everything it saved as well, use
Finder's **Go > Go to Folder…** and put these in the Bin:

| Where | What |
|---|---|
| `~/.config/coretrigger` | Settings and calibration |
| `~/.cache/coretrigger` | Pictures from calibrations |
| `~/Library/Logs/CoreTrigger.log` | The log |

If you used **Play**, your emulator's settings from before are kept beside them, ending in
`.before-coretrigger`.
