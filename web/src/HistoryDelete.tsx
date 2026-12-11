import { useEffect, useRef, useState } from 'react';
import { RotateCcw, Trash2 } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import { t } from './i18n';
import { useDialogFocus } from './keyboard';

/** A session deleted from History while its undo window is open (FR-REP-008). */
export interface DeletedSession {
  id: string;
  title: string;
  /** End of the undo window (`Date.now()` time). */
  until: number;
}

interface DeleteResult {
  id: string;
  undo_ms: number;
}

interface DeleteSessionDialogProps {
  id: string;
  title: string;
  onCancel: () => void;
  onDeleted: (deleted: DeletedSession) => void;
}

/**
 * The confirmation of a History delete (FR-REP-008, docs/13 §6). Cancel
 * changes nothing. A refused delete (for example the running session)
 * shows the reason of the station.
 */
export function DeleteSessionDialog({ id, title, onCancel, onDeleted }: DeleteSessionDialogProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const dialog = useRef<HTMLFormElement | null>(null);
  // NFR-USA-003: the dialog takes and keeps the focus (Cancel first); Escape cancels.
  useDialogFocus(dialog, { onEscape: onCancel });
  async function remove() {
    setBusy(true);
    setError('');
    try {
      const result = await requestJson<DeleteResult>(`/api/v1/history/sessions/${encodeURIComponent(id)}`, {
        method: 'DELETE',
      });
      onDeleted({ id, title, until: Date.now() + result.undo_ms });
    } catch (reason) {
      setError(errorMessage(reason));
      setBusy(false);
    }
  }
  return (
    <div
      className="dialog-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onCancel();
      }}
    >
      <form
        ref={dialog}
        className="session-dialog"
        aria-label={t('history.deleteSession')}
        onSubmit={(event) => {
          event.preventDefault();
          void remove();
        }}
      >
        <div className="dialog-heading">
          <h2>{t('history.deleteSession')}</h2>
        </div>
        <p className="dialog-hint">{t('history.deleteConfirm', { title })}</p>
        {error && (
          <div className="dialog-error" role="alert">
            {error}
          </div>
        )}
        <div className="dialog-actions">
          <button type="button" className="button button-secondary" onClick={onCancel}>
            {t('history.deleteCancel')}
          </button>
          <button type="submit" className="button button-primary" disabled={busy}>
            <Trash2 size={15} /> {t('history.deleteSubmit')}
          </button>
        </div>
      </form>
    </div>
  );
}

interface DeletedSessionToastProps {
  deleted: DeletedSession;
  /** Absent when the role cannot restore a session (FR-NET-003). */
  onUndo?: () => void;
  /** The undo window has expired. */
  onExpired: () => void;
}

/** The undo toast of a History delete with the remaining seconds (FR-REP-008). */
export function DeletedSessionToast({ deleted, onUndo, onExpired }: DeletedSessionToastProps) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(timer);
  }, []);
  const remaining = Math.max(0, Math.ceil((deleted.until - now) / 1000));
  useEffect(() => {
    if (remaining === 0) onExpired();
  }, [remaining, onExpired]);
  return (
    <div className="notice discard-toast" role="status" aria-label={t('history.deletedLabel')}>
      {t('history.deleted', { title: deleted.title, seconds: remaining })}
      {onUndo && (
        <button type="button" className="button button-secondary" onClick={onUndo}>
          <RotateCcw size={14} /> {t('history.undoDelete')}
        </button>
      )}
    </div>
  );
}
