# Proposal: tap-test-onset

## Why

The e2e test of the A/V tap test failed on loaded computers (`openspec/GAPS.md`). The cause was not only the test. The tap-test step of the wizard had four defects:

1. The interpolation of the video onset assumed a slow linear motion. A tap is sudden, so the onset was too early: the mean offset was 7.4 ms at 60 fps and 10.5 ms at 125 fps where 12 ms is correct. The step accepted these results.
2. When frames were lost at the shake, the step interpolated over the gap. Offsets of −4.7 ms and −11.6 ms were seen.
3. A sound without an image shake (a shot of a neighbour, a sound from before the step) counted as a tap. The step then ignored a real tap that came less than 1 s later, and 10 such sounds ended the test.
4. The wizard showed "Fail" and "The taps are not consistent" while the first taps came in.

## What Changes

- The video onset uses the frame after the threshold crossing: a motion that continues gives a speed, and a shake that is shorter than the frame interval gives the middle of the interval.
- A gap in the frames at the shake gives no onset.
- A sound without an image shake is not a tap. It does not block the next tap and does not use up the 10 taps. The list shows the reason.
- The wizard shows how many taps are still necessary until it has 5.

## Capabilities

### Modified Capabilities

- `calibration`: FR-CAL-006.

## Impact

- Core: `wizard/tap.rs`. `Tap` has the new field `problem`, and the result has `min_taps`.
- Web: `CalibrationWizard.tsx`, `i18n.ts`. User page `setup/av-tap-test.md`.
- A stored A/V offset does not change. A new tap test at 125 fps or less gives a larger, correct offset. The user can do the tap test again.
