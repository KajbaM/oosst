# Design: search-threshold

## D1. Start with the threshold of the reduced image

The start threshold of an area is the mean of the paper level and the black level that D1 measured in the reduced image. Then D1 applies Otsu of the area with its usual step of 20 %.

A new Otsu threshold for each area, without a start value, was also measured. In a dim room with noise σ 20, the calibrated search then found 12 of 40 targets. With the stored threshold it found 26, and with the start value of this design it found 26.

## D2. Only track mode stores the threshold

`Hints::purpose` tells the detector why it runs: `Follow` (track mode), `Find` (the disc is not known) or `Survey` (search for a better disc during track mode). Only `Follow` stores the threshold. A search that finds nothing thus does not change the threshold of the tracked disc. The tracker gives the threshold of an accepted disc to the next frame.

## D3. Stop at the first accepted disc

The possible discs are in the order of the look score, which the confirmation does not change much. A search that measured all 4 discs and then sorted them gave the same result in all measured scenes.

## D4. Measurements

Synthetic frames with the target, round dark objects, a tilt of 5° and noise σ 8 or σ 20, at 1920×1080 and 640×360. 3840 searches without a calibration and 3840 with one. The numbers are the searches where the first result is the target:

| Calibrated | Before | Now |
|---|---|---|
| no | 3367 | 3452 |
| yes | 3658 | 3666 |

No scene has a lower number than before. The scenes with a change (160 searches each, noise σ 20):

| Scene | Calibrated | Before | Now |
|---|---|---|---|
| Dim target, 1920×1080 | no | 43 | 95 |
| Dim target, 1920×1080 | yes | 112 | 114 |
| Dim target, 640×360 | no | 38 | 42 |
| Dim target, 640×360 | yes | 90 | 94 |
| Wall brighter than the paper, 640×360 | no | 65 | 94 |
| Wall brighter than the paper, 640×360 | yes | 147 | 149 |

Median time of one search on the development computer, release build, noise σ 2 to 20, frames with round objects, with and without a target:

| Frame | Calibrated | Before | Now |
|---|---|---|---|
| 640×360 | no | 1.1 to 1.5 ms | 0.8 to 1.1 ms |
| 640×360 | yes | 1.1 to 1.8 ms | 0.6 to 0.9 ms |
| 1280×720 | no | 1.7 to 2.2 ms | 1.1 to 1.5 ms |
| 1280×720 | yes | 1.7 to 2.7 ms | 0.8 to 1.0 ms |
| 1920×1080 | no | 2.0 to 2.5 ms | 1.0 to 1.4 ms |
| 1920×1080 | yes | 2.9 to 5.3 ms | 1.6 to 1.9 ms |

A blank frame of 640×360 stays at 0.5 to 1.6 ms, because the detector then searches the full frame.

## D5. Limits

- All measurements use synthetic images. The time on a Raspberry Pi is not measured.
- A dim target with much noise stays difficult.
