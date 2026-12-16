import { useEffect, useMemo, useState } from 'react';
import { Crosshair, RotateCcw, Save } from 'lucide-react';
import { requestJson } from './api';
import { EquipmentNote } from './EquipmentProfiles';
import { useEquipment } from './equipment';
import { t } from './i18n';
import SettingsField from './SettingsField';
import { formDraft, formPatch, resetPatch, settingField } from './settingFields';
interface TrackerCounters {
  processed: number;
  valid: number;
  rejected: number;
  spikes: number;
  rej_confidence: number;
  rej_radius: number;
  rej_jump: number;
  rej_no_candidate: number;
  dropped_frames: number;
  segments: number;
}
interface Performance {
  capture_fps: number;
  processing_fps: number;
  processing_mean_us: number;
  captured: number;
  pipeline_drops: number;
  tracker?: TrackerCounters | null;
}

interface Field {
  group: 'gate' | 'tracking' | 'trace';
  key: string;
  label: string;
  help: string;
  step?: number;
}

/**
 * Detection tolerances (docs/08 §3, §6). Ranges and defaults come from the
 * generated settings schema, never from this file (AGENTS.md A3).
 */
export const TRACKING_FIELDS: Field[] = [
  {
    group: 'gate',
    key: 'min_confidence',
    label: t('tracking.minimumConfidence'),
    help: t('tracking.detectionsBelowRejectedLower'),
    step: 0.05,
  },
  {
    group: 'gate',
    key: 'radius_pct',
    label: t('tracking.radiusTolerance'),
    help: t('tracking.allowedDeviationRadiusRecorded'),
    step: 1,
  },
  {
    group: 'gate',
    key: 'jump_px',
    label: t('tracking.jumpTolerancePx'),
    help: t('tracking.minimumAllowedDistancePredicted'),
    step: 1,
  },
  {
    group: 'gate',
    key: 'v_max_mm_s',
    label: t('tracking.maxAimSpeedMm'),
    help: t('tracking.fastestPlausibleAimMovement'),
    step: 100,
  },
  {
    group: 'gate',
    key: 'spike_filter',
    label: t('tracking.spikeFilter'),
    help: t('tracking.dropsOneFrameJumps'),
  },
  {
    group: 'tracking',
    key: 'roi_factor',
    label: t('tracking.searchWindowRadius'),
    help: t('tracking.sizeTrackingWindowAround'),
    step: 0.1,
  },
  {
    group: 'tracking',
    key: 'acquire_after_ms',
    label: t('tracking.fullFrameSearchAfter'),
    help: t('tracking.timeWithoutValidDetection'),
    step: 10,
  },
  {
    group: 'tracking',
    key: 'acq_frames',
    label: t('tracking.framesLock'),
    help: t('tracking.consecutiveValidFramesNeeded'),
    step: 1,
  },
  {
    group: 'trace',
    key: 'gap_break_ms',
    label: t('tracking.bridgeGapsUpMs'),
    help: t('tracking.detectionDropoutsUpLong'),
    step: 10,
  },
];

const FIELDS = TRACKING_FIELDS.map((field) => ({
  ...field,
  schema: settingField(`${field.group}.${field.key}`),
}));
const SCHEMA_FIELDS = FIELDS.map((field) => field.schema);

function rate(part: number, whole: number): string {
  return whole > 0 ? `${((100 * part) / whole).toFixed(1)} %` : '--';
}

