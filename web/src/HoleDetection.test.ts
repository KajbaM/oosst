import { describe, expect, it } from 'vitest';
import { holeLines } from './HoleDetection';
import type { HoleResult, Shot } from './types';

const shots = [{ id: 4, number: 5, display_number: 3, kind: 'match', status: 'valid' }] as unknown as Shot[];
const result = (extra: Partial<HoleResult>): HoleResult => ({
  shot_id: 4,
  status: 'used',
  hole_mm: [2, 1],
  delta_mm: [2.14, -0.42],
  confidence: 0.9,
  holes: 1,
  needed: 3,
  step_mm: null,
  ...extra,
});

describe('FR-CAL-013 hole detection card', () => {
  it('shows the hole of the last shot and the holes that the zero still needs', () => {
    expect(holeLines({ counts: { used: 1 }, steps: 0, last: result({}) }, shots)).toEqual([
      'Shot 3: the hole is 2.1 mm right and 0.4 mm down from the shot marker.',
      '1 of 3 holes for the next zero change.',
    ]);
  });

  it('shows the zero step', () => {
    const last = result({ holes: 3, step_mm: [-1.04, 0.26] });
    expect(holeLines({ counts: { used: 3 }, steps: 1, last }, shots)[1]).toBe(
      'The zero moved 1.0 mm left and 0.3 mm up.',
    );
  });

  it('A10 shows why a hole was not used, and the number for each reason', () => {
    const last = result({ status: 'low_confidence', holes: 3 });
    const counts = { used: 3, low_confidence: 2, next_shot: 1 };
    expect(holeLines({ counts, steps: 1, last }, shots)).toEqual([
      'Shot 3: the zero does not use the hole (hole not clear).',
      'Not used: hole not clear 2, next shot too early 1',
    ]);
    const stopped = result({ status: 'not_watched', holes: 3 });
    expect(holeLines({ counts: { not_watched: 1 }, steps: 0, last: stopped }, shots)).toEqual([
      'Shot 3: the zero does not use the hole (detection stopped, or no calibration).',
      'Not used: detection stopped, or no calibration 1',
    ]);
  });
});
