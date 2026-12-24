import { useState } from 'react';
import { GraduationCap } from 'lucide-react';
import { requestJson, stationFetch } from './api';
import { TEACH_KINDS, type FireKind, type TaughtFingerprint, type TeachRun } from './audioDetection';
import { t } from './i18n';
import SettingsField from './SettingsField';
import { settingField } from './settingFields';

const UNTAUGHT = settingField('shot.untaught_fire_kind');

interface Props {
  /** The capture runs: a teach run needs the sounds. */
  running: boolean;
  /** The taught fingerprint of each fire kind (`null` = none). */
  fingerprints: Partial<Record<FireKind, TaughtFingerprint | null>>;
  /** The active teach run, or `null`. */
  teach: TeachRun | null;
  /** `shot.untaught_fire_kind` of the effective settings. */
  untaught?: string | null;
  /** Writes `shot.untaught_fire_kind`; without it, the field is not shown. */
  onUntaught?: (kind: string) => void;
  /** Called after a change, so the status poll picks it up. */
  onChanged?: () => void;
  /** The role can teach a shot: the teach routes are `owner` routes (FR-NET-003). */
  canTeach?: boolean;
}

/**
 * "Teach your shots" of the Sound page (FR-SHOT-005, FR-SET-003, docs/13
 * §7.2): the fire kind of a shot before a fingerprint exists, and a teach
 * run for the live and for the dry shot. A teach run keeps the sounds that
 * pass G2 and G3; "Save" trains the fingerprint of the current equipment
 * profile from the last 5 to 10 of them.
 */
export default function ShotTeaching({
  running,
  fingerprints,
  teach,
  untaught,
  onUntaught,
  onChanged,
  canTeach = true,
}: Props) {
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  async function act(run: () => Promise<unknown>, failure: string) {
    setBusy(true);
    try {
      await run();
      setError('');
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : failure);
    } finally {
      setBusy(false);
      onChanged?.();
    }
  }

  const start = (kind: FireKind) =>
    act(
      () =>
        requestJson('/api/v1/audio/fingerprint/teach', {
          method: 'POST',
          body: JSON.stringify({ fire_kind: kind }),
        }),
      t('audioTeach.couldNotStart'),
    );
  const save = () =>
    act(
      () => requestJson('/api/v1/audio/fingerprint/teach/finish', { method: 'POST' }),
      t('audioTeach.couldNotSave'),
    );
  const remove = (path: string, failure: string) =>
    act(async () => {
      const response = await stationFetch(path, { method: 'DELETE' });
      if (!response.ok && response.status !== 404) throw new Error(failure);
    }, failure);

  return (
    <section className="audio-teach" aria-label={t('audioTeach.title')}>
      <h3>
        <GraduationCap size={15} aria-hidden="true" /> {t('audioTeach.title')}
      </h3>
      <p className="audio-teach-hint">{t('audioTeach.hint')}</p>
      {onUntaught && (
        <div className="settings-fields">
          <SettingsField
            field={UNTAUGHT}
            text={untaught ?? ''}
            label={t('audioTeach.untaught')}
            disabled={untaught == null}
            onChange={() => undefined}
            onCommit={onUntaught}
          />
        </div>
      )}
      <ul className="audio-teach-list">
        {TEACH_KINDS.map((kind) => {
          const print = fingerprints[kind] ?? null;
          const active = teach?.fire_kind === kind ? teach : null;
          return (
            <li key={kind} className="audio-teach-row" data-testid={`teach-${kind}`}>
              <span className="audio-teach-name">{t(`audioTeach.kind.${kind}`)}</span>
              {active ? (
                <>
                  <span className="audio-teach-state" role="status">
                    {t('audioTeach.progress', {
                      kind: t(`audioTeach.kind.${kind}`),
                      samples: active.samples,
                      needed: active.needed,
                    })}
                  </span>
                  {canTeach && (
                    <>
                      <button
                        className="button button-primary"
                        disabled={busy || active.samples < active.needed}
                        onClick={() => void save()}
                      >
                        {t('audioTeach.save')}
                      </button>
                      <button
                        className="button button-secondary"
                        disabled={busy}
                        onClick={() =>
                          void remove('/api/v1/audio/fingerprint/teach', t('audioTeach.couldNotCancel'))
                        }
                      >
                        {t('audioTeach.cancel')}
                      </button>
                    </>
                  )}
                </>
              ) : (
                <>
                  <span className="audio-teach-state">
                    {print ? t('audioTeach.taught', { shots: print.shots }) : t('audioTeach.notTaught')}
                  </span>
                  {canTeach && (
                    <button
                      className="button button-secondary"
                      disabled={busy || !running || teach !== null}
                      title={running ? undefined : t('audioTeach.startCaptureFirst')}
                      onClick={() => void start(kind)}
                    >
                      {t(`audioTeach.teach.${kind}`)}
                    </button>
                  )}
                  {canTeach && print && (
                    <button
                      className="button button-secondary"
                      disabled={busy}
                      onClick={() =>
                        void remove(`/api/v1/audio/fingerprint/${kind}`, t('audioTeach.couldNotForget'))
                      }
                    >
                      {t('audioTeach.forget')}
                    </button>
                  )}
                </>
              )}
            </li>
          );
        })}
      </ul>
      {!canTeach && <p className="audio-teach-hint">{t('audioTeach.ownerOnly')}</p>}
      {canTeach && !running && <p className="audio-teach-hint">{t('audioTeach.startCaptureFirst')}</p>}
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
