/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * Compare with model and shot delay (FR-PAR-006, FR-PAR-014). The history API is
 * mocked, so the test never changes the shared station session.
 */

const TITLE = 'Model fixture';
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
  // FR-SHOT-015: the sighters are dry shots, the match shots are live.
  fire_mode: number <= 2 ? 'dry' : 'air',
}));
const metricRows = shots.map((shot) => ({
  number: shot.number,
  metrics: {
    aiming_time_s: shot.number,
    s1_mm_s: 10 + shot.number,
    interval_s: shot.number === 1 ? null : 5,
  },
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
      seq: t + beforeMs + 1,
    });
  }
  return { number, t_us: shot.t_us, x_mm: shot.x_mm, y_mm: shot.y_mm, points };
}

async function mockHistory(page: Page, requested: string[]) {
  await page.route(/\/api\/v1\/sessions\/model-fixture\/shot-delay$/, (route) => {
    requested.push(`delay:${route.request().postData()}`);
    return route.fulfill({ json: { delay_us: 20000, moved: [1], skipped: [], recompute: {} } });
  });
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'model-fixture',
            title: TITLE,
            target_id: 'issf_10m_air_pistol',
            input_mode: 'simulator',
            status: 'ended',
            elapsed_us: 30_000_000,
            started_utc: '2026-11-20T10:00:00Z',
            updated_utc: '2026-11-20T10:00:30Z',
            analysis,
          },
          {
            id: 'best-session',
            title: 'Best qualification',
            target_id: 'issf_10m_air_pistol',
            input_mode: 'simulator',
            status: 'ended',
            elapsed_us: 30_000_000,
            started_utc: '2026-11-19T10:00:00Z',
            updated_utc: '2026-11-19T10:00:30Z',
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
          session_id: path.includes('best-session') ? 'best-session' : 'model-fixture',
          status: 'ended',
          title: path.includes('best-session') ? 'Best qualification' : TITLE,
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

test('FR-PAR-006 FR-PAR-014 model overlay and shot delay', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  const requested: string[] = [];
  await mockHistory(page, requested);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const graphs = page.getByRole('region', { name: 'Scope graphs' });
  await expect(graphs).toHaveAttribute('data-points', '251');
  await expect(graphs).toHaveAttribute('data-series', '3');
  // The model adds a dashed series to Distance, Coordination, Shift and Speed.
  await graphs.getByLabel('Model').selectOption({ label: 'Best qualification' });
  await expect(graphs).toHaveAttribute('data-model', 'loaded');
  await expect(graphs).toHaveAttribute('data-series', '4');
  const tab = (name: string) => graphs.getByRole('tab', { name, exact: true });
  for (const [name, series] of [
    ['Coordination', '3'],
    ['Shift', '2'],
    ['Speed', '2'],
    ['Intervals', '2'],
  ] as const) {
    await tab(name).click();
    await expect(graphs).toHaveAttribute('data-series', series);
  }
  await graphs.getByLabel('Model').selectOption({ label: 'None' });
  await expect(graphs).toHaveAttribute('data-model', '');

  // Shot delay of the stored session (owner).
  // FR-PAR-014 "History control": one delay input for each fire kind of the session.
  await expect(page.getByLabel('Shot delay of dry shots (µs)')).toHaveValue('0');
  const delay = page.getByLabel('Shot delay of live shots (µs)');
  await delay.fill('20000');
  // The button beside the live input applies the live delay.
  const live = page.locator('.shot-delay-control').filter({ has: delay });
  await live.getByRole('button', { name: 'Apply delay' }).click();
  await expect
    .poll(() => requested.find((item) => item.startsWith('delay:')))
    .toBe('delay:{"delay_us":20000,"fire_kind":"live"}');
  // FR-PAR-014 "Skipped shot and the next change": the result of the change.
  await expect(page.getByText('Shot delay applied: 1 shots moved, 0 shots not moved')).toBeVisible();
});
