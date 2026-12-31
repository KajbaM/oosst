import { useRef, useState } from 'react';
import { Upload } from 'lucide-react';
import { errorProblems, RequestError, stationFetch } from './api';
import { t } from './i18n';
import { checkSessionFile } from './importFile';
import { DialogFocus } from './keyboard';

interface Conflict {
  file: File;
  stored: { title: string; started_utc: string };
  incoming: { title: string; started_utc: string };
}

/** The conflict choice of a repeated import (docs/17 `on_conflict`). */
type Choice = 'replace' | 'copy';

/** The two sessions of a 409 `conflict` answer (docs/17 §4.4). */
export interface ConflictDetails {
  stored: Conflict['stored'];
  file: Conflict['incoming'];
}

/**
 * The details of a 409 answer when its code is `conflict`, else null. The
 * station also answers 409 `invalid_state` when the file would replace the
 * session that runs in Live (FR-DATA-005); that answer is an error, not a
 * conflict prompt.
 */
export function conflictDetails(text: string): ConflictDetails | null {
  try {
    const body = JSON.parse(text) as {
      error?: { code?: unknown; details?: Partial<ConflictDetails> | null };
    };
    const details = body.error?.code === 'conflict' ? body.error.details : null;
    return details?.stored && details.file ? { stored: details.stored, file: details.file } : null;
  } catch {
    return null;
  }
}

/**
 * Import of a `.oosst` session file (FR-DATA-005, docs/16 §7). A session
 * with the same id and other content asks Replace, Copy or Cancel
 * (Q-DATA-12). Copy imports the file as a new session and selects it.
 */
export default function SessionImport({ onImported }: { onImported: (id: string) => void }) {
  const [conflict, setConflict] = useState<Conflict | null>(null);
  const [message, setMessage] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const conflictRef = useRef<HTMLDivElement | null>(null);

  async function send(file: File, choice?: Choice) {
    setBusy(true);
    setError('');
    setMessage('');
    try {
      await checkSessionFile(file);
      const response = await stationFetch(`/api/v1/history/import${choice ? `?on_conflict=${choice}` : ''}`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/octet-stream' },
        body: file,
      });
      const text = await response.text();
      const details = response.status === 409 ? conflictDetails(text) : null;
      if (details) {
        setConflict({ file, stored: details.stored, incoming: details.file });
        return;
      }
      if (!response.ok) throw new RequestError(text);
      const answer = JSON.parse(text) as { status: string; id: string };
      setConflict(null);
      setMessage(
        t(
          answer.status === 'identical'
            ? 'sessionImport.identical'
            : answer.status === 'copied'
              ? 'sessionImport.copied'
              : 'sessionImport.imported',
        ),
      );
      onImported(answer.id);
    } catch (reason) {
      setError(t('sessionImport.error', { message: errorProblems(reason) }));
    } finally {
      setBusy(false);
    }
  }

  const when = (utc: string) => new Date(utc).toLocaleString();
  return (
    <div className="session-import">
      <label className={`button button-secondary library-import${busy ? ' disabled' : ''}`}>
        <Upload size={15} /> {t('sessionImport.label')}
        <input
          type="file"
          accept=".oosst,application/vnd.sqlite3"
          aria-label={t('sessionImport.label')}
          disabled={busy}
          onChange={(event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = '';
            if (file) void send(file);
          }}
        />
      </label>
      {conflict && <DialogFocus target={conflictRef} trap={false} onEscape={() => setConflict(null)} />}
      {conflict && (
        <div
          ref={conflictRef}
          className="session-import-conflict"
          role="dialog"
          aria-label={t('sessionImport.conflictTitle')}
        >
          <p>{t('sessionImport.conflictText')}</p>
          <ul>
            <li>
              {t('sessionImport.stored', {
                title: conflict.stored.title,
                when: when(conflict.stored.started_utc),
              })}
            </li>
            <li>
              {t('sessionImport.incoming', {
                title: conflict.incoming.title,
                when: when(conflict.incoming.started_utc),
              })}
            </li>
          </ul>
          <button type="button" className="button button-secondary" onClick={() => setConflict(null)}>
            {t('sessionImport.cancel')}
          </button>
          <button
            type="button"
            className="button button-secondary"
            disabled={busy}
            onClick={() => void send(conflict.file, 'copy')}
          >
            {t('sessionImport.copy')}
          </button>
          <button
            type="button"
            className="button button-primary"
            disabled={busy}
            onClick={() => void send(conflict.file, 'replace')}
          >
            {t('sessionImport.replace')}
          </button>
        </div>
      )}
      {message && <span role="status">{message}</span>}
      {error && (
        <span className="settings-warning" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
