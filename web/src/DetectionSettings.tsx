import { useEffect, useRef, useState } from 'react';
import { Cpu, RotateCcw } from 'lucide-react';
import { changeSettings, requestJson, settingsErrorText } from './api';
import { publishAppSettings, useSettingsRevision } from './appSettings';
import { performancePath } from './cameraPerformance';
import { enumValues, groupKeys, settingSchema } from './settingsSchema';
import './detectionSettings.css';
import { EquipmentNote } from './EquipmentProfiles';
import DetectorParameters from './DetectorParametersForm';
import RadiusPlot from './RadiusPlot';
import SettingsForm from './SettingsForm';
import { DEBUG_VIEWS, type DebugView } from './PreviewDebugOverlay';
import { t } from './i18n';
import { useHiddenSettings, useUiMode } from './uiMode';
import { useLoad } from './useLoad';

/** `detector.*` settings (docs/08 §5, appendix A). */
type Fusion = 'single' | 'cascade' | 'consensus';
type DetectorId = 'D1' | 'D2' | 'D3';
interface DetectorSettings {
  fusion: Fusion;
  primary: DetectorId;
  consensus_set: DetectorId[];
  cascade_refine: boolean;
  cascade_fallback: boolean;
}

/** The newest run of a method (FR-DET-014); `result` is null without a disc. */
interface LastRun {
  calls_ago: number;
  result: { u: number; v: number; r: number; confidence: number } | null;
}
/** Per-method work counters from the camera performance endpoint. */
interface MethodWork {
  available: boolean;
  runs: number;
  found: number;
  used: number;
  mean_us: number;
  unavailable: number;
  last?: LastRun | null;
}
/** The tracker counters that the warnings use (FR-DET-014). */
interface TrackerWork {
  processed: number;
  rej_confidence: number;
  /** The part of `rej_confidence` from an image without a target. */
  rej_faint: number;
  rej_no_candidate: number;
}
interface DetectionWork {
  detector: DetectorSettings;
  calls: number;
  fused: number;
  mean_us: number;
  methods: Record<DetectorId, MethodWork>;
}

/** The answer of the performance route; the station sends no document before the first capture. */
type DetectionReport = {
  running?: boolean;
  detection?: DetectionWork | null;
  tracker?: TrackerWork | null;
} | null;

interface Counters {
  work: DetectionWork | null;
  tracker: TrackerWork | null;
  /** Share of the frames of the last poll interval that fail the confidence gate. */
  confidenceRejects: number | null;
  /** Share of the frames of the last poll interval without a target. */
  noTarget: number;
}
const NO_COUNTERS: Counters = { work: null, tracker: null, confidenceRejects: null, noTarget: 0 };

/**
 * The shares over the last poll interval. The counters are cumulative, so
 * the function compares `report` with the poll before it. A faint disc is
 * noise of an image without a target: it has its own note.
 */
function count(report: DetectionReport, shown: Counters | null): Counters {
  const { tracker: previous, confidenceRejects, noTarget } = shown ?? NO_COUNTERS;
  const work = (report?.running && report.detection) || null;
  const tracker = (report?.running && report.tracker) || null;
  const processed = tracker && previous ? tracker.processed - previous.processed : 0;
  if (!tracker || !previous || processed < 10) return { work, tracker, confidenceRejects, noTarget };
  const faint = tracker.rej_faint - previous.rej_faint;
  return {
    work,
    tracker,
    confidenceRejects: (tracker.rej_confidence - previous.rej_confidence - faint) / processed,
    noTarget: (tracker.rej_no_candidate - previous.rej_no_candidate + faint) / processed,
  };
}

const FUSIONS = enumValues('detector', 'fusion') as Fusion[];
const DETECTORS = enumValues('detector', 'primary') as DetectorId[];
const MIN_CONSENSUS = settingSchema('detector', 'consensus_set')?.minItems ?? 1;

const FUSION_TEXT: Record<Fusion, { label: string; help: string }> = {
  single: {
    label: t('detection.singleDetector'),
    help: t('detection.runsOneDetectorOnly'),
  },
  cascade: {
    label: t('detection.cascadeRecommended'),
    help: t('detection.d1FindsDiskD2'),
  },
  consensus: {
    label: t('detection.consensus'),
    help: t('detection.runsEverySelectedDetector'),
  },
};

