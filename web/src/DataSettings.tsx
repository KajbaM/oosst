import { useRef, useState } from 'react';
import { Archive, DatabaseBackup, RotateCcw, Trash2 } from 'lucide-react';
import { errorProblems, requestJson } from './api';
import { reloadAppSettings } from './appSettings';
import { formatBytes } from './diagnostics';
import { settingsReplaced } from './equipment';
import { t, tCount } from './i18n';
import { DialogFocus } from './keyboard';
import { useLoad } from './useLoad';
import './Library.css';

interface Backup {
  name: string;
  kind: 'auto' | 'manual' | 'safety' | 'update';
  utc: string;
  size_bytes: number;
}

interface DataState {
  library_path: string;
  size_bytes: number;
  /** `null` when the station cannot read it. An older station has none. */
  free_bytes?: number | null;
  sessions: number;
  backups: Backup[];
  keep_automatic: number;
}

const megabytes = (bytes: number) => (bytes / 1_048_576).toFixed(1);

/**
 * Settings → Data (FR-SET-009, docs/13 §7.4, docs/16 §8): the library
 * location and size, the backups with Backup now and Restore, and Delete
 * all sessions. The station makes a safety backup before a restore or a
 * delete and refuses both while a session is open.
 */
export default function DataSettings() {
  const { data: state, error: loadError, reload: load } = useLoad<DataState>('/api/v1/data');
  const [restoring, setRestoring] = useState<Backup | null>(null);
  const [removing, setRemoving] = useState<Backup | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [confirmText, setConfirmText] = useState('');
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  // NFR-USA-003: each confirmation takes the focus; Escape cancels it.
  const restoreRef = useRef<HTMLDivElement | null>(null);
  const removeRef = useRef<HTMLDivElement | null>(null);
  const deleteRef = useRef<HTMLDivElement | null>(null);
  const deleteButton = useRef<HTMLButtonElement | null>(null);

  async function run(action: () => Promise<string>) {
    setBusy(true);
    setError('');
    setStatus('');
    try {
      setStatus(await action());
      await load();
    } catch (reason) {
      setError(t('data.actionError', { message: errorProblems(reason) }));
    } finally {
      setBusy(false);
    }
  }

  const post = (path: string, body?: unknown) =>
    requestJson<Record<string, unknown>>(path, {
      method: 'POST',
      body: body === undefined ? undefined : JSON.stringify(body),
    });

  return (
    <section className="settings-band data-settings" aria-label={t('data.title')}>
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Archive size={17} />
        </span>
        <div>
          <h2>{t('data.title')}</h2>
        </div>
        <button
          type="button"
          className="button button-secondary library-import"
          disabled={busy}
          onClick={() => void run(async () => (await post('/api/v1/data/backup'), t('data.backedUp')))}
        >
          <DatabaseBackup size={15} /> {t('data.backupNow')}
        </button>
      </div>
      {state && (
        <>
          <dl className="data-facts">
            <dt>{t('data.location')}</dt>
            <dd data-testid="library-path">{state.library_path}</dd>
            <dt>{t('data.size')}</dt>
            <dd>{t('data.megabytes', { value: megabytes(state.size_bytes) })}</dd>
            {state.free_bytes != null && (
              <>
                <dt>{t('data.free')}</dt>
                <dd data-testid="free-space">{formatBytes(state.free_bytes)}</dd>
              </>
            )}
            <dt>{t('data.sessions')}</dt>
            <dd data-testid="session-count">{state.sessions}</dd>
          </dl>
          <p className="library-meta">{t('data.backupHelp', { keep: state.keep_automatic })}</p>
          <ul className="library-list" aria-label={t('data.backups')}>
            {state.backups.map((backup) => (
              <li key={backup.name} className="library-row" data-kind={backup.kind}>
                <div className="library-identity">
                  <strong>{new Date(backup.utc).toLocaleString()}</strong>
                  <span className="library-tag">{t(`data.kind.${backup.kind}`)}</span>
                  <span className="library-meta">
                    {t('data.megabytes', { value: megabytes(backup.size_bytes) })}
                  </span>
                </div>
                <div className="library-actions">
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('data.restoreLabel', { when: new Date(backup.utc).toLocaleString() })}
                    disabled={busy}
                    onClick={() => {
                      setRemoving(null);
                      setRestoring(backup);
                    }}
                  >
                    <RotateCcw size={14} /> {t('data.restore')}
                  </button>
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('data.deleteBackupLabel', { when: new Date(backup.utc).toLocaleString() })}
                    disabled={busy}
                    onClick={() => {
                      setRestoring(null);
                      setRemoving(backup);
                    }}
                  >
                    <Trash2 size={14} /> {t('data.deleteBackup')}
                  </button>
                </div>
              </li>
            ))}
          </ul>
        </>
      )}
      {restoring && <DialogFocus target={restoreRef} trap={false} onEscape={() => setRestoring(null)} />}
      {restoring && (
        <div
          ref={restoreRef}
          className="library-actions library-confirm"
          role="dialog"
          aria-label={t('data.restoreTitle')}
        >
          <span>{t('data.restoreConfirm', { when: new Date(restoring.utc).toLocaleString() })}</span>
          <button type="button" className="button button-secondary" onClick={() => setRestoring(null)}>
            {t('data.cancel')}
          </button>
          <button
            type="button"
            className="button button-primary"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                await post('/api/v1/data/restore', { name: restoring.name });
                setRestoring(null);
                // The backup can have another current equipment profile (FR-PRO-002).
                settingsReplaced();
                void reloadAppSettings();
                return t('data.restored');
              })
            }
          >
            {t('data.restoreYes')}
          </button>
        </div>
      )}
      {removing && <DialogFocus target={removeRef} trap={false} onEscape={() => setRemoving(null)} />}
      {removing && (
        <div
          ref={removeRef}
          className="library-actions library-confirm"
          role="dialog"
          aria-label={t('data.deleteBackupTitle')}
        >
          <span>{t('data.deleteBackupConfirm', { when: new Date(removing.utc).toLocaleString() })}</span>
          <button type="button" className="button button-secondary" onClick={() => setRemoving(null)}>
            {t('data.cancel')}
          </button>
          <button
            type="button"
            className="button button-danger"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                await requestJson(`/api/v1/data/backups/${encodeURIComponent(removing.name)}`, {
                  method: 'DELETE',
                });
                setRemoving(null);
                return t('data.backupDeleted');
              })
            }
          >
            <Trash2 size={14} /> {t('data.deleteBackup')}
          </button>
        </div>
      )}
      <div className="data-danger">
        {deleting && (
          <DialogFocus
            target={deleteRef}
            trap={false}
            onEscape={() => {
              setDeleting(false);
              setConfirmText('');
            }}
            returnFocus={() => deleteButton.current}
          />
        )}
        {deleting ? (
          <div
            ref={deleteRef}
            className="library-actions library-confirm"
            role="dialog"
            aria-label={t('data.deleteTitle')}
          >
            <label>
              {t('data.deleteConfirm')}
              <input value={confirmText} onChange={(event) => setConfirmText(event.target.value)} />
            </label>
            <button
              type="button"
              className="button button-secondary"
              onClick={() => {
                setDeleting(false);
                setConfirmText('');
              }}
            >
              {t('data.cancel')}
            </button>
            <button
              type="button"
              className="button button-danger"
              disabled={busy || confirmText !== 'DELETE'}
              onClick={() =>
                void run(async () => {
                  const answer = await post('/api/v1/data/delete-sessions', { confirm: confirmText });
                  setDeleting(false);
                  setConfirmText('');
                  const count = Number(answer.deleted ?? 0);
                  return tCount('data.deleted', count, { count });
                })
              }
            >
              <Trash2 size={14} /> {t('data.deleteYes')}
            </button>
          </div>
        ) : (
          <button
            ref={deleteButton}
            type="button"
            className="button button-secondary"
            disabled={busy}
            onClick={() => setDeleting(true)}
          >
            <Trash2 size={14} /> {t('data.deleteAll')}
          </button>
        )}
        <p className="library-meta">{t('data.transfers')}</p>
      </div>
      {status && <p role="status">{status}</p>}
      {(error || loadError) && (
        <div className="settings-warning" role="alert">
          {error || t('data.loadError', { message: loadError ?? '' })}
        </div>
      )}
    </section>
  );
}
