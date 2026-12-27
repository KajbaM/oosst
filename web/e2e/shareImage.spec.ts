/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { expect, test, type APIRequestContext, type Locator } from '@playwright/test';

// The share image of a session (FR-REP-010) with a real simulator session.

interface Snapshot {
  shots: { number: number }[];
}

async function sessionWithShots(request: APIRequestContext, title: string, shots: number) {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  const shooter = await request.post('/api/v1/shooters', { data: { name: 'Share Shooter' } });
  expect(shooter.ok(), await shooter.text()).toBe(true);
  const { id } = (await shooter.json()) as { id: string };
  const created = await request.post('/api/v1/session', {
    data: {
      title,
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
      preset: 'free_training',
      shooter_id: id,
    },
  });
  expect(created.ok(), await created.text()).toBe(true);
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return ((await (await request.get('/api/v1/session')).json()) as Snapshot).shots.length;
      },
      { timeout: 90_000, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(shots);
  const ended = await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  expect(ended.ok(), await ended.text()).toBe(true);
}

/** The number of different colours in a grid over the image, and its bytes. */
const look = (canvas: Locator) =>
  canvas.evaluate((element: HTMLCanvasElement) => {
    const { data } = element.getContext('2d')!.getImageData(0, 0, element.width, element.height);
    const colors = new Set<number>();
    let sum = 0;
    for (let at = 0; at < data.length; at += 4 * 97) {
      const color = (data[at] << 16) | (data[at + 1] << 8) | data[at + 2];
      colors.add(color);
      sum = (sum * 31 + color) % 1_000_000_007;
    }
    return { colors: colors.size, sum };
  });

test('FR-REP-010 History makes a share image of a session', async ({ page, request }) => {
  test.setTimeout(180_000);
  await sessionWithShots(request, 'Share me', 3);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page
    .getByRole('button', { name: /Share me/ })
    .first()
    .click();
  await page.getByRole('button', { name: 'Share image' }).click();
  const dialog = page.getByRole('dialog', { name: 'Share image' });
  const canvas = dialog.locator('canvas');
  await expect(canvas).toBeVisible();
  await expect(canvas).toHaveAttribute('data-trace', 'true');
  await expect(dialog.getByRole('listitem').first()).not.toBeEmpty();
  const portrait = await look(canvas);
  expect(portrait.colors).toBeGreaterThan(50);

  // The name is private until the user shows it.
  const name = dialog.getByLabel('Show the shooter name');
  await expect(name).not.toBeChecked();
  await name.check();
  await expect.poll(async () => (await look(canvas)).sum).not.toBe(portrait.sum);
  await name.uncheck();
  await expect.poll(async () => (await look(canvas)).sum).toBe(portrait.sum);

  // The number of shots is in the automatic selection; each fact is a choice.
  const facts = dialog.getByRole('group', { name: 'Facts below the target' });
  const texts = dialog.getByRole('listitem');
  await dialog.getByLabel('Headline').selectOption('total');
  await expect(facts.getByLabel(/^\d+ shots$/)).toBeChecked();
  await expect(texts.first()).toHaveText(/^\d+\.\d total$/);
  await dialog.getByLabel('Scores').selectOption('both');
  await expect(texts.first()).toHaveText(/^\d+\.\d \/ \d+ total$/);
  await dialog.getByLabel('Scores').selectOption('integer');
  await expect(texts.first()).toHaveText(/^\d+ total$/);
  await facts.getByLabel(/^\d+ shots$/).uncheck();
  await expect(texts.filter({ hasText: /shots$/ })).toHaveCount(0);
  await facts.getByLabel(/average$/).check();
  await expect(texts.filter({ hasText: /average$/ })).toHaveCount(1);
  // The browser keeps the choices, but not the shooter name.
  await name.check();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Share image' }).click();
  await expect(canvas).toBeVisible();
  await expect(name).not.toBeChecked();
  await expect(dialog.getByLabel('Scores')).toHaveValue('integer');
  await expect(texts.first()).toHaveText(/^\d+ total$/);
  await facts.getByRole('button', { name: 'Automatic selection' }).click();
  await expect(facts.getByLabel(/^\d+ shots$/)).toBeChecked();

  const saved = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'Save image' }).click();
  const file = await saved;
  expect(file.suggestedFilename()).toBe('Share_me-share.png');
  const png = readFileSync(await file.path());
  expect(png.subarray(1, 4).toString()).toBe('PNG');
  expect([png.readUInt32BE(16), png.readUInt32BE(20)]).toEqual([1080, 1350]);

  await dialog.getByLabel('Format').selectOption('story');
  await dialog.getByLabel('Picture').selectOption('shots');
  await expect(canvas).toHaveAttribute('data-trace', 'false');
  await expect(canvas).toHaveJSProperty('height', 1920);
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
});
