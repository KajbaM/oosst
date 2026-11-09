import { useEffect, useMemo, useState } from 'react';
import { Crosshair, RotateCcw, Save } from 'lucide-react';
import schema from './generated/settings.schema.json';
import { requestJson } from './api';
import { EquipmentNote } from './EquipmentProfiles';

/** Settings document subset this panel edits (`/api/v1/settings/app`). */
type Group = Record<string, number | boolean | string>;
interface AppSettings {
  gate: Group;
  tracking: Group;
  trace: Group;
}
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
  group: keyof AppSettings;
  key: string;
  label: string;
  help: string;
  step?: number;
}

/**
 * Detection tolerances (docs/08 §3, §6). Ranges and defaults come from the
 * generated settings schema, never from this file (AGENTS.md A3).
 */
const FIELDS: Field[] = [
  {
    group: 'gate',
    key: 'min_confidence',
    label: 'Minimum confidence',
    help: 'Detections below this are rejected. Lower it if a clear disk is reported as "low confidence".',
    step: 0.05,
  },
  {
    group: 'gate',
    key: 'radius_pct',
    label: 'Radius tolerance (%)',
    help: 'Allowed deviation from the radius recorded at scale lock. Raise it for blur or uneven light.',
    step: 1,
  },
  {
    group: 'gate',
    key: 'jump_px',
    label: 'Jump tolerance (px)',
    help: 'Minimum allowed distance from the predicted position; the speed limit below can allow more.',
    step: 1,
  },
  {
    group: 'gate',
    key: 'v_max_mm_s',
    label: 'Max aim speed (mm/s)',
    help: 'Fastest plausible aim movement at the target; faster jumps are rejected as outliers.',
    step: 100,
  },
  {
    group: 'gate',
    key: 'spike_filter',
    label: 'Spike filter',
    help: 'Drops one-frame jumps that return on the next frame (adds one frame of delay).',
  },
  {
    group: 'tracking',
    key: 'roi_factor',
    label: 'Search window (× radius)',
    help: 'Size of the tracking window around the predicted position. Raise it if fast movement loses the disk.',
    step: 0.1,
  },
  {
    group: 'tracking',
    key: 'acquire_after_ms',
    label: 'Full-frame search after (ms)',
    help: 'Time without a valid detection before the whole frame is searched again.',
    step: 10,
  },
  {
    group: 'tracking',
    key: 'acq_frames',
    label: 'Frames to lock on',
    help: 'Consecutive valid frames needed before an aiming episode starts.',
    step: 1,
  },
];

interface SchemaNode {
  $ref?: string;
  properties?: Record<string, SchemaNode>;
  minimum?: number;
  maximum?: number;
  default?: unknown;
  anyOf?: SchemaNode[];
}
const root = schema as unknown as SchemaNode & { $defs: Record<string, SchemaNode> };

function resolve(node: SchemaNode | undefined): SchemaNode | undefined {
  if (!node?.$ref) return node;
  return resolve(root.$defs[node.$ref.replace('#/$defs/', '')]);
}

function fieldSchema(group: string, key: string): SchemaNode | undefined {
  return resolve(root.properties?.[group])?.properties?.[key];
}

/** Bounds of an `auto`-or-integer setting (`AutoOr`). */
function autoBounds(node: SchemaNode | undefined): { min?: number; max?: number } {
  const numeric = node?.anyOf?.find((option) => option.minimum !== undefined);
  return { min: numeric?.minimum, max: numeric?.maximum };
}

function rate(part: number, whole: number): string {
  return whole > 0 ? `${((100 * part) / whole).toFixed(1)} %` : '--';
}

