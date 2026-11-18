import { useEffect, useState, type FormEvent } from 'react';
import { Check, Pencil, Trash2, X } from 'lucide-react';
import { errorMessage, requestJson } from '../api';
import { t } from '../i18n';
import { noteTime, type Annotation } from '../notes';
import { defaultAt } from '../settingsSchema';
import { recordLabel } from '../shotNumbers';
import type { CoachPanelProps, NoteCommand } from './panels';

interface AppSettingsDoc {
  settings: { coach?: { quick_tags?: unknown } };
}

/** The quick tags of `coach.quick_tags`: the station value, else the schema default (A3). */
function useQuickTags(): string[] {
  const [tags, setTags] = useState<string[]>(() => defaultAt<string[]>('coach.quick_tags'));
  useEffect(() => {
    let active = true;
    requestJson<AppSettingsDoc>('/api/v1/settings/app')
      .then((doc) => {
        const value = doc.settings.coach?.quick_tags;
        if (active && Array.isArray(value) && value.every((tag) => typeof tag === 'string')) setTags(value);
      })
      // The default tags stay. The station checks each note again.
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);
  return tags;
}

/**
 * The notes panel (FR-COACH-005, docs/13 §5.2). A quick tag or a free-text
 * note goes on the selected shot of the shot table. With no selected shot,
 * the station gives the note the current session time. Each control sends
 * an `annotation.*` command through the session actor, and each client
 * gets the change on the `notes` channel. A viewer sees the notes only.
 */
export default function NotesPanel({ context, selection }: CoachPanelProps) {
  const { snapshot, notes, noteAccess, onNoteCommand } = context;
  const quickTags = useQuickTags();
  const [text, setText] = useState('');
  const [editing, setEditing] = useState<{ id: string; text: string } | null>(null);
  const [error, setError] = useState('');
  if (!snapshot.session_id) return <p className="coach-empty">{t('coach.notes.needsSession')}</p>;
  const shot = snapshot.shots.find((item) => item.number === selection.shot) ?? null;
  const shotText = (number: number) => recordLabel(snapshot.shots, number, false);

  const run = async (name: NoteCommand, args: Record<string, unknown>, done?: () => void) => {
    setError('');
    try {
      await onNoteCommand(name, args);
      done?.();
    } catch (reason) {
      setError(errorMessage(reason));
    }
  };
  const add = (value: string, done?: () => void) =>
    run(
      'annotation.add',
      shot ? { shot_id: shot.id ?? shot.number - 1, text: value } : { text: value },
      done,
    );
  const saveNote = (event: FormEvent) => {
    event.preventDefault();
    if (text.trim()) void add(text, () => setText(''));
  };
  const saveEdit = (event: FormEvent) => {
    event.preventDefault();
    if (editing?.text.trim()) void run('annotation.edit', editing, () => setEditing(null));
  };
  const anchor = (note: Annotation) =>
    note.shot_number !== null
      ? t('coach.notes.shot', { shot: shotText(note.shot_number) })
      : note.t_us !== null
        ? noteTime(note.t_us)
        : '';

  return (
    <div className="coach-notes">
      {noteAccess.add && (
        <>
          <p className="coach-notes-selection">
            {shot ? (
              <>
                <span>{t('coach.notes.selected', { shot: shotText(shot.number) })}</span>
                <button
                  type="button"
                  className="button button-secondary icon-button"
                  aria-label={t('coach.notes.clearSelection')}
                  title={t('coach.notes.clearSelection')}
                  onClick={() => selection.onSelect(null)}
                >
                  <X size={14} />
                </button>
              </>
            ) : (
              <span className="coach-empty">{t('coach.notes.noSelection')}</span>
            )}
          </p>
          <div className="coach-quick-tags" role="group" aria-label={t('coach.notes.quickTags')}>
            {quickTags.map((tag) => (
              <button
                key={tag}
                type="button"
                className="button button-secondary"
                onClick={() => void add(tag)}
              >
                {tag}
              </button>
            ))}
          </div>
          <form className="coach-note-form" onSubmit={saveNote}>
            <textarea
              aria-label={t('coach.notes.text')}
              rows={2}
              value={text}
              onChange={(event) => setText(event.target.value)}
            />
            <button type="submit" className="button button-primary" disabled={!text.trim()}>
              {t('coach.notes.save')}
            </button>
          </form>
        </>
      )}
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {context.notesError && (
        <p className="form-error" role="alert">
          {t('coach.notes.loadError', { message: context.notesError })}
        </p>
      )}
      {notes.length === 0 ? (
        <p className="coach-empty">{t('coach.notes.empty')}</p>
      ) : (
        <ol className="coach-notes-list" aria-label={t('coach.notes.list')}>
          {notes.map((note) => (
            <li key={note.id} data-note-id={note.id}>
              <span className="coach-note-anchor">{anchor(note)}</span>
              {editing?.id === note.id ? (
                <form className="coach-note-edit" onSubmit={saveEdit}>
                  <input
                    aria-label={t('coach.notes.editText')}
                    value={editing.text}
                    onChange={(event) => setEditing({ id: note.id, text: event.target.value })}
                  />
                  <button
                    type="submit"
                    className="button button-secondary icon-button"
                    aria-label={t('coach.notes.saveEdit')}
                    title={t('coach.notes.saveEdit')}
                    disabled={!editing.text.trim()}
                  >
                    <Check size={14} />
                  </button>
                  <button
                    type="button"
                    className="button button-secondary icon-button"
                    aria-label={t('coach.notes.cancelEdit')}
                    title={t('coach.notes.cancelEdit')}
                    onClick={() => setEditing(null)}
                  >
                    <X size={14} />
                  </button>
                </form>
              ) : (
                <span className="coach-note-text">{note.text}</span>
              )}
              <small className="coach-note-author">
                {t('coach.notes.author', { role: note.author_role, client: note.client_name })}
              </small>
              <span className="coach-note-actions">
                {noteAccess.edit && editing?.id !== note.id && (
                  <button
                    type="button"
                    className="button button-secondary icon-button"
                    aria-label={t('coach.notes.edit', { text: note.text })}
                    title={t('coach.notes.edit', { text: note.text })}
                    onClick={() => setEditing({ id: note.id, text: note.text })}
                  >
                    <Pencil size={13} />
                  </button>
                )}
                {noteAccess.delete && (
                  <button
                    type="button"
                    className="button button-secondary icon-button"
                    aria-label={t('coach.notes.delete', { text: note.text })}
                    title={t('coach.notes.delete', { text: note.text })}
                    onClick={() => void run('annotation.delete', { id: note.id })}
                  >
                    <Trash2 size={13} />
                  </button>
                )}
              </span>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
