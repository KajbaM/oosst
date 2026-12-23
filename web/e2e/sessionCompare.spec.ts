/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History session comparison (FR-HIST-005). The history API is mocked, so
 * the test never changes the shared station session.
 */

const sessionsById = {
  'compare-a': { title: 'Compare fixture A', offset: 100 },
  'compare-b': { title: 'Compare fixture B', offset: 90 },
} as const;
type Id = keyof typeof sessionsById;

/** Session B also has shots that are not in its result (FR-SCO-005). */
const OTHER_SHOTS: Record<number, { kind?: string; status?: string }> = {
  6: { status: 'deleted' },
  7: { status: 'excluded' },
  8: { kind: 'sighter' },
};

const shotsFor = (id: Id) =>
  [1, 2, 3, 4, 5, ...(id === 'compare-b' ? [6, 7, 8] : [])].map((number) => ({
    id: number - 1,
    number,
    t_us: number * 5_000_000,
    x_mm: number - 3,
    y_mm: 0,
    score_int: Math.floor((sessionsById[id].offset + number) / 10),
    score_tenths: sessionsById[id].offset + number,
    inner_ten: false,
    kind: 'match',
    status: 'valid',
    display_number: number,
    series_index: 1,
    run: 1,
    ...OTHER_SHOTS[number],
  }));
const analysis = {
  shots: 5,
  total_int: 50,
  total_tenths: 515,
  average_tenths: 103,
  inner_tens: 0,
  series_tenths: [],
};

function trace(id: Id, number: number, beforeMs: number, afterMs: number) {
  const shot = shotsFor(id).find((item) => item.number === number)!;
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

async function mockHistory(page: Page) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: (Object.keys(sessionsById) as Id[]).map((id, index) => ({
          id,
          title: sessionsById[id].title,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          status: 'ended',
          elapsed_us: 30_000_000,
          started_utc: `2026-11-2${index}T10:00:00Z`,
          updated_utc: `2026-11-2${index}T10:00:30Z`,
          analysis,
        })),
      });
    const id = (/\/sessions\/(compare-[ab])/.exec(path)?.[1] ?? 'compare-a') as Id;
    const shots = shotsFor(id);
    if (path.endsWith('/metrics'))
      return route.fulfill({
        json: {
          control_ms: 1000,
          definitions: [],
          rows: shots.map((shot) => ({ number: shot.number, metrics: { aiming_time_s: shot.number } })),
        },
      });
    if (path.endsWith('/traces')) {
      const numbers = (url.searchParams.get('shots') ?? '').split(',').map(Number);
      const before = Number(url.searchParams.get('before_ms'));
      const after = Number(url.searchParams.get('after_ms'));
      return route.fulfill({ json: { traces: numbers.map((number) => trace(id, number, before, after)) } });
    }
    const shotPath = /\/shots\/(\d+)$/.exec(path);
    if (shotPath) {
      const shot = shots.find((item) => item.number === Number(shotPath[1]))!;
      return route.fulfill({
        json: {
          shot,
          points: trace(id, shot.number, 1500, 500).points.map((point, index) => ({
            ...point,
            seq: index + 1,
          })),
          complete: true,
          metrics: {},
          timeline: [],
          shift: [],
          audio: null,
          analysis: {
            samples: 200,
            distance_mm: 0,
            pre_shot_coverage_pct: 100,
            raw_path_1s_mm: 0,
            raw_speed_1s_mm_s: 0,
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
          session_id: id,
          status: 'ended',
          title: sessionsById[id].title,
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

test('FR-HIST-005 History compares two sessions and uses one as the model', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /Compare fixture A/ }).click();
  const compare = page.getByRole('region', { name: 'Compare sessions' });
  // The open session is not offered as the other session.
  await expect(compare.getByLabel('Compare with').locator('option')).toHaveText([
    'No session',
    'Compare fixture B',
  ]);
  await compare.getByLabel('Compare with').selectOption({ label: 'Compare fixture B' });
  const table = compare.getByRole('table', { name: 'Session comparison' });
  // Total of A: 101 … 105 tenths = 51.5. Total of B: 91 … 95 tenths = 46.5.
  // The deleted, the excluded and the sighter shot of B do not count.
  const total = table.locator('tr[data-key="total"] td');
  await expect(total).toHaveText([/./, '51.50', '46.50', '+5.00']);
  await expect(table.locator('tr[data-key="n"] td').nth(3)).toHaveText('0.00');
  // "Use as model" sets the model of the scope graphs.
  await compare.getByRole('button', { name: 'Use as model' }).click();
  const graphs = page.getByRole('region', { name: 'Scope graphs' });
  await expect(graphs.getByLabel('Model')).toHaveValue('compare-b');
  await expect(graphs).toHaveAttribute('data-model', 'loaded');
});
