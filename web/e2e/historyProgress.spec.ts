/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History shooter filter and progress (FR-HIST-001…004). The history API
 * is mocked, so the test never changes the shared station library. The
 * progress view is the Progress sub-tab of History (change
 * `history-progress-tab`).
 */

const today = new Date();
const day = (offset: number) => {
  const date = new Date(Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate() - offset));
  return date.toISOString().slice(0, 10);
};
const sessions = [
  {
    id: 's1',
    title: 'Ana one',
    shooter_id: 'ana',
    date: day(9),
    total: 5704,
    series: [986, 950],
    // Fewer tenths than `s2`, but more whole points (FR-SCO-010).
    points: 552,
    seriesPoints: [96, 92],
    fire: 'dry',
  },
  {
    id: 's2',
    title: 'Ana two',
    shooter_id: 'ana',
    date: day(2),
    total: 5751,
    series: [960, 961],
    points: 549,
    seriesPoints: [93, 94],
    fire: 'air',
  },
  {
    id: 's3',
    title: 'Bor one',
    shooter_id: 'bor',
    date: day(2),
    total: 5500,
    series: [920],
    points: 530,
    seriesPoints: [89],
    fire: 'dry',
  },
];
/** Three disciplines for the bests table, with long session titles. */
const DISCIPLINES = ['issf_10m_air_pistol', 'issf_10m_air_rifle', 'issf_25m_rapid_fire_pistol'];
const disciplineOf = (index: number) => DISCIPLINES[index % DISCIPLINES.length];
const analysis = {
  shots: 60,
  total_int: 0,
  total_tenths: 0,
  average_tenths: 95,
  inner_tens: 0,
  series_tenths: [],
};

async function mock(
  page: Page,
  options: { disciplines?: boolean; simulated?: string; sighters?: string[] } = {},
) {
  await page.route(/\/api\/v1\/shooters/, (route) =>
    route.fulfill({
      json: {
        shooters: [
          { id: 'ana', name: 'Ana' },
          { id: 'bor', name: 'Bor' },
        ],
      },
    }),
  );
  await page.route(/\/api\/v1\/history\/progress$/, (route) =>
    route.fulfill({
      json: sessions.map((session, index) => ({
        id: session.id,
        title: session.title,
        date: session.date,
        started_utc: `${session.date}T10:00:00.000Z`,
        shooter_id: session.shooter_id,
        discipline_id: options.disciplines ? disciplineOf(index) : 'issf_10m_air_pistol',
        preset_id: 'issf_ap_qual',
        preset_name: 'ISSF AP qualification',
        input_mode: session.id === options.simulated ? 'simulator' : 'camera',
        fire_mode: session.fire,
        shots: 60,
        total_tenths: session.total,
        average_tenths: session.total / 60,
        series_tenths: session.series,
        total_int: session.points,
        average_int: session.points / 60,
        series_int: session.seriesPoints,
        mean_radius_mm: 5,
        complete: true,
        metrics: { aiming_time_s: 5 },
        // The answer of the station for a session with only sighters.
        ...(options.sighters?.includes(session.id)
          ? {
              result_shots: 0,
              total_tenths: 0,
              average_tenths: null,
              series_tenths: [],
              total_int: 0,
              average_int: null,
              series_int: [],
              mean_radius_mm: null,
              complete: false,
              metrics: {},
            }
          : { result_shots: 60 }),
      })),
    }),
  );
  await page.route(/\/api\/v1\/history\/sessions$/, (route) =>
    route.fulfill({
      json: sessions.map((session, index) => ({
        id: session.id,
        title: session.title,
        target_id: 'issf_10m_air_pistol',
        input_mode: 'simulator',
        status: 'ended',
        elapsed_us: 10_000_000,
        started_utc: `${session.date}T10:00:00Z`,
        updated_utc: `${session.date}T11:00:00Z`,
        analysis,
        discipline_id: 'issf_10m_air_pistol',
        preset_id: 'issf_ap_qual',
        preset_name: 'ISSF AP qualification',
        shooter_id: session.shooter_id,
        fire_mode: session.fire,
        ...(options.disciplines ? { discipline_id: disciplineOf(index) } : {}),
      })),
    }),
  );
}

