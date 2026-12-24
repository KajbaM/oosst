import { useCallback, useEffect, useState } from 'react';
import { requestJson } from './api';
import { useCameraPerformance } from './cameraPerformance';
import type { FireKind, TaughtFingerprint, TeachRun } from './audioDetection';
import { t } from './i18n';
import ShotTeaching from './ShotTeaching';
import WizardCheck from './WizardCheck';
import { lowRateAdvice } from './usbLimit';

/** `oosst_core::wizard::DeviceCheck`; `null` is not measured or not available. */
export interface DeviceCheck {
  format: string | null;
  width: number;
  height: number;
  rate: { requested_fps: number; delivered_fps: number; delivered_pct: number } | null;
  rate_ok: boolean | null;
  flicker: { light_hz: number; amplitude_pct: number } | null;
  flicker_ok: boolean | null;
  exposure_manual: boolean | null;
  exposure_priority_off: boolean | null;
  passed: boolean;
}

function Advice({ text }: { text: string }) {
  return (
    <div className="settings-warning" role="alert">
      {text}
    </div>
  );
}

/**
 * The device check (FR-CAL-007, docs/13 §7.5 step 1). The frame rate and the
 * flicker decide the step in the core; the two exposure checks give advice.
 */
export function DeviceCheckPanel({ check, deviceId }: { check: DeviceCheck | null; deviceId: string }) {
  // Only a low frame rate needs the reason from the camera performance.
  const lowRate = check?.rate_ok === false;
  const performance = useCameraPerformance(lowRate ? deviceId : null, 1000);
  if (!check) return <p className="wizard-instruction">{t('wizard.device.waiting')}</p>;
  const { rate, flicker } = check;
  return (
    <>
      <p className="wizard-instruction">{t('wizard.device.instruction')}</p>
      <p className="wizard-result">
        {t('wizard.device.mode', {
          width: check.width,
          height: check.height,
          format: check.format ?? '',
        }).trim()}
      </p>
      <ul className="wizard-checks" aria-label={t('wizard.device.checks')}>
        <WizardCheck
          ok={check.rate_ok}
          label={
            rate
              ? t('wizard.imageQuality.fps', {
                  delivered: rate.delivered_fps.toFixed(1),
                  requested: rate.requested_fps.toFixed(0),
                })
              : t('wizard.device.rate')
          }
        />
        <WizardCheck
          ok={check.flicker_ok}
          label={
            flicker
              ? t('wizard.device.flickerValue', { amplitude: flicker.amplitude_pct.toFixed(1) })
              : t('wizard.device.flicker')
          }
        />
        <WizardCheck advisory ok={check.exposure_manual} label={t('wizard.device.exposure')} />
        <WizardCheck advisory ok={check.exposure_priority_off} label={t('wizard.device.priority')} />
      </ul>
      {lowRate && <Advice text={lowRateAdvice(performance?.rate)} />}
      {check.flicker_ok === false && <Advice text={t('wizard.device.flickerAdvice')} />}
      {check.exposure_manual === false && <Advice text={t('wizard.device.exposureAdvice')} />}
      {check.exposure_priority_off === false && <Advice text={t('wizard.device.priorityAdvice')} />}
    </>
  );
}

interface AudioTeachStatus {
  running: boolean;
  fingerprints?: Partial<Record<FireKind, TaughtFingerprint | null>>;
  teach?: TeachRun | null;
}
const POLL_MS = 500;

/** The optional last step: teach the live and the dry shot (FR-SHOT-005, docs/13 §7.5 step 8). */
export function TeachShotsPanel() {
  const [status, setStatus] = useState<AudioTeachStatus | null>(null);
  const load = useCallback(
    () =>
      requestJson<AudioTeachStatus>('/api/v1/audio')
        .then(setStatus)
        .catch(() => setStatus(null)),
    [],
  );
  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [load]);
  return (
    <>
      <p className="wizard-instruction">{t('wizard.teach.instruction')}</p>
      <ShotTeaching
        running={Boolean(status?.running)}
        fingerprints={status?.fingerprints ?? {}}
        teach={status?.teach ?? null}
        onChanged={() => void load()}
      />
    </>
  );
}
