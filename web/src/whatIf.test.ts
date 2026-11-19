import { describe, expect, it } from 'vitest';
import { decisionChanged, parseWhatIf, whatIfFields, whatIfPatch } from './whatIf';

describe('FR-SHOT-012 what-if', () => {
  it('fr_shot_012_what_if_fields_come_from_the_settings_schema', () => {
    const fields = whatIfFields();
    expect(fields.map((field) => field.key)).toEqual(['max_rise_ms', 'rel_margin_db', 'fingerprint_min']);
    const margin = fields.find((field) => field.key === 'rel_margin_db');
    expect(margin).toMatchObject({ min: 0, max: 40, defaultValue: 12, unit: 'dB' });
  });

  it('fr_shot_012_what_if_rows_and_patch', () => {
    const rows = parseWhatIf({
      events: [
        {
          id: 1,
          t_us: 1_000,
          level_dbfs: -24,
          promoted: false,
          reevaluated: true,
          old: { decision: 'rejected', reason: 'relative_level' },
          new: { decision: 'accepted', reason: null, detail: 'Shot accepted' },
        },
        {
          id: 2,
          t_us: 2_000,
          level_dbfs: null,
          reevaluated: false,
          old: { decision: 'rejected', reason: 'not_aiming' },
          new: null,
        },
        { id: 3, t_us: 3_000, old: { decision: 'unknown' } },
        'not a row',
      ],
    });
    expect(rows.map((row) => row.id)).toEqual([2, 1]);
    expect(rows[1].new).toEqual({ decision: 'accepted', reason: null, detail: 'Shot accepted' });
    expect(rows[0].new).toBeNull();
    expect(rows.map(decisionChanged)).toEqual([false, true]);
    expect(parseWhatIf(null)).toEqual([]);

    const current = { rel_margin_db: 12, max_rise_ms: 3, preset: 'standard' };
    expect(whatIfPatch({ rel_margin_db: 12, max_rise_ms: 3 }, current)).toEqual({});
    expect(whatIfPatch({ rel_margin_db: 20, max_rise_ms: 3 }, current)).toEqual({
      audio: { rel_margin_db: 20, preset: 'custom' },
    });
  });
});
