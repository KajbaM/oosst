import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';
import { stopStation } from './stationProcess';
import { openSettings } from './settingsNav';
import { practiceAppSettings } from './appSettings';

/**
 * Screenshots of the user guide (docs/user/STYLE.md: simulator, 1280 px
 * wide, PNG in docs/user/images). The test runs only with
 * `DOCS_SCREENSHOTS=1`, because it writes into the repository:
 * `DOCS_SCREENSHOTS=1 npx playwright test e2e/docsScreenshots.spec.ts --project shared-station --no-deps`.
 */
test.skip(!process.env.DOCS_SCREENSHOTS, 'set DOCS_SCREENSHOTS=1 to write the user-guide screenshots');

const root = join(process.cwd(), '..');
const images = join(root, 'docs', 'user', 'images');
const binary = join(root, 'target', 'debug', 'oosst-station');
const scenario = join(root, 'testdata', 'scenarios', 'basic_ap10.json');
/** The same scenario without a calibration, as after an installation. */
function newStation(folder: string): string {
  const file = join(folder, 'scenario.json');
  const content = JSON.parse(readFileSync(scenario, 'utf8')) as object;
  writeFileSync(file, JSON.stringify({ ...content, camera: { calibrated: false } }));
  return file;
}

async function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      server.close(() =>
        typeof address === 'object' && address ? resolve(address.port) : reject(new Error('no port')),
      );
    });
  });
}

async function shot(page: Page, name: string) {
  await page.screenshot({ path: join(images, name) });
}

test('user-guide screenshots from the simulator', async ({ page, request }) => {
  test.setTimeout(240_000);
  const folder = join(tmpdir(), `oosst-docs-${randomUUID()}`);
  mkdirSync(folder, { recursive: true });
  const port = await freePort();
  const child: ChildProcess = spawn(
    binary,
    ['--no-open', '--no-tray', '--port', String(port), '--simulate', newStation(folder)],
    {
      env: {
        ...process.env,
        OOSST_HISTORY_PATH: join(folder, 'oosst.db'),
        OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(folder, 'app.json')),
      },
      stdio: 'ignore',
    },
  );
  const base = `http://127.0.0.1:${port}`;
  try {
    await expect
      .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
        timeout: 30_000,
      })
      .toBe(true);
    // Without a lane name, the top bar shows the host name of the computer.
    const named = await request.patch(`${base}/api/v1/settings/app`, {
      data: { station: { lane_name: 'Lane 1' } },
    });
    expect(named.ok()).toBe(true);
    await page.setViewportSize({ width: 1280, height: 800 });

    // Live view of a new station: the start guide.
    await page.goto(`${base}/`);
    await expect(page.getByRole('region', { name: 'Get started' })).toBeVisible();
    await shot(page, 'quick-start-guide.png');

    // The New session dialog.
    await page.getByRole('button', { name: 'New session' }).click();
    await expect(page.getByRole('form', { name: 'New session' })).toBeVisible();
    await shot(page, 'sessions-new-session.png');
    await page.keyboard.press('Escape');

    // Settings: the device cards.
    await openSettings(page, 'Camera');
    const devices = page.getByRole('region', { name: 'Devices' });
    await expect(devices.locator('[data-source-kind]').first()).toBeVisible();
    await devices.scrollIntoViewIfNeeded();
    await shot(page, 'setup-devices.png');

    // Settings: the Sound group in the simple mode, with "Teach your shots".
    await openSettings(page, 'Sound');
    const teach = page.getByRole('region', { name: 'Teach your shots' });
    await expect(teach.getByRole('button', { name: 'Teach live shot' })).toBeVisible();
    // The middle of the window: the level meter above and both teach rows.
    await teach.evaluate((element) => element.scrollIntoView({ block: 'center' }));
    await shot(page, 'setup-sound.png');

    // The Live view with the demo session (quick start, step 4). It comes
    // last, because the session changes the top bar of the other views. The
    // image is also in the README, so it does not have the notice of the demo.
    await page.getByRole('tab', { name: 'Live' }).click();
    await page.getByRole('button', { name: 'Try a demo' }).click();
    await page.getByRole('button', { name: 'Hide this guide' }).click();
    await expect(page.getByTestId('summary-shots')).toHaveText(/^([3-9]|\d\d)$/, { timeout: 120_000 });
    await shot(page, 'quick-start-live.png');
  } finally {
    await stopStation(child, folder);
  }
});
