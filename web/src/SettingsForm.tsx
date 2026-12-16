import { useEffect, useMemo, useState } from 'react';
import { RotateCcw, Save } from 'lucide-react';
import { requestJson } from './api';
import { publishAppSettings } from './appSettings';
import { t } from './i18n';
import SettingsField, { type Choice } from './SettingsField';
import {
  formDraft,
  formPatch,
  resetPatch,
  settingField,
  SETTINGS_FORM_GROUPS,
  type SettingsFormGroup,
} from './settingFields';
import { useEquipment } from './equipment';
import './detectionSettings.css';

/** The text of a refused request; the station sends `{"errors": [...]}` for a settings patch. */
function errorText(reason: unknown): string {
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    return (JSON.parse(text) as { errors: string[] }).errors.join('; ');
  } catch {
    return text;
  }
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
        {fields.map((field) => (
          <SettingsField
            key={field.path}
            field={field}
            text={draft[field.path] ?? ''}
            // A functional update: two quick changes must not lose the first one.
            onChange={(value) => setDraft((previous) => ({ ...previous, [field.path]: value }))}
            choices={choices[field.path]}
            source={sources[field.path]}
            profile={current?.name}
          />
        ))}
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
