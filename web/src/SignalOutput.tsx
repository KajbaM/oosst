import { useEffect, useSyncExternalStore } from 'react';
import type { Role } from './access';
import { hasMessage, t } from './i18n';
import { signalOutput } from './cueOutput';
import {
  SIGNAL_CHOICES,
  defaultSignalChoice,
  storedSignalChoiceCodec,
  type SignalChoice,
} from './signalChoice';
import { useViewSetting } from './viewSettings';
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
 * The signal choice of this client, and its setter. The App applies the
 * choice for all views, because the cues also come while the Live view is
 * closed, for example on the Coach page. A stored choice applies; without
 * one, the default of the role applies (docs/12 §3.3).
 */
export function useSignalChoice(role: Role | null): [SignalChoice, (choice: SignalChoice) => void] {
  const [stored, setStored] = useViewSetting<SignalChoice | null>(
    'live',
    'signals',
    storedSignalChoiceCodec,
    null,
  );
  const choice = stored ?? defaultSignalChoice(role);
  useEffect(() => signalOutput.setChoice(choice), [choice]);
  return [choice, setStored];
}

/**
 * Signal output on the live view (FR-MOD-004, ADR-015): the signal choice
 * of this client (view setting `live.signals`), the light frame and the
 * label at the cue time, the "Turn on sound" button until the first user
 * gesture, and the count of cues not played (A10). A hidden list gives the
 * scheduled cue times and outputs to tests on the station clock and the
 * wall clock.
 */
export default function SignalOutput({
  active,
  choice,
  onChoice,
}: {
  active: boolean;
  choice: SignalChoice;
  onChoice: (choice: SignalChoice) => void;
}) {
  const { light, label, sound, notPlayed, scheduled } = useSyncExternalStore(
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
      {label && (
        <div className="signal-label" data-testid="signal-label" role="status">
          {label.text}
        </div>
      )}
      <select
        className="signal-choice"
        aria-label={t('signals.choice')}
        data-setting-key="display.signals"
        title={t('signals.choice')}
        value={choice}
        onChange={(event) => onChoice(event.target.value as SignalChoice)}
      >
        {SIGNAL_CHOICES.map((option) => (
          <option key={option} value={option}>
            {t(`signals.choice.${option}`)}
          </option>
        ))}
      </select>
      {/* The button keeps its place after the first gesture, so the live view does not move. */}
      {active && choice === 'play' && sound !== 'unavailable' && (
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
            data-output={entry.output ?? ''}
          />
        ))}
      </ol>
    </>
  );
}
