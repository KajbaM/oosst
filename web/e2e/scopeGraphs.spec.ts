/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History scope graphs (FR-PAR-005). The history API is
 * mocked, so the test never changes the shared station session.
 */

const TITLE = 'Scope fixture';
/** A session without a shot. */
const EMPTY_TITLE = 'Empty fixture';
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
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    const empty = path.includes('/empty-fixture');
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          ['scope-fixture', TITLE],
          ['empty-fixture', EMPTY_TITLE],
        ].map(([id, title]) => ({
          id,
          title,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          status: 'ended',
          elapsed_us: 30_000_000,
          started_utc: '2026-11-20T10:00:00Z',
          updated_utc: '2026-11-20T10:00:30Z',
          analysis,
        })),
      });
    if (path.endsWith('/metrics'))
      return route.fulfill({ json: { control_ms: 1000, definitions: [], rows: empty ? [] : metricRows } });
    if (path.endsWith('/traces')) {
      const numbers = (url.searchParams.get('shots') ?? '').split(',').map(Number);
      requested.push(`${empty ? EMPTY_TITLE : TITLE}: ${url.searchParams.get('shots')}`);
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
          session_id: empty ? 'empty-fixture' : 'scope-fixture',
          status: 'ended',
          title: empty ? EMPTY_TITLE : TITLE,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: 30_000_000,
          shots: empty ? [] : shots,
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

test('FR-PAR-005 scope graphs show scope-averaged curves', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const graphs = page.getByRole('region', { name: 'Scope graphs' });
  // Distance: the grid −2000 … +500 ms in 10 ms steps.
  await expect(graphs).toHaveAttribute('data-points', '251');
  // The first scope is the result: the match shots without the sighters.
  await expect(graphs.locator('.analysis-charts-caption')).toHaveText('Mean of 5 shots');
  await page
    .getByRole('region', { name: 'Session statistics dashboard' })
    .getByLabel('Scope')
    .selectOption({ label: 'Session' });
  await expect(graphs.locator('.analysis-charts-caption')).toHaveText('Mean of 7 shots');
  const tab = (name: string) => graphs.getByRole('tab', { name, exact: true });
  await tab('Coordination').click();
  await expect(graphs).toHaveAttribute('data-tab', 'coordination');
  await expect(graphs).toHaveAttribute('data-points', '251');
  await tab('Shift').click();
  await expect(graphs).toHaveAttribute('data-points', '111');
  await tab('Speed').click();
  await expect(graphs).toHaveAttribute('data-points', '251');
  await tab('Intervals').click();
  await expect(graphs).toHaveAttribute('data-points', '7');
  await tab('Probability').click();
  await expect(graphs.locator('.analysis-charts-caption')).toContainText('Expected total');
  await expect.poll(async () => Number(await graphs.getAttribute('data-points'))).toBeGreaterThan(0);
  // The legend shows the bar below the pointer.
  await graphs.locator('.u-over').hover();
  await expect(graphs.locator('.u-legend .u-value').first()).toHaveText(/^\d+$/);
  await expect(graphs.locator('.u-legend .u-value').nth(1)).toHaveText(/^\d/);
});

test('NFR-USA-009 the charts of another session do not use the former shots', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  const requested: string[] = [];
  await mockHistory(page, requested);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const graphs = page.getByRole('region', { name: 'Scope graphs' });
  await expect(graphs).toHaveAttribute('data-points', '251');
  await page.getByRole('button', { name: new RegExp(EMPTY_TITLE) }).click();
  await expect(graphs).toHaveAttribute('data-points', '0');
  expect(requested.filter((request) => request.startsWith(EMPTY_TITLE))).toEqual([]);
});

test('NFR-REL-018 the History pictures come back after a loss of the canvas', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await expect(page.getByRole('region', { name: 'Scope graphs' })).toHaveAttribute('data-points', '251');
  // The trace of the shot comes after the graphs and changes the target.
  const target = page.locator('canvas.target-canvas').first();
  await expect(target).not.toHaveAttribute('data-trace-shot-us', '');
  const pictures = () =>
    page
      .locator('canvas')
      .evaluateAll((all) => all.map((canvas) => (canvas as HTMLCanvasElement).toDataURL()));
  // The pictures do not change by themselves.
  let before = await pictures();
  await expect
    .poll(async () => {
      const last = before;
      before = await pictures();
      return JSON.stringify(last) === JSON.stringify(before);
    })
    .toBe(true);
  expect(before.length).toBeGreaterThan(3);
  // A browser gives each canvas back empty and sends the event.
  await page.locator('canvas').evaluateAll((all) => {
    for (const canvas of all as HTMLCanvasElement[]) canvas.width = Number(canvas.width);
    all[0].dispatchEvent(new Event('contextrestored'));
  });
  await expect
    .poll(async () => (await pictures()).filter((picture, index) => picture !== before[index]).length)
    .toBe(0);
});

test('FR-UI-006 the trend chart changes its colours with the theme', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await mockHistory(page, []);
  await page.goto('/');
  const open = async () => {
    await page.getByRole('tab', { name: 'History' }).click();
    await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  };
  await open();
  const chart = page.getByRole('region', { name: 'Session statistics dashboard' }).locator('canvas').first();
  const picture = () => chart.evaluate((canvas) => (canvas as HTMLCanvasElement).toDataURL());
  await page.getByLabel('Theme').selectOption('light');
  await page.getByRole('tab', { name: 'Live' }).click();
  await open();
  const light = await picture();
  await page.getByLabel('Theme').selectOption('dark');
  await expect.poll(picture).not.toBe(light);
  await page.getByLabel('Theme').selectOption('light');
  await expect.poll(picture).toBe(light);
});
