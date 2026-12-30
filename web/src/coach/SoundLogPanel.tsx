import { useRef, useState } from 'react';
import { reasonLabel } from '../audioDetection';
import { formatDbfs } from '../audioMeter';
import { t } from '../i18n';
import { sessionClock } from '../sessionWords';
import {
  envelopePath,
  fireKindText,
  similarityText,
  soundEventAction,
  soundEventCommand,
  type SoundEventAction,
  type SoundLogEvent,
} from '../soundLog';
import type { CoachPanelProps } from './panels';
import { useOnScreen } from './visibility';

const WAVE_WIDTH = 100;
const WAVE_HEIGHT = 24;

const ACTION_TEXT: Record<
  SoundEventAction,
  {
    text: 'coach.sound.promote' | 'coach.sound.reject' | 'coach.sound.restore';
    label: 'coach.sound.promoteLabel' | 'coach.sound.rejectLabel' | 'coach.sound.restoreLabel';
  }
> = {
  promote: { text: 'coach.sound.promote', label: 'coach.sound.promoteLabel' },
  reject: { text: 'coach.sound.reject', label: 'coach.sound.rejectLabel' },
  restore: { text: 'coach.sound.restore', label: 'coach.sound.restoreLabel' },
};

/** The mini waveform of the envelope. The onset is at the middle line. */
function Waveform({ event }: { event: SoundLogEvent }) {
  if (!event.envelope) return <span className="coach-empty">{t('coach.sound.noWaveform')}</span>;
  return (
    <svg
      className="coach-sound-wave"
      role="img"
      aria-label={t('coach.sound.waveformOf', { id: event.id })}
      viewBox={`0 0 ${WAVE_WIDTH} ${WAVE_HEIGHT}`}
      width={WAVE_WIDTH}
      height={WAVE_HEIGHT}
    >
      <line className="onset" x1={WAVE_WIDTH / 2} x2={WAVE_WIDTH / 2} y1={0} y2={WAVE_HEIGHT} />
      <path d={envelopePath(event.envelope.values, WAVE_WIDTH, WAVE_HEIGHT)} />
    </svg>
  );
}

/**
 * The sound event log panel (FR-COACH-006, docs/13 §5.2): each decision of
 * the session, newest first, with the decision, the reason, the level, the
 * fire kind, the similarity to each taught fire kind and a mini waveform. Promote, Reject and Restore send the
 * commands of docs/09 §5.3, so each control changes the stored session
 * (A11). A role without the command sees no button. The waveforms draw
 * only while the panel is on the screen.
 */
export default function SoundLogPanel({ context }: CoachPanelProps) {
  const host = useRef<HTMLDivElement>(null);
  const onScreen = useOnScreen(host);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<number | null>(null);
  const { soundEvents: events, soundAccess: access, soundSnippets: snippets } = context;

  const run = (action: SoundEventAction, event: SoundLogEvent) => {
    const { name, args } = soundEventCommand(action, event);
    setBusy(event.id);
    setError(null);
    context
      .onSoundCommand(name, args)
      .catch((reason: unknown) =>
        setError(
          t('coach.sound.error', { message: reason instanceof Error ? reason.message : String(reason) }),
        ),
      )
      .finally(() => setBusy(null));
  };

  return (
    <div ref={host} className="coach-sound">
      {error && (
        <p className="calibration-warning" role="alert">
          {error}
        </p>
      )}
      {!onScreen && events.length > 0 && <p className="coach-empty">{t('coach.sound.offScreen')}</p>}
      {events.length === 0 ? (
        <p className="coach-empty">{t('coach.sound.empty')}</p>
      ) : (
        <div className="table-scroll">
          <table aria-label={t('coach.sound.table')}>
            <thead>
              <tr>
                <th>{t('coach.sound.time')}</th>
                <th>{t('coach.sound.decision')}</th>
                <th>{t('coach.sound.reason')}</th>
                <th>{t('coach.sound.level')}</th>
                <th>{t('coach.sound.fireKind')}</th>
                <th>{t('coach.sound.similarity')}</th>
                <th>{t('coach.sound.waveform')}</th>
                <th>{t('coach.sound.action')}</th>
              </tr>
            </thead>
            <tbody>
              {events.map((event) => {
                const action = soundEventAction(event);
                const allowed = action !== null && access[action];
                return (
                  <tr
                    key={event.id}
                    data-event-id={event.id}
                    data-t-us={event.t_us}
                    data-decision={event.decision}
                    data-reason={event.reason ?? ''}
                    data-fire-kind={event.fire_kind ?? ''}
                  >
                    <td>{sessionClock(event.t_us)}</td>
                    <td className={`decision-${event.decision}`}>
                      {t(event.decision === 'accepted' ? 'coach.sound.accepted' : 'coach.sound.rejected')}
                    </td>
                    <td>{event.reason ? reasonLabel(event.reason) : t('coach.sound.none')}</td>
                    <td>
                      {event.level_dbfs === null
                        ? t('coach.sound.none')
                        : t('coach.sound.levelValue', { level: formatDbfs(event.level_dbfs) })}
                    </td>
                    <td>{fireKindText(event)}</td>
                    <td>{similarityText(event)}</td>
                    <td>{onScreen && <Waveform event={event} />}</td>
                    <td>
                      {event.promoted && <span className="promoted">{t('coach.sound.promoted')}</span>}
                      {allowed && (
                        <button
                          type="button"
                          className="text-action"
                          aria-label={t(ACTION_TEXT[action].label, { id: event.id })}
                          disabled={busy === event.id}
                          onClick={() => run(action, event)}
                        >
                          {t(ACTION_TEXT[action].text)}
                        </button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {snippets.capped > 0 && (
        <p className="coach-empty">{t('coach.sound.snippetsCapped', { count: snippets.capped })}</p>
      )}
      {snippets.dropped > 0 && (
        <p className="coach-empty">{t('coach.sound.snippetsDropped', { count: snippets.dropped })}</p>
      )}
    </div>
  );
}
