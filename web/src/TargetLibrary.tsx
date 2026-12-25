import { useCanvasRevision } from './canvasRestore';
import { useEffect, useRef, useState } from 'react';
import { Copy, Download, Pencil, Target as TargetIcon, Trash2, Upload } from 'lucide-react';
import { errorProblems, RequestError, requestJson, stationFetch } from './api';
import { t } from './i18n';
import { mergePatch, type JsonObject } from './presetForm';
import TargetEditor from './TargetEditor';
import type { TargetDocument } from './targetForm';
import { LOGICAL_SIZE, drawTargetFace, prepareCanvas } from './targetRenderer';
import type { Target } from './types';
import { useLoad } from './useLoad';
import './Library.css';

const PREVIEW_PX = 96;

/** A rendered target face from the target definition only (docs/07). */
function TargetPreview({ target, name }: { target: Target; name: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const pixels = Math.round(PREVIEW_PX * (window.devicePixelRatio || 1));
    const context = prepareCanvas(element, pixels);
    if (!context) return;
    const card = Math.min(target.card.width_mm, target.card.height_mm);
    const center = LOGICAL_SIZE / 2;
    drawTargetFace(
      context,
      target,
      { centerX: center, centerY: center, scale: (LOGICAL_SIZE - 100) / card },
      { paper: '#edece5', showRings: true, showInnerTen: true, showNumbers: true },
    );
  }, [target, revision]);
  return (
    <canvas
      ref={canvas}
      className="library-preview"
      role="img"
      aria-label={t('targets.preview', { name })}
      style={{ width: PREVIEW_PX, height: PREVIEW_PX }}
    />
  );
}

/** The file name of a `Content-Disposition` header, else `fallback`. */
function fileName(disposition: string | null, fallback: string): string {
  return /filename="([^"]+)"/.exec(disposition ?? '')?.[1] ?? fallback;
}

interface TargetRow {
  id: string;
  name: string;
  source: 'builtin' | 'custom';
  version: number;
  target: Target;
}

/** Reads the list and the definition of each target. */
async function readTargets(path: string, signal: AbortSignal): Promise<TargetRow[]> {
  const items = await requestJson<Omit<TargetRow, 'target'>[]>(path, { signal });
  return Promise.all(
    items.map(async (item) => ({
      ...item,
      target: await requestJson<Target>(`${path}/${encodeURIComponent(item.id)}`, { signal }),
    })),
  );
}

type Editing = { mode: 'copy' | 'edit'; id: string; document: TargetDocument };

/**
 * Settings → Targets (docs/13 §7.4; FR-SET-007, FR-SCO-008). The page lists
 * the built-in targets as read-only and the custom targets with Edit and
 * Delete. Copy, edit, import and export use the targets API (docs/17
 * §4.3). The core validates each change in the editor, and the station
 * validates each write again.
 */
