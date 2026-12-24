import { useState } from 'react';
import { useCameraPerformance, useCaptureRun } from './cameraPerformance';
import { t } from './i18n';
import type { CameraPerformance } from './types';
import './FocusMeter.css';

type Quality = CameraPerformance['image_quality'];

/** Read period of the focus value. The station measures it each 100 ms. */
export const FOCUS_POLL_MS = 200;

/**
 * The focus bar (FR-CAL-003, docs/13 §7.1). The user turns the lens until
 * the bar has its highest value. One mark shows the limit of a sharp edge,
 * and one mark shows the best value since the bar opened or since "Reset
 * best". The values come from the core (A2).
 */
export function FocusMeter({ quality }: { quality: Quality }) {
  const focus = quality?.focus_pct ?? null;
  const [best, setBest] = useState<number | null>(null);
  if (focus !== null && (best === null || focus > best)) setBest(focus);
  const text =
    focus === null ? t('focus.noDisc') : quality?.sharp ? t('focus.sharp') : t('focus.turnTheLens');
  return (
    <div className={`focus-meter ${quality?.sharp ? 'focus-meter-sharp' : ''}`}>
      <span>{t('focus.label')}</span>
      <div
        className="focus-meter-track"
        role="meter"
        aria-label={t('focus.label')}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(focus ?? 0)}
        aria-valuetext={focus === null ? text : t('focus.value', { value: Math.round(focus) })}
      >
        {focus !== null && <span className="focus-meter-value" style={{ width: `${focus}%` }} />}
        {quality?.focus_target_pct != null && (
          <i className="focus-meter-target" style={{ left: `${quality.focus_target_pct}%` }} />
        )}
        {best !== null && <i className="focus-meter-best" style={{ left: `${best}%` }} />}
      </div>
      <strong>{focus === null ? '--' : t('focus.value', { value: Math.round(focus) })}</strong>
      <button
        type="button"
        className="button button-secondary"
        disabled={best === null}
        onClick={() => setBest(null)}
      >
        {t('focus.reset')}
      </button>
      <p role="status">{text}</p>
      <p>
        {t('focus.detail', {
          best: best === null ? '--' : Math.round(best),
          width: quality?.edge_width_px == null ? '--' : quality.edge_width_px.toFixed(1),
        })}
      </p>
    </div>
  );
}

/**
 * The focus bar of a camera whose preview is open. Each new capture starts
 * without a best value: the camera mode or the setup can be different.
 */
export default function LiveFocusMeter({ deviceId }: { deviceId: string }) {
  const performance = useCameraPerformance(deviceId, FOCUS_POLL_MS);
  return <FocusMeter key={useCaptureRun(performance)} quality={performance?.image_quality} />;
}
