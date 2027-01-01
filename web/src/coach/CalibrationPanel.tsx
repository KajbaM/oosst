import { useState, type FormEvent } from 'react';
import { MousePointerClick } from 'lucide-react';
import { t, type MessageKey } from '../i18n';
import NudgePad, { type ZeroScope } from '../NudgePad';
import ShotCorrection, { type CorrectionScope } from '../ShotCorrection';
import { useAppSetting } from '../appSettings';
import { acceptsShotEdits, sessionRuns } from '../readiness';
import { settingAt } from '../settingsSchema';
import { shotsOnFace } from '../sessionFace';
import LiveTargetView from '../LiveTargetView';
import type { AimPoint } from '../types';
import type { CoachPanelProps } from './panels';
import { useStateOf } from '../useStateOf';
import { fixed } from '../decimalText';

const SCOPES: { value: ZeroScope; label: MessageKey }[] = [
  { value: 'from_now', label: 'coach.calibration.scope.fromNow' },
  { value: 'series', label: 'coach.calibration.scope.series' },
  { value: 'session', label: 'coach.calibration.scope.session' },
];

/**
 * The scope of the last-shot correction prompt for a zero scope. "From
 * now" leaves the corrected shot where it was, so the prompt starts with
 * "from the corrected shot" (docs/10 §6.7).
 */
const CORRECTION_SCOPE: Record<ZeroScope, CorrectionScope> = {
  from_now: 'from_shot',
  series: 'series',
  session: 'session',
};

// The number of MPI shots: default and range of `calibration.mpi_shots` (A3).
const mpiShots = settingAt('calibration.mpi_shots');
const MPI_MIN = mpiShots?.minimum ?? 0;
const MPI_MAX = mpiShots?.maximum ?? 0;

interface MpiZeroResult {
  correction: { dx_mm: number; dy_mm: number; large: boolean };
}

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/**
 * The calibration panel of the Coach view (FR-COACH-008, docs/13 §5.2).
 * One scope selector applies to the nudge and to the MPI zero, and it is
 * the first choice of the last-shot correction prompt. The nudge pad and
 * the last-shot correction are the components of the Live view. MPI zero
 * sends `calib.mpi_zero {last_n, scope}` to the session actor. A role
 * without the calibration commands sees the target and no control.
 */
export default function CalibrationPanel({ context }: CoachPanelProps) {
  const { snapshot, target, calibrationAccess: access } = context;
  // The first values are the settings of the station (docs/13 §5.2).
  const defaultScope = useAppSetting<ZeroScope>('calibration.default_scope');
  const defaultCount = useAppSetting<number>('calibration.mpi_shots');
  const [chosenScope, setScope] = useState<ZeroScope | null>(null);
  const [typedCount, setCount] = useState<string | null>(null);
  const scope = chosenScope ?? defaultScope;
  const count = typedCount ?? String(defaultCount);
  const [busy, setBusy] = useState(false);
  // The result and the error are for the session of the command.
  const [result, setResult] = useStateOf<{ text: string; large: boolean } | null>(snapshot.session_id, null);
  const [error, setError] = useStateOf<string | null>(snapshot.session_id, null);
  // The station corrects the last shot that counts, not an excluded one.
  const shots = context.countedShots;
  const lastShot = shotsOnFace(shots.slice(-1), snapshot.faces, snapshot.target_id).at(0);
  // Another last shot (or session): the point was for the former shot.
  const [point, setPoint] = useStateOf<AimPoint | null>(`${snapshot.session_id} ${lastShot?.number}`, null);
  const live = sessionRuns(snapshot) && snapshot.status !== 'discarded';
  const nudge = access.nudge && live;
  const mpiZero = access.mpiZero && live;
  const lastShotCorrection = access.lastShot && acceptsShotEdits(snapshot) && lastShot && target;

  async function runMpiZero(event: FormEvent) {
    event.preventDefault();
    const lastN = Number(count);
    if (!Number.isInteger(lastN) || lastN < MPI_MIN || lastN > MPI_MAX) {
      setError(t('coach.calibration.mpiInvalid', { min: MPI_MIN, max: MPI_MAX }));
      return;
    }
    setBusy(true);
    setError(null);
    setResult(null);
    try {
      const reply = (await context.onCalibrationCommand('calib.mpi_zero', {
        last_n: lastN,
        scope,
      })) as MpiZeroResult;
      const { dx_mm, dy_mm, large } = reply.correction;
      setResult({
        text: t('coach.calibration.mpiDone', { dx: fixed(dx_mm, 2), dy: fixed(dy_mm, 2) }),
        large,
      });
    } catch (reason) {
      setError(t('coach.calibration.error', { message: message(reason) }));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="coach-calibration">
      {!snapshot.session_id && <p className="coach-empty">{t('coach.calibration.needsSession')}</p>}
      {!access.nudge && !access.lastShot && !access.mpiZero && (
        <p className="coach-empty">{t('coach.calibration.noAccess')}</p>
      )}
      {(nudge || mpiZero || lastShotCorrection) && (
        <label className="coach-calibration-scope">
          {t('coach.calibration.scope')}
          <select
            aria-label={t('coach.calibration.scope')}
            value={scope}
            onChange={(event) => setScope(event.target.value as ZeroScope)}
          >
            {SCOPES.map((option) => (
              <option key={option.value} value={option.value}>
                {t(option.label)}
              </option>
            ))}
          </select>
        </label>
      )}
      {nudge && <NudgePad snapshot={snapshot} scope={scope} onApplied={context.onSnapshot} />}
      {mpiZero && (
        <form className="coach-calibration-mpi" onSubmit={(event) => void runMpiZero(event)}>
          <label>
            {t('coach.calibration.mpiShots')}
            <input
              aria-label={t('coach.calibration.mpiShots')}
              type="number"
              min={MPI_MIN}
              max={MPI_MAX}
              step={1}
              value={count}
              onChange={(event) => setCount(event.target.value)}
            />
          </label>
          <button type="submit" className="button button-secondary" disabled={busy}>
            {t('coach.calibration.mpiZero')}
          </button>
        </form>
      )}
      {result && (
        <p
          className={result.large ? 'form-error' : 'coach-calibration-result'}
          role="status"
          aria-label={t('coach.calibration.mpiResult')}
        >
          {result.text} {result.large && t('coach.calibration.large')}
        </p>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {lastShotCorrection &&
        (point ? (
          <ShotCorrection
            target={target}
            shots={shots}
            inputMode={snapshot.input_mode}
            point={point}
            onPoint={setPoint}
            onCancel={() => setPoint(null)}
            initialScope={CORRECTION_SCOPE[scope]}
            onApplied={(next) => {
              setPoint(null);
              context.onSnapshot(next);
            }}
          />
        ) : (
          <button
            type="button"
            className="button button-secondary"
            onClick={() => setPoint({ x_mm: lastShot.x_mm, y_mm: lastShot.y_mm })}
          >
            <MousePointerClick size={16} /> {t('coach.calibration.adjustLastShot')}
          </button>
        ))}
      <div className="coach-calibration-target">
        <LiveTargetView
          key={context.snapshot.session_id ?? ''}
          {...context.targetView}
          correction={point && lastShot ? { shotNumber: lastShot.number, point, onPoint: setPoint } : null}
        />
      </div>
    </div>
  );
}
