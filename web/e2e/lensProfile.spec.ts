import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// FR-TOOL-004, FR-SET-001: the lens of the current equipment profile
// (`lens.focal_mm`, `lens.pixel_pitch_mm`) is set in Settings → Equipment
// profiles and gives the start values of the lens calculator. The test
// changes settings of the shared station, so it runs in the
// `settings-effect` project, and it resets the values at the end.
test('FR-TOOL-004 lens of the profile gives the lens calculator start values', async ({ page }) => {
  await page.goto('/');
  await openSettings(page, 'Library');
  const form = page.getByRole('form', { name: 'Lens of this profile' });
  await expect(form).toBeVisible();
  await form.getByLabel(/^Focal length \(mm/).fill('8');
  const pitch = form.getByLabel(/^Pixel pitch of the sensor/);
  await pitch.fill('0.003');
  // A valid value applies when its field loses the focus (FR-SET-001).
  await pitch.blur();
  await expect(form.getByRole('status')).toBeVisible();
  await expect
    .poll(async () => {
      const settings = (await (await page.request.get('/api/v1/settings/app')).json()) as {
        settings: { lens: { focal_mm: number | null; pixel_pitch_mm: number | null } };
      };
      return settings.settings.lens;
    })
    .toMatchObject({ focal_mm: 8, pixel_pitch_mm: 0.003 });

  await page.goto('/#tools/lens');
  const lens = page.getByRole('region', { name: 'Lens / FOV' });
  await expect(lens.getByLabel('Pixel pitch (µm)')).toHaveValue('3');
  await expect(lens.getByLabel('Focal length (mm)')).toHaveValue('8');

  await page.goto('/');
  await openSettings(page, 'Library');
  await form.getByRole('button', { name: 'Reset to defaults' }).click();
  await expect(form.getByRole('status')).toBeVisible();
  const reset = (await (await page.request.get('/api/v1/settings/app')).json()) as {
    settings: { lens: { focal_mm: number | null } };
  };
  expect(reset.settings.lens.focal_mm).toBeNull();
});
