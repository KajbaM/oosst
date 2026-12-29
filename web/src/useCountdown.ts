import { useEffect, useState } from 'react';
import { advanceTimer, type ReceivedTimer } from './timerCountdown';
import type { TimerView } from './types';

/**
 * The timer view now (FR-LIVE-005, FR-HUB-013): the last view of the
 * station, counted down with the client time since it arrived. The
 * component renders again every 100 ms while a running timer has a time to
 * show.
 */
export function useCountdown({ view, receivedMs }: ReceivedTimer): TimerView | null {
  const [nowMs, setNowMs] = useState(receivedMs);
  const counting = Boolean(view?.timer_running && (view.remaining_us !== null || view.window));
  useEffect(() => {
    if (!counting) return undefined;
    const id = window.setInterval(() => setNowMs(performance.now()), 100);
    return () => window.clearInterval(id);
  }, [counting]);
  return view && advanceTimer(view, nowMs - receivedMs);
}
