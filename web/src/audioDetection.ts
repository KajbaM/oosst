import { enumValues, numericSetting, resolveSchema, settingSchema } from './settingsSchema';
import { formatDbfs, meterPercent } from './audioMeter';
import { hasMessage, t } from './i18n';

/**
 * Shot-detection settings and candidate markers (docs/09 §5, §9,
 * appendix A). Ranges, defaults, fire modes, gates and presets come from
 * the generated settings schema (AGENTS.md A3).
 */

export type GateName = 'G1' | 'G2' | 'G3' | 'G4' | 'G5' | 'G6' | 'G7';
export type GateSet = Record<GateName, boolean>;

/** The part of `/api/v1/settings/app` that the panel edits. */
export interface DetectionSettingsDoc {
  audio: Record<string, unknown>;
  shot: {
    gates: Record<string, GateSet>;
    delay_us: Record<string, number>;
    [key: string]: unknown;
  };
  av_offset_us: number;
}

export interface NumericField {
  group: 'audio' | 'shot';
  key: string;
  label: string;
  unit: string;
  step: number;
  min: number;
  max: number;
  defaultValue: number;
}

const FIELDS: Omit<NumericField, 'min' | 'max' | 'defaultValue'>[] = [
  { group: 'audio', key: 'hp_hz', label: t('audioDetection.highPass'), unit: t('unit.hz'), step: 50 },
  { group: 'audio', key: 'snr_margin_db', label: t('audioDetection.snrMargin'), unit: t('unit.db'), step: 1 },
  { group: 'audio', key: 'onset_fraction', label: t('audioDetection.onsetFraction'), unit: '', step: 0.05 },
  { group: 'audio', key: 'max_rise_ms', label: t('audioDetection.maxRiseG2'), unit: t('unit.ms'), step: 0.1 },
  {
    group: 'audio',
    key: 'rel_margin_db',
    label: t('audioDetection.relativeMarginG5'),
    unit: t('unit.db'),
    step: 1,
  },
  {
    group: 'audio',
    key: 'fingerprint_min',
    label: t('audioDetection.fingerprintMinG6'),
    unit: '',
    step: 0.05,
  },
  {
    group: 'shot',
    key: 'min_tracking_before_ms',
    label: t('audioDetection.trackingBeforeShotG4'),
    unit: t('unit.ms'),
    step: 50,
  },
  {
    group: 'shot',
    key: 'confirm_window_ms',
    label: t('audioDetection.confirmWindowG7'),
    unit: t('unit.ms'),
    step: 5,
  },
  {
    group: 'shot',
    key: 'confirm_speed_mm_s',
    label: t('audioDetection.confirmSpeedG7'),
    unit: t('unit.mmPerS'),
    step: 10,
  },
];

/** Numeric detection settings with their schema bounds. */
export function detectionFields(): NumericField[] {
  return FIELDS.map((field) => {
    const bounds = numericSetting(field.group, field.key);
    return { ...field, min: bounds.min, max: bounds.max, defaultValue: bounds.default };
  });
}

/** Fire modes, in schema order (`shot.gates.<mode>`). */
export function fireModes(): string[] {
  return Object.keys(resolveSchema(settingSchema('shot', 'gates'))?.properties ?? {});
}

/** Gate names, in schema order. */
export function gateNames(): GateName[] {
  const modes = resolveSchema(settingSchema('shot', 'gates'))?.properties ?? {};
  const first = Object.values(modes)[0];
  return Object.keys(resolveSchema(first)?.properties ?? {}) as GateName[];
}

/** Bounds of `shot.delay_us.<mode>`. */
export function delayBounds(mode: string): { min: number; max: number } {
  const node = resolveSchema(settingSchema('shot', 'delay_us'))?.properties?.[mode];
  return { min: node?.minimum ?? 0, max: node?.maximum ?? 0 };
}

export function audioPresets(): string[] {
  return enumValues('audio', 'preset');
}

export function snippetPolicies(): string[] {
  return enumValues('audio', 'save_snippets');
}

/** Gates a preset forces on (docs/09 §5.1a). The station enforces this too. */
export function forcedGates(preset: string): GateName[] {
  if (preset === 'ultra_sensitive') return ['G4', 'G6'];
  if (preset === 'live_cartridge') return ['G7'];
  return [];
}

/** Parses a typed number; `null` when it is not a value inside the field range. */
export function parseField(text: string, field: Pick<NumericField, 'min' | 'max'>): number | null {
  if (text.trim() === '') return null;
  const value = Number(text.replace('−', '-'));
  if (!Number.isFinite(value) || value < field.min || value > field.max) return null;
  return value;
}

/**
 * Merge patch for one changed detection value. Editing an audio or gate
 * value switches the preset to `custom` (docs/09 §5.1a).
 */
export function fieldPatch(group: 'audio' | 'shot', key: string, value: unknown): Record<string, unknown> {
  if (group === 'audio') return { audio: { [key]: value, preset: 'custom' } };
  return { shot: { [key]: value }, audio: { preset: 'custom' } };
}

export function gatePatch(mode: string, gate: GateName, on: boolean): Record<string, unknown> {
  return { shot: { gates: { [mode]: { [gate]: on } } }, audio: { preset: 'custom' } };
}

export function delayPatch(mode: string, delayUs: number): Record<string, unknown> {
  return { shot: { delay_us: { [mode]: delayUs } } };
}

/** One decision from `/api/v1/audio` `recent_events`. */
export interface SoundEvent {
  id?: number;
  accepted: boolean;
  reason: string;
  reason_code?: string | null;
  level_dbfs?: number;
  similarity?: number | null;
  snr_db?: number;
  gates?: Record<string, string>;
  /** Onset on the station audio clock, µs (docs/17 §4). */
  onset_us?: number;
}

/**
 * Short label of a normative reason code (docs/09 §5.3), from the message
 * catalogue. An unknown code shows as it is.
 */
export function reasonLabel(code: string | null | undefined): string {
  if (!code) return t('sound.reason.accepted');
  const key = `sound.reason.${code}`;
  return hasMessage(key) ? t(key) : code;
}

export interface CandidateDot {
  key: string;
  left: number;
  accepted: boolean;
  title: string;
}

/** Candidate markers on the level meter, oldest first (docs/09 §9). */
export function candidateDots(events: SoundEvent[] | undefined, min: number, max: number): CandidateDot[] {
  return (events ?? [])
    .filter((event) => typeof event.level_dbfs === 'number')
    .slice()
    .reverse()
    .map((event, index) => ({
      key: `${event.id ?? 'event'}-${index}`,
      left: meterPercent(event.level_dbfs, min, max),
      accepted: event.accepted,
      title: candidateTitle(event),
    }));
}

/** The tooltip of a candidate: decision, reason, level, SNR and similarity. */
export function candidateTitle(event: SoundEvent): string {
  const parts = [
    event.accepted
      ? t('audioDetection.accepted')
      : t('audioDetection.rejected', { reason: reasonLabel(event.reason_code) }),
    t('unit.dbfsValue', { value: formatDbfs(event.level_dbfs) }),
  ];
  if (typeof event.snr_db === 'number')
    parts.push(t('audioDetection.snrDb', { snr_db: event.snr_db.toFixed(1) }));
  if (typeof event.similarity === 'number')
    parts.push(t('audioDetection.similarity', { similarity: event.similarity.toFixed(2) }));
  if (!event.accepted) parts.push(event.reason);
  return parts.join(' · ');
}
