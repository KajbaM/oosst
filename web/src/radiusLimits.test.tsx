/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import { publishAppSettings, resetAppSettings } from './appSettings';
import { RadiusLimitsNote, RadiusLimitsOverlay, useRadiusLimits } from './radiusLimits';
import type { CameraCalibration } from './types';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const here = dirname(fileURLToPath(import.meta.url));
const FRAME = { width: 1920, height: 1080 };

function View({ calibration }: { calibration: CameraCalibration | null }) {
  const limits = useRadiusLimits(FRAME.width);
  return (
    <>
      {limits && <RadiusLimitsOverlay limits={limits} frameSize={FRAME} />}
      <RadiusLimitsNote calibration={calibration} width={FRAME.width} />
    </>
  );
}

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-DET-017 radius limits on the preview', () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.resolve(new Response('', { status: 404 }))),
    );
    container = document.createElement('div');
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    resetAppSettings();
    vi.unstubAllGlobals();
  });

  function show(limits: string, radius: number, imageWidth = 1920) {
    const calibration = { radius_px: radius, image_width: imageWidth } as CameraCalibration;
    act(() => {
      publishAppSettings({ d1: { radius_limits: limits, r_min_pct: 2.5, r_max_pct: 5 } });
      root.render(<View calibration={calibration} />);
    });
    return {
      radii: [...container.querySelectorAll('.radius-limit')].map((circle) => circle.getAttribute('r')),
      note: container.querySelector('[role="status"]')?.textContent ?? null,
    };
  }

  it('fr_det_017_the_preview_shows_the_limits_of_the_user', () => {
    expect(show('auto', 85)).toEqual({ radii: [], note: null });
    expect(show('manual', 85)).toEqual({ radii: ['48', '96'], note: null });
  });

  it('fr_det_017_a_note_tells_that_the_calibration_is_outside_the_limits', () => {
    expect(show('manual', 120).note).toBe(
      'The calibrated disc has a radius of 120.0 px. This is outside your limits of 48.0 px to 96.0 px. The search uses your limits.',
    );
    // The station does not use a calibration of another image size.
    expect(show('manual', 120, 1280).note).toBeNull();
  });
});
