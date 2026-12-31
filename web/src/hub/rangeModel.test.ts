import { describe, expect, it } from 'vitest';
import {
  keepSelection,
  parseRangeAnswer,
  pastedNames,
  rangeBody,
  problems,
  shooterNames,
  type RangeLane,
} from './rangeModel';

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

  it('FR-HUB-008 sends the name of each selected lane that has one', () => {
    const names = new Map([
      ['s-1', 'Ana'],
      ['s-2', '  '],
      ['s-9', 'Bor'],
    ]);
    const preset = { id: 'free_training', name: 'Free' };
    expect(rangeBody('session.new', ['s-1', 's-2'], preset, names).shooters).toEqual({ 's-1': 'Ana' });
    expect(rangeBody('session.new', ['s-2'], preset, names)).not.toHaveProperty('shooters');
    expect(rangeBody('session.start', ['s-1'], preset, names)).not.toHaveProperty('shooters');
  });

  it('FR-HUB-008 shows the typed name until the next session of the lane', () => {
    const lane = (sessionId: string | null, shooterName: string | null): RangeLane => ({
      stationId: 's-1',
      lane: 1,
      name: 'Range 1',
      sessionId,
      shooterName,
      inProgress: false,
    });
    const shown = (state: RangeLane, typed?: string) =>
      shooterNames(
        [state],
        new Map(typed === undefined ? [] : [['s-1', { sessionId: 'a', name: typed }]]),
      ).get('s-1');
    expect(shown(lane(null, null))).toBe('');
    expect(shown(lane('a', 'Ana'))).toBe('Ana');
    expect(shown(lane('a', 'Ana'), 'Bor')).toBe('Bor');
    // The user can remove the name of the last shooter.
    expect(shown(lane('a', 'Ana'), '')).toBe('');
    expect(shown(lane('b', 'Bor'), 'Other')).toBe('Bor');
  });

  it('FR-HUB-017 reads a pasted list of names', () => {
    const lanes = [1, 2, 3, 5].map((lane): RangeLane => ({
      stationId: `s-${lane}`,
      lane,
      name: '',
      sessionId: null,
      shooterName: null,
      inProgress: false,
    }));
    const read = (text: string, from = 0) => {
      const list = pastedNames(text, lanes, lanes[from]);
      return list && { names: [...list.names].map(([lane, name]) => [lane.lane, name]), rest: list.rest };
    };
    // A text of one line is a usual paste, also with the end of line of a spreadsheet cell.
    expect(read('Ana Novak')).toBeNull();
    expect(read('Ana Novak\r\n')).toBeNull();
    // One name in each row: the lanes in order, from the field of the paste.
    expect(read('Ana  Novak\r\nBor Kranjc\r\n', 1)).toEqual({
      names: [
        [2, 'Ana Novak'],
        [3, 'Bor Kranjc'],
      ],
      rest: [],
    });
    // An empty row leaves its lane empty, and a name without a lane is reported.
    expect(read('Ana\n\nEva\nDina\nFran')).toEqual({
      names: [
        [1, 'Ana'],
        [2, ''],
        [3, 'Eva'],
        [5, 'Dina'],
      ],
      rest: ['Fran'],
    });
    // Rows with the lane number, a bib number and two columns for the name.
    expect(read('5\t1023\tNOVAK\tAna\n\n2\t1044\tKRANJC\tBor\n4\t1050\tZUPAN\tEva')).toEqual({
      names: [
        [5, 'NOVAK Ana'],
        [2, 'KRANJC Bor'],
      ],
      rest: ['ZUPAN Eva'],
    });
    // Two lanes with the number 2: the name could go to the wrong lane (FR-HUB-028).
    lanes[2] = { ...lanes[2], lane: 2 };
    expect(read('1\tAna\n2\tBor')).toEqual({ names: [[1, 'Ana']], rest: ['Bor'] });
    // A comma is a part of the name.
    expect(read('Novak, Ana\nKranjc, Bor')?.names[0]).toEqual([1, 'Novak, Ana']);
  });

  it('FR-HUB-005 FR-HUB-023 reads the lane results and the problem of each lane', () => {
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
        {
          station_id: 's-4',
          ok: false,
          status: null,
          error: { code: 'station_timeout', message: 'the station did not answer in time' },
        },
        { ok: true },
      ],
    });
    expect(result).not.toBeNull();
    expect(result?.applied).toBe(1);
    expect(result?.spreadMs).toBeCloseTo(4.2);
    expect(result?.lanes).toHaveLength(4);
    expect(result && [...problems(result)]).toEqual([
      ['s-2', { kind: 'refused', reason: 'No session' }],
      ['s-3', { kind: 'notSent', reason: 'not_paired' }],
      ['s-4', { kind: 'noAnswer', reason: 'the station did not answer in time' }],
    ]);
    expect(parseRangeAnswer({ name: 'x' })).toBeNull();
    expect(parseRangeAnswer({ name: 'session.end', lanes: [], spread_us: null })?.spreadMs).toBeNull();
  });

  it('FR-HUB-005 keeps only listed and paired stations selected', () => {
    expect([...keepSelection(new Set(['s-1', 's-2', 's-9']), ['s-2', 's-1'])].sort()).toEqual(['s-1', 's-2']);
  });
});
