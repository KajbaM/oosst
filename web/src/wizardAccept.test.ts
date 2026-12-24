import { describe, expect, it } from 'vitest';
import type { WizardView } from './CalibrationWizard';
import { canAccept, canSkip } from './wizardAccept';

/** The parts of the wizard view that the test needs. */
function view(parts: Partial<WizardView>): WizardView {
  return { orientation: null, scale_lock: null, roll: null, tap_test: null, ...parts } as WizardView;
}

const right = { rotate: 0, mirror_h: false, mirror_v: false };

describe('FR-CAL-007 skip button of the wizard', () => {
  it('fr_cal_007 the scale lock of a new station is necessary', () => {
    const step = (parts: Partial<WizardView>) => canSkip(view({ single: false, ...parts }));
    expect(step({ current: 'scale_lock', scale_missing: true })).toBe(false);
    expect(step({ current: 'scale_lock', scale_missing: false })).toBe(true);
    expect(step({ current: 'orientation', scale_missing: true })).toBe(true);
    expect(step({ current: 'scale_lock', scale_missing: true, single: true })).toBe(true);
  });
});

describe('FR-CAL-007 accept button of the wizard', () => {
  it('fr_cal_007 an orientation result without a proposal is not accepted', () => {
    const step = (proposal: typeof right | null) =>
      view({
        current: 'orientation',
        orientation: { right_ok: proposal !== null, up_ok: false, proposal },
      } as Partial<WizardView>);
    expect(canAccept(view({ current: 'orientation' }))).toBe(false);
    expect(canAccept(step(null))).toBe(false);
    expect(canAccept(step(right))).toBe(true);
  });

  it('fr_cal_007 a roll check that failed is not accepted', () => {
    const step = (vertical_ok: boolean | null) =>
      view({
        current: 'roll',
        roll: { roll_deg: 1, horizontal_samples: 50, vertical_axis_deg: 90, vertical_ok },
      });
    expect([null, false, true].map((ok) => canAccept(step(ok)))).toEqual([false, false, true]);
  });

  it('fr_cal_007 a tap test above the limit is not accepted', () => {
    const step = (accepted: boolean) =>
      view({
        current: 'tap_test',
        tap_test: {
          taps: [],
          ignored: 0,
          result: { av_offset_us: 0, mad_us: 5000, taps: 5, accepted, max_mad_us: 3000, min_taps: 5 },
        },
      });
    expect([false, true].map((ok) => canAccept(step(ok)))).toEqual([false, true]);
  });
});
