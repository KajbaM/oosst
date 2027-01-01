import { expect, it } from 'vitest';
import { directionText, fixed } from './decimalText';

it('nfr_i18n_002_a_value_that_rounds_to_zero_has_no_minus_sign', () => {
  expect(fixed(-0.004, 2)).toBe('0.00');
  expect(fixed(-0, 1)).toBe('0.0');
  expect(fixed(-0.3, 0)).toBe('0');
  expect(fixed(-0.006, 2)).toBe('-0.01');
  expect(fixed(1.25, 1)).toBe((1.25).toFixed(1));
});

it('fr_met_005_a_direction_that_rounds_to_a_full_turn_is_0', () => {
  expect([0, 0.4, 90.5, 359.4, 359.7, 360].map(directionText)).toEqual(['0', '0', '91', '359', '0', '0']);
});
