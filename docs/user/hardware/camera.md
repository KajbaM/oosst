# Camera

The camera is on the gun and sees the target. OOSST finds the black aiming area in each image and draws your aim from it.

## What to buy

| Property | Need | Why |
|---|---|---|
| Connection | USB, "UVC" (works without a driver) | OOSST uses the standard camera support of the computer. |
| Frame rate | 60 frames per second or more; 100 or more is better | More frames give a smoother trace and a more exact shot moment. |
| Shutter | Global shutter (strongly recommended) | A rolling shutter bends fast movements. It works, but less exactly. |
| Exposure | Manual exposure of 2 ms or shorter | A short exposure prevents motion blur. |
| Sensor | Monochrome (recommended) or colour | OOSST uses only the brightness. |
| Lens | M12 or CS mount, with a lock for the focus | You choose the lens for your target size. |
| Weight | 60 g or less for a pistol | A heavy camera changes your hold. |

A typical choice is a small monochrome global-shutter module with 640 × 480 pixels at 100 frames per second.

## Choose the lens

The black aiming area must be 80 pixels wide or more in the image. More pixels give a more accurate aim point. The full black area must stay in view while you aim. The **Lens / FOV** tool in the **Tools** view gives the focal length for your camera and discipline. Examples for a 640-pixel camera with 3 µm pixels:

| Discipline | Focal length |
|---|---|
| 10 m Air Pistol | about 50 mm |
| 10 m Air Rifle | about 89 mm |
| 25 m Rapid Fire | about 22 mm |

## Mount the camera

1. Use a rigid mount without play: a rail mount, a barrel clamp or a counterweight adapter. Any play becomes an aiming error.
2. Point the camera approximately along the line of sight. The calibration removes the small difference.
3. Any orientation is possible. The calibration corrects rotation and mirroring.
4. Route the cable so that it does not pull the gun.
5. For live fire with a .22, secure the camera against recoil, and check the zero after the first 5 to 10 shots.

## Next

- [Lighting](lighting.md)
- [Set up the camera and the microphone](../setup/camera-and-microphone.md)
