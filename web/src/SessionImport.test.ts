import { describe, expect, it } from 'vitest';
import { conflictDetails } from './SessionImport';

const stored = { title: 'Stored', started_utc: '2026-12-01T10:00:00Z' };
const file = { title: 'File', started_utc: '2026-12-02T10:00:00Z' };

describe('FR-DATA-005 import answers', () => {
  it('fr_data_005_conflict_answer_opens_the_prompt', () => {
    const text = JSON.stringify({
      error: { code: 'conflict', message: 'm', details: { id: 'a', stored, file } },
    });
    expect(conflictDetails(text)).toEqual({ stored, file });
  });

  it('fr_data_005_invalid_state_answer_is_an_error', () => {
    const message = 'The session is active in Live. End the session, then replace it.';
    const text = JSON.stringify({ error: { code: 'invalid_state', message, details: null } });
    expect(conflictDetails(text)).toBeNull();
  });

  it('fr_data_005_answer_that_is_not_json_is_an_error', () => {
    expect(conflictDetails('Bad gateway')).toBeNull();
  });
});
