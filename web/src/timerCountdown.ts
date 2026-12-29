import type { TimerView } from './types';

/** Checks a timer view from a message of the station. */
export function isTimerView(value: unknown): value is TimerView {
  return typeof value === 'object' && value !== null && 'timer_running' in value && 'remaining_us' in value;
}

const pad = (value: number) => String(value).padStart(2, '0');

/**
 * Countdown text of the timer bar (FR-LIVE-005, docs/13 §5.1): `mm:ss` at
 * 10 s or more, `ss.t` with tenths under 10 s. The value is truncated, so
 * the countdown never shows more time than is left.
 */
export function countdownText(remainingUs: number): string {
  const us = Math.max(0, remainingUs);
  if (us < 10_000_000) {
    const tenths = Math.floor(us / 100_000);
    return `${pad(Math.floor(tenths / 10))}.${tenths % 10}`;
  }
  const seconds = Math.floor(us / 1_000_000);
  return `${pad(Math.floor(seconds / 60))}:${pad(seconds % 60)}`;
}

/**
 * The core timer view advanced by the client time since it arrived. The
 * station sends the view 4 times per second; between two views the client
 * counts down so the tenths change smoothly. A stopped timer does not move.
 * The client never goes below 0 and never changes the window state: the
 * next view from the station does that.
 */
export function advanceTimer(view: TimerView, sinceMs: number): TimerView {
  if (!view.timer_running) return view;
  const advanceUs = Math.max(0, sinceMs) * 1000;
  const less = (us: number) => Math.max(0, us - advanceUs);
  return {
    ...view,
    remaining_us: view.remaining_us === null ? null : less(view.remaining_us),
    window: view.window ? { ...view.window, remaining_us: less(view.window.remaining_us) } : view.window,
  };
}

/** The latest core timer view and the client time when it arrived. */
export interface ReceivedTimer {
  view: TimerView | null;
  /** `performance.now()` when the view arrived. */
  receivedMs: number;
}

let received: ReceivedTimer = { view: null, receivedMs: 0 };
const listeners = new Set<() => void>();

/**
 * Store of the live timer view (FR-LIVE-005). The `timer` channel sends a
 * view 4 times per second. Only the timer bar subscribes, so a new view
 * does not render the whole live view again.
 */
export const liveTimer = {
  set(view: TimerView | null | undefined): void {
    received = { view: view ?? null, receivedMs: performance.now() };
    for (const listener of listeners) listener();
  },
  get(): ReceivedTimer {
    return received;
  },
  subscribe(listener: () => void): () => void {
    listeners.add(listener);
    return () => listeners.delete(listener);
  },
};
