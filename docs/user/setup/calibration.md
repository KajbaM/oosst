# Calibrate the camera to the target

The calibration relates the camera image to the target. It finds which way is up, the scale and the tilt of the camera. It also finds the delay between sound and image, and where your shots land. The calibration wizard measures these values step by step.

## Before you start

- The camera and the microphone are set up. See [Set up the camera and the microphone](camera-and-microphone.md).
- For the step MPI zero, you fire 5 calibration shots at the centre. If you cannot do this now, click **Skip step**, and correct the zero later with **Adjust last shot**.

## Steps

1. Click **Settings**, then click the group **Calibration**.
2. At the top of the page, select your **Target**. Keep **All steps in order** in **Steps**, then click **Start wizard**. The wizard shows the live preview and the first step.
3. **Device and mode check:** point the camera at the target. The wizard measures the frame rate and the flicker of the light. It also gives advice when the exposure is automatic. Click **Accept** when the two measurements pass.
4. **Orientation:** aim at the target and hold still. Move the muzzle to the right and hold it still, then move it up and hold it still. Make each move clearly larger than the wobble of your hold, but keep the black disc in the image. The wizard proposes the rotation and the mirror. Click **Accept**.
5. **Image quality:** aim at the target. The wizard shows four checks: sharpness, contrast, motion blur and frame rate. If a check fails, follow its advice (for example, turn the focus ring until the edge width is as small as possible). Click **Accept**.
6. **Scale lock:** aim at the target and hold the gun still for at least 1 s. The spread must be 2 % or less. Click **Accept**. The first time, you cannot skip this step: without the scale, the station cannot find where a shot lands. After this step, the station is ready to measure shots, and the next steps are optional. You can click **Open the Live view** now and do the other steps later.
7. **Roll:** sweep the muzzle left and right along a horizontal line until the next instruction shows. Then sweep up and down along a vertical line until the result shows. Make each sweep at least as wide as the black disc. You do not have to hold the gun still. The wizard measures the tilt of the camera. Click **Accept**. If you know the tilt, you can type it in **Roll (degrees)** below **Orientation by hand**, also during a session.
8. **A/V tap test:** tap the barrel lightly 6 times, about 1 s apart, with the target in view. The wizard measures the delay between the sound and the image. Click **Accept** when the result passes.
9. **MPI zero:** aim at the centre and fire the calibration shots. The wizard moves the zero so that the mean point of impact is at the centre. Click **Accept**.
10. **Teach your shots** (optional): click **Teach live shot** or **Teach dry shot**, fire at least 5 shots of that kind, then click **Save** and **Accept**. The station then labels each shot live or dry.
11. The summary shows what changed. Click **Open the Live view** to train, or **Close wizard** to stay on this page.

**Accept with the trigger:** for the steps orientation, image quality, scale lock and roll, you do not have to click **Accept**. Make sure that the gun is unloaded, aim at the target, hold still, and dry fire. The station uses the image before the trigger and accepts a good result. If it accepts nothing, the wizard tells you why. This needs a microphone that hears your trigger.

The scale belongs to one image size of the camera. After you select another image size, or correct the size of a custom target, do the step **Scale lock** again. OOSST tells you when this is necessary.

If a step fails, click **Do the step again**. To go to the next step without a result, click **Skip step**. Each accepted step stores a new calibration version, so you can return to an earlier version later.

To see the versions, use **Calibration profile** in the **Calibration** group. It shows the current values (scale, zero, roll, A/V offset) and the version history. Click a version to see what changed against the version before it. To go back to an earlier version, click **Use this version again**. End the session first. A version of another camera needs that camera.

## Check

Shoot a few shots. The shot markers are where the holes are on the paper.

## Small corrections later

- After a shot, **Adjust last shot** on the Live view moves the shot to the real hole. In **Apply to**, you select which shots the new zero moves.
- The nudge pad (key K) moves the zero in small steps.

## Automatic correction in live fire

OOSST can find the holes of live shots in the camera image and correct the zero itself. This function is off by default.

1. Set Settings to the advanced mode.
2. In the **Calibration** group, select **Find the holes and correct the zero**.
3. Fire a shot. Then keep the target in view for about 1 second.

The shot list on the Live view shows **Hole detection**: where the hole of the last shot is, and each change of the zero. After 3 clear holes, the zero moves by half of the median error. The shots that you fired before do not move.

OOSST does not use a hole that is not clear, for example two holes at the same place. The list shows the reason. A dark background behind the target gives holes that the camera cannot see in the black: use a light background.

## Next

- [A training session](../use/sessions.md)
