/// <reference types="node" />
import { expect, test, type Locator, type Page } from '@playwright/test';
import { FIXTURE_TITLE, FIXTURE_TOTAL_TEXT, openFixtureSession } from './historyFixture';

/**
 * History shot table and shot navigation (FR-REP-002, FR-REP-009). The
 * history API and the live session are mocked, so these tests never change
 * the shared station session or its library.
 */

type FixtureShot = {
  id: number;
  number: number;
  t_us: number;
  x_mm: number;
  y_mm: number;
  score_int: number;
  score_tenths: number;
  inner_ten: boolean;
  kind: string;
  status: string;
  display_number: number | null;
  series_index: number;
  run: number;
};

/** Records 1 to 4 at 5 s steps; record 3 is deleted. Record 1 is at (3, 3) mm. */
const shots: FixtureShot[] = [1, 2, 3, 4].map((number) => ({
  id: number - 1,
  number,
  t_us: number * 5_000_000,
  x_mm: number === 1 ? 3 : 0.5 * number,
  y_mm: number === 1 ? 3 : -0.5,
  score_int: 10,
  score_tenths: 100 + number,
  inner_ten: false,
  kind: 'practice',
  status: number === 3 ? 'deleted' : 'valid',
  display_number: number === 3 ? null : number === 4 ? 3 : number,
  series_index: 1,
  run: 0,
}));

const analysis = {
  r50_mm: null,
  sd_x_mm: null,
  sd_y_mm: null,
  sd_radial_mm: null,
  score_sd_tenths: null,
  shots: 3,
  total_int: 30,
  total_tenths: 307,
  average_tenths: 102,
  inner_tens: 0,
  mpi_x_mm: null,
  mpi_y_mm: null,
  extreme_spread_mm: null,
  mean_radius_mm: null,
  series_tenths: [307],
};

/** 2 s of 100 Hz aim samples that end 0.5 s after the shot. */
function trace(shot: FixtureShot) {
  return Array.from({ length: 200 }, (_, index) => ({
    t_us: shot.t_us - 1_500_000 + index * 10_000,
    seq: index + 1,
    x_mm: shot.x_mm + Math.sin(index * 0.1) * 4,
    y_mm: shot.y_mm + Math.cos(index * 0.1) * 4,
    break_before: false,
  }));
}

const TITLE = 'Navigation fixture';

/** Serves one stored session with `shots` through the history API. */
async function mockHistory(page: Page) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [
          {
            id: 'nav-fixture',
            title: TITLE,
            target_id: 'issf_10m_air_pistol',
            input_mode: 'simulator',
            status: 'ended',
            elapsed_us: 30_000_000,
            started_utc: '2026-11-11T10:00:00Z',
            updated_utc: '2026-11-11T10:00:30Z',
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
          points: trace(shot),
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
          session_id: 'nav-fixture',
          status: 'ended',
          title: TITLE,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: 30_000_000,
          shots,
        },
        target,
        analysis,
        started_utc: '2026-11-11T10:00:00Z',
        updated_utc: '2026-11-11T10:00:30Z',
        timing: {
          duration_s: 15,
          average_interval_s: null,
          interval_sd_s: null,
          interval_stability_pct: null,
          intervals_s: [],
        },
      },
    });
  });
}

