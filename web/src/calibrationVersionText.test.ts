import { expect, test } from 'vitest';
import { calibrationVersionText } from './calibrationVersionText';

test('FR-CAL-010 the summary of a calibration version has two decimals at most', () => {
  const text = (roll_deg: number, zero_mm: [number, number]) =>
    calibrationVersionText({
      created_utc: '2026-12-24T08:00:00Z',
      reason: 'import',
      params: { orientation: { rotate: 90 }, roll_deg, zero_mm },
    });
  expect(text(0.123456, [1.666008023658117, -4.972439800284704])).toContain(
    'import · rotation 90° · roll 0.12° · zero 1.67, -4.97 mm',
  );
  expect(text(5, [0, -0.001])).toContain('roll 5° · zero 0, 0 mm');
});