export default function TrackingSettings() {
  const [saved, setSaved] = useState<unknown>(null);
  const [sources, setSources] = useState<Record<string, string>>({});
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [deviceId, setDeviceId] = useState<string | null>(null);
  const [performance, setPerformance] = useState<Performance | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const { current } = useEquipment();

  useEffect(() => {
    let active = true;
    void Promise.all([
      requestJson<{ settings: unknown; sources?: Record<string, string>; load_error: string | null }>(
        '/api/v1/settings/app',
      ),
      requestJson<{ selected_device_id: string | null }>('/api/v1/settings'),
    ])
      .then(([app, camera]) => {
        if (!active) return;
        setSaved(app.settings);
        setSources(app.sources ?? {});
        setDraft(formDraft(SCHEMA_FIELDS, app.settings));
        setDeviceId(camera.selected_device_id);
        if (app.load_error) setError(t('tracking.savedSettingsCouldNot', { load_error: app.load_error }));
      })
      .catch((reason: unknown) => {
        if (active)
          setError(reason instanceof Error ? reason.message : t('tracking.trackingSettingsUnavailable'));
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!deviceId) return;
    let active = true;
    const poll = () =>
      void requestJson<Performance>(`/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/performance`)
        .then((value) => active && setPerformance(value))
        .catch(() => active && setPerformance(null));
    poll();
    const timer = window.setInterval(poll, 1000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [deviceId]);

  const changed = useMemo(() => (saved ? formPatch(SCHEMA_FIELDS, saved, draft) : null), [saved, draft]);

  async function send(patch: unknown) {
    setBusy(true);
    setError('');
    try {
      const result = await requestJson<{ settings: unknown; sources?: Record<string, string> }>(
        '/api/v1/settings/app',
        { method: 'PATCH', body: JSON.stringify(patch) },
      );
      setSaved(result.settings);
      setSources(result.sources ?? {});
      setDraft(formDraft(SCHEMA_FIELDS, result.settings));
    } catch (reason) {
      const text = reason instanceof Error ? reason.message : t('tracking.couldNotSaveTracking');
      try {
        setError((JSON.parse(text) as { errors: string[] }).errors.join('; '));
      } catch {
        setError(text);
      }
    } finally {
      setBusy(false);
    }
  }

  const tracker = performance?.tracker;
  return (
    <section className="settings-band" aria-label={t('tracking.trackingDetection')}>
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Crosshair size={17} />
        </span>
        <div>
          <h2>{t('tracking.trackingDetection')}</h2>
          <EquipmentNote />
        </div>
      </div>
      {saved !== null && (
        <form
          className="settings-fields"
          onSubmit={(event) => {
            event.preventDefault();
            if (changed && Object.keys(changed).length > 0) void send(changed);
          }}
        >
          {FIELDS.map((field) => (
            <SettingsField
              key={field.schema.path}
              field={field.schema}
              text={draft[field.schema.path] ?? ''}
              onChange={(value) => setDraft((previous) => ({ ...previous, [field.schema.path]: value }))}
              label={field.label}
              help={field.help}
              autoLabel={t('tracking.automaticGapBridging')}
              step={field.step}
              source={sources[field.schema.path]}
              profile={current?.name}
            />
          ))}
          <div className="tracking-actions">
            <button
              className="button button-secondary"
              type="submit"
              disabled={busy || !changed || Object.keys(changed).length === 0}
            >
              <Save size={15} /> {t('tracking.applyTolerances')}
            </button>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={() => void send(resetPatch(SCHEMA_FIELDS))}
            >
              <RotateCcw size={15} /> {t('tracking.resetDefaults')}
            </button>
          </div>
        </form>
      )}
      {performance && (
        <div className="tracking-diagnostics" role="status" aria-label={t('tracking.trackingDiagnostics')}>
          <span>
            {t('tracking.processingFpsMsFrame', {
              processing_fps: performance.processing_fps.toFixed(1),
              capture_fps: performance.capture_fps.toFixed(1),
              value: (performance.processing_mean_us / 1000).toFixed(1),
              rate: rate(performance.pipeline_drops, performance.captured),
            })}
          </span>
          {tracker && (
            <span>
              {t('tracking.trackerCounters', {
                valid: rate(tracker.valid, tracker.processed),
                noDisk: rate(tracker.rej_no_candidate, tracker.processed),
                confidence: rate(tracker.rej_confidence, tracker.processed),
                radius: rate(tracker.rej_radius, tracker.processed),
                jump: rate(tracker.rej_jump, tracker.processed),
                spikes: tracker.spikes,
                segments: tracker.segments,
              })}
            </span>
          )}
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
