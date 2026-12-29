import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';
import { PreviewStream } from './previewStream';
import { openSettings } from './settingsNav';
import { practiceAppSettings } from './appSettings';

// Calibration versions need the library and no simulator (docs/10 §8). The
// test starts its own station, so no session of another test can refuse
// the change. The browser sees one mocked camera with a static preview
// image; the calibration requests go to the station.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 300;
const base = `http://127.0.0.1:${port}`;
const camera = 'e2e-orientation-camera';
const target = 'issf_10m_air_pistol';

let station: ChildProcess | null = null;
let stream: PreviewStream;

test.beforeAll(async ({ request }) => {
  stream = await PreviewStream.start();
  const id = randomUUID();
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port)],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-orientation-${id}.db`),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-orientation-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e-orientation-${id}-app.json`)),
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
  stream.close();
  station?.kill();
  station = null;
});

async function mockCamera(page: Page) {
  await stream.draw(page);
  await page.route('**/api/v1/devices/cameras', (route) =>
    route.fulfill({
      json: [
        {
          id: camera,
          name: 'Orientation test camera',
          path: '/dev/null',
          bus: null,
          driver: null,
          available: true,
          diagnostic: null,
        },
      ],
    }),
  );
  await page.route('**/api/v1/settings', async (route) => {
    const settings = (await (await route.fetch()).json()) as Record<string, unknown>;
    const mode = {
      fourcc: 'MJPG',
      width: 640,
      height: 480,
      interval_numerator: 1,
      interval_denominator: 100,
    };
    await route.fulfill({ json: { ...settings, selected_device_id: camera, modes: { [camera]: mode } } });
  });
  await page.route(`**/api/v1/devices/cameras/${camera}/**`, (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith('/preview')) return route.continue({ url: stream.url });
    if (path.endsWith('/modes')) return route.fulfill({ json: { formats: [], usb: null } });
    if (path.endsWith('/controls')) return route.fulfill({ json: [] });
    return route.fulfill({ json: null });
  });
}

/** The rotation (degrees), the scale and the mirror state of the computed CSS transform. */
async function turn(page: Page): Promise<{ degrees: number; scale: number; mirrored: boolean }> {
  const matrix = await page
    .locator('.camera-preview-oriented')
    .evaluate((element) => new DOMMatrixReadOnly(getComputedStyle(element).transform));
  return {
    degrees: Math.round((Math.atan2(matrix.b, matrix.a) * 180) / Math.PI),
    scale: Math.round(Math.hypot(matrix.a, matrix.b) * 100) / 100,
    mirrored: matrix.a * matrix.d - matrix.b * matrix.c < 0,
  };
}

// A test can end while a route handler still waits for `route.fetch()`.
// Playwright reports that as an error outside of the tests.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

test('FR-CAL-015 manual orientation and roll create a version and turn the preview', async ({
  page,
  request,
}) => {
  await mockCamera(page);
  await page.goto(`${base}/`);
  await openSettings(page, 'Calibration');
  await page.getByRole('button', { name: 'Start preview' }).click();
  await expect(page.locator('.camera-preview-image')).toBeVisible();
  const section = page.getByRole('region', { name: 'Orientation by hand', exact: true });
  const versions = section.getByRole('list', { name: 'Calibration versions' });
  await expect(versions).toContainText('No calibration versions yet.');
  await expect.poll(() => turn(page)).toEqual({ degrees: 0, scale: 1, mirrored: false });

  // The roll range comes from the settings schema (−45..45). An invalid roll is not sent.
  const roll = section.getByLabel('Roll (degrees)');
  await roll.fill('46');
  await roll.blur();
  await expect(section.getByRole('alert')).toHaveText('Enter a roll from -45° to 45°.');
  // FR-SET-001: no Apply button; each valid change applies at once and creates a version.
  await expect(section.getByRole('button', { name: 'Apply orientation' })).toHaveCount(0);
  await expect(versions).toContainText('No calibration versions yet.');

  await roll.fill('5');
  await roll.blur();
  await expect(versions.getByRole('listitem')).toHaveCount(1);
  await section.getByLabel('Rotation (clockwise)').selectOption('90');
  await expect(versions.getByRole('listitem')).toHaveCount(2);
  await expect(versions.getByRole('listitem').first()).toContainText('manual · rotation 90° · roll 5°');
  // Rotate 90 clockwise and roll 5: the 4:3 image shrinks to fit.
  await expect.poll(() => turn(page)).toEqual({ degrees: 95, scale: 0.75, mirrored: false });

  await section.getByLabel('Mirror vertically').check();
  await expect(versions.getByRole('listitem')).toHaveCount(3);
  await section.getByLabel('Rotation (clockwise)').selectOption('180');
  await expect(versions.getByRole('listitem')).toHaveCount(4);
  await roll.fill('0');
  await roll.blur();
  await expect(versions.getByRole('listitem')).toHaveCount(5);
  await expect.poll(() => turn(page)).toEqual({ degrees: 180, scale: 1, mirrored: true });

  const current = (await (
    await request.get(`${base}/api/v1/calibration-profiles/current?target_id=${target}`)
  ).json()) as {
    version: { reason: string; params: { orientation: Record<string, unknown>; roll_deg: number } };
  };
  expect(current.version.reason).toBe('manual');
  expect(current.version.params.orientation).toEqual({ rotate: 180, mirror_h: false, mirror_v: true });
  expect(current.version.params.roll_deg).toBe(0);
});

test('FR-CAL-015 the roll can change during a session, and a refused change shows next to the fields', async ({
  page,
  request,
}) => {
  await mockCamera(page);
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title: 'Roll during a session', target_id: target, input_mode: 'simulator' },
  });
  expect(created.ok(), await created.text()).toBe(true);
  await page.goto(`${base}/`);
  await openSettings(page, 'Calibration');
  const section = page.getByRole('region', { name: 'Orientation by hand', exact: true });
  const versions = section.getByRole('list', { name: 'Calibration versions' }).getByRole('listitem');
  const roll = section.getByLabel('Roll (degrees)');

  await roll.fill('6.4');
  await roll.press('Enter');
  await expect(versions.first()).toContainText('roll 6.4°');
  await expect(section.getByRole('alert')).toHaveCount(0);

  // The message is directly below the fields, above the list of versions.
  const path = '**/api/v1/calibration-profiles/current';
  await page.route(path, (route) =>
    route.fulfill({
      status: 409,
      json: { error: { code: 'conflict', message: 'Simulator mode has no calibration versions' } },
    }),
  );
  await roll.fill('2');
  await roll.press('Enter');
  await expect(section.locator('.settings-fields + [role="alert"]')).toHaveText(
    'Could not save the orientation: Simulator mode has no calibration versions',
  );
});
