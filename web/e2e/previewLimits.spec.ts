import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';
import { openSettings, selectSettingsGroup } from './settingsNav';
import { practiceAppSettings } from './appSettings';

// FR-SET-001: the preview limits of this browser (`preview.max_fps`,
// `preview.max_width`, scope client) go to the station as query parameters
// of the MJPEG preview. The station sends frames no wider than the limit.
// The test starts its own station with the simulated 640 × 480 MJPEG
// camera of `testdata/scenarios/basic_ap10.json` on its own port.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 210;
const base = `http://127.0.0.1:${port}`;
let station: ChildProcess | null = null;

test.beforeAll(async ({ request }) => {
  const id = randomUUID();
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    [
      '--no-open',
      '--port',
      String(port),
      '--simulate',
      join('..', 'testdata', 'scenarios', 'basic_ap10.json'),
    ],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-preview-${id}`, 'oosst.db'),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-preview-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e-preview-${id}-app.json`)),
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

test('FR-SET-001 preview width limit of this browser reduces the preview frame', async ({ page }) => {
  await page.goto(`${base}/`);
  await openSettings(page, 'Camera');
  await page.getByRole('button', { name: 'Start preview' }).click();
  const image = page.getByRole('img', { name: 'Live frame from the selected camera' });
  await expect(image).toBeVisible();
  await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(640);
  await expect(image).toHaveAttribute('data-source', /max_fps=25&max_width=640&/);

  const width = page.getByLabel('Maximum preview width in px (this browser)');
  await width.fill('100');
  await expect(width).toHaveAttribute('aria-invalid', 'true');
  await expect(page.getByText('Enter a whole number from 160 to 1920.')).toBeVisible();
  await width.fill('320');
  const fps = page.getByLabel('Maximum preview fps (this browser)');
  await fps.fill('10');
  // FR-SET-001: a valid value applies when its field loses the focus.
  await fps.blur();
  await expect(image).toHaveAttribute('data-source', /max_fps=10&max_width=320&/);
  await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(320);

  // The limits stay for this browser after a reload.
  await page.reload();
  await openSettings(page, 'Camera');
  await expect(page.getByLabel('Maximum preview width in px (this browser)')).toHaveValue('320');
});

// The camera of this station is simulated: the test is the same on each
// computer, and it does not open the camera of the computer.
test('FR-CAP-005 FR-SET-001 the Camera page applies a mode, and the Detection page locks the scale', async ({
  page,
}) => {
  await page.goto(`${base}/`);
  await openSettings(page, 'Sound');
  await expect(page.getByRole('heading', { name: 'Microphone level' })).toBeVisible();
  await expect(page.getByLabel('Input device')).toBeVisible();
  await selectSettingsGroup(page, 'Camera');
  await expect(page.getByRole('heading', { level: 1, name: 'Camera', exact: true })).toBeVisible();
  await expect(page.getByLabel('Device', { exact: true })).toBeVisible();
  await expect(page.locator('.device-picker-row .device-state-ready')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Capture mode' })).toBeVisible();
  await expect(page.getByLabel('Pixel format')).toBeVisible();
  await expect(page.getByLabel('Resolution')).toHaveValue('640x480');
  // FR-SET-001: a select applies the capture mode at once. Select another
  // frame rate, then the shown one again, so the station stores the shown mode.
  const rate = page.getByLabel('Frame rate');
  const shown = await rate.inputValue();
  const options = await rate
    .locator('option')
    .evaluateAll((items) =>
      items.map((item) => ({ value: (item as HTMLOptionElement).value, text: item.textContent ?? '' })),
    );
  const other = options.find((option) => option.value !== shown);
  const first = options.find((option) => option.value === shown);
  const note = page.locator('.active-mode-note');
  for (const option of [other, first]) {
    await rate.selectOption(option?.value ?? '');
    await expect(note).toContainText('Active:');
    await expect(note).toContainText(Number.parseFloat(option?.text ?? '').toString());
  }
  // The target detection and the scale lock are on the Detection page only.
  await expect(page.getByRole('button', { name: 'Find target' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Lock scale' })).toHaveCount(0);
  await expect(page.getByLabel('Zero X (mm)')).toBeHidden();
  await selectSettingsGroup(page, 'Detection');
  await page.getByRole('button', { name: 'Find target' }).click();
  await expect(page.locator('.detection-result')).toContainText('Dark circle');
  // The lock uses the newest camera frame; when none is recent enough, the
  // station asks for a retry (docs/13 §7.1). Retry the click, not the result.
  await expect(async () => {
    await page.getByRole('button', { name: 'Lock scale' }).click();
    await expect(page.locator('.scale-lock-value')).toContainText('px/mm', { timeout: 2_000 });
  }).toPass({ timeout: 15_000 });
});
