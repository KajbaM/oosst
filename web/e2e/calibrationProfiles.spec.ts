import type { Page } from '@playwright/test';
import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * FR-SET-005 (docs/13 §7.4, §7.5): Settings → Calibration lists the
 * calibration profiles, shows the current values of the selected profile,
 * and shows the changes of a version against the previous one. An earlier
 * version can be made current again (FR-CAL-015). The
 * profile routes are mocked, so the test does not change the station.
 */

const profiles = [
  {
    id: 'p-ap',
    equipment_id: 'eq-test-camera',
    target_id: 'issf_10m_air_pistol',
    current_version_id: 'v2',
    created_utc: '2026-11-20T10:00:00Z',
  },
  {
    id: 'p-ar',
    equipment_id: 'eq-test-camera',
    target_id: 'issf_10m_air_rifle',
    current_version_id: null,
    created_utc: '2026-11-21T10:00:00Z',
  },
];

const params = (zero: [number, number], scale: number | null) => ({
  orientation: { rotate: 0, mirror_h: false, mirror_v: false },
  scale: { mode: scale === null ? 'auto' : 'locked', s_locked: scale, r_ref_mm: null, measured_at: null },
  roll_deg: 0,
  zero_mm: zero,
  av_offset_us: 12000,
  lens: null,
  reference_px: null,
});

const versions = [
  {
    id: 'v1',
    profile_id: 'p-ap',
    created_utc: '2026-11-20T10:00:00Z',
    reason: 'wizard',
    parent_id: null,
    params: params([0, 0], null),
  },
  {
    id: 'v2',
    profile_id: 'p-ap',
    created_utc: '2026-11-22T10:00:00Z',
    reason: 'nudge',
    parent_id: 'v1',
    params: params([0.5, -0.5], 1.7),
  },
];

/** Mocks one camera list and the camera settings. */
async function mockCamera(page: Page, connected: boolean, settings: () => object) {
  const device = {
    id: 'cam-other',
    name: 'Camera',
    path: '/dev/video9',
    bus: null,
    driver: null,
    available: true,
    diagnostic: null,
  };
  const devices = connected ? [{ ...device, id: 'cam-saved' }, device] : [device];
  await page.route('**/api/v1/devices/cameras', (route) => route.fulfill({ json: devices }));
  await page.route('**/api/v1/devices/cameras/*/modes', (route) =>
    route.fulfill({ json: { device_id: 'cam-saved', formats: [] } }),
  );
  await page.route('**/api/v1/devices/cameras/*/controls', (route) => route.fulfill({ json: [] }));
  await page.route('**/api/v1/settings', (route) => route.fulfill({ json: settings() }));
}

const cameraSettings = (zero: [number, number]) => ({
  schema_version: 1,
  selected_device_id: 'cam-saved',
  controls: {},
  modes: {},
  calibrations: {
    'cam-saved|issf_10m_air_pistol': {
      target_id: 'issf_10m_air_pistol',
      px_per_nominal_mm: 1.7,
      image_width: 640,
      image_height: 480,
      zero_x_mm: zero[0],
      zero_y_mm: zero[1],
      quality_warning: null,
      saved_unix_ms: null,
    },
  },
});

test('FR-CAL-004 the Calibration page shows the scale lock of a saved camera that is not connected', async ({
  page,
}) => {
  await mockCamera(page, false, () => cameraSettings([0, 0]));
  await page.goto('/');
  await openSettings(page, 'Calibration');
  await expect(page.locator('.scale-lock-value')).toContainText('1.700 px/mm');
  // Beside the preview the row is narrow: the button keeps one line.
  const button = page.getByRole('button', { name: 'Lock scale' });
  const target = page.locator('#scale-target');
  for (const width of [1280, 1100, 900, 390]) {
    await page.setViewportSize({ width, height: 800 });
    const [a, b] = [(await button.boundingBox())!, (await target.boundingBox())!];
    expect(a.height, `${width} px`).toBe(b.height);
  }
  await expect(page.locator('.zero-offset-row')).toHaveCount(0);
});

test('FR-CAL-004 the Calibration page gives no scale state without a camera', async ({ page }) => {
  await mockCamera(page, false, () => ({
    ...cameraSettings([0, 0]),
    selected_device_id: null,
    calibrations: {},
  }));
  await page.route('**/api/v1/devices/cameras', (route) => route.fulfill({ json: [] }));
  await page.goto('/');
  await openSettings(page, 'Calibration');
  await expect(page.getByRole('button', { name: 'Lock scale' })).toBeDisabled();
  await expect(page.locator('.scale-lock-value')).toHaveText('');
});

