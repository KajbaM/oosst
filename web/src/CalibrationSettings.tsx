import { useEffect, useRef, useState } from 'react';
import { RotateCw } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import CalibrationProfiles from './CalibrationProfiles';
import CalibrationWizard from './CalibrationWizard';
import { t } from './i18n';
import {
  DEFAULT_ORIENTATION as DEFAULT,
  fetchCurrentCalibration,
  orientationOf,
  type CalibrationVersion,
  type CurrentCalibration,
  type PreviewOrientation,
} from './previewOrientation';
import { boundsAt, enumAt } from './settingsSchema';
import HelpLink from './HelpLink';
import SettingsField from './SettingsField';
import SettingsForm from './SettingsForm';
import { settingField } from './settingFields';

const ROLL = boundsAt('calibration.roll_deg');
const ROLL_FIELD = settingField('calibration.roll_deg');
const ROTATE = settingField('orientation.rotate');
const ROTATION_CHOICES = enumAt<number>('orientation.rotate').map((degrees) => ({
  value: String(degrees),
  label: t('calibration.rotateOption', { degrees }),
}));
const MIRROR_H = settingField('orientation.mirror_h');
const MIRROR_V = settingField('orientation.mirror_v');

/**
 * Settings → Calibration (docs/13 §7.4): manual orientation and roll of the
 * current equipment profile and the target, and the version history. Each
 * apply creates a calibration version (FR-CAL-002, FR-CAL-005, FR-CAL-015).
 * The calibration wizard runs here too (FR-CAL-007).
 */
