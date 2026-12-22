# Design: stored-detection-confidence

## Decisions

- **D1: `RawPixels` carries the values.** This structure already goes with each camera sample to the History writer. The confidence and the mask are two bytes more, and no second path is necessary.
- **D2: the mask 0 means "no known method".** The simulator has no detection, and old records have the mask 0. A reader uses the confidence only when the mask is not 0. So the format needs no new version.
- **D3: a break marker has 0 and 0.** It is not a detection.

## Risks

- The live `methods` value of a cascade detection changes from 2 to 3. The web client only keeps the value and does not use it.
