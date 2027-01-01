import { useRef, useState } from 'react';
import { Save } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import { t } from './i18n';
import { useDialogFocus } from './keyboard';
import { conditionLines, metaRequest } from './sessionMeta';
import type { Shooter, Snapshot } from './types';
import { useLoad } from './useLoad';
import { byName, distinctName } from './nameOrder';

type Changes = Record<string, unknown>;

/** The fields of `after` that differ from `before`. */
export function changedFields(before: Changes, after: Changes): Changes {
  return Object.fromEntries(
    Object.entries(after).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key])),
  );
}

/**
 * Edits the title, the shooter, the notes, the tags and the conditions of a
 * session from History (FR-SES-008, FR-SES-013). It sends only the changed
 * fields, so it does not undo a change of another client.
 */
export default function SessionDetailsDialog({
  snapshot,
  onCancel,
  onSaved,
}: {
  snapshot: Snapshot;
  onCancel: () => void;
  onSaved: () => void;
}) {
  const [title, setTitle] = useState(snapshot.title);
  const [shooterId, setShooterId] = useState(snapshot.shooter_id ?? '');
  const [text, setText] = useState({
    notes: snapshot.notes ?? '',
    tags: (snapshot.tags ?? []).join(', '),
    conditions: conditionLines(snapshot.conditions).join('\n'),
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const dialog = useRef<HTMLFormElement | null>(null);
  useDialogFocus(dialog, { onEscape: onCancel });
  const shooters = useLoad<{ shooters: Shooter[] }>('/api/v1/shooters?include_archived=true');
  // An archived shooter shows only when the session has it.
  const known = byName(shooters.data?.shooters ?? []).filter(
    (shooter) => !shooter.archived || shooter.id === snapshot.shooter_id,
  );

  async function save() {
    const meta = metaRequest(text);
    if (!meta) {
      setError(t('session.conditionsError'));
      return;
    }
    const changes = changedFields(
      {
        title: snapshot.title,
        shooter_id: snapshot.shooter_id ?? null,
        notes: snapshot.notes ?? '',
        tags: snapshot.tags ?? [],
        conditions: snapshot.conditions ?? {},
      },
      { title: title.trim(), shooter_id: shooterId || null, ...meta },
    );
    if (Object.keys(changes).length === 0) {
      onCancel();
      return;
    }
    setBusy(true);
    setError('');
    try {
      await requestJson(`/api/v1/sessions/${encodeURIComponent(snapshot.session_id ?? '')}`, {
        method: 'PATCH',
        body: JSON.stringify(changes),
      });
      onSaved();
    } catch (reason) {
      setError(errorMessage(reason));
      setBusy(false);
    }
  }

  return (
    <div className="dialog-backdrop" role="presentation">
      <form
        ref={dialog}
        className="session-dialog"
        aria-label={t('history.editDetails')}
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <div className="dialog-heading">
          <h2>{t('history.editDetails')}</h2>
        </div>
        <label>
          {t('app.sessionName')}
          <input value={title} onChange={(event) => setTitle(event.target.value)} />
        </label>
        <label>
          {t('session.shooter')}
          <select value={shooterId} onChange={(event) => setShooterId(event.target.value)}>
            <option value="">{t('session.noShooter')}</option>
            {snapshot.shooter_id && !known.some((shooter) => shooter.id === snapshot.shooter_id) && (
              <option value={snapshot.shooter_id}>{snapshot.shooter_name ?? snapshot.shooter_id}</option>
            )}
            {known.map((shooter) => (
              <option key={shooter.id} value={shooter.id}>
                {distinctName(shooter, known)}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t('session.notes')}
          <textarea
            rows={3}
            value={text.notes}
            onChange={(event) => setText({ ...text, notes: event.target.value })}
          />
        </label>
        <label>
          {t('session.tags')}
          <input
            value={text.tags}
            placeholder={t('session.tagsHint')}
            onChange={(event) => setText({ ...text, tags: event.target.value })}
          />
        </label>
        <label>
          {t('session.conditions')}
          <textarea
            rows={2}
            value={text.conditions}
            placeholder={t('session.conditionsHint')}
            onChange={(event) => setText({ ...text, conditions: event.target.value })}
          />
        </label>
        {(error || shooters.error) && (
          <div className="dialog-error" role="alert">
            {error || shooters.error}
          </div>
        )}
        <div className="dialog-actions">
          <button type="button" className="button button-secondary" onClick={onCancel}>
            {t('history.deleteCancel')}
          </button>
          <button type="submit" className="button button-primary" disabled={busy}>
            <Save size={15} /> {t('history.saveDetails')}
          </button>
        </div>
      </form>
    </div>
  );
}
