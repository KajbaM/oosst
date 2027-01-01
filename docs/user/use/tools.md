# The Tools view

The Tools view has calculators for training at a shorter distance, for the lens and for the sight, a target print tool and a delay test.

Click **Tools** in the top bar, then click a tool in the list at the left. Each browser keeps its own tool values. The tools do not change the settings of the station or your equipment profile.

In the simple mode, the tools hide the values that you change only rarely. Each tool still gives its results. The hidden values keep their last value, or the default value. To see all values, turn on the switch **Advanced mode** at the top right of the view. When hidden values are not at their default value, the view shows **Advanced settings changed:** and their number. See [Settings](settings.md#simple-and-advanced-mode).

- **Reduced distance** uses the eye offset of 0.7 m, or the value that you entered in the advanced mode.
- **Target print** uses the scale, the style, the ring lines and the printer correction of the advanced mode. By default, the scale comes from the **Reduced distance** tool, the style is the plain black disc, and there is no printer correction. **Custom** paper is available only in the advanced mode.
- **Lens / FOV** uses the pixel pitch of your equipment profile and a black diameter of 100 px, or the values that you entered in the advanced mode. When you calculate from the black diameter, the results show the black diameter that the tool uses.

## Reduced distance

This tool gives the print scale, the target size and the height of the target. With these values, the sight picture and the angle of the line of sight are the same as on the range.

1. In **Discipline**, select your discipline.
2. In **Practice distance (m)**, enter the distance from the muzzle to the target. It must not be more than the distance of the discipline.
3. In **Eye offset (m)**, enter the horizontal distance from your eye to the muzzle. The default is 0.7 m. This field shows only in the advanced mode.
4. In **Eye height (m)**, enter the height of your eye in the shooting position. The default is 1.6 m.

The results show immediately:

| Result | What it means |
|---|---|
| **Print scale k** | Multiply the official sizes by k. OOSST uses the distance from your eye, not from the muzzle, because you hold the gun from your eye. |
| **Card size** | The size of the scaled target card. |
| **Black diameter** | The diameter of the scaled black aiming area. |
| **10-ring diameter** | The diameter of the scaled 10 ring. |
| **Target centre height** | The height of the target centre above the floor at your practice distance. |
| **Elevation angle** | The angle of your line of sight. It is the same as on the range. A negative angle points down. |
| **Longest distance for one A4 sheet**, **Longest distance for one A3 sheet** | The longest practice distance at which the target prints on one sheet. **Does not fit** means that the target needs more than one sheet. |

Example: 10 m Air Pistol at 5.0 m, with an eye offset of 0.7 m and an eye height of 1.60 m. Then k is 0.5327, the black diameter is 31.7 mm, the target centre height is 1.493 m and the elevation angle is −1.07°.

### If you have a printed target

1. Measure the diameter of the black area with a ruler.
2. Below **I have a printed target**, enter the value in **Measured black diameter (mm)**. The tool shows the practice distance for this target.
3. Click **Use this distance** to see all results for this distance.

The score does not change at a reduced distance. OOSST scores in the sizes of the official target.

## Target print

This tool makes a PDF or an SVG of the target in true size. See [Target and distance](../hardware/target-and-distance.md) for the full procedure.

- **Scale**: use the scale of the **Reduced distance** tool, or select **Enter k** and type the **Print scale k**.
- **Style**: **Plain black disc (recommended for detection)** or **Full official target**. The style does not change the score.
- **Ring lines outside the black**: prints the ring lines around the black disc. This option is on by default.
- **Paper**: A4, A3, Letter or **Custom**. A target that is larger than the paper prints on more sheets. **Sheets** shows the number of sheets, and the preview shows each **Sheet**.
- **Copies**: **One target**, or **Fill the sheet** with as many targets as fit.
- **Measured true ruler (mm)**: after a first print, enter the length of the 100 mm ruler that you measured on the paper. **Printer correction** shows the correction that OOSST then applies.

Click **Download PDF** or **Download SVG**. Print at 100 % ("Actual size"), not "Fit to page".

## Lens / FOV

This tool gives the focal length of the lens for your camera. It also gives the size of the black area in the camera image for a lens that you have. The black area must be 80 pixels wide or more in the image. See [Camera](../hardware/camera.md).

1. Select the **Discipline**, and enter the **Practice distance (m)** and the **Eye offset (m)**. For training at the official distance, enter the distance of the discipline.
2. Enter the **Pixel pitch (µm)**, the **Image width (px)** and the **Image height (px)** of your camera. The start values come from your equipment profile and the camera mode.
3. In **Calculate from**, select **Black diameter in px** or **Focal length**.
4. Enter the black diameter that you want (the default is 100 px), or the focal length of your lens.

The results show the **Print scale k**, the **Scale** in px/mm, the **Focal length (mm)** or the **Black diameter (px)**, and the **Horizontal field of view** on the target. When the black diameter is less than 80 px, a warning shows. The smallest acceptable diameter is 60 px. A warning also shows when the black area is wider than the image. More pixels give a more accurate aim point.

### Compare lenses

The table shows what your camera sees with the usual lenses. Use it before you buy a lens.

| Column | What it means |
|---|---|
| **Focal length (mm)** | The lens. Click the value to use it in the calculator. |
| **Black diameter (px)** | The size of the black area in the image. |
| **Field of view** | The width and the height that the camera sees, in mm of the full-size target. |
| **Room for the aim** | The distance that your aim can move from the centre while the camera sees the whole black area. |
| **Result** | **First choice** is the best lens for the black diameter that you want. **Good** lenses also work. **Possible, less accurate** gives a small black area. **Not usable** gives a black area that is too small or larger than the image. |

When no lens has the result **First choice**, use a camera with more pixels or another black diameter.

## Sight adjustment

This tool tells how many clicks of the sight move your group to the centre.

1. Select the **Discipline**.
2. In **One click moves the impact by (mm)** and **at a distance of (m)**, enter the values from the manual of your gun.
3. Enter the centre of your group. A group to the left or below the centre has a minus sign. To take the values from OOSST, click **Use the group of the last session**. This also selects the discipline of that session.
4. Turn the sight by the number of clicks that the tool shows. The direction is the direction in which the impact moves. The marks on your sight tell you which way to turn.

Use a group of real shots. A dry-fire group shows your aim after the calibration of the camera, so it does not show an error of the sight.

## Latency test

This test measures the delay from the camera to the trace on the screen. The goal is 60 ms or less. You need a tripod, a second screen or device, and a phone that films at 240 frames per second.

1. Put the camera on a tripod and point it at the screen with the Tools view.
2. Open the Live view on a second screen or device.
3. Click **Start**. The black disc jumps between two positions every 500 ms, and the trace follows it. Click **Full screen** to make the disc larger.
4. Film the disc and the trace together with the phone at 240 frames per second.
5. In the video, count the frames from a jump of the disc to the jump of the trace. One frame is 4.2 ms.
6. Click **Stop**.

The tool also shows the delays that OOSST measures itself:

- **Jumps**: the number of jumps of the disc.
- **Station: capture to sending (p95)**: the time from the camera image to the message to the browser. 95 % of the images are faster than this value.
- **This browser: capture to arrival (p50 / p95)**: the time from the camera image to this browser. Half of the images are faster than the first value, and 95 % are faster than the second value.

If the delay is too long, see [Troubleshooting](../troubleshooting.md) and the [Diagnostics view](diagnostics.md).

## Next

- [Target and distance](../hardware/target-and-distance.md)
- [Camera](../hardware/camera.md)
