import { detectionFields, fieldPatch, type NumericField } from './audioDetection';

/**
 * The what-if replay of the recent sound events (FR-SHOT-012, docs/09
 * §5.3, docs/17 §4.1). `POST /api/v1/audio/what-if` with a settings patch
 * gives the old and the new decision of each audio event of the session.
 * The station does not change the settings. Apply sends the same patch to
 * `PATCH /api/v1/settings/app`, so the later decisions use the tested
 * values.
 */

export const WHAT_IF_PATH = '/api/v1/audio/what-if';

/**
 * The gate values that the replay can test. The other detection values
 * change the candidate detection (`hp_hz`, `snr_margin_db`,
 * `onset_fraction`) or the recorded camera context (G4, G7): the replay
 * cannot test them.
 */
const WHAT_IF_KEYS: readonly string[] = ['max_rise_ms', 'rel_margin_db', 'fingerprint_min'];

/** The settings fields of the what-if, with the schema bounds. */
export function whatIfFields(): NumericField[] {
  return detectionFields().filter((field) => field.group === 'audio' && WHAT_IF_KEYS.includes(field.key));
}

export interface WhatIfDecision {
  decision: 'accepted' | 'rejected';
  reason: string | null;
}

export interface WhatIfRow {
  id: number;
  t_us: number;
  level_dbfs: number | null;
  promoted: boolean;
  /** The recorded decision. */
  old: WhatIfDecision;
  /** The decision with the tested values. Null when the replay cannot evaluate the event again. */
  new: (WhatIfDecision & { detail: string }) | null;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function parseDecision(value: unknown): WhatIfDecision | null {
  if (!isRecord(value) || (value.decision !== 'accepted' && value.decision !== 'rejected')) return null;
  return { decision: value.decision, reason: typeof value.reason === 'string' ? value.reason : null };
}

/** The rows of a what-if result, newest first. A row that is not valid is ignored. */
export function parseWhatIf(body: unknown): WhatIfRow[] {
  const events = isRecord(body) && Array.isArray(body.events) ? body.events : [];
  const rows: WhatIfRow[] = [];
  for (const event of events) {
    if (!isRecord(event) || typeof event.id !== 'number' || typeof event.t_us !== 'number') continue;
    const old = parseDecision(event.old);
    if (!old) continue;
    const decision = parseDecision(event.new);
    const detail = isRecord(event.new) && typeof event.new.detail === 'string' ? event.new.detail : '';
    rows.push({
      id: event.id,
      t_us: event.t_us,
      level_dbfs: typeof event.level_dbfs === 'number' ? event.level_dbfs : null,
      promoted: event.promoted === true,
      old,
      new: decision ? { ...decision, detail } : null,
    });
  }
  return rows.sort((a, b) => b.t_us - a.t_us || b.id - a.id);
}

/** True when the new decision or reason is not the old one. */
export function decisionChanged(row: WhatIfRow): boolean {
  return row.new !== null && (row.new.decision !== row.old.decision || row.new.reason !== row.old.reason);
}

/**
 * The settings patch of the tested values: only the values that are not
 * the current values. A changed value switches the preset to `custom`, as
 * in the detection settings (docs/09 §5.1a). The what-if and Apply use the
 * same patch, so a preset that forces a gate on has the same effect in both.
 */
export function whatIfPatch(
  values: Readonly<Record<string, number>>,
  current: Readonly<Record<string, unknown>>,
): Record<string, unknown> {
  const audio: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(values)) {
    if (current[key] !== value)
      Object.assign(audio, (fieldPatch('audio', key, value) as { audio: object }).audio);
  }
  return Object.keys(audio).length > 0 ? { audio } : {};
}
