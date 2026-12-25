import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import CameraPreview from './CameraPreview';
import { frameSizeOf } from './previewOrientation';
import type { CameraSettingsSnapshot } from './types';

const current = {
  profile: { id: 'profile-1' },
  version: {
    id: 'version-3',
    created_utc: '2026-11-18T08:00:00Z',
    reason: 'manual',
    params: { orientation: { rotate: 90, mirror_h: true, mirror_v: false }, roll_deg: 1.5, zero_mm: [0, 0] },
  },
};

describe('FR-COACH-002 camera preview orientation (docs/10 §3)', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
    host = document.createElement('div');
    document.body.append(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    vi.unstubAllGlobals();
  });

  const oriented = () => host.querySelector<HTMLElement>('.camera-preview-oriented')?.style.transform;
  // The transform as the DOM serializes it: jsdom writes `scale(1, 1)` as
  // `scale(1)`. The exact strings are in previewOrientation.test.ts.
  const serialized = (transform: string) => {
    const probe = document.createElement('div');
    probe.style.transform = transform;
    return probe.style.transform;
  };

  it('fr_coach_002_preview_applies_the_calibration_orientation', async () => {
    const calibrations = vi.fn(async (..._: unknown[]) => new Response(JSON.stringify(current)));
    const fetchMock = (path: string, init: RequestInit) =>
      path.includes('/preview?') ? new Promise<Response>(() => undefined) : calibrations(path, init);
    vi.stubGlobal('fetch', fetchMock);
    const props = {
      deviceId: 'cam',
      debugView: 'raw' as const,
      targetId: 'issf_10m_air_pistol',
      alt: 'frame',
    };
    // Without an orientation, the preview reads the current calibration version.
    await act(async () => {
      root.render(createElement(CameraPreview, { ...props, frameSize: { width: 160, height: 120 } }));
    });
    expect(calibrations).toHaveBeenCalledWith(
      '/api/v1/calibration-profiles/current?target_id=issf_10m_air_pistol',
      { headers: {}, signal: expect.any(AbortSignal) },
    );
    // Mirror first, then the quarter turn and the roll; the quarter turn fits 120 / 160.
    expect(oriented()).toBe(serialized('rotate(91.5deg) scale(-0.75, 0.75)'));
    // Camera settings gives its orientation: the preview uses it and reads nothing.
    calibrations.mockClear();
    await act(async () => {
      root.render(
        createElement(CameraPreview, {
          ...props,
          orientation: { rotate: 180, mirror_h: false, mirror_v: false, roll_deg: 0 },
          frameSize: { width: 160, height: 120 },
        }),
      );
    });
    expect(calibrations).not.toHaveBeenCalled();
    expect(oriented()).toBe(serialized('rotate(180deg) scale(1, 1)'));
  });

  it('nfr_usa_005_a_preview_without_a_picture_gives_the_reason_of_the_station', async () => {
    const denied = 'Cannot open /dev/video0: permission denied.';
    const body = JSON.stringify({ error: { code: 'unavailable', message: denied } });
    const fetchMock = vi.fn(async (_: string, _init: RequestInit) => new Response(body, { status: 503 }));
    vi.stubGlobal('fetch', fetchMock);
    const reasons: string[] = [];
    const props = {
      deviceId: 'cam',
      debugView: 'raw' as const,
      targetId: 'issf_10m_air_pistol',
      alt: 'frame',
      orientation: null,
      onError: (reason: string) => reasons.push(reason),
    };
    await act(async () => {
      root.render(createElement(CameraPreview, props));
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(reasons).toEqual([denied]);
    expect(fetchMock.mock.calls[0][0]).toMatch(
      /^\/api\/v1\/devices\/cameras\/cam\/preview\?.*framing=length$/,
    );

    // Another camera has its own stream, and the former one ends.
    await act(async () => root.render(createElement(CameraPreview, { ...props, deviceId: 'other' })));
    expect(fetchMock.mock.calls.map((call) => call[1].signal?.aborted)).toEqual([true, false]);
  });

  it('fr_coach_002_frame_size_comes_from_the_mode_or_the_calibration', () => {
    const settings = {
      modes: {
        cam: { fourcc: 'GREY', width: 160, height: 120, interval_numerator: 1, interval_denominator: 25 },
      },
      calibrations: { 'other|issf_10m_air_pistol': { image_width: 640, image_height: 480 } },
    } as unknown as CameraSettingsSnapshot;
    expect(frameSizeOf(settings, 'cam', 'issf_10m_air_pistol')).toEqual({ width: 160, height: 120 });
    expect(frameSizeOf(settings, 'other', 'issf_10m_air_pistol')).toEqual({ width: 640, height: 480 });
    expect(frameSizeOf(settings, 'none', 'issf_10m_air_pistol')).toBeNull();
    expect(frameSizeOf(null, 'cam', 'issf_10m_air_pistol')).toBeNull();
  });
});
