import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// The camera preview of the Settings view: the focus bar (FR-CAL-003,
// docs/13 §7.1). The test starts its own station on its own port, with the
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
