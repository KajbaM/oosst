/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * History shooter filter and progress (FR-HIST-001…004). The history API
 * is mocked, so the test never changes the shared station library.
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
    fire: 'dry',
  },
  {
    id: 's2',
    title: 'Ana two',
    shooter_id: 'ana',
    date: day(2),
    total: 5751,
    series: [960, 961],
    fire: 'air',
  },
  { id: 's3', title: 'Bor one', shooter_id: 'bor', date: day(2), total: 5500, series: [920], fire: 'dry' },
];
const analysis = {
  shots: 60,
  total_int: 0,
  total_tenths: 0,
  average_tenths: 95,
  inner_tens: 0,
  series_tenths: [],
};

async function mock(page: Page) {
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
      json: sessions.map((session) => ({
        id: session.id,
        title: session.title,
        date: session.date,
        shooter_id: session.shooter_id,
        discipline_id: 'issf_10m_air_pistol',
        preset_id: 'issf_ap_qual',
        preset_name: 'ISSF AP qualification',
        fire_mode: session.fire,
        shots: 60,
        total_tenths: session.total,
        average_tenths: session.total / 60,
        series_tenths: session.series,
        mean_radius_mm: 5,
        complete: true,
        metrics: { aiming_time_s: 5 },
      })),
    }),
  );
  await page.route(/\/api\/v1\/history\/sessions$/, (route) =>
    route.fulfill({
      json: sessions.map((session) => ({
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

  // Calendar: 60 shots on each session day; dry 50 %, live 50 %.
  const calendar = progress.getByRole('figure', { name: 'Training calendar' });
  await expect(calendar.locator(`[data-date="${day(9)}"]`)).toHaveAttribute('data-shots', '60');
  await expect(calendar).toContainText('dry 50.0 %');

  // Grouping by month gives at most two points.
  await progress.getByLabel('Group by').selectOption('month');
  await expect.poll(async () => Number(await progress.getAttribute('data-points'))).toBeLessThanOrEqual(2);
});
