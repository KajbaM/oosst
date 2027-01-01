/// <reference types="node" />
import { Buffer } from 'node:buffer';
import { expect, test, type Page } from '@playwright/test';

/**
 * History non-shot episodes (FR-REP-005, FR-MET-008). The history API is
 * mocked, so the test never changes the shared station session.
 */

const TITLE = 'Episode fixture';
/** Five records; record 3 is deleted. */
const shots = [1, 2, 3, 4, 5].map((number) => ({
  id: number - 1,
  number,
  t_us: number * 5_000_000,
  x_mm: number * 2,
  y_mm: -number,
  score_int: 9,
  score_tenths: 95,
  inner_ten: false,
  kind: 'practice',
  status: number === 3 ? 'deleted' : 'valid',
  display_number: number === 3 ? null : number > 3 ? number - 1 : number,
  series_index: number <= 2 ? 1 : 2,
  run: 0,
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

const episodeRows = [
  {
    id: 'e1',
    number: 1,
    t_start_us: 2_000_000,
    t_end_us: 5_500_000,
    shot_id: 's1',
    kind: 'shot',
    target_id: 'issf_10m_air_pistol',
    stored: 1,
    metrics: null,
  },
  {
    id: 'e2',
    number: 2,
    t_start_us: 6_000_000,
    t_end_us: 8_500_000,
    shot_id: null,
    kind: 'non_shot',
    target_id: 'issf_10m_air_pistol',
    stored: 1,
    metrics: {
      duration_s: 2.5,
      control_ms: 1000,
      last: { hold_mr_mm: 27.5, hold_ratio_pct: 9, hold_freq_hz: 1 },
      steadiest: { hold_mr_mm: 1.25, hold_ratio_pct: 80, hold_freq_hz: 2.4 },
      whole: { hold_mr_mm: 1.5 },
    },
  },
  {
    id: 'e3',
    number: 3,
    t_start_us: 12_000_000,
    t_end_us: 14_000_000,
    shot_id: null,
    kind: 'non_shot',
    target_id: 'issf_10m_air_pistol',
    stored: 1,
    metrics: {
      duration_s: 2,
      control_ms: 1000,
      last: { hold_mr_mm: 0.9, hold_ratio_pct: 100, hold_freq_hz: 3.1 },
      steadiest: { hold_mr_mm: 0.9, hold_ratio_pct: 100, hold_freq_hz: 3.1 },
      whole: { hold_mr_mm: 0.9 },
    },
  },
];
const episodePoints = Array.from({ length: 251 }, (_, index) => ({
  t_us: 6_000_000 + index * 10_000,
  seq: 5000 + index,
  x_mm: Math.cos(index / 20) * 4,
  y_mm: Math.sin(index / 20) * 4,
  break_before: index === 0,
}));

async function mockHistory(page: Page, requested: string[]) {
  await page.route(/\/api\/v1\/sessions\/episode-fixture\/episodes$/, (route) =>
    route.fulfill({ json: episodeRows }),
  );
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'episode-fixture',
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
      return route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } });
    const episodePath = /\/episodes\/(\d+)$/.exec(path);
    if (episodePath) {
      const row = episodeRows.find(
        (item) => item.number === Number(episodePath[1]) && item.kind === 'non_shot',
      );
      if (!row) return route.fulfill({ status: 404, json: { error: 'not found' } });
      const { metrics, ...episode } = row;
      return route.fulfill({ json: { episode, points: episodePoints, metrics } });
    }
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
          session_id: 'episode-fixture',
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

test('FR-REP-005 FR-MET-008 History lists and replays non-shot episodes', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const panel = page.getByRole('region', { name: 'Non-shot episodes' });
  const rows = panel.locator('tbody tr');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toHaveAttribute('data-number', '2');
  // The list counts from 1, without a gap for the episode with a shot.
  await expect(rows.locator('td:first-child')).toHaveText(['1', '2']);
  await expect(rows.nth(0)).toContainText('00:06.0');
  await expect(rows.nth(0)).toContainText('2.5 s');
  await expect(rows.nth(0)).toContainText('1.25');
  await expect(panel).toContainText('The values are from the steadiest 1 s of each hold.');

  // Replay episode 1: its trace without a shot marker.
  await panel.getByRole('button', { name: 'Replay episode 1' }).click();
  const canvas = page.locator('canvas.target-canvas');
  await expect.poll(async () => Number(await canvas.getAttribute('data-trace-points'))).toBeGreaterThan(200);
  await expect(canvas).toHaveAttribute('data-trace-shot-us', '');
  await expect(rows.nth(0)).toHaveClass(/selected/);
  await page.getByRole('button', { name: 'Replay trace' }).click();
  await expect(canvas).not.toHaveAttribute('data-replay-us', '');

  // A shot replaces the episode.
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Shot 1 replay', exact: true })).toBeVisible();
  await expect(rows.nth(0)).not.toHaveClass(/selected/);
  await expect(canvas).not.toHaveAttribute('data-trace-shot-us', '');

  // The shot group and the shot navigation replace an episode too.
  await panel.getByRole('button', { name: 'Replay episode 1' }).click();
  await expect(rows.nth(0)).toHaveClass(/selected/);
  await page.getByRole('button', { name: 'Shot group' }).click();
  await expect(rows.nth(0)).not.toHaveClass(/selected/);
  await panel.getByRole('button', { name: 'Replay episode 1' }).click();
  await expect(rows.nth(0)).toHaveClass(/selected/);
  await page.locator('.shot-navigation button:enabled').first().click();
  await expect(rows.nth(0)).not.toHaveClass(/selected/);
  await expect(page.getByRole('heading', { name: /^Shot \d replay$/ })).toBeVisible();
});