/** Opens the fixture session in History. Returns the shot table. */
async function openHistory(page: Page) {
  await mockHistory(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await expect(page.getByRole('heading', { name: TITLE, exact: true })).toBeVisible();
  return page.locator('.history-analysis table[aria-label="Shot table"]');
}

/** Wide column set, so the shot table is wider than its panel. */
const WIDE_COLUMNS = [
  'no',
  'd',
  'r',
  't',
  'x',
  'y',
  'ten',
  'aiming_time_s',
  'p10_0',
  'p10a0',
  's1_mm_s',
  's2_mm_s',
  'da_mm',
];

/**
 * Scrolls the table to the start, the middle and the end, and checks that
 * the action button of the row stays inside the visible part of the table.
 */
async function expectActionsVisible(scroller: Locator, button: Locator) {
  const width = await scroller.evaluate((element) => element.scrollWidth - element.clientWidth);
  expect(width).toBeGreaterThan(40);
  // Bring the table into the page viewport; this does not scroll the table itself.
  await scroller.scrollIntoViewIfNeeded();
  for (const left of [0, Math.round(width / 2), width]) {
    await scroller.evaluate((element, value) => {
      element.scrollLeft = value;
    }, left);
    await expect.poll(() => scroller.evaluate((element) => element.scrollLeft)).toBe(left);
    const area = await scroller.boundingBox();
    const box = await button.boundingBox();
    if (!area || !box) throw new Error('table not laid out');
    expect(box.x).toBeGreaterThanOrEqual(area.x - 1);
    expect(box.x + box.width).toBeLessThanOrEqual(area.x + area.width + 1);
    await expect(button).toBeInViewport();
  }
}

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-REP-009 History shows the direction arrow and keeps Replay visible while the table scrolls', async ({
  page,
}) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await page.addInitScript(
    (columns) => localStorage.setItem('oosst.v1.view.live.columns', JSON.stringify(columns)),
    WIDE_COLUMNS,
  );
  const table = await openHistory(page);
  // (3, 3) mm is up and right of the center: the same glyph as in Live.
  await expect(table.locator('tr[data-number="1"] td[data-column="d"]')).toHaveText('↗');
  await expect(table.locator('thead th[data-column="d"]')).toHaveText('D');
  await expectActionsVisible(
    page.locator('.history-analysis .table-scroll'),
    page.getByRole('button', { name: 'Replay shot 1', exact: true }),
  );
  // History is read-only.
  await expect(table.getByRole('button', { name: /^(Delete|Restore) / })).toHaveCount(0);
});

test('FR-REP-009 the Live shot table keeps Replay and Delete visible while it scrolls', async ({ page }) => {
  const state = {
    session_id: 'history-nav-live',
    status: 'running',
    title: 'Live fixture',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    elapsed_us: 30_000_000,
    shots,
    zero_x_mm: 0,
    zero_y_mm: 0,
  };
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: state }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
  );
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.send(JSON.stringify({ type: 'state', data: state }));
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.addInitScript(
    (columns) => localStorage.setItem('oosst.v1.view.live.columns', JSON.stringify(columns)),
    WIDE_COLUMNS,
  );
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Live fixture', exact: true })).toBeVisible();
  const scroller = page.locator('.shots-section .table-scroll');
  await expect(scroller.locator('tr[data-number="1"] td[data-column="d"]')).toHaveText('↗');
  await expectActionsVisible(scroller, page.getByRole('button', { name: 'Replay shot 1', exact: true }));
  await expectActionsVisible(scroller, page.getByRole('button', { name: 'Delete shot 1', exact: true }));
});

