import { validate_setting_json } from '../pkg/oosst_wasm';
import type { PendingEdits } from './pendingEdits';
import { defaultAt, enumAt, resolveSchema, settingAt, type SchemaNode } from './settingsSchema';

/**
 * The fields of the generic settings forms (FR-SET-001, docs/13 §7.4).
 * The kind, the range, the options and the default of a field come from
 * the generated settings schema (A3). The core validator in WASM checks
 * each value (A2), and the station checks each patch again.
 */
export type SettingKind = 'boolean' | 'integer' | 'number' | 'enum' | 'auto' | 'text' | 'list' | 'numbers';

export interface SettingField {
  /** Dotted settings key, for example `kf.q`. */
  path: string;
  kind: SettingKind;
  min?: number;
  max?: number;
  /** The values of an `enum` field, as text. */
  options: string[];
  /** `null` is a permitted value: an empty input or the empty option gives it. */
  nullable: boolean;
  /** The values of an `enum` field are numbers. */
  numeric: boolean;
  default: unknown;
  /** The property names of a `numbers` field: an object leaf of numbers (`x-leaf`). */
  parts: string[];
  /** The unit of the schema (`x-oosst-unit`): `pct_width` is % of the image width. */
  unit?: 'pct_width';
}

function typeOf(node: SchemaNode | undefined): string[] {
  const type = node?.type;
  return type === undefined ? [] : Array.isArray(type) ? type : [type];
}

export function settingField(path: string): SettingField {
  const node = settingAt(path);
  const options = enumAt<string | number>(path).map(String);
  const variants = (node?.anyOf ?? []).map((option) => resolveSchema(option));
  const nullable =
    typeOf(node).includes('null') || variants.some((option) => typeOf(option).includes('null'));
  const numericVariant = variants.find((option) => typeof option?.minimum === 'number');
  const auto = variants.some((option) => (option as { const?: unknown } | undefined)?.const === 'auto');
  const types = typeOf(node);
  const properties = Object.entries(node?.properties ?? {});
  const numbers =
    types.includes('object') &&
    properties.length > 0 &&
    properties.every(([, property]) => typeOf(resolveSchema(property)).includes('number'));
  const kind: SettingKind = numbers
    ? 'numbers'
    : auto
      ? 'auto'
      : options.length > 0
        ? 'enum'
        : types.includes('boolean')
          ? 'boolean'
          : types.includes('array')
            ? 'list'
            : types.includes('integer')
              ? 'integer'
              : types.includes('number')
                ? 'number'
                : 'text';
  const bounds = auto ? numericVariant : node;
  return {
    path,
    kind,
    min: bounds?.minimum,
    max: bounds?.maximum,
    options,
    nullable,
    numeric: enumAt<unknown>(path).some((value) => typeof value === 'number'),
    default: defaultAt<unknown>(path),
    parts: numbers ? properties.map(([name]) => name) : [],
    ...(node?.['x-oosst-unit'] === 'pct_width' ? { unit: 'pct_width' as const } : {}),
  };
}

/** The input text of a value. A list is the items with a comma between them. */
export function fieldText(field: SettingField, value: unknown): string {
  if (value === null || value === undefined) return '';
  if (field.kind === 'list' && Array.isArray(value)) return value.join(', ');
  if (field.kind === 'numbers') return JSON.stringify(value);
  return String(value);
}

/** The JSON value of an input text, before validation. */
export function fieldValue(field: SettingField, text: string): unknown {
  const trimmed = text.trim();
  switch (field.kind) {
    case 'boolean':
      return text === 'true';
    case 'list':
      return trimmed === ''
        ? []
        : trimmed
            .split(',')
            .map((item) => item.trim())
            .filter(Boolean);
    case 'enum':
      if (trimmed === '' && field.nullable) return null;
      return field.numeric ? Number(trimmed) : trimmed;
    case 'auto':
      if (trimmed === 'auto') return 'auto';
      return trimmed === '' ? null : Number(trimmed);
    case 'integer':
    case 'number':
      return trimmed === '' ? null : Number(trimmed);
    case 'text':
      return trimmed === '' && field.nullable ? null : trimmed;
    case 'numbers':
      // The draft is the JSON text of the object; the validator reports a bad part.
      try {
        return JSON.parse(text) as unknown;
      } catch {
        return text;
      }
  }
}

