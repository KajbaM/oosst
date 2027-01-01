/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History timeline lanes (FR-EXT-004, FR-REP-003, FR-MET-010). The history
 * API is mocked, so the test never changes the shared station session.
 */

const SHOT_US = 5_000_000;
const shot = {
  id: 0,
  number: 1,
  t_us: SHOT_US,
  x_mm: 0,
  y_mm: 0,
  score_int: 10,
  score_tenths: 109,
  inner_ten: true,
  kind: 'practice',
  status: 'valid',
  display_number: 1,
  series_index: 1,
  run: 0,
};

/** 2.5 s of 100 Hz samples: 2 s before the shot, a circle of radius 1 mm. */
const samples = Array.from({ length: 251 }, (_, index) => {
  const t_us = SHOT_US - 2_000_000 + index * 10_000;
  const angle = (index / 100) * 2 * Math.PI;
  return { t_us, seq: index + 1, x_mm: Math.cos(angle), y_mm: Math.sin(angle), break_before: index === 0 };
});
const timeline = samples.map((sample) => ({
  t_us: sample.t_us,
  relative_s: (sample.t_us - SHOT_US) / 1_000_000,
  x_mm: sample.x_mm,
  y_mm: sample.y_mm,
  distance_mm: 1,
  speed_mm_s: 6.28,
  speed_smooth_mm_s: 6.28,
  score_tenths: 109,
  break_before: sample.break_before,
}));
const audio = {
  envelope: Array.from({ length: 250 }, (_, index) => ({
    t_us: SHOT_US - 2_000_000 + index * 10_000,
    level_dbfs: index === 200 ? 0 : -40,
  })),
  events: [{ t_us: SHOT_US - 5_000, decision: 'accepted', reason: null }],
};

const TITLE = 'Lanes fixture';
const analysis = {
  shots: 1,
  total_int: 10,
  total_tenths: 109,
  average_tenths: 109,
  inner_tens: 1,
  mpi_x_mm: 0,
  mpi_y_mm: 0,
  series_tenths: [109],
};

async function mockHistory(page: Page, status: string) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_rifle')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'lanes-fixture',
            title: TITLE,
            target_id: 'issf_10m_air_rifle',
            input_mode: 'simulator',
            status,
            elapsed_us: 10_000_000,
            started_utc: '2026-11-20T10:00:00Z',
            updated_utc: '2026-11-20T10:00:10Z',
            analysis,
          },
        ],
      });
    if (path.endsWith('/metrics'))
      return route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } });
    if (/\/shots\/1$/.test(path))
      return route.fulfill({
        json: {
          shot,
          points: samples,
          complete: true,
          metrics: {},
          timeline,
          shift: [],
          audio,
          analysis: {
            samples: samples.length,
            distance_mm: 0,
            pre_shot_coverage_pct: 100,
            raw_path_1s_mm: 6.28,
            raw_speed_1s_mm_s: 6.28,
            average_aim_x_mm: 0,
            average_aim_y_mm: 0,
            release_deviation_mm: 0,
          },
        },
      });
    return route.fulfill({
      json: {
        snapshot: {
          session_id: 'lanes-fixture',
          status,
          title: TITLE,
          target_id: 'issf_10m_air_rifle',
          input_mode: 'simulator',
          elapsed_us: 10_000_000,
          shots: [shot],
        },
        target,
        analysis,
        started_utc: '2026-11-20T10:00:00Z',
        updated_utc: '2026-11-20T10:00:10Z',
        timing: {
          duration_s: 0,
          average_interval_s: null,
          interval_sd_s: null,
          interval_stability_pct: null,
          intervals_s: [],
        },
      },
    });
  });
}

/** Opens the first shot of the mocked session, with auto-replay off. */
async function openShot(page: Page, status = 'ended') {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => {
    localStorage.setItem('oosst.v1.view.live.auto_replay', 'false');
    localStorage.setItem(
      'oosst.v1.view.analysis.preferences',
      JSON.stringify({
        control_ms: 1000,
        visible_metrics: [],
        visible_graphs: ['score_time', 'distance', 'speed', 'xy'],
        show_group_stats: true,
        show_timing_stats: false,
        show_raw_metrics: false,
      }),
    );
  });
  await mockHistory(page, status);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
}

