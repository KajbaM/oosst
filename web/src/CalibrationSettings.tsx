import { useEffect, useState } from 'react';
import { RotateCw } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import CalibrationWizard from './CalibrationWizard';
import { t } from './i18n';
import type { PreviewOrientation } from './previewOrientation';
import { boundsAt, defaultAt, enumAt } from './settingsSchema';

interface CalibrationVersion {
  id: string;
  created_utc: string;
  reason: string;
  params: { orientation: Omit<PreviewOrientation, 'roll_deg'>; roll_deg: number; zero_mm: [number, number] };
}
interface CurrentCalibration {
  profile: { id: string };
  version: CalibrationVersion | null;
}

const ROLL = boundsAt('calibration.roll_deg');
const ROTATIONS = enumAt<number>('orientation.rotate');
/** The camera path without a version uses the default orientation and roll (docs/10 §8). */
const DEFAULT: PreviewOrientation = {
  rotate: defaultAt<number>('orientation.rotate'),
  mirror_h: defaultAt<boolean>('orientation.mirror_h'),
  mirror_v: defaultAt<boolean>('orientation.mirror_v'),
  roll_deg: defaultAt<number>('calibration.roll_deg'),
};

function orientationOf(version: CalibrationVersion | null): PreviewOrientation {
  return version ? { ...version.params.orientation, roll_deg: version.params.roll_deg } : DEFAULT;
}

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
  wizard = true,
}: {
  targetId: string;
  deviceId: string;
  onOrientation: (orientation: PreviewOrientation) => void;
  /** False hides the wizard: only the owner runs it (FR-NET-003). */
  wizard?: boolean;
}) {
  const [draft, setDraft] = useState<PreviewOrientation>(DEFAULT);
  const [roll, setRoll] = useState(String(DEFAULT.roll_deg));
  const [versions, setVersions] = useState<CalibrationVersion[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  // A stored wizard version loads the versions again.
  const [generation, setGeneration] = useState(0);

  async function load(current: CurrentCalibration | null) {
    const orientation = orientationOf(current?.version ?? null);
    setDraft(orientation);
    setRoll(String(orientation.roll_deg));
    onOrientation(orientation);
    if (!current) return setVersions([]);
    const listed = await requestJson<{ versions: CalibrationVersion[] }>(
      `/api/v1/calibration-profiles/${encodeURIComponent(current.profile.id)}/versions`,
    );
    setVersions([...listed.versions].reverse());
  }

  useEffect(() => {
    setError('');
    void fetch(`/api/v1/calibration-profiles/current?target_id=${encodeURIComponent(targetId)}`)
      .then(async (response) => {
        if (response.status === 404) return load(null);
        if (!response.ok) throw new Error(await response.text());
        return load((await response.json()) as CurrentCalibration);
      })
      .catch((reason: unknown) => setError(t('calibration.loadError', { message: errorMessage(reason) })));
    // `load` changes on each render; the target is the only input.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [targetId, generation]);

  const rollValue = Number(roll);
  const rollValid = roll.trim() !== '' && rollValue >= ROLL.min && rollValue <= ROLL.max;

  async function apply(event: React.FormEvent) {
    event.preventDefault();
    if (!rollValid) return;
    setBusy(true);
    setError('');
    try {
      const { rotate, mirror_h, mirror_v } = draft;
      const current = await requestJson<CurrentCalibration>('/api/v1/calibration-profiles/current', {
        method: 'PATCH',
        body: JSON.stringify({
          target_id: targetId,
          orientation: { rotate, mirror_h, mirror_v },
          roll_deg: rollValue,
        }),
      });
      await load(current);
    } catch (reason) {
      setError(t('calibration.saveError', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="settings-band" aria-labelledby="calibration-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <RotateCw size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('calibration.eyebrow')}</span>
          <h2 id="calibration-title">{t('calibration.title')}</h2>
        </div>
      </div>
      <form className="calibration-orientation-row" onSubmit={(event) => void apply(event)}>
        <label>
          {t('calibration.rotate')}
          <select
            value={draft.rotate}
            onChange={(event) => setDraft({ ...draft, rotate: Number(event.target.value) })}
          >
            {ROTATIONS.map((rotate) => (
              <option key={rotate} value={rotate}>
                {t('calibration.rotateOption', { degrees: rotate })}
              </option>
            ))}
          </select>
        </label>
        <label>
          <input
            type="checkbox"
            checked={draft.mirror_h}
            onChange={(event) => setDraft({ ...draft, mirror_h: event.target.checked })}
          />
          {t('calibration.mirrorH')}
        </label>
        <label>
          <input
            type="checkbox"
            checked={draft.mirror_v}
            onChange={(event) => setDraft({ ...draft, mirror_v: event.target.checked })}
          />
          {t('calibration.mirrorV')}
        </label>
        <label>
          {t('calibration.roll')}
          <input
            type="number"
            min={ROLL.min}
            max={ROLL.max}
            step="0.1"
            aria-invalid={!rollValid}
            value={roll}
            onChange={(event) => setRoll(event.target.value)}
          />
        </label>
        <button className="button button-secondary" type="submit" disabled={busy || !rollValid}>
          {t('calibration.apply')}
        </button>
      </form>
      {!rollValid && (
        <div className="settings-warning" role="alert">
          {t('calibration.rollInvalid', { min: ROLL.min, max: ROLL.max })}
        </div>
      )}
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
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
      {wizard && (
        <CalibrationWizard
          targetId={targetId}
          deviceId={deviceId}
          onVersion={() => setGeneration((value) => value + 1)}
        />
      )}
    </section>
  );
}
