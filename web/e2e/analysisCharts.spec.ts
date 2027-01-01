/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * History analysis charts (FR-REP-006, FR-MET-006). The history API is
 * mocked, so the test never changes the shared station session.
 */

const TITLE = 'Charts fixture';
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
            id: 'charts-fixture',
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
          session_id: 'charts-fixture',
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

// A test can end while a route handler still waits for `route.fetch()`.
// Playwright reports that as an error outside of the tests.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

test('FR-REP-006 FR-MET-006 History charts: correlation, histogram, score by aiming time and intervals', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const charts = page.getByRole('region', { name: 'Charts' });
  // The first scope is the result: the match shots without the sighters.
  await expect(charts).toHaveAttribute('data-points', '5');
  // Each label has the font of the controls and a space before its select (FR-UI-009).
  for (const name of ['Charts', 'Scope graphs', 'Compare sessions']) {
    const label = page.getByRole('region', { name }).locator('header label').first();
    const look = await label.evaluate((element) => {
      const style = getComputedStyle(element);
      const text = document.createRange();
      text.selectNode(element.firstChild!);
      const select = element.querySelector('select')!;
      const gap = select.getBoundingClientRect().left - text.getBoundingClientRect().right;
      return { sameFont: style.fontSize === getComputedStyle(select).fontSize, gap };
    });
    expect(look.sameFont, name).toBe(true);
    expect(look.gap, name).toBeGreaterThanOrEqual(6);
  }
  await page
    .getByRole('region', { name: 'Session statistics dashboard' })
    .getByLabel('Scope')
    .selectOption({ label: 'Session' });
  // Correlation of aiming time and score: 7 shots, r from the core.
  await expect(charts).toHaveAttribute('data-points', '7');
  await expect(charts.locator('.analysis-charts-caption')).toContainText('r = 1.000');
  await expect(charts.locator('.analysis-charts-caption')).toContainText('n = 7');
  await expect(charts.locator('.u-legend .u-label').first()).toHaveText('Aiming time (s)');
  // A scope with fewer shots than the minimum n has no line.
  await page
    .getByRole('region', { name: 'Session statistics dashboard' })
    .getByLabel('Scope')
    .selectOption({ label: 'Phase 1' });
  await expect(charts.locator('.analysis-charts-caption')).toContainText('at least 5 shots (2 now)');
  await page
    .getByRole('region', { name: 'Session statistics dashboard' })
    .getByLabel('Scope')
    .selectOption({ label: 'Session' });
  // Histogram of S1.
  await charts.getByLabel('Chart').selectOption('histogram');
  await charts.getByLabel('Value').selectOption('s1_mm_s');
  await expect(charts).toHaveAttribute('data-points', '7');
  await expect(charts.locator('.analysis-charts-caption')).toHaveText('7 values');
  // Score by aiming time: 2 s buckets of aiming times 1 to 7 s.
  await charts.getByLabel('Chart').selectOption('buckets');
  await expect(charts).toHaveAttribute('data-points', '4');
  // Intervals: the first shot has no interval.
  await charts.getByLabel('Chart').selectOption('intervals');
  await expect(charts).toHaveAttribute('data-points', '6');

  // FR-UI-002: this browser keeps the chart and its value.
  await charts.getByLabel('Chart').selectOption('histogram');
  await page.reload();
  await expect(charts.getByLabel('Chart')).toHaveValue('histogram');
  await expect(charts.getByLabel('Value')).toHaveValue('s1_mm_s');
  await page.evaluate(() =>
    window.localStorage.setItem('oosst.v1.view.history.chart_histogram', 'no_metric'),
  );
  await page.reload();
  await expect(charts.getByLabel('Value')).toHaveValue('score');
});

test('FR-SET-006 metrics and analysis settings forms change the History charts', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page, []);
  // The settings answers are mocked, so the shared station keeps its settings.
  let minN: number | null = null;
  await page.route('**/api/v1/settings/app', async (route) => {
    const answer = (await (await route.fetch({ method: 'GET' })).json()) as {
      settings: { analysis: Record<string, unknown> };
    };
    if (route.request().method() === 'PATCH') {
      const patch = route.request().postDataJSON() as { analysis?: { min_n_correlation?: number } };
      minN = patch.analysis?.min_n_correlation ?? minN;
    }
    if (minN !== null) answer.settings.analysis.min_n_correlation = minN;
    return route.fulfill({ json: { ...answer, sources: {} } });
  });
  await page.goto('/');
  await openSettings(page, 'Scoring and display');
  // Seven metric keys and the release-quality weights (one object setting).
  await expect(page.getByRole('form', { name: 'Metrics' }).locator('[data-setting-key]')).toHaveCount(8);
  const analysisForm = page.getByRole('form', { name: 'Analysis' });
  const minimum = analysisForm.locator('[data-setting-key="analysis.min_n_correlation"]');
  await minimum.fill('3');
  // A valid value applies when its field loses the focus (FR-SET-001).
  await minimum.blur();
  await expect(analysisForm.getByRole('status')).toBeVisible();
  expect(minN).toBe(3);
  // History uses the new minimum without a reload: match series 1 of phase 2 has 3 shots.
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  const scope = page.getByRole('region', { name: 'Session statistics dashboard' }).getByLabel('Scope');
  const series = scope.locator('option', { hasText: /Phase 2, .*series 1$/ });
  await scope.selectOption((await series.getAttribute('value')) ?? '');
  const charts = page.getByRole('region', { name: 'Charts' });
  await expect(charts.locator('.analysis-charts-caption')).toContainText('n = 3');
  await expect(charts.locator('.analysis-charts-caption')).not.toContainText('at least');
});

test.describe('a browser with German texts', () => {
  test.use({ locale: 'de-DE' });

  /** `1.000` was one thousand on an axis, next to values such as `1.5`. */
  test('fr_rep_006: the charts have a decimal point, as all other numbers', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.addInitScript(() => {
      localStorage.setItem('oosst.v1.view.live.auto_replay', 'false');
      const drawn = new Set<string>();
      const fillText = CanvasRenderingContext2D.prototype.fillText;
      CanvasRenderingContext2D.prototype.fillText = function (text, ...place) {
        drawn.add(text);
        fillText.call(this, text, ...(place as [number, number]));
      };
      Object.assign(window, { drawn });
    });
    await mockHistory(page, []);
    await page.goto('/');
    await page.getByRole('tab', { name: 'History' }).click();
    await page.getByRole('button', { name: new RegExp(TITLE) }).click();
    const charts = page.getByRole('region', { name: 'Charts' });
    await expect(charts).toHaveAttribute('data-points', '5');
    const drawn = () => page.evaluate(() => [...(window as unknown as { drawn: Set<string> }).drawn]);
    await expect.poll(async () => (await drawn()).some((text) => /^10\.\d+$/.test(text))).toBe(true);
    // The legend has the values of the point under the pointer.
    await charts.locator('.u-over').hover();
    const legend = charts.locator('.u-legend');
    await expect(legend).toContainText(/\d/);
    expect(await legend.textContent()).not.toMatch(/\d,\d/);
    expect((await drawn()).filter((text) => /\d,\d/.test(text))).toEqual([]);
  });
});