export type FieldResult = { value: unknown } | { errors: string[] };

/** Parses and validates an input text with the core settings validator. */
export function parseSetting(field: SettingField, text: string): FieldResult {
  const parsed = fieldValue(field, text);
  // A number input that is not a number goes to the validator as text, so the core reports it.
  const value = typeof parsed === 'number' && !Number.isFinite(parsed) ? text : parsed;
  const errors = JSON.parse(validate_setting_json(field.path, JSON.stringify(value) ?? 'null')) as string[];
  return errors.length > 0 ? { errors } : { value };
}

/** The value of a dotted key in a settings document. */
export function valueAt(settings: unknown, path: string): unknown {
  return path
    .split('.')
    .reduce<unknown>(
      (node, part) =>
        node !== null && typeof node === 'object' ? (node as Record<string, unknown>)[part] : undefined,
      settings,
    );
}

/** Adds `value` at the dotted key `path` of a merge patch. */
export function addToPatch(patch: Record<string, unknown>, path: string, value: unknown): void {
  const parts = path.split('.');
  let node = patch;
  for (const part of parts.slice(0, -1)) {
    const child = node[part];
    node[part] = child !== null && typeof child === 'object' ? child : {};
    node = node[part] as Record<string, unknown>;
  }
  node[parts[parts.length - 1]] = value;
}

/**
 * The merge patch of the valid draft texts that differ from the station
 * values. `null` when a draft text is not valid.
 */
export function formPatch(
  fields: readonly SettingField[],
  settings: unknown,
  draft: Readonly<Record<string, string>>,
): Record<string, unknown> | null {
  const patch: Record<string, unknown> = {};
  for (const field of fields) {
    const text = draft[field.path];
    if (text === undefined) continue;
    const parsed = parseSetting(field, text);
    if ('errors' in parsed) return null;
    if (JSON.stringify(parsed.value) !== JSON.stringify(valueAt(settings, field.path) ?? null)) {
      addToPatch(patch, field.path, parsed.value);
    }
  }
  return patch;
}

/**
 * The merge patch of one committed text, or `null` when there is nothing to
 * send: the text is not valid, or it is the value that the station has or
 * gets from a patch that waits for its answer.
 */
export function changedPatch(
  pending: PendingEdits,
  field: SettingField,
  settings: unknown,
  text: string,
): Record<string, unknown> | null {
  const patch = formPatch([field], settings, { [field.path]: text });
  if (!patch) return null;
  const differs = Object.keys(patch).length > 0;
  if (!pending.mustSend(field.path, text, differs)) return null;
  // The stored value replaces a value that waits for its answer.
  if (!differs) addToPatch(patch, field.path, valueAt(settings, field.path) ?? null);
  return patch;
}

/** The texts of a reset patch: each field gets its schema default. */
export function resetTexts(fields: readonly SettingField[]): Record<string, null> {
  return Object.fromEntries(fields.map((field) => [field.path, null]));
}

/** The merge patch that sets each field to its schema default. */
export function resetPatch(fields: readonly SettingField[]): Record<string, unknown> {
  const patch: Record<string, unknown> = {};
  for (const field of fields) addToPatch(patch, field.path, null);
  return patch;
}

/** The input texts of the fields from the station values. */
export function formDraft(fields: readonly SettingField[], settings: unknown): Record<string, string> {
  return Object.fromEntries(
    fields.map((field) => [field.path, fieldText(field, valueAt(settings, field.path))]),
  );
}

/**
 * The input texts after a new read of the settings: a text that shows the
 * station value of `before` shows the one of `after`. The other texts are
 * edits of the user, and they stay.
 */
