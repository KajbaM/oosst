import { describe, expect, it } from 'vitest';
import {
  READINESS_BANNER_ID,
  readinessLine,
  readinessLines,
  sessionRuns,
  topBarIndicator,
  withReadinessLine,
  worstStatus,
  type Readiness,
} from './readiness';

const bytes = (value: number) => `${value} B`;

function readiness(overrides: Partial<Readiness> = {}): Readiness {
  return {
    camera: {
      status: 'ok',
      device_id: 'cam',
      link: 'idle',
      requested_fps: null,
      delivered_fps: null,
      rate_high: false,
    },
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

  it.each([
    [0, 'Calibrated today'],
    [1, 'Calibrated 1 day ago'],
    [2, 'Calibrated 2 days ago'],
  ])('fr_pro_003 tells the age of %i days in correct words', (age_days, text) => {
    const calibration = { status: 'ok' as const, warnings: [], age_days, max_age_days: 14 };
    expect(readinessLines(readiness({ calibration }), bytes).calibration).toBe(text);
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

  it('fr_pro_003 a simulated camera has the calibration of its scenario, without an age', () => {
    const lines = readinessLines(
      readiness({
        calibration: { status: 'ok', warnings: [], age_days: null, max_age_days: 14, simulated: true },
      }),
      bytes,
    );
    expect(lines.calibration).toBe('Ready. The simulated camera needs no calibration.');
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
          rate_high: false,
        },
        microphone: { status: 'fail', device_id: 'mic', link: 'lost' },
        disk: { status: 'fail', free_bytes: 10, min_free_bytes: 1024 },
      }),
      bytes,
    );
    expect(lines.camera).toBe('Only 61 of 100 fps. Lower the frame rate or the exposure.');
    const usb = readinessLines(
      readiness({
        camera: {
          status: 'warn',
          device_id: 'cam',
          link: 'connected',
          requested_fps: 100,
          delivered_fps: 30.1,
          rate_high: false,
          usb_limit: { mode: 'YUYV 640×480 at 100 fps', suggested: 'MJPG 640×480 at 100 fps' },
        },
      }),
      bytes,
    );
    expect(usb.camera).toBe(
      'Only 30 of 100 fps. The USB link is too slow for YUYV 640×480 at 100 fps. Select MJPG 640×480 at 100 fps on the Camera page of Settings.',
    );
    const flicker = readinessLines(
      readiness({
        camera: {
          status: 'warn',
          device_id: 'cam',
          link: 'connected',
          requested_fps: 90,
          delivered_fps: 90,
          rate_high: false,
          flicker: { light_hz: 100, alias_hz: 10, amplitude_pct: 4.96, warn: true },
        },
      }),
      bytes,
    );
    const high = readinessLines(
      readiness({
        camera: {
          status: 'warn',
          device_id: 'cam',
          link: 'connected',
          requested_fps: 60,
          delivered_fps: 120,
          rate_high: true,
        },
      }),
      bytes,
    );
    const fallback = readinessLines(
      readiness({
        camera: {
          status: 'warn',
          device_id: 'cam',
          link: 'connected',
          requested_fps: 30,
          delivered_fps: 30,
          rate_high: false,
          mode_fallback: { saved: 'MJPG 1280×720 at 60 fps', used: 'MJPG 640×480 at 30 fps' },
        },
      }),
      bytes,
    );
    expect(fallback.camera).toBe(
      'The camera does not have its saved mode MJPG 1280×720 at 60 fps now. It uses MJPG 640×480 at 30 fps. Connect it to the former USB port, or select a mode in Settings.',
    );
    expect(high.camera).toBe(
      '120 fps of 60 fps. The camera did not apply the frame rate of the mode. Select the mode again.',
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
          camera: {
            status: 'fail',
            device_id: null,
            link: null,
            requested_fps: null,
            delivered_fps: null,
            rate_high: false,
          },
        }),
        bytes,
      ).camera,
    ).toBe('No camera is selected. Select a camera in Settings.');
  });
});

describe('FR-PRO-003 top-bar readiness indicator', () => {
  const idle = { sessionRuns: false, inputMode: 'simulator' as const, error: false };

  it('fr_pro_003 indicator shows the worst status', () => {
    expect(worstStatus(readiness())).toBe('ok');
    expect(topBarIndicator({ ...idle, readiness: readiness() })).toEqual({
      kind: 'readiness',
      level: 'ok',
      status: 'ok',
      text: 'Ready',
    });
    const check = readiness({
      calibration: { status: 'warn', warnings: [], age_days: 20, max_age_days: 14 },
    });
    expect(worstStatus(check)).toBe('warn');
    expect(topBarIndicator({ ...idle, readiness: check })).toEqual({
      kind: 'readiness',
      level: 'warn',
      status: 'warn',
      text: 'Check',
    });
    const failed = readiness({
      calibration: { status: 'warn', warnings: [], age_days: 20, max_age_days: 14 },
      microphone: { status: 'fail', device_id: null, link: null },
    });
    expect(worstStatus(failed)).toBe('fail');
    expect(topBarIndicator({ ...idle, readiness: failed })).toEqual({
      kind: 'readiness',
      level: 'error',
      status: 'fail',
      text: 'Not ready',
    });
  });

  it('fr_pro_003 indicator before the first answer and after a failed check', () => {
    expect(topBarIndicator({ ...idle, readiness: null })).toEqual({
      kind: 'readiness',
      level: 'unknown',
      status: null,
      text: 'Readiness',
    });
    expect(topBarIndicator({ ...idle, readiness: null, error: true })).toEqual({
      kind: 'readiness',
      level: 'warn',
      status: 'warn',
      text: 'Check',
    });
  });

  it('fr_pro_003 indicator shows the input source while a session runs', () => {
    expect(topBarIndicator({ ...idle, sessionRuns: true, readiness: readiness() })).toEqual({
      kind: 'source',
      text: 'SIMULATOR',
    });
    expect(
      topBarIndicator({ ...idle, sessionRuns: true, inputMode: 'camera', readiness: null, error: true }),
    ).toEqual({ kind: 'source', text: 'CAMERA INPUT' });
  });

  it('fr_pro_003 a session runs until it is ended or recovered', () => {
    expect(sessionRuns({ session_id: null, status: 'idle' })).toBe(false);
    expect(sessionRuns({ session_id: 's', status: 'ended' })).toBe(false);
    expect(sessionRuns({ session_id: 's', status: 'recovered' })).toBe(false);
    expect(sessionRuns({ session_id: 's', status: 'created' })).toBe(true);
    expect(sessionRuns({ session_id: 's', status: 'running' })).toBe(true);
    expect(sessionRuns({ session_id: 's', status: 'paused' })).toBe(true);
  });
});