const DETECTOR_TEXT: Record<DetectorId, { label: string; help: string }> = {
  D1: {
    label: t('detection.d1ThresholdBlob'),
    help: t('detection.fastestFindsDarkDisk'),
  },
  D2: {
    label: t('detection.params.group.d2'),
    help: t('detection.mostPreciseSubPixel'),
  },
  D3: {
    label: t('detection.params.group.d3'),
    help: t('detection.slowestButMostRobust'),
  },
};

function percent(part: number, whole: number): string {
  return whole > 0 ? `${Math.round((100 * part) / whole)} %` : '--';
}

function microseconds(value: number): string {
  return value >= 1000
    ? t('unit.msValue', { value: (value / 1000).toFixed(2) })
    : t('unit.usValue', { value: Math.round(value) });
}

/** The centre, radius and confidence cells of the newest run of a method. */
function LastRunCells({ last }: { last: LastRun | null }) {
  const result = last?.result;
  return (
    <>
      <td>
        {result ? `${result.u.toFixed(1)}, ${result.v.toFixed(1)}` : last ? t('detection.noDisc') : '--'}
        {last && last.calls_ago > 0 && <small> {t('detection.callsAgo', { calls: last.calls_ago })}</small>}
      </td>
      <td>{result ? result.r.toFixed(1) : '--'}</td>
      <td>{result ? result.confidence.toFixed(2) : '--'}</td>
    </>
  );
}

function describe(settings: DetectorSettings): string {
  if (settings.fusion === 'single') return t('detection.singleLabel', { primary: settings.primary });
  if (settings.fusion === 'consensus')
    return t('detection.consensusLabel', { consensus_set: settings.consensus_set.join('+') });
  return t('detection.cascadeLabel', {
    detectors: settings.cascade_fallback ? 'D1/D3' : 'D1',
    refine: settings.cascade_refine ? ' → D2' : '',
  });
}

function errorText(reason: unknown, fallback: string): string {
  return reason instanceof Error ? settingsErrorText(reason) : fallback;
}

/**
 * Settings → Detection methods (FR-DET-005, FR-SET-004): which detectors
 * run and how they combine, applied live, with the measured cost of each
 * method in the running camera pipeline. Option values come from the
 * generated schema (AGENTS.md A3).
 */
