import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { BANNER_RETURN_MS, BannerStack, type Banner } from './Notifications';
import { DiscardToast } from './SessionRuntime';
import type { Snapshot } from './types';

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  vi.useFakeTimers();
  container = document.createElement('div');
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
});

describe('FR-UI-004 banners and toasts', () => {
  const lost: Banner = { id: 'microphone', tone: 'warn', text: 'The microphone does not capture' };
  const show = (banners: Banner[], unknown?: string[]) =>
    act(() => root.render(<BannerStack banners={banners} unknown={unknown} />));
  const wait = (ms: number) => act(() => vi.advanceTimersByTime(ms));
  const visible = () => container.querySelectorAll('[data-banner]').length;
  const hide = () => act(() => container.querySelector<HTMLElement>('.banner-close')?.click());

  it('fr_ui_004_a_hidden_banner_returns_when_its_condition_comes_again', () => {
    show([lost]);
    hide();
    expect(visible()).toBe(0);
    // The condition goes for a short time: the banner stays hidden.
    show([]);
    wait(BANNER_RETURN_MS - 1);
    show([lost]);
    wait(BANNER_RETURN_MS);
    expect(visible()).toBe(0);
    show([]);
    wait(BANNER_RETURN_MS);
    show([lost]);
    expect(visible()).toBe(1);
  });

  it('fr_ui_004_a_view_that_does_not_show_a_banner_keeps_it_hidden', () => {
    show([lost]);
    hide();
    show([], ['microphone']);
    wait(10 * BANNER_RETURN_MS);
    show([lost]);
    expect(visible()).toBe(0);
  });

  it('fr_ses_004_the_discard_toast_counts_down_without_a_state_message', () => {
    const snapshot = { discard_at_us: 70_000_000, now_us: 60_000_000 } as Snapshot;
    act(() => root.render(<DiscardToast snapshot={snapshot} />));
    expect(container.textContent).toContain('10');
    wait(4_000);
    expect(container.textContent).toMatch(/\b6\b/);
    // A `state` message gives the time of the station.
    act(() => root.render(<DiscardToast snapshot={{ ...snapshot, now_us: 67_000_000 }} />));
    expect(container.textContent).toMatch(/\b3\b/);
  });
});
