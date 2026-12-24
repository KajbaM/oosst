import { describe, expect, it } from 'vitest';
import type { Readiness, ReadinessStatus } from './readiness';
import { missingForCamera } from './SessionInputSource';

const readiness = (
  camera: ReadinessStatus,
  microphone: ReadinessStatus,
  calibration: ReadinessStatus,
  disk: ReadinessStatus = 'ok',
) =>
  ({
    camera: { status: camera },
    microphone: { status: microphone },
    calibration: { status: calibration },
    disk: { status: disk },
  }) as unknown as Readiness;

describe('FR-SES-001 what a camera session needs', () => {
  it('names the failed items in the order of the setup', () => {
    expect(missingForCamera(readiness('fail', 'fail', 'fail'))).toEqual([
      'camera',
      'microphone',
      'calibration',
    ]);
    expect(missingForCamera(readiness('ok', 'ok', 'fail'))).toEqual(['calibration']);
  });

  it('does not name a warning or the disk space', () => {
    expect(missingForCamera(readiness('warn', 'warn', 'warn', 'fail'))).toEqual([]);
  });
});
