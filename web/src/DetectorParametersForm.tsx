import { useEffect, useState } from 'react';
import { RotateCcw } from 'lucide-react';
import { changeSettings, settingsErrorText } from './api';
import { publishAppSettings, useSettingsRevision } from './appSettings';
import { hasMessage, t } from './i18n';
import { PendingEdits } from './pendingEdits';
import SettingsField from './SettingsField';
import { followDraft, settingField } from './settingFields';
import { useHiddenSettings } from './uiMode';
import { useLatest } from './useLatest';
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

/** The texts of a reset: each field gets its schema default. */
const RESET_TEXTS = Object.fromEntries(PARAMETER_FIELDS.map((field) => [field.path, null]));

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
  const [pending] = useState(() => new PendingEdits());
  const [busy, setBusy] = useState(false);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState('');
  const revision = useSettingsRevision();
  const shown = useLatest(saved);
  const shows = useHiddenSettings(
    PARAMETER_FIELDS.map((field) => field.path),
    saved,
  );

  useEffect(() => {
    let active = true;
    // The read waits for the changes before it, so its answer is not older than theirs.
    void changeSettings<AppDocument>('/api/v1/settings/app', {})
      .then((app) => {
        if (!active) return;
        const before = shown.current ? parameterDraft(shown.current) : {};
        setSaved(app.settings);
        setDraft((previous) => followDraft(previous, before, parameterDraft(app.settings)));
      })
      .catch(
        (reason: unknown) =>
          active && setError(t('detection.params.loadError', { message: settingsErrorText(reason) })),
      );
    return () => {
      active = false;
    };
  }, [revision, shown]);

  /**
   * Sends a patch of the fields in `texts`. The answer replaces the inputs
   * of these fields only, and not an input that the user edited since.
   */
  async function send(body: unknown, texts: Readonly<Record<string, string | null>>) {
    const patch = pending.sent(texts);
    setBusy(true);
    setError('');
    setApplied(false);
    try {
      const result = await changeSettings<AppDocument>('/api/v1/settings/app', {
        method: 'PATCH',
        body: JSON.stringify(body),
      });
      // Read-back: show the values that the station holds now.
      const { paths, newest } = pending.answered(patch);
      if (newest) {
        setSaved(result.settings);
        publishAppSettings(result.settings);
      }
      const stored = parameterDraft(result.settings);
      setDraft((previous) => ({
        ...previous,
        ...Object.fromEntries(paths.map((path) => [path, stored[path]])),
      }));
      setApplied(true);
    } catch (reason) {
      pending.answered(patch);
      setError(t('detection.params.saveError', { message: settingsErrorText(reason) }));
    } finally {
      setBusy(false);
    }
  }

  /** Applies one field: a valid value that differs from the station value. */
  function commit(field: ParameterField, text: string) {
    const parsed = parseParameter(field, text);
    if (!saved || 'error' in parsed) return;
    if (!pending.mustSend(field.path, text, parsed.value !== saved[field.group][field.key])) return;
    void send({ [field.group]: { [field.key]: parsed.value } }, { [field.path]: text });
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
                onChange={(value) => {
                  pending.edited(field.path);
                  setDraft((previous) => ({ ...previous, [field.path]: value }));
                }}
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
          onClick={() => void send(parameterResetPatch(), RESET_TEXTS)}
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
