import { useEffect, useState } from 'react';
import { RotateCw } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import CalibrationProfiles from './CalibrationProfiles';
import { calibrationVersionText } from './calibrationVersionText';
import { t } from './i18n';
import {
  currentCalibrationPath,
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
import { useLatest } from './useLatest';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';

const ROLL = boundsAt('calibration.roll_deg');
const ROLL_FIELD = settingField('calibration.roll_deg');
const ROTATE = settingField('orientation.rotate');
const ROTATION_CHOICES = enumAt<number>('orientation.rotate').map((degrees) => ({
  value: String(degrees),
  label: t('calibration.rotateOption', { degrees }),
}));
const MIRROR_H = settingField('orientation.mirror_h');
const MIRROR_V = settingField('orientation.mirror_v');

/** The current calibration of a target, and its versions with the newest first. */
interface Calibration {
  current: CurrentCalibration | null;
  versions: CalibrationVersion[];
}

async function readCalibration(targetId: string, signal: AbortSignal): Promise<Calibration> {
  const current = await fetchCurrentCalibration(targetId, signal);
  if (!current) return { current, versions: [] };
  const { versions } = await requestJson<{ versions: CalibrationVersion[] }>(
    `/api/v1/calibration-profiles/${encodeURIComponent(current.profile.id)}/versions`,
    { signal },
  );
  return { current, versions: versions.reverse() };
}

/**
 * Settings → Calibration (docs/13 §7.4): manual orientation and roll of the
 * current equipment profile and the target, and the version history. Each
 * apply creates a calibration version (FR-CAL-002, FR-CAL-005, FR-CAL-015).
 * The calibration wizard is above this section (FR-CAL-007).
 */
export default function CalibrationSettings({
  targetId,
  revision,
  onOrientation,
  onStored,
}: {
  targetId: string;
  /** A new value reads the calibration again: the wizard stored a version. */
  revision: number;
  onOrientation: (orientation: PreviewOrientation) => void;
  /** Called after a restored version changed the calibration. */
  onStored: () => void;
}) {
  const calibration = useLoad<Calibration>(currentCalibrationPath(targetId), {
    read: (_, signal) => readCalibration(targetId, signal),
    revision,
  });
  const { data } = calibration;
  // The orientation of the current version; an unchanged value is not sent again.
  const version = data?.current?.version ?? null;
  const stored = orientationOf(version);
  // A new version or another target replaces the values of the fields.
  const subject = `${targetId} ${version?.id}`;
  const [draft, setDraft] = useStateOf<PreviewOrientation>(subject, stored);
  const [roll, setRoll] = useStateOf(subject, String(stored.roll_deg));
  const [busy, setBusy] = useState(false);
  const [saveError, setSaveError] = useStateOf(targetId, '');
  // The profile list keeps its values while the calibration of another target loads.
  const [known, setKnown] = useState<Calibration | null>(null);
  if (data && data !== known) setKnown(data);
  const error =
    saveError || (calibration.error && t('calibration.loadError', { message: calibration.error }));

  const show = useLatest(onOrientation);
  useEffect(() => {
    if (data) show.current(orientationOf(data.current?.version ?? null));
  }, [data, show]);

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
    setSaveError('');
    try {
      await requestJson<CurrentCalibration>('/api/v1/calibration-profiles/current', {
        method: 'PATCH',
        body: JSON.stringify({
          target_id: targetId,
          orientation: { rotate, mirror_h, mirror_v },
          roll_deg,
        }),
      });
      await calibration.reload();
    } catch (reason) {
      setSaveError(t('calibration.saveError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }

  /** An earlier version is current again. */
  function versionStored() {
    void calibration.reload();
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
          disabled={busy || !data}
          onChange={(value) => setDraft((previous) => ({ ...previous, rotate: Number(value) }))}
          onCommit={(value) => void apply({ ...draft, rotate: Number(value) }, roll)}
        />
        <SettingsField
          field={MIRROR_H}
          text={String(draft.mirror_h)}
          label={t('calibration.mirrorH')}
          disabled={busy || !data}
          onChange={(value) => setDraft((previous) => ({ ...previous, mirror_h: value === 'true' }))}
          onCommit={(value) => void apply({ ...draft, mirror_h: value === 'true' }, roll)}
        />
        <SettingsField
          field={MIRROR_V}
          text={String(draft.mirror_v)}
          label={t('calibration.mirrorV')}
          disabled={busy || !data}
          onChange={(value) => setDraft((previous) => ({ ...previous, mirror_v: value === 'true' }))}
          onCommit={(value) => void apply({ ...draft, mirror_v: value === 'true' }, roll)}
        />
        <SettingsField
          field={ROLL_FIELD}
          text={roll}
          label={t('calibration.roll')}
          step={0.1}
          disabled={!data}
          errors={rollValid ? [] : [t('calibration.rollInvalid', { min: ROLL.min, max: ROLL.max })]}
          onChange={setRoll}
          onCommit={(value) => void apply(draft, value)}
        />
      </form>
      {/* Next to the fields: below the version lists, the user did not see it. */}
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
      <ol className="calibration-versions" aria-label={t('calibration.versions')}>
        {data?.versions.length === 0 && (
          <li className="calibration-versions-empty">{t('calibration.noVersions')}</li>
        )}
        {data?.versions.map((version) => (
          <li key={version.id}>{calibrationVersionText(version)}</li>
        ))}
      </ol>
      {(known || calibration.error) && (
        <CalibrationProfiles
          selectedId={known?.current?.profile.id ?? null}
          generation={known?.current?.version?.id ?? ''}
          onRestored={versionStored}
        />
      )}
      <SettingsForm group="holes" />
    </section>
  );
}
