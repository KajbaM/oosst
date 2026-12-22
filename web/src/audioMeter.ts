import { t } from './i18n';
import { boundsAt, defaultAt } from './settingsSchema';

/** Level the station reports for silence (`peak_dbfs` floor). */
export const SILENCE_DBFS = -120;

/** The page reads the level 20 times each second (docs/09 §9, FR-SHOT-013). */
export const LEVEL_PERIOD_MS = 50;
/** The page reads the status of a stopped input more slowly. */
export const IDLE_PERIOD_MS = 250;

/**
 * Time to the next read, in ms. The period counts from the start of the last
 * read, so the time of the read does not make the meter slower.
 */
export function nextReadDelay(startedMs: number, nowMs: number, running: boolean): number {
  const period = running ? LEVEL_PERIOD_MS : IDLE_PERIOD_MS;
  return Math.max(0, Math.min(period, startedMs + period - nowMs));
}

export interface ThresholdBounds {
  min: number;
  max: number;
  defaultValue: number;
}

/**
 * Range and default of `audio.abs_threshold_db`, read from the generated
 * settings schema so the UI never duplicates them (AGENTS.md A3).
 */
export function thresholdBounds(): ThresholdBounds {
  return { ...boundsAt('audio.abs_threshold_db'), defaultValue: defaultAt<number>('audio.abs_threshold_db') };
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
    return t('audio.meter.noSignalPeakHold');
  }
  const margin = peakDbfs - thresholdDbfs;
  const peak = t('audio.meter.peakDbfs', { formatDbfs: formatDbfs(peakDbfs) });
  if (Math.abs(margin) < 0.05) return t('audio.meter.threshold', { peak });
  const amount = Math.abs(margin).toFixed(1);
  return margin > 0
    ? t('audio.meter.dbAboveThreshold', { peak, amount })
    : t('audio.meter.dbBelowThresholdWould', { peak, amount });
}

/** Parses a typed threshold; `null` while the text is not a value in range. */
export function parseThreshold(text: string, bounds: ThresholdBounds): number | null {
  if (text.trim() === '') return null;
  const value = Number(text.replace('−', '-'));
  if (!Number.isFinite(value) || value < bounds.min || value > bounds.max) return null;
  return value;
}
