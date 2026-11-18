import { useEffect, useMemo, useState } from 'react';
import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Check, X } from 'lucide-react';
import { shot_correction_preview_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { t } from './i18n';
import { formatScore } from './score';
import { recordLabel, shotLabel } from './shotNumbers';
import { settingSchema } from './settingsSchema';
import type { AimPoint, Shot, Snapshot, Target } from './types';

export type CorrectionScope = 'from_shot' | 'series' | 'session';

interface Preview {
  plan: {
    dx_mm: number;
    dy_mm: number;
    first_shot: number;
    large: boolean;
  };
  score: { score_tenths: number; inner_ten: boolean };
  moved_shots: number;
  large_limit_mm: number;
}

interface Props {
  target: Target;
  shots: Shot[];
  inputMode: Snapshot['input_mode'];
  point: AimPoint;
  onPoint: (point: AimPoint) => void;
  onCancel: () => void;
  onApplied?: (snapshot: Snapshot) => void;
  /** The first selected scope of the prompt (FR-COACH-008). The default is `from_shot`. */
  initialScope?: CorrectionScope;
  /**
   * A stored session (History): the last of `shots` is the corrected shot,
   * `laterShots` shots follow it, and `submit` applies the correction.
   */
  stored?: {
    laterShots: number;
    submit: (point: AimPoint, scope: CorrectionScope) => Promise<void>;
  };
}

// Nudge steps and default come from `calibration.nudge_step_mm` (A3).
const nudgeSchema = settingSchema('calibration', 'nudge_step_mm');
const NUDGE_STEPS = (nudgeSchema?.enum ?? []).filter((value): value is number => typeof value === 'number');
const NUDGE_DEFAULT =
  typeof nudgeSchema?.default === 'number' ? nudgeSchema.default : (NUDGE_STEPS[0] ?? 0.5);

const SCOPES: {
  value: CorrectionScope;
  label: string;
  /** `last` and `first` are the shown numbers of the shots (FR-SES-006). */
  describe: (preview: Preview, last: string, first: string) => string;
}[] = [
  {
    value: 'from_shot',
    label: 'Last shot and following shots',
    describe: (_preview, last) =>
      `Only shot ${last} moves. Earlier shots keep their positions; every following shot uses the corrected calibration.`,
  },
  {
    value: 'series',
    label: 'Current series',
    describe: (preview, last, first) =>
      `Shots ${first}–${last} of this series move (${preview.moved_shots}), and following shots use the corrected calibration.`,
  },
  {
    value: 'session',
    label: 'All shots in this session (reposition)',
    describe: (preview) =>
      `All ${preview.moved_shots} shots and their traces move by the same offset, as if the calibration had been right from the start.`,
  },
];

/** The scope text for a stored session, where later shots move too. */
function storedScope(
  scope: CorrectionScope,
  preview: Preview,
  shot: string,
  first: string,
  laterShots: number,
) {
  const moved = preview.moved_shots + laterShots;
  if (scope === 'session') return t('correction.stored.session', { moved });
  if (scope === 'series') return t('correction.stored.series', { first, moved });
  return t('correction.stored.fromShot', { shot, moved });
}

function signed(value: number) {
  return `${value >= 0 ? '+' : '−'}${Math.abs(value).toFixed(2)}`;
}

/**
 * Last-shot placement correction (FR-CAL-011) with the retroactive scope
 * prompt (FR-CAL-014). The previews come from the core planner via WASM; the
 * station applies the same planner when the user confirms.
 */
export default function ShotCorrection({
  target,
  shots,
  inputMode,
  point,
  onPoint,
  onCancel,
  onApplied,
  initialScope = 'from_shot',
  stored,
}: Props) {
  const last = shots.at(-1);
  const [step, setStep] = useState(NUDGE_DEFAULT);
  const [confirming, setConfirming] = useState(false);
  const [scope, setScope] = useState<CorrectionScope>(initialScope);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const targetJson = useMemo(() => JSON.stringify(target), [target]);
  const shotsJson = useMemo(() => JSON.stringify(shots), [shots]);
  const preview = (forScope: CorrectionScope): Preview | null => {
    try {
      return JSON.parse(
        shot_correction_preview_json(targetJson, shotsJson, point.x_mm, point.y_mm, forScope),
      ) as Preview;
    } catch {
      return null;
    }
  };
  const current = preview(scope);
  const moved = current !== null && Math.hypot(current.plan.dx_mm, current.plan.dy_mm) >= 0.005;

  const nudge = (dx: number, dy: number) =>
    onPoint({ x_mm: point.x_mm + dx * step, y_mm: point.y_mm + dy * step });
  useEffect(() => {
    const keys = (event: KeyboardEvent) => {
      if (event.target instanceof HTMLInputElement || event.target instanceof HTMLSelectElement) return;
      const direction = (
        {
          ArrowLeft: [-1, 0],
          ArrowRight: [1, 0],
          ArrowUp: [0, 1],
          ArrowDown: [0, -1],
        } as Record<string, [number, number]>
      )[event.key];
      if (direction && !confirming) {
        event.preventDefault();
        onPoint({ x_mm: point.x_mm + direction[0] * step, y_mm: point.y_mm + direction[1] * step });
      } else if (event.key === 'Escape') {
        if (confirming) setConfirming(false);
        else onCancel();
      }
    };
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  }, [point, step, confirming, onPoint, onCancel]);

  async function apply() {
    setBusy(true);
    setError('');
    try {
      if (stored) {
        await stored.submit(point, scope);
      } else {
        const result = await requestJson<{ session: Snapshot }>('/api/v1/session/correct-shot', {
          method: 'POST',
          body: JSON.stringify({ x_mm: point.x_mm, y_mm: point.y_mm, scope }),
        });
        onApplied?.(result.session);
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : 'Correction failed');
    } finally {
      setBusy(false);
    }
  }

  if (!last) return null;
  return (
    <>
      <section className="correction-bar" aria-label="Shot correction">
        <div className="correction-heading">
          <strong>Correct shot {shotLabel(last, false)}</strong>
          <span>Click or drag on the target where the shot actually landed, or nudge it.</span>
        </div>
        <div className="correction-readout" role="status" aria-label="Correction offset">
          <span>
            Δx <b>{signed(current?.plan.dx_mm ?? 0)}</b>
          </span>
          <span>
            Δy <b>{signed(current?.plan.dy_mm ?? 0)}</b> mm
          </span>
          <span>
            {formatScore(last.score_tenths)} →{' '}
            <b>{current ? formatScore(current.score.score_tenths) : '--'}</b>
          </span>
        </div>
        <div className="correction-nudge" role="group" aria-label="Nudge corrected shot">
          <button
            className="button button-secondary icon-button"
            aria-label="Nudge left"
            onClick={() => nudge(-1, 0)}
          >
            <ArrowLeft size={14} />
          </button>
          <button
            className="button button-secondary icon-button"
            aria-label="Nudge up"
            onClick={() => nudge(0, 1)}
          >
            <ArrowUp size={14} />
          </button>
          <button
            className="button button-secondary icon-button"
            aria-label="Nudge down"
            onClick={() => nudge(0, -1)}
          >
            <ArrowDown size={14} />
          </button>
          <button
            className="button button-secondary icon-button"
            aria-label="Nudge right"
            onClick={() => nudge(1, 0)}
          >
            <ArrowRight size={14} />
          </button>
          <select
            aria-label="Nudge step"
            value={step}
            onChange={(event) => setStep(Number(event.target.value))}
          >
            {NUDGE_STEPS.map((value) => (
              <option key={value} value={value}>
                {value} mm
              </option>
            ))}
          </select>
        </div>
        <div className="correction-actions">
          <button className="button button-primary" disabled={!moved} onClick={() => setConfirming(true)}>
            <Check size={15} /> Apply…
          </button>
          <button className="button button-secondary" onClick={onCancel}>
            <X size={15} /> Cancel
          </button>
        </div>
      </section>

      {confirming && current && (
        <div
          className="dialog-backdrop"
          role="presentation"
          onMouseDown={(event) => {
            if (event.target === event.currentTarget) setConfirming(false);
          }}
        >
          <form
            className="session-dialog correction-dialog"
            aria-label="Apply shot correction"
            onSubmit={(event) => {
              event.preventDefault();
              void apply();
            }}
          >
            <div className="dialog-heading">
              <div>
                <span className="eyebrow">CALIBRATION</span>
                <h2>Apply shot correction</h2>
              </div>
            </div>
            <p className="dialog-hint">
              Shot {shotLabel(last, false)} moves by {signed(current.plan.dx_mm)},{' '}
              {signed(current.plan.dy_mm)} mm ({Math.hypot(current.plan.dx_mm, current.plan.dy_mm).toFixed(2)}{' '}
              mm) and scores {formatScore(current.score.score_tenths)}. Which shots should the new calibration
              apply to?
            </p>
            <fieldset className="correction-scopes">
              <legend>Apply to</legend>
              {SCOPES.map((option) => {
                const optionPreview = preview(option.value);
                return (
                  <label key={option.value} className={scope === option.value ? 'selected' : ''}>
                    <input
                      type="radio"
                      name="correction-scope"
                      value={option.value}
                      checked={scope === option.value}
                      onChange={() => setScope(option.value)}
                    />
                    <span>
                      <strong>{option.label}</strong>
                      <small>
                        {optionPreview
                          ? stored
                            ? storedScope(
                                option.value,
                                optionPreview,
                                shotLabel(last, false),
                                recordLabel(shots, optionPreview.plan.first_shot, false),
                                stored.laterShots,
                              )
                            : option.describe(
                                optionPreview,
                                shotLabel(last, false),
                                recordLabel(shots, optionPreview.plan.first_shot, false),
                              )
                          : ''}
                      </small>
                    </span>
                  </label>
                );
              })}
            </fieldset>
            {stored && <p className="dialog-hint">{t('correction.stored.note')}</p>}
            {!stored && inputMode === 'camera' && (
              <p className="dialog-hint">
                The camera zero offset for this target is updated, so later sessions use it too.
              </p>
            )}
            {current.plan.large && (
              <div className="dialog-error" role="alert">
                This correction is larger than the ring-8 radius ({current.large_limit_mm.toFixed(1)} mm). The
                camera mount may have moved: consider finding the target and locking the scale again instead.
              </div>
            )}
            {error && (
              <div className="dialog-error" role="alert">
                {error}
              </div>
            )}
            <div className="dialog-actions">
              <button type="button" className="button button-secondary" onClick={() => setConfirming(false)}>
                Back
              </button>
              <button className="button button-primary" type="submit" disabled={busy}>
                <Check size={15} /> Apply correction
              </button>
            </div>
          </form>
        </div>
      )}
    </>
  );
}
