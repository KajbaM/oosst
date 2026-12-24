import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import LiveFocusMeter, { FOCUS_POLL_MS, FocusMeter } from './FocusMeter';
import type { CameraPerformance } from './types';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

type Quality = NonNullable<CameraPerformance['image_quality']>;

const quality = (focus: number, sharp: boolean): Quality => ({
  edge_width_px: 128 / focus,
  focus_pct: focus,
  focus_target_pct: 64,
  contrast: 0.7,
  blur_mm: 0.05,
  sharp,
  contrast_ok: true,
  exposure_ok: true,
});

describe('FR-CAL-003 focus bar', () => {
  let container: HTMLDivElement;
  let root: Root;
  const show = (value: Quality | null) => act(() => root.render(<FocusMeter quality={value} />));
  const meter = () => container.querySelector('[role="meter"]')!;
  const left = (name: string) => container.querySelector<HTMLElement>(`.focus-meter-${name}`)?.style.left;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  it('keeps the best value until the user resets it', () => {
    show(quality(20, false));
    show(quality(80, true));
    expect(container.querySelector('[role="status"]')?.textContent).toBe('The image is sharp.');
    show(quality(50, false));
    expect(meter().getAttribute('aria-valuenow')).toBe('50');
    expect(container.querySelector<HTMLElement>('.focus-meter-value')?.style.width).toBe('50%');
    expect(left('best')).toBe('80%');
    expect(left('target')).toBe('64%');
    expect(container.querySelector('[role="status"]')?.textContent).toContain('Turn the focus ring');
    act(() => container.querySelector('button')!.click());
    expect(left('best')).toBe('50%');
  });

  it('says that the disc is not found and keeps the best value', () => {
    show(null);
    expect(container.querySelector('button')!.disabled).toBe(true);
    expect(container.querySelector('[role="status"]')?.textContent).toContain('does not find the black disc');
    show(quality(70, true));
    show(null);
    expect(meter().getAttribute('aria-valuetext')).toContain('does not find the black disc');
    expect(container.querySelector('.focus-meter-value')).toBeNull();
    expect(left('best')).toBe('70%');
  });

  it('starts without a best value after the camera starts again, not after a failed read', async () => {
    vi.useFakeTimers();
    let answer: object | null = { run: 1, image_quality: quality(90, true) };
    vi.stubGlobal(
      'fetch',
      vi.fn(() =>
        answer ? Promise.resolve(new Response(JSON.stringify(answer))) : Promise.reject(new Error('offline')),
      ),
    );
    const poll = () => act(() => vi.advanceTimersByTimeAsync(FOCUS_POLL_MS + 1));
    try {
      await act(async () => root.render(<LiveFocusMeter deviceId="cam" />));
      await poll();
      expect(left('best')).toBe('90%');
      answer = null;
      await poll();
      answer = { run: 1, image_quality: quality(40, false) };
      await poll();
      expect(left('best')).toBe('90%');
      answer = { run: 2, image_quality: quality(30, false) };
      await poll();
      expect(left('best')).toBe('30%');
    } finally {
      vi.useRealTimers();
      vi.unstubAllGlobals();
    }
  });
});
