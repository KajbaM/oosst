import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { innerTenRadius, NUMBER_MIN, ringNumbers } from './ringNumbers';
import type { Target } from './types';

const load = (id: string) => JSON.parse(readFileSync(`../data/targets/${id}.json`, 'utf8')) as Target;
const pistol = load('issf_10m_air_pistol');
const scores = (target: Target, scale: number, innerTen = true) => [
  ...new Set(ringNumbers(target, scale, innerTen).map((number) => number.score)),
];

describe('FR-LIVE-001 ring numbers and inner ten ring', () => {
  it('fr_live_001_numbers_1_to_9_are_in_the_middle_of_their_bands', () => {
    const numbers = ringNumbers(pistol, 4, true);
    expect(scores(pistol, 4)).toEqual([9, 8, 7, 6, 5, 4, 3, 2, 1]);
    // Ring 6 of the 10 m air pistol: diameters 59.5 and 75.5 mm, so 33.75 mm × 4.
    const six = numbers.filter((number) => number.score === 6);
    expect(six.map(({ x, y }) => [x, y])).toEqual([
      [0, -135],
      [0, 135],
      [-135, 0],
      [135, 0],
    ]);
    // The black covers the rings 7 to 10.
    expect(six.every((number) => !number.onBlack)).toBe(true);
    expect(numbers.filter((number) => number.score === 7).every((number) => number.onBlack)).toBe(true);
  });

  it('fr_live_001_the_10_shows_only_when_there_is_space', () => {
    // Between the inner ten (2.5 mm) and the ten (5.75 mm) are 3.25 mm.
    expect(scores(pistol, 7)).not.toContain(10);
    expect(scores(pistol, 12)).toContain(10);
    // Without the inner ten ring, the 10 has the whole disc.
    expect(scores(pistol, 6, false)).toContain(10);
  });

  it('fr_live_001_a_number_without_space_does_not_show', () => {
    expect(ringNumbers(pistol, 1, true)).toEqual([]);
    for (const number of ringNumbers(pistol, 3, true)) expect(number.size).toBeGreaterThanOrEqual(NUMBER_MIN);
  });

  it('fr_live_001_a_number_does_not_cross_the_edge_of_the_black', () => {
    // 50 m rifle: the black (112.4 mm) ends in the band of ring 3 (106.4 to 122.4 mm).
    const [three] = ringNumbers(load('issf_50m_rifle'), 5, true).filter((number) => number.score === 3);
    expect(three.onBlack).toBe(false);
    expect(Math.abs(three.y) - three.size / 2).toBeGreaterThan((112.4 / 2) * 5);
  });

  it('fr_live_001_aiming_lines_keep_the_horizontal_axis_free', () => {
    const numbers = ringNumbers(load('issf_25m_rapid_fire_pistol'), 1, true);
    expect(numbers.length).toBeGreaterThan(0);
    expect(numbers.every((number) => number.x === 0)).toBe(true);
  });

  it('fr_live_001_inner_ten_ring_comes_from_the_definition', () => {
    expect(innerTenRadius(pistol)).toBe(2.5);
    expect(innerTenRadius(load('issf_25m_precision_pistol'))).toBe(12.5);
    // The inner ten of the air rifle is the 10 dot itself.
    expect(innerTenRadius(load('issf_10m_air_rifle'))).toBeNull();
    expect(innerTenRadius({ ...pistol, inner_ten: { rule: 'none', reference_diameter_mm: 5 } })).toBeNull();
  });
});
