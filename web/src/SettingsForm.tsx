import { useEffect, useMemo, useState } from 'react';
import { RotateCcw, Save } from 'lucide-react';
import { requestJson } from './api';
import { publishAppSettings } from './appSettings';
import { hasMessage, t } from './i18n';
import {
  formDraft,
  formPatch,
  parseSetting,
  resetPatch,
  settingField,
  SETTINGS_FORM_GROUPS,
  type SettingField,
  type SettingsFormGroup,
} from './settingFields';
import { useEquipment } from './equipment';
import './detectionSettings.css';

export interface Choice {
  value: string;
  label: string;
}

/** The text of a refused request; the station sends `{"errors": [...]}` for a settings patch. */
function errorText(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    return (JSON.parse(text) as { errors: string[] }).errors.join('; ');
  } catch {
    return text;
  }
}

function label(field: SettingField): string {
  const key = `settings.field.${field.path}`;
  return hasMessage(key) ? t(key) : field.path;
}

function optionLabel(field: SettingField, option: string): string {
  const key = `settings.field.${field.path}.${option === '' ? 'null' : option}`;
  if (hasMessage(key)) return t(key);
  return option === '' ? t('settings.form.none') : option;
}

/** The parts of a `numbers` draft; an invalid draft gives no parts. */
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

