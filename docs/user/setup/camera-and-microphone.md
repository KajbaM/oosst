# Set up the camera and the microphone

You select the camera and the microphone, see the target in the camera preview, set the sound level that marks a shot, and teach OOSST the sound of your shots.

## Before you start

- The camera is mounted on the gun and connected with USB. See [Camera](../hardware/camera.md).
- The target is on the wall at your training distance, with good light. See [Lighting](../hardware/lighting.md).
- OOSST is open in the browser.

## Steps: camera

1. Click **Settings** in the top bar, then click the group **Camera** in the list at the left.
2. In **Camera device**, select your camera. If it is not in the list, click **Rescan devices**.
3. In **Capture mode**, select the **Pixel format**, the **Resolution** and the highest **Frame rate** (for example 640 × 480 at 100 fps). The station applies the mode at once.
4. Click **Start preview**. The preview shows the camera image. It stays in view while you change a setting: at the right on a wide screen, at the top on a small screen.
   - On a slow computer or a slow network, set a lower **Maximum preview fps (this browser)** or **Maximum preview width in px (this browser)** in the advanced mode. These limits apply to this browser only. They do not change the camera mode or the tracking.
5. Aim at the target. Turn the focus ring of the lens slowly until the bar **Focus** below the preview has its highest value.
   - The white mark on the bar shows the best value. If you turn too far, turn back to this mark. The grey mark shows the value of a sharp image.
   - If you change the distance or the target, click **Reset best**.
   - For a larger image, click the button **Full screen** or **Open in its own window** above the preview.
   - If the computer is far from the gun, open the address of the station with `/preview` at its end on a paired phone. The phone shows the image and the bar **Focus**.
6. Set up the microphone (next section), then [calibrate the camera to the target](calibration.md) with the calibration wizard.

To see if OOSST finds the target, click the group **Calibration**, then **Find target**. The preview marks the dark circle. The line under **Find target** shows the diameter of the circle and the confidence. The settings apply at once, when you leave a field or select a value. See [Change a setting](../use/settings.md#change-a-setting).

## Steps: microphone

1. In Settings, click the group **Sound**.
2. In **Input device**, select the microphone. The camera microphone has the mark "camera microphone".
3. Click **Start capture**. The level meter moves when there is sound.
   The line below shows the microphone that OOSST uses. If you see another microphone there, for example a headset, click **Stop capture**. Then select your microphone in **Input device** and click **Start capture**.
4. Fire a shot. The sound must go above the threshold line, and the noise between shots must stay below it.
5. If the shot does not reach the line, lower **Threshold (dBFS)**. If noise goes above the line, raise the threshold.
6. Keep **Refractory (ms)** at 500 ms. Increase it when one shot gives two sound candidates, for example from an echo. Click **Stop capture** before you change this value, and **Start capture** after it.

**Audio preset** sets the threshold and the checks of a sound together:

- **Standard** is for air guns and for dry fire with a clear click.
- **Ultra sensitive** also finds a quiet click. It accepts only sounds like a taught shot, so teach your shots first.
- **Live cartridge** is for cartridge guns. The threshold is higher, and the target must move after the shot (recoil).

You click **Start capture** only for this test: a camera session opens the microphone itself. If you click **Stop capture**, OOSST does not open it until you click **Start capture** or start OOSST again.

A shot counts only during a running session, while the gun aims at the target. A sound that is much quieter than your earlier shots does not count, for example a shot of a neighbour.

![The Sound group in the simple mode](../images/setup-sound.png)

## Steps: teach your shots

OOSST labels each shot **Live** or **Dry**. Before you teach, each shot counts as the value of **Shots before teaching count as** (default **Live**). If you only dry fire, select **Dry** there, or teach a dry shot.

1. In Settings → **Sound**, find **Teach your shots**. The capture must run.
2. Click **Teach dry shot**. The row shows **Dry shot: 0 of 5 shots**.
3. Dry fire at least 5 shots. The count goes up for each shot.
4. Click **Save**. The row shows **Taught** and the number of shots.
5. For live fire, do the same with **Teach live shot** on the range.

After you teach both, OOSST labels each shot from its sound. The fingerprints belong to the current equipment profile. To teach again, click the teach button again. To delete a fingerprint, click **Forget**. Only an owner device has these buttons. **Cancel** stops a teach run and saves nothing.

The gun type of the equipment profile tells if a live shot is an air shot or a cartridge shot. The equipment form shows **Live shots: air** or **Live shots: cartridge** next to **Gun type**.

## Check

- The preview shows a sharp black circle, and **Find target** in the **Calibration** group has a high confidence.
- Each dry-fire click shows one sound candidate, and the noise shows none.
- **Teach your shots** shows **Taught** for each fire kind that you use.
- The **Devices** section at the bottom of the **Camera** group shows a card for the camera and for the microphone. Each card says **Connected**.

![The Devices section in Settings](../images/setup-devices.png)

## Next

- [Calibrate](calibration.md) the camera to the target.
