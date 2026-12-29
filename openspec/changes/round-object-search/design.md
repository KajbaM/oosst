# Design: round-object-search

## D1. Look = axis_ratio^16 · √(contrast / 255)

The look replaces the confidence in the selection score (FR-DET-006), only for the order in the search. The confidence of the result does not change, so the gates work as before.

The camera is on the gun and looks along the barrel. The disc is thus almost a circle. A tilt of 5° gives an axis ratio of 0.996 and a factor of 0.94. A tilt of 10° gives 0.985 and 0.78. An object with an axis ratio of 0.9 gets 0.19. The axis ratio comes from the second moments of the blob, so noise at the edge changes it less than the circularity.

22 formulas were compared on 1728 synthetic searches (8 scenes, tilts of 0°, 5° and 10°, with and without calibration). The number of searches with a wrong first result, with two thresholds:

| Formula | Wrong |
|---|---|
| Confidence of D2 (before) | 487 |
| axis_ratio^8 | 136 |
| axis_ratio^8 · min(1, contrast / 60) · confidence of D2 | 120 |
| axis_ratio^16 · (paper level / 255 · contrast / 255)^½ | 70 |
| axis_ratio^16 · √(contrast / 255) (selected) | 37 |

The brightness of the paper is a good sign only when the wall is darker than the paper, so it is not used.

## D2. Two global thresholds

The second threshold is Otsu of the pixels below the first one. A third threshold gave no more discs. The load test (1920×1080 at 120 fps, 20 s, noise, no target in the image, debug build) has 0 dropped frames.

## D3. Thresholds in blank paper

In blank paper, Otsu only divides the noise, and the mask has thousands of small areas. The search does not use a threshold when the mean grey levels of its two classes differ by less than 6. This is also the smallest contrast of a possible disc.

## D4. Small frames

The smallest reduced width is now 320 px (was 480 px). The measurements show no loss of quality, and a calibrated search needs less time. When the two steps find nothing in a frame below 960 px in width, the detector searches the full frame, for example with D3.

Median time of one search on the development computer, release build, noise σ 2 to 20:

| Frame | Calibrated | Before | Now |
|---|---|---|---|
| 640×360 | no | 0.5 to 1.2 ms | 0.5 to 1.9 ms |
| 640×360 | yes | 0.4 to 0.9 ms | 1.1 to 1.9 ms |
| 1280×720 | no | not measured | 0.3 to 2.3 ms |
| 1280×720 | yes | not measured | 0.3 to 2.9 ms |
| 1920×1080 | no | 0.6 to 2.7 ms | 0.4 to 2.6 ms |
| 1920×1080 | yes | 0.9 to 5.8 ms | 0.8 to 5.6 ms |

"Before" at 1920×1080 is the search with the order of D1 of this design. The track mode does not change. The time on a Raspberry Pi 4 is not measured: the test device was not in the network.

## D5. Limits

- An object that is an exact circle with a high contrast looks like the target. Without a calibration, only the radius limits (FR-DET-017) exclude it.
- A dim target with objects that are darker and almost round stays difficult: 8 of 40 frames without a calibration. With a calibration this scene has 4 wrong frames; before it had 2.
- A tilt of more than 10° decreases the look of the disc.
- When no target is in the image, a round dark object still gives a detection. A calibration or the radius limits decrease this.
- All measurements use synthetic images.
