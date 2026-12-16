# Set up the camera and the microphone

You select the camera and the microphone, see the target in the camera preview, and set the sound level that marks a shot.

## Before you start

- The camera is mounted on the gun and connected with USB. See [Camera](../hardware/camera.md).
- The target is on the wall at your training distance, with good light. See [Lighting](../hardware/lighting.md).
- OOSST is open in the browser.

## Steps: camera

1. Click **Settings** in the top bar, then click the group **Camera** in the list at the left.
2. In **Camera device**, select your camera. If it is not in the list, click **Rescan devices**.
3. In **Capture mode**, select the mode with the highest frame rate (for example 640 × 480 at 100 fps). The station applies the mode at once.
4. Click **Start preview**. The preview shows the camera image.
   - On a slow computer or a slow network, set a lower **Maximum preview fps (this browser)** or **Maximum preview width in px (this browser)** below the preview. These limits apply to this browser only. They do not change the camera mode or the tracking.
5. Aim at the target. Turn the focus ring of the lens until the edge of the black area is sharp.
6. Click the group **Detection** in the list at the left. The preview continues.
7. Click **Find target**. The preview marks the dark circle. The line under the preview shows the diameter of the circle and the confidence.
8. In **ISSF target**, select your target, then click **Lock scale**. The line shows the scale in px/mm.

The **Camera** group does not have **Find target**, **Lock scale** or the zero. They are in the groups **Detection** and **Calibration**. The settings apply at once, when you leave a field or select a value. See [Change a setting](../use/settings.md#change-a-setting).

## Steps: microphone

1. In Settings, click the group **Sound**.
2. In **Input device**, select the microphone. The camera microphone has the mark "camera microphone".
3. Select the **Fire mode**: **dry** for dry fire, **air** for an air gun, or **cartridge** for a gun with cartridges.
4. Click **Start capture**. The level meter moves when there is sound.
5. Dry fire a shot. The sound must go above the threshold line, and the noise between shots must stay below it.
6. If the shot does not reach the line, lower **Threshold (dBFS)**. If noise goes above the line, raise the threshold.

## Check

- The preview shows a sharp black circle, and **Find target** in the **Detection** group has a high confidence.
- Each dry-fire click shows one sound candidate, and the noise shows none.
- The **Devices** section at the bottom of the **Camera** group shows a card for the camera and for the microphone. Each card says **Connected**.

![The Devices section in Settings](../images/setup-devices.png)

## Next

- [Calibrate](calibration.md) the camera to the target.