export default function TrackingSettings() {
  const [saved, setSaved] = useState<AppSettings | null>(null);
  const [draft, setDraft] = useState<AppSettings | null>(null);
  const [deviceId, setDeviceId] = useState<string | null>(null);
  const [performance, setPerformance] = useState<Performance | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const gapBounds = useMemo(() => autoBounds(fieldSchema('trace', 'gap_break_ms')), []);

  useEffect(() => {
    let active = true;
    void Promise.all([
      requestJson<{ settings: AppSettings; load_error: string | null }>('/api/v1/settings/app'),
      requestJson<{ selected_device_id: string | null }>('/api/v1/settings'),
    ])
      .then(([app, camera]) => {
        if (!active) return;
        setSaved(app.settings);
        setDraft(app.settings);
        setDeviceId(camera.selected_device_id);
        if (app.load_error) setError(`Saved settings could not be read: ${app.load_error}`);
      })
      .catch((reason: unknown) => {
        if (active) setError(reason instanceof Error ? reason.message : 'Tracking settings unavailable');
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

  const changed = useMemo(() => {
    if (!saved || !draft) return {};
    const patch: Partial<Record<keyof AppSettings, Group>> = {};
    for (const group of ['gate', 'tracking', 'trace'] as const) {
      for (const [key, value] of Object.entries(draft[group])) {
        if (saved[group][key] !== value) patch[group] = { ...patch[group], [key]: value };
      }
    }
    return patch;
  }, [saved, draft]);

  async function send(patch: unknown) {
    setBusy(true);
    setError('');
    try {
      const result = await requestJson<{ settings: AppSettings }>('/api/v1/settings/app', {
        method: 'PATCH',
        body: JSON.stringify(patch),
      });
      setSaved(result.settings);
      setDraft(result.settings);
    } catch (reason) {
      const text = reason instanceof Error ? reason.message : 'Could not save tracking settings';
      try {
        setError((JSON.parse(text) as { errors: string[] }).errors.join('; '));
      } catch {
        setError(text);
      }
    } finally {
      setBusy(false);
    }
  }

  const resetPatch = {
    gate: Object.fromEntries(FIELDS.filter((f) => f.group === 'gate').map((f) => [f.key, null])),
    tracking: Object.fromEntries(FIELDS.filter((f) => f.group === 'tracking').map((f) => [f.key, null])),
    trace: { gap_break_ms: null },
  };
  const set = (group: keyof AppSettings, key: string, value: number | boolean | string) =>
    setDraft((current) => (current ? { ...current, [group]: { ...current[group], [key]: value } } : current));

  const gap = draft?.trace.gap_break_ms;
  const tracker = performance?.tracker;
  return (
    <section className="settings-band" aria-label="Tracking and detection">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Crosshair size={17} />
        </span>
        <div>
          <span className="eyebrow">TOLERANCES</span>
          <h2>Tracking and detection</h2>
          <EquipmentNote />
        </div>
      </div>
      {draft && (
        <form
          className="tracking-settings-grid"
          onSubmit={(event) => {
            event.preventDefault();
            void send(changed);
          }}
        >
          {FIELDS.map((field) => {
            const node = fieldSchema(field.group, field.key);
            const value = draft[field.group][field.key];
            const id = `tracking-${field.group}-${field.key}`;
            return (
              <label key={id} htmlFor={id} title={field.help}>
                <span>{field.label}</span>
                {typeof value === 'boolean' ? (
                  <input
                    id={id}
                    type="checkbox"
                    checked={value}
                    onChange={(event) => set(field.group, field.key, event.target.checked)}
                  />
                ) : (
                  <input
                    id={id}
                    type="number"
                    min={node?.minimum}
                    max={node?.maximum}
                    step={field.step}
                    value={String(value)}
                    onChange={(event) => set(field.group, field.key, Number(event.target.value))}
                  />
                )}
                <small>
                  {field.help} Default {String(node?.default)}
                  {node?.minimum !== undefined && `, range ${node.minimum}–${node.maximum}`}.
                </small>
              </label>
            );
          })}
          <label
            htmlFor="tracking-trace-gap_break_ms"
            title="Longest detection dropout drawn as a continuous line"
          >
            <span>Bridge gaps up to (ms)</span>
            <span className="tracking-auto">
              <input
                id="tracking-trace-gap-auto"
                type="checkbox"
                aria-label="Automatic gap bridging"
                checked={gap === 'auto'}
                onChange={(event) =>
                  set('trace', 'gap_break_ms', event.target.checked ? 'auto' : (gapBounds.min ?? 0) * 10)
                }
              />
              auto
              <input
                id="tracking-trace-gap_break_ms"
                type="number"
                min={gapBounds.min}
                max={gapBounds.max}
                step={10}
                disabled={gap === 'auto'}
                value={gap === 'auto' ? '' : String(gap)}
                onChange={(event) => set('trace', 'gap_break_ms', Number(event.target.value))}
              />
            </span>
            <small>
              Detection dropouts up to this long are drawn as a continuous line; longer ones break the trace.
              Auto = max(40 ms, 3.5 frame periods). Range {gapBounds.min}–{gapBounds.max} ms.
            </small>
          </label>
          <div className="tracking-actions">
            <button
              className="button button-secondary"
              type="submit"
              disabled={busy || Object.keys(changed).length === 0}
            >
              <Save size={15} /> Apply tolerances
            </button>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={() => void send(resetPatch)}
            >
              <RotateCcw size={15} /> Reset to defaults
            </button>
          </div>
        </form>
      )}
      {performance && (
        <div className="tracking-diagnostics" role="status" aria-label="Tracking diagnostics">
          <span>
            Processing {performance.processing_fps.toFixed(1)} / {performance.capture_fps.toFixed(1)} fps ·{' '}
            {(performance.processing_mean_us / 1000).toFixed(1)} ms/frame · dropped{' '}
            {rate(performance.pipeline_drops, performance.captured)}
          </span>
          {tracker && (
            <span>
              Valid {rate(tracker.valid, tracker.processed)} · no disk{' '}
              {rate(tracker.rej_no_candidate, tracker.processed)} · confidence{' '}
              {rate(tracker.rej_confidence, tracker.processed)} · radius{' '}
              {rate(tracker.rej_radius, tracker.processed)} · jump {rate(tracker.rej_jump, tracker.processed)}{' '}
              · spikes {tracker.spikes} · trace segments {tracker.segments}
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
