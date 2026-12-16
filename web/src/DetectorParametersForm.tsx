import { useEffect, useState } from 'react';
import { RotateCcw } from 'lucide-react';
import { requestJson } from './api';
import { hasMessage, t } from './i18n';
import SettingsField from './SettingsField';
import { settingField } from './settingFields';
import { useHiddenSettings } from './uiMode';
import {
  PARAMETER_FIELDS,
  PARAMETER_GROUPS,
  parameterDraft,
  parameterResetPatch,
  parseParameter,
  type ParameterField,
  type ParameterValues,
} from './detectorParameters';

/** The catalogue text of a field, or its settings path when the text is missing. */
function fieldText(field: ParameterField, suffix = ''): string {
  const key = `detection.param.${field.path}${suffix}`;
  return hasMessage(key) ? t(key) : suffix ? '' : field.path;
}

function optionText(field: ParameterField, option: string): string {
  const key = `detection.param.${field.path}.${option}`;
  return hasMessage(key) ? t(key) : option;
}

function errorText(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    return (JSON.parse(text) as { errors: string[] }).errors.join('; ');
  } catch {
    return text;
  }
}

type AppDocument = { settings: ParameterValues };

/**
 * Settings → Detection: the D2 and D3 parameters (FR-SET-004). The
 * station validates each change against the schema and uses it from the
 * next frame; the inputs then show the values that the station holds. A
 * valid value applies when its field loses the focus, a select at once.
 */
export default function DetectorParameters() {
  const [saved, setSaved] = useState<ParameterValues | null>(null);
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState('');
  const shows = useHiddenSettings(
    PARAMETER_FIELDS.map((field) => field.path),
    saved,
  );

  useEffect(() => {
    let active = true;
    void requestJson<AppDocument>('/api/v1/settings/app')
      .then((app) => {
        if (!active) return;
        setSaved(app.settings);
        setDraft(parameterDraft(app.settings));
      })
      .catch(
        (reason: unknown) =>
          active && setError(t('detection.params.loadError', { message: errorText(reason) })),
      );
    return () => {
      active = false;
    };
  }, []);

  /** Sends a patch; the answer replaces the inputs of `paths`, or of all fields. */
  async function send(body: unknown, paths?: readonly string[]) {
    setBusy(true);
    setError('');
    setApplied(false);
    try {
      const result = await requestJson<AppDocument>('/api/v1/settings/app', {
        method: 'PATCH',
        body: JSON.stringify(body),
      });
      // Read-back: show the values that the station holds now.
      setSaved(result.settings);
      const stored = parameterDraft(result.settings);
      setDraft((previous) =>
        paths ? { ...previous, ...Object.fromEntries(paths.map((path) => [path, stored[path]])) } : stored,
      );
      setApplied(true);
    } catch (reason) {
      setError(t('detection.params.saveError', { message: errorText(reason) }));
    } finally {
      setBusy(false);
    }
  }

  /** Applies one field: a valid value that differs from the station value. */
  function commit(field: ParameterField, text: string) {
    const parsed = parseParameter(field, text);
    if (!saved || 'error' in parsed || parsed.value === saved[field.group][field.key]) return;
    void send({ [field.group]: { [field.key]: parsed.value } }, [field.path]);
  }

  if (!saved) {
    return error ? (
      <div className="settings-warning" role="alert">
        {error}
      </div>
    ) : null;
  }
  // FR-UI-008: the simple mode does not show the form without a basic parameter.
  if (!PARAMETER_FIELDS.some((field) => shows(field.path))) return null;
  return (
    <form
      className="detection-parameters"
      aria-label={t('detection.params.title')}
      onSubmit={(event) => event.preventDefault()}
    >
      {PARAMETER_GROUPS.map((group) => (
        <fieldset key={group} className="detection-fieldset">
          <legend>{t(`detection.params.group.${group}`)}</legend>
          {PARAMETER_FIELDS.filter((field) => field.group === group).map((field) => {
            const text = draft[field.path] ?? '';
            const parsed = parseParameter(field, text);
            const bounds = { min: field.min ?? '', max: field.max ?? '' };
            return (
              <SettingsField
                key={field.path}
                field={settingField(field.path)}
                text={text}
                onChange={(value) => setDraft((previous) => ({ ...previous, [field.path]: value }))}
                onCommit={(value) => commit(field, value)}
                label={fieldText(field)}
                help={fieldText(field, '.help')}
                choices={
                  field.kind === 'enum'
                    ? field.options.map((option) => ({ value: option, label: optionText(field, option) }))
                    : undefined
                }
                errors={'error' in parsed ? [t(`detection.params.invalid.${parsed.error}`, bounds)] : []}
              />
            );
          })}
        </fieldset>
      ))}
      <div className="tracking-actions">
        <button
          className="button button-secondary"
          type="button"
          disabled={busy}
          onClick={() => void send(parameterResetPatch())}
        >
          <RotateCcw size={15} /> {t('settings.form.reset')}
        </button>
        {applied && <small role="status">{t('detection.params.applied')}</small>}
      </div>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </form>
  );
}