test('FR-REP-003 FR-MET-010 History lanes zoom together, follow the playhead and show brush metrics', async ({
  page,
}) => {
  await openShot(page);

  const lanes = page.getByRole('group', { name: 'Timeline lanes' });
  const lane = (id: string) => lanes.locator(`[data-lane-id="${id}"]`);
  for (const id of ['distance', 'xy', 'speed', 'audio'])
    await expect
      .poll(async () => Number(await lane(id).getAttribute('data-graph-points')))
      .toBeGreaterThan(100);
  const range = async (id: string) => [
    await lane(id).getAttribute('data-range-min'),
    await lane(id).getAttribute('data-range-max'),
  ];
  const full = await range('distance');
  // A lane with one curve ends directly below its time axis.
  for (const id of ['distance', 'speed', 'audio'])
    expect(
      await lane(id).evaluate(
        (element) =>
          element.getBoundingClientRect().bottom -
          element.querySelector('.uplot')!.getBoundingClientRect().bottom,
      ),
      id,
    ).toBeLessThan(30);

  // One zoom changes every lane; reset restores the full window.
  await page.getByRole('button', { name: 'Zoom lanes in', exact: true }).click();
  const zoomed = await range('distance');
  expect(zoomed).not.toEqual(full);
  for (const id of ['xy', 'speed', 'audio']) expect(await range(id)).toEqual(zoomed);
  await page.getByRole('button', { name: 'Pan lanes left', exact: true }).click();
  const panned = await range('speed');
  expect(panned).not.toEqual(zoomed);
  expect(await range('audio')).toEqual(panned);
  await page.getByRole('button', { name: 'Reset lane zoom', exact: true }).click();
  for (const id of ['distance', 'xy', 'speed', 'audio']) expect(await range(id)).toEqual(full);

  // The replay playhead is on each lane.
  await page.getByRole('button', { name: 'Replay trace' }).click();
  await expect.poll(async () => lane('audio').getAttribute('data-playhead')).not.toBe('');
  await expect(lane('distance')).toHaveAttribute('data-playhead', /\d/);

  // A drag selects a window: metrics and the target highlight.
  const plot = lane('distance').locator('.u-over');
  const box = (await plot.boundingBox())!;
  await page.mouse.move(box.x + box.width * 0.2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width * 0.6, box.y + box.height / 2, { steps: 8 });
  await page.mouse.up();
  const panel = page.getByRole('region', { name: 'Selected window' });
  await expect(panel).toBeVisible();
  await expect(panel.getByText('Mean distance')).toBeVisible();
  await expect(panel.getByText('In 10.0')).toBeVisible();
  await expect(panel.getByText('Mean speed')).toBeVisible();
  await expect(panel.getByText('Path length')).toBeVisible();
  await expect
    .poll(async () => Number(await page.locator('canvas.target-canvas').getAttribute('data-brush-segments')))
    .toBeGreaterThan(10);
  await panel.getByRole('button', { name: 'Clear selection' }).click();
  await expect(panel).toBeHidden();
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-brush-segments', '0');
});