test('FR-REP-002 Previous and Next shot follow the valid shots in History @viewing', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  // Auto-replay starts every loaded trace: switch it off to see the kept replay mode.
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  const table = await openHistory(page);
  const heading = (label: string) => page.getByRole('heading', { name: `Shot ${label} replay`, exact: true });
  const selected = table.locator('tbody tr.selected');
  const previous = page.getByRole('button', { name: 'Previous shot', exact: true });
  const next = page.getByRole('button', { name: 'Next shot', exact: true });
  const canvas = page.locator('canvas.target-canvas');

  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(heading('1')).toBeVisible();
  await expect(previous).toBeDisabled();
  // The navigation scrolls only the shot list, never the page.
  await heading('1').evaluate((element) => element.scrollIntoView({ block: 'start' }));
  expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(0);
  // The position in the window, not `scrollY`: a banner above the page can
  // appear at this time. The browser then changes `scrollY` to keep the view.
  const headingTop = () =>
    page
      .locator('h2, h3')
      .filter({ hasText: / replay$/ })
      .evaluate((element) => element.getBoundingClientRect().top);
  const top = await headingTop();
  await next.click();
  await expect(heading('2')).toBeVisible();
  await expect(selected).toHaveAttribute('data-number', '2');
  expect(Math.abs((await headingTop()) - top)).toBeLessThan(1);
  const area = page.locator('.history-shots .table-scroll');
  const areaBox = (await area.boundingBox())!;
  const rowBox = (await selected.boundingBox())!;
  expect(rowBox.y).toBeGreaterThanOrEqual(areaBox.y);
  expect(rowBox.y + rowBox.height).toBeLessThanOrEqual(areaBox.y + areaBox.height);
  // Record 3 is deleted: Next goes to record 4, which shows as shot 3.
  await next.click();
  await expect(heading('3')).toBeVisible();
  await expect(selected).toHaveAttribute('data-number', '4');
  await expect(next).toBeDisabled();

  // The keys act on History when no input field has the focus.
  await page.keyboard.press('PageUp');
  await expect(heading('2')).toBeVisible();
  await page.keyboard.press('PageUp');
  await expect(heading('1')).toBeVisible();
  await expect(previous).toBeDisabled();
  await page.keyboard.press('PageUp');
  await expect(heading('1')).toBeVisible();
  await page.keyboard.press('PageDown');
  await expect(heading('2')).toBeVisible();
  await expect(selected).toHaveAttribute('data-number', '2');
  await page.getByRole('searchbox', { name: 'Filter sessions' }).focus();
  await page.keyboard.press('PageDown');
  await expect(heading('2')).toBeVisible();
  await page.locator('body').click({ position: { x: 5, y: 300 } });

  // A playing replay keeps playing on the next shot; a paused replay stays paused.
  await expect(canvas).toHaveAttribute('data-trace-points', '200');
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  await next.click();
  await expect(heading('3')).toBeVisible();
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  await page.getByRole('button', { name: 'Pause replay', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  await previous.click();
  await expect(heading('2')).toBeVisible();
  await expect(canvas).toHaveAttribute('data-trace-points', '200');
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');

  // The help overlay lists the keys.
  await page.keyboard.press('?');
  const help = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(help.locator('tr[data-action="previous_shot"] kbd')).toHaveText('PageUp');
  await expect(help.locator('tr[data-action="next_shot"] kbd')).toHaveText('PageDown');
});

test('FR-REP-002 the buttons next to the transport do not move when a replay starts', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await openHistory(page);
  const tools = page.locator('.target-tools-bottom');
  // The places in the toolbar, not on the page: the page can scroll.
  const places = () =>
    tools.evaluate((element) => {
      const origin = element.getBoundingClientRect();
      const texts = [...element.querySelectorAll('button, select, input')]
        .filter((control) => control.checkVisibility())
        .map((control) => {
          const box = control.getBoundingClientRect();
          const x = Math.round(box.x - origin.x);
          return `${control.getAttribute('aria-label')} ${x} ${Math.round(box.y - origin.y)}`;
        });
      return [...texts, `height ${Math.round(origin.height)}`];
    });
  for (const [width, height] of [
    [1440, 900],
    [1366, 768],
    [820, 1180],
    [390, 844],
  ]) {
    await page.setViewportSize({ width, height });
    await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Shot 1 replay', exact: true })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Show complete trace', exact: true })).toBeDisabled();
    const row = async (name: string) =>
      (await tools.getByRole('button', { name, exact: true }).boundingBox())!.y;
    expect.soft(await row('Zoom in'), `zoom buttons, ${width}×${height}`).toBe(await row('Zoom out'));
    const before = await places();
    await page.getByRole('button', { name: 'Back 100 ms', exact: true }).click();
    await expect(tools.locator('output small')).toHaveText(/ s\)$/);
    expect.soft(await places(), `${width}×${height}`).toEqual(before);
  }
});

test('FR-REP-002 NFR-PORT-002 a History replay does not build the score trend chart again @viewing', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await openHistory(page);
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Shot 1 replay', exact: true })).toBeVisible();
  const chart = page.locator('figure.stats-trend .stats-plot');
  await expect(chart.locator('.uplot')).toHaveCount(1);
  // Each replay frame renders the History view again. Before the fix, each
  // render built a new chart, and in WebKit the page scroll position moved,
  // so a click on Next shot missed the button.
  await chart.evaluate((element) => {
    const window_ = window as unknown as { trendBuilds: number };
    window_.trendBuilds = 0;
    new MutationObserver((records) => {
      for (const record of records)
        for (const node of record.addedNodes)
          if (node instanceof HTMLElement && node.classList.contains('uplot')) window_.trendBuilds += 1;
    }).observe(element, { childList: true });
  });
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-replay-active', 'true');
  await page.waitForTimeout(1_000);
  expect(await page.evaluate(() => (window as unknown as { trendBuilds: number }).trendBuilds)).toBe(0);
});

