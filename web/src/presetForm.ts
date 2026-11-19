/**
 * Form model of the preset editor (docs/13 §7.4, docs/12 §3 and §6;
 * FR-MOD-005). The editor state is the preset document itself. Each
 * control has the JSON path of one field, so each control changes the
 * saved JSON (A11). This module only converts the control text. The core
 * validates the document and calculates the timeline through WASM (A2).
 */
import { hasMessage, type MessageKey, t } from './i18n';

export type Json = null | boolean | number | string | Json[] | JsonObject;
export interface JsonObject {
  [key: string]: Json;
}

/** One problem of `validate_preset_json` (docs/12 §6). `path` is null when the JSON does not parse. */
export interface PresetProblem {
  path: string | null;
  message: string;
}

/** A time of the timeline preview in µs. `min_us` and `max_us` differ for random durations. */
export interface TimeRange {
  min_us: number;
  max_us: number;
}

/** The `timeline` of `preset_timeline_json` (docs/12 §6, refined 2026-11-17). */
export interface PresetTimeline {
  steps: {
    step: number;
    kind: string;
    label: string;
    start: TimeRange;
    duration: TimeRange | null;
  }[];
  signals: {
    step: number;
    type: string;
    value: string;
    implicit: boolean;
    at: TimeRange | null;
  }[];
  total: TimeRange;
  open_ended: boolean;
}

/**
 * How a control shows and writes its field:
 * - `text`, `number`, `integer`: one value.
 * - `texts`: one text or a comma-separated list (`discipline`).
 * - `integers`: a comma-separated list of integers.
 * - `duration`: seconds, or `min-max` for `{"random": [min, max]}`.
 * - `choice`: one of `choices`. The choice `''` writes the `empty` value.
 * - `toggle`: an optional boolean (`''`, `true` or `false`).
 * - `boolean`: a check box.
 * - `flags`: a check box for each choice (`end_when`).
 */
export type FieldKind =
  | 'text'
  | 'texts'
  | 'number'
  | 'integer'
  | 'integers'
  | 'duration'
  | 'choice'
  | 'toggle'
  | 'boolean'
  | 'flags';

export interface Field {
  key: string;
  label: MessageKey;
  kind: FieldKind;
  choices?: readonly string[];
  /** The value of an empty control: remove the key (default), write null, or keep the empty text. */
  empty?: 'remove' | 'null' | 'text';
  /** Suggested values of a `text` control. */
  suggest?: 'signal';
}

export interface Control {
  path: string;
  field: Field;
}

export const PRESET_FIELDS: readonly Field[] = [
  { key: 'name', label: 'presetEditor.field.name', kind: 'text', empty: 'text' },
  { key: 'discipline', label: 'presetEditor.field.discipline', kind: 'texts' },
  {
    key: 'scoring_totals',
    label: 'presetEditor.field.scoring_totals',
    kind: 'choice',
    choices: ['integer', 'decimal', 'discipline_default'],
  },
  { key: 'start', label: 'presetEditor.field.start', kind: 'choice', choices: ['', 'auto', 'manual'] },
  { key: 'pause_stops_timer', label: 'presetEditor.field.pause_stops_timer', kind: 'toggle' },
  { key: 'auto_end', label: 'presetEditor.field.auto_end', kind: 'toggle' },
  { key: 'notes', label: 'presetEditor.field.notes', kind: 'text' },
];

