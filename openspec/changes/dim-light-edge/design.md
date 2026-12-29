# Design: dim-light-edge

## D1. Measurement

640×360 frames without a calibration: disc of 28 px, black level 0.4 and wall level 0.75 of the paper level, noise σ from 1 level to 0.4 of the paper level (at most 20). The edge has a blur of 0.5, 1.5 or 2.5 px. "Grain" is noise that the camera smoothed over 3×3 pixels. Each frame has one detection in track mode and one full-frame search. The numbers are the detections that the gate refused or that were more than 2 px wrong:

| Paper level | Grain | Detections | Before | Now |
|---|---|---|---|---|
| 20 | no | 1920 | 1920 | 129 |
| 20 | yes | 1920 | 1900 | 1056 |
| 28 | no | 2160 | 1663 | 62 |
| 28 | yes | 2160 | 1468 | 776 |
| 35 | no | 2400 | 1099 | 78 |
| 35 | yes | 2400 | 1157 | 696 |
| 50 | no | 2640 | 51 | 16 |
| 50 | yes | 2640 | 614 | 503 |
| 70 to 200 | both | 15840 | 199 | 199 |

Frames without a target had 18 false detections of 11360, before and now.

## D2. A second fit and not a lower limit

A lower limit for each fit was also measured. It gave false discs in the noise of a blank wall, and it lost more frames in some scenes with a paper level of 50, because noise peaks make a ray ambiguous. So the normal limit comes first, and the lower limit needs a contrast of at least 4 noise levels. Without this condition, up to 15 of 60 blank frames had a false disc; with it, none.

## D3. Only the light filter starts earlier

An earlier start of the strong filter made very dim scenes worse, because it makes the edge flatter.

## D4. Limits

- The remaining losses are scenes with much noise for their contrast, mainly with grain and with a blur of 2.5 px.
- A dim object in the room is now also a possible disc. FR-DET-018 selects the disc.
- In 6 of 426 scenes, the light filter lost up to 6 more frames of 40 than before. These scenes had losses before the change also.
- All measurements use synthetic images.
