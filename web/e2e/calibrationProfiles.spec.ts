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
  // FR-CAL-015: the first restore fails, as during a session.
  const restores: unknown[] = [];
  await page.route('**/api/v1/calibration-profiles/p-ap', (route) => {
    restores.push(route.request().postDataJSON());
    const message = 'End the session before you restore a calibration version';
    return restores.length === 1
      ? route.fulfill({ status: 409, json: { error: { code: 'conflict', message, details: null } } })
      : route.fulfill({ json: { profile: profiles[0], version: versions[1] } });
  });
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto('/');
  await openSettings(page, 'Calibration');

  const select = page.getByRole('combobox', { name: 'Calibration profile' });
  await expect(select).toHaveValue('p-ap');
  await expect(select.locator('option')).toHaveText([
    'eq-test-camera · issf_10m_air_pistol',
    'eq-test-camera · issf_10m_air_rifle',
  ]);
  const current = page.getByLabel('Current values');
  await expect(current.locator('[data-field="scale"]')).toHaveText('locked · 1.700 px/mm');
  await expect(current.locator('[data-field="zero"]')).toHaveText('0.50, -0.50 mm');
  await expect(current.locator('[data-field="av_offset"]')).toHaveText('12.0 ms');

  const history = page.getByRole('list', { name: 'Version history' });
  const newest = history.locator('[data-version-id="v2"]');
  await expect(newest).toContainText('nudge · current');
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
  await restore.click();
  await expect(restore).toHaveCount(0);
  await expect(page.getByRole('alert').filter({ hasText: 'Could not restore' })).toHaveCount(0);
  expect(restores).toEqual([{ restore_version_id: 'v1' }, { restore_version_id: 'v1' }]);

  await select.selectOption('p-ar');
  await expect(history.locator('li')).toHaveCount(0);
  await expect(page.getByLabel('Current values')).toHaveCount(0);
});
