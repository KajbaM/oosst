import { describe, expect, it } from 'vitest';
import { deviceBanners, lossReason } from './deviceBanners';
import { audioHealth, cameraHealth, type CameraPerformance, type StationDiagnostics } from './diagnostics';
import type { DeviceLinkState } from './types';

const performance: CameraPerformance = {
  running: true,
  elapsed_s: 10,
  captured: 600,
  processed: 600,
  capture_fps: 60,
  processing_fps: 60,
  preview_fps: 15,
  processing_mean_us: 900,
  detections: 600,
  tracker: null,
  driver_gaps: 0,
  pipeline_drops: 0,
  decode_errors: 0,
  preview_errors: 0,
  backpressure_drops: 0,
  preview_superseded: 0,
  rate: {
    requested_fps: 60,
    delivered_fps: 59.9,
    delivered_pct: 99.8,
    warn_pct: 95,
    low: false,
    high: false,
  },
};

function link(status: DeviceLinkState['status'], error: string | null = null, retries = 0): DeviceLinkState {
  return {
    status,
    device_id: 'cam',
    present: status !== 'lost',
    since_unix_ms: 0,
    losses: status === 'lost' ? 1 : 0,
    recoveries: 0,
    retries,
    last_error: error,
    last_detection_ms: status === 'lost' ? 12 : null,
    last_outage_ms: null,
  };
}

function doc(): StationDiagnostics {
  return {
    camera: { selected_device_id: 'cam', performance, link: link('connected') },
    audio: { running: true, link: link('connected') },
  } as StationDiagnostics;
}

describe('FR-CAP-013 damaged frames', () => {
  const damage = { frames: 600, damaged: 162, pct: 27, warn: true, reason: 'x', driver_marked: 0 };

  it('fr_cap_013_the_banner_tells_the_part_and_what_helps', () => {
    const value = doc();
    value.camera.performance = { ...performance, damage };
    expect(deviceBanners(value, false, false)).toEqual([
      {
        id: 'camera-damage',
        tone: 'warn',
        text: '27 % of the camera frames arrive damaged, so the trace has gaps. Use a different USB cable or a USB port on the computer without a hub, or select a lower frame rate on the Camera page of Settings.',
      },
    ]);
    value.camera.performance = { ...performance, damage: { ...damage, pct: 1, warn: false } };
    expect(deviceBanners(value, false, false)).toEqual([]);
  });
});

describe('FR-CAP-016 a computer that is too slow', () => {
  const overload = { frames: 500, dropped: 195, pct: 39, warn: true };

  it('fr_cap_016_the_banner_tells_the_part_and_what_helps', () => {
    const value = doc();
    value.camera.performance = { ...performance, overload };
    expect(deviceBanners(value, false, false)).toEqual([
      {
        id: 'camera-overload',
        tone: 'warn',
        text: 'This computer is too slow for the camera mode: it does not process 39 % of the frames. Select a lower frame rate or a smaller image on the Camera page of Settings, or close other programs.',
      },
    ]);
    expect(deviceBanners(value, false, true)).toEqual([]);
    value.camera.performance = { ...performance, overload: { ...overload, pct: 1, warn: false } };
    expect(deviceBanners(value, false, false)).toEqual([]);
  });

  it('fr_cap_016_the_banner_names_a_mode_that_fits', () => {
    const value = doc();
    const suggested = 'MJPG 640×480 at 50 fps';
    value.camera.performance = { ...performance, overload: { ...overload, suggested } };
    expect(deviceBanners(value, false, false)[0].text).toBe(
      'This computer is too slow for the camera mode: it does not process 39 % of the frames. Select MJPG 640×480 at 50 fps on the Camera page of Settings, or close other programs.',
    );
  });
});