describe('FR-PRO-003 readiness banner line', () => {
  const failedMicrophone = { status: 'fail' as const, device_id: 'mic', link: 'lost' };
  const noCamera = {
    status: 'fail' as const,
    device_id: null,
    link: null,
    requested_fps: null,
    delivered_fps: null,
    rate_high: false,
  };

  it('fr_pro_003 nfr_usa_005 a device error shows its cause and not only the loss', () => {
    const blocked = 'Windows blocks access to the microphone. Open Settings > Privacy > Microphone.';
    for (const link of ['idle', 'lost']) {
      const microphone = { status: 'fail' as const, device_id: 'mic', link, error: blocked };
      expect(readinessLines(readiness({ microphone }), bytes).microphone).toBe(
        `OOSST cannot use the microphone. ${blocked}`,
      );
    }
    const camera = { ...readiness().camera, status: 'fail' as const, link: 'lost', error: 'It is in use.' };
    expect(readinessLines(readiness({ camera }), bytes).camera).toBe(
      'OOSST cannot use the camera. It is in use.',
    );
    expect(readinessLines(readiness({ camera: { ...camera, error: null } }), bytes).camera).toBe(
      'The camera is lost. Connect it again.',
    );
    // NFR-USA-005: no capture ran, so only the presence tells that the camera is away.
    const away = { ...camera, link: 'idle', error: null, present: false };
    expect(readinessLines(readiness({ camera: away }), bytes).camera).toBe(
      'The camera is lost. Connect it again.',
    );
  });

  it('fr_pro_003 fr_cap_009 an idle microphone is ready, a stopped or missing one is not', () => {
    const line = (microphone: Partial<ReturnType<typeof readiness>['microphone']>) =>
      readinessLines(
        readiness({ microphone: { status: 'ok', device_id: 'auto', link: 'idle', ...microphone } }),
        bytes,
      ).microphone;
    expect(line({ running: false, present: true })).toBe('Selected. It opens when a session starts.');
    expect(line({ status: 'fail', running: false, present: false })).toBe(
      'The microphone is lost. Connect it again.',
    );
    expect(line({ status: 'warn', running: false, present: true, stopped_by_user: true })).toBe(
      'The sound capture is stopped. Start it in Settings.',
    );
    expect(line({ status: 'warn', running: false, present: null })).toBe(
      'The microphone does not deliver sound yet.',
    );
  });

  it('fr_cap_014 the line names the microphone that gives the sound', () => {
    const microphone = { status: 'ok' as const, device_id: 'default', link: 'connected', running: true };
    const line = (name: string | null) =>
      readinessLines(readiness({ microphone: { ...microphone, name } }), bytes).microphone;
    expect(line('Headset')).toBe('Running: Headset');
    expect(line(null)).toBe('Running');
  });

  it('fr_pro_003 one banner line for a failed item', () => {
    expect(readinessLine(readiness({ microphone: failedMicrophone }), bytes)).toEqual({
      item: 'microphone',
      group: 'sound',
      text: 'The microphone is lost. Connect it again.',
    });
    // The first failed item in the order camera, microphone, calibration, disk, and "+N more".
    expect(readinessLine(readiness({ microphone: failedMicrophone, camera: noCamera }), bytes)).toEqual({
      item: 'camera',
      group: 'camera',
      text: 'No camera is selected. Select a camera in Settings. +1 more',
    });
    // A `warn` item gives no line.
    expect(
      readinessLine(
        readiness({ calibration: { status: 'warn', warnings: [], age_days: 20, max_age_days: 14 } }),
        bytes,
      ),
    ).toBeNull();
    expect(readinessLine(readiness(), bytes)).toBeNull();
  });

  it('fr_pro_003 no second Open settings: the line takes the place of the station banner of its group', () => {
    const station = [
      { id: 'version', tone: 'error' as const, text: 'Version mismatch' },
      { id: 'calibration', tone: 'error' as const, text: 'Calibration missing' },
    ];
    const calibration = readinessLine(
      readiness({
        calibration: { status: 'fail', warnings: [{ kind: 'missing' }], age_days: null, max_age_days: 14 },
      }),
      bytes,
    );
    expect(withReadinessLine(station, calibration)).toEqual([
      { id: 'version', tone: 'error', text: 'Version mismatch' },
      {
        id: READINESS_BANNER_ID,
        tone: 'error',
        text: 'No calibration for this target. Run the calibration wizard.',
      },
    ]);
    // A line of another group keeps the station banner.
    const microphone = readinessLine(readiness({ microphone: failedMicrophone }), bytes);
    expect(withReadinessLine(station, microphone).map((banner) => banner.id)).toEqual([
      'version',
      'calibration',
      READINESS_BANNER_ID,
    ]);
    expect(withReadinessLine(station, null)).toEqual(station);
  });
});