export default function DetectionSettings({
  deviceId,
  debugView,
  onDebugViewChange,
  previewing,
}: {
  deviceId: string;
  /** Debug overlay mode of the camera preview (FR-DET-012). */
  debugView: DebugView;
  onDebugViewChange: (view: DebugView) => void;
  /** Whether the camera preview is on; the debug view needs it. */
  previewing: boolean;
}) {
  const [settings, setSettings] = useState<DetectorSettings | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const latestRequest = useRef(0);
  const revision = useSettingsRevision();
  // FR-UI-008: the simple mode hides the methods, the debug view and the
  // statistics. The parts stay mounted, so a changed setting still counts.
  // The warnings still show.
  const [mode] = useUiMode();
  const simple = mode === 'simple';
  useHiddenSettings(
    groupKeys('detector').map((key) => `detector.${key}`),
    settings && { detector: settings },
  );

  useEffect(() => {
    let active = true;
    // The read waits for the changes before it, so its answer is not older than theirs.
    void changeSettings<{ settings: { detector: DetectorSettings } }>('/api/v1/settings/app', {})
      .then((app) => active && setSettings(app.settings.detector))
      .catch(
        (reason: unknown) =>
          active && setError(errorText(reason, t('detection.detectionSettingsUnavailable'))),
      );
    return () => {
      active = false;
    };
  }, [revision]);

  const poll = useLoad<Counters>(deviceId ? performancePath(deviceId) : null, {
    read: async (path, signal, shown) => count(await requestJson<DetectionReport>(path, { signal }), shown),
    pollMs: 1000,
  });
  const work = poll.error === null ? (poll.data?.work ?? null) : null;
  const { confidenceRejects, noTarget } = poll.data ?? NO_COUNTERS;

  /**
   * Saves a `detector.*` merge patch. Choices show at once; the station's
   * answer to the latest request then replaces them (a rejected change
   * reverts to what the station holds).
   */
  async function save(patch: Partial<DetectorSettings> | Record<string, null>, optimistic: boolean) {
    const request = ++latestRequest.current;
    if (optimistic && settings) setSettings({ ...settings, ...(patch as Partial<DetectorSettings>) });
    setBusy(true);
    setError('');
    try {
      const result = await changeSettings<{ settings: { detector: DetectorSettings } }>(
        '/api/v1/settings/app',
        {
          method: 'PATCH',
          body: JSON.stringify({ detector: patch }),
        },
      );
      if (request === latestRequest.current) {
        setSettings(result.settings.detector);
        publishAppSettings(result.settings);
      }
    } catch (reason) {
      setError(errorText(reason, t('detection.couldNotSaveDetection')));
      // Show what the station actually holds again.
      void requestJson<{ settings: { detector: DetectorSettings } }>('/api/v1/settings/app')
        .then((app) => request === latestRequest.current && setSettings(app.settings.detector))
        .catch(() => undefined);
    } finally {
      if (request === latestRequest.current) setBusy(false);
    }
  }
  const update = (patch: Partial<DetectorSettings>) => void save(patch, true);

  function toggleConsensus(id: DetectorId, on: boolean) {
    if (!settings) return;
    const set = on
      ? [...settings.consensus_set, id]
      : settings.consensus_set.filter((member) => member !== id);
    update({ consensus_set: DETECTORS.filter((member) => set.includes(member)) });
  }

  // `null` restores each detector.* setting to its schema default.
  const resetPatch = Object.fromEntries(groupKeys('detector').map((key) => [key, null]));
  const confidenceWarning = Boolean(work && confidenceRejects !== null && confidenceRejects > 0.3);

  return (
    <section
      className="settings-band"
      aria-label={t('detection.detectionMethods')}
      hidden={simple && !confidenceWarning && !error}
    >
      <div className="settings-section-heading" hidden={simple}>
        <span className="settings-section-icon">
          <Cpu size={17} />
        </span>
        <div>
          <h2>{t('detection.detectionMethods')}</h2>
          <EquipmentNote />
        </div>
        <button
          className="button button-secondary detection-reset"
          type="button"
          disabled={busy || !settings}
          onClick={() => void save(resetPatch, false)}
        >
          <RotateCcw size={15} /> {t('detection.resetDefaults')}
        </button>
      </div>
      {settings && (
        <div className="detection-methods" hidden={simple}>
          <fieldset className="detection-fieldset">
            <legend>{t('detection.howDetectorsCombined')}</legend>
            {FUSIONS.map((fusion) => (
              <label key={fusion} className="detection-choice">
                <input
                  type="radio"
                  data-setting-key="detector.fusion"
                  name="detector-fusion"
                  value={fusion}
                  checked={settings.fusion === fusion}
                  onChange={() => update({ fusion })}
                />
                <span>
                  <strong>{FUSION_TEXT[fusion].label}</strong>
                  <small>{FUSION_TEXT[fusion].help}</small>
                </span>
              </label>
            ))}
          </fieldset>

          <fieldset className="detection-fieldset">
            {settings.fusion === 'single' && (
              <>
                <legend>{t('detection.detector')}</legend>
                {DETECTORS.map((id) => (
                  <label key={id} className="detection-choice">
                    <input
                      type="radio"
                      data-setting-key="detector.primary"
                      name="detector-primary"
                      value={id}
                      checked={settings.primary === id}
                      onChange={() => update({ primary: id })}
                    />
                    <span>
                      <strong>{DETECTOR_TEXT[id].label}</strong>
                      <small>{DETECTOR_TEXT[id].help}</small>
                    </span>
                  </label>
                ))}
                {settings.primary === 'D2' && (
                  <p className="detection-note" role="note">
                    {t('detection.d2AloneNeverFinds')}
                  </p>
                )}
              </>
            )}
            {settings.fusion === 'cascade' && (
              <>
                <legend>{t('detection.cascadeStages')}</legend>
                <p className="detection-note">
                  {t('detection.alwaysRunsFirst', {
                    label: DETECTOR_TEXT.D1.label,
                    help: DETECTOR_TEXT.D1.help,
                  })}
                </p>
                <label className="detection-choice">
                  <input
                    type="checkbox"
                    data-setting-key="detector.cascade_refine"
                    checked={settings.cascade_refine}
                    onChange={(event) => update({ cascade_refine: event.target.checked })}
                  />
                  <span>
                    <strong>{t('detection.refineD2EdgeFit')}</strong>
                    <small>{t('detection.subPixelCentreAbout')}</small>
                  </span>
                </label>
                <label className="detection-choice">
                  <input
                    type="checkbox"
                    data-setting-key="detector.cascade_fallback"
                    checked={settings.cascade_fallback}
                    onChange={(event) => update({ cascade_fallback: event.target.checked })}
                  />
                  <span>
                    <strong>{t('detection.fallBackD3Circle')}</strong>
                    <small>{t('detection.rescuesFramesWhereD1')}</small>
                  </span>
                </label>
              </>
            )}
            {settings.fusion === 'consensus' && (
              <>
                <legend>{t('detection.detectorsThatVote')}</legend>
                {DETECTORS.map((id) => {
                  const checked = settings.consensus_set.includes(id);
                  return (
                    <label key={id} className="detection-choice">
                      <input
                        type="checkbox"
                        data-setting-key="detector.consensus_set"
                        checked={checked}
                        disabled={checked && settings.consensus_set.length <= MIN_CONSENSUS}
                        onChange={(event) => toggleConsensus(id, event.target.checked)}
                      />
                      <span>
                        <strong>{DETECTOR_TEXT[id].label}</strong>
                        <small>{DETECTOR_TEXT[id].help}</small>
                      </span>
                    </label>
                  );
                })}
                <p className="detection-note">{t('detection.everySelectedDetectorRuns')}</p>
              </>
            )}
          </fieldset>
        </div>
      )}

      {/* FR-SET-013: the detector parameters are closed until the user opens them. */}
      <details className="settings-advanced" hidden={simple}>
        <summary>{t('detection.advanced')}</summary>
        <DetectorParameters />
        <SettingsForm group="d1" />
        <SettingsForm group="tracking" />
      </details>

      <label className="detection-debug-view" htmlFor="detection-debug-view" hidden={simple}>
        <span>{t('detection.debugView')}</span>
        <select
          id="detection-debug-view"
          className="settings-control"
          value={debugView}
          disabled={!previewing}
          onChange={(event) => onDebugViewChange(event.target.value as DebugView)}
        >
          {DEBUG_VIEWS.map((view) => (
            <option key={view.value} value={view.value}>
              {view.label}
            </option>
          ))}
        </select>
        {!previewing && <small>{t('detection.debugView.help')}</small>}
      </label>

      <div className="detection-work" role="status" aria-label={t('detection.detectionCost')} hidden={simple}>
        {work ? (
          <>
            <p>
              {t('detection.measured')} {describe(work.detector)} {t('detection.over')} {work.calls}{' '}
              {t('detection.detectionCalls')} <strong>{microseconds(work.mean_us)}</strong>{' '}
              {t('detection.perCallDiskFound')} {percent(work.fused, work.calls)}.
            </p>
            <div className="detection-work-table">
              <table>
                <thead>
                  <tr>
                    <th scope="col">{t('detection.method')}</th>
                    <th scope="col">{t('detection.ran')}</th>
                    <th scope="col">{t('detection.foundDisk')}</th>
                    <th scope="col">{t('detection.usedResult')}</th>
                    <th scope="col">{t('detection.timePerRun')}</th>
                    <th scope="col">{t('detection.centrePx')}</th>
                    <th scope="col">{t('detection.radiusPx')}</th>
                    <th scope="col">{t('detection.confidence')}</th>
                  </tr>
                </thead>
                <tbody>
                  {DETECTORS.filter(
                    (id) => work.methods[id].available || work.methods[id].unavailable > 0,
                  ).map((id) => {
                    const method = work.methods[id];
                    return (
                      <tr key={id}>
                        <th scope="row">{DETECTOR_TEXT[id].label}</th>
                        <td>{percent(method.runs, work.calls)}</td>
                        <td>{percent(method.found, method.runs)}</td>
                        <td>{percent(method.used, work.fused)}</td>
                        <td>
                          {method.runs > 0 ? microseconds(method.mean_us) : '--'}
                          {method.unavailable > 0 &&
                            t('detection.notAvailable', { unavailable: method.unavailable })}
                        </td>
                        <LastRunCells last={method.last ?? null} />
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <small>{t('detection.countersRestartWheneverDetection')}</small>
          </>
        ) : (
          <small>{t('detection.startCameraPreviewSession')}</small>
        )}
      </div>
      {work && !simple && <RadiusPlot deviceId={deviceId} />}
      {confidenceWarning && confidenceRejects !== null && (
        <div className="settings-warning" role="alert" aria-label={t('detection.detectionConfidenceWarning')}>
          {Math.round(confidenceRejects * 100)} {t('detection.framesFailTrackerS')}
          {settings && (settings.fusion !== 'cascade' || !settings.cascade_refine)
            ? t('detection.withoutD2RefinementConfidence')
            : t('detection.improveLightingLowerMinimum')}
        </div>
      )}
      {work && !confidenceWarning && noTarget > 0.5 && (
        <p className="detection-no-target" role="status" aria-label={t('detection.noTarget')}>
          {t('detection.noTargetHelp')}
        </p>
      )}
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
