import { expect, test, type Page } from '@playwright/test';

/**
 * FR-PRO-003, FR-CAL-016 (docs/13 §3): the Live view shows the readiness
 * checklist when no session runs. The session and the stream are mocked,
 * so the test never changes the shared station session.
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

async function mockEnded(page: Page) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: ended }));
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.send(JSON.stringify({ type: 'state', data: ended }));
  });
}

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-PRO-003 the checklist shows the four items of the station', async ({ page }) => {
  await mockEnded(page);
  const asked: string[] = [];
  page.on('request', (request) => {
    if (request.url().includes('/api/v1/readiness')) asked.push(request.url());
  });
  await page.goto('/');
  const list = page.getByRole('region', { name: 'Readiness checklist' });
  await expect(list).toBeVisible();
  for (const item of ['camera', 'microphone', 'calibration', 'disk']) {
    await expect(list.locator(`[data-readiness-item="${item}"]`)).toHaveAttribute(
      'data-status',
      /^(ok|warn|fail)$/,
    );
  }
  expect(asked[0]).toContain('target_id=issf_10m_air_pistol');
});

test('FR-CAL-016 an item that is not ready tells the next step and opens the settings', async ({ page }) => {
  await mockEnded(page);
  await page.route('**/api/v1/readiness?*', (route) =>
    route.fulfill({
      json: {
        camera: { status: 'ok', device_id: 'cam', link: 'idle', requested_fps: null, delivered_fps: null },
        microphone: { status: 'ok', device_id: 'mic', link: 'connected' },
        calibration: {
          status: 'warn',
          warnings: [{ kind: 'old', age_days: 30 }],
          age_days: 30,
          max_age_days: 14,
        },
        disk: { status: 'ok', free_bytes: 5_000_000_000, min_free_bytes: 1_073_741_824 },
      },
    }),
  );
  await page.goto('/');
  const calibration = page.locator('[data-readiness-item="calibration"]');
  await expect(calibration).toHaveAttribute('data-status', 'warn');
  await expect(calibration).toContainText('The calibration is 30 days old (more than 14).');
  await expect(page.locator('[data-readiness-item="camera"]').getByRole('button')).toHaveCount(0);
  await calibration.getByRole('button', { name: 'Open settings' }).click();
  await expect(page.getByRole('tab', { name: 'Settings' })).toHaveAttribute('aria-selected', 'true');
  // FR-SET-013: the button opens the group that fixes the item.
  await expect(page.getByRole('tab', { name: 'Calibration', exact: true })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await expect(page).toHaveURL(/#settings\/calibration$/);
});
