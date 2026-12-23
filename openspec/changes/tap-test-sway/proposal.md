# Proposal: tap-test-sway

## Why

The tap test compared the position of the aim with the mean of the 200 ms before the tap. Two cases gave a wrong or no result:

1. The sway of a real shooter. The tests used an aim that does not move. With a sway of 2 mm, a shake of 2.5 mm was found in only 22 to 24 % of the cases, and the median error was more than 50 ms.
2. A negative offset. The sound of a slow audio input comes late, so the shake is before the sound. The permitted offset is −200 to +200 ms, but the search started at the sound. With −20 ms, the test found no shake. After `tap-test-motion-start`, an offset near −5 ms gave exactly 0 ms with a MAD of 0, and the wizard accepted it.

## What Changes

- The step finds the shake by the speed of the aim, not by its position.
- The search starts 50 ms before the sound.
- The onset estimate of `tap-test-onset` and the start of the motion of `tap-test-motion-start` stay.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-006.

## Impact

- Core: `wizard/tap.rs`. No change of the API, the settings or the stored data.
- A slow motion of less than 0.3 px per frame interval is not a shake any more. The test vector changes from 0.025 px/ms to 0.1 px/ms.
