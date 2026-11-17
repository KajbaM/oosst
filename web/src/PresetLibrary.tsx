import { useCallback, useEffect, useState } from 'react';
import { Copy, Download, ListChecks, Pencil, Save, Trash2, Upload } from 'lucide-react';
import { authHeaders, errorProblems, requestJson } from './api';
import { t, type MessageKey } from './i18n';
import PresetEditor from './PresetEditor';
import { mergePatch, type JsonObject } from './presetForm';
import type { PresetSummary } from './types';
import './Library.css';

const sourceTag: Record<PresetSummary['source'], MessageKey> = {
  builtin: 'presets.source.builtin',
  custom: 'presets.source.custom',
  imported: 'presets.source.imported',
};

/** The file name of a `Content-Disposition` header, else `fallback`. */
function fileName(disposition: string | null, fallback: string): string {
  return /filename="([^"]+)"/.exec(disposition ?? '')?.[1] ?? fallback;
}

/**
 * Settings → Presets (docs/13 §7.4; FR-SET-007, FR-MOD-005). The page lists
 * the built-in presets as read-only and the custom and imported presets
 * with Edit and Delete. Copy, edit, import and export use the presets API
 * (docs/17 §4.3). The station validates each write with the core and
 * refuses a bad preset.
 */
export default function PresetLibrary() {
  const [presets, setPresets] = useState<PresetSummary[] | null>(null);
  const [copying, setCopying] = useState<{ id: string; name: string } | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [editing, setEditing] = useState<{ id: string; preset: JsonObject } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const load = useCallback(async () => {
    try {
      setPresets(await requestJson<PresetSummary[]>('/api/v1/presets'));
    } catch (reason) {
      setError(t('presets.loadError', { message: errorProblems(reason) }));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  /** Runs `action`, shows a station refusal with `errorKey`, then reads the list again. */
  async function run(errorKey: MessageKey, action: () => Promise<void>): Promise<boolean> {
    setBusy(true);
    setError('');
    try {
      await action();
      await load();
      return true;
    } catch (reason) {
      setError(t(errorKey, { message: errorProblems(reason) }));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function saveCopy(event: React.FormEvent) {
    event.preventDefault();
    if (!copying) return;
    const { id, name } = copying;
    const saved = await run('presets.copyError', async () => {
      const document = await requestJson<object>(`/api/v1/presets/${encodeURIComponent(id)}`);
      await requestJson('/api/v1/presets', { method: 'POST', body: JSON.stringify({ ...document, name }) });
    });
    if (saved) setCopying(null);
  }

  async function edit(id: string) {
    setError('');
    try {
      setEditing({ id, preset: await requestJson<JsonObject>(`/api/v1/presets/${encodeURIComponent(id)}`) });
    } catch (reason) {
      setError(t('presets.editError', { message: errorProblems(reason) }));
    }
  }

  /** Sends the edited document as a merge patch. The editor shows a refusal. */
  async function saveEdit(doc: JsonObject) {
    if (!editing) return;
    await requestJson(`/api/v1/presets/${encodeURIComponent(editing.id)}`, {
      method: 'PATCH',
      body: JSON.stringify(mergePatch(editing.preset, doc)),
    });
    setEditing(null);
    await load();
  }

  async function remove(id: string) {
    const removed = await run('presets.deleteError', async () => {
      const response = await fetch(`/api/v1/presets/${encodeURIComponent(id)}`, {
        method: 'DELETE',
        headers: authHeaders(),
      });
      if (!response.ok) throw new Error(await response.text());
    });
    if (removed) setDeleting(null);
  }

  async function exportPreset(id: string) {
    setError('');
    try {
      // fetch sends the client token of a paired client; a plain link does not.
      const response = await fetch(`/api/v1/presets/${encodeURIComponent(id)}/export`, {
        headers: authHeaders(),
      });
      if (!response.ok) throw new Error(await response.text());
      const url = URL.createObjectURL(await response.blob());
      const link = document.createElement('a');
      link.href = url;
      link.download = fileName(response.headers.get('content-disposition'), `${id}.json`);
      link.click();
      URL.revokeObjectURL(url);
    } catch (reason) {
      setError(t('presets.exportError', { message: errorProblems(reason) }));
    }
  }

  async function importFile(input: HTMLInputElement) {
    const file = input.files?.[0];
    if (!file) return;
    const text = await file.text();
    input.value = '';
    await run('presets.importError', async () => {
      await requestJson('/api/v1/presets/import', { method: 'POST', body: text });
    });
  }

  return (
    <section className="settings-band preset-library">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <ListChecks size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('presets.eyebrow')}</span>
          <h2>{t('presets.title')}</h2>
        </div>
        <label className={`button button-secondary library-import${busy ? ' disabled' : ''}`}>
          <Upload size={15} /> {t('presets.import')}
          <input
            type="file"
            accept="application/json,.json"
            aria-label={t('presets.import')}
            disabled={busy}
            onChange={(event) => void importFile(event.currentTarget)}
          />
        </label>
      </div>

      {copying && (
        <form
          className="library-form"
          aria-label={t('presets.copyForm')}
          onSubmit={(event) => void saveCopy(event)}
        >
          <label>
            {t('presets.name')}
            <input
              value={copying.name}
              required
              maxLength={80}
              onChange={(event) => setCopying({ ...copying, name: event.target.value })}
            />
          </label>
          <div className="library-form-actions">
            <button type="button" className="button button-secondary" onClick={() => setCopying(null)}>
              {t('presets.cancel')}
            </button>
            <button type="submit" className="button button-primary" disabled={busy}>
              <Save size={15} /> {t('presets.saveCopy')}
            </button>
          </div>
        </form>
      )}

      {editing && (
        <PresetEditor
          key={editing.id}
          preset={editing.preset}
          onSave={saveEdit}
          onCancel={() => setEditing(null)}
        />
      )}

      {presets === null ? (
        <div className="settings-empty">{t('presets.loading')}</div>
      ) : (
        <ul className="library-list" aria-label={t('presets.listLabel')}>
          {presets.map((preset) => (
            <li key={preset.id} className="library-row">
              <div className="library-identity">
                <strong>{preset.name}</strong>
                <span className="library-tag">{t(sourceTag[preset.source])}</span>
                <span className="library-meta">
                  {t('presets.summary', {
                    phases: preset.phases.length,
                    start: t(preset.start === 'manual' ? 'presets.start.manual' : 'presets.start.auto'),
                  })}
                </span>
              </div>
              {deleting === preset.id ? (
                <div className="library-actions library-confirm">
                  <span>{t('presets.deleteConfirm', { name: preset.name })}</span>
                  <button type="button" className="button button-secondary" onClick={() => setDeleting(null)}>
                    {t('presets.cancel')}
                  </button>
                  <button
                    type="button"
                    className="button button-primary"
                    disabled={busy}
                    onClick={() => void remove(preset.id)}
                  >
                    <Trash2 size={14} /> {t('presets.deleteYes')}
                  </button>
                </div>
              ) : (
                <div className="library-actions">
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('presets.copyLabel', { name: preset.name })}
                    disabled={busy || copying !== null}
                    onClick={() =>
                      setCopying({ id: preset.id, name: t('presets.copyDefault', { name: preset.name }) })
                    }
                  >
                    <Copy size={14} /> {t('presets.copy')}
                  </button>
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('presets.exportLabel', { name: preset.name })}
                    onClick={() => void exportPreset(preset.id)}
                  >
                    <Download size={14} /> {t('presets.export')}
                  </button>
                  {preset.source !== 'builtin' && (
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('presets.editLabel', { name: preset.name })}
                      disabled={busy || editing !== null}
                      onClick={() => void edit(preset.id)}
                    >
                      <Pencil size={14} /> {t('presets.edit')}
                    </button>
                  )}
                  {preset.source !== 'builtin' && (
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('presets.deleteLabel', { name: preset.name })}
                      disabled={busy}
                      onClick={() => setDeleting(preset.id)}
                    >
                      <Trash2 size={14} /> {t('presets.delete')}
                    </button>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}

      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
