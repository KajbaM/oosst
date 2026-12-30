import { describe, expect, it } from 'vitest';
import { applyNoteEvent, noteAuthor, notesByShot, type Annotation } from './notes';
import { sessionClock } from './sessionWords';

const note = (id: string, shot_number: number | null, text: string, session_id = 's1'): Annotation => ({
  id,
  session_id,
  shot_id: shot_number,
  shot_number,
  t_us: shot_number === null ? 7_000_000 : null,
  author_role: 'coach',
  client_name: 'Tablet',
  text,
  created_utc: '2026-11-18T10:00:00Z',
});

describe('FR-COACH-005 notes', () => {
  it('fr_coach_005_notes_channel_changes_the_notes', () => {
    const event = (type: string, data: object) => ({ type, ch: 'notes', data });
    let notes = applyNoteEvent([], event('annotation.created', note('a', 2, 'flinch')), 's1');
    notes = applyNoteEvent(notes, event('annotation.created', note('b', null, 'late')), 's1');
    // A repeated message and a message of another session change nothing.
    notes = applyNoteEvent(notes, event('annotation.created', note('a', 2, 'flinch')), 's1');
    notes = applyNoteEvent(notes, event('annotation.created', note('c', 1, 'other', 's2')), 's1');
    expect(notes.map((item) => item.id)).toEqual(['a', 'b']);
    notes = applyNoteEvent(notes, event('annotation.updated', note('a', 2, 'flinch on release')), 's1');
    expect(notes[0].text).toBe('flinch on release');
    notes = applyNoteEvent(notes, event('annotation.deleted', { id: 'b', session_id: 's1' }), 's1');
    expect(notes.map((item) => item.id)).toEqual(['a']);
  });

  it('fr_coach_005_notes_by_shot_and_time', () => {
    const byShot = notesByShot([note('a', 2, 'flinch'), note('b', null, 'late'), note('c', 2, 'trigger')]);
    expect([...byShot]).toEqual([[2, ['flinch', 'trigger']]]);
    expect(sessionClock(7_900_000)).toBe('00:07');
    expect(sessionClock(75_000_000)).toBe('01:15');
  });

  it('fr_coach_005_author_role_comes_from_the_catalogue', () => {
    expect(noteAuthor({ author_role: 'shooter', client_name: 'Lane C' })).toBe('Shooter · Lane C');
    expect(noteAuthor({ author_role: 'coach', client_name: 'Tablet' })).toBe('Coach · Tablet');
    expect(noteAuthor({ author_role: 'viewer', client_name: 'Phone' })).toBe('Viewer · Phone');
    // A role that the catalogue does not have stays as stored.
    expect(noteAuthor({ author_role: 'judge', client_name: 'Desk' })).toBe('judge · Desk');
  });
});
