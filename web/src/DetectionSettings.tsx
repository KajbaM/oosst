import { useEffect, useRef, useState } from 'react';
import { Cpu, RotateCcw } from 'lucide-react';
import { requestJson } from './api';
import { enumValues, groupKeys, settingSchema } from './settingsSchema';
import './detectionSettings.css';
import { EquipmentNote } from './EquipmentProfiles';
import DetectorParameters from './DetectorParametersForm';
import { DEBUG_VIEWS, type DebugView } from './PreviewDebugOverlay';
import { t } from './i18n';

/** `detector.*` settings (docs/08 §5, appendix A). */
type Fusion = 'single' | 'cascade' | 'consensus';
type DetectorId = 'D1' | 'D2' | 'D3' | 'D4';
interface DetectorSettings {
  fusion: Fusion;
  primary: DetectorId;
  consensus_set: DetectorId[];
  cascade_refine: boolean;
  cascade_fallback: boolean;
}

/** Per-method work counters from the camera performance endpoint. */
interface MethodWork {
  available: boolean;
  runs: number;
  found: number;
  used: number;
  mean_us: number;
  unavailable: number;
}
interface DetectionWork {
  detector: DetectorSettings;
  calls: number;
  fused: number;
  mean_us: number;
  methods: Record<DetectorId, MethodWork>;
}

const FUSIONS = enumValues('detector', 'fusion') as Fusion[];
const DETECTORS = enumValues('detector', 'primary') as DetectorId[];
const MIN_CONSENSUS = settingSchema('detector', 'consensus_set')?.minItems ?? 1;

const FUSION_TEXT: Record<Fusion, { label: string; help: string }> = {
  single: {
    label: 'Single detector',
    help: 'Runs one detector only. Lowest CPU use, but you get only that detector’s precision and robustness.',
  },
  cascade: {
    label: 'Cascade (recommended)',
    help: 'D1 finds the disk, D2 refines its centre, D3 searches only when D1 finds nothing. Best precision for little extra CPU.',
  },
  consensus: {
    label: 'Consensus',
    help: 'Runs every selected detector on every frame and averages the ones that agree. Most robust against false detections; highest CPU use.',
  },
};

const DETECTOR_TEXT: Record<DetectorId, { label: string; help: string }> = {
  D1: {
    label: 'D1 · threshold blob',
    help: 'Fastest. Finds the dark disk by brightness and takes the centre of its pixels. Precise on an evenly lit target; depends on the threshold.',
  },
  D2: {
    label: 'D2 · edge fit',
    help: 'Most precise (sub-pixel circle fit to the disk edge), moderate CPU. It only refines a known position and cannot find the target on its own.',
  },
  D3: {
    label: 'D3 · circle search',
    help: 'Slowest but most robust: votes for circle centres from edges, needs no threshold, copes with uneven light. Lower precision.',
  },
  D4: {
    label: 'D4 · template match',
    help: 'Not available in this build.',
  },
};

function percent(part: number, whole: number): string {
  return whole > 0 ? `${Math.round((100 * part) / whole)} %` : '--';
}

function microseconds(value: number): string {
  return value >= 1000 ? `${(value / 1000).toFixed(2)} ms` : `${Math.round(value)} µs`;
}

function describe(settings: DetectorSettings): string {
  if (settings.fusion === 'single') return `single ${settings.primary}`;
  if (settings.fusion === 'consensus') return `consensus ${settings.consensus_set.join('+')}`;
  return `cascade ${settings.cascade_fallback ? 'D1/D3' : 'D1'}${settings.cascade_refine ? ' → D2' : ''}`;
}

