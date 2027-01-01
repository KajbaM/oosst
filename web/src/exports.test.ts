/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import {
  exportFileName,
  shotsCsv,
  shotsExportInput,
  summaryJson,
  targetSvg,
  traceCsv,
  traceExportInput,
} from './exports';
import type { Shot, Snapshot, Target } from './types';

const shot = (number: number, status: Shot['status'] = 'valid'): Shot => ({
  number,
  t_us: number * 5_000_000,
  x_mm: number,
  y_mm: -number,
  score_int: 10,
  score_tenths: 100 + number,
  inner_ten: false,
  kind: 'match',
  status,
  display_number: status === 'deleted' ? null : number,
  series_index: 1,
  run: 0,
});

const snapshot = {
  session_id: 's-1',
  title: 'Evening, 10 m',
  status: 'ended',
  target_id: 'issf_10m_air_pistol',
  elapsed_us: 30_000_000,
  shooter_id: 'ana',
  discipline_id: '10m_air_pistol',
  shots: [shot(1), shot(2, 'deleted'), shot(3)],
} as unknown as Snapshot;

const target: Target = {
  id: 'issf_10m_air_pistol',
  name: '10 m Air Pistol',
  rings: [{ score: 10, diameter_mm: 11.5 }],
  black: { diameter_mm: 59.5 },
  inner_ten: { reference_diameter_mm: 5 },
  card: { width_mm: 170, height_mm: 170 },
  default_projectile_diameter_mm: 4.5,
};

beforeAll(() => {
  const here = dirname(fileURLToPath(import.meta.url));
  initSync({ module: readFileSync(resolve(here, '../pkg/oosst_wasm_bg.wasm')) });
});

describe('FR-DATA-004 FR-REP-007 History exports', () => {
  it('fr_data_004_file_names_replace_unsafe_characters', () => {
    expect(exportFileName('Evening, 10 m', 'shots_csv')).toBe('Evening__10_m-shots.csv');
    expect(exportFileName('Škofja Loka: 1/2', 'shots_csv')).toBe('Škofja_Loka__1_2-shots.csv');
    expect(exportFileName('  ', 'target_svg')).toBe('session-target.svg');
  });

  it('fr_data_004_input_keeps_numbers_and_drops_flag_metrics', () => {
    const input = shotsExportInput({ snapshot, started_utc: '2026-11-20T18:00:00Z', shooterName: 'Ana' }, [
      { number: 1, metrics: { aiming_time_s: 2.5, release_ok: true, s1_mm_s: null } },
    ]);
    expect(input.session).toMatchObject({ id: 's-1', shooter: 'Ana', discipline: '10m_air_pistol' });
    expect(input.shots[0].metrics).toEqual({ aiming_time_s: 2.5, release_ok: null, s1_mm_s: null });
    expect(input.shots[1]).toMatchObject({ status: 'deleted', display_number: null });
  });

  it('fr_data_004_core_writes_the_shots_csv_and_the_summary', () => {
    const input = shotsExportInput({ snapshot, started_utc: '2026-11-20T18:00:00Z' }, []);
    const lines = shotsCsv(input, false).split('\r\n');
    expect(
      lines[0].startsWith('session_id,date,shooter,discipline,phase,series,number,kind,status,t_s'),
    ).toBe(true);
    expect(lines).toHaveLength(5);
    expect(lines[1]).toContain(',10,10.1,false,false');
    const summary = JSON.parse(summaryJson(input)) as { schema: string; shots: unknown[] };
    expect(summary.schema).toBe('oosst.summary.v1');
    expect(summary.shots).toHaveLength(3);
  });

  it('fr_mod_008_a_target_change_is_not_a_phase_in_the_files', () => {
    const summary = { phases: [{ run: 0 }, { run: 2 }] } as Snapshot['summary'];
    const shots = [shot(1), { ...shot(3), run: 2 }];
    const session = { snapshot: { ...snapshot, shots, summary }, started_utc: '2026-11-20T18:00:00Z' };
    const input = shotsExportInput(session, []);
    const files = JSON.parse(summaryJson(input)) as { shots: { phase: number }[] };
    expect(files.shots.map((item) => item.phase)).toEqual([1, 2]);
    // A session without a summary has only the runs.
    const older = shotsExportInput({ ...session, snapshot: { ...session.snapshot, summary: null } }, []);
    expect(older.shots.map((item) => item.run)).toEqual([0, 2]);
  });

  it('fr_data_004_csv_for_a_spreadsheet_with_a_decimal_comma', () => {
    const csv = shotsCsv(shotsExportInput({ snapshot, started_utc: '2026-11-20T18:00:00Z' }, []), true);
    expect(csv.startsWith('\ufeffsession_id;date;shooter;')).toBe(true);
    expect(csv.split('\r\n')[1]).toContain(';10;10,1;false;false');
  });

  it('fr_data_004_trace_csv_uses_the_shown_shot_number', () => {
    const csv = traceCsv(
      traceExportInput(
        [{ number: 3, t_us: 15_000_000, points: [{ t_us: 14_000_000, x_mm: 1, y_mm: 2 }] }],
        [{ ...shot(3), display_number: 2 }],
      ),
      false,
    );
    expect(csv).toBe('shot,t_s,rel_s,x_mm,y_mm,flags,kind\r\n2,14.000000,-1.000000,1.000,2.000,,match\r\n');
  });

  it('fr_ses_005_svg_and_summary_leave_out_excluded_shots', () => {
    const excluded = [...snapshot.shots, shot(8, 'excluded'), shot(9, 'unscored')];
    const marks = targetSvg(target, excluded).match(/<circle [^>]*r="2.25" fill="#999999"/g) ?? [];
    expect(marks).toHaveLength(2);
  });

  it('fr_data_004_svg_has_one_circle_per_valid_shot', () => {
    const svg = targetSvg(target, snapshot.shots);
    expect(svg).toContain('width="170mm"');
    const marks = svg.match(/<circle [^>]*r="2.25" fill="#999999"/g) ?? [];
    expect(marks).toHaveLength(2);
    // +y of the shot is up: shot 1 at (1, −1) mm is below the centre.
    expect(svg).toContain('cx="86" cy="86" r="2.25"');
  });

  it('fr_mod_008_svg_draws_each_shot_on_its_own_face', () => {
    const rapid = { ...target, id: 'rapid', name: 'Rapid' };
    const faces = [target, rapid].map((face) => ({
      target_id: face.id,
      projectile_mm: face.default_projectile_diameter_mm,
      target: face,
    }));
    const shots = [
      { ...shot(1), target_id: target.id },
      { ...shot(2), target_id: 'rapid' },
    ];
    const svg = targetSvg(target, shots, faces);
    // Two cards of 170 mm with 10 mm between them.
    expect(svg).toContain('width="350mm"');
    const x = [...svg.matchAll(/<circle cx="([\d.]+)"[^>]*r="2.25" fill="#999999"/g)].map((m) =>
      Number(m[1]),
    );
    expect(x).toHaveLength(2);
    expect(x[0]).toBeLessThan(170);
    expect(x[1]).toBeGreaterThan(180);
  });
});
