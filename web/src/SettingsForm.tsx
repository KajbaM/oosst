import { useEffect, useMemo, useState } from 'react';
import { RotateCcw } from 'lucide-react';
import { changeSettings, settingsErrorText } from './api';
import { coachSetting } from './access';
import { publishAppSettings, useSettingsRevision } from './appSettings';
import { t } from './i18n';
import SettingsField, { type Choice } from './SettingsField';
import {
  changedPatch,
  followDraft,
  formDraft,
  resetPatch,
  resetTexts,
  settingField,
  SETTINGS_FORM_GROUPS,
  type SettingField,
  type SettingsFormGroup,
} from './settingFields';
import { useEquipment } from './equipment';
import { PendingEdits } from './pendingEdits';
import { useHiddenSettings } from './uiMode';
import { useLatest } from './useLatest';
import './detectionSettings.css';

interface Props {
  group: SettingsFormGroup['id'];
  /** Choices for a text field, for example the preset ids. */
  choices?: Readonly<Record<string, readonly Choice[]>>;
  /** False for a coach: the form then has no field that only the owner can change (FR-NET-003). */
  owner?: boolean;
}

/**
 * One generic settings form (FR-SET-001, docs/13 §7.4). The fields, the
 * ranges and the defaults come from the settings schema; the core
 * validator in WASM checks each input. A valid value goes to
 * `PATCH /api/v1/settings/app` when its field loses the focus, a select or
 * a checkbox at once; an invalid value shows its problem and is not sent.
 * The inputs then show the values that the station holds. In the simple
 * mode, a form without a basic setting does not show (FR-UI-008).
 */
export default function SettingsForm({ group, choices = {}, owner = true }: Props) {
  const fields = useMemo(
    () =>
      (SETTINGS_FORM_GROUPS.find((item) => item.id === group)?.paths ?? [])
        .filter((path) => owner || coachSetting(path))
        .map((path) => settingField(path)),
    [group, owner],
  );
  const [saved, setSaved] = useState<unknown>(null);
  // Source layer of each key without its default (FR-SET-012).
  const [sources, setSources] = useState<Record<string, string>>({});
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [pending] = useState(() => new PendingEdits());
  const [busy, setBusy] = useState(false);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState('');
  // Equip keys come from the current equipment profile (FR-PRO-002).
  const { generation, current } = useEquipment();
  const revision = useSettingsRevision();
  const shown = useLatest(saved);
  const shows = useHiddenSettings(
    fields.map((field) => field.path),
    saved,
  );

  useEffect(() => {
    let active = true;
    // The read waits for the changes before it, so its answer is not older than theirs.
    void changeSettings<{ settings: unknown; sources?: Record<string, string> }>('/api/v1/settings/app', {})
      .then((app) => {
        if (!active) return;
        const before = formDraft(fields, shown.current);
        setSaved(app.settings);
        setSources(app.sources ?? {});
        publishAppSettings(app.settings);
        setDraft((previous) => followDraft(previous, before, formDraft(fields, app.settings)));
      })
      .catch(
        (reason: unknown) =>
          active && setError(t('settings.form.loadError', { message: settingsErrorText(reason) })),
      );
    return () => {
      active = false;
    };
  }, [fields, generation, revision, shown]);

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
      const result = await changeSettings<{ settings: unknown; sources?: Record<string, string> }>(
        '/api/v1/settings/app',
        {
          method: 'PATCH',
          body: JSON.stringify(body),
        },
      );
      const { paths, newest } = pending.answered(patch);
      if (newest) {
        setSaved(result.settings);
        setSources(result.sources ?? {});
        publishAppSettings(result.settings);
      }
      const answered = fields.filter((field) => paths.includes(field.path));
      setDraft((previous) => ({ ...previous, ...formDraft(answered, result.settings) }));
      setApplied(true);
    } catch (reason) {
      pending.answered(patch);
      setError(t('settings.form.saveError', { message: settingsErrorText(reason) }));
    } finally {
      setBusy(false);
    }
  }

  /** Applies one field: a valid text that differs from the station value. */
  function commit(field: SettingField, text: string) {
    const patch = saved ? changedPatch(pending, field, saved, text) : null;
    if (patch) void send(patch, { [field.path]: text });
  }

  if (saved && !fields.some((field) => shows(field.path))) return null;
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
      onSubmit={(event) => event.preventDefault()}
    >
      <fieldset className="detection-fieldset">
        <legend>{title}</legend>
        {fields.map((field) => (
          <SettingsField
            key={field.path}
            field={field}
            text={draft[field.path] ?? ''}
            // A functional update: two quick changes must not lose the first one.
            onChange={(value) => {
              pending.edited(field.path);
              setDraft((previous) => ({ ...previous, [field.path]: value }));
            }}
            onCommit={(value) => commit(field, value)}
            choices={choices[field.path]}
            source={sources[field.path]}
            profile={current?.name}
          />
        ))}
      </fieldset>
      <div className="tracking-actions">
        <button
          className="button button-secondary"
          type="button"
          disabled={busy}
          onClick={() => void send(resetPatch(fields), resetTexts(fields))}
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