export const PHASE_FIELDS: readonly Field[] = [
  { key: 'label', label: 'presetEditor.field.label', kind: 'text', empty: 'text' },
  {
    key: 'kind',
    label: 'presetEditor.field.kind',
    kind: 'choice',
    choices: [
      'free',
      'calibration',
      'preparation',
      'sighting',
      'preparation_sighting',
      'match',
      'timed_series',
      'duel',
      'final_stage',
      'break',
    ],
  },
  {
    key: 'shot_kind',
    label: 'presetEditor.field.shot_kind',
    kind: 'choice',
    choices: ['', 'match', 'sighter', 'practice', 'calibration'],
    empty: 'null',
  },
  { key: 'accept_shots', label: 'presetEditor.field.accept_shots', kind: 'boolean' },
  {
    key: 'end_when',
    label: 'presetEditor.field.end_when',
    kind: 'flags',
    choices: ['time', 'shots', 'manual'],
  },
  { key: 'duration_s', label: 'presetEditor.field.duration_s', kind: 'number', empty: 'null' },
  { key: 'max_shots', label: 'presetEditor.field.max_shots', kind: 'integer', empty: 'null' },
  { key: 'series_size', label: 'presetEditor.field.series_size', kind: 'integer', empty: 'null' },
  {
    key: 'out_of_window_policy',
    label: 'presetEditor.field.out_of_window_policy',
    kind: 'choice',
    choices: ['', 'flag', 'zero', 'reject'],
  },
  { key: 'target_id', label: 'presetEditor.field.target_id', kind: 'text' },
];

export const WINDOW_TYPES = ['series', 'duel', 'final_series'] as const;

export const WINDOW_FIELDS: Record<(typeof WINDOW_TYPES)[number], readonly Field[]> = {
  series: [
    { key: 'count', label: 'presetEditor.field.count', kind: 'integer' },
    { key: 'shots', label: 'presetEditor.field.shots', kind: 'integer' },
    { key: 'ready_s', label: 'presetEditor.field.ready_s', kind: 'duration' },
    { key: 'attention_delay_s', label: 'presetEditor.field.attention_delay_s', kind: 'duration' },
    { key: 'open_s', label: 'presetEditor.field.open_s', kind: 'duration' },
    { key: 'between_s', label: 'presetEditor.field.between_s', kind: 'duration' },
  ],
  duel: [
    { key: 'series', label: 'presetEditor.field.series', kind: 'integer' },
    { key: 'shots_per_series', label: 'presetEditor.field.shots_per_series', kind: 'integer' },
    { key: 'hidden_s', label: 'presetEditor.field.hidden_s', kind: 'number' },
    { key: 'visible_s', label: 'presetEditor.field.visible_s', kind: 'number' },
    { key: 'ready_s', label: 'presetEditor.field.ready_s', kind: 'duration' },
    { key: 'attention_delay_s', label: 'presetEditor.field.attention_delay_s', kind: 'duration' },
    { key: 'between_series_s', label: 'presetEditor.field.between_series_s', kind: 'duration' },
  ],
  final_series: [
    { key: 'load_to_start_s', label: 'presetEditor.field.load_to_start_s', kind: 'number' },
    { key: 'between_s', label: 'presetEditor.field.between_s', kind: 'number' },
    { key: 'elimination_after_shots', label: 'presetEditor.field.elimination_after_shots', kind: 'integers' },
  ],
};

export const STAGE_FIELDS: readonly Field[] = [
  { key: 'shots', label: 'presetEditor.field.shots', kind: 'integer' },
  { key: 'time_s', label: 'presetEditor.field.time_s', kind: 'number' },
];

export const SIGNAL_FIELDS: readonly Field[] = [
  {
    key: 'at',
    label: 'presetEditor.field.at',
    kind: 'choice',
    choices: ['phase_start', 'phase_end', 'window_open', 'window_close', 'series_start'],
  },
  { key: 'offset_s', label: 'presetEditor.field.offset_s', kind: 'number' },
  { key: 'type', label: 'presetEditor.field.type', kind: 'choice', choices: ['voice', 'beep', 'light'] },
  { key: 'value', label: 'presetEditor.field.value', kind: 'text', empty: 'text', suggest: 'signal' },
];

/** Suggested signal values: the clip ids, beep patterns and light colours of docs/12 §3.3. */
export const SIGNAL_VALUES: Record<string, readonly string[]> = {
  voice: [
    'load',
    'start',
    'stop',
    'unload',
    'ready',
    'attention',
    'preparation_begins',
    'preparation_and_sighting_begins',
    'sighting_begins',
    'match_begins',
    'ten_minutes',
    'five_minutes',
    'one_minute',
    'thirty_seconds',
    'change_target',
    'end_of_hold',
  ],
  beep: ['short', 'long', 'double', 'triple'],
  light: ['green', 'red'],
};

