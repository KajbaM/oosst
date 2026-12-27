import { expect, test } from '@playwright/test';
import { openAdvanced, openSettings, selectSettingsGroup, SETTINGS_GROUP_NAMES } from './settingsNav';

/**
 * FR-SET-001: the generic settings forms change the station settings, the
 * client controls change the view settings of this browser, and each
 * control of the Settings view names a key of the settings schema.
 */

function has(document: unknown, key: string): boolean {
  let node = document;
  for (const part of key.split('.')) {
    if (node === null || typeof node !== 'object' || !(part in node)) return false;
    node = (node as Record<string, unknown>)[part];
  }
  return true;
}

test('fr_set_001_generic_form_changes_and_resets_a_station_setting', async ({ page, request }) => {
  await page.goto('/');
  await openSettings(page, 'Detection');
  await openAdvanced(page);
  const form = page.getByRole('form', { name: 'D1 · threshold blob' });
  const offset = form.getByLabel('Adaptive offset C (levels)', { exact: true });
  const opening = form.getByLabel('Opening kernel (px, odd)', { exact: true });
  const patches: unknown[] = [];
  page.on('request', (sent) => {
    if (sent.method() === 'PATCH' && sent.url().endsWith('/api/v1/settings/app'))
      patches.push(sent.postDataJSON());
  });
  // The default and the range come from the settings schema.
  await expect(offset).toHaveValue('7');
  await expect(offset).toHaveAttribute('min', '0');
  await expect(offset).toHaveAttribute('max', '50');
  await expect(form).toContainText('Default 7. Range 0 to 50.');
  // FR-SET-001: no Apply button; a valid value applies when the field loses the focus.
  await expect(form.getByRole('button', { name: 'Apply', exact: true })).toHaveCount(0);
  // The core validator refuses an even kernel (`x-odd`), so nothing is sent.
  await opening.fill('4');
  await opening.blur();
  await expect(form.getByRole('alert')).toBeVisible();
  expect(patches).toEqual([]);
  await opening.fill('3');
  await opening.blur();
  await offset.fill('9');
  await offset.blur();
  await expect(form.getByRole('status')).toHaveText('Applied. The station holds these values now.');
  await expect(offset).toHaveValue('9');
  await expect
    .poll(async () => {
      const saved = (await (await request.get('/api/v1/settings/app')).json()) as {
        settings: { d1: { adaptive_c: number; k_open: number } };
      };
      return [saved.settings.d1.adaptive_c, saved.settings.d1.k_open];
    })
    .toEqual([9, 3]);
  await form.getByRole('button', { name: 'Reset to defaults' }).click();
  await expect(offset).toHaveValue('7');
  const reset = (await (await request.get('/api/v1/settings/app')).json()) as {
    settings: { d1: { adaptive_c: number } };
  };
  expect(reset.settings.d1.adaptive_c).toBe(7);
});

test('fr_set_001_client_controls_change_the_view_settings', async ({ page }) => {
  await page.goto('/');
  const integer = page.getByRole('button', { name: 'Integer scores' });
  await integer.click();
  await expect(integer).toHaveAttribute('aria-pressed', 'true');
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.score_mode'))).toBe('integer');
  await openSettings(page, 'Scoring and display');
  // The switch of the Settings view shows the same value (FR-SCO-010).
  await expect(page.getByRole('button', { name: 'Integer scores' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Decimal scores' }).click();
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.score_mode'))).toBe('decimal');
  const spike = page.getByLabel('Delay each new aim point by one frame to remove spikes (this browser)');
  await expect(spike).toBeChecked();
  await spike.uncheck();
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.spike_delay'))).toBe('false');
  await spike.check();
});

test('fr_set_001_each_settings_control_names_a_schema_key', async ({ page, request }) => {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Settings' }).click();
  // FR-SET-013: the view shows one group at a time; read the keys of each group.
  const keys: string[] = [];
  for (const group of SETTINGS_GROUP_NAMES) {
    await selectSettingsGroup(page, group);
    if (group === 'Station')
      await expect(page.getByRole('form', { name: 'Status bar warnings' })).toBeVisible();
    if (group === 'Detection') await openAdvanced(page);
    keys.push(
      ...(await page
        .locator('[data-setting-key]')
        .evaluateAll((elements) =>
          elements.flatMap((element) => (element.getAttribute('data-setting-key') ?? '').split(/\s+/)),
        )),
    );
  }
  const { settings } = (await (await request.get('/api/v1/settings/app')).json()) as { settings: unknown };
  expect(keys.filter((key) => !has(settings, key))).toEqual([]);
  // The station section shows a control for each key of its forms.
  for (const key of [
    'session.default_preset',
    'station.lane_name',
    'storage.compress',
    'ui.footer.cpu_warn_pct',
  ]) {
    expect(keys).toContain(key);
  }
});
