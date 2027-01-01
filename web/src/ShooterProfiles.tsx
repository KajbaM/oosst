import { useState } from 'react';
import { Archive, ArchiveRestore, Pencil, Plus, Save, Trash2, Users } from 'lucide-react';
import { errorMessage, requestDelete, requestJson } from './api';
import { changedFields } from './changedFields';
import DeleteConfirm from './DeleteConfirm';
import { t } from './i18n';
import type { Shooter, ShooterSide } from './types';
import { useDraft } from './useDraft';
import { useLoad } from './useLoad';
import { byName, distinctName } from './nameOrder';
import './ShooterProfiles.css';

/** Form values of a new or edited shooter. */
interface ShooterForm {
  id: string | null;
  name: string;
  handedness: ShooterSide;
  dominant_eye: ShooterSide;
  birth_year: string;
  notes: string;
  /** The stored values when the form opened; `null` for a new shooter. */
  before: ShooterFields | null;
}

type ShooterFields = Pick<Shooter, 'name' | 'handedness' | 'dominant_eye' | 'birth_year' | 'notes'>;

const emptyForm: ShooterForm = {
  id: null,
  name: '',
  handedness: 'right',
  dominant_eye: 'right',
  birth_year: '',
  notes: '',
  before: null,
};

const sides: ShooterSide[] = ['right', 'left'];

function sideLabel(side: ShooterSide): string {
  return side === 'left' ? t('shooters.side.left') : t('shooters.side.right');
}

