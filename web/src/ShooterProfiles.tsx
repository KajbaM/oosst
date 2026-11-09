import { useCallback, useEffect, useState } from 'react';
import { Archive, ArchiveRestore, Pencil, Plus, Save, Users } from 'lucide-react';
import { requestJson } from './api';
import { t } from './i18n';
import type { Shooter, ShooterSide } from './types';
import './ShooterProfiles.css';

/** Form values of a new or edited shooter. */
interface ShooterForm {
  id: string | null;
  name: string;
  handedness: ShooterSide;
  dominant_eye: ShooterSide;
  birth_year: string;
  notes: string;
}

const emptyForm: ShooterForm = {
  id: null,
  name: '',
  handedness: 'right',
  dominant_eye: 'right',
  birth_year: '',
  notes: '',
};

const sides: ShooterSide[] = ['right', 'left'];

function sideLabel(side: ShooterSide): string {
  return side === 'left' ? t('shooters.side.left') : t('shooters.side.right');
}

/** The message of a docs/17 §4 error body, or the plain error text. */
function errorText(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    const body: unknown = JSON.parse(text);
    if (typeof body === 'object' && body !== null && 'error' in body) {
      const error = (body as { error: { message?: unknown } }).error;
      if (typeof error.message === 'string') return error.message;
    }
  } catch {
    // The body is not JSON: show it as it is.
  }
  return text;
}

/** Settings → Profiles → Shooters (docs/13 §7.4; FR-PRO-001). */
export default function ShooterProfiles() {
  const [shooters, setShooters] = useState<Shooter[] | null>(null);
  const [showArchived, setShowArchived] = useState(false);
  const [form, setForm] = useState<ShooterForm | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const load = useCallback(async () => {
    try {
      const body = await requestJson<{ shooters: Shooter[] }>('/api/v1/shooters?include_archived=true');
      setShooters(body.shooters);
    } catch (reason) {
      setError(t('shooters.loadError', { message: errorText(reason) }));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function send(path: string, method: 'POST' | 'PATCH', body: object): Promise<boolean> {
    setBusy(true);
    setError('');
    try {
      await requestJson<Shooter>(path, { method, body: JSON.stringify(body) });
      await load();
      return true;
    } catch (reason) {
      setError(t('shooters.saveError', { message: errorText(reason) }));
      return false;
    } finally {
      setBusy(false);
    }
  }

  async function save(event: React.FormEvent) {
    event.preventDefault();
    if (!form) return;
    const year = form.birth_year.trim();
    const body = {
      name: form.name,
      handedness: form.handedness,
      dominant_eye: form.dominant_eye,
      birth_year: year === '' ? null : Number(year),
      notes: form.notes,
    };
    const saved = form.id
      ? await send(`/api/v1/shooters/${encodeURIComponent(form.id)}`, 'PATCH', body)
      : await send('/api/v1/shooters', 'POST', body);
    if (saved) setForm(null);
  }

  function edit(shooter: Shooter) {
    setForm({
      id: shooter.id,
      name: shooter.name,
      handedness: shooter.handedness,
      dominant_eye: shooter.dominant_eye,
      birth_year: shooter.birth_year === null ? '' : String(shooter.birth_year),
      notes: shooter.notes,
    });
  }

  function setArchived(shooter: Shooter, archived: boolean) {
    void send(`/api/v1/shooters/${encodeURIComponent(shooter.id)}`, 'PATCH', { archived });
  }

  const visible = (shooters ?? []).filter((shooter) => showArchived || !shooter.archived);

  return (
    <section className="settings-band shooter-profiles">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Users size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('shooters.eyebrow')}</span>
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
        <div className="settings-empty">{t('shooters.loading')}</div>
      ) : visible.length === 0 ? (
        <div className="settings-empty">{t('shooters.empty')}</div>
      ) : (
        <ul className="shooter-list" aria-label={t('shooters.listLabel')}>
          {visible.map((shooter) => (
            <li key={shooter.id} className={shooter.archived ? 'shooter-row archived' : 'shooter-row'}>
              <div className="shooter-identity">
                <strong>{shooter.name}</strong>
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
              <div className="shooter-actions">
                <button
                  type="button"
                  className="button button-secondary"
                  aria-label={t('shooters.editLabel', { name: shooter.name })}
                  disabled={busy || form !== null}
                  onClick={() => edit(shooter)}
                >
                  <Pencil size={14} /> {t('shooters.edit')}
                </button>
                {shooter.archived ? (
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('shooters.restoreLabel', { name: shooter.name })}
                    disabled={busy}
                    onClick={() => setArchived(shooter, false)}
                  >
                    <ArchiveRestore size={14} /> {t('shooters.restore')}
                  </button>
                ) : (
                  <button
                    type="button"
                    className="button button-secondary"
                    aria-label={t('shooters.archiveLabel', { name: shooter.name })}
                    disabled={busy}
                    onClick={() => setArchived(shooter, true)}
                  >
                    <Archive size={14} /> {t('shooters.archive')}
                  </button>
                )}
              </div>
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