test('FR-REP-005 FR-MOD-008 an episode after a target swap shows its own face', async ({ page }) => {
  const rapidId = 'issf_25m_rapid_fire_pistol';
  await mockHistory(page, []);
  const document = async (id: string) =>
    (await (await page.request.get(`/api/v1/targets/${id}`)).json()) as unknown;
  const faces = [
    { target_id: 'issf_10m_air_pistol', projectile_mm: 4.5, target: await document('issf_10m_air_pistol') },
    { target_id: rapidId, projectile_mm: 5.6, target: await document(rapidId) },
  ];
  const session = await changedSession(page, { faces });
  await page.route(/\/history\/sessions\/episode-fixture$/, (route) => route.fulfill({ json: session }));
  await page.route(/\/history\/sessions\/episode-fixture\/episodes\/3$/, (route) => {
    const { metrics, ...episode } = episodeRows[2];
    return route.fulfill({
      json: { episode: { ...episode, target_id: rapidId }, points: episodePoints, metrics },
    });
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const panel = page.getByRole('region', { name: 'Non-shot episodes' });
  const canvas = page.locator('canvas.target-canvas');
  await panel.getByRole('button', { name: 'Replay episode 2' }).click();
  await expect(canvas).toHaveAttribute('data-target-id', rapidId);
  await expect.poll(async () => Number(await canvas.getAttribute('data-trace-points'))).toBeGreaterThan(200);
  await panel.getByRole('button', { name: 'Replay episode 1' }).click();
  await expect(canvas).toHaveAttribute('data-target-id', 'issf_10m_air_pistol');
});

/** The answer of the mocked session route, with changed snapshot fields. */
async function changedSession(page: Page, snapshot: object) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  return {
    snapshot: {
      session_id: 'episode-fixture',
      status: 'ended',
      title: TITLE,
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
      elapsed_us: 30_000_000,
      shots,
      ...snapshot,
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
  };
}

test('FR-REP-001 an open session updates again after a failed read', async ({ page }) => {
  await mockHistory(page, []);
  const answer = await changedSession(page, { status: 'running' });
  let reads = 0;
  await page.route(/\/api\/v1\/history\/sessions\/episode-fixture$/, (route) => {
    reads += 1;
    if (reads === 2) return route.fulfill({ status: 503, json: { error: { message: 'busy' } } });
    return route.fulfill({
      json: { ...answer, snapshot: { ...answer.snapshot, title: reads > 2 ? 'Later title' : TITLE } },
    });
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'busy' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Later title', exact: true })).toBeVisible();
  await expect(page.getByRole('alert').filter({ hasText: 'busy' })).toHaveCount(0);
});

test('FR-DATA-005 an imported session opens with its own last shot', async ({ page }) => {
  await mockHistory(page, []);
  const imported = await changedSession(page, {
    session_id: 'imported',
    title: 'Imported fixture',
    shots: shots.slice(0, 2),
  });
  await page.route(/\/api\/v1\/history\/sessions\/imported$/, (route) => route.fulfill({ json: imported }));
  await page.route(/\/api\/v1\/history\/import/, (route) =>
    route.fulfill({ json: { status: 'imported', id: 'imported' } }),
  );
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await page.getByRole('button', { name: 'Replay shot 4', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Shot 4 replay', exact: true })).toBeVisible();
  await page
    .locator('input[type="file"]')
    .first()
    .setInputFiles({
      name: 'session.oosst',
      mimeType: 'application/octet-stream',
      buffer: Buffer.from('SQLite format 3\0fixture'),
    });
  await expect(page.getByRole('heading', { name: 'Imported fixture', exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Shot 2 replay', exact: true })).toBeVisible();
});
