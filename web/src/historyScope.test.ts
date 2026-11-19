import { describe, expect, it } from 'vitest';
import { EMPTY_SCOPE, isHistoryScope, localDay, matchesScope, scopeOptions } from './historyScope';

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
    });
  });

  it('fr_rep_001_stored_scope_is_validated', () => {
    expect(isHistoryScope(EMPTY_SCOPE)).toBe(true);
    expect(isHistoryScope({ ...EMPTY_SCOPE, from: '1 Nov' })).toBe(false);
    expect(isHistoryScope({ discipline: '' })).toBe(false);
  });
});
