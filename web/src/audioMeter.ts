import schema from './generated/settings.schema.json';

/** Level the station reports for silence (`peak_dbfs` floor). */
export const SILENCE_DBFS = -120;

export interface ThresholdBounds {
  min: number;
  max: number;
  defaultValue: number;
}

interface SchemaNode {
  $ref?: string;
  properties?: Record<string, SchemaNode>;
  minimum?: number;
  maximum?: number;
  default?: unknown;
}

/**
 * Range and default of `audio.abs_threshold_db`, read from the generated
 * settings schema so the UI never duplicates them (AGENTS.md A3).
 */
export function thresholdBounds(): ThresholdBounds {
  const root = schema as unknown as SchemaNode & { $defs: Record<string, SchemaNode> };
  const audioRef = root.properties?.audio?.$ref?.replace('#/$defs/', '') ?? '';
  const field = root.$defs[audioRef]?.properties?.abs_threshold_db;
  return {
    min: field?.minimum ?? -80,
    max: field?.maximum ?? 0,
    defaultValue: typeof field?.default === 'number' ? field.default : -30,
  };
}

/** Position of a dBFS value on a meter spanning `min`..`max`, in percent. */
export function meterPercent(dbfs: number | undefined, min: number, max: number): number {
  if (dbfs === undefined || !Number.isFinite(dbfs) || max <= min) return 0;
  return Math.max(0, Math.min(100, ((dbfs - min) / (max - min)) * 100));
}

export function formatDbfs(dbfs: number | undefined): string {
  if (dbfs === undefined || !Number.isFinite(dbfs) || dbfs <= SILENCE_DBFS + 1) return '-inf';
  return dbfs.toFixed(1).replace('-', '−');
}

/** Calibration hint comparing the held peak with the trigger threshold. */
export function thresholdHint(peakDbfs: number | undefined, thresholdDbfs: number): string {
  if (peakDbfs === undefined || peakDbfs <= SILENCE_DBFS + 1) {
    return 'No signal in the peak-hold window.';
  }
  const margin = peakDbfs - thresholdDbfs;
  const peak = `Peak ${formatDbfs(peakDbfs)} dBFS`;
  if (Math.abs(margin) < 0.05) return `${peak} is at the threshold.`;
  const amount = Math.abs(margin).toFixed(1);
  return margin > 0
    ? `${peak} is ${amount} dB above threshold.`
    : `${peak} is ${amount} dB below threshold; it would not trigger.`;
}

/** Parses a typed threshold; `null` while the text is not a value in range. */
export function parseThreshold(text: string, bounds: ThresholdBounds): number | null {
  if (text.trim() === '') return null;
  const value = Number(text.replace('−', '-'));
  if (!Number.isFinite(value) || value < bounds.min || value > bounds.max) return null;
  return value;
}
