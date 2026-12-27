import { type JSX, useState } from 'react';
import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, X } from 'lucide-react';
import { requestJson } from './api';
import { useNotify } from './Notifications';
import { currentCalibrationPath, fetchCurrentCalibration } from './previewOrientation';
import { useAppSetting } from './appSettings';
import { defaultAt, enumAt, settingAt } from './settingsSchema';
import { useShortcutAction } from './shortcuts';
import type { CameraSettingsSnapshot, Snapshot } from './types';
import { useLoad } from './useLoad';
import { useStateOf } from './useStateOf';
import { numberCodec, useViewSetting } from './viewSettings';
import './NudgePad.css';
import { t } from './i18n';

type Arrow = 'up' | 'down' | 'left' | 'right';
export type ZeroScope = 'from_now' | 'series' | 'session';
type Scope = ZeroScope;

const STEPS = enumAt<number>('calibration.nudge_step_mm');
const stepCodec = numberCodec(Math.min(...STEPS), Math.max(...STEPS), STEPS);
// Bounds of `calibration.zero_mm` items (A3).
const zeroItems = settingAt('calibration.zero_mm')?.items;
const zeroBounds = { min: zeroItems?.minimum ?? 0, max: zeroItems?.maximum ?? 0 };

interface ZeroResponse {
  correction: { dx_mm: number; dy_mm: number; zero_x_mm: number; zero_y_mm: number; large: boolean };
  session: Snapshot;
}

interface Props {
  snapshot: Snapshot;
  /** Absent: the pad has no close button (the Coach calibration panel). */
  onClose?: () => void;
  onApplied: (session: Snapshot) => void;
  /**
   * The scope of a parent scope selector (FR-COACH-008). When it is set,
   * the pad uses it and does not show its own scope selector.
   */
  scope?: ZeroScope;
}

interface Zero {
  x: number;
  y: number;
}

/**
 * The zero of the current calibration version (docs/10 §8), else the zero of
 * the camera calibration.
 */
async function readCameraZero(targetId: string, signal: AbortSignal): Promise<Zero | null> {
  const current = await fetchCurrentCalibration(targetId, signal);
  if (current?.version) {
    const [x, y] = current.version.params.zero_mm;
    return { x, y };
  }
  const settings = await requestJson<CameraSettingsSnapshot>('/api/v1/settings', { signal });
  const id = settings.selected_device_id;
  const calibration = id ? settings.calibrations[`${id}|${targetId}`] : undefined;
  return calibration ? { x: calibration.zero_x_mm, y: calibration.zero_y_mm } : null;
}

/**
 * Calibration nudge pad (FR-LIVE-007, FR-CAL-012, docs/10 §6.6): arrows move
 * the zero by `calibration.nudge_step_mm`, and Zx/Zy take numeric entry.
 * The station applies the change through the correction path with the
 * chosen scope (default "from now", FR-CAL-014).
 */
