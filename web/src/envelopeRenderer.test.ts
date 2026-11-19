import { describe, expect, it } from 'vitest';
import type { SoundEvent } from './audioDetection';
import {
  ENVELOPE_WINDOW_US,
  EnvelopeRing,
  type EnvelopeColors,
  candidateMarkers,
  drawEnvelope,
  plotX,
  plotY,
} from './envelopeRenderer';

describe('FR-SHOT-013 envelope ring buffer', () => {
  it('fr_shot_013_ring_keeps_new_records_in_time_order', () => {
    const ring = new EnvelopeRing(10);
    expect(ring.latestUs).toBeNull();
    ring.push([
      [2_000, -40],
      [4_000, -30],
    ]);
    // A repeated or older record (an overlap of two polls) is ignored.
    ring.push([
      [4_000, -10],
      [3_000, -10],
      [6_000, -20],
    ]);
    expect(ring.points()).toEqual([
      [2_000, -40],
      [4_000, -30],
      [6_000, -20],
    ]);
    expect(ring.latestUs).toBe(6_000);
    expect(ring.size).toBe(3);
  });

  it('fr_shot_013_ring_drops_the_oldest_record_at_capacity', () => {
    const ring = new EnvelopeRing(3);
    ring.push([1, 2, 3, 4, 5].map((k): [number, number] => [k * 2_000, -k]));
    expect(ring.points()).toEqual([
      [6_000, -3],
      [8_000, -4],
      [10_000, -5],
    ]);
  });

  it('fr_shot_013_ring_gives_the_points_from_a_time', () => {
    const ring = new EnvelopeRing(10);
    ring.push([1, 2, 3, 4].map((k): [number, number] => [k * 1_000_000, -k]));
    expect(ring.points(2_500_000)).toEqual([
      [3_000_000, -3],
      [4_000_000, -4],
    ]);
    ring.clear();
    expect(ring.size).toBe(0);
    expect(ring.latestUs).toBeNull();
  });
});

describe('FR-SHOT-013 envelope plot scaling', () => {
  it('fr_shot_013_x_maps_the_5_s_window_to_the_width', () => {
    expect(ENVELOPE_WINDOW_US).toBe(5_000_000);
    const end = 10_000_000;
    expect(plotX(end, end, ENVELOPE_WINDOW_US, 500)).toBe(500);
    expect(plotX(end - ENVELOPE_WINDOW_US, end, ENVELOPE_WINDOW_US, 500)).toBe(0);
    expect(plotX(end - 1_000_000, end, ENVELOPE_WINDOW_US, 500)).toBe(400);
  });

  it('fr_shot_013_y_maps_dbfs_to_the_height_and_clamps', () => {
    expect(plotY(0, -80, 0, 100)).toBe(0);
    expect(plotY(-80, -80, 0, 100)).toBe(100);
    expect(plotY(-20, -80, 0, 100)).toBe(25);
    expect(plotY(-120, -80, 0, 100)).toBe(100);
    expect(plotY(6, -80, 0, 100)).toBe(0);
  });
});

describe('FR-SHOT-013 candidate markers', () => {
  const events: SoundEvent[] = [
    {
      id: 3,
      accepted: true,
      reason: 'Shot recorded',
      reason_code: null,
      level_dbfs: -12,
      onset_us: 9_000_000,
    },
    {
      id: 2,
      accepted: false,
      reason: 'Not aiming',
      reason_code: 'not_aiming',
      level_dbfs: -20,
      onset_us: 6_000_000,
    },
    // Outside the window, or without an onset: no marker.
    {
      id: 1,
      accepted: true,
      reason: 'Shot recorded',
      reason_code: null,
      level_dbfs: -12,
      onset_us: 1_000_000,
    },
    { accepted: false, reason: 'Old', reason_code: 'level' },
  ];

  it('fr_shot_013_markers_sit_at_the_candidate_onsets_in_the_window', () => {
    const markers = candidateMarkers(events, 10_000_000, ENVELOPE_WINDOW_US);
    expect(markers.map((marker) => [marker.key, marker.left, marker.accepted])).toEqual([
      ['2', 20, false],
      ['3', 80, true],
    ]);
    expect(markers[0].title).toMatch(/^REJECTED: .*Not aiming/);
    expect(markers[1].title).toMatch(/^ACCEPTED · −12\.0 dBFS/);
  });

  it('fr_shot_013_no_markers_without_envelope_records', () => {
    expect(candidateMarkers(events, null, ENVELOPE_WINDOW_US)).toEqual([]);
  });
});

describe('FR-SHOT-013 envelope drawing', () => {
  const colors: EnvelopeColors = {
    envelope: 'env',
    noiseFloor: 'floor',
    threshold: 'threshold',
    trigger: 'trigger',
    peakHold: 'peak',
    accepted: 'accepted',
    rejected: 'rejected',
  };

  function recorder() {
    const calls: string[] = [];
    const strokes: string[] = [];
    const context = {
      strokeStyle: '',
      lineWidth: 1,
      clearRect: () => calls.push('clear'),
      beginPath: () => calls.push('begin'),
      moveTo: (x: number, y: number) => calls.push(`move ${x} ${y}`),
      lineTo: (x: number, y: number) => calls.push(`line ${x} ${y}`),
      stroke() {
        strokes.push(this.strokeStyle);
      },
      setLineDash: () => undefined,
    };
    return { context: context as unknown as CanvasRenderingContext2D, calls, strokes };
  }

  it('fr_shot_013_draws_the_envelope_levels_and_candidate_lines', () => {
    const ring = new EnvelopeRing(10);
    ring.push([
      [9_000_000, -80],
      [10_000_000, 0],
    ]);
    const { context, calls, strokes } = recorder();
    const drawn = drawEnvelope(context, {
      points: ring.points(),
      endUs: 10_000_000,
      windowUs: ENVELOPE_WINDOW_US,
      min: -80,
      max: 0,
      width: 500,
      height: 100,
      levels: { noiseFloor: -60, threshold: -30, trigger: -28, peakHold: -12 },
      candidates: [{ key: '1', left: 80, accepted: true, title: '' }],
      colors,
    });
    expect(calls[0]).toBe('clear');
    expect(calls).toContain('move 400 100');
    expect(calls).toContain('line 500 0');
    expect(strokes).toEqual(['env', 'floor', 'threshold', 'trigger', 'peak', 'accepted']);
    expect(drawn).toEqual(['envelope', 'noise_floor', 'threshold', 'trigger', 'peak_hold', 'candidates']);
  });

  it('fr_shot_013_skips_unknown_levels', () => {
    const { context, strokes } = recorder();
    const drawn = drawEnvelope(context, {
      points: [],
      endUs: null,
      windowUs: ENVELOPE_WINDOW_US,
      min: -80,
      max: 0,
      width: 500,
      height: 100,
      levels: { threshold: -30 },
      candidates: [],
      colors,
    });
    expect(strokes).toEqual(['threshold']);
    expect(drawn).toEqual(['threshold']);
  });
});
