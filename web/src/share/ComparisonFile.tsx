import { useState } from 'react';
import { Trash2, Upload } from 'lucide-react';
import { errorProblems, requestDelete, requestJson } from '../api';
import { t } from '../i18n';
import { documentText } from '../importFile';
import type { ImportedResults } from './comparison';

/** The newest results of the project, for a download by the user (A14: no request of the page). */
const DATA_PATH = '/blob/main/data/comparisons.json';

/** The import of own comparison results (FR-REP-012, docs/13 §6.5). */
export default function ComparisonFile({
  imported,
  loadError,
  canImport,
  repository,
  onChanged,
}: {
  imported: ImportedResults | null;
  loadError: string | null;
  canImport: boolean;
  repository: string | null;
  onChanged: () => Promise<void>;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function run(change: () => Promise<unknown>) {
    setBusy(true);
    setError('');
    try {
      await change();
      await onChanged();
    } catch (reason) {
      setError(t('share.results.error', { message: errorProblems(reason) }));
    } finally {
      setBusy(false);
    }
  }

  const problem = error || (loadError && t('share.results.error', { message: loadError }));
  return (
    <div className="share-results">
      {imported && (
        <p role="status">
          {t('share.results.imported', { name: imported.name, count: imported.results.length })}
        </p>
      )}
      {canImport && (
        <div className="share-results-actions">
          <label className={`button button-secondary library-import${busy ? ' disabled' : ''}`}>
            <Upload size={15} /> {t('share.results.import')}
            <input
              type="file"
              accept="application/json,.json"
              aria-label={t('share.results.import')}
              disabled={busy}
              onChange={(event) => {
                const file = event.currentTarget.files?.[0];
                event.currentTarget.value = '';
                if (file)
                  void run(async () =>
                    requestJson('/api/v1/comparisons', { method: 'PUT', body: await documentText(file) }),
                  );
              }}
            />
          </label>
          {imported && (
            <button
              type="button"
              className="button button-secondary"
              disabled={busy}
              onClick={() => void run(() => requestDelete('/api/v1/comparisons'))}
            >
              <Trash2 size={15} /> {t('share.results.remove')}
            </button>
          )}
        </div>
      )}
      {canImport && repository && (
        <a href={`${repository}${DATA_PATH}`} target="_blank" rel="noreferrer">
          {t('share.results.newest')}
        </a>
      )}
      {problem && (
        <div className="dialog-error" role="alert">
          {problem}
        </div>
      )}
    </div>
  );
}
