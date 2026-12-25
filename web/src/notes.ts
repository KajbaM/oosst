import { useCallback, useEffect } from 'react';
import { errorMessage, requestJson } from './api';
import { hasMessage, t } from './i18n';
import type { WireEvent } from './types';
import { useLatest } from './useLatest';
import { useStateOf } from './useStateOf';

/**
 * Annotations: notes and quick tags on a shot or at a session time
 * (FR-COACH-005, docs/17 §3.9). The station sends each change on the
 * `notes` channel. `GET /api/v1/sessions/{id}/annotations` gives the
 * stored rows in the order of creation.
 */
export interface Annotation {
  id: string;
  session_id: string;
  /** The stored shot row id. */
  shot_id: number | null;
  /** The shot number in the session, as `Shot.number`. */
  shot_number: number | null;
  t_us: number | null;
  author_role: string;
  client_name: string;
  text: string;
  created_utc: string;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function isAnnotation(value: unknown): value is Annotation {
  return (
    isRecord(value) &&
    typeof value.id === 'string' &&
    typeof value.session_id === 'string' &&
    typeof value.text === 'string'
  );
}

/** True for a message of the `notes` channel. */
export function isNoteEvent(event: WireEvent): boolean {
  return event.type.startsWith('annotation.');
}

/**
 * The notes after one `notes` message. A message of another session than
 * `sessionId` does not change the notes.
 */
export function applyNoteEvent(
  notes: Annotation[],
  event: WireEvent,
  sessionId: string | null,
): Annotation[] {
  const data = event.data;
  if (!isRecord(data) || typeof data.id !== 'string' || data.session_id !== sessionId) return notes;
  if (event.type === 'annotation.deleted') return notes.filter((note) => note.id !== data.id);
  if (!isAnnotation(data)) return notes;
  if (event.type === 'annotation.updated') return notes.map((note) => (note.id === data.id ? data : note));
  if (event.type === 'annotation.created' && !notes.some((note) => note.id === data.id))
    return [...notes, data];
  return notes;
}

/** The note texts of each shot, by shot number, in the order of creation. */
export function notesByShot(notes: readonly Annotation[]): Map<number, string[]> {
  const byShot = new Map<number, string[]>();
  for (const note of notes) {
    if (note.shot_number === null) continue;
    byShot.set(note.shot_number, [...(byShot.get(note.shot_number) ?? []), note.text]);
  }
  return byShot;
}

/**
 * The author label of a note: the catalogue word of the stored role and
 * the client name. A role that the catalogue does not have stays as stored.
 */
export function noteAuthor(note: Pick<Annotation, 'author_role' | 'client_name'>): string {
  const key = `coach.notes.role.${note.author_role}`;
  const role = hasMessage(key) ? t(key) : note.author_role;
  return t('coach.notes.author', { role, client: note.client_name });
}

/** The session time of a note as `mm:ss`. */
export function noteTime(tUs: number): string {
  const seconds = Math.floor(tUs / 1_000_000);
  return `${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`;
}

/**
 * The notes of session `sessionId`. The hook reads the stored notes over
 * REST at the start, for a new session and after each new connection
 * (`connection` changes). `receive` applies each `notes` message.
 */
export function useSessionNotes(sessionId: string | null, connection: number) {
  // The notes of another session go at once. A reconnection keeps the
  // notes until the stored rows replace them.
  const [notes, setNotes] = useStateOf<Annotation[]>(sessionId, []);
  const [error, setError] = useStateOf<string | null>(`${sessionId} ${connection}`, null);
  const latest = useLatest({ sessionId, setNotes });
  useEffect(() => {
    if (!sessionId || connection < 0) return;
    let active = true;
    requestJson<unknown>(`/api/v1/sessions/${encodeURIComponent(sessionId)}/annotations`)
      .then((rows) => {
        if (active && Array.isArray(rows)) setNotes(rows.filter(isAnnotation));
      })
      .catch((reason: unknown) => {
        if (active) setError(errorMessage(reason));
      });
    return () => {
      active = false;
    };
  }, [sessionId, connection, setNotes, setError]);
  const receive = useCallback(
    (event: WireEvent) => {
      const { sessionId, setNotes } = latest.current;
      setNotes((current) => applyNoteEvent(current, event, sessionId));
    },
    [latest],
  );
  return { notes, error, receive };
}
