import { expect, test, type Page } from '@playwright/test';
import { openSettings, selectSettingsGroup } from './settingsNav';

/**
 * The role in the UI (FR-UI-001, FR-NET-003). The shared station is local
 * only, so a real page is always `owner`. A coach or a viewer page uses a
 * mocked stream with the welcome of that role. The UI only hides controls;
 * the station checks each command (the station tests cover the refusals).
 */
const snapshot = {
  session_id: 'role-fixture',
  status: 'running',
  title: 'Role fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 0,
  shots: [],
  actions: { undo: false },
};

async function mockRole(page: Page, role: 'coach' | 'viewer', permissions: string[]) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.onMessage((message) => {
      const hello = JSON.parse(String(message)) as { type: string };
      if (hello.type !== 'hello') return;
      socket.send(
        JSON.stringify({
          type: 'welcome',
          data: { epoch: 'role-e2e', channels: {}, role, permissions, station: { id: null, name: 'Lane R' } },
        }),
      );
      socket.send(JSON.stringify({ type: 'state', data: snapshot }));
    });
  });
}

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-UI-001 top bar shows the role badge', async ({ page }) => {
  // A loopback client is the owner.
  await page.goto('/');
  const badge = page.getByLabel('Role', { exact: true });
  await expect(badge).toHaveText('OWNER');
  await openSettings(page, 'Calibration');
  await expect(page.getByRole('region', { name: 'Calibration wizard' })).toBeVisible();

  // A viewer sees no session controls and no Settings view.
  await mockRole(page, 'viewer', []);
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Role fixture', exact: true })).toBeVisible();
  await expect(badge).toHaveText('VIEWER');
  await expect(page.getByRole('button', { name: 'Pause session' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Simulate shot' })).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'Settings' })).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'History' })).toBeVisible();

  // A coach runs the session, but has no simulator and no Network section.
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await mockRole(page, 'coach', ['detector.set', 'session.end', 'session.pause', 'shot.undo']);
  await page.goto('/');
  await expect(badge).toHaveText('COACH');
  await expect(page.getByRole('button', { name: 'Pause session' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Simulate shot' })).toHaveCount(0);
  await openSettings(page, 'Library');
  await expect(page.getByRole('heading', { name: 'Shooters' })).toBeVisible();
  await selectSettingsGroup(page, 'Station');
  await expect(page.getByRole('heading', { name: 'Station settings' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Network' })).toHaveCount(0);
  await selectSettingsGroup(page, 'Camera');
  await expect(page.getByRole('heading', { level: 1, name: 'Camera', exact: true })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Camera device' })).toHaveCount(0);
  // The teach runs are owner routes (FR-SHOT-005).
  await selectSettingsGroup(page, 'Sound');
  await expect(page.getByText('Only an owner device can teach a shot.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Teach live shot' })).toHaveCount(0);
  // The calibration wizard is an owner route.
  await selectSettingsGroup(page, 'Calibration');
  await expect(page.locator('#calibration-title')).toBeVisible();
  await expect(page.getByRole('region', { name: 'Calibration wizard' })).toHaveCount(0);
});

test('FR-NET-003 a loopback client never goes to the pairing page', async ({ page }) => {
  // A 401 on loopback is not a missing pairing: the owner page stays.
  // The stream also gives the session. When it is first, the page shows no
  // message for the failed read, so this stream gives nothing.
  await page.routeWebSocket('**/api/v1/ws', () => {});
  await page.route('**/api/v1/session', (route) =>
    route.fulfill({ status: 401, json: { error: { code: 'unauthorized', message: 'pair first' } } }),
  );
  await page.goto('/');
  await expect(page.getByRole('alert', { name: 'Station message' })).toBeVisible();
  expect(new URL(page.url()).pathname).toBe('/');
});
