import { useEffect, useState } from 'react';
import { errorMessage, requestJson } from './api';
import CalibrationDiffTable from './CalibrationDiffTable';
import { t } from './i18n';
import type { EquipmentProfile } from './types';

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
  onRestored,
}: {
  /** The profile of the current equipment and target, selected first. */
  selectedId: string | null;
  /** Changes when a new version is stored, so the lists load again. */
  generation: number;
  /** Called after an earlier version was made current again. */
  onRestored: () => void;
}) {
  const [profiles, setProfiles] = useState<Profile[]>([]);
  const [names, setNames] = useState<Record<string, string>>({});
  const [chosen, setChosen] = useState<string | null>(null);
  const [loaded, setLoaded] = useState<{ profileId: string; versions: Version[] } | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    void Promise.all([
      requestJson<{ profiles: Profile[] }>('/api/v1/calibration-profiles'),
      requestJson<{ equipment: EquipmentProfile[] }>('/api/v1/equipment').catch(() => ({ equipment: [] })),
    ])
      .then(([listed, equipment]) => {
        if (!active) return;
        setProfiles(listed.profiles);
        setNames(Object.fromEntries(equipment.equipment.map((item) => [item.id, item.name])));
        setError('');
      })
      .catch(
        (reason: unknown) =>
          active && setError(t('calibration.profilesError', { message: errorMessage(reason) })),
      );
    return () => {
      active = false;
    };
  }, [generation]);

  const profileId = chosen ?? selectedId ?? profiles[0]?.id ?? null;

  // The versions of another profile never show under this one: "Restore"
  // sends the version with the shown profile.
  const listed = loaded?.profileId === profileId ? loaded.versions : null;
  const versions = listed ?? [];

  useEffect(() => {
    if (!profileId) return;
    let active = true;
    void requestJson<{ versions: Version[] }>(
      `/api/v1/calibration-profiles/${encodeURIComponent(profileId)}/versions`,
    )
      .then((answer) => active && setLoaded({ profileId, versions: [...answer.versions].reverse() }))
      .catch(
        (reason: unknown) =>
          active && setError(t('calibration.profilesError', { message: errorMessage(reason) })),
      );
    return () => {
      active = false;
    };
  }, [profileId, generation]);

  const profile = profiles.find((item) => item.id === profileId);
  // The station restores versions only for the current equipment.
  const equipment = profiles.find((item) => item.id === selectedId)?.equipment_id;
  const restorable = profile !== undefined && profile.equipment_id === equipment;

  /** Stores the values of `version` as a new version (FR-CAL-015). */
  async function restore(version: Version) {
    if (!profile) return;
    setBusy(true);
    setError('');
    try {
      await requestJson(`/api/v1/calibration-profiles/${encodeURIComponent(profile.id)}`, {
        method: 'PATCH',
        body: JSON.stringify({ restore_version_id: version.id }),
      });
      setOpen(null);
      onRestored();
    } catch (reason) {
      setError(t('calibration.restoreError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }
  const current = versions.find((version) => version.id === profile?.current_version_id) ?? null;
  const byId = new Map(versions.map((version) => [version.id, version]));
  const label = (item: Profile) =>
    t('calibration.profileLabel', {
      equipment: names[item.equipment_id] ?? item.equipment_id,
      target: item.target_id,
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
          onChange={(event) => {
            setChosen(event.target.value);
            setOpen(null);
          }}
        >
          {profiles.length === 0 && <option value="">{t('calibration.noProfiles')}</option>}
          {profiles.map((item) => (
            <option key={item.id} value={item.id}>
              {label(item)}
            </option>
          ))}
        </select>
      </label>
      {current ? (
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
      ) : (
        listed && profile && <p>{t('calibration.noVersions')}</p>
      )}
      <ol className="calibration-history" aria-label={t('calibration.history')}>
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
                {t('calibration.historyItem', {
                  time: new Date(version.created_utc).toLocaleString(),
                  reason: version.reason,
                })}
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