export function followDraft(
  draft: Readonly<Record<string, string>>,
  before: Readonly<Record<string, string>>,
  after: Readonly<Record<string, string>>,
): Record<string, string> {
  return Object.fromEntries(
    Object.entries(after).map(([path, text]) => [
      path,
      path in draft && draft[path] !== before[path] ? draft[path] : text,
    ]),
  );
}

/**
 * The groups of the generic forms in Settings. Each group is one form with
 * its own Apply and Reset (docs/13 §7.4).
 */
export const SETTINGS_FORM_GROUPS = [
  {
    id: 'search',
    paths: ['detector.noise_filter'],
  },
  {
    id: 'd1',
    paths: [
      'd1.adaptive_c',
      'd1.k_open',
      'd1.k_close',
      'd1.min_circularity',
      'd1.max_eccentricity',
      'd1.r_min_pct',
      'd1.r_max_pct',
    ],
  },
  {
    id: 'tracking',
    paths: [
      'kf.q',
      'tracking.acquire_downscale',
      'trace.interp_max_ms',
      'camera.y16_bits',
      'camera.reapply_on_open',
      'camera.buffer_count',
    ],
  },
  {
    id: 'holes',
    paths: [
      'calibration.hole_detection.enabled',
      'calibration.hole_detection.k',
      'calibration.hole_detection.lambda',
    ],
  },
  {
    id: 'lens',
    paths: ['lens.focal_mm', 'lens.pixel_pitch_mm'],
  },
  {
    id: 'audioInput',
    paths: ['audio.channel_mode'],
  },
  {
    id: 'sensors',
    paths: ['sensors.enabled', 'sensors.live_max_hz', 'sensors.arrival_latency_ms'],
  },
  {
    id: 'recording',
    paths: [
      'trace.post_shot_ms',
      'trace.trace_gap_ms',
      'trace.trace_min_duration_ms',
      'trace.store_nonshot',
      'trace.rapid_fire_shot_s',
      'trace.recoil_correction',
    ],
  },
  {
    id: 'sessions',
    paths: [
      'session.default_preset',
      'session.start_with_sighters',
      'session.preview_mode',
      'session.pause_stops_timer',
      'session.out_of_window_policy',
      'session.discard_undo_s',
      'calibration.default_scope',
      'calibration.mpi_shots',
    ],
  },
  {
    id: 'metrics',
    paths: [
      'metrics.control_time_ms',
      'metrics.followthrough_ms',
      'metrics.aiming_zone',
      'metrics.da_mode',
      'metrics.ten_a_center',
      'metrics.s2_window_ms',
      'metrics.speed_smoothing_ms',
      'metrics.release_quality_weights',
    ],
  },
  {
    id: 'analysis',
    paths: [
      'analysis.min_n_correlation',
      'analysis.moving_average_window',
      'analysis.aiming_time_bucket_s',
      'analysis.probability.samples',
      'analysis.probability.sigma_ammo_mm',
    ],
  },
  {
    id: 'station',
    paths: [
      'station.lane_name',
      'station.lane_number',
      'station.log_level',
      'station.port',
      'station.open_browser',
      'network.pairing_ttl_s',
      'network.aim_replay_buffer_s',
      'network.owner_claim_minutes',
      'network.client_queue_max_mb',
      'preview.jpeg_quality',
      'coach.quick_tags',
    ],
  },
  {
    id: 'storage',
    paths: [
      'storage.compress',
      'storage.chunk_target_ms',
      'storage.stream_flush_ms',
      'storage.min_free_mb',
      'storage.backups_keep',
      'station.data_dir',
      'station.portable',
    ],
  },
  {
    id: 'footer',
    paths: [
      'ui.footer.fps_warn_pct',
      'ui.footer.tracking_warn_pct',
      'ui.footer.latency_warn_ms',
      'ui.footer.cpu_warn_pct',
      'ui.footer.calibration_age_warn_days',
      'ui.footer.flicker_warn_pct',
    ],
  },
] as const;

export type SettingsFormGroup = (typeof SETTINGS_FORM_GROUPS)[number];