/**
 * The catalogue key of each choice label, by field key (FR-UI-005). The
 * key `windows` holds the window types. A term that has a label in the
 * catalogue keeps that label, for example the start modes.
 */
const CHOICE_LABELS: Record<string, Record<string, MessageKey>> = {
  scoring_totals: {
    integer: 'presetEditor.totals.integer',
    decimal: 'presetEditor.totals.decimal',
    discipline_default: 'presetEditor.totals.discipline_default',
  },
  start: { auto: 'presets.start.auto', manual: 'presets.start.manual' },
  kind: {
    free: 'presetEditor.kind.free',
    calibration: 'presetEditor.kind.calibration',
    preparation: 'presetEditor.kind.preparation',
    sighting: 'presetEditor.kind.sighting',
    preparation_sighting: 'presetEditor.kind.preparation_sighting',
    match: 'presetEditor.kind.match',
    timed_series: 'presetEditor.kind.timed_series',
    duel: 'presetEditor.kind.duel',
    final_stage: 'presetEditor.kind.final_stage',
    break: 'presetEditor.kind.break',
  },
  shot_kind: {
    match: 'presetEditor.shotKind.match',
    sighter: 'presetEditor.shotKind.sighter',
    practice: 'presetEditor.shotKind.practice',
    calibration: 'presetEditor.shotKind.calibration',
  },
  end_when: {
    time: 'presetEditor.endWhen.time',
    shots: 'presetEditor.endWhen.shots',
    manual: 'presetEditor.endWhen.manual',
  },
  out_of_window_policy: {
    flag: 'presetEditor.policy.flag',
    zero: 'presetEditor.policy.zero',
    reject: 'presetEditor.policy.reject',
  },
  windows: {
    series: 'presetEditor.windowType.series',
    duel: 'presetEditor.windowType.duel',
    final_series: 'presetEditor.windowType.final_series',
  },
  at: {
    phase_start: 'presetEditor.at.phase_start',
    phase_end: 'presetEditor.at.phase_end',
    window_open: 'presetEditor.at.window_open',
    window_close: 'presetEditor.at.window_close',
    series_start: 'presetEditor.at.series_start',
  },
  type: {
    voice: 'presetEditor.signalType.voice',
    beep: 'presetEditor.signalType.beep',
    light: 'presetEditor.signalType.light',
  },
};

/** The catalogue key of the label of `choice` in the field `fieldKey`, else undefined. */
export function choiceLabel(fieldKey: string, choice: string): MessageKey | undefined {
  return CHOICE_LABELS[fieldKey]?.[choice];
}

/**
 * The catalogue key of the label of a suggested signal value, else
 * undefined. The key is `signals.<type>.<value>`, as for the cue output.
 */
export function signalValueLabel(type: string, value: string): MessageKey | undefined {
  const key = `signals.${type}.${value}`;
  return hasMessage(key) ? key : undefined;
}

type Segment = string | number;

function segments(path: string): Segment[] {
  return (path.match(/[^.[\]]+|\[\d+\]/g) ?? []).map((part) =>
    part.startsWith('[') ? Number(part.slice(1, -1)) : part,
  );
}

