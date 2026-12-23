# A/V tap test

The sound reaches the computer a little earlier or later than the image. The tap test measures this delay, so that OOSST takes the aim at the true shot moment.

## Steps

1. Start the calibration wizard (see [Calibrate the camera to the target](calibration.md)), or select only the step **A/V tap test** in **Steps**.
2. Aim at the target so that it is in view. A camera mode with 100 frames per second or more gives the best result. At 60 frames per second or less, the taps can look inconsistent although you tap correctly.
3. Tap the barrel lightly 6 times, about 1 s apart.
4. The wizard shows each tap with the time between sound and image shake. The result passes with 5 or more taps and a small spread. A sound without an image shake, for example a shot of a neighbour, is not a tap: the list shows why the wizard does not use it.
5. Click **Accept**. If the taps are not consistent, click **Do the step again**.

## Check

The result shows the A/V offset in ms. Settings → **Sound** shows the same value in **A/V offset (ms)** (advanced mode). The offset applies to all targets.

## If a tap is not used

| Text in the list | Do this |
|---|---|
| The target was not in view before it | Hold the aim on the target for a moment before each tap. |
| The camera lost the target or frames at the shake | Tap more lightly. Close other programs that use much CPU time, or select a lower frame rate. |
| No image shake found | Tap a little harder, or nearer to the camera. Hold the aim as in the last second before a shot. |

## When to do the test again

Do the tap test again after you change the camera, the microphone or their USB connection.

With live shots, OOSST also checks the offset itself. The session summary shows a message when the recoil of the last 10 live shots does not start with the shot sound. The message shows the measured time. Do the tap test again then.