function hint(field: SettingField): string {
  if (field.kind === 'numbers') return t('settings.form.partsHint');
  const fallback = field.default === null ? t('settings.form.none') : String(field.default);
  const shown = field.kind === 'list' && Array.isArray(field.default) ? field.default.join(', ') : fallback;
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

interface Props {
  group: SettingsFormGroup['id'];
  /** Choices for a text field, for example the preset ids. */
  choices?: Readonly<Record<string, readonly Choice[]>>;
}

/**
 * One generic settings form (FR-SET-001, docs/13 §7.4). The fields, the
 * ranges and the defaults come from the settings schema; the core
 * validator in WASM checks each input. Apply sends the changed values to
 * `PATCH /api/v1/settings/app`, and the inputs then show the values that
 * the station holds.
 */
export default function SettingsForm({ group, choices = {} }: Props) {
  const fields = useMemo(
    () =>
      (SETTINGS_FORM_GROUPS.find((item) => item.id === group)?.paths ?? []).map((path) => settingField(path)),
    [group],
  );
  const [saved, setSaved] = useState<unknown>(null);
  // Source layer of each key without its default (FR-SET-012).
  const [sources, setSources] = useState<Record<string, string>>({});
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState('');
  // Equip keys come from the current equipment profile (FR-PRO-002).
  const { generation, current } = useEquipment();

  useEffect(() => {
    let active = true;
    void requestJson<{ settings: unknown; sources?: Record<string, string> }>('/api/v1/settings/app')
      .then((app) => {
        if (!active) return;
        setSaved(app.settings);
        setSources(app.sources ?? {});
        publishAppSettings(app.settings);
        setDraft(formDraft(fields, app.settings));
      })
      .catch(
        (reason: unknown) => active && setError(t('settings.form.loadError', { message: errorText(reason) })),
      );
    return () => {
      active = false;
    };
  }, [fields, generation]);

  const patch = useMemo(() => (saved ? formPatch(fields, saved, draft) : null), [fields, saved, draft]);

  async function send(body: unknown) {
    setBusy(true);
    setError('');
    setApplied(false);
    try {
      const result = await requestJson<{ settings: unknown; sources?: Record<string, string> }>(
        '/api/v1/settings/app',
        {
          method: 'PATCH',
          body: JSON.stringify(body),
        },
      );
      setSaved(result.settings);
      setSources(result.sources ?? {});
      publishAppSettings(result.settings);
      setDraft(formDraft(fields, result.settings));
      setApplied(true);
    } catch (reason) {
      setError(t('settings.form.saveError', { message: errorText(reason) }));
    } finally {
      setBusy(false);
    }
  }

  if (!saved) {
    return error ? (
      <div className="settings-warning" role="alert">
        {error}
      </div>
    ) : null;
  }
  const title = t(`settings.group.${group}`);
  return (
    <form
      className="detection-parameters settings-form"
      aria-label={title}
      onSubmit={(event) => {
        event.preventDefault();
        if (patch && Object.keys(patch).length > 0) void send(patch);
      }}
    >
      <fieldset className="detection-fieldset">
        <legend>{title}</legend>
        {fields.map((field) => {
          const id = `setting-${field.path.replace(/\./g, '-')}`;
          const text = draft[field.path] ?? '';
          const parsed = parseSetting(field, text);
          // A functional update: two quick changes must not lose the first one.
          const set = (value: string) => setDraft((previous) => ({ ...previous, [field.path]: value }));
          const options = choices[field.path];
          let control;
          if (field.kind === 'boolean') {
            control = (
              <input
                id={id}
                data-setting-key={field.path}
                type="checkbox"
                checked={text === 'true'}
                onChange={(event) => set(String(event.target.checked))}
              />
            );
          } else if (field.kind === 'enum' || options) {
            const values =
              options ??
              [...(field.nullable ? [''] : []), ...field.options].map((value) => ({
                value,
                label: optionLabel(field, value),
              }));
            control = (
              <select
                id={id}
                data-setting-key={field.path}
                value={text}
                onChange={(event) => set(event.target.value)}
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
              <fieldset id={id} className="setting-numbers" data-setting-key={field.path}>
                {field.parts.map((part) => {
                  const partId = `${id}-${part}`;
                  const shown = current[part];
                  return (
                    <span key={part} className="setting-number-part">
                      <label htmlFor={partId}>{partLabel(field, part)}</label>
                      <input
                        id={partId}
                        className="numeric-control"
                        type="number"
                        step="any"
                        value={shown === undefined ? '' : String(shown)}
                        aria-invalid={'errors' in parsed}
                        onChange={(event) => {
                          const value = event.target.value.trim();
                          set(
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
              <span className="tracking-auto">
                <input
                  type="checkbox"
                  aria-label={t('settings.form.auto', { label: label(field) })}
                  checked={auto}
                  onChange={(event) => set(event.target.checked ? 'auto' : String(field.min ?? 0))}
                />
                {t('settings.form.autoShort')}
                <input
                  id={id}
                  data-setting-key={field.path}
                  className="numeric-control"
                  type="number"
                  min={field.min}
                  max={field.max}
                  step={1}
                  disabled={auto}
                  value={auto ? '' : text}
                  aria-invalid={'errors' in parsed}
                  onChange={(event) => set(event.target.value)}
                />
              </span>
            );
          } else {
            const numeric = field.kind === 'integer' || field.kind === 'number';
            control = (
              <input
                id={id}
                data-setting-key={field.path}
                className={numeric ? 'numeric-control' : undefined}
                type={numeric ? 'number' : 'text'}
                min={field.min}
                max={field.max}
                step={field.kind === 'integer' ? 1 : numeric ? 'any' : undefined}
                value={text}
                aria-invalid={'errors' in parsed}
                onChange={(event) => set(event.target.value)}
              />
            );
          }
          return (
            <div key={field.path} className="detection-parameter">
              <label htmlFor={id}>{label(field)}</label>
              {control}
              <small>{hint(field)}</small>
              <small className="setting-source" data-source={sources[field.path] ?? 'default'}>
                {sourceLabel(sources[field.path], current?.name)}
              </small>
              {'errors' in parsed && (
                <small className="detection-parameter-error" role="alert">
                  {parsed.errors.join('; ')}
                </small>
              )}
            </div>
          );
        })}
      </fieldset>
      <div className="tracking-actions">
        <button
          className="button button-secondary"
          type="submit"
          disabled={busy || !patch || Object.keys(patch).length === 0}
        >
          <Save size={15} /> {t('settings.form.apply')}
        </button>
        <button
          className="button button-secondary"
          type="button"
          disabled={busy}
          onClick={() => void send(resetPatch(fields))}
        >
          <RotateCcw size={15} /> {t('settings.form.reset')}
        </button>
        {applied && <small role="status">{t('settings.form.applied')}</small>}
      </div>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </form>
  );
}
