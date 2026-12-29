# Tracking on a MacBook screen: what went wrong, the fix, and the gain

2026-12-29. MacBook Air (M2) built-in display, Sinden camera at 640x480 and 60 pictures a second, plain
white border.

## In short

| | Before | After |
|---|---|---|
| Border lost, on 167 pictures saved from that day's calibrations | 25 | 1 (not aimed at the screen) |
| Calibration on the MacBook | stopped at 6 of 9 targets | 9 of 9, twice |
| Border found in Time Crisis while aiming | not measured | 99.9% of pictures |
| Time to process a picture, live | 5.4-6.9 ms | 1.6-3.0 ms |
| Age of a picture when it reaches us | 28 ms | 28 ms (not worked on) |

There were two separate problems: reflections broke the tracking, and the tracking was slow.

## Problem 1: reflections

**What happened.** Calibration failed in daylight. A window was reflected in the glossy screen, across
the border and the bezel around it, and a white monitor stood beside the MacBook. The border itself was
bright and complete in the pictures.

**Why.** The tracker looked for one connected bright shape and took its outline as the border. Anything
bright that touched the border became part of that shape. Then the border was either not found, or
found with a corner up to 17 pixels out of place.

**The fix.**

1. *Look for thin lines* (`src/vision/ridge.rs`). A pixel counts only if it is brighter than what is a few
   pixels to both sides of it. The border is thin and passes; reflections and monitors are mostly wide
   and do not. Straight lines are fitted through those pixels, and the best four that meet at their
   ends are the border. The old method is still there for when this finds nothing, such as when one
   side is too faint to see.
2. *Ignore faint edges next to the border* (`measure` in `src/vision/plain.rs`). The border is white, so an
   edge much dimmer than what is beside it is a reflection.
3. *Go by the majority.* Each side is fitted to the line most of its samples agree on, so the part a
   reflection crosses does not pull it.
4. *Allow a smaller screen.* The shortest side may be 64 pixels, was 120, for sitting further back.

## Problem 2: slow processing

**What happened.** The same tracking took about 1.4 ms on saved pictures and about 6 ms in the running driver.

**Why.** We timed each step inside the driver. Nearly all of it was the search for the border, and it was
processor time, not waiting. macOS runs an app that is not in front on the efficiency cores, or on
performance cores at low speed, and during a game the driver is never in front. In calibration, where
it is, the same work took 2 ms.

Things we suspected and ruled out:

| Suspect | Finding |
|---|---|
| Sending the aim to the gun | 0.03 ms |
| Keeping the cursor on the right display | about 0.01 ms |
| Detail in the game's picture | adds about 0.3 ms |
| Other programs competing for the processor | no slower in a test |
| A real-time thread setting | made no difference |

**The fix.** Do less work. `Tracker` in `src/vision/plain.rs` measures the border from where it should be by
now, given how it was moving. It searches the whole picture only when:

- the border is not there,
- a side is too faint to see,
- a corner moves more than 1.2 pixels differently from the rest, a sign that a side has caught on a
  reflection, or
- 30 pictures have passed, as a safety check (twice a second).

**The gain.** About 4 ms less delay for each picture. On saved pictures shifted by up to 10 pixels, 1,676
tries, it never lost the border and was never more than 0.4 pixels from what a full search finds.

## What this does not change

- **Average miss is still about 1% of the screen.** The misses do not repeat in one direction, so they
  look like hand movement, not tracking.
- **The camera's 28 ms** is now most of the delay we can see. The camera also allows macOS's video call
  effects in every 60 fps mode; reading it another way is the next idea, and may not help.

## Not checked yet

- The faster version in a game. The 99.9% above is from before the speed-up.
- The far left edge of the screen in a game, where the window reflects: aimed at for only about 1.5 s.
- "Predict fast moves" on against off.

## Checking it again

- The Settings window's connection reports `proc_ms`, `write_ms` and `age_ms` for each gun with `state`.
- Every calibration shot's picture is kept in `~/.cache/coretrigger/aim/`. `coretrigger debug replay <folder>` runs
  the full search over them; it does not exercise the following step.
- Tests: `daylight_on_the_glass_does_not_move_the_frame`, `a_screen_across_the_room_is_found` and
  `a_frame_on_the_move_is_followed_to_the_same_place_a_search_finds`.