export default function CalibrationSettings({
  targetId,
  deviceId,
  onOrientation,
  onStored,
  wizard = true,
}: {
  targetId: string;
  deviceId: string;
  onOrientation: (orientation: PreviewOrientation) => void;
  /** Called after a wizard result or a restored version changed the calibration. */
  onStored: () => void;
  /** False hides the wizard: only the owner runs it (FR-NET-003). */
  wizard?: boolean;
}) {
  const [draft, setDraft] = useState<PreviewOrientation>(DEFAULT);
  // The orientation of the current version; an unchanged value is not sent again.
  const [stored, setStored] = useState<PreviewOrientation>(DEFAULT);
  const [roll, setRoll] = useState(String(DEFAULT.roll_deg));
  const [versions, setVersions] = useState<CalibrationVersion[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // A stored wizard version loads the versions again.
  const [generation, setGeneration] = useState(0);
  // The profile of the current equipment and target, and a counter of the
  // loads, so the profile list reads a new version (FR-SET-005).
  const [profileId, setProfileId] = useState<string | null>(null);
  const [loads, setLoads] = useState(0);

  // The target of the last request: an answer for a former target is late.
  const wantedTarget = useRef(targetId);

  async function load(current: CurrentCalibration | null) {
    if (wantedTarget.current !== targetId) return;
    const orientation = orientationOf(current?.version ?? null);
    setDraft(orientation);
    setStored(orientation);
    setRoll(String(orientation.roll_deg));
    onOrientation(orientation);
    setProfileId(current?.profile.id ?? null);
    setLoads((value) => value + 1);
    if (!current) return setVersions([]);
    const listed = await requestJson<{ versions: CalibrationVersion[] }>(
      `/api/v1/calibration-profiles/${encodeURIComponent(current.profile.id)}/versions`,
    );
    if (wantedTarget.current === targetId) setVersions([...listed.versions].reverse());
  }

  useEffect(() => {
    wantedTarget.current = targetId;
    setError('');
    void fetchCurrentCalibration(targetId)
      .then(load)
      .catch((reason: unknown) => setError(t('calibration.loadError', { message: errorMessage(reason) })));
    // `load` changes on each render; the target is the only input.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [targetId, generation]);

  const rollValue = Number(roll);
  const rollValid = roll.trim() !== '' && rollValue >= ROLL.min && rollValue <= ROLL.max;

  /**
   * Applies a valid orientation at once (owner decision 2026-12-16): each
   * change creates a calibration version. An invalid roll is not sent.
   */
  async function apply(next: PreviewOrientation, rollText: string) {
    const roll_deg = Number(rollText);
    if (rollText.trim() === '' || !(roll_deg >= ROLL.min && roll_deg <= ROLL.max)) return;
    const { rotate, mirror_h, mirror_v } = next;
    if (
      rotate === stored.rotate &&
      mirror_h === stored.mirror_h &&
      mirror_v === stored.mirror_v &&
      roll_deg === stored.roll_deg
    )
      return;
    setBusy(true);
    setError('');
    try {
      const current = await requestJson<CurrentCalibration>('/api/v1/calibration-profiles/current', {
        method: 'PATCH',
        body: JSON.stringify({
          target_id: targetId,
          orientation: { rotate, mirror_h, mirror_v },
          roll_deg,
        }),
      });
      await load(current);
    } catch (reason) {
      setError(t('calibration.saveError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }

  /** The wizard stored a version, or an earlier version is current again. */
  function versionStored() {
    setGeneration((value) => value + 1);
    onStored();
  }

  return (
    <section className="settings-band" aria-labelledby="calibration-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <RotateCw size={17} />
        </span>
        <div>
          <h2 id="calibration-title">{t('calibration.title')}</h2>
        </div>
        <HelpLink page="calibration" label={t('help.calibration')} />
      </div>
      <form className="settings-fields" onSubmit={(event) => event.preventDefault()}>
        <SettingsField
          field={ROTATE}
          text={String(draft.rotate)}
          label={t('calibration.rotate')}
          choices={ROTATION_CHOICES}
          disabled={busy}
          onChange={(value) => setDraft((previous) => ({ ...previous, rotate: Number(value) }))}
          onCommit={(value) => void apply({ ...draft, rotate: Number(value) }, roll)}
        />
        <SettingsField
          field={MIRROR_H}
          text={String(draft.mirror_h)}
          label={t('calibration.mirrorH')}
          disabled={busy}
          onChange={(value) => setDraft((previous) => ({ ...previous, mirror_h: value === 'true' }))}
          onCommit={(value) => void apply({ ...draft, mirror_h: value === 'true' }, roll)}
        />
        <SettingsField
          field={MIRROR_V}
          text={String(draft.mirror_v)}
          label={t('calibration.mirrorV')}
          disabled={busy}
          onChange={(value) => setDraft((previous) => ({ ...previous, mirror_v: value === 'true' }))}
          onCommit={(value) => void apply({ ...draft, mirror_v: value === 'true' }, roll)}
        />
        <SettingsField
          field={ROLL_FIELD}
          text={roll}
          label={t('calibration.roll')}
          step={0.1}
          errors={rollValid ? [] : [t('calibration.rollInvalid', { min: ROLL.min, max: ROLL.max })]}
          onChange={setRoll}
          onCommit={(value) => void apply(draft, value)}
        />
      </form>
      <ol className="calibration-versions" aria-label={t('calibration.versions')}>
        {versions.length === 0 && <li>{t('calibration.noVersions')}</li>}
        {versions.map((version) => (
          <li key={version.id}>
            {t('calibration.versionSummary', {
              time: new Date(version.created_utc).toLocaleString(),
              reason: version.reason,
              rotate: version.params.orientation.rotate,
              roll: version.params.roll_deg,
              x: version.params.zero_mm[0],
              y: version.params.zero_mm[1],
            })}
          </li>
        ))}
      </ol>
      <CalibrationProfiles selectedId={profileId} generation={loads} onRestored={versionStored} />
      <SettingsForm group="holes" />
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
      {wizard && <CalibrationWizard targetId={targetId} deviceId={deviceId} onVersion={versionStored} />}
    </section>
  );
}