test('FR-HIST-001 FR-HIST-002 FR-HIST-003 FR-HIST-004 History shooter filter, progress, bests and calendar', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await mock(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('tab', { name: 'Progress', exact: true }).click();
  const progress = page.getByRole('region', { name: 'Progress' });
  await expect(progress).toHaveAttribute('data-points', '3');

  // Shooter filter: Ana's two sessions.
  await page.getByLabel('Shooter', { exact: true }).selectOption({ label: 'Ana' });
  await expect(page.locator('.history-scope-count')).toContainText('2 of 3');
  await expect(progress).toHaveAttribute('data-points', '2');

  // Personal bests of Ana: total 575.1, series 98.6, average per 10 shots 95.85.
  const bests = progress.getByRole('table', { name: 'Personal bests' });
  await expect(bests.locator('tbody tr')).toHaveCount(1);
  await expect(bests).toContainText('575.1');
  await expect(bests).toContainText('98.6');
  await expect(bests).toContainText('95.85');

  // FR-SCO-010 "Integer bests": the whole points decide, so the best total is of the other session.
  await page.getByRole('button', { name: 'Integer scores' }).click();
  await expect(bests.locator('tbody td').nth(2)).toHaveText(/^552 .*Ana one$/);
  await expect(bests.locator('tbody td').nth(3)).toHaveText(/^96 .*Ana one$/);
  await expect(bests.locator('tbody td').nth(4)).toHaveText(/^92\.00 .*Ana one$/);
  await page.getByRole('button', { name: 'Decimal scores' }).click();
  await expect(bests.locator('tbody td').nth(2)).toHaveText(/^575\.1 .*Ana two$/);

  // Calendar: 60 shots on each session day; dry 50 %, live 50 %.
  const calendar = progress.getByRole('figure', { name: 'Training calendar' });
  await expect(calendar.locator(`[data-date="${day(9)}"]`)).toHaveAttribute('data-shots', '60');
  // The text of a day has the date format of the browser, as the bests table.
  const dayText = await page.evaluate(
    (date) =>
      new Intl.DateTimeFormat(undefined, { year: 'numeric', month: '2-digit', day: '2-digit' }).format(
        new Date(`${date}T12:00`),
      ),
    day(9),
  );
  await expect(calendar.locator(`[data-date="${day(9)}"]`)).toHaveAttribute('title', `${dayText}: 60 shots`);
  await expect(calendar).toContainText('dry 50.0 %');

  // Grouping by month gives at most two points.
  await progress.getByLabel('Group by').selectOption('month');
  await expect.poll(async () => Number(await progress.getAttribute('data-points'))).toBeLessThanOrEqual(2);

  // FR-UI-002: this browser keeps the value and the grouping.
  await progress.getByLabel('Value').selectOption('mean_radius');
  await page.reload();
  await expect(progress.getByLabel('Value')).toHaveValue('mean_radius');
  await expect(progress.getByLabel('Group by')).toHaveValue('month');
});

test('FR-HIST-006 Sessions with the simulator count only on request', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await mock(page, { simulated: 's2' });
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('tab', { name: 'Progress', exact: true }).click();
  const progress = page.getByRole('region', { name: 'Progress' });
  const total = progress.getByRole('table', { name: 'Personal bests' }).locator('tbody td').nth(2);
  const calendarDay = progress.locator(`[data-date="${day(2)}"]`);
  const include = progress.getByRole('checkbox', { name: 'Include 1 session with the simulator' });
  await expect(include).not.toBeChecked();
  await expect(progress).toHaveAttribute('data-points', '2');
  await expect(total).toHaveText(/^570\.4 .*Ana one$/);
  await expect(calendarDay).toHaveAttribute('data-shots', '60');

  await include.check();
  await expect(progress).toHaveAttribute('data-points', '3');
  await expect(total).toHaveText(/^575\.1 .*Ana two$/);
  await expect(calendarDay).toHaveAttribute('data-shots', '120');
  await page.reload();
  await expect(include).toBeChecked();

  // Bor has no session with the simulator, so there is no choice.
  await page.getByLabel('Shooter', { exact: true }).selectOption({ label: 'Bor' });
  await expect(progress).toHaveAttribute('data-points', '1');
  await expect(include).toHaveCount(0);
});