function errorText(reason: unknown, fallback: string): string {
  const text = reason instanceof Error ? reason.message : fallback;
  try {
    return (JSON.parse(text) as { errors: string[] }).errors.join('; ');
  } catch {
    return text;
  }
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
  const [work, setWork] = useState<DetectionWork | null>(null);
  // Share of frames failing the tracker's confidence gate over the last
  // poll interval (counters are cumulative, so successive polls are diffed).
  const [confidenceRejects, setConfidenceRejects] = useState<number | null>(null);
  const previousTracker = useRef<{ processed: number; rej_confidence: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const latestRequest = useRef(0);

  useEffect(() => {
    let active = true;
    void requestJson<{ settings: { detector: DetectorSettings } }>('/api/v1/settings/app')
      .then((app) => active && setSettings(app.settings.detector))
      .catch((reason: unknown) => active && setError(errorText(reason, 'Detection settings unavailable')));
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    setWork(null);
    if (!deviceId) return;
    let active = true;
    const poll = () =>
      void requestJson<{
        running?: boolean;
        detection?: DetectionWork | null;
        tracker?: { processed: number; rej_confidence: number } | null;
      } | null>(`/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/performance`)
        .then((value) => {
          if (!active) return;
          setWork(value?.running ? (value.detection ?? null) : null);
          const tracker = value?.running ? value.tracker : null;
          const previous = previousTracker.current;
          previousTracker.current = tracker ?? null;
          if (!tracker || !previous || tracker.processed < previous.processed) return;
          const processed = tracker.processed - previous.processed;
          if (processed >= 10)
            setConfidenceRejects((tracker.rej_confidence - previous.rej_confidence) / processed);
        })
        .catch(() => active && setWork(null));
    poll();
    const timer = window.setInterval(poll, 1000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [deviceId]);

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
      const result = await requestJson<{ settings: { detector: DetectorSettings } }>('/api/v1/settings/app', {
        method: 'PATCH',
        body: JSON.stringify({ detector: patch }),
      });
      if (request === latestRequest.current) setSettings(result.settings.detector);
    } catch (reason) {
      setError(errorText(reason, 'Could not save detection settings'));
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
  // D4 is never built by the station; offer it only to switch away from it.
  const shown = (id: DetectorId, inUse: boolean) => id !== 'D4' || inUse;

  return (
    <section className="settings-band" aria-label="Detection methods">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Cpu size={17} />
        </span>
        <div>
          <span className="eyebrow">ACCURACY VS CPU</span>
          <h2>Detection methods</h2>
          <EquipmentNote />
        </div>
        <button
          className="button button-secondary detection-reset"
          type="button"
          disabled={busy || !settings}
          onClick={() => void save(resetPatch, false)}
        >
          <RotateCcw size={15} /> Reset to defaults
        </button>
      </div>
      {settings && (
        <div className="detection-methods">
          <fieldset className="detection-fieldset">
            <legend>How detectors are combined</legend>
            {FUSIONS.map((fusion) => (
              <label key={fusion} className="detection-choice">
                <input
                  type="radio"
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
                <legend>Detector</legend>
                {DETECTORS.filter((id) => shown(id, settings.primary === id)).map((id) => (
                  <label key={id} className="detection-choice">
                    <input
                      type="radio"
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
                    D2 alone never finds the target from scratch: tracking only works while a position is
                    already known. Choose D1 or D3 unless you are testing D2.
                  </p>
                )}
              </>
            )}
            {settings.fusion === 'cascade' && (
              <>
                <legend>Cascade stages</legend>
                <p className="detection-note">
                  {DETECTOR_TEXT.D1.label} always runs first. {DETECTOR_TEXT.D1.help}
                </p>
                <label className="detection-choice">
                  <input
                    type="checkbox"
                    checked={settings.cascade_refine}
                    onChange={(event) => update({ cascade_refine: event.target.checked })}
                  />
                  <span>
                    <strong>Refine with D2 edge fit</strong>
                    <small>
                      Sub-pixel centre (about 0.03 px instead of 0.08 px on a clean disk). Adds D2’s time to
                      every frame. Turn off on a slow machine if frames are dropped.
                    </small>
                  </span>
                </label>
                <label className="detection-choice">
                  <input
                    type="checkbox"
                    checked={settings.cascade_fallback}
                    onChange={(event) => update({ cascade_fallback: event.target.checked })}
                  />
                  <span>
                    <strong>Fall back to D3 circle search</strong>
                    <small>
                      Rescues frames where D1 finds nothing (glare, uneven light). Costs time only on those
                      frames; off reports them as “no disk”.
                    </small>
                  </span>
                </label>
              </>
            )}
            {settings.fusion === 'consensus' && (
              <>
                <legend>Detectors that vote</legend>
                {DETECTORS.filter((id) => shown(id, settings.consensus_set.includes(id))).map((id) => {
                  const checked = settings.consensus_set.includes(id);
                  return (
                    <label key={id} className="detection-choice">
                      <input
                        type="checkbox"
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
                <p className="detection-note">
                  Every selected detector runs on every frame. Two or more must agree for full confidence.
                </p>
              </>
            )}
          </fieldset>
        </div>
      )}

      <DetectorParameters />

      <label className="detection-debug-view" htmlFor="detection-debug-view">
        <span>{t('detection.debugView')}</span>
        <select
          id="detection-debug-view"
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

      <div className="detection-work" role="status" aria-label="Detection cost">
        {work ? (
          <>
            <p>
              Measured with {describe(work.detector)} over {work.calls} detection calls:{' '}
              <strong>{microseconds(work.mean_us)}</strong> per call, disk found in{' '}
              {percent(work.fused, work.calls)}.
            </p>
            <table>
              <thead>
                <tr>
                  <th scope="col">Method</th>
                  <th scope="col">Ran</th>
                  <th scope="col">Found a disk</th>
                  <th scope="col">Used in result</th>
                  <th scope="col">Time per run</th>
                </tr>
              </thead>
              <tbody>
                {DETECTORS.filter((id) => work.methods[id].available || work.methods[id].unavailable > 0).map(
                  (id) => {
                    const method = work.methods[id];
                    return (
                      <tr key={id}>
                        <th scope="row">{DETECTOR_TEXT[id].label}</th>
                        <td>{percent(method.runs, work.calls)}</td>
                        <td>{percent(method.found, method.runs)}</td>
                        <td>{percent(method.used, work.fused)}</td>
                        <td>
                          {method.runs > 0 ? microseconds(method.mean_us) : '--'}
                          {method.unavailable > 0 && ` · not available (${method.unavailable}×)`}
                        </td>
                      </tr>
                    );
                  },
                )}
              </tbody>
            </table>
            <small>Counters restart whenever the detection settings change.</small>
          </>
        ) : (
          <small>
            Start the camera preview or a session to measure what each detector costs on this machine.
          </small>
        )}
      </div>
      {work && confidenceRejects !== null && confidenceRejects > 0.3 && (
        <div className="settings-warning" role="alert" aria-label="Detection confidence warning">
          {Math.round(confidenceRejects * 100)} % of frames fail the tracker&apos;s minimum confidence, so the
          trace breaks up and audio-triggered shots are rejected.
          {settings && (settings.fusion !== 'cascade' || !settings.cascade_refine)
            ? ' Without D2 refinement the confidence of D1 depends on image contrast: use Cascade with D2 refinement, or lower Minimum confidence in Tracking and detection.'
            : ' Improve lighting or lower Minimum confidence in Tracking and detection.'}
        </div>
      )}
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
