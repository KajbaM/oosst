import { useEffect, useState } from 'react';
import { Wand2 } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import CalibrationDiffTable from './CalibrationDiffTable';
import { useCameraPerformance } from './cameraPerformance';
import { FOCUS_POLL_MS, FocusMeter } from './FocusMeter';
import { t, tCount, type MessageKey } from './i18n';
import { canAccept, canSkip, stationReady, usesTrigger } from './wizardAccept';
import { useLatest } from './useLatest';
import { useLoad } from './useLoad';
import WizardCheck from './WizardCheck';
import WizardPreview from './WizardPreview';
import { lowRateAdvice } from './usbLimit';
import { DeviceCheckPanel, TeachShotsPanel, type DeviceCheck } from './WizardStationSteps';
import './CalibrationWizard.css';
import { fixed } from './decimalText';

/** The wizard steps in chain order (FR-CAL-007, docs/13 §7.5). */
const STEPS = [
  'device_check',
  'orientation',
  'image_quality',
  'scale_lock',
  'roll',
  'tap_test',
  'zeroing',
  'teach_shots',
] as const;
type Step = (typeof STEPS)[number];
type Status = 'pending' | 'active' | 'passed' | 'skipped';

interface Orientation {
  rotate: number;
  mirror_h: boolean;
  mirror_v: boolean;
}
/** The wizard view of the station (`oosst_core::wizard::WizardView`). */
export interface WizardView {
  single: boolean;
  steps: { step: Step; status: Status }[];
  current: Step | null;
  device_check: DeviceCheck | null;
  orientation_phase: 'right' | 'up' | 'done' | null;
  orientation: { right_ok: boolean; up_ok: boolean; proposal: Orientation | null } | null;
  scale_lock: {
    samples: number;
    median_r_px: number;
    iqr_r_px: number;
    spread: number;
    r_ref_mm: number;
    s_locked: number;
    stable: boolean;
    duration_us: number;
    /** Black-disk diameter and the 60 px minimum (NFR-ACC-003). */
    diameter_px: number;
    in_range: boolean;
  } | null;
  roll_phase: 'horizontal' | 'vertical' | 'done' | null;
  roll: {
    roll_deg: number;
    horizontal_samples: number;
    vertical_axis_deg: number | null;
    vertical_ok: boolean | null;
  } | null;
  tap_test: {
    taps: {
      audio_onset_us: number;
      delta_us: number | null;
      /** Why the step does not use the sound. */
      problem: 'no_still_aim' | 'frames_lost' | 'no_shake' | null;
    }[];
    ignored: number;
    result: {
      av_offset_us: number;
      mad_us: number;
      taps: number;
      accepted: boolean;
      max_mad_us: number;
      min_taps: number;
    } | null;
  } | null;
  zeroing: {
    required: number;
    shots: [number, number][];
    result: {
      mpi_mm: [number, number];
      delta_mm: [number, number];
      zero_mm: [number, number];
      large: boolean;
    } | null;
  } | null;
  /** Shots of each taught fingerprint, while the teach step is active. */
  taught: { live: number | null; dry: number | null } | null;
  samples_used: number;
  /** The camera has no scale for the target: the scale lock is necessary. */
  scale_missing: boolean;
  finished: boolean;
  /** The calibration at the start of the wizard and now (docs/13 §7.5). */
  base: unknown;
  params: unknown;
}
/** `GET /api/v1/calibration/wizard` (docs/17 §4.3). */
export interface WizardState {
  active: boolean;
  session_id: string | null;
  target_id: string | null;
  storage: { stored: boolean; message: string | null } | null;
  wizard: WizardView | null;
  /** The last shot sound that a step used (FR-CAL-017). */
  trigger: {
    step: Step;
    outcome: 'accept' | 'no_target' | 'no_result' | 'not_good';
    /** The reason of the stored version. */
    version: string | null;
    count: number;
  } | null;
  version: { reason: string } | null;
}

const PATH = '/api/v1/calibration/wizard';
/** Poll period of the wizard state while the wizard runs. */
const POLL_MS = 400;
const mm = (value: number) => fixed(value, 2);
const ms = (us: number) => (us / 1000).toFixed(1);

function Advice({ text }: { text: string }) {
  return (
    <div className="settings-warning" role="alert">
      {text}
    </div>
  );
}

/**
 * The image-quality step (FR-CAL-003, docs/10 §6.2): the station measures
 * the sharpness, the contrast and the blur of the tracked circle and the
 * delivered frame rate; this panel reads them from the camera performance.
 */