// The settings page must not replace a camera that is only unplugged.
test('FR-CAP-001 the saved camera stays selected while it is not connected', async ({ page }) => {
  const selected: unknown[] = [];
  let refuse = false;
  await mockCamera(page, false, () => cameraSettings([0, 0]));
  await page.route('**/api/v1/settings/camera', (route) => {
    selected.push(route.request().postDataJSON());
    if (refuse) {
      const error = { code: 'conflict', message: 'Camera is in use', details: null };
      return route.fulfill({ status: 409, json: { error } });
    }
    return route.fulfill({ json: cameraSettings([0, 0]) });
  });
  await page.goto('/');
  await openSettings(page, 'Camera');
  const select = page.locator('#camera-device');
  await expect(select).toHaveValue('cam-saved');
  await expect(select.locator('option:checked')).toHaveText('cam-saved · not connected');
  await expect(page.locator('.device-picker-row .device-state')).toHaveText('NOT CONNECTED');
  expect(selected).toEqual([]);
  // The station refuses the other camera: the page shows the saved one and the error.
  refuse = true;
  await select.selectOption('cam-other');
  await expect(page.getByRole('alert').filter({ hasText: 'Camera is in use' })).toBeVisible();
  await expect(select).toHaveValue('cam-saved');
  refuse = false;
  selected.length = 0;
  // The user can select the connected camera.
  await select.selectOption('cam-other');
  await expect.poll(() => selected).toEqual([{ device_id: 'cam-other' }]);
  await expect(select).toHaveValue('cam-other');
});

test('FR-SET-005 calibration profiles, current values and the version diff', async ({ page }) => {
  await page.route('**/api/v1/calibration-profiles', (route) => route.fulfill({ json: { profiles } }));
  await page.route('**/api/v1/calibration-profiles/p-ap/versions', (route) =>
    route.fulfill({ json: { versions } }),
  );
  await page.route('**/api/v1/calibration-profiles/p-ar/versions', (route) =>
    route.fulfill({ json: { versions: [] } }),
  );
  await page.route('**/api/v1/calibration-profiles/current?*', (route) =>
    route.fulfill({ json: { profile: profiles[0], version: versions[1] } }),
  );
  // The station restores versions only for the current equipment.
  await page.route('**/api/v1/equipment', (route) =>
    route.fulfill({ json: { equipment: [], current_id: 'eq-test-camera' } }),
  );
  // FR-CAL-015: the first restore fails, as during a session.
  const restores: unknown[] = [];
  await page.route('**/api/v1/calibration-profiles/p-ap', (route) => {
    restores.push(route.request().postDataJSON());
    const message = 'End the session before you restore a calibration version';
    return restores.length === 1
      ? route.fulfill({ status: 409, json: { error: { code: 'conflict', message, details: null } } })
      : route.fulfill({ json: { profile: profiles[0], version: versions[1] } });
  });
  // The zero of the camera preview follows the restored version.
  await mockCamera(page, true, () => cameraSettings(restores.length > 1 ? [0, 0] : [0.5, -0.5]));
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto('/');
  await openSettings(page, 'Calibration');

  const select = page.getByRole('combobox', { name: 'Calibration profile' });
  await expect(select).toHaveValue('p-ap');
  await expect(select.locator('option')).toHaveText([
    'eq-test-camera · 10 m Air Pistol',
    'eq-test-camera · 10 m Air Rifle',
  ]);
  const current = page.getByLabel('Current values');
  await expect(current.locator('[data-field="scale"]')).toHaveText('locked · 1.700 px/mm');
  await expect(current.locator('[data-field="zero"]')).toHaveText('0.50, -0.50 mm');
  await expect(current.locator('[data-field="av_offset"]')).toHaveText('12.0 ms');

  const history = page.getByRole('list', { name: 'Calibration versions' });
  const newest = history.locator('[data-version-id="v2"]');
  await expect(newest).toContainText(/nudge · .*zero 0\.5, -0\.5 mm · current/);
  await newest.getByRole('button').click();
  const diff = newest.getByRole('table', { name: 'Changes against the previous version' });
  await expect(diff.locator('tbody tr')).toHaveCount(3);
  await expect(diff.locator('[data-path="zero_mm"]')).toContainText('[0,0][0.5,-0.5]');
  await expect(diff.locator('[data-path="scale.mode"]')).toContainText('"auto""locked"');
  await expect(diff.locator('[data-path="scale.s_locked"]')).toContainText('null1.7');

  // The current version has no restore button; an earlier one has it.
  await expect(newest.getByRole('button', { name: 'Use this version again' })).toHaveCount(0);
  const oldest = history.locator('[data-version-id="v1"]');
  await oldest.getByRole('button').click();
  const restore = oldest.getByRole('button', { name: 'Use this version again' });
  await restore.click();
  await expect(page.getByRole('alert').filter({ hasText: 'Could not restore' })).toContainText(
    'End the session before you restore a calibration version',
  );
  const zeroX = page.getByLabel('Zero X (mm)', { exact: true });
  await expect(zeroX).toHaveValue('0.5');
  await restore.click();
  await expect(restore).toHaveCount(0);
  await expect(zeroX).toHaveValue('0');
  await expect(page.getByRole('alert').filter({ hasText: 'Could not restore' })).toHaveCount(0);
  expect(restores).toEqual([{ restore_version_id: 'v1' }, { restore_version_id: 'v1' }]);

  await select.selectOption('p-ar');
  await expect(history.locator('li')).toHaveText(['No calibration versions yet.']);
  await expect(page.getByLabel('Current values')).toHaveCount(0);
});
