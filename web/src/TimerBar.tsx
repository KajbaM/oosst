import { useSyncExternalStore } from 'react';
import { t } from './i18n';
import { countdownText, liveTimer } from './timerCountdown';
import { useCountdown } from './useCountdown';
import './TimerBar.css';

/**
 * Timer bar (FR-LIVE-005, docs/13 §5.1): the phase label, the countdown
 * (`mm:ss`, tenths under 10 s), the remaining shots of the quota and the
 * window state. The values come from the core timer view; the client only
 * counts down between two views. Distance mode keeps the bar.
 */
export default function TimerBar() {
  const view = useCountdown(useSyncExternalStore(liveTimer.subscribe, liveTimer.get));
  if (!view?.label) return null;
  const label = view.kind === 'target_swap' ? t('timer.targetSwap') : view.label;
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