export default function NudgePad({ snapshot, onClose, onApplied, scope: parentScope }: Props) {
  const notify = useNotify();
  const [step, setStep] = useViewSetting(
    'calibration',
    'nudge_step_mm',
    stepCodec,
    defaultAt<number>('calibration.nudge_step_mm'),
  );
  const defaultScope = useAppSetting<Scope>('calibration.default_scope');
  const [ownScope, setScope] = useState<Scope | null>(null);
  const scope = parentScope ?? ownScope ?? defaultScope;
  const [busy, setBusy] = useState(false);
  const camera = snapshot.input_mode === 'camera';
  // A correction or another session zero reads the zero of the camera again.
  const stored = useLoad<Zero | null>(camera ? currentCalibrationPath(snapshot.target_id) : null, {
    read: (_, signal) => readCameraZero(snapshot.target_id, signal),
    revision: `${snapshot.zero_x_mm} ${snapshot.zero_y_mm} ${snapshot.corrections?.length}`,
  });
  // Without the current zero, the pad shows none and does not nudge.
  const cameraZero = stored.error === null ? stored.data : null;
  const zero = camera ? cameraZero : { x: snapshot.zero_x_mm ?? 0, y: snapshot.zero_y_mm ?? 0 };
  const [entry, setEntry] = useStateOf(zero && `${zero.x} ${zero.y}`, {
    x: zero?.x.toFixed(2) ?? '',
    y: zero?.y.toFixed(2) ?? '',
  });

  async function apply(change: object) {
    setBusy(true);
    try {
      const result = await requestJson<ZeroResponse>('/api/v1/session/zero', {
        method: 'POST',
        body: JSON.stringify({ change, scope }),
      });
      const { correction } = result;
      stored.replace({ x: correction.zero_x_mm, y: correction.zero_y_mm });
      onApplied(result.session);
      notify({
        tone: correction.large ? 'warn' : 'success',
        label: t('nudge.zeroChanged'),
        key: 'zero',
        text: correction.large
          ? t('nudge.largeZeroChangeMm', {
              distance: Math.hypot(correction.dx_mm, correction.dy_mm).toFixed(1),
            })
          : t('nudge.zeroNowMm', {
              zero_x_mm: correction.zero_x_mm.toFixed(2),
              zero_y_mm: correction.zero_y_mm.toFixed(2),
            }),
      });
    } catch (reason) {
      notify({
        tone: 'error',
        label: t('nudge.zeroChangeFailed'),
        text: reason instanceof Error ? reason.message : t('nudge.zeroChangeFailed'),
      });
    } finally {
      setBusy(false);
    }
  }
  const nudge = (direction: Arrow) => void apply({ kind: 'nudge', direction, step_mm: step });
  useShortcutAction((action) => {
    if (busy) return;
    if (action === 'nudge_up') nudge('up');
    else if (action === 'nudge_down') nudge('down');
    else if (action === 'nudge_left') nudge('left');
    else if (action === 'nudge_right') nudge('right');
  });
  const disabled = busy || !snapshot.session_id || (camera && zero === null);
  const arrow = (direction: Arrow, label: string, icon: JSX.Element) => (
    <button
      type="button"
      className={`button button-secondary icon-button nudge-${direction}`}
      aria-label={label}
      title={t('nudge.shiftArrow', { label })}
      disabled={disabled}
      onClick={() => nudge(direction)}
    >
      {icon}
    </button>
  );
  return (
    <section className="nudge-pad" aria-label={t('nudge.calibrationNudgePad')}>
      <header>
        <strong>{t('nudge.zero')}</strong>
        <output aria-label={t('nudge.currentZero')} data-zero-x={zero?.x ?? ''} data-zero-y={zero?.y ?? ''}>
          {zero
            ? t('nudge.offsetMm', { x: zero.x.toFixed(2), y: zero.y.toFixed(2) })
            : camera
              ? t('nudge.noCalibration')
              : '--'}
        </output>
        {onClose && (
          <button
            type="button"
            className="close-button"
            aria-label={t('nudge.closeNudgePad')}
            onClick={onClose}
          >
            <X size={15} />
          </button>
        )}
      </header>
      <div className="nudge-body">
        <div className="nudge-arrows">
          {arrow('up', t('nudge.nudgeUp'), <ArrowUp size={15} />)}
          {arrow('left', t('nudge.nudgeLeft'), <ArrowLeft size={15} />)}
          {arrow('right', t('nudge.nudgeRight'), <ArrowRight size={15} />)}
          {arrow('down', t('nudge.nudgeDown'), <ArrowDown size={15} />)}
        </div>
        <div className="nudge-fields">
          <label>
            {t('nudge.step')}
            <select
              data-setting-key="calibration.nudge_step_mm"
              aria-label={t('nudge.nudgeStep')}
              value={step}
              onChange={(event) => setStep(Number(event.target.value))}
            >
              {STEPS.map((value) => (
                <option key={value} value={value}>
                  {t('unit.mmValue', { value: value })}
                </option>
              ))}
            </select>
          </label>
          {parentScope === undefined && (
            <label>
              {t('nudge.scope')}
              <select
                aria-label={t('nudge.zeroChangeScope')}
                value={scope}
                onChange={(event) => setScope(event.target.value as Scope)}
              >
                <option value="from_now">{t('nudge.now')}</option>
                <option value="series">{t('nudge.currentSeries')}</option>
                <option value="session">{t('nudge.wholeSession')}</option>
              </select>
            </label>
          )}
          <form
            className="nudge-entry"
            onSubmit={(event) => {
              event.preventDefault();
              const x = Number(entry.x);
              const y = Number(entry.y);
              if (entry.x === '' || entry.y === '' || !Number.isFinite(x) || !Number.isFinite(y)) return;
              void apply({ kind: 'set', x_mm: x, y_mm: y });
            }}
          >
            <label>
              {t('nudge.zx')}
              <input
                data-setting-key="calibration.zero_mm"
                aria-label={t('nudge.zeroXMm')}
                type="number"
                step="0.01"
                min={zeroBounds.min}
                max={zeroBounds.max}
                value={entry.x}
                onChange={(event) => setEntry({ ...entry, x: event.target.value })}
              />
            </label>
            <label>
              {t('nudge.zy')}
              <input
                data-setting-key="calibration.zero_mm"
                aria-label={t('nudge.zeroYMm')}
                type="number"
                step="0.01"
                min={zeroBounds.min}
                max={zeroBounds.max}
                value={entry.y}
                onChange={(event) => setEntry({ ...entry, y: event.target.value })}
              />
            </label>
            <button type="submit" className="button button-secondary" disabled={disabled}>
              {t('nudge.setZero')}
            </button>
          </form>
        </div>
      </div>
    </section>
  );
}
