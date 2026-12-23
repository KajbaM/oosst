# Proposal: tap-test-motion-start

## Why

AT-SHOT-06 (docs/09 §11) asks for an A/V offset of 12.0 ± 0.5 ms with 8 simulated taps. The step gave 12.76 ms, and the test was ignored. The step used the time when the shake passes the threshold. This time comes after the start of the shake, and it depends on the noise of the aim: with a noise of 0.1 px, a slow motion that starts at 1.195 s gave an onset at 1.219 s.

The sound and the shake of a tap start at the same instant, so the start of the motion is the correct time.

## What Changes

- The video onset of a tap is the start of the motion. The threshold finds the shake, and the speed of the motion gives the time when the displacement was zero.
- The acceptance test AT-SHOT-06 runs and passes. It was ignored before.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-006.

## Impact

- Core: `wizard/tap.rs`. No change of the API, the settings or the stored data.
- A new tap test gives an offset that is about 0.8 ms smaller.
- The expected values of two tests change with the definition: 1.207 s and 1.219 s become 1.195 s, and 15 ms becomes 12 ms. No tolerance changes.
