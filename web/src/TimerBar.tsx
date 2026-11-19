import { useEffect, useState, useSyncExternalStore } from 'react';
import { t } from './i18n';
import { advanceTimer, countdownText, liveTimer } from './timerCountdown';
import './TimerBar.css';

/**
 * Timer bar (FR-LIVE-005, docs/13 §5.1): the phase label, the countdown
 * (`mm:ss`, tenths under 10 s), the remaining shots of the quota and the
 * window state. The values come from the core timer view; the client only
 * counts down between two views. Distance mode keeps the bar.
 */
export default function TimerBar() {
  const { view: timer, receivedMs } = useSyncExternalStore(liveTimer.subscribe, liveTimer.get);
  const [nowMs, setNowMs] = useState(receivedMs);
  // Count down only while a running timer has a time to show.
  const counting = Boolean(timer?.timer_running && (timer.remaining_us !== null || timer.window));
  useEffect(() => {
    if (!counting) return;
    const id = window.setInterval(() => setNowMs(performance.now()), 100);
    return () => window.clearInterval(id);
  }, [counting]);
  if (!timer?.label) return null;
  const view = advanceTimer(timer, nowMs - receivedMs);
  const label = timer.kind === 'target_swap' ? t('timer.targetSwap') : timer.label;
  const slot = view.window ?? null;
  const windowState = slot ? (slot.open ? 'open' : 'closed') : 'none';
  return (
    <div className="timer-bar" role="timer" aria-label={t('timer.label')} data-window={windowState}>
      <span className="timer-phase" data-testid="timer-phase">
        {label}
      </span>
      {view.remaining_us !== null && (
        <span className="timer-countdown" data-testid="timer-countdown">
          {countdownText(view.remaining_us)}
        </span>
      )}
      {view.shots_left != null && (
        <span className="timer-shots" data-testid="timer-shots">
          {t('timer.shotsLeft', { count: view.shots_left })}
        </span>
      )}
      {slot && (
        <span className={`timer-window window-${windowState}`} data-testid="timer-window">
          {t(slot.open ? 'timer.window.closesIn' : 'timer.window.opensIn', {
            time: countdownText(slot.remaining_us),
          })}
        </span>
      )}
    </div>
  );
}
