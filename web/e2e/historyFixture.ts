import { expect, type Page } from '@playwright/test';

/**
 * A saved session with 127 shots in 13 series and the decimal total 1219.4,
 * served through a mocked history API (FR-PAR-007, FR-UI-009). The tests
 * that use it never change the shared station library.
 */

export const FIXTURE_TITLE = 'Control style fixture';
export const FIXTURE_SHOTS = 127;
export const FIXTURE_TOTAL_TEXT = '1219.4';

/** Decimal scores from 8.6 to 10.6; the last shot makes the total 1219.4. */
function scoreTenths(index: number): number {
  return 86 + ((index * 37) % 21) + (index === FIXTURE_SHOTS - 1 ? 12 : 0);
}

const shots = Array.from({ length: FIXTURE_SHOTS }, (_, index) => {
  const tenths = scoreTenths(index);
  const radius = (109 - tenths) * 0.8;
  const angle = index * 2.4;
  return {
    id: index,
    number: index + 1,
    t_us: (index + 1) * 40_000_000,
    x_mm: Math.round(radius * Math.cos(angle) * 100) / 100,
    y_mm: Math.round(radius * Math.sin(angle) * 100) / 100,
    score_int: Math.floor(tenths / 10),
    score_tenths: tenths,
    inner_ten: tenths >= 104,
    kind: 'match',
    status: 'valid',
    display_number: index + 1,
    series_index: Math.floor(index / 10) + 1,
    run: 0,
  };
});

const totalTenths = shots.reduce((sum, shot) => sum + shot.score_tenths, 0);
if (totalTenths !== 12194) throw new Error(`fixture total ${totalTenths}`);

/** The same total in whole points (FR-SCO-010). */
export const FIXTURE_TOTAL_INT = shots.reduce((sum, shot) => sum + shot.score_int, 0);

const analysis = {
  shots: FIXTURE_SHOTS,
  total_int: FIXTURE_TOTAL_INT,
  total_tenths: totalTenths,
  average_tenths: Math.round(totalTenths / FIXTURE_SHOTS),
  inner_tens: shots.filter((shot) => shot.inner_ten).length,
  r50_mm: null,
  sd_x_mm: null,
  sd_y_mm: null,
  sd_radial_mm: null,
  score_sd_tenths: null,
  mpi_x_mm: null,
  mpi_y_mm: null,
  extreme_spread_mm: null,
  mean_radius_mm: null,
  series_tenths: [],
};

const totals = {
  shots: FIXTURE_SHOTS,
  total_int: analysis.total_int,
  total_tenths: totalTenths,
  inner_tens: analysis.inner_tens,
  out_of_window: 0,
};
const summary = {
  by_kind: { match: totals },
  phases: [{ run: 0, phase_index: 0, label: 'Match', by_kind: { match: totals } }],
  series: [],
  deleted_shots: 0,
  unscored_shots: 0,
  out_of_window_shots: 0,
  rejected: {},
  active_us: 0,
  paused_us: 0,
  issf_conform: true,
  nonconformities: [],
};

const started = '2026-11-11T10:00:00Z';
const updated = '2026-11-11T11:25:00Z';
const elapsedUs = (FIXTURE_SHOTS + 1) * 40_000_000;

/** Serves the fixture session through the history API. */
export async function mockFixtureSession(page: Page): Promise<void> {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'control-style-fixture',
            title: FIXTURE_TITLE,
            target_id: 'issf_10m_air_pistol',
            input_mode: 'simulator',
            status: 'ended',
            elapsed_us: elapsedUs,
            started_utc: started,
            updated_utc: updated,
            analysis,
          },
        ],
      });
    if (path.endsWith('/metrics'))
      return route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } });
    const shotPath = /\/shots\/(\d+)$/.exec(path);
    if (shotPath) {
      const shot = shots.find((item) => item.number === Number(shotPath[1]));
      if (!shot) return route.fulfill({ status: 404, json: { error: 'not found' } });
      return route.fulfill({
        json: {
          shot,
          points: Array.from({ length: 200 }, (_, index) => ({
            t_us: shot.t_us - 1_500_000 + index * 10_000,
            seq: index + 1,
            x_mm: shot.x_mm + Math.sin(index * 0.1) * 4,
            y_mm: shot.y_mm + Math.cos(index * 0.1) * 4,
            break_before: false,
          })),
          complete: true,
          metrics: {},
          timeline: [],
          shift: [],
          analysis: {
            samples: 200,
            distance_mm: 1,
            pre_shot_coverage_pct: 100,
            raw_path_1s_mm: 10,
            raw_speed_1s_mm_s: 10,
            average_aim_x_mm: 0,
            average_aim_y_mm: 0,
            release_deviation_mm: 0,
          },
        },
      });
    }
    return route.fulfill({
      json: {
        snapshot: {
          session_id: 'control-style-fixture',
          status: 'ended',
          title: FIXTURE_TITLE,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: elapsedUs,
          shots,
          summary,
        },
        target,
        analysis,
        started_utc: started,
        updated_utc: updated,
        timing: {
          duration_s: (FIXTURE_SHOTS - 1) * 40,
          average_interval_s: 40,
          interval_sd_s: 0,
          interval_stability_pct: 100,
          intervals_s: [],
        },
      },
    });
  });
}

/** Opens the fixture session in History. */
export async function openFixtureSession(page: Page): Promise<void> {
  await mockFixtureSession(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(FIXTURE_TITLE) }).click();
  await expect(page.getByRole('heading', { name: FIXTURE_TITLE, exact: true })).toBeVisible();
}
