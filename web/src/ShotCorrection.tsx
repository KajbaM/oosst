import { useEffect, useMemo, useRef, useState } from 'react';
import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Check, X } from 'lucide-react';
import { shot_correction_preview_json } from '../pkg/oosst_wasm';
import { requestJson } from './api';
import { showInView } from './showInView';
import { t, tCount } from './i18n';
import { DialogFocus } from './keyboard';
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
  /** The shots that count (`statisticsShots`): the station corrects the last of them. */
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
    label: t('correction.lastShotFollowingShots'),
    describe: (_preview, last) => t('correction.onlyShotMovesEarlier', { last }),
  },
  {
    value: 'series',
    label: t('correction.currentSeries'),
    describe: (preview, last, first) =>
      t('correction.shotsSeriesMoveFollowing', { first, last, moved_shots: preview.moved_shots }),
  },
  {
    value: 'session',
    label: t('correction.allShotsSessionReposition'),
    describe: ({ moved_shots }) => tCount('correction.allShotsTheirTraces', moved_shots, { moved_shots }),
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
  if (scope === 'session') return tCount('correction.stored.session', moved, { moved });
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
  const confirmRef = useRef<HTMLFormElement | null>(null);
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
      // A key that a tab list or a dialog took (NFR-USA-003) does not move the shot.
      if (event.defaultPrevented) return;
      if (
        event.target instanceof HTMLInputElement ||
        event.target instanceof HTMLSelectElement ||
        event.target instanceof HTMLTextAreaElement
      )
        return;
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
          body: JSON.stringify({ shot_number: last?.number, x_mm: point.x_mm, y_mm: point.y_mm, scope }),
        });
        onApplied?.(result.session);
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('correction.correctionFailed'));
    } finally {
      setBusy(false);
    }
  }

  if (!last) return null;
  return (
    <>
      <section className="correction-bar" aria-label={t('correction.shotCorrection')}>
        <div className="correction-heading">
          <strong>{t('correction.correctShot', { shotLabel: shotLabel(last, false) })}</strong>
          <span>{t('correction.clickDragTargetWhere')}</span>
        </div>
        <div className="correction-readout" role="status" aria-label={t('correction.correctionOffset')}>
          <span>
            {t('correction.x')} <b>{signed(current?.plan.dx_mm ?? 0)}</b>
          </span>
          <span>
            {t('correction.y')} <b>{signed(current?.plan.dy_mm ?? 0)}</b> {t('unit.mm')}
          </span>
          <span>
            {formatScore(last.score_tenths)} →{' '}
            <b>{current ? formatScore(current.score.score_tenths) : '--'}</b>
          </span>
        </div>
        <div className="correction-nudge" role="group" aria-label={t('correction.nudgeCorrectedShot')}>
          <button
            className="button button-secondary icon-button"
            aria-label={t('correction.nudgeLeft')}
            onClick={() => nudge(-1, 0)}
          >
            <ArrowLeft size={14} />
          </button>
          <button
            className="button button-secondary icon-button"
            aria-label={t('correction.nudgeUp')}
            onClick={() => nudge(0, 1)}
          >
            <ArrowUp size={14} />
          </button>
          <button
            className="button button-secondary icon-button"
            aria-label={t('correction.nudgeDown')}
            onClick={() => nudge(0, -1)}
          >
            <ArrowDown size={14} />
          </button>
          <button
            className="button button-secondary icon-button"
            aria-label={t('correction.nudgeRight')}
            onClick={() => nudge(1, 0)}
          >
            <ArrowRight size={14} />
          </button>
          <select
            aria-label={t('correction.nudgeStep')}
            value={step}
            onChange={(event) => setStep(Number(event.target.value))}
          >
            {NUDGE_STEPS.map((value) => (
              <option key={value} value={value}>
                {t('unit.mmValue', { value: value })}
              </option>
            ))}
          </select>
        </div>
        <div className="correction-actions">
          <button className="button button-primary" disabled={!moved} onClick={() => setConfirming(true)}>
            <Check size={15} /> {t('correction.apply')}
          </button>
          <button className="button button-secondary" onClick={onCancel}>
            <X size={15} /> {t('correction.cancel')}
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
          <DialogFocus target={confirmRef} onEscape={() => setConfirming(false)} />
          <form
            ref={confirmRef}
            className="session-dialog correction-dialog"
            aria-label={t('correction.applyShotCorrection')}
            onSubmit={(event) => {
              event.preventDefault();
              void apply();
            }}
          >
            <div className="dialog-heading">
              <div>
                <h2>{t('correction.applyShotCorrection')}</h2>
              </div>
            </div>
            <p className="dialog-hint">
              {t('correction.shotMoves', {
                shot: shotLabel(last, false),
                dx: signed(current.plan.dx_mm),
                dy: signed(current.plan.dy_mm),
                distance: Math.hypot(current.plan.dx_mm, current.plan.dy_mm).toFixed(2),
                score: formatScore(current.score.score_tenths),
              })}
            </p>
            <fieldset className="correction-scopes">
              <legend>{t('correction.applyTo')}</legend>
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
              <p className="dialog-hint">{t('correction.cameraZeroOffsetTarget')}</p>
            )}
            {current.plan.large && (
              <div className="dialog-error" role="alert" ref={showInView}>
                {t('correction.correctionLargerThanRing', {
                  large_limit_mm: current.large_limit_mm.toFixed(1),
                })}
              </div>
            )}
            {error && (
              <div className="dialog-error" role="alert" ref={showInView}>
                {error}
              </div>
            )}
            <div className="dialog-actions">
              <button type="button" className="button button-secondary" onClick={() => setConfirming(false)}>
                {t('correction.back')}
              </button>
              <button className="button button-primary" type="submit" disabled={busy}>
                <Check size={15} /> {t('correction.applyCorrection')}
              </button>
            </div>
          </form>
        </div>
      )}
    </>
  );
}
