import { expect, test, type Page } from '@playwright/test';

/**
 * FR-PRO-003, FR-CAL-016 (docs/13 §3): the readiness indicator of the top
 * bar shows the worst status when no session runs and opens the checklist
 * as a popover. The session and the stream are mocked, so the test never
 * changes the shared station session.
 */

const ended = {
  session_id: 'readiness-fixture',
  status: 'ended',
  title: 'Readiness fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'camera',
  elapsed_us: 0,
  shots: [],
  zero_x_mm: 0,
  zero_y_mm: 0,
};

async function mockSession(page: Page, snapshot: Record<string, unknown> = ended) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.send(JSON.stringify({ type: 'state', data: snapshot }));
  });
}

const mockEnded = (page: Page) => mockSession(page);

type Status = 'ok' | 'warn' | 'fail';

/** A readiness answer with the given status per item. */
function readiness(status: Partial<Record<'camera' | 'microphone' | 'calibration' | 'disk', Status>> = {}) {
  const camera = status.camera ?? 'ok';
  const microphone = status.microphone ?? 'ok';
  const calibration = status.calibration ?? 'ok';
  return {
    camera:
      camera === 'fail'
        ? {
            status: 'fail',
            device_id: null,
            link: null,
            requested_fps: null,
            delivered_fps: null,
            rate_high: false,
          }
        : camera === 'warn'
          ? {
              status: 'warn',
              device_id: 'cam',
              link: 'connected',
              requested_fps: 100,
              delivered_fps: 61,
              rate_high: false,
            }
          : {
              status: 'ok',
              device_id: 'cam',
              link: 'idle',
              requested_fps: null,
              delivered_fps: null,
              rate_high: false,
            },
    microphone:
      microphone === 'fail'
        ? { status: 'fail', device_id: 'mic', link: 'lost' }
        : { status: microphone, device_id: 'mic', link: 'connected' },
    calibration:
      calibration === 'fail'
        ? { status: 'fail', warnings: [{ kind: 'missing' }], age_days: null, max_age_days: 14 }
        : calibration === 'warn'
          ? { status: 'warn', warnings: [{ kind: 'old', age_days: 30 }], age_days: 30, max_age_days: 14 }
          : { status: 'ok', warnings: [], age_days: 3, max_age_days: 14 },
    disk:
      status.disk === 'fail'
        ? { status: 'fail', free_bytes: 10_000, min_free_bytes: 1_073_741_824 }
        : { status: 'ok', free_bytes: 5_000_000_000, min_free_bytes: 1_073_741_824 },
  };
}

/** Answers the readiness check with the value that `current` returns at each request. */
async function mockReadiness(page: Page, current: () => ReturnType<typeof readiness>) {
  await page.route('**/api/v1/readiness?*', (route) => route.fulfill({ json: current() }));
}

const indicator = (page: Page) => page.locator('[data-readiness-indicator]');
const popover = (page: Page) => page.getByRole('dialog', { name: 'Readiness checklist' });

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-PRO-003 indicator shows the worst status', async ({ page }) => {
  await mockEnded(page);
  let current = readiness();
  await mockReadiness(page, () => current);
  await page.goto('/');
  const button = page.getByRole('button', { name: /^Readiness: / });
  await expect(button).toHaveText('Ready');
  await expect(button).toHaveAttribute('data-level', 'ok');
  current = readiness({ calibration: 'warn' });
  await page.reload();
  await expect(button).toHaveText('Check');
  await expect(button).toHaveAttribute('data-level', 'warn');
  current = readiness({ calibration: 'warn', microphone: 'fail' });
  await page.reload();
  await expect(button).toHaveText('Not ready');
  await expect(button).toHaveAttribute('data-level', 'error');
  await expect(button).toHaveAccessibleName('Readiness: Not ready');
});

