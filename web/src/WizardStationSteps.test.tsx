import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { DeviceCheckPanel, type DeviceCheck } from './WizardStationSteps';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const GOOD: DeviceCheck = {
  format: 'GREY',
  width: 800,
  height: 600,
  rate: { requested_fps: 100, delivered_fps: 99.6, delivered_pct: 99.6 },
  rate_ok: true,
  flicker: { light_hz: 100, amplitude_pct: 0.2 },
  flicker_ok: true,
  exposure_manual: true,
  exposure_priority_off: true,
  passed: true,
};

describe('FR-CAL-007 device check of the calibration wizard', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  const show = (check: DeviceCheck | null) => {
    act(() => root.render(createElement(DeviceCheckPanel, { check, deviceId: 'cam' })));
    return {
      states: [...container.querySelectorAll('li strong')].map((item) => item.textContent),
      advice: container.querySelectorAll('[role="alert"]').length,
    };
  };

  it('fr_cal_007 shows the measured values and no advice for a good camera', () => {
    expect(show(GOOD)).toEqual({ states: ['Pass', 'Pass', 'Pass', 'Pass'], advice: 0 });
    expect(container.textContent).toContain('Camera mode 800 × 600 px GREY');
    expect(container.textContent).toContain('Frame rate 99.6 of 100 fps');
  });

  it('fr_cal_007 a low rate and flicker fail, the exposure checks give advice', () => {
    const bad = {
      ...GOOD,
      rate_ok: false,
      flicker_ok: false,
      exposure_manual: false,
      exposure_priority_off: false,
      passed: false,
    };
    expect(show(bad)).toEqual({ states: ['Fail', 'Fail', 'Advice', 'Advice'], advice: 4 });
  });

  it('fr_cal_007 a value that is not measured is not a failure', () => {
    const empty = {
      ...GOOD,
      format: null,
      rate: null,
      rate_ok: null,
      flicker: null,
      flicker_ok: null,
      exposure_manual: null,
      exposure_priority_off: null,
      passed: false,
    };
    expect(show(empty)).toEqual({ states: ['No value', 'No value', 'No value', 'No value'], advice: 0 });
    expect(show(null).states).toEqual([]);
    expect(container.textContent).toContain('The station waits for the camera.');
  });
});
