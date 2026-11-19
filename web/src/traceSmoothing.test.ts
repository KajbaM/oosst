import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import apTarget from '../../oosst-spec/data/targets/issf_10m_air_pistol.json';
import fixture from '../../testdata/display/trace_smoothing.json';
import { LiveTrace, display_settings_json, initSync } from '../pkg/oosst_wasm';
import type { TraceRender } from './types';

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
function vertices(render: TraceRender): Row[] {
  const rows: Row[] = [];
  for (const segment of render.segments) {
    const from: Row = [segment.from.x_mm, segment.from.y_mm, segment.from.t_us];
    const last = rows.at(-1);
    if (!last || last.some((value, index) => value !== from[index])) rows.push(from);
    rows.push([segment.to.x_mm, segment.to.y_mm, segment.to.t_us]);
  }
  return rows;
}

function styled(model: LiveTrace, smoothing: 'off' | 'one_euro'): TraceRender {
  const settings = JSON.parse(display_settings_json('')) as Record<string, unknown>;
  return JSON.parse(
    model.render_styled_json(
      JSON.stringify(apTarget),
      JSON.stringify({ ...settings, smoothing }),
      false,
      0,
      0,
      -1,
    ),
  ) as TraceRender;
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
    expect(vertices(JSON.parse(model.render_json(false)) as TraceRender)).toEqual(fixture.samples);
    model.free();
  });
});
