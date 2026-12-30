import { describe, expect, it } from 'vitest';
import { hasMessage } from './i18n';
import { inputText, statusText } from './sessionWords';

describe('FR-REP-013 texts of a session', () => {
  it('fr_rep_013_each_word_of_the_station_has_a_text', () => {
    for (const status of ['idle', 'created', 'running', 'paused', 'ended', 'recovered', 'unreadable'])
      expect(hasMessage(`session.status.${status}`), status).toBe(true);
    for (const input of ['camera', 'simulator'])
      expect(hasMessage(`session.input.${input}`), input).toBe(true);
    expect(statusText('unreadable')).toBe('cannot be read');
  });

  it('fr_rep_013_an_unknown_word_shows_as_it_is', () => {
    expect(statusText('later_status')).toBe('later_status');
    expect(inputText('later_input')).toBe('later_input');
  });
});