function ImageQualityPanel({ deviceId }: { deviceId: string }) {
  const performance = useCameraPerformance(deviceId, FOCUS_POLL_MS);
  const quality = performance?.image_quality;
  if (!quality)
    return (
      <>
        <p className="wizard-instruction">{t('wizard.imageQuality.waiting')}</p>
        <FocusMeter quality={null} />
      </>
    );
  const rate = performance?.rate;
  return (
    <>
      <p className="wizard-instruction">{t('wizard.imageQuality.instruction')}</p>
      <FocusMeter quality={quality} />
      <ul className="wizard-checks" aria-label={t('wizard.imageQuality.checks')}>
        <WizardCheck
          ok={quality.sharp}
          label={t('wizard.imageQuality.sharpness', {
            width: quality.edge_width_px == null ? '--' : quality.edge_width_px.toFixed(2),
            limit: quality.edge_width_limit_px == null ? '--' : quality.edge_width_limit_px.toFixed(1),
          })}
        />
        <WizardCheck
          ok={quality.contrast_ok}
          label={t('wizard.imageQuality.contrast', {
            value: quality.contrast == null ? '--' : quality.contrast.toFixed(2),
          })}
        />
        <WizardCheck
          ok={quality.blur_mm == null ? null : quality.exposure_ok}
          label={t('wizard.imageQuality.blur', {
            blur: quality.blur_mm == null ? '--' : quality.blur_mm.toFixed(3),
          })}
        />
        <WizardCheck
          ok={!rate?.low}
          label={t('wizard.imageQuality.fps', {
            delivered: rate?.delivered_fps == null ? '--' : rate.delivered_fps.toFixed(1),
            requested: rate?.requested_fps == null ? '--' : rate.requested_fps.toFixed(0),
          })}
        />
      </ul>
      {!quality.sharp && <Advice text={t('wizard.imageQuality.focusAdvice')} />}
      {!quality.contrast_ok && <Advice text={t('wizard.imageQuality.contrastAdvice')} />}
      {!quality.exposure_ok && (
        <Advice
          text={t(
            quality.blur_mm == null
              ? 'wizard.imageQuality.exposureUnknown'
              : 'wizard.imageQuality.exposureAdvice',
          )}
        />
      )}
      {rate?.low && <Advice text={lowRateAdvice(rate)} />}
    </>
  );
}

/** The screen of the active step: instruction, measurements and pass/fail indicators. */
/** The link of the scale-lock step to the lens calculator (FR-TOOL-004, docs/13 §7.5). */
export function LensCalculatorLink() {
  return (
    <a className="wizard-tool-link" href="#tools/lens">
      {t('wizard.scale.lensCalculator')}
    </a>
  );
}

/** The answer to the last trigger. A trigger that accepts nothing tells why. */
function TriggerNote({ trigger, step }: { trigger: WizardState['trigger']; step: Step | null }) {
  if (!trigger) return null;
  const { outcome } = trigger;
  if (outcome === 'accept')
    return (
      <p key={trigger.count} className="wizard-result" role="status">
        {t('wizard.trigger.accept', { step: t(`wizard.step.${trigger.step}`) })}
        {trigger.version && ` ${t('wizard.stored', { reason: trigger.version })}`}
      </p>
    );
  // The reason belongs to its step only.
  if (trigger.step !== step) return null;
  return <Advice key={trigger.count} text={t(`wizard.trigger.${outcome}`)} />;
}

