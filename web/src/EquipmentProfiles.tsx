import { useState } from 'react';
import { Check, Pencil, Plus, Save, Trash2, Wrench } from 'lucide-react';
import { errorMessage, requestDelete, requestJson } from './api';
import { useSettingsRevision } from './appSettings';
import { changedFields } from './changedFields';
import DeleteConfirm from './DeleteConfirm';
import {
  GUN_TYPES,
  PROJECTILE_MAX_MM,
  parseProjectile,
  setCurrentEquipment,
  useEquipment,
} from './equipment';
import { t } from './i18n';
import SettingsForm from './SettingsForm';
import { useDraft } from './useDraft';
import { useLoad } from './useLoad';
import { live_fire_mode } from '../pkg/oosst_wasm';
import type { EquipmentProfile, GunType } from './types';
import { byName, distinctName } from './nameOrder';
import './ShooterProfiles.css';
import './EquipmentProfiles.css';

/** Form values of a new or edited equipment profile. */
interface EquipmentForm {
  id: string | null;
  name: string;
  gun_type: GunType;
  projectile_mm: string;
  notes: string;
  /** The stored values when the form opened; `null` for a new profile. */
  before: EquipmentFields | null;
}

type EquipmentFields = Pick<EquipmentProfile, 'name' | 'gun_type' | 'projectile_mm' | 'notes'>;

const emptyForm: EquipmentForm = {
  id: null,
  name: '',
  gun_type: 'air_pistol',
  projectile_mm: '',
  notes: '',
  before: null,
};

function gunLabel(gun: GunType): string {
  return t(`equipment.gun.${gun}` as const);
}

/**
 * The fire mode of the live shots of a gun type (FR-PRO-002, FR-SHOT-015):
 * "Live shots: air" or "Live shots: cartridge". The rule is in the core.
 */
export function liveShotsLabel(gun: GunType): string {
  return live_fire_mode(gun) === 'cartridge'
    ? t('equipment.liveShots.cartridge')
    : t('equipment.liveShots.air');
}

/** Shows the name of the current equipment profile in a settings section (FR-PRO-002). */
export function EquipmentNote() {
  const { current } = useEquipment();
  if (!current) return null;
  return <span className="equipment-note">{t('equipment.savedTo', { name: current.name })}</span>;
}

interface EquipmentList {
  equipment: EquipmentProfile[];
  current_id: string | null;
}

/** Reads the profiles and tells the other sections the current one. */
async function readEquipment(path: string, signal: AbortSignal): Promise<EquipmentList> {
  const list = await requestJson<EquipmentList>(path, { signal });
  const current = list.equipment.find((profile) => profile.id === list.current_id);
  setCurrentEquipment(current ? { id: current.id, name: current.name } : null);
  return { ...list, equipment: byName(list.equipment) };
}

/**
 * Reads the current profile for the notes and the sources of the settings
 * sections (FR-PRO-002, FR-SET-012). A session, the Library page or another
 * browser can select another profile, and `revision` then changes.
 */
export function useCurrentEquipment(revision: string): void {
  useLoad<EquipmentList>('/api/v1/equipment', { read: readEquipment, revision });
}

