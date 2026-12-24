import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// The camera preview of the Settings view (docs/13 §7.1): the focus bar
// (FR-CAL-003) and the fixed position (FR-SET-013), in the simple mode. The test starts its own station on its own port, with the
// simulated camera of `testdata/scenarios/basic_ap10.json` and a sharp lens.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 230;
const base = `http://127.0.0.1:${port}`;
let station: ChildProcess | null = null;

test.beforeAll(async ({ request }) => {
  const id = randomUUID();
  const scenario = JSON.parse(
    readFileSync(join('..', 'testdata', 'scenarios', 'basic_ap10.json'), 'utf8'),
  ) as { lighting: Record<string, number> };
  scenario.lighting.blur_sigma = 0.3;
  const scenarioPath = join(tmpdir(), `oosst-e2e-camera-${id}-scenario.json`);
  writeFileSync(scenarioPath, JSON.stringify(scenario));
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port), '--simulate', scenarioPath],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-camera-${id}.db`),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-camera-${id}.json`),
        OOSST_APP_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-camera-${id}-app.json`),
      },
      stdio: 'ignore',
    },
  );
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
      timeout: 30_000,
    })
    .toBe(true);
});

test.afterAll(() => {
  station?.kill();
  station = null;
});

test('FR-CAL-003 the focus bar follows the simulated camera and keeps the best value', async ({ page }) => {
  await page.goto(`${base}/`);
  await openSettings(page, 'Camera');
  const bar = page.getByRole('meter', { name: 'Focus' });
  await expect(bar).toHaveCount(0);
  await page.getByRole('button', { name: 'Start preview' }).click();
  // The simulated image is sharp: its edge is less than 2 px wide.
  await expect(page.getByText('The image is sharp.')).toBeVisible({ timeout: 20_000 });
  expect(Number(await bar.getAttribute('aria-valuenow'))).toBeGreaterThanOrEqual(64);
  await expect(page.getByText(/^Best value \d+ % · edge width 1\.\d px$/)).toBeVisible();
  // The simulated shooter lowers the pistol between two shots: no old value stays.
  await expect(page.getByText('The station does not find the black disc.')).toBeVisible({
    timeout: 25_000,
  });
  await expect(page.getByText(/^Best value \d+ % · edge width -- px$/)).toBeVisible();
  await page.getByRole('button', { name: 'Stop preview' }).click();
  await expect(bar).toHaveCount(0);
});

for (const { name, width, height } of [
  { name: 'laptop', width: 1366, height: 768 },
  { name: 'tablet', width: 820, height: 1180 },
  { name: 'phone', width: 390, height: 844 },
]) {
  test(`FR-SET-013 the preview stays in view while the user changes a camera control (${name})`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height });
    await page.goto(`${base}/`);
    await openSettings(page, 'Camera');
    await page.getByRole('button', { name: 'Start preview' }).click();
    const image = page.getByRole('img', { name: 'Live frame from the selected camera' });
    await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(640);
    // Each driver control and the capture mode, down to the end of the page.
    for (const control of [
      page.getByRole('slider', { name: 'Brightness' }),
      page.getByLabel('Power Line Frequency'),
      page.getByRole('button', { name: 'Restore Defaults' }),
      page.getByLabel('Frame rate'),
    ]) {
      await control.focus();
      await control.evaluate((element) => element.scrollIntoView({ block: 'nearest' }));
      const frame = (await image.boundingBox())!;
      const box = (await control.boundingBox())!;
      expect(frame.y).toBeGreaterThanOrEqual(0);
      expect(frame.y + frame.height).toBeLessThanOrEqual(height);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      // The control is beside or below the preview, not behind it.
      expect(box.x + box.width <= frame.x || box.y >= frame.y + frame.height).toBe(true);
    }
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow).toBeLessThanOrEqual(0);
  });
}

test('FR-SET-013 the preview continues after a change of the capture mode', async ({ page }) => {
  await page.goto(`${base}/`);
  await openSettings(page, 'Camera');
  await page.getByRole('button', { name: 'Start preview' }).click();
  const image = page.getByRole('img', { name: 'Live frame from the selected camera' });
  await expect(page.getByText(/^Delivered [\d.]+ of 100 fps/)).toBeVisible({ timeout: 15_000 });
  const rate = page.getByLabel('Frame rate');
  await rate.selectOption({ label: '50 fps' });
  await expect(page.getByText(/^Delivered [\d.]+ of 50 fps/)).toBeVisible({ timeout: 15_000 });
  await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(640);
  await expect(page.getByRole('button', { name: 'Stop preview' })).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await rate.selectOption({ label: '100 fps' });
  await expect(page.getByText(/^Delivered [\d.]+ of 100 fps/)).toBeVisible({ timeout: 15_000 });
});

test('FR-CAP-002 the camera ends in the mode that the user selected last', async ({ page }) => {
  const sent: number[] = [];
  let release = () => {};
  const first = new Promise<void>((done) => (release = done));
  await page.route('**/api/v1/devices/cameras/*/mode', async (route) => {
    const mode = route.request().postDataJSON() as { interval_numerator: number };
    sent.push(mode.interval_numerator);
    if (sent.length === 1) await first;
    await route.fulfill({ json: mode });
  });
  await page.goto(`${base}/`);
  await openSettings(page, 'Camera');
  const rate = page.getByLabel('Frame rate');
  await rate.selectOption({ label: '50 fps' });
  await expect.poll(() => sent).toEqual([2]);
  // Two more selections while the first change runs: only the last one follows.
  await rate.selectOption({ label: '25 fps' });
  await rate.selectOption({ label: '100 fps' });
  release();
  await expect.poll(() => sent).toEqual([2, 1]);
  await expect(rate.locator('option:checked')).toHaveText('100 fps');
});