test('FR-PRO-003 FR-UI-007 the complete popover is on the screen of a phone', async ({ page }) => {
  await mockEnded(page);
  await mockReadiness(page, () => readiness({ microphone: 'fail' }));
  // With an ended session, the other views show its status after the indicator.
  for (const width of [390, 640, 740, 820]) {
    await page.setViewportSize({ width, height: 844 });
    for (const path of ['/', '/#history']) {
      await page.goto('about:blank');
      await page.goto(path);
      await page.getByRole('button', { name: /^Readiness: / }).click();
      const box = (await popover(page).boundingBox())!;
      expect(box.x, `${path} at ${width} px`).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width, `${path} at ${width} px`).toBeLessThanOrEqual(width);
      await expect(popover(page).getByRole('listitem').first()).toBeInViewport({ ratio: 1 });
    }
  }
});

test('FR-PRO-003 while a session runs the indicator shows the input source and opens no popover', async ({
  page,
}) => {
  await mockSession(page, { ...ended, status: 'running', input_mode: 'simulator' });
  await mockReadiness(page, () => readiness({ microphone: 'fail' }));
  await page.goto('/');
  await expect(indicator(page)).toHaveText('SIMULATOR');
  await expect(indicator(page)).toHaveAttribute('data-readiness-indicator', 'source');
  await expect(page.getByRole('button', { name: /^Readiness: / })).toHaveCount(0);
  await indicator(page).click();
  await expect(popover(page)).toHaveCount(0);
});

test('FR-PRO-003 checklist in the Live view: the popover shows the four items of the station', async ({
  page,
}) => {
  await mockEnded(page);
  const asked: string[] = [];
  page.on('request', (request) => {
    if (request.url().includes('/api/v1/readiness')) asked.push(request.url());
  });
  await page.goto('/');
  const button = page.getByRole('button', { name: /^Readiness: / });
  await expect(button).toHaveText(/^(Ready|Check|Not ready)$/);
  // The Live view has no readiness card.
  await expect(page.locator('[data-readiness-item]')).toHaveCount(0);
  await expect(button).toHaveAttribute('aria-expanded', 'false');
  await button.click();
  const list = popover(page);
  await expect(list).toBeVisible();
  await expect(button).toHaveAttribute('aria-expanded', 'true');
  for (const item of ['camera', 'microphone', 'calibration', 'disk']) {
    await expect(list.locator(`[data-readiness-item="${item}"]`)).toHaveAttribute(
      'data-status',
      /^(ok|warn|fail)$/,
    );
  }
  expect(asked[0]).toContain('target_id=issf_10m_air_pistol');
  // NFR-USA-003: the popover takes the focus, Escape closes it, and the focus goes back to the button.
  await expect.poll(() => list.evaluate((root) => root.contains(document.activeElement))).toBe(true);
  await page.keyboard.press('Escape');
  await expect(list).toHaveCount(0);
  await expect(button).toBeFocused();
  await expect(button).toHaveAttribute('aria-expanded', 'false');
  // Enter and Space open it from the keyboard.
  await page.keyboard.press('Enter');
  await expect(list).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(button).toBeFocused();
  await page.keyboard.press('Space');
  await expect(list).toBeVisible();
  // A click outside closes it.
  await page.getByRole('heading', { name: 'Readiness fixture' }).click();
  await expect(list).toHaveCount(0);
  // A second click on the button closes it too.
  await button.click();
  await expect(list).toBeVisible();
  await button.click();
  await expect(list).toHaveCount(0);
});

test('FR-CAL-016 an item that is not ready tells the next step and opens the settings', async ({ page }) => {
  await mockEnded(page);
  await mockReadiness(page, () => readiness({ calibration: 'warn' }));
  await page.goto('/');
  await page.getByRole('button', { name: 'Readiness: Check' }).click();
  const calibration = popover(page).locator('[data-readiness-item="calibration"]');
  await expect(calibration).toHaveAttribute('data-status', 'warn');
  await expect(calibration).toContainText('The calibration is 30 days old (more than 14).');
  await expect(popover(page).locator('[data-readiness-item="camera"]').getByRole('button')).toHaveCount(0);
  await calibration.getByRole('button', { name: 'Open settings' }).click();
  await expect(popover(page)).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'Settings' })).toHaveAttribute('aria-selected', 'true');
  // FR-SET-013: the button opens the group that fixes the item.
  await expect(page.getByRole('tab', { name: 'Calibration', exact: true })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await expect(page).toHaveURL(/#settings\/calibration$/);
});

