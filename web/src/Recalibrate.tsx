import { useEffect, useState } from 'react';
import { Check, X } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import { t } from './i18n';
import type { MessageKey } from './i18n';
import type { CorrectionScope } from './ShotCorrection';
import type { PreviewOrientation } from './previewOrientation';
import { boundsAt, defaultAt, enumAt, settingAt } from './settingsSchema';

interface CalibrationVersion {
  id: string;
  created_utc: string;
  reason: string;
  params: { orientation: Omit<PreviewOrientation, 'roll_deg'>; roll_deg: number; zero_mm: [number, number] };
}
/** The result of `POST /api/v1/sessions/{id}/recalibrate` (docs/17 §4.4). */
export interface RecalibrationResult {
  scope: CorrectionScope;
  first_shot: number;
  moved_shots: number[];
}

// Ranges, options and defaults come from the settings schema (A3).
const ROLL = boundsAt('calibration.roll_deg');
const ROTATIONS = enumAt<number>('orientation.rotate');
const SCALE_ABOVE = settingAt('calibration.scale_locked_px_per_mm')?.exclusiveMinimum ?? 0;
const DEFAULT_ORIENTATION: Omit<PreviewOrientation, 'roll_deg'> = {
  rotate: defaultAt<number>('orientation.rotate'),
  mirror_h: defaultAt<boolean>('orientation.mirror_h'),
  mirror_v: defaultAt<boolean>('orientation.mirror_v'),
};
const SCOPES: { value: CorrectionScope; label: MessageKey }[] = [
  { value: 'from_shot', label: 'recalibrate.scope.fromShot' },
  { value: 'series', label: 'recalibrate.scope.series' },
  { value: 'session', label: 'recalibrate.scope.session' },
];

/**
 * Recalibration of an ended or recovered session in History (FR-CAL-014,
 * FR-DATA-007; docs/10 §6.7, docs/13 §6.4): restore an earlier version of
 * the session's calibration profile, or change the orientation, the roll
 * or the locked scale. The station recomputes the shots in the scope from
 * the raw detections.
 */
