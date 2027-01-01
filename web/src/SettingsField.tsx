import { useState, type KeyboardEvent } from 'react';
import { lengthUnitCodec, pctInputText, pxInputText, pxText, useFrameWidth } from './frameWidth';
import { hasMessage, t } from './i18n';
import { fieldValue, parseSetting, type SettingField } from './settingFields';
import { useHiddenField } from './uiMode';
import { useViewSetting } from './viewSettings';
import './SettingsField.css';

/** One option of a select: a value and its translated label. */
export interface Choice {
  value: string;
  label: string;
}

/** The label of a field: `settings.field.<path>`, or the path when the catalogue has no text. */
export function fieldLabel(field: SettingField): string {
  const key = `settings.field.${field.path}`;
  return hasMessage(key) ? t(key) : field.path;
}

/** The description of a field: `settings.help.<path>`, when the catalogue has it. */
export function fieldHelp(field: SettingField): string | undefined {
  const key = `settings.help.${field.path}`;
  return hasMessage(key) ? t(key) : undefined;
}

/** The translated label of an enum value. The empty text is the `null` value. */
export function optionLabel(field: SettingField, option: string): string {
  const key = `settings.field.${field.path}.${option === '' ? 'null' : option}`;
  if (hasMessage(key)) return t(key);
  return option === '' ? t('settings.form.none') : option;
}

/** The text of a value in a hint: an enum value and a choice show their label. */
export function valueLabel(field: SettingField, value: unknown, choices?: readonly Choice[]): string {
  const text = value === null || value === undefined ? '' : String(value);
  const choice = choices?.find((option) => option.value === text);
  if (choice) return choice.label;
  if (field.kind === 'enum') return optionLabel(field, text);
  if (text === '') return t('settings.form.none');
  if (typeof value === 'boolean') return t(value ? 'settings.form.on' : 'settings.form.off');
  if (value === 'auto') return t('settings.form.autoShort');
  if (Array.isArray(value)) return value.join(', ');
  return text;
}

/** The hint of a field in one format: "Default 7. Range 0 to 50." (FR-SET-001). */
export function fieldHint(field: SettingField, choices?: readonly Choice[]): string {
  if (field.kind === 'numbers') return t('settings.form.partsHint');
  const shown = valueLabel(field, field.default, choices);
  // A select offers only its options, so a range says nothing.
  if (choices || field.kind === 'enum') return t('settings.form.default', { default: shown });
  return field.min !== undefined && field.max !== undefined
    ? t('settings.form.range', { default: shown, min: field.min, max: field.max })
    : t('settings.form.default', { default: shown });
}

/** The source line of a field (FR-SET-012). */
export function sourceLabel(source: string | undefined, profile: string | undefined): string {
  if (source === 'equipment') return t('settings.source.equipment', { name: profile ?? '' });
  if (source === 'app') return t('settings.source.app');
  return t('settings.source.default');
}

/**
 * The px hint of a value in % of the image width (FR-DET-008): "6.4 px in
 * the active camera mode (1280 px wide)". `null` without an active camera
 * mode or for a text that is not a number.
 */
export function pxHint(text: string, width: number | null): string | null {
  const pct = Number(text);
  if (width === null || text.trim() === '' || !Number.isFinite(pct)) return null;
  return t('settings.form.pxOfMode', { px: pxText(pct, width), width });
}

/** The hint of a length field in px: the default and the range at the active camera mode (FR-DET-017). */
export function pxFieldHint(field: SettingField, width: number): string {
  const px = (value: unknown) => pxInputText(String(value), width);
  return field.min !== undefined && field.max !== undefined
    ? t('settings.form.range', { default: px(field.default), min: px(field.min), max: px(field.max) })
    : t('settings.form.default', { default: px(field.default) });
}

interface PxInputProps {
  id: string;
  path: string;
  /** The value in % of the image width: the station stores this unit. */
  text: string;
  width: number;
  invalid: boolean;
  disabled?: boolean;
  onKeyDown: (event: KeyboardEvent<HTMLInputElement>) => void;
  onChange: (text: string) => void;
  onCommit?: (text: string) => void;
}

/** The input of a length in px of the active camera mode (FR-DET-017). */
function PxInput({ id, path, text, width, invalid, disabled, onKeyDown, onChange, onCommit }: PxInputProps) {
  // The typed text stays until the input loses the focus, so a conversion
  // does not change it while the user types.
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <input
      id={id}
      data-setting-key={path}
      type="number"
      step="any"
      value={typed ?? pxInputText(text, width)}
      disabled={disabled}
      aria-invalid={invalid}
      onKeyDown={onKeyDown}
      onBlur={() => {
        // Without an edit there is no new value: the conversion rounds.
        if (typed !== null) onCommit?.(pctInputText(typed, width));
        setTyped(null);
      }}
      onChange={(event) => {
        setTyped(event.target.value);
        onChange(pctInputText(event.target.value, width));
      }}
    />
  );
}

