import { useEffect, useState } from 'react';
import { Crosshair, RotateCcw } from 'lucide-react';
import { changeSettings, requestJson, settingsErrorText } from './api';
import { publishAppSettings, useSettingsRevision } from './appSettings';
import { EquipmentNote } from './EquipmentProfiles';
import { performancePath } from './cameraPerformance';
import { useEquipment } from './equipment';
import { t } from './i18n';
import { PendingEdits } from './pendingEdits';
import SettingsField from './SettingsField';
import {
  changedPatch,
  followDraft,
  formDraft,
  resetPatch,
  resetTexts,
  settingField,
  type SettingField,
} from './settingFields';
import { useHiddenSettings } from './uiMode';
import { useLatest } from './useLatest';
import { useLoad } from './useLoad';
interface TrackerCounters {
  processed: number;
  valid: number;
  rejected: number;
  spikes: number;
  rej_confidence: number;
  rej_faint: number;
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
    key: 'jump_pct',
    label: t('tracking.jumpTolerance'),
    help: t('tracking.minimumAllowedDistancePredicted'),
    step: 0.05,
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
  const [pending] = useState(() => new PendingEdits());
  const [deviceId, setDeviceId] = useState<string | null>(null);
  const poll = useLoad<Performance | null>(deviceId ? performancePath(deviceId) : null, { pollMs: 1000 });
  const performance = poll.error === null ? poll.data : null;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const { current } = useEquipment();
  const revision = useSettingsRevision();
  const shown = useLatest(saved);
  const shows = useHiddenSettings(
    SCHEMA_FIELDS.map((field) => field.path),
    saved,
  );

  useEffect(() => {
    let active = true;
    void Promise.all([
      // The read waits for the changes before it, so its answer is not older than theirs.
      changeSettings<{ settings: unknown; sources?: Record<string, string>; load_error: string | null }>(
        '/api/v1/settings/app',
        {},
      ),
      requestJson<{ selected_device_id: string | null }>('/api/v1/settings'),
    ])
      .then(([app, camera]) => {
        if (!active) return;
        const before = formDraft(SCHEMA_FIELDS, shown.current);
        setSaved(app.settings);
        setSources(app.sources ?? {});
        setDraft((previous) => followDraft(previous, before, formDraft(SCHEMA_FIELDS, app.settings)));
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
  }, [revision, shown]);

  /**
   * Sends a patch of the fields in `texts`. The answer replaces the inputs
   * of these fields only, and not an input that the user edited since.
   */
  async function send(body: unknown, texts: Readonly<Record<string, string | null>>) {
    const patch = pending.sent(texts);
    setBusy(true);
    setError('');
    try {
      const result = await changeSettings<{ settings: unknown; sources?: Record<string, string> }>(
        '/api/v1/settings/app',
        { method: 'PATCH', body: JSON.stringify(body) },
      );
      const { paths, newest } = pending.answered(patch);
      if (newest) {
        setSaved(result.settings);
        setSources(result.sources ?? {});
        publishAppSettings(result.settings);
      }
      const answered = SCHEMA_FIELDS.filter((field) => paths.includes(field.path));
      setDraft((previous) => ({ ...previous, ...formDraft(answered, result.settings) }));
    } catch (reason) {
      pending.answered(patch);
      setError(reason instanceof Error ? settingsErrorText(reason) : t('tracking.couldNotSaveTracking'));
    } finally {
      setBusy(false);
    }
  }

  /** Applies one field: a valid value that differs from the station value. */
  function commit(field: SettingField, text: string) {
    const patch = saved ? changedPatch(pending, field, saved, text) : null;
    if (patch) void send(patch, { [field.path]: text });
  }

  // FR-UI-008: the simple mode does not show a section without a basic setting.
  if (!SCHEMA_FIELDS.some((field) => shows(field.path))) return null;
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
        <form className="settings-fields" onSubmit={(event) => event.preventDefault()}>
          {FIELDS.map((field) => (
            <SettingsField
              key={field.schema.path}
              field={field.schema}
              text={draft[field.schema.path] ?? ''}
              onChange={(value) => {
                pending.edited(field.schema.path);
                setDraft((previous) => ({ ...previous, [field.schema.path]: value }));
              }}
              onCommit={(value) => commit(field.schema, value)}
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
              type="button"
              disabled={busy}
              onClick={() => void send(resetPatch(SCHEMA_FIELDS), resetTexts(SCHEMA_FIELDS))}
            >
              <RotateCcw size={15} /> {t('settings.form.reset')}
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
                noDisk: rate(tracker.rej_no_candidate + tracker.rej_faint, tracker.processed),
                confidence: rate(tracker.rej_confidence - tracker.rej_faint, tracker.processed),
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
