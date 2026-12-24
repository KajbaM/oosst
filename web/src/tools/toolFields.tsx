import { useEffect, useState } from 'react';
import { t } from '../i18n';
import { boundsAt, defaultAt, enumAt } from '../settingsSchema';
import { useHiddenField } from '../uiMode';
import { boolCodec, enumCodec, readRaw, useViewSetting, type ViewCodec } from '../viewSettings';
import { fieldError } from './toolsModel';

/** A `tools.*` view setting: `oosst.v1.view.tools.<key>` (docs/13 §1.1). */
const VIEW = 'tools';

const anyNumber: ViewCodec<number> = {
  parse: (raw) => {
    const value = Number(raw);
    return raw === '' || !Number.isFinite(value) ? undefined : value;
  },
  serialize: String,
};

/** The numeric `tools.*` keys. `NumberField` sets `data-setting-key` from this list. */
export const TOOL_NUMBER_KEYS = [
  'tools.practice_distance_m',
  'tools.eye_offset_m',
  'tools.eye_height_m',
  'tools.lens.pixel_pitch_um',
  'tools.lens.black_px',
  'tools.sight.click_mm',
  'tools.sight.click_distance_m',
  'tools.print.manual_k',
  'tools.print.ruler_measured_mm',
  'tools.print.custom_width_mm',
  'tools.print.custom_height_mm',
] as const;
export type ToolNumberKey = (typeof TOOL_NUMBER_KEYS)[number];

export interface ToolNumber {
  key: ToolNumberKey;
  text: string;
  /** The value for the calculation; null while the text is not valid. */
  value: number | null;
  /** The last valid value of this client (the stored value or the default). */
  saved: number;
  error: string | null;
  setText: (text: string) => void;
}

/**
 * A numeric tool input that is kept per client. A valid value goes to the
 * view setting; an invalid text stays on the page with its schema error.
 * `start` replaces the default while this client has no stored value, for
 * example a value of the equipment profile. It is not stored.
 */
export function useToolNumber(key: ToolNumberKey, start: number | null = null): ToolNumber {
  const subKey = key.slice(`${VIEW}.`.length);
  const rangeError = (value: number) =>
    fieldError(key, value) ? t('tools.outOfRange', boundsAt(key)) : null;
  const [stored, store] = useViewSetting(VIEW, subKey, anyNumber, defaultAt<number>(key));
  const [text, setTextState] = useState(() => String(stored));
  const [error, setError] = useState<string | null>(() => rangeError(stored));
  useEffect(() => {
    if (start === null || readRaw(VIEW, subKey) !== null) return;
    setTextState(String(start));
    setError(rangeError(start));
    // `rangeError` depends on `key` only.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, subKey, start]);
  const setText = (next: string) => {
    setTextState(next);
    const value = next.trim() === '' ? Number.NaN : Number(next);
    const problem = rangeError(value);
    setError(problem);
    if (!problem) store(value);
  };
  const parsed = Number(text);
  return {
    key,
    text,
    value: error || text.trim() === '' || !Number.isFinite(parsed) ? null : parsed,
    saved: stored,
    error,
    setText,
  };
}

/** The discipline id of the tools, kept per client. */
export function useToolDiscipline(): [string, (id: string) => void] {
  const codec: ViewCodec<string> = {
    parse: (raw) => (fieldError('tools.discipline', raw) ? undefined : raw),
    serialize: (value) => value,
  };
  return useViewSetting(VIEW, 'discipline', codec, defaultAt<string>('tools.discipline'));
}

/**
 * Whether the UI mode shows the `tools.*` setting `key` (FR-UI-008). A
 * hidden setting still applies; when its value is not the default, it
 * counts in "Advanced settings changed: N" of the Tools page.
 */
export function useToolShown(key: string, value: unknown): boolean {
  return useHiddenField({ path: key, default: defaultAt<unknown>(key) }, value);
}

/** A labelled number input with its field message; the simple mode hides an advanced key. */
export function NumberField({
  field,
  label,
  step,
  message,
  name,
}: {
  field: ToolNumber;
  label: string;
  step: string;
  /** A message from the core for this field, shown when the schema accepts the value. */
  message?: string | null;
  name?: string;
}) {
  const visible = useToolShown(field.key, field.saved);
  const shown = field.error ?? message ?? null;
  const id = `tool-${field.key.replace(/\./g, '-')}`;
  if (!visible) return null;
  return (
    <div className="tool-field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={name}
        type="number"
        inputMode="decimal"
        step={step}
        value={field.text}
        aria-invalid={shown ? true : undefined}
        data-setting-key={field.key}
        onChange={(event) => field.setText(event.target.value)}
      />
      {shown && (
        <span className="tool-field-error" role="alert" data-field-error={field.key}>
          {shown}
        </span>
      )}
    </div>
  );
}

/** A positive number of a text field, else null. */
export function positive(text: string): number | null {
  const value = Number(text);
  return text.trim() !== '' && Number.isFinite(value) && value > 0 ? value : null;
}

/** A labelled number input whose value stays on the page only. */
export function PageNumber({
  id,
  name,
  label,
  value,
  step,
  invalid,
  onChange,
}: {
  id: string;
  name?: string;
  label: string;
  value: string;
  step: string;
  invalid?: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <div className="tool-field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        name={name}
        type="number"
        inputMode="decimal"
        step={step}
        value={value}
        aria-invalid={invalid ? true : undefined}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  );
}

/** An enum `tools.*` setting, kept per client. */
export function useToolChoice<T extends string>(key: string): [T, (value: T) => void] {
  return useViewSetting(VIEW, key.slice(`${VIEW}.`.length), enumCodec(enumAt<T>(key)), defaultAt<T>(key));
}

/** A boolean `tools.*` setting, kept per client. */
export function useToolFlag(key: string): [boolean, (value: boolean) => void] {
  return useViewSetting(VIEW, key.slice(`${VIEW}.`.length), boolCodec, defaultAt<boolean>(key));
}
