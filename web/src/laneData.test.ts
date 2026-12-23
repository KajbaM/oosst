/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import type { TimelinePoint } from './analysisPreferences';
import { brushMetrics, fullRange, historyLanes, panRange, zoomRange, type ShotAudio } from './laneData';

const here = dirname(fileURLToPath(import.meta.url));
const target = JSON.parse(
  readFileSync(resolve(here, '../../data/targets/issf_10m_air_rifle.json'), 'utf8'),
) as object;

beforeAll(() => {
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

const point = (index: number, breakBefore = false): TimelinePoint => ({
  t_us: index * 10_000,
  relative_s: (index * 10_000 - 1_000_000) / 1_000_000,
  x_mm: index / 100,
  y_mm: -index / 100,
  distance_mm: index / 50,
  speed_mm_s: index === 0 ? null : 1,
  speed_smooth_mm_s: 1,
  score_tenths: 100,
  break_before: breakBefore,
});
const timeline = Array.from({ length: 151 }, (_, index) => point(index, index === 120));
const audio: ShotAudio = {
  envelope: [
    { t_us: 990_000, level_dbfs: -40 },
    { t_us: 1_000_000, level_dbfs: 0 },
  ],
  events: [
    { t_us: 995_000, decision: 'accepted', reason: null },
    { t_us: 1_200_000, decision: 'rejected', reason: 'level' },
  ],
};

describe('FR-EXT-004 FR-REP-003 History lanes', () => {
  it('fr_rep_003 builds distance, X/Y, speed and audio lanes from the shot detail', () => {
    const lanes = historyLanes({ timeline, audio, shotUs: 1_000_000, target, projectileMm: 4.5 });
    expect(lanes.map((lane) => lane.id)).toEqual(['distance', 'xy', 'speed', 'audio']);
    const distance = lanes[0];
    expect(distance.references.map((reference) => reference.label)).toEqual(['10', '9']);
    expect(distance.markers).toEqual([{ x: 0, label: expect.any(String) }]);
    // A break inserts one gap (null) before the sample.
    expect(distance.series[0].y.filter((value) => value === null)).toHaveLength(1);
    expect(distance.series[0].x[0]).toBeCloseTo(-1, 9);
    expect(lanes[1].series).toHaveLength(2);
    expect(lanes[2].series).toHaveLength(2);
    const audioLane = lanes[3];
    expect(audioLane.series[0].y).toEqual([-40, 0]);
    expect(audioLane.markers.map((marker) => marker.x)).toEqual([-0.005, 0.2]);
    expect(audioLane.markers[1].label).toContain('level');
    expect(audioLane.empty).toBeNull();
  });

  it('fr_rep_003 marks the audio lane empty without an audio stream', () => {
    const lanes = historyLanes({ timeline, audio: null, shotUs: 1_000_000, target, projectileMm: 4.5 });
    expect(lanes[3].empty).not.toBeNull();
    expect(lanes[3].series[0].x).toEqual([]);
  });

  it('fr_rep_003 zooms around a point, pans and clamps to the full window', () => {
    const lanes = historyLanes({ timeline, audio, shotUs: 1_000_000, target, projectileMm: 4.5 });
    const full = fullRange(lanes);
    expect(full[0]).toBeCloseTo(-1, 9);
    expect(full[1]).toBeCloseTo(0.5, 9);
    const zoomed = zoomRange(full, 0.5, 0, full);
    expect(zoomed[1] - zoomed[0]).toBeCloseTo(0.75, 9);
    expect(zoomed[0]).toBeCloseTo(-0.5, 9);
    // Zoom out past the full window clamps to it (the reset value).
    expect(zoomRange(zoomed, 10, 0, full)).toEqual(full);
    const panned = panRange(zoomed, 0.25, full);
    expect(panned[1] - panned[0]).toBeCloseTo(0.75, 9);
    expect(panned[0]).toBeCloseTo(-0.3125, 9);
    // A pan never leaves the full window.
    expect(panRange(zoomed, 10, full)[1]).toBeCloseTo(0.5, 9);
  });
});

describe('FR-MET-010 brush metrics', () => {
  const points = Array.from({ length: 201 }, (_, index) => {
    const angle = (index / 100) * 2 * Math.PI;
    return {
      x_mm: Math.cos(angle),
      y_mm: Math.sin(angle),
      t_us: index * 10_000,
      seq: index,
      break_before: index === 0,
    };
  });
  it('fr_met_010 gives the core window metrics of the brushed window', () => {
    const metrics = brushMetrics(points, target, { from_us: 1_000_000, to_us: 2_000_000 });
    expect(metrics?.mean_distance_mm).toBeCloseTo(1, 2);
    expect(metrics?.p10_pct).toBe(100);
    expect(metrics?.length_mm).toBeCloseTo(6.27, 1);
  });
  it('fr_met_010 uses the smoothing of the session', () => {
    const window = { from_us: 500_000, to_us: 1_500_000 };
    const length = (settings?: unknown) => brushMetrics(points, target, window, settings)?.length_mm ?? 0;
    const smooth = length({ metrics: { speed_smoothing_ms: 100 }, trace: {} });
    const raw = length({ metrics: { speed_smoothing_ms: 0 }, trace: {} });
    expect(smooth).toBeLessThan(raw - 0.05);
    expect(length()).toBe(length({ metrics: {}, trace: {} }));
  });
  it('fr_met_010 gives null values for a window without samples', () => {
    const metrics = brushMetrics(points, target, { from_us: 5_000_000, to_us: 6_000_000 });
    expect(metrics?.covered_ms).toBe(0);
    expect(metrics?.mean_distance_mm).toBeNull();
  });
});
