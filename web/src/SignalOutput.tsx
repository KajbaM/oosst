import { useEffect, useSyncExternalStore } from 'react';
import { hasMessage, t } from './i18n';
import { signalOutput } from './cueOutput';
import './SignalOutput.css';

/** The reasons of the cues not played, as one line of text. */
function reasonsText(reasons: Record<string, number | undefined>): string {
  return Object.entries(reasons)
    .map(([reason, count]) => {
      const key = `signals.reason.${reason}`;
      return `${hasMessage(key) ? t(key) : reason}: ${count ?? 0}`;
    })
    .join(' · ');
}

/**
 * Signal output on the live view (FR-MOD-004, ADR-015): the light frame at
 * the cue time, the "Turn on sound" button until the first user gesture,
 * and the count of cues not played (A10). A hidden list gives the
 * scheduled cue times to tests on the station clock and the wall clock.
 */
export default function SignalOutput({ active }: { active: boolean }) {
  const { light, sound, notPlayed, scheduled } = useSyncExternalStore(
    signalOutput.subscribe,
    signalOutput.get,
  );
  // The autoplay rule: the first click, touch or key press turns the sound on.
  useEffect(() => {
    if (sound !== 'off') return;
    const turnOn = () => void signalOutput.turnOnSound();
    document.addEventListener('pointerdown', turnOn);
    document.addEventListener('keydown', turnOn);
    return () => {
      document.removeEventListener('pointerdown', turnOn);
      document.removeEventListener('keydown', turnOn);
    };
  }, [sound]);
  return (
    <>
      {light && (
        <div
          className={`light-frame light-${light.colour}`}
          data-testid="light-frame"
          data-colour={light.colour}
          aria-hidden="true"
        />
      )}
      {/* The button keeps its place after the first gesture, so the live view does not move. */}
      {active && sound !== 'unavailable' && (
        <button
          className={sound === 'off' ? 'button sound-button' : 'button sound-button sound-on'}
          onClick={() => void signalOutput.turnOnSound()}
          disabled={sound !== 'off'}
        >
          {t('signals.turnOnSound')}
        </button>
      )}
      {notPlayed.total > 0 && (
        <span
          className="signals-not-played"
          data-testid="cues-not-played"
          title={reasonsText(notPlayed.reasons)}
        >
          {t('signals.notPlayed', { count: notPlayed.total })}
        </span>
      )}
      <ol hidden data-testid="cue-schedule">
        {scheduled.map((entry) => (
          <li
            key={entry.key}
            data-key={entry.key}
            data-station-us={entry.stationUs === null ? '' : Math.round(entry.stationUs)}
            data-epoch-ms={(performance.timeOrigin + entry.atMs).toFixed(3)}
          />
        ))}
      </ol>
    </>
  );
}