test('FR-PRO-003 the camera next step in the popover', async ({ page }) => {
  await mockEnded(page);
  await mockReadiness(page, () => readiness({ camera: 'warn' }));
  await page.goto('/');
  await page.getByRole('button', { name: 'Readiness: Check' }).click();
  const camera = popover(page).locator('[data-readiness-item="camera"]');
  await expect(camera).toContainText('Only 61 of 100 fps. Lower the frame rate or the exposure.');
  await camera.getByRole('button', { name: 'Open settings' }).click();
  await expect(page).toHaveURL(/#settings\/camera$/);
});

const banner = (page: Page) => page.locator('[data-banner="readiness"]');

test('FR-PRO-003 one banner line for a failed item', async ({ page }) => {
  // A simulator session has no station calibration banner (FR-UI-004).
  await mockSession(page, { ...ended, input_mode: 'simulator' });
  let current = readiness({ microphone: 'fail' });
  await mockReadiness(page, () => current);
  await page.goto('/');
  await expect(banner(page)).toHaveCount(1);
  await expect(banner(page)).toContainText('The microphone is lost. Connect it again.');
  await expect(banner(page)).not.toContainText('more');
  await expect(banner(page).getByRole('button', { name: 'Open settings' })).toHaveCount(1);
  // The Live view has no second "Open settings" for the item.
  await expect(page.getByRole('button', { name: 'Open settings' })).toHaveCount(1);
  current = readiness({ microphone: 'fail', camera: 'fail' });
  await page.reload();
  await expect(banner(page)).toContainText('No camera is selected. Select a camera in Settings. +1 more');
  await expect(banner(page).getByRole('button', { name: 'Open settings' })).toHaveCount(1);
  current = readiness({ calibration: 'warn' });
  await page.reload();
  await expect(page.getByRole('button', { name: 'Readiness: Check' })).toBeVisible();
  await expect(banner(page)).toHaveCount(0);
  // The line opens the group that fixes the first failed item.
  current = readiness({ microphone: 'fail' });
  await page.reload();
  await banner(page).getByRole('button', { name: 'Open settings' }).click();
  await expect(page).toHaveURL(/#settings\/sound$/);
  // The line is in the Live view only.
  await expect(banner(page)).toHaveCount(0);
});

test('FR-PRO-003 no second Open settings for the calibration', async ({ page }) => {
  await mockEnded(page);
  // A camera without a calibration for the target: the station calibration banner of FR-UI-004.
  await page.route('**/api/v1/settings', (route) =>
    route.fulfill({
      json: { schema_version: 1, selected_device_id: 'cam-a', controls: {}, modes: {}, calibrations: {} },
    }),
  );
  let current = readiness();
  await mockReadiness(page, () => current);
  await page.goto('/');
  const station = page.locator('[data-banner="calibration"]');
  await expect(station).toBeVisible();
  await expect(station.getByRole('button', { name: 'Open settings' })).toHaveCount(1);
  await expect(banner(page)).toHaveCount(0);
  current = readiness({ calibration: 'fail' });
  await page.reload();
  await expect(banner(page)).toContainText('No calibration for this target. Run the calibration wizard.');
  await expect(station).toHaveCount(0);
  await expect(page.locator('.banner-stack').getByRole('button', { name: 'Open settings' })).toHaveCount(1);
  await banner(page).getByRole('button', { name: 'Open settings' }).click();
  await expect(page).toHaveURL(/#settings\/calibration$/);
});
