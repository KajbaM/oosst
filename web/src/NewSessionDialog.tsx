import { Plus, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { t } from './i18n';
import { DialogFocus } from './keyboard';
import SessionInputSource from './SessionInputSource';
import SessionMoreDetails from './SessionMoreDetails';
import type { SettingsGroup } from './settingsGroups';
import { showInView } from './showInView';
import type { NewSessionForm } from './useNewSession';

/** The New session dialog of the Live view (FR-SES-001, docs/13 §4). */
export default function NewSessionDialog({
  form,
  error,
  onClose,
  onOpenSettings,
}: {
  form: NewSessionForm;
  error: string;
  onClose: () => void;
  /** Opens the settings group that a missing setup needs; not present for a role without settings. */
  onOpenSettings: ((group: SettingsGroup) => void) | undefined;
}) {
  const dialog = useRef<HTMLFormElement | null>(null);
  const errorRef = useRef<HTMLDivElement>(null);
  const { presets, failures } = form;
  // A dialog that opens again does not scroll to the error of an earlier try.
  const shownFailures = useRef(failures);
  useEffect(() => {
    if (failures > shownFailures.current) showInView(errorRef.current);
    shownFailures.current = failures;
  }, [failures]);
  return (
    <div
      className="dialog-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <DialogFocus target={dialog} onEscape={onClose} />
      <form
        ref={dialog}
        className="session-dialog"
        onSubmit={(event) => void form.create(event)}
        aria-label={t('app.newSession')}
      >
        <div className="dialog-heading">
          <div>
            <h2>{t('app.newSession')}</h2>
          </div>
          <button type="button" className="close-button" onClick={onClose} aria-label={t('app.closeDialog')}>
            <X size={16} />
          </button>
        </div>
        <SessionInputSource
          value={form.inputMode}
          setValue={form.setInputMode}
          targetId={form.selectedTarget}
          onOpenSettings={onOpenSettings}
        />
        <label>
          {t('app.target')}
          <select
            value={form.selectedTarget}
            onChange={(event) => form.setSelectedTarget(event.target.value)}
          >
            {form.targets.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          {t('app.mode')}
          <select
            aria-label={t('app.sessionPreset')}
            value={form.presetId}
            onChange={(event) => form.setPreset(event.target.value)}
          >
            {(presets.length ? presets : [{ id: 'free_training', name: t('app.freeTraining') }]).map(
              (item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                </option>
              ),
            )}
          </select>
        </label>
        <label>
          {t('app.sessionName')}
          <input
            value={form.title}
            data-autofocus
            onChange={(event) => form.setTitle(event.target.value)}
            required
            maxLength={80}
          />
        </label>
        <SessionMoreDetails
          setup={form.setup}
          setSetup={form.setSetup}
          metaText={form.metaText}
          setMetaText={form.setMetaText}
          onTarget={form.setSelectedTarget}
        />
        {form.listError !== null && (
          <div className="dialog-error" role="alert" data-testid="list-error">
            {t('app.listsNotLoaded', { message: form.listError })}
          </div>
        )}
        {error && (
          <div className="dialog-error" role="alert" ref={errorRef}>
            {error}
          </div>
        )}
        <div className="dialog-actions">
          <button type="button" className="button button-secondary" onClick={onClose}>
            {t('app.cancel')}
          </button>
          <button className="button button-primary" type="submit" disabled={form.busy}>
            <Plus size={16} /> {t('app.createSession')}
          </button>
        </div>
      </form>
    </div>
  );
}
