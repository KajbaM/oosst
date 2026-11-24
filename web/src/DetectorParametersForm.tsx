import { useEffect, useMemo, useState } from 'react';
import { RotateCcw, Save } from 'lucide-react';
import { requestJson } from './api';
import { hasMessage, t } from './i18n';
import {
  PARAMETER_FIELDS,
  PARAMETER_GROUPS,
  parameterDraft,
  parameterPatch,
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
 * next frame; the inputs then show the values that the station holds.
 */
export default function DetectorParameters() {
  const [saved, setSaved] = useState<ParameterValues | null>(null);
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState('');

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

  const patch = useMemo(() => (saved ? parameterPatch(saved, draft) : null), [saved, draft]);

  async function send(body: unknown) {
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
      setDraft(parameterDraft(result.settings));
      setApplied(true);
    } catch (reason) {
      setError(t('detection.params.saveError', { message: errorText(reason) }));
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
  return (
    <form
      className="detection-parameters"
      aria-label={t('detection.params.title')}
      onSubmit={(event) => {
        event.preventDefault();
        if (patch && Object.keys(patch).length > 0) void send(patch);
      }}
    >
      {PARAMETER_GROUPS.map((group) => (
        <fieldset key={group} className="detection-fieldset">
          <legend>{t(`detection.params.group.${group}`)}</legend>
          {PARAMETER_FIELDS.filter((field) => field.group === group).map((field) => {
            const id = `detection-param-${field.group}-${field.key}`;
            const text = draft[field.path] ?? '';
            const parsed = parseParameter(field, text);
            const bounds = { min: field.min ?? '', max: field.max ?? '' };
            const help = fieldText(field, '.help');
            return (
              <div key={field.path} className="detection-parameter">
                <label htmlFor={id}>{fieldText(field)}</label>
                {field.kind === 'enum' ? (
                  <select
                    id={id}
                    data-setting-key={field.path}
                    value={text}
                    aria-describedby={`${id}-help`}
                    onChange={(event) =>
                      setDraft((previous) => ({ ...previous, [field.path]: event.target.value }))
                    }
                  >
                    {field.options.map((option) => (
                      <option key={option} value={option}>
                        {optionText(field, option)}
                      </option>
                    ))}
                  </select>
                ) : (
                  <input
                    id={id}
                    data-setting-key={field.path}
                    className="numeric-control"
                    type="number"
                    min={field.min}
                    max={field.max}
                    step={field.kind === 'integer' ? 1 : 'any'}
                    value={text}
                    aria-invalid={'error' in parsed}
                    aria-describedby={`${id}-help`}
                    onChange={(event) =>
                      setDraft((previous) => ({ ...previous, [field.path]: event.target.value }))
                    }
                  />
                )}
                <small id={`${id}-help`}>
                  {help}{' '}
                  {field.kind === 'enum'
                    ? t('detection.params.default', { default: optionText(field, String(field.default)) })
                    : t('detection.params.range', { default: field.default, ...bounds })}
                </small>
                {'error' in parsed && (
                  <small className="detection-parameter-error" role="alert">
                    {t(`detection.params.invalid.${parsed.error}`, bounds)}
                  </small>
                )}
              </div>
            );
          })}
        </fieldset>
      ))}
      <div className="tracking-actions">
        <button
          className="button button-secondary"
          type="submit"
          disabled={busy || !patch || Object.keys(patch).length === 0}
        >
          <Save size={15} /> {t('detection.params.apply')}
        </button>
        <button
          className="button button-secondary"
          type="button"
          disabled={busy}
          onClick={() => void send(parameterResetPatch())}
        >
          <RotateCcw size={15} /> {t('detection.params.reset')}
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
