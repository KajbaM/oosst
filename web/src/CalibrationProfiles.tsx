import { useState } from 'react';
import { errorMessage, requestJson } from './api';
import CalibrationDiffTable from './CalibrationDiffTable';
import { calibrationVersionText } from './calibrationVersionText';
import { t } from './i18n';
import { distinctName } from './nameOrder';
import type { EquipmentProfile } from './types';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';

interface Profile {
  id: string;
  equipment_id: string;
  target_id: string;
  current_version_id: string | null;
  created_utc: string;
}

interface Version {
  id: string;
  created_utc: string;
  reason: string;
  parent_id: string | null;
  params: Record<string, unknown> & {
    scale?: { mode?: string; s_locked?: number | null };
    roll_deg?: number;
    zero_mm?: [number, number];
    av_offset_us?: number;
    orientation?: { rotate?: number; mirror_h?: boolean; mirror_v?: boolean };
  };
}

/**
 * Settings → Calibration: the calibration profiles of every equipment and
 * target, the current values of the selected profile, and its versions
 * with the changes against the previous version (FR-SET-005, docs/13
 * §7.4, §7.5).
 */
export default function CalibrationProfiles({
  selectedId,
  generation,
  targets,
  onRestored,
}: {
  /** The profile of the current equipment and target, selected first. */
  selectedId: string | null;
  /** Changes when a new version is stored, so the lists load again. */
  generation: string | number;
  /** The target list: an unknown target shows its id. */
  targets: { id: string; name: string }[];
  /** Called after an earlier version was made current again. */
  onRestored: () => void;
}) {
  const [chosen, setChosen] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const list = useLoad<{ profiles: Profile[] }>('/api/v1/calibration-profiles', { revision: generation });
  // Without the names, the list shows the ids of the equipment.
  const equipmentList = useLoad<{ equipment: EquipmentProfile[]; current_id: string | null }>(
    '/api/v1/equipment',
    { revision: generation },
  );
  const names = Object.fromEntries(
    equipmentList.data?.equipment.map((item, _, all) => [item.id, distinctName(item, all)]) ?? [],
  );
  const profiles = list.data?.profiles ?? [];
  const profileId = chosen ?? selectedId ?? profiles[0]?.id ?? null;
  const profile = profiles.find((item) => item.id === profileId);
  const [open, setOpen] = useStateOf<string | null>(profileId, null);
  const [restoreError, setRestoreError] = useStateOf(profileId, '');

  // The versions of another profile never show under this one: "Restore"
  // sends the version with the shown profile.
  const listed = useLoad<{ versions: Version[] }>(
    profile ? `/api/v1/calibration-profiles/${encodeURIComponent(profile.id)}/versions` : null,
    { revision: profile?.current_version_id ?? undefined },
  );
  const versions = [...(listed.data?.versions ?? [])].reverse();
  const loadError = list.error ?? listed.error;
  const error = restoreError || (loadError && t('calibration.profilesError', { message: loadError }));

  // The station restores versions only for the current equipment.
  const restorable = profile !== undefined && profile.equipment_id === equipmentList.data?.current_id;

  /** Stores the values of `version` as a new version (FR-CAL-015). */
  async function restore(version: Version) {
    if (!profile) return;
    setBusy(true);
    setRestoreError('');
    try {
      await requestJson(`/api/v1/calibration-profiles/${encodeURIComponent(profile.id)}`, {
        method: 'PATCH',
        body: JSON.stringify({ restore_version_id: version.id }),
      });
      setOpen(null);
      // `generation` does not change for a profile of another target.
      await list.reload();
      onRestored();
    } catch (reason) {
      setRestoreError(t('calibration.restoreError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }
  const current = versions.find((version) => version.id === profile?.current_version_id) ?? null;
  const byId = new Map(versions.map((version) => [version.id, version]));
  const label = (item: Profile) =>
    t('calibration.profileLabel', {
      equipment: names[item.equipment_id] ?? item.equipment_id,
      target: targets.find((target) => target.id === item.target_id)?.name ?? item.target_id,
    });

  return (
    <div className="calibration-profiles">
      <label>
        {t('calibration.profile')}
        <select
          className="settings-control"
          aria-label={t('calibration.profile')}
          value={profileId ?? ''}
          disabled={profiles.length === 0}
          onChange={(event) => setChosen(event.target.value)}
        >
          {profiles.length === 0 && <option value="">{t('calibration.noProfiles')}</option>}
          {profiles.map((item) => (
            <option key={item.id} value={item.id}>
              {label(item)}
            </option>
          ))}
        </select>
      </label>
      {current && (
        <dl className="calibration-current" aria-label={t('calibration.currentValues')}>
          <div>
            <dt>{t('calibration.current.scale')}</dt>
            <dd data-field="scale">
              {current.params.scale?.s_locked != null
                ? t('calibration.current.scaleLocked', {
                    mode: current.params.scale.mode ?? '--',
                    scale: current.params.scale.s_locked.toFixed(3),
                  })
                : (current.params.scale?.mode ?? '--')}
            </dd>
          </div>
          <div>
            <dt>{t('calibration.current.zero')}</dt>
            <dd data-field="zero">
              {t('calibration.current.zeroValue', {
                x: (current.params.zero_mm?.[0] ?? 0).toFixed(2),
                y: (current.params.zero_mm?.[1] ?? 0).toFixed(2),
              })}
            </dd>
          </div>
          <div>
            <dt>{t('calibration.current.roll')}</dt>
            <dd data-field="roll">
              {t('calibration.current.rollValue', { roll: (current.params.roll_deg ?? 0).toFixed(2) })}
            </dd>
          </div>
          <div>
            <dt>{t('calibration.current.avOffset')}</dt>
            <dd data-field="av_offset">
              {t('calibration.current.avValue', {
                ms: ((current.params.av_offset_us ?? 0) / 1000).toFixed(1),
              })}
            </dd>
          </div>
        </dl>
      )}
      <ol className="calibration-history" aria-label={t('calibration.versions')}>
        {/* Without a profile, no version can exist. */}
        {(profile ? listed.data : list.data) && versions.length === 0 && (
          <li className="calibration-versions-empty">{t('calibration.noVersions')}</li>
        )}
        {versions.map((version, index) => {
          const parent = (version.parent_id && byId.get(version.parent_id)) || versions[index + 1] || null;
          return (
            <li key={version.id} data-version-id={version.id}>
              <button
                type="button"
                className="link-button"
                aria-expanded={open === version.id}
                onClick={() => setOpen(open === version.id ? null : version.id)}
              >
                {calibrationVersionText(version)}
                {version.id === profile?.current_version_id && ` · ${t('calibration.currentMark')}`}
              </button>
              {open === version.id && (
                <>
                  <CalibrationDiffTable
                    label={t('calibration.changes')}
                    before={parent?.params ?? null}
                    after={version.params}
                  />
                  {version.id !== profile?.current_version_id && (
                    <button
                      type="button"
                      className="button button-secondary"
                      disabled={busy || !restorable}
                      title={restorable ? undefined : t('calibration.restoreOtherEquipment')}
                      onClick={() => void restore(version)}
                    >
                      {t('calibration.restore')}
                    </button>
                  )}
                </>
              )}
            </li>
          );
        })}
      </ol>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </div>
  );
}
