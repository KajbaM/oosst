import { defaultAt, enumAt, groupKeys, settingAt } from './settingsSchema';

/**
 * D2 and D3 detector parameters (docs/08 §4.2, §4.3, §11) for Settings,
 * Detection (FR-SET-004). The fields, ranges, defaults and enum values
 * come from the generated settings schema only (AGENTS.md A3).
 */
export const PARAMETER_GROUPS = ['d2', 'd3'] as const;
export type ParameterGroup = (typeof PARAMETER_GROUPS)[number];
export type ParameterValue = number | string;
export type ParameterValues = Record<ParameterGroup, Record<string, ParameterValue>>;

export interface ParameterField {
  group: ParameterGroup;
  key: string;
  /** Dotted settings path, for example `d2.rays`. */
  path: string;
  kind: 'integer' | 'number' | 'enum';
  min?: number;
  max?: number;
  options: string[];
  default: ParameterValue;
}

/** The fields of one parameter group, in schema order. */
export function parameterFields(group: ParameterGroup): ParameterField[] {
  return groupKeys(group).map((key) => {
    const path = `${group}.${key}`;
    const node = settingAt(path);
    const options = enumAt<string>(path).filter((value) => typeof value === 'string');
    const kind = options.length > 0 ? 'enum' : node?.type === 'integer' ? 'integer' : 'number';
    return {
      group,
      key,
      path,
      kind,
      min: node?.minimum,
      max: node?.maximum,
      options,
      default: defaultAt<ParameterValue>(path),
    };
  });
}

export const PARAMETER_FIELDS: ParameterField[] = PARAMETER_GROUPS.flatMap(parameterFields);

export type ParseResult = { value: ParameterValue } | { error: 'integer' | 'range' };

/** Checks the text of an input against the schema type and range of its field. */
export function parseParameter(field: ParameterField, text: string): ParseResult {
  if (field.kind === 'enum') {
    return field.options.includes(text) ? { value: text } : { error: 'range' };
  }
  const trimmed = text.trim();
  const value = Number(trimmed);
  if (trimmed === '' || !Number.isFinite(value)) return { error: 'range' };
  if (field.kind === 'integer' && !Number.isInteger(value)) return { error: 'integer' };
  if ((field.min !== undefined && value < field.min) || (field.max !== undefined && value > field.max)) {
    return { error: 'range' };
  }
  return { value };
}

/** The input text of each field, keyed by path, from station values. */
export function parameterDraft(values: ParameterValues): Record<string, string> {
  return Object.fromEntries(
    PARAMETER_FIELDS.map((field) => [field.path, String(values[field.group][field.key] ?? field.default)]),
  );
}

/**
 * The merge patch of the valid draft values that differ from the station
 * values. `null` when a draft value is not valid.
 */
export function parameterPatch(
  saved: ParameterValues,
  draft: Record<string, string>,
): Partial<Record<ParameterGroup, Record<string, ParameterValue>>> | null {
  const patch: Partial<Record<ParameterGroup, Record<string, ParameterValue>>> = {};
  for (const field of PARAMETER_FIELDS) {
    const parsed = parseParameter(field, draft[field.path] ?? '');
    if ('error' in parsed) return null;
    if (parsed.value !== saved[field.group][field.key]) {
      patch[field.group] = { ...patch[field.group], [field.key]: parsed.value };
    }
  }
  return patch;
}

/** The merge patch that sets each D2 and D3 parameter to its schema default. */
export function parameterResetPatch(): Record<ParameterGroup, Record<string, null>> {
  return Object.fromEntries(
    PARAMETER_GROUPS.map((group) => [group, Object.fromEntries(groupKeys(group).map((key) => [key, null]))]),
  ) as Record<ParameterGroup, Record<string, null>>;
}
