import { describe, expect, it } from 'vitest';
import {
  EMPTY_SCOPE,
  isHistoryScope,
  localDay,
  matchesScope,
  matchesSearch,
  scopeOptions,
} from './historyScope';

const session = (discipline: string | null, preset: string | null, started: string, name?: string) => ({
  discipline_id: discipline,
  preset_id: preset,
  preset_name: name ?? preset,
  started_utc: started,
});

describe('FR-REP-001 History scope filters', () => {
  const pistol = session('10m_air_pistol', 'free_training', '2026-11-01T12:00:00Z', 'Free training');
  const rifle = session('10m_air_rifle', 'issf_10m_ar_qualification', '2026-11-10T12:00:00Z');
  const old = session(null, null, '2026-10-20T12:00:00Z');

  it('fr_rep_001_empty_scope_shows_every_session', () => {
    for (const item of [pistol, rifle, old]) expect(matchesScope(item, EMPTY_SCOPE)).toBe(true);
  });

  it('fr_rep_001_discipline_and_mode_filter_the_list', () => {
    const scope = { ...EMPTY_SCOPE, discipline: '10m_air_pistol' };
    expect([pistol, rifle, old].filter((item) => matchesScope(item, scope))).toEqual([pistol]);
    const mode = { ...EMPTY_SCOPE, mode: 'issf_10m_ar_qualification' };
    expect([pistol, rifle, old].filter((item) => matchesScope(item, mode))).toEqual([rifle]);
  });

  it('fr_rep_001_date_range_includes_both_ends', () => {
    const day = localDay('2026-11-01T12:00:00Z');
    expect(matchesScope(pistol, { ...EMPTY_SCOPE, from: day, to: day })).toBe(true);
    expect(matchesScope(pistol, { ...EMPTY_SCOPE, from: localDay('2026-11-02T12:00:00Z') })).toBe(false);
    expect(matchesScope(rifle, { ...EMPTY_SCOPE, to: localDay('2026-11-09T12:00:00Z') })).toBe(false);
  });

  it('fr_rep_001_the_search_finds_the_shown_text', () => {
    const texts = ['Morning', 'issf_10m_air_pistol', 'camera', undefined, null, 'Lane 3', 'Žiga'];
    // The list shows the target id with spaces.
    for (const search of [
      '',
      ' ',
      'issf 10m air pistol',
      'issf_10m',
      'PISTOL morning',
      'lane 3',
      'žiga',
      'ziga',
      'ŽIGA',
    ])
      expect(matchesSearch(search, texts), search).toBe(true);
    for (const search of ['rifle', 'morning rifle', 'undefined', 'null'])
      expect(matchesSearch(search, texts), search).toBe(false);
  });

  it('fr_rep_001_options_come_from_the_sessions', () => {
    const names = new Map([['10m_air_pistol', '10 m Air Pistol']]);
    expect(scopeOptions([rifle, pistol, old, pistol], names)).toEqual({
      disciplines: [
        { id: '10m_air_pistol', label: '10 m Air Pistol' },
        { id: '10m_air_rifle', label: '10m_air_rifle' },
      ],
      modes: [
        { id: 'free_training', label: 'Free training' },
        { id: 'issf_10m_ar_qualification', label: 'issf_10m_ar_qualification' },
      ],
      shooters: [],
    });
  });

  it('fr_rep_001_stored_scope_is_validated', () => {
    expect(isHistoryScope(EMPTY_SCOPE)).toBe(true);
    expect(isHistoryScope({ ...EMPTY_SCOPE, from: '1 Nov' })).toBe(false);
    expect(isHistoryScope({ discipline: '' })).toBe(false);
  });
});

describe('FR-HIST-001 shooter filter', () => {
  const sessions = [
    { shooter_id: 'ana', discipline_id: 'ap10', preset_id: null, started_utc: '2026-11-02T10:00:00Z' },
    { shooter_id: 'bor', discipline_id: 'ap10', preset_id: null, started_utc: '2026-11-03T10:00:00Z' },
    { shooter_id: null, discipline_id: 'ar10', preset_id: null, started_utc: '2026-11-04T10:00:00Z' },
  ];
  it('fr_hist_001_shooter_filters_the_list', () => {
    const scope = { ...EMPTY_SCOPE, shooter: 'ana' };
    expect(sessions.filter((session) => matchesScope(session, scope)).map((s) => s.shooter_id)).toEqual([
      'ana',
    ]);
    expect(sessions.filter((session) => matchesScope(session, { ...scope, discipline: 'ar10' }))).toEqual([]);
  });
  it('fr_hist_001_shooter_options_and_old_values', () => {
    const options = scopeOptions(sessions, new Map(), new Map([['ana', 'Ana']]));
    expect(options.shooters).toEqual([
      { id: 'ana', label: 'Ana' },
      { id: 'bor', label: 'bor' },
    ]);
    // A selected value without a session stays a choice, so the list never shows "All" with a filter.
    const scope = { ...EMPTY_SCOPE, shooter: 'cid', discipline: 'ar50', mode: 'drill' };
    const kept = scopeOptions(sessions, new Map([['ar50', '50 m Rifle']]), new Map([['cid', 'Cid']]), scope);
    expect(kept.shooters).toContainEqual({ id: 'cid', label: 'Cid' });
    expect(kept.disciplines).toContainEqual({ id: 'ar50', label: '50 m Rifle' });
    expect(kept.modes).toEqual([{ id: 'drill', label: 'drill' }]);
    // A value stored before the shooter filter existed still decodes.
    expect(isHistoryScope({ discipline: '', mode: '', from: '', to: '' })).toBe(true);
    expect(isHistoryScope({ discipline: '', mode: '', from: '', to: '', shooter: 7 })).toBe(false);
  });
});