/** Settings → Profiles → Equipment (docs/13 §7.4; FR-PRO-002). */
export default function EquipmentProfiles() {
  const revision = useSettingsRevision();
  const list = useLoad<EquipmentList>('/api/v1/equipment', { read: readEquipment, revision });
  const profiles = list.data?.equipment ?? null;
  const currentId = list.data?.current_id ?? null;
  const [form, setForm] = useDraft<EquipmentForm | null>('equipment.form', null);
  const [deleting, setDeleting] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  async function save(event: React.FormEvent) {
    event.preventDefault();
    if (!form) return;
    const projectile = parseProjectile(form.projectile_mm);
    if ('error' in projectile) {
      setError(t(projectile.error));
      return;
    }
    const fields: EquipmentFields = {
      name: form.name,
      gun_type: form.gun_type,
      projectile_mm: projectile.value,
      notes: form.notes,
    };
    setBusy(true);
    setError('');
    try {
      const path = form.id ? `/api/v1/equipment/${encodeURIComponent(form.id)}` : '/api/v1/equipment';
      const { id } = await requestJson<EquipmentProfile>(path, {
        method: form.id ? 'PATCH' : 'POST',
        body: JSON.stringify(changedFields(form.before, fields)),
      });
      // A text that the user typed during the save stays for the next save.
      setForm((now) => (now === null || now === form ? null : { ...now, id, before: fields }));
      await list.reload();
    } catch (reason) {
      setError(t('equipment.saveError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }

  async function select(profile: EquipmentProfile) {
    setBusy(true);
    setError('');
    try {
      await requestJson('/api/v1/equipment/current', {
        method: 'PUT',
        body: JSON.stringify({ id: profile.id }),
      });
      setCurrentEquipment({ id: profile.id, name: profile.name }, true);
      await list.reload();
    } catch (reason) {
      setError(t('equipment.selectError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }

  /** Deletes a profile. The station refuses a profile with sessions or calibration versions. */
  async function remove(profile: EquipmentProfile) {
    setBusy(true);
    setError('');
    try {
      await requestDelete(`/api/v1/equipment/${encodeURIComponent(profile.id)}`);
      await list.reload();
    } catch (reason) {
      setError(t('equipment.deleteError', { message: errorMessage(reason) }));
    } finally {
      setDeleting(null);
      setBusy(false);
    }
  }

  function edit({ id, name, gun_type, projectile_mm, notes }: EquipmentProfile) {
    setError('');
    setForm({
      id,
      name,
      gun_type,
      projectile_mm: projectile_mm === null ? '' : String(projectile_mm),
      notes,
      before: { name, gun_type, projectile_mm, notes },
    });
  }

  return (
    <section className="settings-band shooter-profiles equipment-profiles">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Wrench size={17} />
        </span>
        <div>
          <h2>{t('equipment.title')}</h2>
        </div>
        <button
          type="button"
          className="button button-secondary"
          disabled={busy || form !== null}
          onClick={() => setForm(emptyForm)}
        >
          <Plus size={15} /> {t('equipment.new')}
        </button>
      </div>

      {form && (
        <form
          className="shooter-form"
          aria-label={form.id ? t('equipment.formEdit') : t('equipment.formNew')}
          onSubmit={(event) => void save(event)}
        >
          <label>
            {t('equipment.name')}
            <input
              value={form.name}
              required
              maxLength={80}
              onChange={(event) => setForm({ ...form, name: event.target.value })}
            />
          </label>
          <div className="equipment-gun">
            <label>
              {t('equipment.gunType')}
              <select
                value={form.gun_type}
                aria-describedby="equipment-live-mode"
                onChange={(event) => setForm({ ...form, gun_type: event.target.value as GunType })}
              >
                {GUN_TYPES.map((gun) => (
                  <option key={gun} value={gun}>
                    {gunLabel(gun)}
                  </option>
                ))}
              </select>
            </label>
            <small className="equipment-live-mode" id="equipment-live-mode">
              {liveShotsLabel(form.gun_type)}
            </small>
          </div>
          <label title={t('equipment.projectileHelp')}>
            {t('equipment.projectile')}
            <input
              type="number"
              min={0}
              max={PROJECTILE_MAX_MM}
              step="any"
              placeholder={t('equipment.projectileHelp')}
              value={form.projectile_mm}
              onChange={(event) => setForm({ ...form, projectile_mm: event.target.value })}
            />
          </label>
          <label className="shooter-notes">
            {t('equipment.notes')}
            <textarea
              value={form.notes}
              maxLength={2000}
              rows={2}
              onChange={(event) => setForm({ ...form, notes: event.target.value })}
            />
          </label>
          <div className="shooter-form-actions">
            <button
              type="button"
              className="button button-secondary"
              onClick={() => {
                setForm(null);
                setError('');
              }}
            >
              {t('equipment.cancel')}
            </button>
            <button type="submit" className="button button-primary" disabled={busy}>
              <Save size={15} /> {t('equipment.save')}
            </button>
          </div>
        </form>
      )}

      {profiles === null ? (
        list.loading && <div className="settings-empty">{t('equipment.loading')}</div>
      ) : profiles.length === 0 ? (
        <div className="settings-empty">{t('equipment.empty')}</div>
      ) : (
        <ul className="shooter-list" aria-label={t('equipment.listLabel')}>
          {profiles.map((profile) => {
            const current = profile.id === currentId;
            const name = distinctName(profile, profiles);
            return (
              <li key={profile.id} className="shooter-row">
                <div className="shooter-identity">
                  <strong>{name}</strong>
                  {current && <span className="shooter-tag">{t('equipment.currentTag')}</span>}
                  <span className="shooter-meta">
                    {profile.projectile_mm === null
                      ? t('equipment.summaryDefault', { gun: gunLabel(profile.gun_type) })
                      : t('equipment.summary', {
                          gun: gunLabel(profile.gun_type),
                          mm: profile.projectile_mm.toFixed(2),
                        })}
                  </span>
                  {profile.notes && <span className="shooter-meta">{profile.notes}</span>}
                </div>
                {deleting === profile.id ? (
                  <DeleteConfirm
                    question={t('equipment.deleteConfirm', { name })}
                    cancelText={t('equipment.cancel')}
                    confirmText={t('equipment.deleteYes')}
                    busy={busy}
                    onCancel={() => setDeleting(null)}
                    onConfirm={() => void remove(profile)}
                  />
                ) : (
                  <div className="shooter-actions">
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('equipment.editLabel', { name })}
                      disabled={busy || form !== null}
                      onClick={() => edit(profile)}
                    >
                      <Pencil size={14} /> {t('equipment.edit')}
                    </button>
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('equipment.selectLabel', { name })}
                      disabled={busy || current}
                      onClick={() => void select(profile)}
                    >
                      <Check size={14} /> {t('equipment.select')}
                    </button>
                    <button
                      type="button"
                      className="button button-secondary"
                      aria-label={t('equipment.deleteLabel', { name })}
                      disabled={busy || current || form !== null}
                      onClick={() => setDeleting(profile.id)}
                    >
                      <Trash2 size={14} /> {t('equipment.delete')}
                    </button>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}

      {/* The lens of the current profile: start values of the lens calculator (FR-TOOL-004). */}
      <SettingsForm group="lens" />
      {(error || list.error) && (
        <div className="settings-warning" role="alert">
          {error || t('equipment.loadError', { message: list.error ?? '' })}
        </div>
      )}
    </section>
  );
}
