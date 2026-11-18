import { describe, expect, it } from 'vitest';
import { conditionLines, metaRequest, parseConditions, parseTags } from './sessionMeta';

describe('FR-SES-008 session metadata text', () => {
  it('splits tags at commas and drops empty items', () => {
    expect(parseTags(' club, wind ,, ')).toEqual(['club', 'wind']);
    expect(parseTags('')).toEqual([]);
  });

  it('reads one name: value condition on each line', () => {
    expect(parseConditions('location: Range 2\n\ntime: 10:30')).toEqual({
      location: 'Range 2',
      time: '10:30',
    });
    expect(parseConditions('')).toEqual({});
    expect(parseConditions('no name here')).toBeNull();
    expect(parseConditions(': value')).toBeNull();
    expect(conditionLines({ location: 'Range 2' })).toEqual(['location: Range 2']);
  });

  it('builds the session.new fields', () => {
    expect(metaRequest({ notes: ' Calm ', tags: 'a, b', conditions: 'light: good' })).toEqual({
      notes: 'Calm',
      tags: ['a', 'b'],
      conditions: { light: 'good' },
    });
    expect(metaRequest({ notes: '', tags: '', conditions: 'bad' })).toBeNull();
  });
});
