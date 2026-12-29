import { t } from '../i18n';
import { countdownText, type ReceivedTimer } from '../timerCountdown';
import { useCountdown } from '../useCountdown';

/**
 * The time left in the phase of a lane (FR-HUB-013), as in the timer bar of
 * the station: the countdown, the window of a series and the pause. A phase
 * without a time limit shows a dash.
 */
export default function TimeLeft({ timer, paused }: { timer: ReceivedTimer; paused: boolean }) {
  const view = useCountdown(timer);
  const slot = view?.window ?? null;
  return (
    <>
      <span className="hub-time">
        {view && view.remaining_us !== null ? countdownText(view.remaining_us) : '–'}
      </span>
      {slot && (
        <span className="hub-time-note">
          {t(slot.open ? 'timer.window.closesIn' : 'timer.window.opensIn', {
            time: countdownText(slot.remaining_us),
          })}
        </span>
      )}
      {paused && <span className="hub-time-note">{t('hub.session.paused')}</span>}
    </>
  );
}