function isObject(value: Json | undefined): value is JsonObject {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** The value at a JSON path such as `phases[0].windows.open_s`, else undefined. */
export function getAt(doc: Json, path: string): Json | undefined {
  let node: Json | undefined = doc;
  for (const segment of segments(path)) {
    if (typeof segment === 'number') node = Array.isArray(node) ? node[segment] : undefined;
    else node = isObject(node) ? node[segment] : undefined;
  }
  return node;
}

function update(
  node: Json | undefined,
  [head, ...rest]: Segment[],
  value: Json | undefined,
): Json | undefined {
  if (head === undefined) return value;
  if (typeof head === 'number') {
    const list = Array.isArray(node) ? [...node] : [];
    const next = update(list[head], rest, value);
    if (next === undefined) list.splice(head, 1);
    else list[head] = next;
    return list;
  }
  const object: JsonObject = isObject(node) ? { ...node } : {};
  const next = update(object[head], rest, value);
  if (next === undefined) delete object[head];
  else object[head] = next;
  return object;
}

/**
 * A copy of `doc` with `value` at `path`. The value undefined removes an
 * object key or a list item.
 */
export function setAt(doc: JsonObject, path: string, value: Json | undefined): JsonObject {
  return update(doc, segments(path), value) as JsonObject;
}

/** The text of a control for a field value. */
export function fieldText(field: Field, value: Json | undefined): string {
  if (value === undefined || value === null) return '';
  if (Array.isArray(value)) return value.map(String).join(', ');
  if (isObject(value)) {
    const range = value.random;
    return Array.isArray(range) ? range.map(String).join('-') : JSON.stringify(value);
  }
  return field.kind === 'duration' || typeof value !== 'string' ? String(value) : value;
}

const NUMBER = String.raw`\d+(?:\.\d*)?|\.\d+`;
const RANGE = new RegExp(String.raw`^(${NUMBER})\s*(?:-|–|\.\.)\s*(${NUMBER})$`);

function numberOr(text: string): Json {
  const value = Number(text);
  return text !== '' && Number.isFinite(value) ? value : text;
}

/**
 * The field value of a control text. `previous` is the value before the
 * change. A text that is not a number goes to the core as it is, so the
 * core parser reports the problem (A2).
 */
export function fieldValue(field: Field, text: string, previous: Json | undefined): Json | undefined {
  const trimmed = text.trim();
  if (field.kind === 'boolean') return trimmed === 'true';
  if (trimmed === '' && field.empty !== 'text') {
    if (previous === null || previous === undefined) return previous;
    return field.empty === 'null' ? null : undefined;
  }
  switch (field.kind) {
    case 'number':
    case 'integer':
      return numberOr(trimmed);
    case 'duration': {
      const range = RANGE.exec(trimmed);
      return range ? { random: [Number(range[1]), Number(range[2])] } : numberOr(trimmed);
    }
    case 'integers': {
      const items = trimmed
        .split(/[\s,]+/)
        .filter(Boolean)
        .map(numberOr);
      return items.every((item) => typeof item === 'number') ? items : trimmed;
    }
    case 'texts': {
      const items = trimmed
        .split(',')
        .map((item) => item.trim())
        .filter(Boolean);
      return items.length > 1 || Array.isArray(previous) ? items : (items[0] ?? '');
    }
    case 'toggle':
      return trimmed === 'true';
    default:
      return field.kind === 'text' ? text : trimmed;
  }
}

/** `end_when` with `flag` added at the end or removed. */
export function toggleFlag(value: Json | undefined, flag: string): Json {
  const list = Array.isArray(value) ? value : [];
  return list.includes(flag) ? list.filter((item) => item !== flag) : [...list, flag];
}

function phaseList(doc: JsonObject): JsonObject[] {
  return Array.isArray(doc.phases) ? doc.phases.filter(isObject) : [];
}

/** The window fields of a phase, by its `windows.type`. */
export function windowFields(windows: Json | undefined): readonly Field[] {
  const type = isObject(windows) ? windows.type : null;
  return typeof type === 'string' && type in WINDOW_FIELDS
    ? WINDOW_FIELDS[type as keyof typeof WINDOW_FIELDS]
    : [];
}

/** Every value control of the form for `doc`, with the JSON path of its field. */
export function controls(doc: JsonObject): Control[] {
  const list: Control[] = PRESET_FIELDS.map((field) => ({ path: field.key, field }));
  phaseList(doc).forEach((phase, index) => {
    const base = `phases[${index}]`;
    for (const field of PHASE_FIELDS) list.push({ path: `${base}.${field.key}`, field });
    for (const field of windowFields(phase.windows))
      list.push({ path: `${base}.windows.${field.key}`, field });
    const stages = isObject(phase.windows) && Array.isArray(phase.windows.stages) ? phase.windows.stages : [];
    stages.forEach((_, stage) => {
      for (const field of STAGE_FIELDS) {
        list.push({ path: `${base}.windows.stages[${stage}].${field.key}`, field });
      }
    });
    const signals = Array.isArray(phase.signals) ? phase.signals : [];
    signals.forEach((_, signal) => {
      for (const field of SIGNAL_FIELDS)
        list.push({ path: `${base}.signals[${signal}].${field.key}`, field });
    });
  });
  return list;
}

/** The paths that can show a problem: the controls, the lists and each phase. */
export function fieldKeys(doc: JsonObject): Set<string> {
  const keys = new Set(controls(doc).map((control) => control.path));
  keys.add('phases');
  phaseList(doc).forEach((phase, index) => {
    keys.add(`phases[${index}]`);
    keys.add(`phases[${index}].windows`);
    keys.add(`phases[${index}].signals`);
    if (isObject(phase.windows) && phase.windows.type === 'final_series') {
      keys.add(`phases[${index}].windows.stages`);
    }
  });
  return keys;
}

/**
 * The field that shows a problem: the nearest path in `keys` that holds
 * the problem path. A path without an index (`stages[].shots`) goes to its
 * list. Other problems go to the editor top (`''`).
 */
export function problemField(path: string | null, keys: ReadonlySet<string>): string {
  let current = (path ?? '').replace(/\[\].*$/, '');
  while (current) {
    if (keys.has(current)) return current;
    const parent = current.replace(/(\.[^.[\]]+|\[\d+\])$/, '');
    current = parent === current ? '' : parent;
  }
  return '';
}

/** The core problem texts by the field that shows them. */
export function groupProblems(problems: readonly PresetProblem[], doc: JsonObject): Map<string, string[]> {
  const keys = fieldKeys(doc);
  const grouped = new Map<string, string[]>();
  for (const problem of problems) {
    const key = problemField(problem.path, keys);
    grouped.set(key, [...(grouped.get(key) ?? []), problem.message]);
  }
  return grouped;
}

/** A new phase: free practice that ends by hand. */
export function newPhase(index: number): JsonObject {
  return {
    kind: 'free',
    label: t('presetEditor.phaseDefault', { number: index + 1 }),
    shot_kind: 'practice',
    accept_shots: true,
    end_when: ['manual'],
    signals: [],
  };
}

export function newSignal(): JsonObject {
  return { at: 'phase_start', offset_s: 0, type: 'beep', value: 'short' };
}

export function newStage(): JsonObject {
  return { shots: 1, time_s: 50 };
}

/** The windows of a new `type` with only the required fields, or null. */
export function windowsOfType(type: string): JsonObject | null {
  switch (type) {
    case 'series':
      return { type, count: 1, shots: 5, open_s: 150 };
    case 'duel':
      return { type, series: 1, shots_per_series: 5, hidden_s: 7, visible_s: 3 };
    case 'final_series':
      return { type, stages: [{ shots: 5, time_s: 250 }] };
    default:
      return null;
  }
}

/**
 * The JSON merge patch (RFC 7386) from `original` to `edited`. The patch
 * holds the full edited document and null for each removed top-level key.
 * Lists such as `phases` replace the stored list.
 */
export function mergePatch(original: JsonObject, edited: JsonObject): JsonObject {
  const patch: JsonObject = { ...edited };
  for (const key of Object.keys(original)) if (!(key in edited)) patch[key] = null;
  return patch;
}

/** A session time as `m:ss.s`. */
export function formatTime(us: number): string {
  const tenths = Math.round(us / 100_000);
  const minutes = Math.floor(tenths / 600);
  const seconds = ((tenths % 600) / 10).toFixed(1).padStart(4, '0');
  return `${minutes}:${seconds}`;
}

/** A timeline time: one value, `min–max` for a random duration, or `—` when it is not known. */
export function formatRange(range: TimeRange | null): string {
  if (!range) return '—';
  const min = formatTime(range.min_us);
  return range.min_us === range.max_us ? min : `${min}–${formatTime(range.max_us)}`;
}
