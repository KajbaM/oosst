import { useState, type Dispatch, type SetStateAction } from 'react';
import { t } from './i18n';
import type { SessionMetaText } from './sessionMeta';
import SessionSetupFields, { type SessionSetup } from './SessionSetupFields';
import { boolCodec, useViewSetting } from './viewSettings';

/**
 * The optional fields of the New session dialog (FR-SES-001, docs/13 §4):
 * shooter, equipment profile, discipline, notes, tags and conditions. They
 * are closed until the user opens them, and this browser keeps the state.
 * A shooter or a discipline of the last session opens them, so that the
 * user sees who the session belongs to.
 */
export default function SessionMoreDetails({
  setup,
  setSetup,
  metaText,
  setMetaText,
  onTarget,
}: {
  setup: SessionSetup;
  setSetup: Dispatch<SetStateAction<SessionSetup>>;
  metaText: SessionMetaText;
  setMetaText: (value: SessionMetaText) => void;
  /** Sets the session target to the target of the selected discipline. */
  onTarget: (targetId: string) => void;
}) {
  const [kept, setKept] = useViewSetting('live', 'session_details', boolCodec, false);
  const [open, setOpen] = useState(kept || Boolean(setup.shooterId || setup.disciplineId));
  const [error, setError] = useState('');
  return (
    <>
      <details
        className="session-more"
        open={open}
        onToggle={(event) => {
          if (event.currentTarget.open === open) return;
          setOpen(event.currentTarget.open);
          setKept(event.currentTarget.open);
        }}
      >
        <summary>{t('session.moreDetails')}</summary>
        <SessionSetupFields value={setup} setValue={setSetup} onTarget={onTarget} onError={setError} />
        <label>
          {t('session.notes')}
          <textarea
            value={metaText.notes}
            onChange={(event) => setMetaText({ ...metaText, notes: event.target.value })}
            rows={2}
          />
        </label>
        <label>
          {t('session.tags')}
          <input
            value={metaText.tags}
            placeholder={t('session.tagsHint')}
            onChange={(event) => setMetaText({ ...metaText, tags: event.target.value })}
          />
        </label>
        <label>
          {t('session.conditions')}
          <textarea
            value={metaText.conditions}
            placeholder={t('session.conditionsHint')}
            onChange={(event) => setMetaText({ ...metaText, conditions: event.target.value })}
            rows={2}
          />
        </label>
      </details>
      {error && (
        <div className="dialog-error" role="alert">
          {error}
        </div>
      )}
    </>
  );
}
