import { enumValues, numericSetting, resolveSchema, settingSchema } from './settingsSchema';
import { formatDbfs, meterPercent } from './audioMeter';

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
  { group: 'audio', key: 'hp_hz', label: 'High-pass', unit: 'Hz', step: 50 },
  { group: 'audio', key: 'snr_margin_db', label: 'SNR margin', unit: 'dB', step: 1 },
  { group: 'audio', key: 'onset_fraction', label: 'Onset fraction', unit: '', step: 0.05 },
  { group: 'audio', key: 'max_rise_ms', label: 'Max rise (G2)', unit: 'ms', step: 0.1 },
  { group: 'audio', key: 'rel_margin_db', label: 'Relative margin (G5)', unit: 'dB', step: 1 },
  { group: 'audio', key: 'fingerprint_min', label: 'Fingerprint min (G6)', unit: '', step: 0.05 },
  { group: 'shot', key: 'min_tracking_before_ms', label: 'Tracking before shot (G4)', unit: 'ms', step: 50 },
  { group: 'shot', key: 'confirm_window_ms', label: 'Confirm window (G7)', unit: 'ms', step: 5 },
  { group: 'shot', key: 'confirm_speed_mm_s', label: 'Confirm speed (G7)', unit: 'mm/s', step: 10 },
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
}

const REASON_LABELS: Record<string, string> = {
  no_session: 'No session',
  paused: 'Paused',
  preview: 'Preview mode',
  phase_closed: 'Phase closed',
  level: 'Level',
  rise: 'Not impulsive',
  refractory: 'Refractory',
  not_aiming: 'Not aiming',
  relative_level: 'Too quiet (neighbour)',
  fingerprint: 'Not my shot',
  no_recoil: 'No recoil',
  out_of_window: 'Out of window',
  device_lost: 'Device lost',
  manual_reject: 'Rejected by user',
};

/** Short label of a normative reason code (docs/09 §5.3). */
export function reasonLabel(code: string | null | undefined): string {
  if (!code) return 'Accepted';
  return REASON_LABELS[code] ?? code;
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
    .map((event, index) => {
      const parts = [
        event.accepted ? 'ACCEPTED' : `REJECTED: ${reasonLabel(event.reason_code)}`,
        `${formatDbfs(event.level_dbfs)} dBFS`,
      ];
      if (typeof event.snr_db === 'number') parts.push(`SNR ${event.snr_db.toFixed(1)} dB`);
      if (typeof event.similarity === 'number') parts.push(`similarity ${event.similarity.toFixed(2)}`);
      if (!event.accepted) parts.push(event.reason);
      return {
        key: `${event.id ?? 'event'}-${index}`,
        left: meterPercent(event.level_dbfs, min, max),
        accepted: event.accepted,
        title: parts.join(' · '),
      };
    });
}