/** The parts of a `numbers` text; an invalid text gives no parts. */
function parsedObject(text: string): Record<string, unknown> {
  try {
    const value: unknown = JSON.parse(text);
    return value !== null && typeof value === 'object' ? (value as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

/** The label of one part of a `numbers` field, with its schema default. */
function partLabel(field: SettingField, part: string): string {
  const key = `settings.field.${field.path}.${part}`;
  const name = hasMessage(key) ? t(key) : part;
  const fallback = (field.default as Record<string, unknown> | null)?.[part];
  return t('settings.form.part', { name, default: String(fallback ?? '') });
}

export interface SettingsFieldProps {
  /** The schema field: kind, range, options and default (A3). */
  field: SettingField;
  /** The input text of the value. */
  text: string;
  /** Called for each edit of the input text. */
  onChange: (text: string) => void;
  /**
   * Applies the value. A text or number input calls it when it loses the
   * focus or on Enter; a select or a checkbox calls it at once.
   */
  onCommit?: (text: string) => void;
  /** The label; default `settings.field.<path>`. */
  label?: string;
  /** A description of the field above the hint; default `settings.help.<path>`, if it exists. */
  help?: string;
  /** The label of the automatic checkbox of an `auto` field. */
  autoLabel?: string;
  /** The options of a select, for a field that is not an enum of the schema. */
  choices?: readonly Choice[];
  /** The source layer of the value (FR-SET-012); a default value shows no source line. */
  source?: string;
  /** The name of the equipment profile for the source line. */
  profile?: string;
  /** The problems of the text; default: the core validator result. */
  errors?: readonly string[];
  /** The input step; default 1 for an integer, `any` for a number. */
  step?: number;
  disabled?: boolean;
}

/**
 * One settings field (FR-SET-001, docs/13 §7.4): the label, the control,
 * the hint with the schema default and range, the source line of a value
 * that is not the default, and the problems of the input. All settings
 * pages use this component, so each field has the same style. The simple
 * mode does not show a field of an advanced setting (FR-UI-008); the field
 * then reports a value that is not the default to its settings group.
 */
export default function SettingsField({
  field,
  text,
  onChange,
  onCommit,
  label = fieldLabel(field),
  help = fieldHelp(field),
  autoLabel,
  choices,
  source,
  profile,
  errors,
  step,
  disabled,
}: SettingsFieldProps) {
  // An empty text before the value loads is no change.
  const visible = useHiddenField(field, text === '' && !field.nullable ? undefined : fieldValue(field, text));
  const frameWidth = useFrameWidth();
  const [lengthUnit, setLengthUnit] = useViewSetting('settings', 'length_unit', lengthUnitCodec, 'pct');
  if (!visible) return null;
  const id = `setting-${field.path.replace(/\./g, '-')}`;
  // A field without its value has no text and takes no input: that is no problem of the user.
  const problems =
    errors ??
    (() => {
      if (disabled && text === '') return [];
      const parsed = parseSetting(field, text);
      return 'errors' in parsed ? parsed.errors : [];
    })();
  const invalid = problems.length > 0;
  // A select and a checkbox apply at once.
  const choose = (value: string) => {
    onChange(value);
    onCommit?.(value);
  };
  // Enter applies a text or number input, as the loss of the focus does.
  const enter = (event: KeyboardEvent<HTMLInputElement>) => {
    if (onCommit && event.key === 'Enter') {
      event.preventDefault();
      event.currentTarget.blur();
    }
  };
  // A value in % of the image width shows its unit and the px value of the
  // active camera mode (FR-DET-008). The user can enter it in px instead
  // when a camera mode gives the width (FR-DET-017).
  const pctWidth = field.unit === 'pct_width';
  const inPx = pctWidth && lengthUnit === 'px' ? frameWidth : null;
  const numberStep = step ?? (field.kind === 'integer' || field.kind === 'auto' ? 1 : 'any');
  let control;
  if (field.kind === 'boolean') {
    control = (
      <input
        id={id}
        data-setting-key={field.path}
        type="checkbox"
        checked={text === 'true'}
        disabled={disabled}
        onChange={(event) => choose(String(event.target.checked))}
      />
    );
  } else if (field.kind === 'enum' || choices) {
    const values =
      choices ??
      [...(field.nullable ? [''] : []), ...field.options].map((value) => ({
        value,
        label: optionLabel(field, value),
      }));
    control = (
      <select
        id={id}
        data-setting-key={field.path}
        value={text}
        disabled={disabled}
        onChange={(event) => choose(event.target.value)}
      >
        {!values.some((option) => option.value === text) && <option value={text}>{text}</option>}
        {values.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
    );
  } else if (field.kind === 'numbers') {
    // An object of numbers (`x-leaf`): one input per part, one value for the patch.
    const current = parsedObject(text);
    control = (
      <fieldset id={id} className="settings-field-parts" data-setting-key={field.path}>
        {field.parts.map((part) => {
          const partId = `${id}-${part}`;
          const shown = current[part];
          return (
            <span key={part} className="settings-field-part">
              <label htmlFor={partId}>{partLabel(field, part)}</label>
              <input
                id={partId}
                type="number"
                step="any"
                value={shown === undefined ? '' : String(shown)}
                aria-invalid={invalid}
                disabled={disabled}
                onKeyDown={enter}
                onBlur={() => onCommit?.(text)}
                onChange={(event) => {
                  const value = event.target.value.trim();
                  onChange(
                    JSON.stringify({
                      ...current,
                      [part]: value === '' || !Number.isFinite(Number(value)) ? value : Number(value),
                    }),
                  );
                }}
              />
            </span>
          );
        })}
      </fieldset>
    );
  } else if (field.kind === 'auto') {
    const auto = text === 'auto';
    control = (
      <span className="settings-field-auto">
        <input
          type="checkbox"
          aria-label={autoLabel ?? t('settings.form.auto', { label })}
          checked={auto}
          disabled={disabled}
          onChange={(event) => choose(event.target.checked ? 'auto' : String(field.min ?? 0))}
        />
        {t('settings.form.autoShort')}
        <input
          id={id}
          data-setting-key={field.path}
          type="number"
          min={field.min}
          max={field.max}
          step={numberStep}
          disabled={disabled || auto}
          value={auto ? '' : text}
          aria-invalid={invalid}
          onKeyDown={enter}
          onBlur={(event) => onCommit?.(event.target.value)}
          onChange={(event) => onChange(event.target.value)}
        />
      </span>
    );
  } else if (inPx !== null) {
    control = (
      <PxInput
        id={id}
        path={field.path}
        text={text}
        width={inPx}
        invalid={invalid}
        disabled={disabled}
        onKeyDown={enter}
        onChange={onChange}
        onCommit={onCommit}
      />
    );
  } else {
    const numeric = field.kind === 'integer' || field.kind === 'number';
    control = (
      <input
        id={id}
        data-setting-key={field.path}
        type={numeric ? 'number' : 'text'}
        min={field.min}
        max={field.max}
        step={numeric ? numberStep : undefined}
        value={text}
        disabled={disabled}
        aria-invalid={invalid}
        onKeyDown={enter}
        onBlur={(event) => onCommit?.(event.target.value)}
        onChange={(event) => onChange(event.target.value)}
      />
    );
  }
  const px = pctWidth && inPx === null ? pxHint(text, frameWidth) : null;
  const pct = inPx !== null && !invalid ? t('settings.form.pctOfMode', { pct: text, width: inPx }) : null;
  return (
    <div className="settings-field" data-field-kind={field.kind}>
      <label htmlFor={id}>{label}</label>
      {pctWidth ? (
        <span className="settings-field-unit-row">
          {control}
          <span className="settings-field-unit">
            {t(inPx === null ? 'settings.form.unitPctWidth' : 'settings.form.unitPx')}
          </span>
          {frameWidth !== null && (
            <button
              type="button"
              className="button button-secondary settings-field-unit-switch"
              aria-label={t(inPx === null ? 'settings.form.enterPxLabel' : 'settings.form.enterPctLabel')}
              onClick={() => setLengthUnit(inPx === null ? 'px' : 'pct')}
            >
              {t(inPx === null ? 'settings.form.enterPx' : 'settings.form.enterPct')}
            </button>
          )}
        </span>
      ) : (
        control
      )}
      {(px ?? pct) && <small className="settings-field-px">{px ?? pct}</small>}
      {help && <small className="settings-field-help">{help}</small>}
      <small className="settings-field-hint">
        {inPx === null ? fieldHint(field, choices) : pxFieldHint(field, inPx)}
      </small>
      {source !== undefined && source !== 'default' && (
        <small className="setting-source" data-source={source}>
          {sourceLabel(source, profile)}
        </small>
      )}
      {invalid && (
        <small className="settings-field-error" role="alert">
          {problems.join('; ')}
        </small>
      )}
    </div>
  );
}
