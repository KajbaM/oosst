import { describe, expect, it } from 'vitest';
import { readinessLines, type Readiness } from './readiness';

const bytes = (value: number) => `${value} B`;

function readiness(overrides: Partial<Readiness> = {}): Readiness {
  return {
    camera: { status: 'ok', device_id: 'cam', link: 'idle', requested_fps: null, delivered_fps: null },
    microphone: { status: 'ok', device_id: 'mic', link: 'connected' },
    calibration: { status: 'ok', warnings: [], age_days: 3, max_age_days: 14 },
    disk: { status: 'ok', free_bytes: 2048, min_free_bytes: 1024 },
    ...overrides,
  };
}

describe('FR-PRO-003 FR-CAL-016 readiness lines', () => {
  it('fr_pro_003 shows a ready station', () => {
    expect(readinessLines(readiness(), bytes)).toEqual({
      camera: 'Selected',
      microphone: 'Running',
      calibration: 'Calibrated 3 days ago',
      disk: '2048 B free',
    });
  });

  it('fr_cal_016 lists each calibration warning with its next step', () => {
    const lines = readinessLines(
      readiness({
        calibration: {
          status: 'warn',
          warnings: [{ kind: 'old', age_days: 20 }, { kind: 'scale_not_locked' }],
          age_days: 20,
          max_age_days: 14,
        },
      }),
      bytes,
    );
    expect(lines.calibration).toBe(
      'The calibration is 20 days old (more than 14). Check it with the calibration wizard. ' +
        'The scale is not locked. Lock it in the calibration wizard.',
    );
    const changed = readinessLines(
      readiness({
        calibration: {
          status: 'fail',
          warnings: [{ kind: 'target_changed' }],
          age_days: null,
          max_age_days: 14,
        },
      }),
      bytes,
    );
    expect(changed.calibration).toContain('calibrated for another target');
  });

  it('fr_pro_003 shows lost devices, a low frame rate and low disk space', () => {
    const lines = readinessLines(
      readiness({
        camera: {
          status: 'warn',
          device_id: 'cam',
          link: 'connected',
          requested_fps: 100,
          delivered_fps: 61.4,
        },
        microphone: { status: 'fail', device_id: 'mic', link: 'lost' },
        disk: { status: 'fail', free_bytes: 10, min_free_bytes: 1024 },
      }),
      bytes,
    );
    expect(lines.camera).toBe('Only 61 of 100 fps. Lower the frame rate or the exposure.');
    const flicker = readinessLines(
      readiness({
        camera: {
          status: 'warn',
          device_id: 'cam',
          link: 'connected',
          requested_fps: 90,
          delivered_fps: 90,
          flicker: { light_hz: 100, alias_hz: 10, amplitude_pct: 4.96, warn: true },
        },
      }),
      bytes,
    );
    expect(flicker.camera).toBe(
      'The light flickers at 100 Hz (5.0 % brightness change). Use flicker-free light, or set Power Line Frequency in the camera controls.',
    );
    expect(lines.microphone).toBe('The microphone is lost. Connect it again.');
    expect(lines.disk).toBe(
      'Only 10 B free (minimum 1024 B). Free some space or export and delete old sessions.',
    );
    expect(
      readinessLines(
        readiness({
          camera: { status: 'fail', device_id: null, link: null, requested_fps: null, delivered_fps: null },
        }),
        bytes,
      ).camera,
    ).toBe('No camera is selected. Select a camera in Settings.');
  });
});