export default function Recalibrate({
  sessionId,
  shotNumber,
  shotLabel,
  profileId,
  rawDetections,
  onApplied,
  onCancel,
}: {
  sessionId: string;
  /** The selected valid shot; `null` selects the last valid shot. */
  shotNumber: number | null;
  /** The shown number of the selected shot (FR-SES-006). */
  shotLabel?: string | null;
  profileId: string | null;
  rawDetections: boolean;
  onApplied: (result: RecalibrationResult) => void;
  onCancel: () => void;
}) {
  const [scope, setScope] = useState<CorrectionScope>('session');
  const [mode, setMode] = useState<'restore' | 'change'>('restore');
  const [versions, setVersions] = useState<CalibrationVersion[]>([]);
  const [versionId, setVersionId] = useState('');
  const [orientation, setOrientation] = useState<typeof DEFAULT_ORIENTATION | null>(null);
  const [roll, setRoll] = useState('');
  const [scale, setScale] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  useEffect(() => {
    setVersions([]);
    setVersionId('');
    if (!profileId) return;
    let active = true;
    void requestJson<{ versions: CalibrationVersion[] }>(
      `/api/v1/calibration-profiles/${encodeURIComponent(profileId)}/versions`,
    )
      .then((listed) => {
        if (!active) return;
        const newest = [...listed.versions].reverse();
        setVersions(newest);
        setVersionId(newest[0]?.id ?? '');
      })
      .catch((reason: unknown) => {
        if (active) setError(t('recalibrate.error', { message: errorMessage(reason) }));
      });
    return () => {
      active = false;
    };
  }, [profileId]);

  const rollValue = Number(roll);
  const rollValid = roll.trim() === '' || (rollValue >= ROLL.min && rollValue <= ROLL.max);
  const scaleValue = Number(scale);
  const scaleValid = scale.trim() === '' || (Number.isFinite(scaleValue) && scaleValue > SCALE_ABOVE);
  const changed = orientation !== null || roll.trim() !== '' || scale.trim() !== '';
  const ready =
    rawDetections && !busy && (mode === 'restore' ? versionId !== '' : changed && rollValid && scaleValid);
  const shot =
    shotNumber === null
      ? t('recalibrate.lastShot')
      : t('recalibrate.shot', { number: shotLabel ?? shotNumber });

  async function apply(event: React.FormEvent) {
    event.preventDefault();
    if (!ready) return;
    setBusy(true);
    setError('');
    const change = {
      ...(orientation && { orientation }),
      ...(roll.trim() !== '' && { roll_deg: rollValue }),
      ...(scale.trim() !== '' && { s_locked: scaleValue }),
    };
    try {
      const result = await requestJson<RecalibrationResult>(
        `/api/v1/sessions/${encodeURIComponent(sessionId)}/recalibrate`,
        {
          method: 'POST',
          body: JSON.stringify({
            ...(shotNumber !== null && { shot_number: shotNumber }),
            scope,
            ...(mode === 'restore' ? { version_id: versionId } : { change }),
          }),
        },
      );
      onApplied(result);
    } catch (reason) {
      setError(t('recalibrate.error', { message: errorMessage(reason) }));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      className="recalibrate-panel"
      aria-label={t('recalibrate.title')}
      onSubmit={(event) => void apply(event)}
    >
      <strong>{t('recalibrate.title')}</strong>
      {rawDetections ? (
        <p>{t('recalibrate.intro')}</p>
      ) : (
        <div className="dialog-error" role="status">
          {t('recalibrate.noRaw')}
        </div>
      )}
      <fieldset className="correction-scopes">
        <legend>{t('recalibrate.scope')}</legend>
        {SCOPES.map((option) => (
          <label key={option.value}>
            <input
              type="radio"
              name="recalibrate-scope"
              checked={scope === option.value}
              onChange={() => setScope(option.value)}
            />
            {t(option.label, { shot })}
          </label>
        ))}
      </fieldset>
      <fieldset className="correction-scopes">
        <legend>{t('recalibrate.calibration')}</legend>
        <label>
          <input
            type="radio"
            name="recalibrate-mode"
            checked={mode === 'restore'}
            onChange={() => setMode('restore')}
          />
          {t('recalibrate.restore')}
        </label>
        {mode === 'restore' &&
          (versions.length ? (
            <select
              aria-label={t('recalibrate.version')}
              value={versionId}
              onChange={(event) => setVersionId(event.target.value)}
            >
              {versions.map((version) => (
                <option key={version.id} value={version.id}>
                  {t('calibration.versionSummary', {
                    time: new Date(version.created_utc).toLocaleString(),
                    reason: version.reason,
                    rotate: version.params.orientation.rotate,
                    roll: version.params.roll_deg,
                    x: version.params.zero_mm[0],
                    y: version.params.zero_mm[1],
                  })}
                </option>
              ))}
            </select>
          ) : (
            <span>{t('recalibrate.noVersions')}</span>
          ))}
        <label>
          <input
            type="radio"
            name="recalibrate-mode"
            checked={mode === 'change'}
            onChange={() => setMode('change')}
          />
          {t('recalibrate.change')}
        </label>
      </fieldset>
      {mode === 'change' && (
        <div className="calibration-orientation-row">
          <label>
            <input
              type="checkbox"
              checked={orientation !== null}
              onChange={(event) =>
                setOrientation(
                  event.target.checked
                    ? { ...(versions[0]?.params.orientation ?? DEFAULT_ORIENTATION) }
                    : null,
                )
              }
            />
            {t('recalibrate.changeOrientation')}
          </label>
          {orientation && (
            <>
              <label>
                {t('calibration.rotate')}
                <select
                  value={orientation.rotate}
                  onChange={(event) => setOrientation({ ...orientation, rotate: Number(event.target.value) })}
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
                  checked={orientation.mirror_h}
                  onChange={(event) => setOrientation({ ...orientation, mirror_h: event.target.checked })}
                />
                {t('calibration.mirrorH')}
              </label>
              <label>
                <input
                  type="checkbox"
                  checked={orientation.mirror_v}
                  onChange={(event) => setOrientation({ ...orientation, mirror_v: event.target.checked })}
                />
                {t('calibration.mirrorV')}
              </label>
            </>
          )}
          <label>
            {t('calibration.roll')}
            <input
              type="number"
              min={ROLL.min}
              max={ROLL.max}
              step="0.1"
              placeholder={t('recalibrate.noChange')}
              aria-invalid={!rollValid}
              value={roll}
              onChange={(event) => setRoll(event.target.value)}
            />
          </label>
          <label>
            {t('recalibrate.scale')}
            <input
              type="number"
              min={SCALE_ABOVE}
              step="0.01"
              placeholder={t('recalibrate.noChange')}
              aria-invalid={!scaleValid}
              value={scale}
              onChange={(event) => setScale(event.target.value)}
            />
          </label>
        </div>
      )}
      {!rollValid && (
        <div className="dialog-error" role="alert">
          {t('calibration.rollInvalid', { min: ROLL.min, max: ROLL.max })}
        </div>
      )}
      {!scaleValid && (
        <div className="dialog-error" role="alert">
          {t('recalibrate.scaleInvalid', { min: SCALE_ABOVE })}
        </div>
      )}
      {error && (
        <div className="dialog-error" role="alert">
          {error}
        </div>
      )}
      <div className="correction-actions">
        <button className="button button-primary" type="submit" disabled={!ready}>
          <Check size={15} /> {t('recalibrate.apply')}
        </button>
        <button className="button button-secondary" type="button" onClick={onCancel}>
          <X size={15} /> {t('recalibrate.cancel')}
        </button>
      </div>
    </form>
  );
}