export default function TargetLibrary() {
  // The list name of `/api/v1/targets` is the name in the New session dialog.
  const list = useLoad<TargetRow[]>('/api/v1/targets', { read: readTargets });
  const targets = list.data;
  const [editing, setEditing] = useState<Editing | null>(null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function save(document: TargetDocument) {
    if (!editing) return;
    if (editing.mode === 'copy') {
      await requestJson('/api/v1/targets', { method: 'POST', body: JSON.stringify(document) });
    } else {
      await requestJson(`/api/v1/targets/${encodeURIComponent(editing.id)}`, {
        method: 'PATCH',
        body: JSON.stringify(mergePatch(editing.document as JsonObject, document as JsonObject)),
      });
    }
    setEditing(null);
    await list.reload();
  }

  async function run(action: () => Promise<void>, errorKey: 'targets.deleteError' | 'targets.importError') {
    setBusy(true);
    setError('');
    try {
      await action();
      await list.reload();
    } catch (reason) {
      setError(t(errorKey, { message: errorProblems(reason) }));
    } finally {
      setBusy(false);
    }
  }

  async function exportTarget(id: string) {
    setError('');
    try {
      // fetch sends the client token of a paired client; a plain link does not.
      const response = await stationFetch(`/api/v1/targets/${encodeURIComponent(id)}/export`);
      if (!response.ok) throw new RequestError(await response.text());
      const url = URL.createObjectURL(await response.blob());
      const link = document.createElement('a');
      link.href = url;
      link.download = fileName(response.headers.get('content-disposition'), `${id}.json`);
      link.click();
      URL.revokeObjectURL(url);
    } catch (reason) {
      setError(t('targets.exportError', { message: errorProblems(reason) }));
    }
  }

  async function importFile(input: HTMLInputElement) {
    const file = input.files?.[0];
    if (!file) return;
    const text = await file.text();
    input.value = '';
    await run(async () => {
      await requestJson('/api/v1/targets/import', { method: 'POST', body: text });
    }, 'targets.importError');
  }

  const open = (mode: Editing['mode'], row: TargetRow) =>
    setEditing({
      mode,
      id: row.id,
      document: {
        ...(row.target as unknown as TargetDocument),
        ...(mode === 'copy' ? { name: t('targets.copyDefault', { name: row.name }) } : {}),
      },
    });

  return (
    <section className="settings-band target-library">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <TargetIcon size={17} />
        </span>
        <div>
          <h2>{t('targets.title')}</h2>
        </div>
        <label className={`button button-secondary library-import${busy ? ' disabled' : ''}`}>
          <Upload size={15} /> {t('targets.import')}
          <input
            type="file"
            accept="application/json,.json"
            aria-label={t('targets.import')}
            disabled={busy}
            onChange={(event) => void importFile(event.currentTarget)}
          />
        </label>
      </div>
      {editing && (
        <TargetEditor
          key={`${editing.mode}:${editing.id}`}
          title={t(editing.mode === 'copy' ? 'targetEditor.copyTitle' : 'targetEditor.editTitle', {
            name: String(editing.document.name ?? ''),
          })}
          document={editing.document}
          onSave={save}
          onCancel={() => setEditing(null)}
        />
      )}
      {targets === null ? (
        list.loading && <div className="settings-empty">{t('targets.loading')}</div>
      ) : (
        <ul className="library-list" aria-label={t('targets.listLabel')}>
          {targets.map((row) => (
            <li key={row.id} className="library-row" data-source={row.source}>
              <TargetPreview target={row.target} name={row.name} />
              <div className="library-identity">
                <strong>{row.name}</strong>
                <span className="library-tag">
                  {row.source === 'builtin'
                    ? t('targets.readOnly')
                    : t('targets.custom', { version: row.version })}
                </span>
                <span className="library-meta">
                  {t('targets.summary', {
                    rings: row.target.rings.length,
                    black: row.target.black.diameter_mm,
                    width: row.target.card.width_mm,
                    height: row.target.card.height_mm,
                  })}
                </span>
              </div>
              {deleting === row.id ? (
                <div className="library-actions library-confirm">
                  <span>{t('targets.deleteConfirm', { name: row.name })}</span>
                  <button type="button" className="button button-secondary" onClick={() => setDeleting(null)}>
                    {t('targets.cancel')}
                  </button>
                  <button
                    type="button"
                    className="button button-danger"
                    disabled={busy}
                    onClick={() =>
                      void run(async () => {
                        const response = await stationFetch(`/api/v1/targets/${encodeURIComponent(row.id)}`, {
                          method: 'DELETE',
                        });
                        if (!response.ok) throw new RequestError(await response.text());
                        setDeleting(null);
                      }, 'targets.deleteError')
                    }
                  >
                    <Trash2 size={14} /> {t('targets.deleteYes')}
                  </button>
                </div>
              ) : (
                <div className="library-actions">
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('targets.copyLabel', { name: row.name })}
                    disabled={busy || editing !== null}
                    onClick={() => open('copy', row)}
                  >
                    <Copy size={14} /> {t('targets.copy')}
                  </button>
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('targets.exportLabel', { name: row.name })}
                    onClick={() => void exportTarget(row.id)}
                  >
                    <Download size={14} /> {t('targets.export')}
                  </button>
                  {row.source === 'custom' && (
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('targets.editLabel', { name: row.name })}
                      disabled={busy || editing !== null}
                      onClick={() => open('edit', row)}
                    >
                      <Pencil size={14} /> {t('targets.edit')}
                    </button>
                  )}
                  {row.source === 'custom' && (
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('targets.deleteLabel', { name: row.name })}
                      disabled={busy}
                      onClick={() => setDeleting(row.id)}
                    >
                      <Trash2 size={14} /> {t('targets.delete')}
                    </button>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
      {(error || list.error) && (
        <div className="settings-warning" role="alert">
          {error || t('targets.loadError', { message: list.error ?? '' })}
        </div>
      )}
    </section>
  );
}
