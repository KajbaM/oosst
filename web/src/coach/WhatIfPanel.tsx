import { useEffect, useMemo, useState } from 'react';
import { changeSettings, requestJson } from '../api';
import { parseField, reasonLabel } from '../audioDetection';
import { formatDbfs } from '../audioMeter';
import { t } from '../i18n';
import { noteTime } from '../notes';
import {
  decisionChanged,
  parseWhatIf,
  WHAT_IF_PATH,
  whatIfFields,
  whatIfPatch,
  type WhatIfDecision,
  type WhatIfRow,
} from '../whatIf';
import { useLatest } from '../useLatest';
import type { CoachPanelProps } from './panels';

const SETTINGS_PATH = '/api/v1/settings/app';

interface AudioSettingsDoc {
  settings: { audio: Record<string, unknown> };
}

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function Decision({ value }: { value: WhatIfDecision }) {
  return (
    <span className={`decision-${value.decision}`}>
      {t(value.decision === 'accepted' ? 'coach.sound.accepted' : 'coach.sound.rejected')}
      {value.reason && ` (${reasonLabel(value.reason)})`}
    </span>
  );
}

/**
 * The what-if panel (FR-SHOT-012, docs/09 §5.3). The user edits gate
 * values, and Run replays the recorded sound events of the session with
 * them in the session actor. The table shows the old and the new decision
 * of each event. The settings do not change until the user presses Apply.
 * Apply sends the same patch through the settings API. A role without the
 * settings routes sees no control.
 */
export default function WhatIfPanel({ context }: CoachPanelProps) {
  const fields = useMemo(() => whatIfFields(), []);
  const [current, setCurrent] = useState<Record<string, unknown> | null>(null);
  const [texts, setTexts] = useState<Record<string, string>>({});
  const [rows, setRows] = useState<WhatIfRow[] | null>(null);
  /** The patch of the last run. Apply sends it. */
  const [tested, setTested] = useState<Record<string, unknown> | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [applied, setApplied] = useState(false);
  const { whatIfAccess: access, snapshot } = context;
  const sessionId = snapshot.session_id;
  const shownSession = useLatest(sessionId);

  useEffect(() => {
    if (!access) return;
    let active = true;
    requestJson<AudioSettingsDoc>(SETTINGS_PATH)
      .then((result) => {
        if (!active) return;
        const audio = result.settings.audio;
        setCurrent(audio);
        setTexts(Object.fromEntries(fields.map((field) => [field.key, String(audio[field.key] ?? '')])));
      })
      .catch((reason: unknown) => {
        if (active) setError(t('coach.whatif.error', { message: message(reason) }));
      });
    return () => {
      active = false;
    };
  }, [access, fields]);

  // A new session has other events: the old result does not apply.
  useEffect(() => {
    setRows(null);
    setTested(null);
  }, [sessionId]);

  const values: Record<string, number> | null = useMemo(() => {
    const parsed: Record<string, number> = {};
    for (const field of fields) {
      const value = parseField(texts[field.key] ?? '', field);
      if (value === null) return null;
      parsed[field.key] = value;
    }
    return parsed;
  }, [fields, texts]);
  const patch = values && current ? whatIfPatch(values, current) : null;
  const canApply =
    tested !== null &&
    patch !== null &&
    Object.keys(tested).length > 0 &&
    JSON.stringify(patch) === JSON.stringify(tested);

  const run = () => {
    if (!patch) return;
    setBusy(true);
    setError(null);
    setApplied(false);
    requestJson<unknown>(WHAT_IF_PATH, { method: 'POST', body: JSON.stringify(patch) })
      .then((body) => {
        // The events of a former session are not the events of this one.
        if (shownSession.current !== sessionId) return;
        setRows(parseWhatIf(body));
        setTested(patch);
      })
      .catch((reason: unknown) => setError(t('coach.whatif.error', { message: message(reason) })))
      .finally(() => setBusy(false));
  };

  const apply = () => {
    if (!tested) return;
    setBusy(true);
    setError(null);
    changeSettings<AudioSettingsDoc>(SETTINGS_PATH, { method: 'PATCH', body: JSON.stringify(tested) })
      .then((result) => {
        setCurrent(result.settings.audio);
        setTested(null);
        setApplied(true);
      })
      .catch((reason: unknown) => setError(t('coach.whatif.error', { message: message(reason) })))
      .finally(() => setBusy(false));
  };

  const changed = rows?.filter(decisionChanged).length ?? 0;
  return (
    <div className="coach-sound coach-whatif">
      <p className="coach-empty">{t('coach.whatif.limit')}</p>
      <p className="coach-empty">{t('coach.whatif.notReevaluatedNote')}</p>
      {!access ? (
        <p className="coach-empty">{t('coach.whatif.noAccess')}</p>
      ) : (
        <div className="coach-whatif-form">
          {fields.map((field) => (
            <label key={field.key}>
              {field.label}
              <input
                type="number"
                min={field.min}
                max={field.max}
                step={field.step}
                value={texts[field.key] ?? ''}
                onChange={(event) => setTexts((old) => ({ ...old, [field.key]: event.target.value }))}
              />
              {field.unit && <span className="coach-empty">{field.unit}</span>}
            </label>
          ))}
          <button
            type="button"
            className="button"
            disabled={busy || !patch || Object.keys(patch).length === 0}
            onClick={run}
          >
            {t('coach.whatif.run')}
          </button>
          <button
            type="button"
            className="button button-primary"
            disabled={busy || !canApply}
            onClick={apply}
          >
            {t('coach.whatif.apply')}
          </button>
        </div>
      )}
      {values === null && access && <p className="calibration-warning">{t('coach.whatif.invalid')}</p>}
      {error && (
        <p className="calibration-warning" role="alert">
          {error}
        </p>
      )}
      {applied && (
        <p className="coach-empty" role="status">
          {t('coach.whatif.applied')}
        </p>
      )}
      {rows !== null &&
        (rows.length === 0 ? (
          <p className="coach-empty">{t('coach.sound.empty')}</p>
        ) : (
          <>
            <p className="coach-empty">{t('coach.whatif.changed', { count: changed, total: rows.length })}</p>
            <div className="table-scroll">
              <table aria-label={t('coach.whatif.table')}>
                <thead>
                  <tr>
                    <th>{t('coach.sound.time')}</th>
                    <th>{t('coach.sound.level')}</th>
                    <th>{t('coach.whatif.old')}</th>
                    <th>{t('coach.whatif.new')}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((row) => (
                    <tr
                      key={row.id}
                      data-event-id={row.id}
                      data-old={row.old.decision}
                      data-old-reason={row.old.reason ?? ''}
                      data-new={row.new?.decision ?? 'not_reevaluated'}
                      data-new-reason={row.new?.reason ?? ''}
                      data-changed={String(decisionChanged(row))}
                    >
                      <td>{noteTime(row.t_us)}</td>
                      <td>
                        {row.level_dbfs === null
                          ? t('coach.sound.none')
                          : t('coach.sound.levelValue', { level: formatDbfs(row.level_dbfs) })}
                      </td>
                      <td>
                        <Decision value={row.old} />
                        {row.promoted && <span className="promoted"> {t('coach.sound.promoted')}</span>}
                      </td>
                      <td title={row.new?.detail}>
                        {row.new ? <Decision value={row.new} /> : t('coach.whatif.notReevaluated')}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        ))}
    </div>
  );
}