test('FR-PAR-007 the History session page shows the totals in one place', async ({ page }) => {
  await openFixtureSession(page);
  const analysis = page.locator('section.history-analysis');
  const panel = analysis.getByRole('region', { name: 'Session statistics dashboard' });
  const info = panel.locator('.stats-info');
  await expect(info.locator('[data-info="total"] dd')).toHaveText(
    new RegExp(`^${FIXTURE_TOTAL_TEXT.replace('.', '\\.')} / \\d+$`),
  );
  // The total shows once in the session analysis. The session list keeps the total of each
  // session, and the series and phase tables keep the total of each row: the fixture has one phase.
  const shown = await analysis.evaluate((element, total) => {
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    let count = 0;
    for (let node = walker.nextNode(); node; node = walker.nextNode())
      if (node.textContent?.includes(total) && !node.parentElement?.closest('table')) count += 1;
    return count;
  }, FIXTURE_TOTAL_TEXT);
  expect(shown).toBe(1);
  await expect(panel.locator('.stats-tiles')).toHaveCount(0);
  await expect(analysis.getByRole('definition').filter({ hasText: FIXTURE_TOTAL_TEXT })).toHaveCount(1);
  // The header: the title, the date, the discipline and the ISSF conformity.
  const header = analysis.locator('.history-session-heading');
  await expect(header.getByRole('heading', { name: FIXTURE_TITLE, exact: true })).toBeVisible();
  await expect(header).toContainText(new Date('2026-11-11T10:00:00Z').toLocaleString('en-US'));
  await expect(header).toContainText('10 m Air Pistol');
  await expect(header.getByRole('region', { name: 'ISSF conformity' })).toContainText(
    'Conforms to ISSF rules',
  );
  await expect(analysis.getByRole('definition').filter({ hasText: /^127$/ })).toHaveCount(1);
  // The values of the former tile row are in the info panel.
  await expect(info.locator('[data-info="best"] dd')).toHaveText(/^10\.6 #\d+$/);
  await expect(info.locator('[data-info="worst"] dd')).toHaveText(/^8\.6 #\d+$/);
  await expect(info.locator('[data-info="score_sd"] dd')).toHaveText(/^0\.\d\d$/);
  await expect(info.locator('[data-info="time_per_shot"] dt')).toHaveText('Pace (average time per shot)');
  await expect(info.locator('[data-info="time_per_shot"] dd')).toHaveText('40.0 s');
});

test('FR-MET-011 Reset to default restores each value of the Metrics and graphs panel', async ({ page }) => {
  await openHistory(page);
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  const shotMetrics = page.locator('[aria-label="Selected shot metrics"] dt');
  const panel = page.locator('.history-analysis details.analysis-options');
  await panel.locator('summary').click();
  const preset = panel.getByRole('combobox', { name: 'Metric preset' });
  const controlWindow = panel.getByRole('combobox', { name: 'Control window' });
  const raw = panel.getByRole('checkbox', { name: 'Raw diagnostic metrics' });
  const speedGraph = panel.getByRole('checkbox', { name: 'Show Speed graph' });
  const stored = await page.evaluate(() => localStorage.getItem('oosst.v1.view.analysis.preferences'));
  expect(stored).toBeNull();
  await expect(preset).toHaveValue('default');
  await expect(shotMetrics.first()).toBeVisible();
  const defaultMetrics = await shotMetrics.allTextContents();
  expect(defaultMetrics).toContain('Aiming time');
  // The core defaults, as the panel shows them before a change.
  const defaultWindow = await controlWindow.inputValue();
  expect(defaultWindow).not.toBe('3000');
  await expect(raw).not.toBeChecked();
  await expect(speedGraph).not.toBeChecked();
  // A preset changes the shown metrics at once.
  await preset.selectOption('shot_release');
  await expect(shotMetrics.first()).toHaveText('S2 speed');
  await expect(shotMetrics).not.toContainText(['Aiming time']);
  // Change the control window, the metrics, the graphs and the remaining switch.
  await controlWindow.selectOption('3000');
  await panel.getByRole('checkbox', { name: 'Show Aiming time' }).check();
  await expect(preset).toHaveValue('custom');
  await speedGraph.check();
  await raw.check();
  await panel.getByRole('button', { name: 'Reset to default' }).click();
  const expectDefaults = async () => {
    await expect(preset).toHaveValue('default');
    await expect(controlWindow).toHaveValue(defaultWindow);
    await expect(raw).not.toBeChecked();
    await expect(speedGraph).not.toBeChecked();
    await expect(panel.getByRole('checkbox', { name: 'Show Score vs time graph' })).toBeChecked();
    await expect(panel.getByRole('checkbox', { name: 'Show Aiming time' })).toBeChecked();
    await expect(shotMetrics).toHaveText(defaultMetrics);
  };
  await expectDefaults();
  // The value stays after a reload.
  await page.reload();
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await panel.locator('summary').click();
  await expectDefaults();
});