// A tablet sends no mouse events for a drag with a finger.
test('FR-MET-010 a drag with a finger selects a window, and a tap moves the replay', async ({ browser }) => {
  const context = await browser.newContext({ hasTouch: true });
  const page = await context.newPage();
  try {
    await openShot(page);
    const lane = page.getByRole('group', { name: 'Timeline lanes' }).locator('[data-lane-id="distance"]');
    await expect.poll(async () => Number(await lane.getAttribute('data-graph-points'))).toBeGreaterThan(100);
    const plot = lane.locator('.u-over');
    await plot.scrollIntoViewIfNeeded();
    const cdp = await context.newCDPSession(page);
    const box = (await plot.boundingBox())!;
    const touch = (type: string, x?: number) =>
      cdp.send('Input.dispatchTouchEvent', {
        type,
        touchPoints: x === undefined ? [] : [{ x: box.x + box.width * x, y: box.y + box.height / 2, id: 0 }],
      });
    const panel = page.getByRole('region', { name: 'Selected window' });

    await touch('touchStart', 0.2);
    for (const x of [0.25, 0.35, 0.5, 0.6]) await touch('touchMove', x);
    await touch('touchEnd');
    await expect(panel).toBeVisible();
    await expect(panel.getByText('Mean distance')).toBeVisible();
    await expect(lane.locator('.u-select')).toHaveCSS('width', '0px');
    await panel.getByRole('button', { name: 'Clear selection' }).click();

    await expect(panel).toBeHidden();
    await plot.tap({ position: { x: box.width / 2, y: box.height / 2 } });
    await expect(lane).toHaveAttribute('data-playhead', /\d/);
    await expect(panel).toBeHidden();
  } finally {
    await context.close();
  }
});

test('FR-REP-003 only the main mouse button moves the replay from a lane', async ({ page }) => {
  await openShot(page);
  const lane = page.getByRole('group', { name: 'Timeline lanes' }).locator('[data-lane-id="distance"]');
  await expect.poll(async () => Number(await lane.getAttribute('data-graph-points'))).toBeGreaterThan(100);
  const plot = lane.locator('.u-over');
  // Not the middle button: on Windows it starts the scroll mode of the browser,
  // and the next click only ends this mode.
  await plot.click({ button: 'right', position: { x: 60, y: 40 } });
  await expect(lane).toHaveAttribute('data-playhead', '');
  await plot.click({ position: { x: 60, y: 40 } });
  await expect(lane).toHaveAttribute('data-playhead', /\d/);
});

// History reads an open session again each second.
test('FR-REP-003 the zoom of the lanes stays while the session runs', async ({ page }) => {
  let reads = 0;
  page.on('response', (response) => {
    if (new URL(response.url()).pathname.endsWith('/history/sessions/lanes-fixture')) reads += 1;
  });
  await openShot(page, 'running');
  const lane = page.getByRole('group', { name: 'Timeline lanes' }).locator('[data-lane-id="speed"]');
  await expect.poll(async () => Number(await lane.getAttribute('data-graph-points'))).toBeGreaterThan(100);
  const range = async () => [
    await lane.getAttribute('data-range-min'),
    await lane.getAttribute('data-range-max'),
  ];
  const full = await range();
  await page.getByRole('button', { name: 'Zoom lanes in', exact: true }).click();
  const zoomed = await range();
  expect(zoomed).not.toEqual(full);
  const before = reads;
  await expect.poll(() => reads, { timeout: 10_000 }).toBeGreaterThan(before + 1);
  expect(await range()).toEqual(zoomed);
});

// A paused replay before the shot time hides the shot. A new selection of the
// shot shows it again, and a second click on the same time is a new jump.
test('FR-REP-002 a new selection of the shot shows the complete trace again', async ({ page }) => {
  await openShot(page);
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-visible-shots', '1');
  await expect(canvas).toHaveAttribute('data-replay-us', '');
  const plot = page.locator('[data-lane-id="distance"] .u-over');
  const position = page.getByLabel('Replay position');
  const box = (await plot.boundingBox())!;
  const jump = { position: { x: box.width * 0.9, y: box.height / 2 } };
  await plot.click(jump);
  await expect(canvas).toHaveAttribute('data-replay-us', /\d/);
  const jumped = await canvas.getAttribute('data-replay-us');

  await position.fill('0');
  await expect(canvas).toHaveAttribute('data-visible-shots', '0');
  await plot.click(jump);
  await expect(canvas).toHaveAttribute('data-replay-us', jumped!);

  await position.fill('0');
  await expect(canvas).toHaveAttribute('data-visible-shots', '0');
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-visible-shots', '1');
  await expect(canvas).toHaveAttribute('data-replay-us', '');
  expect(Number(await position.inputValue())).toBeGreaterThan(0);
});