test('FR-HIST-002 FR-HIST-003 Progress names the sessions with only sighters', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await mock(page, { sighters: ['s2', 's3'] });
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('tab', { name: 'Progress', exact: true }).click();
  const progress = page.getByRole('region', { name: 'Progress' });
  await expect(progress).toHaveAttribute('data-points', '1');
  await expect(progress).toContainText('2 sessions have only sighters. Sighters are not a result');
  const bests = progress.getByRole('table', { name: 'Personal bests' }).locator('tbody tr');
  await expect(bests).toHaveCount(1);

  // Bor has only this session.
  await page.getByLabel('Shooter', { exact: true }).selectOption({ label: 'Bor' });
  await expect(progress).toContainText('1 session has only sighters.');
  await expect(bests).toHaveText('No bests in this scope.');
});

test('FR-HIST-002 Sub-tabs: Sessions first, Progress after a reload, one sidebar', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await mock(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  const tabs = page.getByRole('tablist', { name: 'History views' });
  const sessionsTab = tabs.getByRole('tab', { name: 'Sessions', exact: true });
  const progressTab = tabs.getByRole('tab', { name: 'Progress', exact: true });
  await expect(sessionsTab).toHaveAttribute('aria-selected', 'true');
  await expect(progressTab).toHaveAttribute('aria-selected', 'false');
  await expect(page.getByRole('tabpanel', { name: 'Sessions' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Progress' })).toHaveCount(0);

  // The sidebar has only the filters and the session list on both sub-tabs.
  const sidebar = page.getByRole('complementary', { name: 'Saved sessions' });
  const allowed = new Set(['history-lock', 'history-scope', 'history-filter', 'history-empty', 'ul']);
  const otherParts = async () =>
    (
      await sidebar.evaluate((element) =>
        Array.from(element.children).map((child) => child.className || child.tagName.toLowerCase()),
      )
    ).filter((part) => !allowed.has(part));
  await expect(sidebar.locator('.history-scope')).toBeVisible();
  await expect(sidebar.getByRole('button', { name: /Ana one/ })).toBeVisible();
  expect(await otherParts()).toEqual([]);
  await expect(sidebar.getByRole('region', { name: 'Progress' })).toHaveCount(0);

  // The arrow keys move between the sub-tabs, as in the main tab bar.
  await sessionsTab.focus();
  await page.keyboard.press('ArrowRight');
  await expect(progressTab).toBeFocused();
  await expect(progressTab).toHaveAttribute('aria-selected', 'true');
  const panel = page.getByRole('tabpanel', { name: 'Progress' });
  await expect(panel.getByRole('region', { name: 'Progress' })).toHaveAttribute('data-points', '3');
  expect(await otherParts()).toEqual([]);
  await expect(sidebar.getByRole('region', { name: 'Progress' })).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.history.tab'))).toBe('progress');

  // The choice of this browser stays after a reload.
  await page.reload();
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(progressTab).toHaveAttribute('aria-selected', 'true');
  const progress = page.getByRole('region', { name: 'Progress' });
  await expect(progress).toHaveAttribute('data-points', '3');

  // A filter change changes the progress points.
  await page.getByLabel('Shooter', { exact: true }).selectOption({ label: 'Bor' });
  await expect(progress).toHaveAttribute('data-points', '1');

  // A click on a session of the list opens it on the Sessions sub-tab.
  await sidebar.getByRole('button', { name: /Bor one/ }).click();
  await expect(sessionsTab).toHaveAttribute('aria-selected', 'true');
});

/** The text of the bests table that is cut: a cell narrower than its text. */
async function clippedBests(page: Page): Promise<string[]> {
  return page.evaluate(() => {
    const findings: string[] = [];
    const table = document.querySelector<HTMLTableElement>('table[aria-label="Personal bests"]');
    if (!table) return ['no bests table'];
    for (const cell of table.querySelectorAll<HTMLElement>('th, td')) {
      if (cell.scrollWidth > cell.clientWidth + 1)
        findings.push(`cell "${cell.textContent?.trim()}" is clipped`);
    }
    let area = table.parentElement;
    while (area && getComputedStyle(area).overflowX === 'visible') area = area.parentElement;
    const box = table.getBoundingClientRect();
    if (area && box.width > area.clientWidth + 1 && !/auto|scroll/.test(getComputedStyle(area).overflowX))
      findings.push('the table is clipped by its panel');
    if (document.documentElement.scrollWidth > window.innerWidth)
      findings.push('the page scrolls horizontally');
    return findings;
  });
}

for (const [width, height] of [
  [1280, 800],
  [820, 1180],
]) {
  test(`FR-HIST-003 Bests table is not clipped at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.addInitScript(() => localStorage.setItem('oosst.v1.view.history.tab', 'progress'));
    await mock(page, { disciplines: true });
    await page.goto('/');
    await page.getByRole('tab', { name: 'History' }).click();
    const bests = page.getByRole('table', { name: 'Personal bests' });
    await expect(bests.locator('tbody tr')).toHaveCount(3);
    for (const header of [
      'Discipline',
      'Session mode',
      'Best total',
      'Best series',
      'Best average per 10 shots',
    ])
      await expect(bests.getByRole('columnheader', { name: header, exact: true })).toBeVisible();
    await bests.scrollIntoViewIfNeeded();
    expect(await clippedBests(page)).toEqual([]);
  });
}

test('FR-HIST-004 Progress tab layout: full width, 26 weeks in one row, caption on one line', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.history.tab', 'progress'));
  await mock(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  const panel = page.getByRole('tabpanel', { name: 'Progress' });
  const progress = panel.getByRole('region', { name: 'Progress' });
  await expect(progress).toHaveAttribute('data-points', '3');
  const view = await panel.boundingBox();
  const sidebar = await page.getByRole('complementary', { name: 'Saved sessions' }).boundingBox();
  if (!view || !sidebar) throw new Error('History not laid out');
  // The view is next to the sidebar and uses the rest of the page width.
  expect(view.x).toBeGreaterThan(sidebar.x + sidebar.width);
  expect(view.width).toBeGreaterThan(700);
  const parts = [
    progress.getByRole('img', { name: /Progress/ }),
    progress.getByRole('table', { name: 'Personal bests' }),
    progress.getByRole('figure', { name: 'Training calendar' }),
  ];
  for (const part of parts) {
    const box = await part.boundingBox();
    if (!box) throw new Error('part not laid out');
    expect(box.width).toBeGreaterThan(view.width * 0.9);
  }
  // The calendar has 26 or 27 week columns in one row and does not scroll.
  const grid = progress.locator('.training-calendar-grid');
  const columns = await grid.evaluate((element) => {
    const lefts = new Set(
      Array.from(element.children).map((day) => Math.round(day.getBoundingClientRect().left)),
    );
    const tops = new Set(
      Array.from(element.children).map((day) => Math.round(day.getBoundingClientRect().top)),
    );
    return { columns: lefts.size, rows: tops.size, scrolls: element.scrollWidth > element.clientWidth + 1 };
  });
  expect(columns.columns).toBeGreaterThanOrEqual(26);
  expect(columns.rows).toBe(7);
  expect(columns.scrolls).toBe(false);
  // Each month name is above the week with the first day of the month.
  const names = progress.locator('.training-calendar-months span');
  expect(await names.count()).toBeGreaterThanOrEqual(5);
  const first = progress.locator('.training-day[data-date$="-01"]').first();
  const gap = (await first.boundingBox())!.x - (await names.first().boundingBox())!.x;
  expect(Math.abs(gap)).toBeLessThan(1);
  // The caption is on one line.
  const caption = progress.locator('.training-calendar figcaption');
  await expect(caption).toContainText('Last 26 weeks');
  const lines = await caption.evaluate((element) => {
    const range = document.createRange();
    range.selectNodeContents(element);
    return new Set(Array.from(range.getClientRects()).map((rect) => Math.round(rect.top))).size;
  });
  expect(lines).toBe(1);
});