function StepScreen({ view, deviceId }: { view: WizardView; deviceId: string }) {
  const waiting = <p className="wizard-waiting">{t('wizard.waiting', { samples: view.samples_used })}</p>;
  switch (view.current) {
    case 'device_check':
      return <DeviceCheckPanel check={view.device_check} deviceId={deviceId} />;
    case 'teach_shots':
      return <TeachShotsPanel />;
    case 'orientation': {
      const result = view.orientation;
      if (!result)
        return (
          <p className="wizard-instruction">
            {t(view.orientation_phase === 'up' ? 'wizard.orientation.up' : 'wizard.orientation.right')}
          </p>
        );
      return (
        <>
          <ul className="wizard-checks">
            <WizardCheck ok={result.right_ok} label={t('wizard.orientation.rightMove')} />
            <WizardCheck ok={result.up_ok} label={t('wizard.orientation.upMove')} />
          </ul>
          {result.proposal ? (
            <p className="wizard-result">
              {t('wizard.orientation.proposal', {
                rotate: result.proposal.rotate,
                mirrorH: t(result.proposal.mirror_h ? 'wizard.yes' : 'wizard.no'),
                mirrorV: t(result.proposal.mirror_v ? 'wizard.yes' : 'wizard.no'),
              })}
            </p>
          ) : (
            <Advice text={t('wizard.orientation.noProposal')} />
          )}
        </>
      );
    }
    case 'image_quality':
      return <ImageQualityPanel deviceId={deviceId} />;
    case 'scale_lock': {
      const result = view.scale_lock;
      if (!result)
        return (
          <>
            <p className="wizard-instruction">{t('wizard.scale.instruction')}</p>
            {!canSkip(view) && <p className="wizard-instruction">{t('wizard.scale.needed')}</p>}
            {waiting}
            <LensCalculatorLink />
          </>
        );
      return (
        <>
          <p className="wizard-result">
            {t('wizard.scale.report', {
              samples: result.samples,
              seconds: (result.duration_us / 1e6).toFixed(1),
              median: result.median_r_px.toFixed(2),
              iqr: result.iqr_r_px.toFixed(2),
              spread: (result.spread * 100).toFixed(2),
            })}
          </p>
          <p className="wizard-result">
            {t('wizard.scale.locked', { scale: result.s_locked.toFixed(4), rref: result.r_ref_mm })}
          </p>
          <ul className="wizard-checks">
            <WizardCheck ok={result.stable} label={t('wizard.scale.stable')} />
            <WizardCheck
              ok={result.in_range}
              label={t('wizard.scale.range', { diameter: result.diameter_px.toFixed(0) })}
            />
          </ul>
          {!result.stable && <Advice text={t('wizard.scale.unstable')} />}
          {!result.in_range && <Advice text={t('wizard.scale.rangeAdvice')} />}
          <LensCalculatorLink />
        </>
      );
    }
    case 'roll': {
      const result = view.roll;
      return (
        <>
          {/* After a wrong vertical sweep, the station still measures the next one. */}
          {result?.vertical_ok !== true && (
            <p className="wizard-instruction">
              {t(view.roll_phase === 'horizontal' ? 'wizard.roll.horizontal' : 'wizard.roll.vertical')}
            </p>
          )}
          {result && (
            <p className="wizard-result">
              {t('wizard.roll.result', {
                roll: fixed(result.roll_deg, 2),
                samples: result.horizontal_samples,
              })}
            </p>
          )}
          {result?.vertical_axis_deg != null && result.vertical_ok !== null && (
            <ul className="wizard-checks">
              <WizardCheck
                ok={result.vertical_ok}
                label={t('wizard.roll.vertical.axis', { axis: result.vertical_axis_deg.toFixed(1) })}
              />
            </ul>
          )}
          {result?.vertical_ok === false && <Advice text={t('wizard.roll.repeat')} />}
        </>
      );
    }
    case 'tap_test': {
      const taps = view.tap_test;
      const result = taps?.result ?? null;
      const missing = result ? result.min_taps - result.taps : 0;
      // Only the sounds with an image shake are taps and have a number.
      const number = (index: number) =>
        (taps?.taps ?? []).slice(0, index + 1).filter((tap) => tap.problem === null).length;
      return (
        <>
          <p className="wizard-instruction">{t('wizard.tap.instruction')}</p>
          <ol className="wizard-list" aria-label={t('wizard.tap.taps')}>
            {(taps?.taps ?? []).map((tap, index) => (
              <li key={tap.audio_onset_us}>
                {tap.delta_us === null
                  ? t(`wizard.tap.problem.${tap.problem ?? 'no_shake'}`)
                  : `${t('wizard.tap.tap', { number: number(index) })} · ${t('wizard.tap.delta', {
                      delta: ms(tap.delta_us),
                    })}`}
              </li>
            ))}
          </ol>
          {taps && taps.ignored > 0 && (
            <p className="wizard-waiting">
              {tCount('wizard.tap.ignored', taps.ignored, { count: taps.ignored })}
            </p>
          )}
          {result && (
            <>
              <p className="wizard-result">
                {t('wizard.tap.result', {
                  offset: ms(result.av_offset_us),
                  mad: ms(result.mad_us),
                  taps: result.taps,
                })}
              </p>
              {missing > 0 ? (
                <p className="wizard-waiting">{t('wizard.tap.more', { count: missing })}</p>
              ) : (
                <ul className="wizard-checks">
                  <WizardCheck
                    ok={result.accepted}
                    label={t('wizard.tap.rule', { min: result.min_taps, max: ms(result.max_mad_us) })}
                  />
                </ul>
              )}
              {missing <= 0 && !result.accepted && <Advice text={t('wizard.tap.repeat')} />}
            </>
          )}
        </>
      );
    }
    case 'zeroing': {
      const zeroing = view.zeroing;
      if (!zeroing) return null;
      const result = zeroing.result;
      return (
        <>
          <p className="wizard-instruction">{t('wizard.zero.instruction', { count: zeroing.required })}</p>
          <p className="wizard-waiting">
            {t('wizard.zero.shots', { count: zeroing.shots.length, required: zeroing.required })}
          </p>
          <ol className="wizard-list" aria-label={t('wizard.step.zeroing')}>
            {zeroing.shots.map(([x, y], index) => (
              <li key={index}>{t('wizard.zero.shot', { number: index + 1, x: mm(x), y: mm(y) })}</li>
            ))}
          </ol>
          {result && (
            <>
              <p className="wizard-result">
                {t('wizard.zero.result', {
                  x: mm(result.mpi_mm[0]),
                  y: mm(result.mpi_mm[1]),
                  dx: mm(result.delta_mm[0]),
                  dy: mm(result.delta_mm[1]),
                })}
              </p>
              <p className="wizard-result">
                {t('wizard.zero.newZero', { x: mm(result.zero_mm[0]), y: mm(result.zero_mm[1]) })}
              </p>
              {result.large && <Advice text={t('wizard.zero.large')} />}
            </>
          )}
        </>
      );
    }
    default:
      return null;
  }
}

