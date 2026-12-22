/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History trace overlays (FR-REP-004, FR-PAR-004). The history API is
 * mocked, so the test never changes the shared station session.
 */

const TITLE = 'Overlay fixture';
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

async function mockHistory(page: Page, requested: string[]) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'overlay-fixture',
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
          session_id: 'overlay-fixture',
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

test('FR-REP-004 FR-PAR-004 History overlays compare and all traces @viewing', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  const requested: string[] = [];
  await mockHistory(page, requested);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  const canvas = page.locator('canvas.target-canvas');
  const overlay = page.getByRole('group', { name: 'Trace overlay' });

  // Compare: tick three shots.
  await overlay.getByRole('button', { name: 'Compare', exact: true }).click();
  for (const label of ['1', '2', '3'])
    await page.getByRole('checkbox', { name: `Compare shot ${label}` }).check();
  await expect(canvas).toHaveAttribute('data-overlay-traces', '3');
  const legend = page.getByRole('list', { name: 'Overlay traces' });
  await expect(legend.locator('li')).toHaveText(['1', '2', '3']);
  expect(requested.at(-1)?.split(',').sort()).toEqual(['1', '2', '4']);
  // The deleted record cannot be ticked.
  await expect(page.getByRole('checkbox', { name: /^Compare deleted shot/ })).toBeDisabled();
  await overlay.getByLabel('Position').selectOption('absolute');
  await expect(canvas).toHaveAttribute('data-overlay-traces', '3');

  // All traces of the session: four valid shots, not the deleted one.
  await overlay.getByRole('button', { name: 'All traces', exact: true }).click();
  await overlay.getByLabel('Scope').selectOption('session');
  await expect(canvas).toHaveAttribute('data-overlay-traces', '4');
  expect(requested.at(-1)).toBe('1,2,4,5');
  // The series of the selected shot 1: records 1 and 2.
  await overlay.getByLabel('Scope').selectOption('series');
  await expect(canvas).toHaveAttribute('data-overlay-traces', '2');

  // Back to the single trace.
  await overlay.getByRole('button', { name: 'Single trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-overlay-traces', '0');
  await expect(legend).toBeHidden();
});

// NFR-USA-004: the overlay always uses the colour-vision-safe palette of
// the core (`CVD_PALETTE` in crates/oosst-core/src/time_colors.rs).
test('NFR-USA-004 the History overlay draws each trace in a colour of the safe palette', async ({ page }) => {
  const safe = ['#e69f00', '#56b4e9', '#009e73', '#f0e442', '#0072b2', '#d55e00', '#cc79a7'];
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  const overlay = page.getByRole('group', { name: 'Trace overlay' });
  await overlay.getByRole('button', { name: 'All traces', exact: true }).click();
  await overlay.getByLabel('Scope').selectOption('session');
  await overlay.getByLabel('Position').selectOption('absolute');
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-overlay-traces', '4');

  // The legend shows the four colours, and the canvas has each of them.
  const legend = await page
    .getByRole('list', { name: 'Overlay traces' })
    .locator('li')
    .evaluateAll((items) =>
      items.map((item) => {
        const swatch = item.querySelector('.overlay-swatch') ?? item;
        const [r, g, b] = getComputedStyle(swatch).backgroundColor.match(/\d+/g) ?? [];
        return `#${[r, g, b].map((part) => Number(part).toString(16).padStart(2, '0')).join('')}`;
      }),
    );
  expect(legend).toEqual(safe.slice(0, 4));
  const missing = () =>
    canvas.evaluate((element: HTMLCanvasElement, colors) => {
      const { data } = element.getContext('2d')!.getImageData(0, 0, element.width, element.height);
      const drawn = new Set<number>();
      for (let at = 0; at < data.length; at += 4)
        drawn.add((data[at]! << 16) | (data[at + 1]! << 8) | data[at + 2]!);
      return colors.filter((color) => !drawn.has(parseInt(color.slice(1), 16)));
    }, legend);
  await expect.poll(missing).toEqual([]);
});
