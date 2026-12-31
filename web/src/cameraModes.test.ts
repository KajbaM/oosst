import { describe, expect, it } from 'vitest';
import { changedMode, rateOf } from './cameraModes';
import type { CameraModes, ModeBandwidth } from './types';

const bandwidth = (level: ModeBandwidth['level']): ModeBandwidth => ({
  estimate_mb_s: 1,
  budget_mb_s: 2,
  level,
  suggested: null,
});
const rates = (list: number[], insufficient: number[] = []) =>
  list.map((fps) => ({
    interval_numerator: 1,
    interval_denominator: fps,
    fps,
    bandwidth: bandwidth(insufficient.includes(fps) ? 'insufficient' : 'ok'),
  }));
const modes: CameraModes = {
  id: 'a',
  formats: [
    {
      fourcc: 'MJPG',
      description: 'Motion-JPEG',
      sizes: [
        { width: 1920, height: 1080, frame_rates: rates([30, 60]) },
        { width: 1280, height: 720, frame_rates: rates([30, 60, 120]) },
      ],
    },
    {
      fourcc: 'GREY',
      description: 'Grey',
      sizes: [
        { width: 640, height: 360, frame_rates: rates([30, 120]) },
        { width: 1280, height: 720, frame_rates: rates([10, 30, 60, 120], [60, 120]) },
      ],
    },
    {
      fourcc: 'YUYV',
      description: 'YUYV',
      sizes: [
        { width: 640, height: 480, frame_rates: rates([15, 30]) },
        { width: 320, height: 240, frame_rates: rates([30]) },
        { width: 1280, height: 800, frame_rates: [] },
      ],
    },
  ],
};
const mode = (fourcc: string, width: number, height: number, fps: number) => ({
  fourcc,
  width,
  height,
  interval_numerator: 1,
  interval_denominator: fps,
});

describe('FR-CAP-002 another format or size keeps the rest of the mode', () => {
  it('keeps the frame rate of the camera at another size', () => {
    const next = mode('MJPG', 1920, 1080, 60);
    expect(changedMode(modes, next)).toEqual(next);
  });

  it('takes the highest frame rate when the size does not have the rate', () => {
    expect(changedMode(modes, mode('MJPG', 1920, 1080, 120))).toEqual(mode('MJPG', 1920, 1080, 60));
  });

  it('takes the highest frame rate that the USB link can move', () => {
    expect(changedMode(modes, mode('GREY', 1280, 720, 120))).toEqual(mode('GREY', 1280, 720, 30));
    expect(changedMode(modes, mode('GREY', 1280, 720, 10))).toEqual(mode('GREY', 1280, 720, 10));
  });

  it('takes the nearest size of the other format that has a frame rate', () => {
    expect(changedMode(modes, mode('YUYV', 1280, 720, 30))).toEqual(mode('YUYV', 640, 480, 30));
    expect(changedMode(modes, mode('NV12', 1280, 720, 30))).toBeNull();
  });

  it('finds the frame rate also with another form of the interval', () => {
    const { frame_rates } = modes.formats[0].sizes[0];
    const other = { ...mode('MJPG', 1920, 1080, 600), interval_numerator: 10 };
    expect(rateOf(frame_rates, other)?.fps).toBe(60);
    expect(rateOf(frame_rates, null)).toBeUndefined();
  });
});