/**
 * Settings → Calibration → Calibration wizard (FR-CAL-007, docs/13 §7.5,
 * docs/17 §4.3). The station owns the wizard. The panel starts the chain or
 * one step, shows the live preview beside the active step, and polls the
 * wizard state while the wizard runs.
 */
export default function CalibrationWizard({
  targetId,
  targets = [],
  onTarget,
  deviceId,
  onVersion,
  onActive,
  onLive,
}: {
  targetId: string;
  /** The targets of the station. The scale belongs to one target. */
  targets?: { id: string; name: string }[];
  onTarget?: (targetId: string) => void;
  deviceId: string;
  onVersion: () => void;
  /** Tells the page that the wizard runs, so that it hides the manual tools. */
  onActive?: (active: boolean) => void;
  /** Opens the Live view, the next step after the last wizard step. */
  onLive?: () => void;
}) {
  // The error of the state poll ends with the next correct answer.
  const {
    data: state,
    error: pollError,
    replace,
    reload,
  } = useLoad<WizardState>(PATH, { pollMs: (shown) => (shown?.active ? POLL_MS : null) });
  const [choice, setChoice] = useState<'chain' | Step>('chain');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [error, setError] = useState('');
  async function send(path: string, method: string, body?: object) {
    setBusy(true);
    setError('');
    try {
      const next = await requestJson<WizardState>(path, {
        method,
        body: body ? JSON.stringify(body) : undefined,
      });
      replace(next);
      if (next.version) {
        setNotice(t('wizard.stored', { reason: next.version.reason }));
        onVersion();
      } else if (path.endsWith('/accept') && next.storage && !next.storage.stored) {
        setNotice(t('wizard.notStored', { message: next.storage.message ?? '' }));
      }
      return true;
    } catch (reason) {
      setError(t('wizard.error', { message: errorMessage(reason) }));
      // Another device can have started or stopped the wizard.
      void reload();
      return false;
    } finally {
      setBusy(false);
    }
  }

  const view = state?.active ? state.wizard : null;
  const storage = state?.active ? state.storage : null;
  const running = Boolean(view);
  // A trigger can store a version without a click (FR-CAL-017).
  const trigger = state?.active ? state.trigger : null;
  const storedByTrigger = trigger?.version ? trigger.count : 0;
  const versionStored = useLatest(onVersion);
  useEffect(() => {
    if (storedByTrigger > 0) versionStored.current();
  }, [storedByTrigger, versionStored]);
  const ready = view !== null && stationReady(view, storage?.stored === true);
  useEffect(() => {
    onActive?.(running);
    return () => onActive?.(false);
  }, [running, onActive]);
  return (
    <section className="settings-band calibration-wizard" aria-label={t('wizard.title')}>
      <h3>
        <Wand2 size={15} /> {t('wizard.title')}
      </h3>
      {!view ? (
        <div className="wizard-start">
          <p>{t('wizard.intro')}</p>
          {onTarget && (
            <label>
              {t('app.target')}
              <select
                className="settings-control"
                value={targetId}
                onChange={(event) => onTarget(event.target.value)}
              >
                {targets.map((target) => (
                  <option key={target.id} value={target.id}>
                    {target.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label>
            {t('wizard.stepChoice')}
            <select
              className="settings-control"
              value={choice}
              onChange={(event) => setChoice(event.target.value as 'chain' | Step)}
            >
              <option value="chain">{t('wizard.allSteps')}</option>
              {STEPS.map((step) => (
                <option key={step} value={step}>
                  {t(`wizard.step.${step}` as MessageKey)}
                </option>
              ))}
            </select>
          </label>
          <button
            className="button button-primary"
            type="button"
            disabled={busy}
            onClick={() => {
              setNotice('');
              void send(
                PATH,
                'POST',
                choice === 'chain' ? { target_id: targetId } : { target_id: targetId, step: choice },
              );
            }}
          >
            {t('wizard.start')}
          </button>
        </div>
      ) : (
        <div className="wizard-layout">
          <figure className="wizard-preview" aria-label={t('wizard.preview')}>
            {deviceId ? (
              <WizardPreview key={deviceId} deviceId={deviceId} targetId={targetId} />
            ) : (
              <figcaption>{t('wizard.noCamera')}</figcaption>
            )}
          </figure>
          <div className="wizard-panel">
            <ol className="wizard-steps" aria-label={t('wizard.progress')}>
              {view.steps.map(({ step, status }) => (
                <li
                  key={step}
                  className={`wizard-step-${status}`}
                  aria-current={step === view.current ? 'step' : undefined}
                >
                  {t(`wizard.step.${step}` as MessageKey)} · {t(`wizard.status.${status}` as MessageKey)}
                </li>
              ))}
            </ol>
            {view.current && (
              <div
                className="wizard-screen"
                role="group"
                aria-label={t(`wizard.step.${view.current}` as MessageKey)}
              >
                <h4>{t(`wizard.step.${view.current}` as MessageKey)}</h4>
                <StepScreen view={view} deviceId={deviceId} />
                {usesTrigger(view) && (
                  <p className="wizard-waiting">
                    {t(
                      view.current === 'orientation' || view.current === 'roll'
                        ? 'wizard.trigger.hintResult'
                        : 'wizard.trigger.hint',
                    )}
                  </p>
                )}
              </div>
            )}
            <TriggerNote trigger={trigger} step={view.current} />
            {view.finished && (
              <section className="wizard-summary" aria-label={t('wizard.summary')}>
                <p className="wizard-result" role="status">
                  {t('wizard.finished')}
                </p>
                <CalibrationDiffTable
                  label={t('wizard.summaryChanges')}
                  before={view.base}
                  after={view.params}
                />
              </section>
            )}
            {storage && !storage.stored && (
              <p className="wizard-waiting" role="status">
                {t('wizard.notStored', { message: storage.message ?? '' })}
              </p>
            )}
            {ready && (
              <p className="wizard-ready" role="status">
                {t('wizard.ready')}
              </p>
            )}
            <div className="wizard-actions">
              {!view.finished && (
                <>
                  <button
                    className="button button-primary"
                    type="button"
                    disabled={busy || !canAccept(view)}
                    onClick={() => void send(`${PATH}/accept`, 'POST')}
                  >
                    {t('wizard.accept')}
                  </button>
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={busy}
                    onClick={() => void send(`${PATH}/retry`, 'POST')}
                  >
                    {t('wizard.retry')}
                  </button>
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={busy || !canSkip(view)}
                    onClick={() => void send(`${PATH}/skip`, 'POST')}
                  >
                    {t('wizard.skip')}
                  </button>
                </>
              )}
              {(view.finished || ready) && onLive && (
                <button
                  className={view.finished ? 'button button-primary' : 'button button-secondary'}
                  type="button"
                  disabled={busy}
                  onClick={() => void send(PATH, 'DELETE').then((closed) => closed && onLive())}
                >
                  {t('wizard.openLive')}
                </button>
              )}
              <button
                className={view.finished || ready ? 'button button-secondary' : 'button button-danger'}
                type="button"
                disabled={busy}
                onClick={() => void send(PATH, 'DELETE')}
              >
                {t(view.finished || ready ? 'wizard.close' : 'wizard.stop')}
              </button>
            </div>
          </div>
        </div>
      )}
      {notice && (
        <p className="wizard-result" role="status">
          {notice}
        </p>
      )}
      {(error || pollError) && <Advice text={error || t('wizard.error', { message: pollError ?? '' })} />}
    </section>
  );
}
