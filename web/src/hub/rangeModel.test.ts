import { describe, expect, it } from 'vitest';
import { keepSelection, parseRangeAnswer, rangeBody, refusals } from './rangeModel';

describe('FR-HUB-005 range command model', () => {
  it('FR-HUB-005 builds the body of a new session with the preset and the camera input', () => {
    expect(rangeBody('session.new', ['s-1', 's-2'], { id: 'issf_10m_ap_qualification', name: 'AP' })).toEqual(
      {
        station_ids: ['s-1', 's-2'],
        name: 'session.new',
        args: { title: 'AP', preset: 'issf_10m_ap_qualification', input_mode: 'camera' },
      },
    );
    expect(rangeBody('session.start', ['s-1'], null)).toEqual({
      station_ids: ['s-1'],
      name: 'session.start',
    });
  });

  it('FR-HUB-005 reads the lane results and keeps the reason of a refusal', () => {
    const result = parseRangeAnswer({
      name: 'session.start',
      applied: 1,
      spread_us: 4200,
      lanes: [
        { station_id: 's-1', ok: true, status: 200, sent_us: 10, answered_us: 4210 },
        {
          station_id: 's-2',
          ok: false,
          status: 409,
          error: { code: 'invalid_state', message: 'No session' },
        },
        { station_id: 's-3', ok: false, status: null, error: { code: 'not_paired', message: '' } },
        { ok: true },
      ],
    });
    expect(result).not.toBeNull();
    expect(result?.applied).toBe(1);
    expect(result?.spreadMs).toBeCloseTo(4.2);
    expect(result?.lanes).toHaveLength(3);
    expect(result && [...refusals(result)]).toEqual([
      ['s-2', 'No session'],
      ['s-3', 'not_paired'],
    ]);
    expect(parseRangeAnswer({ name: 'x' })).toBeNull();
    expect(parseRangeAnswer({ name: 'session.end', lanes: [], spread_us: null })?.spreadMs).toBeNull();
  });

  it('FR-HUB-005 keeps only listed and paired stations selected', () => {
    expect([...keepSelection(new Set(['s-1', 's-2', 's-9']), ['s-2', 's-1'])].sort()).toEqual(['s-1', 's-2']);
  });
});
