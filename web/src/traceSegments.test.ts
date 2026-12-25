import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import apTarget from '../../data/targets/issf_10m_air_pistol.json';
import { LiveTrace, display_settings_json, initSync } from '../pkg/oosst_wasm';
import type { DisplayPreferences } from './displayPreferences';
import { TraceSegments, styledTrace, unpackTrace } from './traceSegments';
import type { Target, TraceRender, TraceSegment } from './types';

beforeAll(() => {
  initSync({ module: readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

const segment = (t: number, color = '#29a34a', extra: Partial<TraceSegment> = {}): TraceSegment => ({
  from: { x_mm: t, y_mm: -t, t_us: t, seq: t, break_before: false },
  to: { x_mm: t + 1, y_mm: -t - 1, t_us: t + 1, seq: t + 1, break_before: false },
  color,
  ...extra,
});

const trace = (samples: number): LiveTrace => {
  const model = new LiveTrace();
  for (let index = 0; index < samples; index += 1)
    model.push_sample(30 * Math.sin(index / 5), 30 * Math.cos(index / 7), index * 10_000, index + 1);
  return model;
};

describe('NFR-PERF-015 trace segments as numbers', () => {
  it('nfr_perf_015_packed_trace_equals_the_json_render', () => {
    const model = trace(40);
    const render = JSON.parse(model.render_json()) as Omit<TraceRender, 'segments'> & {
      segments: TraceSegment[];
    };
    const packed = unpackTrace(model.render_packed());
    expect(packed.points).toBe(40);
    expect(packed.last_t_us).toEqual(render.last_t_us);
    expect(packed.segments).toHaveLength(render.segments.length);
    render.segments.forEach(({ from, to, color }, index) => {
      expect([...packed.segments.slice(index, index + 1).numbers.subarray(0, 6)]).toEqual([
        ...[from.x_mm, from.y_mm, from.t_us],
        ...[to.x_mm, to.y_mm, to.t_us],
      ]);
      expect(packed.segments.color(index)).toBe(color);
    });
    model.free();
  });

  it('nfr_perf_015_changed_display_settings_change_the_styled_trace', () => {
    const model = trace(40);
    const settings = JSON.parse(display_settings_json('')) as DisplayPreferences;
    const target = apTarget as Target;
    const colors = (mode: DisplayPreferences['color_mode']) =>
      styledTrace(model, target, { ...settings, color_mode: mode }, null, 0, 0).segments.usedColors;
    const byTime = colors('time');
    expect(colors('score')).not.toEqual(byTime);
    expect(colors('time')).toEqual(byTime);
    model.free();
  });

  it('nfr_perf_015_the_playhead_ends_the_styled_trace', () => {
    const model = trace(40);
    const settings = JSON.parse(display_settings_json('')) as DisplayPreferences;
    const at = styledTrace(model, apTarget as Target, settings, 200_000, 0, 0).segments;
    expect(at.endUs).toBe(200_000);
    expect(styledTrace(model, apTarget as Target, settings, null, 0, 0).segments.endUs).toBe(390_000);
    model.free();
  });

  it('nfr_perf_015_parts_of_the_trace_have_the_segments_of_their_time', () => {
    const all = TraceSegments.of([
      segment(0),
      segment(1, '#f2c230', { interpolated: true }),
      segment(2),
      segment(3),
    ]);
    const starts = (part: TraceSegments) => Array.from({ length: part.length }, (_, at) => part.fromUs(at));
    expect(starts(all.startingIn(1, 2))).toEqual([1, 2]);
    expect(starts(all.startingIn(9, 12))).toEqual([]);
    expect(starts(all.endingAfter(2))).toEqual([2, 3]);
    expect(all.interpolatedCount).toBe(1);
    expect(all.usedColors).toEqual(['#29a34a', '#f2c230']);
    expect(all.inColor('#000000').usedColors).toEqual(['#000000']);
    expect(TraceSegments.EMPTY.endUs).toBeNull();
  });
});