/** Settings → Profiles → Shooters (docs/13 §7.4; FR-PRO-001). */
export default function ShooterProfiles() {
  const list = useLoad<{ shooters: Shooter[] }>('/api/v1/shooters?include_archived=true');
  const shooters = list.data?.shooters ?? null;
  const [showArchived, setShowArchived] = useState(false);
  const [form, setForm] = useDraft<ShooterForm | null>('shooters.form', null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function send(path: string, method: 'POST' | 'PATCH', body: object): Promise<Shooter | null> {
    setBusy(true);
    setError('');
    try {
      const saved = await requestJson<Shooter>(path, { method, body: JSON.stringify(body) });
      await list.reload();
      return saved;
    } catch (reason) {
      setError(t('shooters.saveError', { message: errorMessage(reason) }));
      return null;
    } finally {
      setBusy(false);
    }
  }

  /** Deletes a shooter. The station refuses a shooter that has sessions. */
  async function remove(shooter: Shooter) {
    setBusy(true);
    setError('');
    try {
      await requestDelete(`/api/v1/shooters/${encodeURIComponent(shooter.id)}`);
      await list.reload();
    } catch (reason) {
      setError(t('shooters.deleteError', { message: errorMessage(reason) }));
    } finally {
      setDeleting(null);
      setBusy(false);
    }
  }

  async function save(event: React.FormEvent) {
    event.preventDefault();
    if (!form) return;
    const year = form.birth_year.trim();
    const fields: ShooterFields = {
      name: form.name,
      handedness: form.handedness,
      dominant_eye: form.dominant_eye,
      birth_year: year === '' ? null : Number(year),
      notes: form.notes,
    };
    const saved = form.id
      ? await send(
          `/api/v1/shooters/${encodeURIComponent(form.id)}`,
          'PATCH',
          changedFields(form.before, fields),
        )
      : await send('/api/v1/shooters', 'POST', fields);
    // A text that the user typed during the save stays for the next save.
    if (saved)
      setForm((now) => (now === null || now === form ? null : { ...now, id: saved.id, before: fields }));
  }

  function edit({ id, name, handedness, dominant_eye, birth_year, notes }: Shooter) {
    setForm({
      id,
      name,
      handedness,
      dominant_eye,
      birth_year: birth_year === null ? '' : String(birth_year),
      notes,
      before: { name, handedness, dominant_eye, birth_year, notes },
    });
  }

  function setArchived(shooter: Shooter, archived: boolean) {
    void send(`/api/v1/shooters/${encodeURIComponent(shooter.id)}`, 'PATCH', { archived });
  }

  const visible = byName(shooters ?? []).filter((shooter) => showArchived || !shooter.archived);

  return (
    <section className="settings-band shooter-profiles">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Users size={17} />
        </span>
        <div>
          <h2>{t('shooters.title')}</h2>
        </div>
        <label className="shooter-archived-toggle">
          <input
            type="checkbox"
            checked={showArchived}
            onChange={(event) => setShowArchived(event.target.checked)}
          />
          {t('shooters.showArchived')}
        </label>
        <button
          type="button"
          className="button button-secondary"
          disabled={busy || form !== null}
          onClick={() => setForm(emptyForm)}
        >
          <Plus size={15} /> {t('shooters.new')}
        </button>
      </div>

      {form && (
        <form
          className="shooter-form"
          aria-label={form.id ? t('shooters.formEdit') : t('shooters.formNew')}
          onSubmit={(event) => void save(event)}
        >
          <label>
            {t('shooters.name')}
            <input
              value={form.name}
              required
              maxLength={80}
              onChange={(event) => setForm({ ...form, name: event.target.value })}
            />
          </label>
          <label>
            {t('shooters.handedness')}
            <select
              value={form.handedness}
              onChange={(event) => setForm({ ...form, handedness: event.target.value as ShooterSide })}
            >
              {sides.map((side) => (
                <option key={side} value={side}>
                  {sideLabel(side)}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t('shooters.dominantEye')}
            <select
              value={form.dominant_eye}
              onChange={(event) => setForm({ ...form, dominant_eye: event.target.value as ShooterSide })}
            >
              {sides.map((side) => (
                <option key={side} value={side}>
                  {sideLabel(side)}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t('shooters.birthYear')}
            <input
              type="number"
              min={1900}
              max={2100}
              step={1}
              value={form.birth_year}
              onChange={(event) => setForm({ ...form, birth_year: event.target.value })}
            />
          </label>
          <label className="shooter-notes">
            {t('shooters.notes')}
            <textarea
              value={form.notes}
              maxLength={2000}
              rows={2}
              onChange={(event) => setForm({ ...form, notes: event.target.value })}
            />
          </label>
          <div className="shooter-form-actions">
            <button type="button" className="button button-secondary" onClick={() => setForm(null)}>
              {t('shooters.cancel')}
            </button>
            <button type="submit" className="button button-primary" disabled={busy}>
              <Save size={15} /> {t('shooters.save')}
            </button>
          </div>
        </form>
      )}

      {shooters === null ? (
        list.loading && <div className="settings-empty">{t('shooters.loading')}</div>
      ) : visible.length === 0 ? (
        <div className="settings-empty">{t('shooters.empty')}</div>
      ) : (
        <ul className="shooter-list" aria-label={t('shooters.listLabel')}>
          {visible.map((shooter) => {
            const name = distinctName(shooter, visible);
            return (
              <li key={shooter.id} className={shooter.archived ? 'shooter-row archived' : 'shooter-row'}>
                <div className="shooter-identity">
                  <strong>{name}</strong>
                  {shooter.archived && <span className="shooter-tag">{t('shooters.archivedTag')}</span>}
                  <span className="shooter-meta">
                    {shooter.birth_year === null
                      ? t('shooters.summary', {
                          hand: sideLabel(shooter.handedness),
                          eye: sideLabel(shooter.dominant_eye),
                        })
                      : t('shooters.summaryYear', {
                          hand: sideLabel(shooter.handedness),
                          eye: sideLabel(shooter.dominant_eye),
                          year: shooter.birth_year,
                        })}
                  </span>
                  {shooter.notes && <span className="shooter-meta">{shooter.notes}</span>}
                </div>
                {deleting === shooter.id ? (
                  <DeleteConfirm
                    question={t('shooters.deleteConfirm', { name })}
                    cancelText={t('shooters.cancel')}
                    confirmText={t('shooters.deleteYes')}
                    busy={busy}
                    onCancel={() => setDeleting(null)}
                    onConfirm={() => void remove(shooter)}
                  />
                ) : (
                  <div className="shooter-actions">
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('shooters.editLabel', { name })}
                      disabled={busy || form !== null}
                      onClick={() => edit(shooter)}
                    >
                      <Pencil size={14} /> {t('shooters.edit')}
                    </button>
                    {shooter.archived ? (
                      <button
                        type="button"
                        className="button button-secondary"
                        aria-label={t('shooters.restoreLabel', { name })}
                        disabled={busy}
                        onClick={() => setArchived(shooter, false)}
                      >
                        <ArchiveRestore size={14} /> {t('shooters.restore')}
                      </button>
                    ) : (
                      <button
                        type="button"
                        className="button button-secondary"
                        aria-label={t('shooters.archiveLabel', { name })}
                        disabled={busy}
                        onClick={() => setArchived(shooter, true)}
                      >
                        <Archive size={14} /> {t('shooters.archive')}
                      </button>
                    )}
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('shooters.deleteLabel', { name })}
                      disabled={busy || form !== null}
                      onClick={() => setDeleting(shooter.id)}
                    >
                      <Trash2 size={14} /> {t('shooters.delete')}
                    </button>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}

      {(error || list.error) && (
        <div className="settings-warning" role="alert">
          {error || t('shooters.loadError', { message: list.error ?? '' })}
        </div>
      )}
    </section>
  );
}
