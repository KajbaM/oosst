import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import apTarget from '../../data/targets/issf_10m_air_pistol.json';
import fixture from '../../testdata/display/trace_smoothing.json';
import { LiveTrace, display_settings_json, initSync } from '../pkg/oosst_wasm';
import type { DisplayPreferences } from './displayPreferences';
import { SEGMENT_STRIDE, styledTrace, unpackTrace, type TraceSegments } from './traceSegments';
import type { Target } from './types';

// The web draws the trace through the core in WASM (A2). The fixture holds
// the native core output (`oosst-core` smoothing.rs, FR-DET-011).
beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

type Row = [number, number, number];

function trace(): LiveTrace {
  const model = new LiveTrace();
  (fixture.samples as Row[]).forEach(([x, y, t], index) => model.push_sample(x, y, t, index + 1));
  return model;
}

/** The polyline vertices of the rendered segments, with a new run at each break. */
function vertices(segments: TraceSegments): Row[] {
  const rows: Row[] = [];
  for (let at = 0; at < segments.numbers.length; at += SEGMENT_STRIDE) {
    const [fromX, fromY, fromUs, toX, toY, toUs] = segments.numbers.subarray(at, at + 6);
    const from: Row = [fromX, fromY, fromUs];
    const last = rows.at(-1);
    if (!last || last.some((value, index) => value !== from[index])) rows.push(from);
    rows.push([toX, toY, toUs]);
  }
  return rows;
}

function styled(model: LiveTrace, smoothing: 'off' | 'one_euro'): TraceSegments {
  const settings = JSON.parse(display_settings_json('')) as DisplayPreferences;
  return styledTrace(model, apTarget as Target, { ...settings, smoothing }, null, 0, 0).segments;
}

describe('FR-LIVE-002 FR-DET-011 trace smoothing', () => {
  it('fr_det_011_web_smoothed_trace_equals_the_core_output', () => {
    const model = trace();
    expect(vertices(styled(model, 'one_euro'))).toEqual(fixture.smoothed);
    model.free();
  });

  it('fr_det_011_smoothing_leaves_the_raw_samples_unchanged', () => {
    const model = trace();
    styled(model, 'one_euro');
    const raw = vertices(styled(model, 'off'));
    expect(raw).toEqual(fixture.samples);
    expect(raw).not.toEqual(fixture.smoothed);
    expect(vertices(unpackTrace(model.render_packed()).segments)).toEqual(fixture.samples);
    model.free();
  });
});
