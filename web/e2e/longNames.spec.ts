import { randomUUID } from 'node:crypto';
import { expect, test, type Page } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * FR-UI-013: a name of 80 characters without a space does not make a view
 * wider than the window, on a computer, a tablet and a phone. The test makes
 * its own shooter, equipment profile and sessions, and deletes them. The
 * lane name comes from a changed answer: other tests use the same station.
 */

const WIDTHS = [1280, 820, 390];
const long = `${'W'.repeat(72)}${randomUUID().slice(0, 8)}`;

/** The width that is outside the window, for each window width. */
async function expectNoOverflow(page: Page, view: string) {
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 800 });
    await expect
      .poll(() => page.evaluate(() => [window.innerWidth, document.documentElement.scrollWidth]), {
        message: `${view} at ${width} px`,
      })
      .toEqual([width, width]);
  }
  await page.setViewportSize({ width: 1280, height: 800 });
}

test('FR-UI-013 a long name does not make a view wider than the window', async ({ page, request }) => {
  const act = (name: string) => request.post('/api/v1/session/action', { data: { name } });
  const create = async (path: string, data: object) => {
    const answer = await request.post(path, { data });
    expect(answer.ok(), `${path}: ${await answer.text()}`).toBe(true);
    return (await answer.json()) as Record<string, unknown>;
  };
  const idOf = async (list: 'shooters' | 'equipment') => {
    const answer = await request.get(`/api/v1/${list}`);
    const rows = ((await answer.json()) as Record<string, { id: string; name: string }[]>)[list];
    return rows.find((row) => row.name === long)!.id;
  };
  const sessions: string[] = [];
  await create('/api/v1/shooters', { name: long });
  await create('/api/v1/equipment', { name: long });
  const [shooter, equipment] = [await idOf('shooters'), await idOf('equipment')];
  try {
    for (const title of [long, `Short ${long.slice(-8)}`]) {
      await act('session.end');
      await create('/api/v1/session', { title, shooter_id: shooter, input_mode: 'simulator' });
      await act('session.start');
      const state = async () =>
        (await (await request.get('/api/v1/session')).json()) as { session_id: string; shots: unknown[] };
      sessions.push((await state()).session_id);
      if (title === long) {
        for (const [view, address] of [
          ['Live', '/'],
          ['Coach', '/coach'],
        ]) {
          await page.goto(address);
          await expect(page.getByText(long).first()).toBeVisible();
          await expectNoOverflow(page, view);
        }
        // The Coach view shows the complete title.
        await page.setViewportSize({ width: 390, height: 800 });
        const title = (await page.locator('.coach-session strong').boundingBox())!;
        const panel = (await page.locator('.coach-session').boundingBox())!;
        expect(title.x + title.width).toBeLessThanOrEqual(panel.x + panel.width);
      }
      await expect
        .poll(async () => {
          await act('sim.shot');
          return (await state()).shots.length;
        })
        .toBeGreaterThan(0);
      await act('session.end');
    }
    const lane = 'W'.repeat(40);
    await page.route(/\/history\/sessions\/[^/?]+$/, async (route) => {
      const answer = await route.fetch();
      const detail = (await answer.json()) as Record<string, unknown>;
      await route.fulfill({ response: answer, json: { ...detail, lane: { name: lane, number: 1 } } });
    });
    await page.goto('/#history');
    const rows = page.locator('.history-session');
    await rows.filter({ hasText: `Short ${long.slice(-8)}` }).click();
    // The list of the other sessions has the long title as an option.
    await expect(page.locator('.session-compare option').filter({ hasText: long })).toHaveCount(1);
    await expectNoOverflow(page, 'History, short name');
    // The two rows have the long name of the shooter.
    await rows.filter({ has: page.locator('strong', { hasText: long }) }).click();
    await expect(page.getByRole('heading', { name: long })).toBeVisible();
    await expect(page.locator('.history-session-heading p').filter({ hasText: lane })).toBeVisible();
    await expectNoOverflow(page, 'History, long name');
    await openSettings(page, 'Library');
    await expect(page.locator('.shooter-identity strong').filter({ hasText: long })).toHaveCount(2);
    await expectNoOverflow(page, 'Library');
    // The name does not go below the buttons of its row.
    for (const row of await page.locator('.shooter-row').filter({ hasText: long }).all()) {
      const name = (await row.locator('strong').boundingBox())!;
      const button = (await row.getByRole('button').first().boundingBox())!;
      expect(name.x + name.width <= button.x || name.y + name.height <= button.y).toBe(true);
    }
  } finally {
    await act('session.end');
    for (const id of sessions) await request.delete(`/api/v1/sessions/${id}`);
    await request.delete(`/api/v1/shooters/${shooter}`);
    await request.delete(`/api/v1/equipment/${equipment}`);
  }
});