describe('FR-CAP-008 device loss banners', () => {
  it('shows no banner while both devices deliver data', () => {
    expect(deviceBanners(doc(), false, false)).toEqual([]);
  });

  it('NFR-USA-005 shows the camera loss reason and that the station reconnects', () => {
    const value = doc();
    value.camera.link = link('lost', 'Camera disconnected: the device node is gone', 2);
    expect(deviceBanners(value, false, false)).toEqual([
      {
        id: 'camera',
        tone: 'error',
        text: 'Camera lost: Camera disconnected: the device node is gone. Reconnecting (attempt 3)… Pause the session if this takes long.',
      },
    ]);
    expect(cameraHealth(value)).toEqual({
      health: 'error',
      note: 'Camera disconnected: the device node is gone (reconnecting)',
    });
  });

  it('NFR-USA-005 does not repeat the prefix of a microphone loss', () => {
    const value = doc();
    value.audio = {
      running: false,
      error: 'Microphone lost: no audio for 500 ms',
      link: link('lost', 'Microphone lost: no audio for 500 ms'),
    };
    const banners = deviceBanners(value, false, false);
    expect(banners).toHaveLength(1);
    expect(banners[0].text).toBe(
      'Microphone lost: no audio for 500 ms. Reconnecting… The station cannot detect shots.',
    );
    expect(audioHealth(value).health).toBe('error');
    expect(lossReason('Camera lost: no frame for 800 ms', 'Camera lost:')).toBe('no frame for 800 ms');
    expect(lossReason(null, 'Camera lost:')).toBe('');
  });

  it('fr_cap_008 shows no camera banner while a paused session has stopped the capture', () => {
    const value = doc();
    value.camera.performance = { ...performance, running: false, rate: undefined };
    value.camera.link = link('idle');
    expect(deviceBanners(value, true, true)).toEqual([]);
    expect(deviceBanners(value, true, false).map((banner) => banner.id)).toEqual(['camera']);

    value.camera.link = link('lost', 'Camera disconnected: the device node is gone');
    value.audio = { running: false, link: link('lost', 'Microphone lost: no audio for 500 ms') };
    expect(deviceBanners(value, true, true).map((banner) => banner.id)).toEqual(['camera', 'microphone']);
  });

  it('fr_cap_008 a session that opens its camera shows no loss', () => {
    const value = doc();
    value.camera.performance = null;
    value.camera.link = link('idle');
    expect(deviceBanners(value, false, false)).toEqual([]);
    // No frame for three answers, and a failed open.
    expect(deviceBanners(value, true, false).map((banner) => banner.id)).toEqual(['camera']);
    value.camera.link = link('lost', 'The camera is busy.');
    expect(deviceBanners(value, false, false)[0]?.text).toMatch(/^Camera lost: The camera is busy\. /);
  });

  it('fr_cap_008 a reason that is a sentence gives one period', () => {
    const value = doc();
    value.camera.performance = { ...performance, running: true };
    value.audio = { running: false, link: link('lost', 'Windows blocks the microphone. Open Settings.') };
    expect(deviceBanners(value, false, false)[0]?.text).toMatch(
      /^Microphone lost: Windows blocks the microphone\. Open Settings\. Reconnecting/,
    );
  });

  it('fr_cap_009 shows the stopped banner only when the user stopped the capture', () => {
    const value = doc();
    value.camera.performance = { ...performance, running: true };
    // The station opens the microphone for the session.
    value.audio = { running: false, stopped_by_user: false, link: link('idle') };
    expect(deviceBanners(value, false, false)).toEqual([]);
    value.audio = { running: false, stopped_by_user: true, link: link('idle') };
    expect(deviceBanners(value, false, false).map((banner) => banner.text)).toEqual([
      'The sound capture is stopped, so OOSST cannot detect shots. Click Start capture in Settings, Sound.',
    ]);
  });

  it('fr_cap_014 tells that the computer uses another microphone', () => {
    const value = doc();
    const input = { id: 'default', name: 'System default input', reason: 'system_default' };
    const device = { id: 'mic:Headset', name: 'Headset' };
    value.audio.input = { ...input, device, moved_from: null };
    expect(deviceBanners(value, false, false)).toEqual([]);
    value.audio.input = { ...input, device, moved_from: { id: 'mic:USB', name: 'USB microphone' } };
    expect(deviceBanners(value, false, false)).toEqual([
      {
        id: 'microphone-moved',
        tone: 'warn',
        text: 'The computer uses another microphone now: Headset. Before, it used USB microphone. If Headset is not your microphone, select yours in Settings, Sound.',
      },
    ]);
  });

  it('fr_cap_012 shows no frame rate warning while the session is paused', () => {
    const value = doc();
    value.camera.performance = {
      ...performance,
      rate: {
        requested_fps: 50,
        delivered_fps: 25.0,
        delivered_pct: 50,
        warn_pct: 95,
        low: true,
        high: false,
      },
    };
    expect(deviceBanners(value, false, true)).toEqual([]);
  });

  it('warns when the selected camera is disconnected and no capture runs', () => {
    const value = doc();
    value.camera.link = { ...link('idle'), present: false };
    expect(cameraHealth(value)).toEqual({ health: 'warn', note: 'Camera disconnected' });
  });
});

describe('FR-CAP-012 high delivered frame rate', () => {
  it('fr_cap_012 warns when the camera delivers more frames than the mode requests', () => {
    const value = doc();
    value.camera.performance = {
      ...performance,
      rate: {
        requested_fps: 60,
        delivered_fps: 120.0,
        delivered_pct: 200,
        warn_pct: 95,
        low: false,
        high: true,
      },
    };
    expect(deviceBanners(value, false, false)).toEqual([
      {
        id: 'camera-rate',
        tone: 'warn',
        text: 'Camera delivers 120.0 fps, more than the requested 60 fps. The camera did not apply the frame rate of the mode. Select the mode again on the Camera page of Settings.',
      },
    ]);
  });
});

describe('FR-CAP-012 low delivered frame rate', () => {
  it('NFR-USA-005 warns with the delivered and requested rates', () => {
    const value = doc();
    value.camera.performance = {
      ...performance,
      rate: {
        requested_fps: 50,
        delivered_fps: 25.0,
        delivered_pct: 50,
        warn_pct: 95,
        low: true,
        high: false,
      },
    };
    expect(deviceBanners(value, false, false)).toEqual([
      {
        id: 'camera-rate',
        tone: 'warn',
        text: 'Camera delivers 25.0 fps of the requested 50 fps. Turn off auto-exposure priority (Exposure, Dynamic Framerate) or use a shorter exposure.',
      },
    ]);
  });

  it('fr_cap_012 names the mode that needs more than the USB link gives', () => {
    const value = doc();
    value.camera.performance = {
      ...performance,
      rate: {
        requested_fps: 100,
        delivered_fps: 30.0,
        delivered_pct: 30,
        warn_pct: 95,
        low: true,
        high: false,
        usb_limit: { mode: 'YUYV 640×480 at 100 fps', suggested: null },
      },
    };
    expect(deviceBanners(value, false, false).map((banner) => banner.text)).toEqual([
      'Camera delivers 30.0 fps of the requested 100 fps. The USB link is too slow for YUYV 640×480 at 100 fps. Select a mode with MJPG or a lower frame rate on the Camera page of Settings.',
    ]);
  });
});
