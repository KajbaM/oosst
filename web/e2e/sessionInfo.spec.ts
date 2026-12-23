/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History session info panel (FR-PAR-007, FR-MET-005, FR-MET-007). The history API is
 * mocked, so the test never changes the shared station session.
 */

const TITLE = 'Info fixture';
/** Five records; record 3 is deleted. */
const shots = [1, 2, 3, 4, 5, 6, 7].map((number) => ({
  id: number - 1,
  number,
  t_us: number * 5_000_000,
  x_mm: number - 4,
  y_mm: 0,
  score_int: 10,
  score_tenths: 100 + number,
  inner_ten: number >= 5,
  kind: number <= 2 ? 'sighter' : 'match',
  status: 'valid',
  display_number: number <= 2 ? number : number - 2,
  series_index: number <= 2 ? 1 : number <= 5 ? 1 : 2,
  run: number <= 2 ? 0 : 1,
}));
const metricRows = shots.map((shot) => ({
  number: shot.number,
  metrics: { aiming_time_s: shot.number, s1_mm_s: 10 },
}));
const analysis = {
  shots: 4,
  total_int: 36,
  total_tenths: 380,
  average_tenths: 95,
  inner_tens: 0,
  series_tenths: [],
};

function trace(number: number, beforeMs: number, afterMs: number) {
  const shot = shots.find((item) => item.number === number)!;
  const points = [];
  for (let t = -beforeMs; t <= afterMs; t += 10) {
    const angle = (t / 1000) * 2 * Math.PI;
    points.push({
      t_us: shot.t_us + t * 1000,
      x_mm: shot.x_mm + Math.cos(angle) * 3,
      y_mm: shot.y_mm + Math.sin(angle) * 3,
      break_before: t === -beforeMs,
    });
  }
  return { number, t_us: shot.t_us, x_mm: shot.x_mm, y_mm: shot.y_mm, points };
}

async function mockHistory(page: Page, requested: string[]) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'info-fixture',
            title: TITLE,
            target_id: 'issf_10m_air_pistol',
            input_mode: 'simulator',
            status: 'ended',
            elapsed_us: 30_000_000,
            started_utc: '2026-11-20T10:00:00Z',
            updated_utc: '2026-11-20T10:00:30Z',
            analysis,
          },
        ],
      });
    if (path.endsWith('/metrics'))
      return route.fulfill({ json: { control_ms: 1000, definitions: [], rows: metricRows } });
    if (path.endsWith('/traces')) {
      const numbers = (url.searchParams.get('shots') ?? '').split(',').map(Number);
      requested.push(url.searchParams.get('shots') ?? '');
      const before = Number(url.searchParams.get('before_ms'));
      const after = Number(url.searchParams.get('after_ms'));
      return route.fulfill({ json: { traces: numbers.map((number) => trace(number, before, after)) } });
    }
    const shotPath = /\/shots\/(\d+)$/.exec(path);
    if (shotPath) {
      const shot = shots.find((item) => item.number === Number(shotPath[1]))!;
      return route.fulfill({
        json: {
          shot,
          points: trace(shot.number, 1500, 500).points.map((point, index) => ({ ...point, seq: index + 1 })),
          complete: true,
          metrics: {},
          timeline: [],
          shift: [],
          audio: null,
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
          session_id: 'info-fixture',
          status: 'ended',
          title: TITLE,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: 30_000_000,
          shots,
        },
        target,
        analysis,
        started_utc: '2026-11-20T10:00:00Z',
        updated_utc: '2026-11-20T10:00:30Z',
        timing: {
          duration_s: 20,
          average_interval_s: null,
          interval_sd_s: null,
          interval_stability_pct: null,
          intervals_s: [],
        },
      },
    });
  });
}

test('FR-PAR-007 FR-MET-005 FR-MET-007 session info panel scopes and metric trend', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const panel = page.getByRole('region', { name: 'Session statistics dashboard' });
  const info = panel.getByRole('definition').locator('xpath=..');
  const field = (key: string) => panel.locator(`.stats-info [data-info="${key}"] dd`);
  // The first scope is the result: the match shots without the sighters.
  await expect(field('n')).toHaveText('5');
  await panel.getByLabel('Scope').selectOption({ label: 'Session' });
  await expect(field('n')).toHaveText('7');
  for (const key of ['mpi_off', 'es', 'mr', 'r50', 'sd', 'mec', 'ef_shots', 'duration', 'interval_stability'])
    await expect(field(key)).not.toHaveText('');
  expect(await info.count()).toBeGreaterThan(10);

  // Series and phase scopes.
  const scope = panel.getByLabel('Scope');
  await scope.selectOption({ label: 'Phase 2, Match series 2' });
  await expect(field('n')).toHaveText('2');
  await scope.selectOption({ label: 'Phase 1' });
  await expect(field('n')).toHaveText('2');
  await scope.selectOption({ label: 'Session' });
  await expect(field('n')).toHaveText('7');

  // The phase table: one row per run.
  const phases = panel.getByRole('table', { name: 'Phase statistics' });
  await expect(phases.locator('tbody tr')).toHaveCount(2);

  // The trend of a metric.
  const trend = panel.getByRole('figure', { name: 'Score trend' });
  await panel.getByLabel('Trend value').selectOption('aiming_time_s');
  await expect(trend).toHaveAttribute('data-trend-points', '7');
  await expect(trend).toContainText('1st half 2.00 · 2nd half 6.00');
});
